import { useState } from "react";
import { appById } from "@open-workspace/client-core/apps";
import { displayNumber } from "@open-workspace/client-core/localization";
import { useT } from "@open-workspace/client-core/i18n";
import { errorText } from "@open-workspace/client-core/shell";
import { Checkbox } from "@open-workspace/client-core/ui/Checkbox";
import { SelectControl } from "@open-workspace/client-core/ui/Select";
import type { ProjectGate, ProjectRecord } from "@open-workspace/core/projects";
import { projectApi } from "./project-api";
import { useProjectPreferences } from "./use-project-preferences";
import { initialWork } from "./use-work";
import { useApprovalRows } from "./ProjectApprovals";
import { Follow, UpdateFeed } from "./ProjectUpdates";
import { Intake, ProposedTask, Suggestions } from "./ProjectIntake";

type Props = { goal: ProjectRecord; reload(): void };

function Rules(props: Props) {
  const t = useT();
  const [opened, open] = useState(false);
  const count = props.goal.plan?.work?.gates?.length ?? 0;
  const stages = props.goal.plan?.work?.stages;
  if (stages && !stages.some(stage => stage.id !== "planned")) return null;
  return <details className="pd-card pd-rules" onToggle={event => { if (event.currentTarget.open) open(true); }}>
    <summary>{t("projects.delivery.rules")}{count > 0 && <span> · {displayNumber(count)}</span>}</summary>
    {opened && <RuleEditor {...props}/>}
  </details>;
}

function RuleEditor({ goal, reload }: Props) {
  const t = useT();
  const work = goal.plan?.work ?? initialWork(t);
  const approvals = goal.bindings.filter(b => b.resource.type === "approvals.request");
  const fields = work.fields.filter(f => f.kind === "file");
  const tasks = goal.bindings.filter(b => b.taskSchedule && b.taskSchedule.state !== "dismissed");
  const stages = work.stages.filter(s => s.id !== "planned");
  const [destination, choose] = useState(work.gates?.[0]?.stage);
  const [scope, select] = useState(work.gates?.[0]?.taskId ?? "");
  const stage = stages.find(s => s.id === destination) ?? stages[0];
  const target = tasks.some(task => task.resource.id === scope) ? scope : "";
  const [draft, setDraft] = useState<{ version: number; gates: ProjectGate[] }>();
  const gates = draft?.gates ?? work.gates ?? [];
  const configured = new Set(gates.map(g => g.stage));
  const scopes = new Set(gates.filter(g => g.stage === stage?.id).map(g => g.taskId));
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const people = new Map(goal.participants.map(person => [person.userId, person.name || person.email || person.userId]));
  if (!people.has(goal.ownerId)) people.set(goal.ownerId, goal.ownerId);
  if (!stage) return null;
  const rule: ProjectGate = gates.find(g => g.stage === stage.id && (g.taskId ?? "") === target)
    ?? { stage: stage.id, taskId: target || undefined };
  const approval = approvals.find(b => b.resource.id === rule.approval);
  const general = target && gates.find(g => g.stage === stage.id && !g.taskId);
  function change(gate: ProjectGate) {
    const next = gates.filter(row => row.stage !== gate.stage || row.taskId !== gate.taskId);
    if (gate.field || gate.owner || gate.approval || gate.dependencies || gate.from || gate.required?.length) next.push(gate);
    setDraft({ version: draft?.version ?? goal.version, gates: next });
  }
  async function save() {
    if (!draft || busy) return;
    setBusy(true);
    setError("");
    try {
      await projectApi.updateGoal({ projectId: goal.id, expectedVersion: draft.version, work: { ...work, gates } });
      setDraft(undefined);
      reload();
    } catch (reason) { setError(errorText(reason)); }
    finally { setBusy(false); }
  }
  return <>
    <p className="pd-note">{t("projects.delivery.ruleHint")}</p>
    <div className="pd-target">
      <label className="pr-scope">{t("projects.delivery.destination")}
        <SelectControl value={stage.id} disabled={!!draft} onChange={e => choose(e.target.value)}>
          {stages.map(s => <option key={s.id} value={s.id}>{s.name}{configured.has(s.id) ? " ✓" : ""}</option>)}
        </SelectControl>
      </label>
      {!!tasks.length && <label className="pr-scope">{t("projects.work.onlyTask")}
        <SelectControl value={target} disabled={!!draft} onChange={e => select(e.target.value)}>
          <option value="">{t("projects.work.allTasks")}{scopes.has(undefined) ? " ✓" : ""}</option>
          {tasks.map(b => <option key={b.id} value={b.resource.id}>{b.title}{scopes.has(b.resource.id) ? " ✓" : ""}</option>)}
        </SelectControl>
      </label>}
    </div>
    {general && <p className="pd-note">{t("projects.delivery.inherit")}</p>}
    <fieldset className="pd-stage" disabled={busy} key={JSON.stringify([stage.id, target])}>
      <legend><span className="pw-dot" data-tone={stage.color}/>{stage.name}</legend>
      <label>{t("projects.delivery.contact")}
        <SelectControl value={rule.owner ?? ""} onChange={e => change({ ...rule, owner: e.target.value || undefined })}>
          <option value="">{t("projects.work.none")}</option>
          {[...people].map(([id, name]) => <option key={id} value={id}>{name}</option>)}
        </SelectControl>
      </label>
      {(!!fields.length || rule.field) && <label>{t("projects.work.file")}
        <SelectControl value={rule.field ?? ""} onChange={e => change({ ...rule, field: e.target.value || undefined })}>
          <option value="">{t("projects.work.none")}</option>
          {fields.map(f => <option key={f.id} value={f.id}>{f.name}</option>)}
        </SelectControl>
      </label>}
      {(!!approvals.length || rule.approval) && <label>{t("projects.nav.approvals")}
        <SelectControl value={rule.approval ?? ""} onChange={e => change({ ...rule, approval: e.target.value || undefined })}>
          <option value="">{t("projects.work.none")}</option>
          {rule.approval && !approval && <option value={rule.approval} disabled>{t("projects.brief.partial")}</option>}
          {approvals.map(b => <option key={b.id} value={b.resource.id}>{b.title}</option>)}
        </SelectControl>
      </label>}
      <label>{t("projects.work.from")}
        <SelectControl value={rule.from ?? ""} onChange={e => change({ ...rule, from: e.target.value || undefined })}>
          <option value="">{t("projects.work.none")}</option>
          {work.stages.filter(s => s.id !== stage.id).map(s => <option key={s.id} value={s.id}>{s.name}</option>)}
        </SelectControl>
      </label>
      <label className="pw-inline"><Checkbox checked={!!rule.dependencies} onChange={e => change({ ...rule, dependencies: e.target.checked })}/>{t("projects.delivery.predecessors")}</label>
      {!!work.fields.length && <details className="pr-conditions" key={target}><summary>{t("projects.work.requiredFields")} · {rule.required?.length ?? 0}</summary>
        {work.fields.map(f => <label className="pw-inline" key={f.id}><Checkbox checked={rule.required?.includes(f.id) ?? false}
          onChange={event => change({ ...rule, required: event.target.checked ? [...rule.required ?? [], f.id] : rule.required?.filter(id => id !== f.id) })}/>{f.name}</label>)}
      </details>}
    </fieldset>
    {error && <p role="alert">{error}</p>}
    {draft && <div className="prj-actions">
      <button type="button" disabled={busy} onClick={() => { setDraft(undefined); setError(""); }}>{t("projects.work.cancel")}</button>
      <button type="button" className="primary" disabled={busy} onClick={() => void save()}>{t("projects.work.save")}</button>
    </div>}
  </>;
}

function ApprovalLinks({ goal, reload, prefs }: Props & { prefs: ReturnType<typeof useProjectPreferences> }) {
  const t = useT();
  const [rows] = useApprovalRows(goal);
  const approvals = rows?.flatMap(row => row.request ? [row.request] : []) ?? [];
  if (!approvals.length) return null;
  return <section className="pd-card">
    <header className="prj-bar"><h2>{t("projects.nav.approvals")}</h2></header>
    {approvals.map(r => <div className="prj-bar" key={r.id}>
      <a href={"#/projects/p/" + encodeURIComponent(goal.id) + "?section=approvals"}><bdi>{r.title}</bdi> · {t(`projects.approval.state.${r.status}`)}</a>
      <Follow prefs={prefs} projectId={goal.id} kind="approval" id={r.id}/>
      {r.status === "returned" && goal.canEdit && goal.state === "active" && <details>
        <summary>{t("projects.summary.action")}</summary>
        <ProposedTask goal={goal} reload={reload} item={{ quote: r.title, title: t("projects.summary.action") + " · " + r.title,
          href: "#/projects/p/" + encodeURIComponent(goal.id) + "?section=approvals", source: { type: "approvals.request", id: r.id } }}/>
      </details>}
    </div>)}
  </section>;
}

export function ProjectDelivery({ goal, reload }: Props) {
  const t = useT();
  const prefs = useProjectPreferences("home");
  const [opened, setOpened] = useState(false);
  return <div className="pd-delivery">
    <div className="pd-stream">
      <section className="pd-card"><UpdateFeed goal={goal} reload={reload} prefs={prefs}/></section>
      {goal.canManage && goal.state === "active" && <Rules goal={goal} reload={reload}/>}
    </div>
    <div className="pd-stream">
      <Suggestions goal={goal} reload={reload}/>
      {goal.bindings.some(b => b.resource.type === "approvals.request") && <ApprovalLinks goal={goal} reload={reload} prefs={prefs}/>}
      {goal.canEdit && goal.state === "active" && appById("forms") && <details className="pd-card pd-intake" onToggle={e => setOpened(e.currentTarget.open)}>
        <summary>{t("projects.delivery.forms")}</summary>
        {opened && <Intake goal={goal} reload={reload}/>}
      </details>}
    </div>
  </div>;
}
