import { useCallback, useEffect, useState } from "react";
import { callCapability } from "@open-workspace/client-core/capabilities";
import { useProjectIdentity, type EditorGoalSlotProps } from "@open-workspace/client-core/project-identity";
import { useT } from "@open-workspace/client-core/i18n";
import { errorText } from "@open-workspace/client-core/shell";
import { UserText } from "@open-workspace/client-core/text";
import { SelectControl } from "@open-workspace/client-core/ui/Select";
import {
  PROJECT_CAPABILITIES,
  type GoalReportArtifact,
} from "@open-workspace/core/projects";
import { ExternalLink } from "@open-workspace/client-core/ui/icons";
import { FILE_RESOURCE } from "@open-workspace/core/surface";
import { scheduledProject } from "./project-context";

/*
 * Project context and report sources (ADR 0117).
 *
 * Strictly invisible (`null`) unless:
 *   (a) The open Drive/Office file is bound to an active Project in which the caller participates, OR
 *   (b) The open file is a generated Project Report with verified `[E#]` evidence references.
 */

export default function EditorGoalBar({ fileId, fileName }: EditorGoalSlotProps) {
  const t = useT();
  const { resourceGoals, snapshot, refresh } = useProjectIdentity({ type: FILE_RESOURCE, id: fileId });
  const [selection, select] = useState<{ scope: string; id?: string; manual?: boolean }>();
  const scope = JSON.stringify([snapshot?.workspaceId, snapshot?.userId, fileId, resourceGoals.map(goal => goal.id).sort()]);
  const resolved = selection?.scope === scope;
  const manual = resolved && selection.manual === true;
  const [report, setReport] = useState<GoalReportArtifact | undefined>();
  const [drawerOpen, setDrawerOpen] = useState(false);
  const [busy, setBusy] = useState("");
  const [statusNote, setStatusNote] = useState("");
  const [error, setError] = useState("");

  useEffect(() => {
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
    return () => { active = false; };
  }, [fileId]);

  const primaryGoal = resourceGoals.length === 1 ? resourceGoals[0] : resourceGoals.find(goal => resolved && goal.id === selection.id);
  useEffect(() => {
    if (!snapshot || resourceGoals.length < 2 || manual || busy) return;
    const ids = resourceGoals.map(goal => goal.id);
    let timer: number | undefined;
    let generation = 0;
    const refreshSchedule = () => {
      window.clearTimeout(timer);
      const request = ++generation;
      void scheduledProject(snapshot, ids).then(match => {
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
      const pinnedRevision = current?.nativeRevision !== undefined
        ? `collab:${current.nativeRevision}`
        : current?.contentRevision;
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
      const noteTag = current?.nativeRevision !== undefined
        ? `collab:${current.nativeRevision} · ${primaryGoal.title}`
        : primaryGoal.title;
      await callCapability(PROJECT_CAPABILITIES.goalBind, {
        projectId: primaryGoal.id,
        resource: { workspace: snapshot?.workspaceId, type: FILE_RESOURCE, id: fileId },
        bindingRole: "primary_artifact",
        title: fileName,
        ...(current?.nativeRevision !== undefined ? { pinnedRevision: `collab:${current.nativeRevision}`, pinnedNativeRevision: current.nativeRevision } : {}),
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

  if (!primaryGoal && !resolved && !report) return null;

  return (
    <>
      <div
        data-testid="editor-goal-context-bar"
        role="region"
        aria-label={t("projects.editorBar.regionLabel")}
        style={{
          display: "flex",
          flexWrap: "wrap",
          alignItems: "center",
          justifyContent: "space-between",
          gap: "8px 12px",
          padding: "6px 14px",
          background: "var(--ow-color-surface-container-low)",
          borderBottom: "1px solid var(--ow-color-outline-variant)",
          fontSize: "var(--ow-font-size-12)",
          color: "var(--ow-color-on-surface)",
        }}
      >
        <div style={{ display: "flex", flexWrap: "wrap", alignItems: "center", gap: "8px" }}>
          {resourceGoals.length > 1 && resolved && !primaryGoal && (
            <SelectControl aria-label={t("projects.context.choose")} disabled={!!busy} value=""
              style={{ maxWidth: "min(320px, 80vw)" }}
              onChange={event => {
                select({ scope, id: event.target.value, manual: true });
                setStatusNote("");
                setError("");
              }}>
              <option value="" disabled>{t("projects.context.choose")}</option>
              {resourceGoals.map(goal => <option key={goal.id} value={goal.id}>{goal.title}</option>)}
            </SelectControl>
          )}
          {primaryGoal && (
            <>
              <span style={{ fontWeight: 500 }}>{t("projects.editorBar.goalPrefix")}</span>
              <a
                href={`#/projects/p/${encodeURIComponent(primaryGoal.id)}`}
                data-testid="editor-goal-link"
                style={{ fontWeight: 600, color: "var(--ow-color-primary)", textDecoration: "none" }}
              >
                <UserText>{primaryGoal.title}</UserText>
              </a>
              <span style={{ color: "var(--ow-color-on-surface-variant)" }}>
                · {t(`workspace.project.role.${primaryGoal.myRole}`)}
              </span>
              {resourceGoals.length > 1 && (
                <button type="button" className="text-button" disabled={!!busy} onClick={() => select({ scope, manual: true })}>
                  {t("projects.context.change")}
                </button>
              )}
            </>
          )}
          {report && (
            <button
              type="button"
              className="text-button"
              data-testid="editor-attached-chain-toggle"
              aria-expanded={drawerOpen}
              onClick={() => setDrawerOpen((prev) => !prev)}
            >
              {t("projects.editorBar.attachedChain", { count: report.evidenceRefs.length })}
            </button>
          )}
          {statusNote && <span role="status" data-testid="editor-goal-status" style={{ color: "var(--ow-color-on-success-container)" }}>{statusNote}</span>}
          {error && <span role="alert" style={{ color: "var(--ow-color-error)" }}>{error}</span>}
        </div>

        <div style={{ display: "flex", alignItems: "center", gap: "8px" }}>
          {primaryGoal?.canCollectEvidence && (
            <button
              type="button"
              className="text-button"
              disabled={busy !== ""}
              data-testid="editor-goal-pin-version-btn"
              onClick={() => void handlePinVersion()}
            >
              {busy === "pin" ? t("projects.editorBar.working") : t("projects.editorBar.pinVersion")}
            </button>
          )}
          {primaryGoal?.canDecide && (
            <button
              type="button"
              className="text-button"
              disabled={busy !== ""}
              data-testid="editor-goal-approve-lock-btn"
              onClick={() => void handlePinAndLock()}
            >
              {busy === "approve" ? t("projects.editorBar.working") : t("projects.editorBar.pinAndLock")}
            </button>
          )}
        </div>
      </div>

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
              {t("projects.editorBar.openGoalFromReport")} <ExternalLink size={14} aria-hidden/>
            </a>
          </p>
          {report.evidenceRefs.length === 0 ? (
            <p style={{ fontSize: "var(--ow-font-size-12)", color: "var(--ow-color-on-surface-variant)" }}>
              {t("projects.editorBar.noEvidenceRefs")}
            </p>
          ) : (
            <ul style={{ listStyle: "none", padding: 0, margin: 0, display: "flex", flexDirection: "column", gap: "8px" }}>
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
                    target="_blank" rel="noopener noreferrer"
                    title={t("projects.panel.newTab", { name: ref.label })}
                    data-testid={`report-chain-ref-${ref.tag}`}
                    style={{ fontSize: "var(--ow-font-size-12)", color: "var(--ow-color-primary)" }}
                  >
                    {t("projects.editorBar.jumpToSource")} <ExternalLink size={14} aria-hidden/>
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
