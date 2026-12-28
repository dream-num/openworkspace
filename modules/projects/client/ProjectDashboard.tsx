import { Dialog } from "@open-workspace/client-core/home/dialogs";
import { useT } from "@open-workspace/client-core/i18n";
import { useLiveEvents } from "@open-workspace/client-core/live";
import { displayTimeZone } from "@open-workspace/client-core/localization";
import { displayDate } from "@open-workspace/client-core/model";
import type { WorkspaceFile } from "@open-workspace/client-core/model";
import { PersonChip } from "@open-workspace/client-core/people/PersonCard";
import { useProjectIdentity } from "@open-workspace/client-core/project-identity";
import { workspaceOrigin } from "@open-workspace/client-core/server";
import { errorText } from "@open-workspace/client-core/shell";
import { capability, provideSurface, providerId } from "@open-workspace/client-core/surface";
import {
  AppWindow,
  Archive,
  ArrowLeft,
  ChevronDown,
  ChevronRight,
  Clock3,
  Copy,
  Ellipsis,
  FactCheck,
  FolderKanban,
  Link as LinkIcon,
  Pencil,
  Plus,
  RefreshCw,
  Share2,
  TriangleAlert,
  X,
} from "@open-workspace/client-core/ui/icons";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { Popover } from "@open-workspace/client-core/ui/Popover";
import { SelectControl } from "@open-workspace/client-core/ui/Select";
import { LocalDateField } from "@open-workspace/client-core/ui/TextField";
import { passageAnchorHref } from "@open-workspace/core/anchors";
import { groupBusinessEvents } from "@open-workspace/core/groups";
import { PROJECT_CAPABILITIES, PROJECT_EVENTS, PROJECT_RESOURCE_TYPE } from "@open-workspace/core/projects";
import type {
  ProjectRecord,
  GoalAdvisorFinding,
  GoalReportArtifact,
  GoalShareGrantView,
  GoalWatch,
} from "@open-workspace/core/projects";
import { FILE_RESOURCE } from "@open-workspace/core/surface";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { Materials } from "./Materials";
import { projectApi } from "./project-api";
import { projectPeople } from "./project-groups";
import { projectRetention, reminderInstant, sourceKind } from "./project-sources";
import { ArchiveProject, GenerateBriefingModal, ReportFormatIcon, ShareGoalModal } from "./ProjectActions";
import { ProjectApprovals } from "./ProjectApprovals";
import { ProjectForm } from "./ProjectForm";
import { ProjectGraph } from "./ProjectGraph";
import { SourceLink } from "./ProjectLinks";
import { ProjectOverview } from "./ProjectOverview";
import { PublishedProgress } from "./ProjectProgress";
import { ProjectSections } from "./ProjectSections";
import { ProjectTabs, projectTabs } from "./ProjectTabs";
import { Stakeholders } from "./Stakeholders";
import { CurrentProjectPreferences, useProjectPreferences } from "./use-project-preferences";

function formatWhen(value: string | number | undefined, locale: string): string {
  if (value === undefined || value === "") return "";
  const ms = typeof value === "number" ? value : Date.parse(value);
  if (!Number.isFinite(ms)) return String(value);
  return displayDate(ms, locale, { dateStyle: "medium", timeStyle: "short" });
}

function severityBadgeClass(severity: GoalAdvisorFinding["severity"]): string {
  if (severity === "high") return "dg-badge dg-badge-danger";
  if (severity === "warning") return "dg-badge dg-badge-warn";
  return "dg-badge dg-badge-neutral";
}

function goalStateBadgeClass(state: ProjectRecord["state"]): string {
  if (state === "active") return "dg-badge dg-badge-ok";
  if (state === "archived") return "dg-badge dg-badge-neutral";
  return "dg-badge dg-badge-danger";
}

function watchStatusBadgeClass(status: GoalWatch["status"]): string {
  if (status === "triggered") return "dg-badge dg-badge-danger";
  if (status === "watching") return "dg-badge dg-badge-ok";
  return "dg-badge dg-badge-neutral";
}

interface DisplayFinding {
  id: string;
  ids: string[];
  kind: GoalAdvisorFinding["kind"];
  severity: GoalAdvisorFinding["severity"];
  status: GoalAdvisorFinding["status"];
  sourcePath: GoalAdvisorFinding["sourcePath"];
  title: string;
  summary: string;
  anchors: GoalAdvisorFinding["anchors"];
}

function buildDisplayFindings(findings: GoalAdvisorFinding[]): {
  focus: DisplayFinding[];
  other: DisplayFinding[];
} {
  const openWatchTriggers = findings.filter((f) => f.status === "open" && f.kind === "watch_triggered");
  const focus: DisplayFinding[] = [];
  const other: DisplayFinding[] = [];

  if (openWatchTriggers.length > 0) {
    const primary = openWatchTriggers[0]!;
    const mergedDetails = [...new Set(openWatchTriggers.map((f) => f.summary.trim()).filter(Boolean))].join(" · ");
    const mergedAnchors = openWatchTriggers.flatMap((f) => f.anchors).slice(0, 4);
    focus.push({
      id: primary.id,
      ids: openWatchTriggers.map((f) => f.id),
      kind: "watch_triggered",
      severity: "high",
      status: "open",
      sourcePath: primary.sourcePath,
      title: primary.title,
      summary: mergedDetails || primary.summary,
      anchors: mergedAnchors,
    });
  }

  for (const f of findings) {
    if (f.status === "open" && f.kind === "watch_triggered") continue;
    const item: DisplayFinding = {
      id: f.id,
      ids: [f.id],
      kind: f.kind,
      severity: f.severity,
      status: f.status,
      sourcePath: f.sourcePath,
      title: f.title,
      summary: f.summary,
      anchors: f.anchors,
    };
    const isFocus =
      f.status === "open" && (f.severity === "high" || f.severity === "warning" || f.sourcePath === "model");
    if (isFocus) focus.push(item);
    else other.push(item);
  }
  return { focus, other };
}

export function ProjectDashboard({
  projectId,
  files,
  view,
  currentUserId,
  locale,
  onBack,
}: {
  projectId: string;
  files: WorkspaceFile[];
  view: string | null;
  currentUserId?: string;
  locale: string;
  onBack: () => void;
}) {
  const t = useT();
  const identity = useProjectIdentity();
  // Keep unfinished review notes while moving between tabs of this project.
  const [reviewNotes, setReviewNotes] = useState("");
  const preferences = useProjectPreferences(projectId);
  const [progressHost, setProgressHost] = useState<HTMLDivElement | null>(null);
  const [actionsOpen, setActionsOpen] = useState(false);
  const section = projectTabs.find((tab) => tab === view) ?? "overview";
  function setSection(tab: (typeof projectTabs)[number]) {
    const path = "#/projects/p/" + encodeURIComponent(projectId);
    location.hash = tab === "overview" ? path : path + "?section=" + tab;
  }
  const [editing, setEditing] = useState(false);
  const [removing, setRemoving] = useState(false);
  const [goal, setGoal] = useState<ProjectRecord>();
  const [findings, setFindings] = useState<GoalAdvisorFinding[]>([]);
  const [watches, setWatches] = useState<GoalWatch[]>([]);
  const [reports, setReports] = useState<GoalReportArtifact[]>([]);
  const [shares, setShares] = useState<GoalShareGrantView[]>([]);
  const [loading, setLoading] = useState(true);
  const [busy, setBusy] = useState("");
  const [notice, setNotice] = useState("");
  const [error, setError] = useState("");

  // Modals & collapsible disclosures
  const [shareOpen, setShareOpen] = useState(false);
  const [reportModalOpen, setReportModalOpen] = useState(false);
  const [otherFindingsOpen, setOtherFindingsOpen] = useState(false);
  const [watchFormOpen, setWatchFormOpen] = useState(false);

  // Inline forms
  const [watchSummary, setWatchSummary] = useState("");
  const [watchFile, setWatchFile] = useState("");
  const [watchDue, setWatchDue] = useState("");
  const [archiving, setArchiving] = useState(false);
  const [accessUnavailable, setAccessUnavailable] = useState(false);
  const overview = section === "overview";
  const request = useRef(0);
  // Focus and live events recheck the project alone. They must not discard an
  // in-flight refresh of reports, reminders or sharing after a successful edit.
  const detailsRequest = useRef(0);
  const loadAll = useCallback(async () => {
    const generation = ++request.current;
    detailsRequest.current = generation;
    setLoading(true);
    setError("");
    try {
      const [g, fRes, wRes, rRes, sRes] = await Promise.all([
        projectApi.getGoal(projectId, displayTimeZone()),
        overview ? projectApi.listFindings(projectId).catch(() => ({ findings: [] })) : { findings: [] },
        overview ? projectApi.listWatches(projectId).catch(() => ({ watches: [] })) : { watches: [] },
        overview
          ? projectApi.listReports(projectId).catch(() => ({ reports: [] as GoalReportArtifact[] }))
          : { reports: [] },
        projectApi.listShares(projectId).catch(() => undefined),
      ]);
      if (generation === request.current) setGoal(g);
      if (generation !== detailsRequest.current) return;
      setFindings(fRes.findings);
      setWatches(wRes.watches);
      setReports(rRes.reports);
      setAccessUnavailable(!sRes);
      setShares(sRes?.grants ?? []);
    } catch (err) {
      if (generation !== request.current) return;
      setGoal(undefined);
      setError(errorText(err));
    } finally {
      if (generation === request.current) setLoading(false);
    }
  }, [projectId, overview]);

  // A cold socket also validates the session. Give it time to start the first
  // read before falling back to HTTP, then revalidate after any coverage gap.
  const initial = useRef<number | undefined>(undefined);
  useEffect(() => {
    initial.current = window.setTimeout(() => {
      initial.current = undefined;
      void loadAll();
    }, 400);
    return () => clearTimeout(initial.current);
  }, [loadAll]);

  // A share or role can be removed in another window while this dashboard is open.
  const verifyAccess = useCallback(() => {
    const generation = ++request.current;
    void projectApi
      .getGoal(projectId, displayTimeZone())
      .then(
        (result) => {
          if (generation === request.current) setGoal(result);
        },
        () => {
          if (generation !== request.current) return;
          detailsRequest.current = 0;
          setGoal(undefined);
        },
      )
      .finally(() => {
        if (generation === request.current) setLoading(false);
      });
  }, [projectId]);
  useLiveEvents(
    ["authorization.access.changed", groupBusinessEvents.groupMemberChanged.type, ...Object.values(PROJECT_EVENTS)],
    verifyAccess,
    () => {
      clearTimeout(initial.current);
      initial.current = undefined;
      void loadAll();
    },
  );
  // A burst of task edits should refresh the projection once, even for a large import.
  const [taskRevision, setTaskRevision] = useState(0);
  const tasks = useMemo(
    () => new Set(goal?.bindings.filter((b) => b.resource.type === "todos.item").map((b) => b.resource.id)),
    [goal],
  );
  const events = useMemo(
    () => new Set(goal?.bindings.filter((b) => sourceKind(b) === "event").map((b) => b.resource.id)),
    [goal],
  );
  const followsCalendar = goal?.bindings.some((b) => sourceKind(b) === "calendar");
  useLiveEvents(events.size || followsCalendar ? ["calendar.event.*"] : [], (event) => {
    const data = event.data as { event?: string };
    if (followsCalendar || events.has(data.event ?? "")) setTaskRevision((n) => n + 1);
  });
  useLiveEvents(tasks.size ? ["todos.item.*"] : [], (event) => {
    const data = event.data as { item?: string; id?: string };
    if (tasks.has(data.item ?? data.id ?? "")) setTaskRevision((n) => n + 1);
  });
  useEffect(() => {
    if (!taskRevision) return;
    const timer = setTimeout(verifyAccess, 500);
    return () => clearTimeout(timer);
  }, [taskRevision, verifyAccess]);
  useEffect(() => {
    window.addEventListener("focus", verifyAccess);
    return () => window.removeEventListener("focus", verifyAccess);
  }, [verifyAccess]);

  // Give the side panel a live resource reference. The reader resolves it as the current user.
  const workspaceId = goal?.workspaceId;
  useEffect(() => {
    if (!workspaceId) return;
    const resource = { workspace: workspaceId, type: PROJECT_RESOURCE_TYPE, id: projectId };
    return provideSurface(
      () => ({
        moduleId: "projects",
        providerId: providerId("projects", "project"),
        surfaceId: "#/projects/p/" + encodeURIComponent(projectId) + "?section=" + section,
        resources: [resource],
        contentRefs: [
          {
            resource,
            ...capability(PROJECT_CAPABILITIES.goalGet, { projectId }, "Current project and its accessible references"),
          },
        ],
      }),
      "editor",
    );
  }, [workspaceId, projectId, section]);

  const myParticipant = goal?.participants.find((person) => person.userId === currentUserId);
  const isOwner = goal?.ownerId === currentUserId;
  const canManage = goal?.canManage ?? isOwner;
  const canCollect = goal?.state === "active" && (goal.canEdit ?? canManage);

  async function runBusy(key: string, work: () => Promise<void>, successMessage?: string) {
    setBusy(key);
    setError("");
    setNotice("");
    try {
      await work();
      if (successMessage) setNotice(successMessage);
      await loadAll();
      await identity.refresh();
    } catch (err) {
      setError(errorText(err));
    } finally {
      setBusy("");
    }
  }

  const link = `${workspaceOrigin()}/#/projects/p/${encodeURIComponent(projectId)}`;
  async function handleCopyGoalLink() {
    try {
      await navigator.clipboard.writeText(link);
      setNotice(t("projects.workspace.shareLinkCopied"));
    } catch {
      setNotice(t("projects.head.copiedError") + " " + link);
    }
  }

  if (loading && !goal) return <LoadingBar label={t("projects.workspace.loading")} />;
  if (!goal) return <PublishedProgress key={projectId} projectId={projectId} />;

  const watchFiles = new Map(
    goal.bindings
      .filter((item) => item.resource.type === FILE_RESOURCE)
      .map((item) => [
        item.resource.id,
        item.title ?? files.find((file) => file.id === item.resource.id)?.name ?? t("projects.file"),
      ]),
  );
  const selectedFile = watchFiles.has(watchFile) ? watchFile : "";
  const { focus: focusFindings, other: otherFindings } = buildDisplayFindings(findings);
  const collaborators = projectPeople(goal);
  const visibleAvatars = collaborators.slice(0, 3);
  const extraCollaborators = collaborators.length - visibleAvatars.length;

  const actions = (
    <>
      {canManage && goal.state === "active" && (
        <button
          type="button"
          className="prj-menu-action"
          aria-label={t("projects.edit")}
          title={t("projects.edit")}
          onClick={() => setEditing(true)}
        >
          <Pencil size={16} aria-hidden />
          <span>{t("projects.edit")}</span>
        </button>
      )}
      {isOwner && goal.state === "archived" && !projectRetention(goal)?.held && (
        <button type="button" className="prj-menu-action" onClick={() => setRemoving(true)}>
          {t("projects.delete")}
        </button>
      )}
      {canCollect && (
        <button
          type="button"
          className="prj-menu-action"
          disabled={busy !== ""}
          data-testid="goal-open-report-modal-btn"
          aria-label={t("projects.workspace.generateReportCta")}
          onClick={() => setReportModalOpen(true)}
        >
          <AppWindow size={16} aria-hidden />
          <span>{t("projects.workspace.generateReportCta")}</span>
        </button>
      )}
      {canManage && goal.state === "active" && (
        <button
          type="button"
          className="prj-menu-action"
          disabled={busy !== ""}
          data-testid="goal-archive-btn"
          aria-label={t("projects.archive")}
          title={t("projects.archive")}
          onClick={() => setArchiving(true)}
        >
          <Archive size={16} aria-hidden />
          <span>{t("projects.archive")}</span>
        </button>
      )}
      {canManage && goal.state !== "active" && (
        <button
          type="button"
          className="prj-menu-action"
          disabled={busy !== ""}
          data-testid="goal-reopen-btn"
          onClick={() =>
            void runBusy(
              "reopen",
              async () => {
                await projectApi.reopenGoal(goal.id);
              },
              t("projects.workspace.reopenedNotice"),
            )
          }
        >
          <RefreshCw size={16} aria-hidden />
          <span>{t("projects.reopen")}</span>
        </button>
      )}
      {!isOwner && !canCollect && (
        <button
          type="button"
          className="prj-menu-action"
          data-testid="goal-copy-link-btn"
          onClick={() => void handleCopyGoalLink()}
        >
          <Copy size={16} aria-hidden />
          <span>{t("projects.workspace.shareCopyLink")}</span>
        </button>
      )}
    </>
  );

  const renderFindingCard = (f: DisplayFinding) => (
    <article key={f.id} className={`dg-finding dg-finding-${f.severity}`} data-testid={`goal-finding-${f.kind}`}>
      <div className="dg-finding-head">
        <div className="dg-finding-title-wrap">
          <h3 className="dg-finding-title">{f.title}</h3>
          <div className="dc-chip-row">
            <span className={severityBadgeClass(f.severity)}>
              {f.severity === "high" && <TriangleAlert size={14} aria-hidden />}
              <span>{t(`projects.workspace.severity.${f.severity}`)}</span>
            </span>
            {f.sourcePath === "model" && (
              <span className="dg-badge dg-badge-ai" data-testid="goal-finding-source-ai">
                {t("projects.workspace.sourceAi")}
              </span>
            )}
            <span className="dg-badge dg-badge-neutral">{t(`projects.workspace.findingKind.${f.kind}`)}</span>
            {f.status !== "open" && (
              <span className={f.status === "resolved" ? "dg-badge dg-badge-ok" : "dg-badge dg-badge-neutral"}>
                {t(`projects.workspace.findingStatus.${f.status}`)}
              </span>
            )}
          </div>
        </div>
        {canCollect && f.status === "open" && (
          <div className="dg-finding-actions">
            <button
              type="button"
              className="dg-btn dg-btn-sm dg-btn-ghost"
              disabled={busy !== ""}
              onClick={() =>
                void runBusy(`find-${f.id}`, async () => {
                  for (const fid of f.ids) await projectApi.updateFindingStatus(goal.id, fid, "acknowledged");
                })
              }
            >
              {t("projects.workspace.acknowledge")}
            </button>
            <button
              type="button"
              className="dg-btn dg-btn-sm dg-btn-ghost"
              disabled={busy !== ""}
              onClick={() =>
                void runBusy(`find-${f.id}`, async () => {
                  for (const fid of f.ids) await projectApi.updateFindingStatus(goal.id, fid, "resolved");
                })
              }
            >
              {t("projects.workspace.resolve")}
            </button>
          </div>
        )}
      </div>
      <p className="dg-finding-body">{f.summary}</p>
      {f.anchors.length > 0 && (
        <div className="dc-chip-row">
          {f.anchors.map((a, idx) => {
            const href = passageAnchorHref(a.resource, a.anchor, a.revision ? { revision: a.revision } : undefined);
            return href ? (
              <a key={idx} href={href} className="dg-source-chip">
                <LinkIcon size={14} aria-hidden />
                <span>
                  {t("projects.workspace.openSourceLink")} #{idx + 1}
                </span>
              </a>
            ) : null;
          })}
        </div>
      )}
    </article>
  );

  return (
    <section className="dg-dashboard" data-testid="goal-dashboard" aria-labelledby="goal-dash-title">
      <CurrentProjectPreferences.Provider value={preferences}>
        <header className="dg-hero">
          <div className="dg-hero-main">
            <button
              type="button"
              className="dg-back-link"
              aria-label={t("projects.back")}
              title={t("projects.back")}
              onClick={onBack}
            >
              <ArrowLeft size={16} aria-hidden />
            </button>
            <div className="dg-hero-title-row">
              <span className="prj-project-symbol">
                <FolderKanban size={20} aria-hidden />
              </span>
              <h1 id="goal-dash-title" className="dg-hero-title" title={goal.title} data-testid="goal-dashboard-title">
                {goal.title}
              </h1>
              <span className={goalStateBadgeClass(goal.state)} data-testid="goal-dashboard-state">
                {t(`projects.workspace.state.${goal.state}`)}
              </span>
            </div>
          </div>
          <ProjectTabs key={goal.id} title={goal.title} section={section} select={setSection} />
          <div className="dg-hero-actions">
            {section === "progress" && <div className="prj-progress-host" ref={setProgressHost} />}
            <div className="dg-share-pill">
              <span className="dg-avatar-stack">
                {visibleAvatars.map((person) => (
                  <PersonChip
                    key={person.userId}
                    id={person.userId}
                    name={person.name ?? person.email}
                    avatarOnly
                    className="prj-avatar"
                  />
                ))}
              </span>
              <button
                type="button"
                data-testid={isOwner ? "goal-share-btn" : "goal-participants-btn"}
                onClick={() => setShareOpen(true)}
                aria-label={t(canManage ? "projects.workspace.shareButton" : "projects.workspace.accessButton")}
                title={t("projects.workspace.participantsHeading")}
              >
                {extraCollaborators > 0 && <span className="dg-avatar-more">+{extraCollaborators}</span>}
                <Share2 size={14} aria-hidden />
                <span>{canManage ? t("projects.workspace.shareButton") : t("projects.workspace.accessButton")}</span>
              </button>
            </div>

            <Popover
              open={actionsOpen}
              onOpenChange={setActionsOpen}
              align="end"
              triggerClassName="prj-project-menu"
              triggerLabel={t("projects.workspace.actions")}
              trigger={<Ellipsis size={20} />}
            >
              <div className="prj-menu prj-project-actions">
                <div className="prj-action-heading">
                  <strong>{goal.title}</strong>
                  {myParticipant && (
                    <span className="dg-badge dg-badge-neutral" data-testid="goal-dashboard-my-role">
                      {t(`workspace.project.role.${myParticipant.role}`)}
                    </span>
                  )}
                </div>
                {/* oxlint-disable-next-line jsx-a11y/click-events-have-key-events, jsx-a11y/no-static-element-interactions -- Child buttons activate with mouse and keyboard. */}
                <div onClick={() => setActionsOpen(false)}>{actions}</div>
              </div>
            </Popover>
          </div>
        </header>

        {notice && (
          <output className="dc-status" data-testid="goal-dashboard-notice" style={{ margin: 0 }}>
            {notice}
            <button type="button" aria-label={t("projects.head.dismiss")} onClick={() => setNotice("")}>
              <X size={16} />
            </button>
          </output>
        )}
        {error && (
          <p className="dc-error" role="alert" data-testid="goal-dashboard-error" style={{ margin: 0 }}>
            {error}
          </p>
        )}
        <section
          className="prj-body"
          key={section}
          aria-label={goal.title + " · " + t(`projects.nav.${section}`)}
          // oxlint-disable-next-line jsx-a11y/no-noninteractive-tabindex -- The project pane must be focusable so keyboard users can scroll its content.
          tabIndex={0}
        >
          {section !== "progress" && (goal.summary || goal.deadlineAt) && (
            <div className="prj-description">
              {goal.summary && <p className="dg-hero-summary">{goal.summary}</p>}
              {goal.deadlineAt && (
                <span className="dg-badge dg-badge-neutral">
                  <Clock3 size={14} aria-hidden />
                  <span>{t("projects.workspace.deadlineDue", { when: formatWhen(goal.deadlineAt, locale) })}</span>
                </span>
              )}
            </div>
          )}
          {section === "related" && (
            <div className="prj-actions">
              <a href={"#/projects/team/" + encodeURIComponent(goal.id)}>
                {t("projects.pulse.link")}
                <ChevronRight size={16} />
              </a>
            </div>
          )}
          {section === "overview" ? (
            <ProjectOverview
              reload={loadAll}
              goal={goal}
              files={files}
              watches={watches}
              select={setSection}
              materials={<Materials goal={goal} files={files} canEdit={canCollect} reload={loadAll} />}
              checks={
                <section className="dg-card" data-testid="goal-advisor-section">
                  <div className="dg-card-head">
                    <div>
                      <h2 className="dg-card-heading">
                        <FactCheck size={18} aria-hidden />
                        <span>{t("projects.workspace.advisorFocusHeading")}</span>
                      </h2>
                    </div>
                    <div className="dc-chip-row">
                      {focusFindings.length > 0 && (
                        <span className="dg-badge dg-badge-danger">
                          {t("projects.workspace.focusCountBadge", { count: focusFindings.length })}
                        </span>
                      )}
                      {canCollect && goal.state === "active" && (
                        <button
                          type="button"
                          className="dg-btn dg-btn-sm dg-btn-ghost"
                          disabled={busy !== ""}
                          data-testid="goal-run-advisor-btn"
                          onClick={() =>
                            void runBusy(
                              "advisor",
                              async () => {
                                await projectApi.runAdvisor(goal.id);
                              },
                              t("projects.workspace.advisorCompleted"),
                            )
                          }
                        >
                          <RefreshCw size={16} aria-hidden />
                          <span>{t("projects.workspace.runAdvisorShort")}</span>
                        </button>
                      )}
                    </div>
                  </div>

                  {focusFindings.length === 0 && otherFindings.length === 0 ? (
                    <p className="dg-item-meta">{t("projects.workspace.advisorEmpty")}</p>
                  ) : (
                    <>
                      {focusFindings.length === 0 ? (
                        <p className="dg-item-meta">{t("projects.workspace.advisorAllClear")}</p>
                      ) : (
                        <div className="dg-list">{focusFindings.map(renderFindingCard)}</div>
                      )}

                      {otherFindings.length > 0 && (
                        <div className="dg-disclosure-wrap">
                          <button
                            type="button"
                            className="dg-disclosure-btn"
                            aria-expanded={otherFindingsOpen}
                            data-testid="goal-advisor-other-toggle"
                            onClick={() => setOtherFindingsOpen((v) => !v)}
                          >
                            {otherFindingsOpen ? (
                              <ChevronDown size={16} aria-hidden />
                            ) : (
                              <ChevronRight size={16} aria-hidden />
                            )}
                            <span>{t("projects.workspace.advisorOtherToggle", { count: otherFindings.length })}</span>
                          </button>
                          {otherFindingsOpen && (
                            <div className="dg-list" style={{ marginTop: "10px" }}>
                              {otherFindings.map(renderFindingCard)}
                            </div>
                          )}
                        </div>
                      )}
                    </>
                  )}
                </section>
              }
            >
              <section className="dg-card">
                <div data-testid="goal-reports-section" className="dg-subblock">
                  <div className="dg-subhead">
                    <span className="dg-subhead-label">
                      {t("projects.workspace.briefingsRailHeading", { count: reports.length })}
                    </span>
                    {canCollect && (
                      <button
                        type="button"
                        className="dg-btn dg-btn-xs dg-btn-ghost"
                        onClick={() => setReportModalOpen(true)}
                      >
                        <Plus size={16} aria-hidden />
                        <span>{t("projects.workspace.generateReportShort")}</span>
                      </button>
                    )}
                  </div>

                  {!!reports.length && (
                    <div className="dg-list">
                      {reports.map((r) => (
                        <article key={r.id} className="dg-item" data-testid={`goal-report-card-${r.format}`}>
                          <div className="dg-item-top">
                            <div className="dc-chip-row" style={{ minWidth: 0 }}>
                              <ReportFormatIcon format={r.format} />
                              <span className="dg-item-title" data-testid={`goal-report-link-${r.format}`}>
                                <SourceLink href={r.href} title={r.title}>
                                  {r.title}
                                </SourceLink>
                              </span>
                            </div>
                            <span className="dg-badge dg-badge-primary">
                              {t(`projects.workspace.reportFormat.${r.format}`)}
                            </span>
                          </div>
                          <p className="dg-item-meta">
                            {t("projects.workspace.evidenceRefsCount", { count: r.evidenceRefs.length })} ·{" "}
                            {formatWhen(r.createdAt, locale)}
                          </p>
                        </article>
                      ))}
                    </div>
                  )}
                </div>
              </section>
              <section className="dg-card">
                <div className="dg-subhead">
                  <h2 id="project-reminders" tabIndex={-1} className="dg-subhead-label">
                    {t("projects.watchList")}
                  </h2>
                  {canCollect && (
                    <button
                      type="button"
                      className="dg-btn dg-btn-xs dg-btn-ghost"
                      onClick={() => setWatchFormOpen((value) => !value)}
                    >
                      <Plus size={16} aria-hidden />
                      {t("projects.workspace.addWatchToggle")}
                    </button>
                  )}
                </div>
                <div className="dg-list">
                  {watches.map((w) => (
                    <div
                      key={w.id}
                      className={`dg-item ${w.status === "triggered" ? "dg-item-triggered" : ""}`}
                      data-testid={`goal-watch-${w.status}`}
                    >
                      <div className="dg-item-top">
                        <strong className="dg-item-title">{w.conditionSummary}</strong>
                        <span className={watchStatusBadgeClass(w.status)}>
                          {t(`projects.workspace.watchStatus.${w.status}`)}
                        </span>
                      </div>
                      <div className="dc-chip-row">
                        <span className="dg-badge dg-badge-neutral">{t(`projects.workspace.watchKind.${w.kind}`)}</span>
                        {typeof w.target.triggerAt === "string" && (
                          <time dateTime={w.target.triggerAt}>{formatWhen(w.target.triggerAt, locale)}</time>
                        )}
                        {canCollect && w.status === "watching" && (
                          <button
                            type="button"
                            className="dg-btn dg-btn-xs dg-btn-ghost"
                            onClick={() =>
                              void runBusy(`dismiss-${w.id}`, async () => {
                                await projectApi.dismissWatch(goal.id, w.id);
                              })
                            }
                          >
                            {t("projects.workspace.dismissWatch")}
                          </button>
                        )}
                      </div>
                    </div>
                  ))}
                </div>
                {watchFormOpen && canCollect && (
                  <form
                    className="dg-inline-form"
                    onSubmit={(e) => {
                      e.preventDefault();
                      if (!watchSummary.trim()) return;
                      void runBusy("add-watch", async () => {
                        await projectApi.createWatch({
                          projectId: goal.id,
                          kind: selectedFile ? "file_change" : "date",
                          target: selectedFile
                            ? { resourceType: FILE_RESOURCE, resourceId: selectedFile }
                            : { triggerAt: reminderInstant(watchDue) },
                          conditionSummary: watchSummary.trim(),
                        });
                        setWatchSummary("");
                        setWatchFile("");
                        setWatchDue("");
                        setWatchFormOpen(false);
                      });
                    }}
                  >
                    <input
                      type="text"
                      className="dg-input"
                      value={watchSummary}
                      placeholder={t("projects.workspace.watchPlaceholder")}
                      onChange={(e) => setWatchSummary(e.target.value)}
                    />
                    {watchFiles.size > 0 && (
                      <SelectControl
                        aria-label={t("projects.watchTarget")}
                        value={selectedFile}
                        onChange={(event) => setWatchFile(event.target.value)}
                      >
                        <option value="">{t("projects.watchTime")}</option>
                        {[...watchFiles].map(([id, name]) => (
                          <option key={id} value={id}>
                            {t("projects.watchChanges", { name })}
                          </option>
                        ))}
                      </SelectControl>
                    )}
                    {!selectedFile && (
                      <LocalDateField
                        required
                        type="datetime-local"
                        className="dg-input"
                        value={watchDue}
                        aria-label={t("projects.workspace.watchDateLabel")}
                        onChange={(e) => setWatchDue(e.target.value)}
                      />
                    )}
                    <div style={{ display: "flex", justifyContent: "flex-end", gap: "8px" }}>
                      <button
                        type="button"
                        className="dg-btn dg-btn-sm dg-btn-ghost"
                        onClick={() => setWatchFormOpen(false)}
                      >
                        {t("projects.workspace.cancel")}
                      </button>
                      <button
                        type="submit"
                        className="dc-primary dg-btn dg-btn-sm"
                        disabled={busy !== "" || !watchSummary.trim() || (!selectedFile && !watchDue)}
                      >
                        {t("projects.workspace.addWatchSubmit")}
                      </button>
                    </div>
                  </form>
                )}
              </section>
            </ProjectOverview>
          ) : section === "graph" ? (
            <ProjectGraph key={goal.id} goal={goal} refresh={verifyAccess} />
          ) : section === "people" ? (
            <Stakeholders share={() => setShareOpen(true)} goal={goal} currentUserId={currentUserId} reload={loadAll} />
          ) : section === "approvals" ? (
            <ProjectApprovals goal={goal} canEdit={canCollect} reload={loadAll} />
          ) : (
            <ProjectSections
              progressHost={progressHost}
              editProject={() => setEditing(true)}
              section={section}
              goal={goal}
              canEdit={canCollect}
              reviewNotes={reviewNotes}
              setReviewNotes={setReviewNotes}
              reload={loadAll}
            />
          )}
        </section>
      </CurrentProjectPreferences.Provider>
      {editing && (
        <ProjectForm
          workspaceId={goal.workspaceId}
          project={goal}
          close={() => setEditing(false)}
          saved={() => {
            setEditing(false);
            void loadAll();
          }}
        />
      )}
      {removing && (
        <Dialog title={t("projects.delete")} className="prj-dialog" onClose={() => setRemoving(false)}>
          <p>{t("projects.deleteNote")}</p>
          <div className="dialog-actions">
            <button type="button" className="text-button" disabled={!!busy} onClick={() => setRemoving(false)}>
              {t("workspace.cancel")}
            </button>
            <button
              type="button"
              className="primary"
              disabled={!!busy}
              onClick={async () => {
                setBusy("delete");
                try {
                  await projectApi.remove(goal.id, goal.version);
                  void identity.refresh();
                  onBack();
                } catch (reason) {
                  setBusy("");
                  setRemoving(false);
                  setError(errorText(reason));
                }
              }}
            >
              {t("projects.delete")}
            </button>
          </div>
        </Dialog>
      )}
      {archiving && canManage && goal.state === "active" && (
        <ArchiveProject
          goal={goal}
          close={() => setArchiving(false)}
          archived={(project) => {
            setGoal(project);
            setArchiving(false);
            setNotice(t("projects.workspace.archivedNotice"));
            void identity.refresh();
          }}
        />
      )}
      {reportModalOpen && canCollect && (
        <GenerateBriefingModal goal={goal} refresh={loadAll} close={() => setReportModalOpen(false)} />
      )}
      {shareOpen && (
        <ShareGoalModal
          goal={goal}
          shares={shares}
          canManage={canManage}
          link={link}
          updated={(grants) => {
            setShares(grants);
            void loadAll();
          }}
          onClose={() => setShareOpen(false)}
          unavailable={accessUnavailable}
          retry={loadAll}
        />
      )}
    </section>
  );
}
