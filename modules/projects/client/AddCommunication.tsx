import { useT } from "@open-workspace/client-core/i18n";
import { isProjectCommunication } from "@open-workspace/client-core/project-communication";
import type { ProjectPickerTarget } from "@open-workspace/client-core/project-communication";
import { errorText, Modal } from "@open-workspace/client-core/shell";
import { UserText } from "@open-workspace/client-core/text";
import { X } from "@open-workspace/client-core/ui/icons";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { SelectControl } from "@open-workspace/client-core/ui/Select";
import { anchorQuoteOf } from "@open-workspace/core/anchors";
import type { ActiveGoalSummary } from "@open-workspace/core/projects";
import { useEffect, useId, useState } from "react";
import { createRoot } from "react-dom/client";
import { projectApi } from "./project-api";
import { communicationProjects } from "./project-context";
import "./project-sections.css";

let dismiss: (() => void) | undefined;

export function openAddCommunication(target: ProjectPickerTarget) {
  dismiss?.();
  const holder = document.createElement("div");
  document.body.append(holder);
  const root = createRoot(holder);
  function close() {
    if (dismiss !== close) return;
    dismiss = undefined;
    root.unmount();
    holder.remove();
  }
  dismiss = close;
  root.render(<AddCommunication target={target} close={close} />);
}

function AddCommunication({ target, close }: { target: ProjectPickerTarget; close(): void }) {
  const t = useT();
  const heading = useId();
  const [projects, setProjects] = useState<ActiveGoalSummary[]>();
  const [selected, select] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [saved, setSaved] = useState<ActiveGoalSummary>();
  const { resource, anchor, revision } = target;
  const task = anchor.kind === "task";
  const quote = task ? target.taskTitle : anchorQuoteOf(anchor)?.exact;
  const title = t(task ? "projects.work.linkTask" : "projects.communication.add");
  const project = projects?.find((row) => row.id === selected);

  useEffect(() => {
    let current = true;
    void communicationProjects(target)
      .then(({ projects, selected }) => {
        if (!current) return;
        setProjects(projects);
        select(selected ?? "");
      })
      .catch((failure) => {
        if (current) setError(errorText(failure));
      });
    return () => {
      current = false;
    };
  }, [target]);

  async function add() {
    if (!project || !quote || busy) return;
    if (!task && !isProjectCommunication(anchor)) return;
    setBusy(true);
    setError("");
    try {
      if (task) await projectApi.bindResource({ projectId: project.id, resource, bindingRole: "supporting" });
      else
        await projectApi.bindResource({
          projectId: project.id,
          resource,
          bindingRole: "supporting",
          communication: { ...anchor, quote: { exact: quote } },
          ...(anchor.kind === "message" && revision ? { pinnedRevision: revision } : {}),
        });
      setSaved(project);
    } catch (failure) {
      setError(errorText(failure));
    } finally {
      setBusy(false);
    }
  }

  return (
    <Modal
      labelledBy={heading}
      className="psect-dialog"
      onClose={() => {
        if (!busy) close();
      }}
    >
      <div className="psect-header">
        <h2 id={heading}>{title}</h2>
        <button type="button" disabled={busy} onClick={close} aria-label={t("projects.panel.close")}>
          <X size={18} aria-hidden />
        </button>
      </div>
      {saved ? (
        <div className="psect-stack">
          <p>
            <output>
              {t(task ? "projects.work.linked" : "projects.communication.saved", { project: saved.title })}
            </output>
          </p>
          <a
            href={
              "#/projects/p/" + encodeURIComponent(saved.id) + (task ? "?section=progress" : "?section=communication")
            }
            onClick={close}
          >
            {t("projects.form.open")}
          </a>
        </div>
      ) : (
        <div className="psect-stack">
          <section className="psect-communication-preview">
            <span className="psect-communication-badge">
              {task ? t("projects.panel.kind.task") : t(`projects.communication.kind.${anchor.kind}`)}
            </span>
            <blockquote className="psect-communication-quote" dir="auto">
              {quote}
            </blockquote>
          </section>
          <p>{t(task ? "projects.work.privacy" : "projects.communication.privacy")}</p>
          {error && <p role="alert">{error}</p>}
          {!quote ? (
            <p role="alert">{t("projects.communication.noText")}</p>
          ) : !projects ? (
            !error && <LoadingBar label={t("projects.panel.loading")} />
          ) : !projects.length ? (
            <>
              <p>{t("projects.communication.none")}</p>
              <a href="#/projects" onClick={close}>
                {t("projects.communication.browse")}
              </a>
            </>
          ) : (
            <>
              {project ? (
                <div className="psect-tools">
                  <strong>
                    <UserText>{project.title}</UserText>
                  </strong>
                  {projects.length > 1 && (
                    <button type="button" disabled={busy} onClick={() => select("")}>
                      {t("projects.context.change")}
                    </button>
                  )}
                </div>
              ) : (
                <label>
                  {t("projects.communication.choose")}
                  <SelectControl disabled={busy} value={selected} onChange={(event) => select(event.target.value)}>
                    <option value="" disabled>
                      {t("projects.context.choose")}
                    </option>
                    {projects.map((item) => (
                      <option key={item.id} value={item.id}>
                        {item.title}
                      </option>
                    ))}
                  </SelectControl>
                </label>
              )}
              <div className="psect-tools">
                <button type="button" disabled={busy} onClick={close}>
                  {t("workspace.cancel")}
                </button>
                <button type="button" disabled={busy || !project} className="psect-primary" onClick={() => void add()}>
                  {title}
                </button>
              </div>
            </>
          )}
        </div>
      )}
    </Modal>
  );
}
