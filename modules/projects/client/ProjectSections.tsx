import { useModelsConfigured } from "@open-workspace/client-core/account";
import { AgentEntryMark } from "@open-workspace/client-core/AgentEntryMark";
import { useLocale, useT } from "@open-workspace/client-core/i18n";
import { displayNumber, displayTimeZone, useLocalizationPreferences } from "@open-workspace/client-core/localization";
import { can, displayDate } from "@open-workspace/client-core/model";
import type { WorkspaceFile } from "@open-workspace/client-core/model";
import { useAssistantAvailable } from "@open-workspace/client-core/panels";
import { PersonChip } from "@open-workspace/client-core/people/PersonCard";
import { errorText, Modal, ShareDialog } from "@open-workspace/client-core/shell";
import { fileAsNow } from "@open-workspace/client-core/storage";
import { focusSecretaryComposer } from "@open-workspace/client-core/surface";
import {
  CalendarDays,
  ChevronDown,
  ExternalLink,
  Link as LinkIcon,
  ListChecks,
  Mail,
  Plus,
  RefreshCw,
  Video,
  X,
} from "@open-workspace/client-core/ui/icons";
import { scheduleLoad } from "@open-workspace/client-core/ui/lifecycle";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { Popover } from "@open-workspace/client-core/ui/Popover";
import { pendingButton, usePendingAction } from "@open-workspace/client-core/ui/usePendingAction";
import { APPROVAL_REQUEST_RESOURCE } from "@open-workspace/core/approvals";
import type { ProjectRecord, GoalBinding, GoalReportArtifact } from "@open-workspace/core/projects";
import { FILE_RESOURCE } from "@open-workspace/core/surface";
import { useEffect, useId, useMemo, useState } from "react";
import type { ReactNode } from "react";
import { projectApi } from "./project-api";
import { projectMonth } from "./project-month";
import {
  copyProjectFlow,
  projectionRows,
  projectRetention,
  projectRows,
  projectWindow,
  sourceBinding,
  sourceKind,
  sourceOptions,
} from "./project-sources";
import type { ProjectItem, ProjectRow, Source } from "./project-sources";
import { ProjectBrief } from "./ProjectBrief";
import { ProjectCommunication } from "./ProjectCommunication";
import { ProjectComposer } from "./ProjectComposer";
import type { Draft } from "./ProjectComposer";
import { LinkConfirmation, LinkOptions, ProjectLinks, SourceLink } from "./ProjectLinks";
import type { LinkAction } from "./ProjectLinks";
import { ProjectSchedule } from "./ProjectSchedule";
import { ScheduleHistory } from "./ScheduleHistory";
import "./project-sections.css";
import "./project-links.css";

const choices = {
  communication: ["meeting", "conversation"],
  progress: ["task", "calendar", "event"],
  related: ["dependency"],
  review: [],
  automation: ["flow"],
  reference: ["reference"],
} as const satisfies Record<string, readonly Source[]>;

type Props = {
  editProject?(): void;
  section: keyof typeof choices;
  goal: ProjectRecord;
  canEdit: boolean;
  reload(): void;
  reviewNotes: string;
  setReviewNotes(notes: string): void;
};
type Picker = Source;
type Translate = ReturnType<typeof useT>;
type Action = (task: () => Promise<void>, key?: string) => void;

const when = (date: number | string, locale: string) =>
  displayDate(date, locale, { dateStyle: "medium", timeStyle: "short" });
const day = (date: number | string, locale: string) => displayDate(date, locale, { dateStyle: "medium" });

function details(item: ProjectItem, t: Translate, locale: string) {
  return [
    t(`projects.panel.kind.${item.kind}`),
    item.status && t(`projects.panel.status.${item.status}`),
    item.start !== undefined && when(item.start, locale),
    item.end !== undefined && when(item.end, locale),
    item.lastRun &&
      t("projects.panel.lastRun", {
        state: t(`projects.panel.run.${item.lastRun.state}`),
        date: when(item.lastRun.at, locale),
      }),
  ]
    .filter(Boolean)
    .join(" · ");
}

function Range({ offset, change }: { offset: number; change(value: number): void }) {
  const t = useT();
  const locale = useLocale();
  const range = projectWindow(offset);
  return (
    <div className="psect-tools">
      <button type="button" onClick={() => change(offset - 1)}>
        {t("projects.panel.previous")}
      </button>
      <span>
        {t("projects.panel.range", { from: day(range.from, locale), to: day(Date.parse(range.to) - 1, locale) })}
      </span>
      <button type="button" onClick={() => change(offset + 1)}>
        {t("projects.panel.next")}
      </button>
    </div>
  );
}

function PickSource({
  goal,
  kind,
  busy,
  select,
  close,
  offset: initial,
}: {
  goal: ProjectRecord;
  kind: Source;
  busy: boolean;
  select(item: ProjectItem): void;
  close(): void;
  offset: number;
}) {
  const t = useT();
  const locale = useLocale();
  const [offset, setOffset] = useState(initial);
  const confirm = kind === "dependency" || kind === "reference" || kind === "flow";
  const [selected, setSelected] = useState("");
  const [query, setQuery] = useState("");
  const [items, setItems] = useState<ProjectItem[]>();
  const [failure, setFailure] = useState("");
  useEffect(
    () =>
      scheduleLoad(() => {
        let live = true;
        setItems(undefined);
        setFailure("");
        void sourceOptions(kind, goal, offset).then(
          (rows) => {
            if (!live) return;
            const type = sourceBinding(goal.workspaceId, kind, "").resource.type;
            const linked = new Set(
              goal.bindings.filter((entry) => entry.resource.type === type).map((entry) => entry.resource.id),
            );
            setItems(rows.filter((item) => !linked.has(item.id)));
          },
          (error) => {
            if (live) setFailure(errorText(error));
          },
        );
        return () => {
          live = false;
        };
      }),
    [goal, kind, offset],
  );
  const results = items?.filter((item) =>
    item.title.toLocaleLowerCase(locale).includes(query.trim().toLocaleLowerCase(locale)),
  );
  const choice = results?.find((item) => item.id === selected);
  return (
    <>
      {kind !== "calendar" && kind !== "event" && <p>{t("projects.panel.permission")}</p>}
      {kind === "event" && <Range offset={offset} change={setOffset} />}
      <input
        type="search"
        aria-label={t("projects.panel.search")}
        placeholder={t("projects.panel.search")}
        disabled={busy}
        value={query}
        onChange={(event) => {
          setSelected("");
          setQuery(event.target.value);
        }}
      />
      <div className="psect-picker">
        {failure ? (
          <p role="alert">{failure}</p>
        ) : !results ? (
          <LoadingBar label={t("projects.panel.loading")} />
        ) : !results.length ? (
          <p>{t("projects.panel.noResults")}</p>
        ) : confirm ? (
          <LinkOptions items={results} selected={selected} busy={busy} change={setSelected} />
        ) : (
          results.map((item) => (
            <button type="button" key={item.id} disabled={busy} onClick={() => select(item)}>
              <span>{item.title || t(`projects.panel.kind.${item.kind}`)}</span>
              <small>{details(item, t, locale)}</small>
            </button>
          ))
        )}
      </div>
      {confirm && (
        <div className="pl-actions">
          <button type="button" disabled={busy} onClick={close}>
            {t("projects.workspace.cancel")}
          </button>
          <button
            type="button"
            className="psect-primary"
            {...pendingButton(busy, !choice)}
            onClick={() => {
              if (choice) select(choice);
            }}
          >
            {t("projects.links.confirm")}
          </button>
        </div>
      )}
    </>
  );
}

type SourceListProps = {
  rows: ProjectRow[];
  unlink?: (binding: GoalBinding) => void;
  busy: boolean;
  inspect?: (item: ProjectItem) => void;
};

function ScheduleSources({ rows, unlink, busy, inspect }: SourceListProps) {
  const t = useT();
  const [page, setPage] = useState(0);
  const [show, setShow] = useState(false);
  const content = show ? rows : [];
  const size = 25;
  const current = Math.min(page, Math.max(0, Math.ceil(content.length / size) - 1));
  if (!rows.length) return null;
  return (
    <div className="pt-sources">
      <div className="psect-header">
        <button
          type="button"
          aria-expanded={show}
          onClick={() => {
            setPage(0);
            setShow(!show);
          }}
        >
          {t("projects.plan.sourceCount", { count: rows.length })}
          <ChevronDown size={16} aria-hidden />
        </button>
      </div>
      {!!content.length && (
        <SourceList
          rows={content.slice(current * size, (current + 1) * size)}
          busy={busy}
          unlink={unlink}
          inspect={inspect}
        />
      )}
      {content.length > size && (
        <div className="psect-tools">
          <button type="button" disabled={!current} onClick={() => setPage(current - 1)}>
            {t("projects.graph.previous")}
          </button>
          <span>
            {current + 1} / {Math.ceil(content.length / size)}
          </span>
          <button type="button" disabled={(current + 1) * size >= content.length} onClick={() => setPage(current + 1)}>
            {t("projects.graph.next")}
          </button>
        </div>
      )}
    </div>
  );
}

function checklist(previous: ProjectRecord) {
  const count = (kind: Source) => previous.bindings.filter((binding) => sourceKind(binding) === kind).length;
  return {
    people: new Set([previous.ownerId, ...previous.participants.map((person) => person.userId)]).size,
    files: previous.bindings.filter((binding) => binding.resource.type === FILE_RESOURCE).length,
    meetings: count("meeting"),
    groups: count("conversation"),
    tasks: count("task"),
    approvals: previous.bindings.filter((binding) => binding.resource.type === APPROVAL_REQUEST_RESOURCE).length,
    flows: count("flow"),
  };
}

export function ProjectReferencePlan({ referenceId }: { referenceId: string }) {
  const t = useT();
  const [snapshot, setSnapshot] = useState<ProjectRecord>();
  const [failed, setFailed] = useState(false);
  useEffect(
    () =>
      scheduleLoad(() => {
        let live = true;
        setFailed(false);
        void projectApi.getGoal(referenceId).then(
          (goal) => {
            if (!live) return;
            if (goal.state === "archived") setSnapshot(goal);
            else setFailed(true);
          },
          () => {
            if (live) setFailed(true);
          },
        );
        return () => {
          live = false;
        };
      }),
    [referenceId],
  );
  if (failed) return <p>{t("projects.panel.unavailable")}</p>;
  if (!snapshot || snapshot.id !== referenceId) return <LoadingBar label={t("projects.panel.loading")} />;
  return <Preparation snapshot={snapshot} />;
}

function Preparation({
  snapshot,
  prepare,
  clone,
  busy,
}: {
  snapshot: ProjectRecord;
  prepare?(title: string): void;
  clone?(item: ProjectItem): void;
  busy?: boolean;
}) {
  const t = useT();
  const [flows, setFlows] = useState<ProjectItem[]>();
  const loadFlows = !!clone;
  useEffect(() => {
    if (!loadFlows) return;
    const controller = new AbortController();
    const { signal } = controller;
    void projectRows(snapshot, ["flow"], 0, signal).then(
      (rows) => {
        if (!signal.aborted) setFlows(rows.flatMap((row) => (row.item ? [row.item] : [])));
      },
      () => {
        if (!signal.aborted) setFlows([]);
      },
    );
    return () => controller.abort();
  }, [snapshot, loadFlows]);
  return (
    <div className="psect-plan">
      <h3>{t("projects.panel.plan", { title: snapshot.title })}</h3>
      {snapshot.participants.length > 0 && (
        <div className="pl-facts">
          {t("projects.links.historyPeople")}
          {snapshot.participants.map((person) => (
            <PersonChip key={person.userId} id={person.userId} name={person.name ?? person.email} size={20} defer />
          ))}
        </div>
      )}
      <ul>
        {Object.entries(checklist(snapshot))
          .filter(([, count]) => count > 0)
          .map(([kind, count]) => {
            const title = t(`projects.panel.check.${kind}`);
            return (
              <li key={kind}>
                <span>
                  {title}
                  <small>{t("projects.panel.precedent", { count })}</small>
                </span>
                {prepare && (
                  <button type="button" disabled={busy} onClick={() => prepare(title)}>
                    {t("projects.panel.createTask")}
                  </button>
                )}
              </li>
            );
          })}
      </ul>
      <p>{t("projects.panel.noCopy")}</p>
      {clone && !flows && <LoadingBar label={t("projects.panel.loading")} />}
      {clone && !!flows?.length && (
        <>
          <h3>{t("projects.links.workflows")}</h3>
          <p>{t("projects.panel.flowCopyNotice")}</p>
          {flows.map((flow) => (
            <div className="psect-row" key={flow.id}>
              <SourceLink href={flow.href} title={flow.title}>
                {flow.title}
              </SourceLink>
              <button type="button" disabled={busy} onClick={() => clone(flow)}>
                {t("projects.panel.copyFlow")}
              </button>
            </div>
          ))}
        </>
      )}
    </div>
  );
}

// A retrospective is an independent Drive document. Only the document's ACL
// changes here. Never grant access to the project or its source materials.
function ShareReview({ report }: { report: GoalReportArtifact }) {
  const t = useT();
  const heading = useId();
  const [reviewing, setReviewing] = useState(false);
  const [busy, setBusy] = useState(false);
  const [file, setFile] = useState<WorkspaceFile>();
  const [error, setError] = useState("");
  async function chooseAudience() {
    setBusy(true);
    setError("");
    try {
      const current = await fileAsNow(encodeURIComponent(report.resource.id));
      if (
        !current ||
        current.id !== report.resource.id ||
        current.trashedAt ||
        current.source ||
        !can(current, "canShare")
      ) {
        setError(t("projects.review.cannotShare"));
        return;
      }
      setFile(current);
      setReviewing(false);
    } catch (cause) {
      setError(errorText(cause));
    } finally {
      setBusy(false);
    }
  }
  function close() {
    if (!busy) {
      setReviewing(false);
      setError("");
    }
  }
  return (
    <>
      <button type="button" onClick={() => setReviewing(true)}>
        {t("projects.review.share")}
      </button>
      {reviewing && (
        <Modal className="psect-dialog" labelledBy={heading} onClose={close}>
          <div className="psect-header">
            <h2 id={heading}>{t("projects.review.shareTitle")}</h2>
            <button type="button" disabled={busy} onClick={close} aria-label={t("projects.panel.close")}>
              <X size={18} aria-hidden />
            </button>
          </div>
          <a className="psect-draft-link" href={report.href} target="_blank" rel="noopener noreferrer">
            {report.title} <ExternalLink size={16} aria-hidden />
          </a>
          <p>{t("projects.review.check")}</p>
          <p>{t("projects.review.access")}</p>
          {error && <p role="alert">{error}</p>}
          <div className="psect-tools">
            <button type="button" disabled={busy} onClick={close}>
              {t("projects.panel.close")}
            </button>
            <button type="button" className="psect-primary" {...pendingButton(busy)} onClick={chooseAudience}>
              {t("projects.review.audience")}
            </button>
          </div>
        </Modal>
      )}
      {file && <ShareDialog file={file} files={[file]} initialRole="viewer" onClose={() => setFile(undefined)} />}
    </>
  );
}

function Review({
  goal,
  canEdit,
  pending,
  perform,
  reload,
  reviewNotes: notes,
  setReviewNotes: setNotes,
}: Props & {
  pending?: string;
  perform: Action;
}) {
  const t = useT();
  const locale = useLocale();
  const configured = useModelsConfigured();
  const [reports, setReports] = useState<GoalReportArtifact[]>();
  const [failure, setFailure] = useState("");
  const [created, setCreated] = useState<Awaited<ReturnType<typeof projectApi.generateReport>>>();
  const [attempt, setAttempt] = useState(0);
  const counts = checklist(goal);
  useEffect(
    () =>
      scheduleLoad(() => {
        let live = true;
        setFailure("");
        void projectApi.listReports(goal.id).then(
          (result) => {
            if (live) setReports(result.reports);
          },
          (error) => {
            if (live) setFailure(errorText(error));
          },
        );
        return () => {
          live = false;
        };
      }),
    [goal, attempt],
  );
  const archiveNote = goal.archiveSnapshot?.note;
  const retention = projectRetention(goal);
  function generate() {
    perform(async () => {
      const report = await projectApi.generateReport({
        projectId: goal.id,
        format: "doc",
        purpose: "retrospective",
        useModel: configured,
        reviewNotes: notes.trim(),
      });
      setCreated(report);
      setReports((current) => [report, ...(current ?? []).filter((row) => row.id !== report.id)]);
      if (!report.modelFallback) setNotes("");
      setAttempt((value) => value + 1);
      reload();
    }, "report");
  }
  return (
    <>
      <p className="prj-action-help">
        <strong>{t("projects.head.reviewQuestion")}</strong>
        {t("projects.head.reviewLead")}
      </p>
      <dl className="pl-totals">
        {(["tasks", "files", "meetings", "approvals", "findings"] as const).map((kind) => (
          <div key={kind}>
            <dt>{t(`projects.retro.totals.${kind}`)}</dt>
            <dd>{displayNumber(kind === "findings" ? goal.openFindingsCount : counts[kind])}</dd>
          </div>
        ))}
      </dl>
      {typeof archiveNote === "string" && archiveNote && (
        <p>{t("projects.panel.archiveNote", { note: archiveNote })}</p>
      )}
      {canEdit && (
        <div className="psect-stack pl-compose">
          <label>
            {t("projects.panel.notes")}
            <textarea
              value={notes}
              disabled={!!pending}
              rows={3}
              maxLength={1500}
              placeholder={t("projects.panel.notesHint")}
              onChange={(event) => setNotes(event.target.value)}
            />
          </label>
          {retention && <small>{t(retention.message)}</small>}
          <div className="psect-tools">
            <button
              type="button"
              className="psect-primary"
              {...pendingButton(pending === "report", !!pending, t("projects.retro.generating"))}
              onClick={generate}
            >
              {t(created?.modelFallback && configured ? "projects.head.retry" : "projects.panel.generate")}
            </button>
            <span>{t(configured ? "projects.retro.help" : "projects.head.reviewTemplate")}</span>
          </div>
        </div>
      )}
      {created && (
        <output className="pl-notice">
          {t(
            created.modelFallback
              ? "projects.head.fallback"
              : created.generatedByKind === "model"
                ? "projects.head.aiResult"
                : "projects.head.templateResult",
          )}
          <SourceLink href={created.href} title={created.title}>
            {t("projects.panel.openDraft")}
          </SourceLink>
        </output>
      )}
      <h3>
        {t("projects.panel.reports")}
        {reports && <small>{displayNumber(reports.length)}</small>}
      </h3>
      {failure ? (
        <p role="alert">
          {failure}
          <button type="button" onClick={() => setAttempt((value) => value + 1)}>
            {t("projects.panel.refresh")}
          </button>
        </p>
      ) : !reports ? (
        <LoadingBar label={t("projects.panel.loading")} />
      ) : !reports.length ? (
        <p>{t("projects.panel.noReports")}</p>
      ) : (
        <>
          <div className="pl-report pl-head">
            <span>{t("projects.retro.name")}</span>
            <span>{t("projects.retro.date")}</span>
          </div>
          {reports.map((report) => (
            <div key={report.id} className="pl-report">
              <div className="pl-document">
                <span className="pl-status" data-format={report.format}>
                  {t(`projects.retro.format.${report.format}`)}
                </span>
                <SourceLink href={report.href} title={report.title}>
                  <bdi>{report.title}</bdi>
                </SourceLink>
                {report.generatedByKind !== "secretary" && (
                  <small>
                    {t(report.generatedByKind === "model" ? "projects.retro.ai" : "projects.retro.template")}
                  </small>
                )}
              </div>
              <time dateTime={report.createdAt}>{when(report.createdAt, locale)}</time>
              {canEdit && report.resource.type === FILE_RESOURCE && report.format === "doc" && (
                <ShareReview report={report} />
              )}
            </div>
          ))}
        </>
      )}
    </>
  );
}

function SourceList({ rows, unlink, busy, inspect }: SourceListProps) {
  const t = useT();
  const locale = useLocale();
  return (
    <ul className="psect-list">
      {rows.map(({ binding, item, kind }) => (
        <li className="psect-row" key={binding.id}>
          {item && inspect ? (
            <div className="pt-source">
              {item.kind === "calendar" ? (
                <a
                  className="pt-calendar-link"
                  href={item.href}
                  target="_blank"
                  rel="noopener noreferrer"
                  title={t("projects.plan.openCalendar")}
                >
                  {item.title || t("projects.panel.kind.calendar")}
                  <ExternalLink size={16} aria-hidden />
                </a>
              ) : (
                <button type="button" onClick={() => inspect(item)}>
                  {item.title || t(`projects.panel.kind.${item.kind}`)}
                </button>
              )}
              <small>{details(item, t, locale)}</small>
            </div>
          ) : item ? (
            <a href={item.href}>
              {item.title || t(`projects.panel.kind.${item.kind}`)}
              <small>{details(item, t, locale)}</small>
            </a>
          ) : (
            <span>
              {t("projects.panel.unavailable")}
              <small>{t(`projects.panel.kind.${kind}`)}</small>
            </span>
          )}
          {unlink && (
            <button
              type="button"
              disabled={busy}
              onClick={() => unlink(binding)}
              aria-label={t("projects.panel.unlinkItem", { title: item?.title || t(`projects.panel.kind.${kind}`) })}
            >
              {t("projects.panel.unlink")}
            </button>
          )}
        </li>
      ))}
    </ul>
  );
}

export function ProjectSections(props: Props) {
  return (
    <Section
      key={props.goal.id + "/" + props.section}
      {...props}
      canEdit={props.canEdit && props.goal.state === "active"}
    />
  );
}

function Section(props: Props) {
  const assistant = useAssistantAvailable();
  const { section, goal, canEdit, reload } = props;
  const links = section === "related" || section === "reference" || section === "automation";
  const [action, setAction] = useState<LinkAction>();
  const [copied, setCopied] = useState<ProjectItem>();
  useLocale();
  const t = useT();
  const heading = useId();
  const [more, setMore] = useState(false);
  const [picker, setPicker] = useState<Picker>();
  const [draft, setDraft] = useState<Draft>();
  const zone = displayTimeZone();
  const firstDay = useLocalizationPreferences()?.context.firstDayOfWeek ?? 7;
  const month = useMemo(
    () => (section === "progress" ? projectMonth(zone, firstDay, 0) : undefined),
    [section, zone, firstDay],
  );
  const [attempt, setAttempt] = useState(0);
  const [rows, setRows] = useState<ProjectRow[]>();
  const [failure, setFailure] = useState("");
  const [orphan, setOrphan] = useState<ProjectItem>();
  const actions = usePendingAction();
  const busy = !!actions.pending;
  const kinds = choices[section];
  const pendingSchedule = useMemo(
    () => (section === "progress" ? projectionRows(goal, ["task"]) : []),
    [goal, section],
  );
  const schedulePicker = picker === "calendar" || picker === "event";
  useEffect(
    () =>
      scheduleLoad(() => {
        const controller = new AbortController();
        const { signal } = controller;
        if (links) {
          const ids = new Set(goal.bindings.map((binding) => binding.id));
          setRows((current) => current?.filter((row) => ids.has(row.binding.id)));
        } else if (section !== "progress") setRows(undefined);
        void projectRows(goal, kinds, 0, signal, month?.range)
          .then((result) => {
            if (!signal.aborted) setRows(result);
          })
          .catch((error) => {
            if (!signal.aborted) {
              setRows([]);
              setFailure(errorText(error));
            }
          });
        return () => controller.abort();
      }),
    [goal, kinds, month, attempt, links],
  );

  function open(value?: Picker) {
    setDraft(undefined);
    setFailure("");
    setPicker(value);
  }
  const perform: Action = (action, key = "edit") => {
    if (busy || !canEdit) return;
    setFailure("");
    void actions.run(key, () => action().catch((error) => setFailure(errorText(error))));
  };
  async function link(item: ProjectItem) {
    await projectApi.bindResource({ projectId: goal.id, ...sourceBinding(goal.workspaceId, item.kind, item.id) });
    setOrphan(undefined);
    open();
    reload();
  }
  async function linkCreated(item: ProjectItem) {
    // Creating and linking are separate writes. A retry should reuse the new record.
    setOrphan(item);
    open();
    await link(item);
  }
  function unlink(binding: GoalBinding) {
    perform(async () => {
      await projectApi.unbindResource(goal.id, binding.resource, binding.id);
      reload();
    });
  }
  function prepare(title: string, first?: string, last?: string) {
    open();
    setDraft({ title, first, last });
  }
  const composer = draft && canEdit && (
    <ProjectComposer
      draft={draft}
      goal={goal}
      busy={busy}
      problem={failure}
      close={() => open()}
      create={(work) =>
        perform(async () => {
          const item = await work();
          if (!goal.scheduleId) return linkCreated(item);
          open();
          reload();
        })
      }
    />
  );
  function saved(item: ProjectItem) {
    // Render the acknowledged task immediately. Live refresh still verifies the
    // project and access changes, without holding the pointer for a full reload.
    setRows((current) =>
      (current ?? pendingSchedule).map((row) =>
        row.kind === "task" && row.item?.id === item.id && (row.item.version ?? 0) <= (item.version ?? 0)
          ? { ...row, item }
          : row,
      ),
    );
  }
  function ask(next?: LinkAction) {
    setFailure("");
    setAction(next);
  }
  function confirm(name: string) {
    if (!action) return;
    perform(async () => {
      if ("unlink" in action) {
        const { binding } = action.unlink;
        await projectApi.unbindResource(goal.id, binding.resource, binding.id);
        setAction(undefined);
        reload();
      } else {
        const copy = await copyProjectFlow(action.copy.id, name);
        setAction(undefined);
        await linkCreated(copy);
        setCopied(copy);
      }
    });
  }
  const problem: ReactNode = failure && <p role="alert">{failure}</p>;
  return (
    <section className="psect" data-section={section} aria-busy={busy}>
      {section !== "progress" && (
        <div className="psect-header">
          <h2>{t(`projects.panel.title.${section}`)}</h2>
          <div className="psect-tools">
            {section === "communication" && (
              <a
                href={"#/mail//search/" + encodeURIComponent(goal.title)}
                aria-label={t("projects.panel.mail")}
                title={t("projects.panel.mail")}
              >
                <Mail size={16} />
                <span>{t("projects.panel.mail")}</span>
              </a>
            )}
            {section === "automation" && canEdit && assistant && (
              <button
                type="button"
                onClick={() => focusSecretaryComposer({ starter: t("projects.secretary.flowPrompt") })}
              >
                <AgentEntryMark size={16} />
                {t("projects.secretary.workflow")}
              </button>
            )}
            {section === "automation" && (
              <SourceLink href="#/flows/mine" title={t("projects.panel.studio")}>
                {t("projects.panel.studio")}
              </SourceLink>
            )}
            {section !== "communication" &&
              canEdit &&
              kinds
                .filter((kind) => kind !== "event" && kind !== "calendar")
                .map((kind) => (
                  <button
                    type="button"
                    key={kind}
                    disabled={busy}
                    className={links ? "psect-primary" : undefined}
                    onClick={() => open(kind)}
                  >
                    <LinkIcon size={16} aria-hidden />
                    {t(`projects.panel.add.${kind}`)}
                  </button>
                ))}
            {section !== "review" && (
              <button
                type="button"
                disabled={busy}
                aria-label={t("projects.panel.refresh")}
                title={t("projects.panel.refresh")}
                onClick={() => {
                  setFailure("");
                  setAttempt((value) => value + 1);
                }}
              >
                <RefreshCw size={16} aria-hidden />
                {!links && section !== "communication" && t("projects.panel.refresh")}
              </button>
            )}
          </div>
        </div>
      )}
      {!picker && !draft && !action && problem}
      {canEdit && action && (
        <LinkConfirmation action={action} busy={busy} close={() => ask()} error={problem} confirm={confirm} />
      )}
      {copied && (
        <output className="pl-notice">
          {t("projects.links.copySuccess")}{" "}
          <SourceLink href={copied.href} title={copied.title}>
            {copied.title}
          </SourceLink>
        </output>
      )}
      {section !== "progress" && composer}
      {!busy && orphan && (
        <output className="psect-tools">
          {t("projects.panel.createdOnly")}
          <SourceLink href={orphan.href} title={orphan.title}>
            {orphan.title}
          </SourceLink>
          {canEdit && (
            <button type="button" onClick={() => perform(() => link(orphan))}>
              {t("projects.panel.retry")}
            </button>
          )}
        </output>
      )}
      {section === "review" ? (
        <Review {...props} pending={actions.pending} perform={perform} />
      ) : (
        <>
          {!rows && <LoadingBar label={t("projects.panel.loading")} />}
          {section === "communication" ? (
            <>
              <ProjectBrief goal={goal} />
              <ProjectCommunication
                reload={reload}
                goal={goal}
                rows={rows}
                busy={busy}
                link={canEdit ? open : undefined}
                unlink={canEdit ? unlink : undefined}
              />
            </>
          ) : section === "progress" && month ? (
            <>
              <ProjectSchedule
                goal={goal}
                reload={reload}
                saved={saved}
                composer={composer}
                editGoal={goal.canManage && goal.state === "active" ? props.editProject : undefined}
                actions={({ newEvent, instant, milestone }) => (
                  <>
                    <button
                      type="button"
                      disabled={busy}
                      title={t("projects.panel.refresh")}
                      aria-label={t("projects.panel.refresh")}
                      onClick={() => {
                        setFailure("");
                        reload();
                      }}
                    >
                      <RefreshCw size={16} aria-hidden />
                    </button>
                    {canEdit && (
                      <div className="pt-add">
                        <Popover
                          open={more}
                          onOpenChange={setMore}
                          triggerClassName="psect-primary"
                          triggerLabel={t("projects.plan.create")}
                          trigger={
                            <>
                              <Plus size={16} />
                              {t("projects.plan.create")}
                              <ChevronDown size={16} />
                            </>
                          }
                        >
                          <div className="prj-menu pt-create-menu">
                            <button
                              type="button"
                              disabled={busy}
                              onClick={() => {
                                setMore(false);
                                prepare("");
                              }}
                            >
                              {t("projects.panel.createTask")}
                              <ListChecks size={16} />
                            </button>
                            {newEvent && (
                              <button
                                type="button"
                                disabled={busy}
                                onClick={() => {
                                  setMore(false);
                                  newEvent();
                                }}
                              >
                                {t("projects.plan.createEvent")}
                                <CalendarDays size={16} />
                              </button>
                            )}
                            <button
                              type="button"
                              disabled={busy}
                              onClick={() => {
                                setMore(false);
                                milestone();
                              }}
                            >
                              {t("projects.plan.createMark")}
                              <Plus size={16} />
                            </button>
                            {instant && (
                              <button
                                type="button"
                                disabled={busy}
                                onClick={() => {
                                  setMore(false);
                                  instant();
                                }}
                              >
                                {t("projects.plan.instant")}
                                <Video size={16} />
                              </button>
                            )}
                            <hr />
                            {(["task", "event"] as const).map((kind) => (
                              <button
                                key={kind}
                                type="button"
                                disabled={busy}
                                onClick={() => {
                                  setMore(false);
                                  open(kind);
                                }}
                              >
                                {t(kind === "task" ? "projects.panel.add.task" : "projects.panel.addSchedule")}
                                <LinkIcon size={16} aria-hidden />
                              </button>
                            ))}
                          </div>
                        </Popover>
                      </div>
                    )}
                  </>
                )}
                create={canEdit && !busy ? (first, last) => prepare("", first, last) : undefined}
                rows={rows ?? pendingSchedule}
                month={month}
                deadline={goal.deadlineAt ? Date.parse(goal.deadlineAt) : undefined}
                sources={(inspect) =>
                  rows && (
                    <div className="pt-support">
                      <ScheduleSources
                        rows={rows}
                        inspect={inspect}
                        unlink={canEdit ? unlink : undefined}
                        busy={busy}
                      />
                      <ScheduleHistory key={goal.id} goal={goal} rows={rows} />
                    </div>
                  )
                }
              />
            </>
          ) : (
            rows &&
            (!rows.length ? (
              <p>{t(`projects.panel.empty.${section}`)}</p>
            ) : (
              links && (
                <ProjectLinks
                  section={section}
                  rows={rows}
                  busy={busy}
                  remove={canEdit ? (row) => ask({ unlink: row }) : undefined}
                  checklist={(snapshot) => (
                    <Preparation
                      key={snapshot.id}
                      snapshot={snapshot}
                      busy={busy}
                      prepare={canEdit ? prepare : undefined}
                      clone={
                        canEdit
                          ? (copy) =>
                              ask({
                                copy,
                                name: t("projects.panel.flowName", { project: goal.title, flow: copy.title }),
                              })
                          : undefined
                      }
                    />
                  )}
                />
              )
            ))
          )}
        </>
      )}
      {picker && canEdit && (
        <Modal
          className={links ? "psect-dialog pl-picker" : "psect-dialog"}
          labelledBy={heading}
          onClose={() => {
            if (!busy) open();
          }}
        >
          <div className="psect-header">
            <h2 id={heading}>{schedulePicker ? t("projects.panel.addSchedule") : t(`projects.panel.add.${picker}`)}</h2>
            <button type="button" disabled={busy} aria-label={t("projects.panel.close")} onClick={() => open()}>
              <X size={18} aria-hidden />
            </button>
          </div>
          {problem}
          {schedulePicker && (
            <>
              <div className="psect-tools">
                {(["event", "calendar"] as const).map((kind) => (
                  <button
                    key={kind}
                    type="button"
                    disabled={busy}
                    className={kind === picker ? "psect-primary" : undefined}
                    aria-pressed={kind === picker}
                    onClick={() => open(kind)}
                  >
                    {t(`projects.scope.${kind}`)}
                  </button>
                ))}
              </div>
              <p>{t(picker === "event" ? "projects.scope.eventHelp" : "projects.scope.calendarHelp")}</p>
            </>
          )}
          <PickSource
            key={picker}
            kind={picker}
            close={() => open()}
            goal={goal}
            busy={busy}
            offset={0}
            select={(item) => perform(() => link(item))}
          />
        </Modal>
      )}
    </section>
  );
}
