import { displayMoney } from "@open-workspace/client-core/localization";
import { displayDateTime } from "@open-workspace/client-core/model";
import { lazy, useCallback, useEffect, useState } from "react";
import { useModelsConfigured } from "@open-workspace/client-core/account";
import type { AppPageProps } from "@open-workspace/client-core/apps";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { Button } from "@open-workspace/client-core/ui/Button";
import { Card } from "@open-workspace/client-core/ui/Card";
import { Checkbox } from "@open-workspace/client-core/ui/Checkbox";
import { TextField } from "@open-workspace/client-core/ui/TextField";
import { IconButton } from "@open-workspace/client-core/ui/IconButton";
import { callCapability, capabilityLabel } from "@open-workspace/client-core/capabilities";
import { FlowReview } from "./FlowReview";
import { DailyReport } from "./DailyReport";
import { PendingChangesPanel, usePendingChanges } from "./PendingChangesPanel";
import { ScheduledActions } from "./ScheduledActions";
import { ProductBar } from "@open-workspace/client-core/home/bar";
import { repeatIntervalLabel } from "@open-workspace/intl/recurrence";
import { useLocale, useT } from "@open-workspace/client-core/i18n";
import { usePendingAction, type PendingAction } from "@open-workspace/client-core/ui/usePendingAction";
import { UserText } from "@open-workspace/client-core/text";
import { ChartColumn, Check, ChevronDown, CircleAlert, CirclePause, Clock3, ExternalLink, FactCheck, History, Play, ProgressActivity, Settings, SlidersHorizontal, StopCircle, Video, Workflow, X } from "@open-workspace/client-core/ui/icons";
import { CALENDAR_EVENT_RESOURCE, type FailureView, type WakePreview } from "@open-workspace/copilot-contracts";
import { pendingChangeCapabilities } from "@open-workspace/core/pending-changes";
import { requestOperations, requestPage, type WorkspaceRequest } from "@open-workspace/core/request";
import type { ConfigLayer } from "@open-workspace/core/configuration";
import type { ResourceRef } from "@open-workspace/core/resource";
import { FILE_RESOURCE } from "@open-workspace/core/surface";
import { useAgent } from "./agent-store";
import { AgentFaceView, type FaceState } from "./face";
import { useAsked, useWorkStatus } from "./work-store";
import "./copilot.css";

/*
 * The Agent page (WA2; WSA-016, WSA-017, WAT-19, WAT-20): whether the person's agent is working, paused, out of budget
 * or stopped and why, what it is doing now, the proposals waiting for its person, what it made, what failed with what
 * to do about it, today's spending against its budget, and where its settings are. What it did, with undo, is in My
 * agents, the identity module's page for every agent of the person's (AGP-040), which this page links to. There is no
 * Google page to follow (docs/ui/copilot.md, "The agent").
 */

const faceOf: Record<string, FaceState> = { working: "working", stopped: "blocked", outOfBudget: "blocked", notConfigured: "blocked", suspended: "blocked", off: "idle", idle: "idle", outsideHours: "idle" };

/** Where something the agent made lives, to open it there. */
export function hrefOf(resource: ResourceRef | undefined): string | undefined {
  if (!resource) return undefined;
  if (resource.type === FILE_RESOURCE) return `/d/${encodeURIComponent(resource.id)}`;
  if (resource.type === CALENDAR_EVENT_RESOURCE) return "#/calendar";
  // A flow the agent decided about opens in Flows (WA4).
  if (resource.type === "automation.flow") return `#/flows/f/${encodeURIComponent(resource.id)}`;
  return undefined;
}

/** A flow's approval addressed to the person, as automation.decision.list answers it: enough to name the flow. */
interface Asked { flow: string; name?: string }

/**
 * The person's own rule of which flows' approvals their agent gives for them (WA4, WSA-029): the flows that asked
 * them, and every flow. The agent's answer says it was the agent's; the organization's rules still hold.
 */
function ApprovalRule() {
  const t = useT();
  const [rule, setRule] = useState<{ flows: string[]; version: number }>();
  const [asked, setAsked] = useState<Asked[]>([]);
  const actions = usePendingAction();
  const [problem, setProblem] = useState("");
  const load = useCallback(async () => {
    setRule(await callCapability<{ flows: string[]; version: number }>("copilot.approvals.get").catch(() => undefined));
    const found = await Promise.all((["pending", "approved", "declined"] as const).map((state) => callCapability<Asked[]>("automation.decision.list", { state, limit: 50 }).catch(() => [] as Asked[])));
    const flows = new Map<string, Asked>();
    for (const entry of found.flat()) if (!flows.has(entry.flow)) flows.set(entry.flow, entry);
    setAsked([...flows.values()]);
  }, []);
  useEffect(() => { void load(); }, [load]);
  if (!rule) return null;
  const choose = (flows: string[]) => actions.run("choose", async () => {
    setProblem("");
    try { setRule(await callCapability<{ flows: string[]; version: number }>("copilot.approvals.set", { flows, expectedVersion: rule.version })); } catch (failure) {
      setProblem(failure instanceof Error ? failure.message : String(failure));
      await load();
    }
  });
  const every = rule.flows.includes("*");
  const named: Asked[] = [...asked, ...rule.flows.filter((flow) => flow !== "*" && !asked.some((entry) => entry.flow === flow)).map((flow) => ({ flow }))];
  return <section className="ag-setting" role="group" aria-labelledby="ag-approvals" aria-busy={!!actions.pending}>
    <div className="ag-setting-row">
      <div>
        <h3 id="ag-approvals"><FactCheck size={20} aria-hidden/>{t("copilot.work.approvals")}</h3>
        <p>{t("copilot.work.approvalsLead")}</p>
      </div>
      <label className="ag-check"><Checkbox checked={every} disabled={!!actions.pending} onChange={event => void choose(event.target.checked ? ["*"] : [])}/>{t("copilot.work.approvalsEvery")}</label>
    </div>
    {!every && named.map(entry => <label key={entry.flow} className="ag-check">
      <Checkbox checked={rule.flows.includes(entry.flow)} disabled={!!actions.pending}
        onChange={event => void choose(event.target.checked ? [...rule.flows, entry.flow] : rule.flows.filter(flow => flow !== entry.flow))}/>
      {entry.name ?? entry.flow}
    </label>)}
    {!every && !named.length && <p>{t("copilot.work.approvalsNone")}</p>}
    {problem && <p className="cp-error" role="alert">{problem}</p>}
  </section>;
}

const PrivateConversation = lazy(() => import("./PrivateConversation"));

const cadenceSource = {
  default: "copilot.profile.source.default", user: "copilot.profile.source.person", organization: "copilot.profile.source.organization",
  department: "copilot.adminControls.cadence.scopeDepartment", group: "copilot.adminControls.scope.group",
  installation: "copilot.profile.source.deployment", file: "copilot.profile.source.deployment", environment: "copilot.profile.source.deployment",
} as const satisfies Record<ConfigLayer, string>;

function PersonalWakeCadence({ onSaved }: { onSaved: () => void }) {
  const t = useT();
  type WakeState = {
    effectiveSchedule: string;
    effectiveMinutes: number;
    source: ConfigLayer;
    ownMinutes?: number;
    ownVersion: number;
    minMinutes: number;
    minSource: string;
    locked?: { by: string; reason: string };
  };
  const [state, setState] = useState<WakeState>();
  const [minutes, setMinutes] = useState("");
  const [preview, setPreview] = useState<WakePreview>();
  const actions = usePendingAction();
  const [notice, setNotice] = useState("");
  const [problem, setProblem] = useState("");

  const load = useCallback(async () => {
    const res = await callCapability<WakeState>("copilot.wake.get").catch(() => undefined);
    if (res) {
      setState(res);
      setMinutes(String(res.ownMinutes ?? res.effectiveMinutes));
    }
  }, []);

  useEffect(() => { void load(); }, [load]);

  const parsed = Number(minutes);
  // Without an explicit minimum the inherited schedule sets the floor. A personal
  // override hides that schedule, so leave the parent check to the server then.
  const minimum = state?.minSource === "default"
    ? state.source === "user" ? undefined : state.effectiveMinutes
    : state?.minMinutes;
  const valid = !!state && Number.isInteger(parsed) && parsed >= (minimum ?? 1) && parsed <= 1440;
  useEffect(() => {
    if (!valid) { setPreview(undefined); return; }
    let cancelled = false;
    void callCapability<WakePreview>("copilot.wake.preview", { scope: "person", wakeMinutes: parsed })
      .then((res) => { if (!cancelled) setPreview(res); }, () => { if (!cancelled) setPreview(undefined); });
    return () => { cancelled = true; };
  }, [parsed, valid]);

  if (!state) return null;

  async function save(nextMinutes: number | null) {
    if (!state) return;
    setProblem("");
    setNotice("");
    try {
      const updated = await callCapability<WakeState>("copilot.wake.set", {
        wakeMinutes: nextMinutes,
        expectedVersion: state.ownVersion,
      });
      setState(updated);
      setMinutes(String(updated.ownMinutes ?? updated.effectiveMinutes));
      setNotice(t("copilot.work.cadenceSaved"));
      onSaved();
    } catch (failure) {
      setProblem(failure instanceof Error ? failure.message : String(failure));
    }
  }

  const changed = parsed !== (state.ownMinutes ?? state.effectiveMinutes);
  return <section className="ag-setting ag-cadence" data-testid="personal-wake-cadence">
    <div className="ag-setting-row">
      <div>
        <h3><Clock3 size={20} aria-hidden/>{t("copilot.work.cadenceTitle")}</h3>
        <p>{minimum === undefined ? t(cadenceSource[state.source])
          : t("copilot.work.cadenceFloor", { min: minimum, source: t(cadenceSource[state.source]) })}</p>
      </div>
      <form className="ag-buttons" onSubmit={event => {
        event.preventDefault();
        if (valid && changed && !state.locked) void actions.run("save", () => save(parsed));
      }}>
        <TextField label={t("copilot.work.cadenceInterval")} type="number" min={minimum ?? 1} max={1440} required value={minutes}
          disabled={!!actions.pending || Boolean(state.locked) || (minimum ?? 1) > 1440}
          onChange={event => { setMinutes(event.target.value); setProblem(""); setNotice(""); }}/>
        {state.ownMinutes !== undefined && !state.locked &&
          <Button {...actions.click("reset", () => save(null))}>{t("copilot.work.cadenceReset")}</Button>}
        <Button type="submit" variant="outlined" {...actions.button("save", Boolean(state.locked) || !valid || !changed)}>
          {t("copilot.profile.save")}
        </Button>
      </form>
    </div>
    {state.locked && <p>{t("copilot.profile.locked", { reason: state.locked.reason })}</p>}
    {changed && !valid && <p className="cp-error" role="alert">{t("copilot.work.cadenceRange", { min: minimum ?? 1 })}</p>}
    {preview && <p className="ag-estimate" data-testid="personal-wake-preview">
      {t("copilot.work.cadencePreview", {
        wakes: preview.totalWakesPerMonth,
        spend: displayMoney(preview.estimatedMonthlySpendUsd, "USD"),
      })}
    </p>}
    {notice && <p className="cp-bp-ok" role="status">{notice}</p>}
    {problem && <p className="cp-error" role="alert">{problem}</p>}
  </section>;
}

function MeetingPreparation() {
  const t = useT();
  type Setting = { enabled: boolean; allowed: boolean; version: number; lightweight: boolean; formatVersion: number };
  const [setting, setSetting] = useState<Setting>();
  const [saving, setSaving] = useState(false);
  const [problem, setProblem] = useState("");
  useEffect(() => { void callCapability<Setting>("copilot.meetingprep.settings").then(setSetting, () => {}); }, []);
  if (!setting) return null;
  async function choose(enabled: boolean, format = false) {
    setSaving(true); setProblem("");
    try {
      setSetting(format ? await callCapability<Setting>("copilot.meetingprep.format", { lightweight: enabled, expectedVersion: setting!.formatVersion })
        : await callCapability<Setting>("copilot.meetingprep.configure", { enabled, expectedVersion: setting!.version }));
    }
    catch (error) { setProblem(error instanceof Error ? error.message : String(error)); }
    finally { setSaving(false); }
  }
  return <section className="ag-setting" aria-busy={saving}>
    <h3><Video size={20} aria-hidden/>{t("copilot.work.meetingTitle")}</h3>
    <label className="ag-check"><Checkbox checked={setting.enabled} disabled={saving || !setting.allowed && !setting.enabled}
      onChange={event => void choose(event.target.checked)}/>{t("copilot.work.prepareMeetings")}</label>
    {setting.enabled && <label className="ag-check"><Checkbox checked={setting.lightweight} disabled={saving || !setting.allowed}
      onChange={event => void choose(event.target.checked, true)}/>{t("copilot.work.lightPreparation")}</label>}
    {!setting.allowed && <p>{t("copilot.work.preparationDisabled")}</p>}
    {problem && <p className="cp-error" role="alert">{problem}</p>}
  </section>;
}

export default function AgentPage(props: AppPageProps) {
  return props.route.split("?")[0] === "/chat/agent" ? <PrivateConversation/> : <WorkPage {...props}/>;
}

function WorkPage({ app, files }: AppPageProps) {
  const t = useT();
  const work = useWorkStatus({ ensureAgent: true });
  return <div className="cp-page ag-page">
    <ProductBar app={app}/>
    <main className="ag-main" aria-label={t("copilot.work.title")}>
      <TaskOverview work={work} files={files} includeSchedule/>
    </main>
  </div>;
}

export function TaskOverview({ work, files, includeSchedule }: { work: ReturnType<typeof useWorkStatus>; files: AppPageProps["files"]; includeSchedule?: boolean }) {
  const t = useT();
  const locale = useLocale();
  const modelsConfigured = useModelsConfigured();
  const { agent } = useAgent();
  const { status, error, load } = work;
  const { asked, load: loadAsked } = useAsked(status ? status.agent.id : undefined);
  const actions = usePendingAction();
  const [problem, setProblem] = useState("");
  const act = (key: string, work: () => Promise<unknown>) => actions.run(key, async () => {
    setProblem("");
    try { await work(); } catch (failure) { setProblem(failure instanceof Error ? failure.message : String(failure)); }
    await Promise.all([load(), loadAsked()]);
  });
  const time = (at: number) => displayDateTime(at);
  const waiting = (asked ?? []).filter((request) => request.state === "waiting" && request.mayDecide);
  const listedRequests = waiting.map(request => request.id);
  const changes = usePendingChanges(listedRequests);
  const decide = (id: string, decision: "approve" | "decline") => act(decision + ":" + id, async () => {
    // Deciding through the linked change records the decision and answers the request in one operation.
    const change = changes.items.find(item => item.requestId === id && !item.worktreeId
      && (item.status === "pending" || item.status === "changes_requested"));
    if (!change) return callCapability(requestOperations.decide.id, { id, decision });
    if (decision === "decline") return callCapability(pendingChangeCapabilities.discard, { id: change.id });
    return callCapability(pendingChangeCapabilities.confirm, { id: change.id, fromCard: true });
  });
  const compact = !includeSchedule;
  const agentLabel = agent?.owner?.name
    ? t("workspace.agentAvatar.ownerOf", { agent: agent.name, person: agent.owner.name })
    : status?.agent.label ?? agent?.name ?? "";
  const heldByMonthlyBudget = status?.state === "idle" && status.failures.some(failure => failure.budgetPeriod === "month");

  return <>
      {status === undefined && <LoadingBar label={t("copilot.loading")}/>}
      {status === null && <>
        <p className={modelsConfigured ? "cp-error" : "ag-empty"} role={modelsConfigured ? "alert" : "status"}>{error || t("copilot.work.noAgent")}</p>
        <PendingChangesPanel changes={changes}/>
      </>}
      {status && <>
        <header className="ag-head">
          {agent && <AgentFaceView face={agent.face} seed={agent.id} size={56} state={faceOf[status.state] ?? "idle"} label={agentLabel} still={status.state === "stopped" || status.state === "suspended"}/>}
          <div className="ag-who">
            <h1 className="ag-name">{compact ? status.agent.name : agentLabel}</h1>
            <p className="ag-state" data-state={status.state}>
              <span className="ag-chip">{t(`copilot.work.state.${status.state}`)}</span>
              <span className="ag-reason">{t(heldByMonthlyBudget ? "copilot.work.reason.monthlyBudget" : `copilot.work.reason.${status.state}`, { name: status.agent.name })}</span>
            </p>
            {status.nextWake !== undefined && <p className="ag-next-check">{t("copilot.work.nextCheck", { time: new Intl.DateTimeFormat(locale, { dateStyle: "medium", timeStyle: "short", timeZone: status.hours.timeZone }).format(status.nextWake), zone: status.hours.timeZone })}</p>}
          </div>
          <div className="ag-actions">
            {status.state === "stopped"
              ? <Button variant="outlined" icon={Play} {...actions.button("resume")} onClick={() => act("resume", () => callCapability("copilot.agent.resume"))}>{t("copilot.work.resume")}</Button>
              : <>
                <Button variant="outlined" {...actions.button("wake", !status.proactive.on || status.state === "notConfigured")} onClick={() => act("wake", () => callCapability("copilot.agent.wake"))}>{t("copilot.work.checkNow")}</Button>
                <Button variant="outlined" icon={StopCircle} {...actions.button("stop")} onClick={() => act("stop", () => callCapability("copilot.agent.stop"))}>{t("copilot.work.stop")}</Button>
              </>}
            {!compact && <IconButton icon={Settings} href="#/copilot/agent" label={t("copilot.work.settings")}/>}
          </div>
        </header>
        {problem && <p className="cp-error" role="alert">{problem}</p>}

        <Card className="ag-overview">
          {(!compact || waiting.length > 0) && <section className="ag-section" aria-labelledby="ag-proposals">
            <h2 id="ag-proposals">{t("copilot.work.proposals")}{waiting.length > 0 && <span className="ag-count">{waiting.length}</span>}</h2>
            {waiting.length
              ? <ul className="ag-list">{waiting.map((request) => <Proposal key={request.id} request={request} actions={actions} disabled={changes.loaded === undefined}
                  onAccept={() => decide(request.id, "approve")}
                  onDecline={() => decide(request.id, "decline")}/>)}</ul>
              : <p className="ag-empty">{t("copilot.work.noProposals")}</p>}
          </section>}

          <PendingChangesPanel changes={changes} listedRequests={listedRequests} compact={compact}
            showClear={Boolean(asked && !waiting.length && !status.waiting && !status.current.length && !status.failures.length)}/>

          {status.failures.length > 0 && <section className="ag-section" aria-labelledby="ag-failures">
            <h2 id="ag-failures">{t("copilot.work.failures")}<span className="ag-count">{status.failures.length}</span></h2>
            <ul className="ag-list">{status.failures.map((failure) => <Failure key={failure.id} failure={failure} name={status.agent.name}/>)}</ul>
          </section>}

          {(!compact || status.current.length > 0) && <section className="ag-section" aria-labelledby="ag-now">
            <h2 id="ag-now">{t("copilot.work.now")}{status.current.length > 0 && <span className="ag-count">{status.current.length}</span>}</h2>
            {status.current.length
              ? <ul className="ag-list">{status.current.map((work) => <li key={work.run} className="ag-row"><ProgressActivity size={18} className="cp-spin"/><span className="ag-text"><UserText>{work.prompt}</UserText></span><span className="ag-time">{time(work.startedAt)}</span></li>)}</ul>
              : <p className="ag-empty">{t("copilot.work.nothingNow")}</p>}
          </section>}

          {(!compact || status.outputs.length > 0) && <section className="ag-section" aria-labelledby="ag-outputs">
            <h2 id="ag-outputs">{t("copilot.work.outputs")}{status.outputs.length > 0 && <span className="ag-count">{status.outputs.length}</span>}</h2>
            {status.outputs.length
              ? <ul className="ag-list">{status.outputs.map((entry) => {
                const file = entry.resource?.type === FILE_RESOURCE ? files.find(item => item.id === entry.resource?.id) : undefined;
                const action = capabilityLabel(t, entry.capability, { description: entry.title, input: file });
                const href = hrefOf(entry.resource);
                return <li key={entry.id} className="ag-row">
                  <span className="ag-text">
                    <UserText>{file ? file.name : action}</UserText>
                    <span className="ag-detail">{file && action} {time(entry.at)}</span>
                  </span>
                  {href && <a className="ag-link" href={href}><ExternalLink size={16}/>{t("copilot.work.open")}</a>}
                </li>;
              })}</ul>
              : <p className="ag-empty">{t("copilot.work.noOutputs")}</p>}
          </section>}

          <section className="ag-section ag-setting-row" aria-labelledby="ag-activity">
            <div>
              <h2 id="ag-activity"><History size={20} aria-hidden/>{t("copilot.work.activity")}</h2>
              <p className="ag-empty">{t("copilot.work.activityLead", { agent: status.agent.name })}</p>
            </div>
            <Button icon={ExternalLink} href={`#/agents/activity/${encodeURIComponent(status.agent.id)}`}>{t("copilot.work.activityOpen")}</Button>
          </section>
        </Card>

        {includeSchedule && <ScheduledActions/>}

        <details className="ag-preferences" open={includeSchedule}>
          <summary>{t("copilot.work.preferences")}<ChevronDown size={20} aria-hidden/></summary>
          <Card className="ag-options">
            <section className="ag-setting" aria-labelledby="ag-budget">
              <div className="ag-setting-row">
                <h2 id="ag-budget"><ChartColumn size={20} aria-hidden/>{t("copilot.work.budget")}</h2>
                <p>{t("copilot.work.budgetUsed", { used: status.budget.used, limit: status.budget.limit })}</p>
              </div>
              <div className="ag-meter" role="meter" aria-label={t("copilot.work.budget")} aria-valuemin={0} aria-valuemax={status.budget.limit} aria-valuenow={status.budget.used}>
                <span style={{ width: `${status.budget.limit ? Math.min(100, Math.round(status.budget.used / status.budget.limit * 100)) : 100}%` }}/>
              </div>
            </section>
            <section className="ag-setting" aria-labelledby="ag-settings">
              <div className="ag-setting-row">
                <h2 id="ag-settings"><SlidersHorizontal size={20} aria-hidden/>{t("copilot.work.settingsTitle")}</h2>
                <Button href="#/copilot/agent" icon={Settings}>{t("copilot.work.settings")}</Button>
              </div>
              <p>{t(status.proactive.on ? "copilot.work.proactiveOn" : "copilot.work.proactiveOff")}</p>
              <p>{t(status.hours.source === "calendar" ? "copilot.work.hoursCalendar" : "copilot.work.hoursDefault", {
                hours: status.hours.hours.map((segment) => `${segment.start}–${segment.end}`).join(", "), zone: status.hours.timeZone,
              })}</p>
              {status.wakeSchedule && <p>{t("copilot.work.checkInterval", { interval: repeatIntervalLabel(status.wakeSchedule, locale) })}</p>}
            </section>
            <PersonalWakeCadence onSaved={() => { void load(); }}/>
            <MeetingPreparation/>
            <DailyReport/>
            <ApprovalRule/>
          </Card>
        </details>
      </>}
  </>;
}

// Show the target beside the translated action. A proposal's description can also be generic API prose.
function proposalSubject(request: WorkspaceRequest) {
  if (request.kind === "plan") return;
  const { capability, description, input } = request;
  if (capability === "drive.file.update" && input?.starred === true && description !== capability) return description;
  if (capability === "automation.flow.create" && description !== capability) return description;
  const subject = request.shown?.calendar?.title ?? input?.title ?? input?.name;
  return typeof subject === "string" ? subject : undefined;
}

/**
 * A request the person's agent asked of them (AP3): what it would do, to whom, why, and the request's own page, where
 * the same decision is made with everything it binds shown. Approving here is the same decision as there.
 */
function Proposal({ request, actions, disabled, onAccept, onDecline }: { request: WorkspaceRequest; actions: PendingAction; disabled: boolean; onAccept: () => void; onDecline: () => void }) {
  const t = useT();
  const to = request.shown?.recipients ?? request.shown?.guests ?? [];
  const description = request.description?.split(/(?<=[.!?])\s/)[0];
  const action = request.capability && capabilityLabel(t, request.capability, { input: request.input, description });
  const subject = proposalSubject(request);
  let title = action || description || t("copilot.work.openRequest");
  if (request.kind === "plan") {
    title = request.plan?.title ?? request.description ?? t("workspace.capability.ask_for_plan");
  } else if (request.capability === "automation.flow.run" && request.description?.startsWith("Run ")) {
    // Stored agent proposals carry the flow name in their title. The input only has the flow id.
    title = t("copilot.work.runFlow", { name: request.description.slice(4) });
  }
  const savesFlow = request.capability === "automation.flow.create";
  return <li className="ag-row ag-proposal" data-capability={request.capability ?? request.kind}>
    <div className="ag-text">
      {savesFlow && <span className="ag-flow-label"><Workflow size={18}/>{t("copilot.work.flowSuggestion")}</span>}
      <strong><UserText>{savesFlow && subject ? subject : title}</UserText></strong>
      {!savesFlow && subject && subject !== title && <span className="ag-detail"><UserText>{subject}</UserText></span>}
      {to.length > 0 && <span className="ag-detail">{t("copilot.work.to", { to: to.join(", ") })}</span>}
      {request.kind === "plan" && <span className="ag-detail">{t("copilot.work.planActs", { count: request.plan?.acts.length ?? 0 })}</span>}
      {request.message && <details className="ag-detail">
        <summary>{t("copilot.work.requestNote")}</summary>
        <UserText>{request.message}</UserText>
      </details>}
      {savesFlow && <FlowReview input={request.input}/>}
      {savesFlow && <span className="ag-draft-note"><CirclePause size={16}/>{t("copilot.work.approveDraft")}</span>}
      {!savesFlow && <a className="ag-link" href={requestPage(request.id)}><ExternalLink size={16}/>{t("copilot.work.openRequest")}</a>}
    </div>
    <div className="ag-buttons">
      {savesFlow && <a className="ag-link" href={requestPage(request.id)}><ExternalLink size={16}/>{t("copilot.work.openRequest")}</a>}
      <Button variant="filled" icon={Check} {...actions.button("approve:" + request.id, disabled)} onClick={onAccept}>{t(savesFlow ? "copilot.work.saveDraft" : "copilot.work.accept")}</Button>
      <Button variant="outlined" icon={X} {...actions.button("decline:" + request.id, disabled)} onClick={onDecline}>{t("copilot.work.decline")}</Button>
    </div>
  </li>;
}

function Failure({ failure, name }: { failure: FailureView; name: string }) {
  const t = useT();
  const access = failure.action?.kind === "requestAccess" ? hrefOf(failure.action.resource) : undefined;
  return <li className="ag-row ag-failure">
    <CircleAlert size={18}/>
    <div className="ag-text">
      <strong>{t(`copilot.work.failure.${failure.budgetPeriod === "month" ? "monthlyBudget" : failure.kind}`, { name, subject: failure.subject ?? "" })}</strong>
      <span className="ag-detail">{t("copilot.work.failureCount", { count: failure.count })}{failure.paused ? ` · ${t("copilot.work.paused")}` : ""}</span>
    </div>
    {access && <Button variant="filled" href={access}>{t("copilot.work.askAccess")}</Button>}
    {failure.action?.kind === "tellAdministrator" && <span className="ag-detail">{t("copilot.work.tellAdministrator")}</span>}
  </li>;
}
