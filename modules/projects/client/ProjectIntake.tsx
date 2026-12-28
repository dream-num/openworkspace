import { useFeatureSuite, useModelsConfigured } from "@open-workspace/client-core/account";
import { appById } from "@open-workspace/client-core/apps";
import { callCapability } from "@open-workspace/client-core/capabilities";
import { useLocale, useT } from "@open-workspace/client-core/i18n";
import { displayTimeZone } from "@open-workspace/client-core/localization";
import { displayDate } from "@open-workspace/client-core/model";
import { errorText } from "@open-workspace/client-core/shell";
import { Checkbox } from "@open-workspace/client-core/ui/Checkbox";
import { scheduleLoad } from "@open-workspace/client-core/ui/lifecycle";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { SelectControl } from "@open-workspace/client-core/ui/Select";
import { LocalDateField } from "@open-workspace/client-core/ui/TextField";
import { FEATURE_SUITES } from "@open-workspace/core/feature-suites";
import { PROJECT_RESOURCE_TYPE, PROJECT_CAPABILITIES, PROJECT_INTAKE_EVENT } from "@open-workspace/core/projects";
import type { ProjectActionSource, ProjectRecord } from "@open-workspace/core/projects";
import { addDays, calendarDays } from "@open-workspace/intl/time";
import { useEffect, useState } from "react";
import { projectApi } from "./project-api";
import { projectPeople } from "./project-groups";
import { createProjectTask, projectRetention, sourceBinding } from "./project-sources";
import { useCurrentProjectPreferences } from "./use-project-preferences";

type Props = { goal: ProjectRecord; reload(): void };
type Suggestion = { title: string; href: string; quote: string; source?: ProjectActionSource };
type Form = { id: string; role: string; title: string };
type ResponsePage = { responses: { id: string; answers: Record<string, unknown> }[]; total: number };

export function ProposedTask({ goal, item, reload }: Props & { item: Suggestion }) {
  const t = useT();
  const [title, setTitle] = useState(item.title.slice(0, 200));
  const [assignee, assign] = useState("");
  const [date, setDate] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [saved, setSaved] = useState("");
  const [split, setSplit] = useState(false);
  const origin = item.source;
  const exists =
    origin &&
    !split &&
    goal.bindings.find((b) => {
      const source = b.taskSchedule?.source;
      return (
        source?.type === origin.type &&
        source.id === origin.id &&
        source.anchor?.kind === origin.anchor?.kind &&
        b.taskSchedule?.state !== "dismissed" &&
        source.anchor?.id === origin.anchor?.id &&
        source.anchor?.at === origin.anchor?.at &&
        source.anchor?.thread === origin.anchor?.thread
      );
    });
  async function create() {
    if (!goal.scheduleId || busy) return;
    setBusy(true);
    setError("");
    try {
      const result = await createProjectTask(
        title.trim(),
        goal.scheduleId,
        assignee,
        false,
        date || undefined,
        undefined,
        item.source,
        !!origin && !split,
      );
      setSaved(result.href);
      reload();
    } catch (reason) {
      setError(errorText(reason));
    } finally {
      setBusy(false);
    }
  }
  return (
    <article className="pw-stack">
      <a href={item.href} dir="auto">
        {item.quote}
      </a>
      {saved ? (
        <a href={saved}>{t("projects.plan.taskOpen")}</a>
      ) : (
        <>
          <input
            value={title}
            maxLength={200}
            aria-label={t("projects.work.title")}
            onChange={(e) => setTitle(e.target.value)}
          />
          <div className="pw-inline pw-wrap">
            <SelectControl
              aria-label={t("projects.work.owner")}
              value={assignee}
              onChange={(e) => assign(e.target.value)}
            >
              <option value="">{t("projects.work.owner")}</option>
              {projectPeople(goal).map((p) => (
                <option key={p.userId} value={p.userId}>
                  {p.name || p.email || p.userId}
                </option>
              ))}
            </SelectControl>
            <LocalDateField
              type="date"
              aria-label={t("projects.work.due")}
              value={date}
              onChange={(e) => setDate(e.target.value)}
            />
          </div>
          {exists ? (
            <div className="pw-inline">
              <a href={"#/tasks/item/" + encodeURIComponent(exists.resource.id)}>{t("projects.plan.taskOpen")}</a>
              <button type="button" onClick={() => setSplit(true)}>
                {t("projects.pulse.split")}
              </button>
            </div>
          ) : (
            <button
              type="button"
              className="primary"
              disabled={busy || !title.trim() || !goal.scheduleId}
              onClick={() => void create()}
            >
              {t("projects.work.addTask")}
            </button>
          )}
        </>
      )}
      {error && <p role="alert">{error}</p>}
    </article>
  );
}

function WeeklySchedule({ goal, assistant }: { goal: ProjectRecord; assistant: boolean }) {
  const t = useT(),
    locale = useLocale();
  const zone = displayTimeZone();
  const [link, setLink] = useState("");
  const [error, setError] = useState("");
  const [busy, pending] = useState(false);
  const [day, weekday] = useState("5");
  const [hour, time] = useState("15");
  const [useModel, allow] = useState(false);
  // Render weekday and hour labels in the viewer's locale. Studio owns the actual schedule.
  const days = calendarDays(zone);
  const label = (weekday: number, hour: number, options: Intl.DateTimeFormatOptions) =>
    displayDate(days.start(addDays("2027-01-03", weekday)) + hour * 3600000, locale, options);
  async function draft() {
    if (busy || link) return;
    pending(true);
    setError("");
    try {
      const title = goal.title.slice(0, 80) + " · " + t("projects.updates.weekly");
      const created = await callCapability<{ id: string }>("automation.flow.create", {
        definition: {
          document: {
            dsl: "1.0.0",
            namespace: "default",
            name: "weekly-" + crypto.randomUUID(),
            version: "1.0.0",
            title,
            metadata: { schedule: { timeZone: zone } },
          },
          schedule: { cron: "0 " + hour + " * * " + day },
          do: [
            {
              progress: {
                call: PROJECT_CAPABILITIES.reportGenerate + ":1@default",
                with: {
                  projectId: goal.id,
                  format: "doc",
                  purpose: "progress",
                  weekly: true,
                  useModel: assistant && useModel,
                },
              },
            },
          ],
        },
      });
      // An unpublished personal draft cannot grant the project access to the creator's reports.
      setLink("#/flows/f/" + encodeURIComponent(created.id));
    } catch (reason) {
      setError(errorText(reason));
    } finally {
      pending(false);
    }
  }
  return (
    <details className="pr-weekly">
      <summary>
        {t("projects.plan.dates")} · {t("projects.updates.weekly")}
      </summary>
      <div className="pw-stack">
        <div className="pw-inline">
          <SelectControl
            disabled={busy || !!link}
            value={day}
            aria-label={t("projects.work.due")}
            onChange={(e) => weekday(e.target.value)}
          >
            {[1, 2, 3, 4, 5, 6, 0].map((n) => (
              <option key={n} value={n}>
                {label(n, 12, { weekday: "long" })}
              </option>
            ))}
          </SelectControl>
          <SelectControl
            disabled={busy || !!link}
            value={hour}
            aria-label={t("projects.plan.timing")}
            onChange={(e) => time(e.target.value)}
          >
            {Array.from({ length: 24 }, (_, h) => (
              <option key={h} value={h}>
                {label(0, h, { hour: "numeric", minute: "2-digit" })}
              </option>
            ))}
          </SelectControl>
          <small>{zone}</small>
        </div>
        {assistant && (
          <label className="pw-inline">
            <Checkbox checked={useModel} disabled={busy || !!link} onChange={(e) => allow(e.target.checked)} />
            {t("projects.head.manual")}
          </label>
        )}
        {link ? (
          <a href={link}>{t("projects.panel.studio")}</a>
        ) : (
          <button type="button" disabled={busy} onClick={() => void draft()}>
            {t("projects.updates.flow")}
          </button>
        )}
        {error && <small role="alert">{error}</small>}
      </div>
    </details>
  );
}

export function Suggestions({ goal, reload }: Props) {
  const t = useT();
  const configured = useModelsConfigured();
  const assistant = useFeatureSuite(FEATURE_SUITES.aiAssistant) && configured;
  const flows = useFeatureSuite(FEATURE_SUITES.automationFlows) && appById("flows");
  const retention = projectRetention(goal);
  const [showAll, expand] = useState(false);
  const [source, setSource] = useState("");
  const [items, setItems] = useState<Suggestion[]>();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [report, setReport] = useState<Awaited<ReturnType<typeof projectApi.generateReport>>>();
  const open = goal.bindings.filter((b) => b.taskSchedule?.state === "open");
  const incomplete = new Set(open.map((b) => b.resource.id));
  const blocked = new Set(goal.plan?.dependencies.filter((d) => incomplete.has(d.before)).map((d) => d.after));
  const delayed = open.filter((b) => b.taskSchedule?.overdue || blocked.has(b.resource.id));
  const latest = goal.progress?.updates.at(-1);
  // A past status alone is not an instruction to create another task.
  const followUp = latest?.next || latest?.help;
  const concern =
    latest && latest.health !== "onTrack" && followUp && goal.state === "active"
      ? { update: latest, title: followUp }
      : undefined;
  async function run(weekly: boolean) {
    if (busy) return;
    setBusy(true);
    setError("");
    try {
      if (weekly) {
        setReport(
          await projectApi.generateReport({
            projectId: goal.id,
            format: "doc",
            useModel: assistant,
            purpose: "progress",
            weekly: true,
          }),
        );
        reload();
      } else {
        setItems(undefined);
        const match = /#\/meet\/minutes\/([^/?#]+)/.exec(source);
        const summary = match ? decodeURIComponent(match[1]) : source.trim() || undefined;
        const result = await callCapability<{ actions: Suggestion[] }>(PROJECT_CAPABILITIES.actions, {
          projectId: goal.id,
          summary,
        });
        setItems(result.actions);
      }
    } catch (reason) {
      setError(errorText(reason));
    } finally {
      setBusy(false);
    }
  }
  if (!delayed.length && !concern && goal.state !== "active") return null;
  return (
    <section className="pd-card pc-follow">
      {(delayed.length > 0 || concern) && (
        <header className="prj-bar">
          <h2>{t("projects.updates.attention")}</h2>
        </header>
      )}
      {delayed.slice(0, showAll ? undefined : 5).map((b) => (
        <p key={b.id} className="pd-task">
          <a
            dir="auto"
            href={
              "#/projects/p/" +
              encodeURIComponent(goal.id) +
              "?section=progress&task=" +
              encodeURIComponent(b.resource.id)
            }
          >
            {b.title}
          </a>
          <small>{t(b.taskSchedule?.overdue ? "projects.work.late" : "projects.plan.blocked")}</small>
        </p>
      ))}
      {!showAll && delayed.length > 5 && (
        <button className="text-button" type="button" onClick={() => expand(true)}>
          {t("projects.work.more")}
        </button>
      )}
      {concern?.update.help && <p dir="auto">{concern.update.help}</p>}
      {goal.canEdit && goal.state === "active" && (
        <div className="pw-stack">
          {concern && (
            <details>
              <summary>{t("projects.summary.action")}</summary>
              <ProposedTask
                key={concern.update.id}
                goal={goal}
                reload={reload}
                item={{
                  title: concern.title,
                  quote: concern.update.text,
                  href: "#/projects/p/" + encodeURIComponent(goal.id) + "?section=overview",
                  source: {
                    type: PROJECT_RESOURCE_TYPE,
                    id: goal.id,
                    anchor: { kind: "update", id: concern.update.id },
                  },
                }}
              />
            </details>
          )}
          <details className="pd-tool">
            <summary>{t("projects.updates.weekly")}</summary>
            <div className="pw-stack">
              {!assistant && <small>{t("projects.head.template")}</small>}
              {retention && <small>{t(retention.message)}</small>}
              <button type="button" className="primary" disabled={busy} onClick={() => void run(true)}>
                {t("projects.updates.weekly")}
              </button>
              {report && (
                <p>
                  <a href={report.href}>{t("projects.head.open")}</a> ·{" "}
                  {t(
                    !assistant
                      ? "projects.head.templateResult"
                      : report.modelFallback
                        ? "projects.head.fallback"
                        : "projects.head.aiResult",
                  )}
                </p>
              )}
              {flows && <WeeklySchedule goal={goal} assistant={assistant} />}
            </div>
          </details>
          {assistant && (
            <details className="pd-tool">
              <summary>{t("projects.updates.suggest")}</summary>
              <div className="pw-stack">
                <small>{t("projects.updates.sources")}</small>
                <input
                  aria-label={t("projects.updates.minutes")}
                  placeholder={t("projects.updates.minutes")}
                  value={source}
                  onChange={(e) => {
                    setSource(e.target.value);
                    setItems(undefined);
                  }}
                  disabled={busy}
                />
                <button type="button" disabled={busy} onClick={() => void run(false)}>
                  {t("projects.updates.suggest")}
                </button>
                {items?.map((item) => (
                  <ProposedTask key={item.href + item.title} goal={goal} item={item} reload={reload} />
                ))}
                {items && !items.length && <p>{t("projects.summary.noAction")}</p>}
              </div>
            </details>
          )}
          {busy && <LoadingBar label={t("projects.loading")} />}
          {error && <p role="alert">{error}</p>}
        </div>
      )}
    </section>
  );
}

export function Intake({ goal, reload }: Props) {
  const t = useT();
  const flows = useFeatureSuite(FEATURE_SUITES.automationFlows) && appById("flows");
  const [forms, setForms] = useState<Form[]>();
  const [id, select] = useState("");
  const [offset, page] = useState(0);
  const [data, setData] = useState<ResponsePage>();
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const [link, setLink] = useState("");
  const form = forms?.find((f) => f.id === id);
  const prefs = useCurrentProjectPreferences();
  const today = calendarDays(displayTimeZone()).today;
  useEffect(() => {
    const controller = new AbortController();
    void callCapability<{ forms: Form[] }>("forms.form.list", {}, { signal: controller.signal }).then(
      (result) => setForms(result.forms.filter((f) => f.role !== "respondent")),
      (reason) => {
        if (!controller.signal.aborted) setError(errorText(reason));
      },
    );
    return () => controller.abort();
  }, []);
  useEffect(
    () =>
      scheduleLoad(() => {
        setData(undefined);
        if (!id) return;
        setError("");
        const controller = new AbortController();
        void callCapability<ResponsePage>(
          "forms.response.list",
          { formId: id, limit: 5, offset },
          { signal: controller.signal },
        ).then(setData, (reason) => {
          if (!controller.signal.aborted) setError(errorText(reason));
        });
        return () => controller.abort();
      }),
    [id, offset],
  );
  async function draft() {
    if (busy || !form || !goal.scheduleId) return;
    setError("");
    setBusy(true);
    try {
      const title = form.title.slice(0, 80) + " · " + goal.title.slice(0, 80);
      // A published flow may run under a different principal. Never copy private answers into a project by default.
      const created = await callCapability<{ id: string }>("automation.flow.create", {
        definition: {
          document: {
            dsl: "1.0.0",
            namespace: "default",
            name: "intake-" + crypto.randomUUID(),
            version: "1.0.0",
            title,
          },
          schedule: { on: { one: { with: { type: PROJECT_INTAKE_EVENT, data: { formId: form.id } } } } },
          do: [
            {
              intake: {
                call: "todos.item.create:1@default",
                with: {
                  list: goal.scheduleId,
                  title: t("projects.updates.forms"),
                  notes: "${ $workflow.input[0].data.responseId }",
                  busy: false,
                },
              },
            },
          ],
        },
      });
      setLink("#/flows/f/" + encodeURIComponent(created.id));
      await projectApi.bindResource({ projectId: goal.id, ...sourceBinding(goal.workspaceId, "flow", created.id) });
      reload();
    } catch (reason) {
      setError(errorText(reason));
    } finally {
      setBusy(false);
    }
  }
  return (
    <div className="pw-stack">
      <SelectControl
        aria-label={t("projects.updates.forms")}
        disabled={busy}
        value={id}
        onChange={(e) => {
          select(e.target.value);
          page(0);
          setLink("");
        }}
      >
        <option value="">{t("projects.updates.forms")}</option>
        {forms?.map((f) => (
          <option key={f.id} value={f.id}>
            {f.title}
          </option>
        ))}
      </SelectControl>
      {forms && !forms.length && <a href="#/forms">{t("projects.plan.create")}</a>}
      {error && <p role="alert">{error}</p>}
      {link ? (
        <a href={link}>{t("projects.panel.studio")}</a>
      ) : (
        flows &&
        form && (
          <button type="button" disabled={busy} onClick={() => void draft()}>
            {t("projects.updates.flow")}
          </button>
        )
      )}
      {form &&
        data?.responses.map((row) => {
          const quote =
            Object.values(row.answers)
              .filter((value) => typeof value === "string")
              .join(" · ")
              .slice(0, 500) || form.title;
          const saved = prefs.value?.intake?.find((r) => r.form === id && r.response === row.id);
          const status = !saved || (saved.until && saved.until <= today) ? "pending" : saved.status;
          const change = (state: "later" | "declined" | "clarify" | "pending") => {
            if (!prefs.value) return;
            const intake = prefs.value.intake?.filter((r) => r !== saved) ?? [];
            if (state !== "pending")
              intake.push({
                form: id,
                response: row.id,
                status: state,
                until: state === "later" ? addDays(today, 1) : undefined,
              });
            void prefs.save({ ...prefs.value, intake });
          };
          return (
            <div className="pr-request" key={row.id}>
              <label className="pr-scope">
                {t("projects.pulse.triage")}
                <SelectControl
                  value={status}
                  disabled={!prefs.value || prefs.busy}
                  onChange={(e) => change(e.target.value as typeof status)}
                >
                  {(["pending", "later", "clarify", "declined"] as const).map((value) => (
                    <option key={value} value={value}>
                      {t(`projects.pulse.${value}`)}
                    </option>
                  ))}
                </SelectControl>
              </label>
              {prefs.error && <small role="alert">{prefs.error}</small>}
              {status === "pending" ? (
                <ProposedTask
                  goal={goal}
                  reload={reload}
                  item={{
                    title: quote,
                    quote,
                    href: "#/forms/" + encodeURIComponent(id) + "/responses",
                    source: { type: "forms.response", id: row.id },
                  }}
                />
              ) : (
                <div className="pw-stack">
                  <bdi>{quote}</bdi>
                  <button type="button" disabled={prefs.busy} onClick={() => change("pending")}>
                    {t("projects.pulse.return")}
                  </button>
                </div>
              )}
            </div>
          );
        })}
      {data && data.total > 5 && (
        <div className="prj-actions">
          <button type="button" disabled={!offset} onClick={() => page(offset - 5)}>
            {t("projects.graph.previous")}
          </button>
          <button type="button" disabled={offset + 5 >= data.total} onClick={() => page(offset + 5)}>
            {t("projects.graph.next")}
          </button>
        </div>
      )}
    </div>
  );
}
