import { useFeatureSuite, useModelsConfigured } from "@open-workspace/client-core/account";
import { appById } from "@open-workspace/client-core/apps";
import { callCapability } from "@open-workspace/client-core/capabilities";
import { Dialog } from "@open-workspace/client-core/home/dialogs";
import { useLocale, useT } from "@open-workspace/client-core/i18n";
import { useLiveEvents } from "@open-workspace/client-core/live";
import { displayTimeZone, displayNumber } from "@open-workspace/client-core/localization";
import { displayDateTime } from "@open-workspace/client-core/model";
import { PersonChip } from "@open-workspace/client-core/people/PersonCard";
import { errorText } from "@open-workspace/client-core/shell";
import { Checkbox } from "@open-workspace/client-core/ui/Checkbox";
import { SelectControl } from "@open-workspace/client-core/ui/Select";
import { FEATURE_SUITES } from "@open-workspace/core/feature-suites";
import { groupBusinessEvents } from "@open-workspace/core/groups";
import { conversationRoute } from "@open-workspace/core/navigation";
import { computedField, PROJECT_CAPABILITIES, projectProgressFacts } from "@open-workspace/core/projects";
import type {
  ProjectGate,
  ProjectHealth,
  ProjectPreferences,
  ProjectUpdate,
  ProjectRecord,
} from "@open-workspace/core/projects";
import { useCallback, useEffect, useRef, useState } from "react";
import { projectApi } from "./project-api";
import { projectPeople } from "./project-groups";
import { Intake, Suggestions } from "./ProjectIntake";
import { useProjectPreferences } from "./use-project-preferences";
import { initialWork } from "./use-work";
import "./project-work.css";
import "./collaboration.css";

type FollowRef = NonNullable<ProjectPreferences["follows"]>[number];

export function Follow({
  projectId,
  kind,
  id,
  prefs,
}: FollowRef & { prefs: ReturnType<typeof useProjectPreferences> }) {
  const t = useT();
  const follows = prefs.value?.follows ?? [];
  const selected = follows.find((f) => f.projectId === projectId && f.kind === kind && f.id === id);
  return (
    <>
      <button
        type="button"
        aria-pressed={!!selected}
        disabled={!prefs.value || prefs.busy}
        onClick={() =>
          void prefs.save({
            ...prefs.value,
            follows: selected ? follows.filter((f) => f !== selected) : [...follows, { projectId, kind, id }],
          })
        }
      >
        {t(selected ? "projects.updates.following" : "projects.updates.follow")}
      </button>
      {prefs.error && <small role="alert">{prefs.error}</small>}
    </>
  );
}

type Props = { goal: ProjectRecord; initial?: string; reload(): void };

function Rules(props: Props) {
  const t = useT();
  const [opened, open] = useState(false);
  const count = props.goal.plan?.work?.gates?.length ?? 0;
  const stages = props.goal.plan?.work?.stages;
  if (stages && !stages.some((stage) => stage.id !== "planned")) return null;
  return (
    <details
      className="pd-card pd-rules"
      onToggle={(event) => {
        if (event.currentTarget.open) open(true);
      }}
    >
      <summary>
        {t("projects.updates.rules")}
        {count > 0 && <span> · {displayNumber(count)}</span>}
      </summary>
      {opened && <RuleEditor {...props} />}
    </details>
  );
}

function RuleEditor({ goal, reload, initial }: Props) {
  const t = useT();
  const work = goal.plan?.work ?? initialWork(t);
  const approvals = goal.bindings.filter((b) => b.resource.type === "approvals.request");
  const fields = work.fields.filter((f) => f.kind === "file");
  const tasks = goal.bindings.filter((b) => b.taskSchedule && b.taskSchedule.state !== "dismissed");
  const stages = work.stages.filter((s) => s.id !== "planned");
  const [destination, choose] = useState(initial ?? work.gates?.[0]?.stage);
  const [scope, select] = useState(work.gates?.[0]?.taskId ?? "");
  const stage = stages.find((s) => s.id === destination) ?? stages[0];
  const target = tasks.some((task) => task.resource.id === scope) ? scope : "";
  const [draft, setDraft] = useState<{ version: number; gates: ProjectGate[] }>();
  const gates = draft?.gates ?? work.gates ?? [];
  const configured = new Set(gates.map((g) => g.stage));
  const scopes = new Set(gates.filter((g) => g.stage === stage?.id).map((g) => g.taskId));
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const people = new Map(
    projectPeople(goal).map((person) => [person.userId, person.name || person.email || person.userId]),
  );
  if (!people.has(goal.ownerId)) people.set(goal.ownerId, goal.ownerId);
  if (!stage) return null;
  const rule: ProjectGate = gates.find((g) => g.stage === stage.id && (g.taskId ?? "") === target) ?? {
    stage: stage.id,
    taskId: target || undefined,
  };
  const approval = approvals.find((b) => b.resource.id === rule.approval);
  const general = target && gates.find((g) => g.stage === stage.id && !g.taskId);
  function change(gate: ProjectGate) {
    const next = gates.filter((row) => row.stage !== gate.stage || row.taskId !== gate.taskId);
    if (gate.field || gate.owner || gate.approval || gate.dependencies || gate.from || gate.required?.length)
      next.push(gate);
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
    } catch (reason) {
      setError(errorText(reason));
    } finally {
      setBusy(false);
    }
  }
  return (
    <>
      <p className="pd-note">{t("projects.updates.ruleHint")}</p>
      <div className="pd-target">
        <label className="pr-scope">
          {t("projects.updates.destination")}
          <SelectControl value={stage.id} disabled={!!draft} onChange={(e) => choose(e.target.value)}>
            {stages.map((s) => (
              <option key={s.id} value={s.id}>
                {s.name}
                {configured.has(s.id) ? " ✓" : ""}
              </option>
            ))}
          </SelectControl>
        </label>
        {!!tasks.length && (
          <label className="pr-scope">
            {t("projects.work.onlyTask")}
            <SelectControl value={target} disabled={!!draft} onChange={(e) => select(e.target.value)}>
              <option value="">
                {t("projects.work.allTasks")}
                {scopes.has(undefined) ? " ✓" : ""}
              </option>
              {tasks.map((b) => (
                <option key={b.id} value={b.resource.id}>
                  {b.title}
                  {scopes.has(b.resource.id) ? " ✓" : ""}
                </option>
              ))}
            </SelectControl>
          </label>
        )}
      </div>
      {general && <p className="pd-note">{t("projects.updates.inherit")}</p>}
      <fieldset className="pd-stage" disabled={busy} key={JSON.stringify([stage.id, target])}>
        <legend>
          <span className="pw-dot" data-tone={stage.color} />
          {stage.name}
        </legend>
        <label>
          {t("projects.updates.contact")}
          <SelectControl
            value={rule.owner ?? ""}
            onChange={(e) => change({ ...rule, owner: e.target.value || undefined })}
          >
            <option value="">{t("projects.work.none")}</option>
            {[...people].map(([id, name]) => (
              <option key={id} value={id}>
                {name}
              </option>
            ))}
          </SelectControl>
        </label>
        {(!!fields.length || rule.field) && (
          <label>
            {t("projects.work.file")}
            <SelectControl
              value={rule.field ?? ""}
              onChange={(e) => change({ ...rule, field: e.target.value || undefined })}
            >
              <option value="">{t("projects.work.none")}</option>
              {fields.map((f) => (
                <option key={f.id} value={f.id}>
                  {f.name}
                </option>
              ))}
            </SelectControl>
          </label>
        )}
        {(!!approvals.length || rule.approval) && (
          <label>
            {t("projects.nav.approvals")}
            <SelectControl
              value={rule.approval ?? ""}
              onChange={(e) => change({ ...rule, approval: e.target.value || undefined })}
            >
              <option value="">{t("projects.work.none")}</option>
              {rule.approval && !approval && (
                <option value={rule.approval} disabled>
                  {t("projects.brief.partial")}
                </option>
              )}
              {approvals.map((b) => (
                <option key={b.id} value={b.resource.id}>
                  {b.title}
                </option>
              ))}
            </SelectControl>
          </label>
        )}
        <label>
          {t("projects.work.from")}
          <SelectControl
            value={rule.from ?? ""}
            onChange={(e) => change({ ...rule, from: e.target.value || undefined })}
          >
            <option value="">{t("projects.work.none")}</option>
            {work.stages
              .filter((s) => s.id !== stage.id)
              .map((s) => (
                <option key={s.id} value={s.id}>
                  {s.name}
                </option>
              ))}
          </SelectControl>
        </label>
        <label className="pw-inline">
          <Checkbox
            checked={!!rule.dependencies}
            onChange={(e) => change({ ...rule, dependencies: e.target.checked })}
          />
          {t("projects.updates.predecessors")}
        </label>
        {!!work.fields.length && (
          <details className="pr-conditions" key={target}>
            <summary>
              {t("projects.work.requiredFields")} · {rule.required?.length ?? 0}
            </summary>
            {work.fields
              .filter((f) => !computedField(f.kind))
              .map((f) => (
                <label className="pw-inline" key={f.id}>
                  <Checkbox
                    checked={rule.required?.includes(f.id) ?? false}
                    onChange={(event) =>
                      change({
                        ...rule,
                        required: event.target.checked
                          ? [...(rule.required ?? []), f.id]
                          : rule.required?.filter((id) => id !== f.id),
                      })
                    }
                  />
                  {f.name}
                </label>
              ))}
          </details>
        )}
      </fieldset>
      {error && <p role="alert">{error}</p>}
      {draft && (
        <div className="prj-actions">
          <button
            type="button"
            disabled={busy}
            onClick={() => {
              setDraft(undefined);
              setError("");
            }}
          >
            {t("projects.work.cancel")}
          </button>
          <button type="button" className="primary" disabled={busy} onClick={() => void save()}>
            {t("projects.work.save")}
          </button>
        </div>
      )}
    </>
  );
}

export function RulesDialog({ close, ...props }: Props & { close(): void }) {
  const t = useT();
  return (
    <Dialog title={t("projects.updates.rules")} className="prj-dialog" onClose={close}>
      <div className="pd-card">
        <RuleEditor
          {...props}
          reload={() => {
            props.reload();
            close();
          }}
        />
      </div>
    </Dialog>
  );
}

export function PlanningTools({ goal, reload }: Props) {
  const t = useT();
  const [opened, setOpened] = useState(false);
  if (!goal.canEdit || goal.state !== "active") return null;
  return (
    <div className="pc-planning">
      {goal.canManage && <Rules goal={goal} reload={reload} />}
      {appById("forms") && (
        <details className="pd-card pd-intake" onToggle={(e) => setOpened(e.currentTarget.open)}>
          <summary>{t("projects.updates.forms")}</summary>
          {opened && <Intake goal={goal} reload={reload} />}
        </details>
      )}
    </div>
  );
}

export function ProgressSummary({ goal, reload, risk, ready }: Props & { risk?: string; ready: boolean }) {
  const t = useT(),
    locale = useLocale();
  const prefs = useProjectPreferences("home");
  const [review, setReview] = useState<{ version: number; facts: string; edited: boolean }>();
  const [text, setText] = useState("");
  const [next, setNext] = useState("");
  const [help, setHelp] = useState("");
  const [choice, setChoice] = useState<ProjectHealth | "">("");
  const trigger = useRef<HTMLButtonElement>(null);
  const editor = useRef<HTMLTextAreaElement>(null);
  const restore = useRef(false);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const [expanded, expand] = useState(false);
  const updates = goal.progress?.updates.slice().reverse() ?? [];
  const current = goal.progress?.version ?? 0;
  const pending = new Set(goal.progress?.pending.map((item) => item.taskId));
  const threads = new Map(goal.threads?.map((thread) => [thread.taskId, thread]));
  const sources = new Map<string, string[]>();
  for (const item of goal.progress?.pending ?? []) {
    const thread = threads.get(item.taskId);
    if (!thread || !item.message) continue;
    const urls = sources.get(item.taskId) ?? [];
    urls.push("#" + conversationRoute(thread.conversation, thread.root, item.message));
    sources.set(item.taskId, urls);
  }
  const references = goal.bindings.filter((b) => b.resource.type === "todos.item" && pending.has(b.resource.id));
  const [included, include] = useState<string[]>([]);
  const writing = !!review;
  const configured = useModelsConfigured();
  const assistant = useFeatureSuite(FEATURE_SUITES.aiAssistant) && configured;
  const manager = goal.canManage && goal.state === "active";
  const facts = projectProgressFacts(goal);
  const fingerprint = JSON.stringify(facts);
  const warning = risk || (facts.overdue ? t("projects.collab.late", { count: facts.overdue }) : undefined);
  const previous = updates[0]?.health ?? "onTrack";
  const closing = facts.open === 0 && facts.finished > 0;
  const reviewHealth = previous === "onTrack" ? !!warning : closing && !warning;
  const health = choice || (reviewHealth ? "" : previous);
  const since = t("projects.collab.since", { done: facts.finished });
  const automatic =
    t("projects.collab.facts", {
      done: facts.completed,
      total: facts.completed + facts.open,
      open: facts.open,
      late: facts.overdue,
    }) +
    (facts.waiting ? "\n" + t("projects.collab.waiting", { count: facts.waiting }) : "") +
    (updates.length ? "\n" + since : "");
  const stale = review && (review.version !== current || review.facts !== fingerprint);

  useEffect(() => {
    if (writing) editor.current?.focus();
    else if (restore.current) trigger.current?.focus();
    restore.current = false;
  }, [writing]);

  function edit() {
    if (!review?.edited) setText(automatic);
    if (!review) {
      setChoice("");
      include([...pending]);
    } else {
      // New submissions need a fresh decision. Keep the manager's wording and previous choices.
      include(included.filter((id) => pending.has(id)));
    }
    setReview({ version: current, facts: fingerprint, edited: !!review?.edited });
    setError("");
  }

  function close() {
    restore.current = true;
    setReview(undefined);
    setText("");
    setNext("");
    setHelp("");
    setError("");
  }

  async function run(assistant: boolean) {
    if (busy || !review || stale || !ready) return;
    const { version } = review;
    setBusy(true);
    setError("");
    try {
      if (assistant) {
        const result = await callCapability<{ text: string }>(PROJECT_CAPABILITIES.progressDraft, {
          projectId: goal.id,
          version,
        });
        setText(result.text);
      } else {
        if (!health) return;
        // Tasks can change without advancing the progress version, including across a disconnected tab.
        const latest = await projectApi.getGoal(goal.id, displayTimeZone());
        if (latest.progress?.version !== version || JSON.stringify(projectProgressFacts(latest)) !== review.facts) {
          setError(t("projects.work.unsaved"));
          reload();
          return;
        }
        await projectApi.progress({
          action: "publish",
          projectId: goal.id,
          version,
          text,
          next,
          help,
          health,
          tasks: included,
          confirm: true,
        });
        close();
        reload();
      }
    } catch (reason) {
      setError(errorText(reason));
    } finally {
      setBusy(false);
    }
  }
  return (
    <>
      <section className="pd-card pd-updates">
        <header className="prj-bar">
          <strong>{t("projects.collab.progress")}</strong>
          <div className="prj-actions">
            <Follow prefs={prefs} projectId={goal.id} kind="project" id={goal.id} />
            {manager && !writing && (
              <button type="button" ref={trigger} className="pc-share" onClick={edit}>
                {t("projects.updates.compose")}
              </button>
            )}
          </div>
        </header>
        {!writing && (
          <div className="pc-live" aria-live="polite">
            <p>{updates.length ? since : t("projects.collab.auto")}</p>
          </div>
        )}
        {manager && references.length > 0 && (
          <small className="pc-pending">
            {t("projects.pulse.pending")} · {displayNumber(references.length)}
          </small>
        )}
        {manager &&
          references.map((b) => (
            <div className="pc-reference" key={b.id}>
              {writing && (
                <Checkbox
                  checked={included.includes(b.resource.id)}
                  aria-label={b.title || b.resource.id}
                  disabled={busy}
                  onChange={(e) =>
                    include(
                      e.target.checked ? [...included, b.resource.id] : included.filter((id) => id !== b.resource.id),
                    )
                  }
                />
              )}
              <a
                href={
                  "#/projects/p/" +
                  encodeURIComponent(goal.id) +
                  "?section=progress&task=" +
                  encodeURIComponent(b.resource.id)
                }
              >
                {b.title}
              </a>
              {sources.get(b.resource.id)?.map((href, index) => (
                <a key={href + index} href={href} className="pc-original">
                  {t("projects.communication.open")}
                  {index > 0 && " " + displayNumber(index + 1)}
                </a>
              ))}
            </div>
          ))}
        {writing && manager && (
          <div className="pw-stack">
            <p className="pd-note">{t("projects.collab.audience")}</p>
            {stale && (
              <div className="pc-stale pc-warning" aria-live="polite">
                <div>
                  <p>{t("projects.collab.changed")}</p>
                  <small>{automatic}</small>
                  <small>
                    {t("projects.collab.openBreakdown", {
                      high: facts.highPriorityOpen,
                      parents: facts.parentsWithOpenChildren,
                    })}
                  </small>
                </div>
                <button type="button" disabled={busy} onClick={edit}>
                  {t("projects.panel.refresh")}
                </button>
              </div>
            )}
            <textarea
              ref={editor}
              rows={4}
              maxLength={4000}
              disabled={busy}
              value={text}
              onChange={(e) => {
                setText(e.target.value);
                setReview({ ...review, edited: true });
              }}
              placeholder={t("projects.collab.progress")}
              aria-label={t("projects.collab.progress")}
            />
            {assistant && (!review.edited || !text) && (
              <button
                type="button"
                className="text-button"
                disabled={busy || stale || !ready}
                onClick={() => void run(true)}
              >
                {t(busy ? "projects.loading" : "projects.collab.assist")}
              </button>
            )}
            <details className="pd-extra">
              <summary>
                {t("projects.summary.next")} · {t("projects.updates.help")}
              </summary>
              <input
                value={next}
                disabled={busy}
                onChange={(e) => setNext(e.target.value)}
                maxLength={4000}
                aria-label={t("projects.summary.next")}
                placeholder={t("projects.summary.next")}
              />
              <input
                value={help}
                disabled={busy}
                onChange={(e) => setHelp(e.target.value)}
                maxLength={4000}
                aria-label={t("projects.updates.help")}
                placeholder={t("projects.updates.help")}
              />
            </details>
            {warning && (
              // oxlint-disable-next-line jsx-a11y/prefer-tag-over-role -- The review warning combines the status title with a separate localized paragraph. Output only permits phrasing content.
              <div className="pc-warning" role="status">
                <strong>{t("projects.collab.reviewRisk")}</strong>
                <p dir="auto">{warning}</p>
              </div>
            )}
            <div className="prj-actions">
              <SelectControl
                disabled={busy}
                value={health}
                aria-label={t("projects.updates.health")}
                onChange={(e) => setChoice(e.target.value as ProjectHealth)}
              >
                {!health && (
                  <option value="" disabled>
                    {t("projects.collab.chooseHealth")}
                  </option>
                )}
                {["onTrack", "atRisk", "offTrack"].map((key) => (
                  <option key={key} value={key}>
                    {t(`projects.updates.${key}`)}
                  </option>
                ))}
              </SelectControl>
              <button type="button" disabled={busy} onClick={close}>
                {t("projects.work.cancel")}
              </button>
              <button
                type="button"
                className="primary"
                disabled={busy || !text.trim() || stale || !health || !ready}
                onClick={() => void run(false)}
              >
                {t("projects.collab.publish")}
              </button>
            </div>
            {error && <p role="alert">{error}</p>}
          </div>
        )}
        {updates.length > 0 && <div className="pc-shared">{t("projects.collab.shared")}</div>}
        {updates.slice(0, expanded ? undefined : 1).map((update) => (
          <article key={update.id}>
            <small>
              <b className="pd-health" data-health={update.health}>
                {t(`projects.updates.${update.health}`)}
              </b>
              <PersonChip
                id={update.author}
                name={projectPeople(goal).find((p) => p.userId === update.author)?.name || t("projects.summary.member")}
                size={20}
                defer
              />
              <time dateTime={update.at}>{displayDateTime(Date.parse(update.at), locale)}</time>
            </small>
            <p dir="auto">{update.text}</p>
            {update.next && (
              <p dir="auto">
                <strong>{t("projects.summary.next")}</strong> · {update.next}
              </p>
            )}
            {update.help && (
              <p dir="auto">
                <strong>{t("projects.updates.help")}</strong> · {update.help}
              </p>
            )}
          </article>
        ))}
        {updates.length > 1 && (
          <button type="button" className="text-button" aria-expanded={expanded} onClick={() => expand(!expanded)}>
            {t(expanded ? "projects.collab.latest" : "projects.collab.all")}
          </button>
        )}
      </section>
      {goal.canEdit && <Suggestions goal={goal} reload={reload} />}
    </>
  );
}

// A reader of publications never receives a ProjectRecord or any editable controls.
export function PublishedProgress({ projectId }: { projectId: string }) {
  const t = useT(),
    locale = useLocale();
  const [revision, refresh] = useState(0);
  const [result, setResult] = useState<{ title: string; updates: Omit<ProjectUpdate, "author">[] } | null>();
  const revalidate = useCallback(() => refresh((n) => n + 1), []);
  useLiveEvents(
    ["authorization.access.changed", groupBusinessEvents.groupMemberChanged.type, "projects.project.*"],
    revalidate,
    revalidate,
  );
  useEffect(() => {
    window.addEventListener("focus", revalidate);
    return () => window.removeEventListener("focus", revalidate);
  }, [revalidate]);
  useEffect(() => {
    const controller = new AbortController();
    const { signal } = controller;
    void callCapability<NonNullable<typeof result>>(PROJECT_CAPABILITIES.progressGet, { projectId }, { signal }).then(
      (value) => {
        if (!signal.aborted) setResult(value);
      },
      () => {
        if (!signal.aborted) setResult(null);
      },
    );
    return () => controller.abort();
  }, [projectId, revision]);
  if (result === undefined) return null;
  if (!result)
    return (
      <p className="dc-error" role="alert">
        {t("projects.panel.unavailable")}
      </p>
    );
  return (
    <section className="pc-public pd-card">
      <small>{t("projects.collab.only")}</small>
      <h1>{result.title}</h1>
      {!result.updates.length && <p>{t("projects.updates.noUpdates")}</p>}
      {result.updates
        .slice()
        .reverse()
        .map((update) => (
          <article key={update.id}>
            <b className="pd-health" data-health={update.health}>
              {t(`projects.updates.${update.health}`)}
            </b>
            <small>{displayDateTime(Date.parse(update.at), locale)}</small>
            <p dir="auto">{update.text}</p>
            {update.next && (
              <p dir="auto">
                <strong>{t("projects.summary.next")}</strong> · {update.next}
              </p>
            )}
            {update.help && (
              <p dir="auto">
                <strong>{t("projects.updates.help")}</strong> · {update.help}
              </p>
            )}
          </article>
        ))}
    </section>
  );
}
