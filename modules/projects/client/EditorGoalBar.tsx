import { callCapability } from "@open-workspace/client-core/capabilities";
import { useT } from "@open-workspace/client-core/i18n";
import { useProjectIdentity } from "@open-workspace/client-core/project-identity";
import type { EditorGoalSlotProps } from "@open-workspace/client-core/project-identity";
import { errorText } from "@open-workspace/client-core/shell";
import { UserText } from "@open-workspace/client-core/text";
import {
  BookOpen,
  ChevronDown,
  ChevronRight,
  ExternalLink,
  FolderKanban,
  Lock,
  Pin,
} from "@open-workspace/client-core/ui/icons";
import { scheduleLoad } from "@open-workspace/client-core/ui/lifecycle";
import { Popover } from "@open-workspace/client-core/ui/Popover";
import { pendingButton } from "@open-workspace/client-core/ui/usePendingAction";
import { PROJECT_CAPABILITIES } from "@open-workspace/core/projects";
import type { ActiveGoalSummary, GoalReportArtifact } from "@open-workspace/core/projects";
import { FILE_RESOURCE } from "@open-workspace/core/surface";
import { useCallback, useEffect, useRef, useState } from "react";
import { scheduledProject } from "./project-context";
import "./editor-projects.css";

function ProjectTitle({ project }: { project: ActiveGoalSummary }) {
  const t = useT();
  return (
    <>
      <span className="prj-editor-symbol">
        <FolderKanban size={18} />
      </span>
      <span className="prj-editor-name">
        <UserText>{project.title}</UserText>
        <span>{t(`workspace.project.role.${project.myRole}`)}</span>
      </span>
      <ChevronRight className="ow-mirror" size={18} />
    </>
  );
}

// ADR 0117 keeps report sources available even without an active project on the file.
export default function EditorGoalBar({ fileId, fileName, compact }: EditorGoalSlotProps) {
  const t = useT();
  const { resourceGoals, snapshot, refresh } = useProjectIdentity({ type: FILE_RESOURCE, id: fileId });
  const [selection, select] = useState<{ scope: string; id?: string; manual?: boolean }>();
  const scope = JSON.stringify([
    snapshot?.workspaceId,
    snapshot?.userId,
    fileId,
    resourceGoals.map((goal) => goal.id).sort(),
  ]);
  const resolved = selection?.scope === scope;
  const manual = resolved && selection.manual === true;
  const [report, setReport] = useState<GoalReportArtifact | undefined>();
  const [open, setOpen] = useState(false);
  const [choosing, setChoosing] = useState(false);
  const panel = useRef<HTMLDivElement>(null);
  const [drawerOpen, setDrawerOpen] = useState(false);
  const [busy, setBusy] = useState("");
  const [statusNote, setStatusNote] = useState("");
  const [error, setError] = useState("");

  useEffect(
    () =>
      scheduleLoad(() => {
        let active = true;
        setReport(undefined);
        setDrawerOpen(false);
        // Query whether this open Office file is a generated Project report.
        void callCapability<{ report?: GoalReportArtifact }>(PROJECT_CAPABILITIES.reportForResource, {
          resource: { workspace: snapshot?.workspaceId, type: FILE_RESOURCE, id: fileId },
        })
          .then((res) => {
            if (active) setReport(res.report);
          })
          .catch(() => undefined);
        return () => {
          active = false;
        };
      }),
    [fileId],
  );

  const primaryGoal =
    resourceGoals.length === 1 ? resourceGoals[0] : resourceGoals.find((goal) => resolved && goal.id === selection.id);
  useEffect(() => {
    if (!snapshot || resourceGoals.length < 2 || manual || busy) return;
    const ids = resourceGoals.map((goal) => goal.id);
    let timer: number | undefined;
    let generation = 0;
    const refreshSchedule = () => {
      window.clearTimeout(timer);
      const request = ++generation;
      void scheduledProject(snapshot, ids).then((match) => {
        if (request !== generation) return;
        select({ scope, id: match?.id });
        if (match) timer = window.setTimeout(refreshSchedule, Math.min(match.until - Date.now() + 50, 2_147_483_647));
      });
    };
    refreshSchedule();
    window.addEventListener("focus", refreshSchedule);
    return () => {
      generation++;
      window.clearTimeout(timer);
      window.removeEventListener("focus", refreshSchedule);
    };
  }, [snapshot, scope, manual, busy]);

  const handlePinVersion = useCallback(async () => {
    if (!primaryGoal || !snapshot) return;
    setBusy("pin");
    setError("");
    setStatusNote("");
    try {
      const current = await callCapability<{
        nativeRevision?: number;
        versionNumber?: number;
        contentRevision?: string;
      }>("office.version.current", { id: fileId }).catch(() => undefined);
      const pinnedRevision =
        current?.nativeRevision !== undefined ? `collab:${current.nativeRevision}` : current?.contentRevision;
      await callCapability(PROJECT_CAPABILITIES.goalBind, {
        projectId: primaryGoal.id,
        resource: { workspace: snapshot?.workspaceId, type: FILE_RESOURCE, id: fileId },
        bindingRole: "primary_artifact",
        title: fileName,
        ...(pinnedRevision ? { pinnedRevision } : {}),
        ...(current?.nativeRevision !== undefined ? { pinnedNativeRevision: current.nativeRevision } : {}),
      });
      setStatusNote(
        current?.versionNumber
          ? t("projects.editorBar.pinnedVersion", { version: current.versionNumber })
          : t("projects.editorBar.pinnedCurrent"),
      );
      await refresh();
    } catch (err) {
      setError(errorText(err));
    } finally {
      setBusy("");
    }
  }, [fileId, fileName, primaryGoal, refresh, snapshot, t]);

  const handlePinAndLock = useCallback(async () => {
    if (!primaryGoal || !snapshot) return;
    setBusy("approve");
    setError("");
    setStatusNote("");
    try {
      const current = await callCapability<{
        nativeRevision?: number;
        versionNumber?: number;
        contentRevision?: string;
      }>("office.version.current", { id: fileId }).catch(() => undefined);
      const noteTag =
        current?.nativeRevision !== undefined
          ? `collab:${current.nativeRevision} · ${primaryGoal.title}`
          : primaryGoal.title;
      await callCapability(PROJECT_CAPABILITIES.goalBind, {
        projectId: primaryGoal.id,
        resource: { workspace: snapshot?.workspaceId, type: FILE_RESOURCE, id: fileId },
        bindingRole: "primary_artifact",
        title: fileName,
        ...(current?.nativeRevision !== undefined
          ? { pinnedRevision: `collab:${current.nativeRevision}`, pinnedNativeRevision: current.nativeRevision }
          : {}),
      });
      await callCapability("drive.file.lock", { id: fileId, reason: noteTag });
      setStatusNote(t("projects.editorBar.pinnedAndLocked"));
      await refresh();
    } catch (err) {
      setError(errorText(err));
    } finally {
      setBusy("");
    }
  }, [fileId, fileName, primaryGoal, refresh, snapshot, t]);

  const hasProjects = !!primaryGoal || (resourceGoals.length > 1 && resolved);
  const showChoices = resourceGoals.length > 1 && (!primaryGoal || choosing);
  useEffect(() => {
    // Changing the project replaces the focused button with a link, or vice versa.
    if (open) panel.current?.querySelector<HTMLElement>(".prj-editor-project")?.focus();
  }, [open, showChoices]);

  if (!hasProjects && !report) return null;
  const triggerClass = compact ? "prj-editor-trigger prj-editor-compact" : "prj-editor-trigger";
  const label = t("projects.editorBar.regionLabel");
  const sourceLabel = report && t("projects.editorBar.attachedChain", { count: report.evidenceRefs.length });
  const sources = report && (
    <button
      type="button"
      data-testid="editor-attached-chain-toggle"
      className={hasProjects ? "prj-editor-action" : triggerClass}
      aria-label={sourceLabel}
      aria-expanded={drawerOpen}
      onClick={() => {
        setOpen(false);
        setDrawerOpen(!drawerOpen);
      }}
    >
      <BookOpen size={18} />
      <span aria-hidden={!hasProjects}>{sourceLabel}</span>
    </button>
  );

  return (
    <>
      {hasProjects ? (
        <Popover
          open={open}
          onOpenChange={(next) => {
            setOpen(next);
            if (!next) setChoosing(false);
          }}
          triggerClassName={triggerClass}
          triggerLabel={label}
          trigger={
            <>
              <FolderKanban size={18} />
              <span aria-hidden>{label}</span>
              <ChevronDown size={16} />
            </>
          }
        >
          <div className="prj-editor-panel" ref={panel}>
            {showChoices ? (
              <>
                <strong>{t("projects.context.choose")}</strong>
                {resourceGoals.map((goal) => (
                  <button
                    type="button"
                    key={goal.id}
                    className="prj-editor-project"
                    aria-current={goal.id === primaryGoal?.id || undefined}
                    disabled={!!busy}
                    onClick={() => {
                      select({ scope, id: goal.id, manual: true });
                      setChoosing(false);
                      setStatusNote("");
                      setError("");
                    }}
                  >
                    <ProjectTitle project={goal} />
                  </button>
                ))}
              </>
            ) : (
              primaryGoal && (
                <>
                  <a
                    className="prj-editor-project"
                    href={`#/projects/p/${encodeURIComponent(primaryGoal.id)}`}
                    data-testid="editor-goal-link"
                  >
                    <ProjectTitle project={primaryGoal} />
                  </a>
                  {resourceGoals.length > 1 && (
                    <button type="button" className="text-button" disabled={!!busy} onClick={() => setChoosing(true)}>
                      {t("projects.context.change")}
                    </button>
                  )}
                  {(primaryGoal.canCollectEvidence || primaryGoal.canDecide) && (
                    <div className="prj-editor-actions">
                      {primaryGoal.canCollectEvidence && (
                        <button
                          type="button"
                          className="prj-editor-action"
                          data-testid="editor-goal-pin-version-btn"
                          {...pendingButton(busy === "pin", !!busy, t("projects.editorBar.working"))}
                          onClick={() => void handlePinVersion()}
                        >
                          <Pin size={18} />
                          {t("projects.editorBar.pinVersion")}
                        </button>
                      )}
                      {primaryGoal.canDecide && (
                        <button
                          type="button"
                          className="prj-editor-action"
                          data-testid="editor-goal-approve-lock-btn"
                          {...pendingButton(busy === "approve", !!busy, t("projects.editorBar.working"))}
                          onClick={() => void handlePinAndLock()}
                        >
                          <Lock size={18} />
                          {t("projects.editorBar.pinAndLock")}
                        </button>
                      )}
                    </div>
                  )}
                  {statusNote && <output data-testid="editor-goal-status">{statusNote}</output>}
                  {error && <span role="alert">{error}</span>}
                </>
              )
            )}
            {sources}
          </div>
        </Popover>
      ) : (
        sources
      )}

      {drawerOpen && report && (
        <aside
          data-testid="editor-attached-chain-drawer"
          aria-label={t("projects.editorBar.drawerHeading")}
          style={{
            position: "fixed",
            top: "108px",
            insetInlineEnd: "16px",
            bottom: "24px",
            width: "340px",
            maxWidth: "calc(100vw - 32px)",
            boxSizing: "border-box",
            zIndex: 1100,
            overflowY: "auto",
            padding: "16px",
            borderRadius: "var(--ow-radius-12)",
            background: "var(--ow-color-surface)",
            border: "1px solid var(--ow-color-outline-variant)",
            boxShadow: "var(--ow-elevation-modal)",
          }}
        >
          <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", marginBottom: "10px" }}>
            <strong style={{ fontSize: "var(--ow-font-size-14)" }}>{t("projects.editorBar.drawerHeading")}</strong>
            <button type="button" className="text-button" onClick={() => setDrawerOpen(false)}>
              {t("projects.editorBar.closeDrawer")}
            </button>
          </div>
          <p style={{ fontSize: "var(--ow-font-size-12)", color: "var(--ow-color-on-surface-variant)", marginTop: 0 }}>
            {t("projects.editorBar.drawerLead")}
          </p>
          <p style={{ fontSize: "var(--ow-font-size-12)" }}>
            <a href={`#/projects/p/${encodeURIComponent(report.projectId)}`} target="_blank" rel="noopener noreferrer">
              {t("projects.editorBar.openGoalFromReport")} <ExternalLink size={14} aria-hidden />
            </a>
          </p>
          {report.evidenceRefs.length === 0 ? (
            <p style={{ fontSize: "var(--ow-font-size-12)", color: "var(--ow-color-on-surface-variant)" }}>
              {t("projects.editorBar.noEvidenceRefs")}
            </p>
          ) : (
            <ul
              style={{ listStyle: "none", padding: 0, margin: 0, display: "flex", flexDirection: "column", gap: "8px" }}
            >
              {report.evidenceRefs.map((ref) => (
                <li
                  key={`${ref.tag}-${ref.href}`}
                  style={{
                    padding: "8px 10px",
                    borderRadius: "var(--ow-radius-8)",
                    background: "var(--ow-color-surface-container-low)",
                    border: "1px solid var(--ow-color-outline-variant)",
                  }}
                >
                  <div style={{ fontSize: "var(--ow-font-size-12)", fontWeight: 600 }}>
                    [{ref.tag}] {ref.label}
                  </div>
                  <a
                    href={ref.href}
                    target="_blank"
                    rel="noopener noreferrer"
                    title={t("projects.panel.newTab", { name: ref.label })}
                    data-testid={`report-chain-ref-${ref.tag}`}
                    style={{ fontSize: "var(--ow-font-size-12)", color: "var(--ow-color-primary)" }}
                  >
                    {t("projects.editorBar.jumpToSource")} <ExternalLink size={14} aria-hidden />
                  </a>
                </li>
              ))}
            </ul>
          )}
        </aside>
      )}
    </>
  );
}
