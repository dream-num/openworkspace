import { appById } from "@open-workspace/client-core/apps";
import { useT } from "@open-workspace/client-core/i18n";
import { useLiveEvents } from "@open-workspace/client-core/live";
import { workspaceLink } from "@open-workspace/client-core/server";
import type { PendingAction } from "@open-workspace/client-core/ui/usePendingAction";
import { requestPage } from "@open-workspace/core/request";
import { useEffect, useState } from "react";
import { todosApi } from "./todos";
import type { Todo } from "./todos";

export function TodoDraftReview({
  todo,
  agent,
  expanded,
  actions,
  onChange,
  onError,
  onSubmitted,
}: {
  todo: Todo;
  agent?: string;
  expanded: boolean;
  actions: PendingAction;
  onChange(todo: Todo): void;
  onError(error: unknown): void;
  onSubmitted(): void;
}) {
  const t = useT();
  const [instruction, setInstruction] = useState("");
  const work = todo.agentWork;
  useLiveEvents(["todos.item.changed"], (event) => {
    if (event.subject === todo.id)
      void todosApi.items({ ids: [todo.id] }).then(([found]) => {
        if (found) onChange(found);
      }, onError);
  });
  // A stopped worker or a pending approval can change progress before the task handler emits another event.
  useEffect(() => {
    if (work?.state !== "working" && work?.state !== "queued") return;
    let active = true;
    let timer: number;
    function refresh() {
      timer = window.setTimeout(() => {
        void todosApi
          .items({ ids: [todo.id] })
          .then(
            ([found]) => {
              if (active && found) onChange(found);
            },
            () => {},
          )
          .finally(() => {
            if (active) refresh();
          });
      }, 3000);
    }
    refresh();
    return () => {
      active = false;
      window.clearTimeout(timer);
    };
  }, [todo.id, work?.state, onChange]);
  function decide(key: string, operation: () => Promise<Todo>) {
    void actions.run(key, async () => {
      try {
        onChange(await operation());
        setInstruction("");
        onSubmitted();
      } catch (error) {
        onError(error);
      }
    });
  }
  const canAsk = todo.canDelegate && expanded;
  return (
    <>
      {work && (
        <p>
          <output>{t(`calendar.tasks.draft.${work.state}`)}</output>
        </p>
      )}
      {work?.file && (
        <p>
          <a href={`#/file/${encodeURIComponent(work.file)}`}>{t("calendar.tasks.draft.open")}</a>
        </p>
      )}
      {work?.acceptedLink && work.file && work.acceptedDigest && appById("flows") && (
        <p>
          <a href={`#/flows/report/${encodeURIComponent(work.file)}/${work.acceptedDigest}`}>
            {t("calendar.tasks.draft.propose")}
          </a>
        </p>
      )}
      {work?.acceptedLink && (
        <label className="cal-draft-field">
          {t("calendar.tasks.draft.acceptedLink")}
          <input
            type="url"
            readOnly
            value={workspaceLink(work.acceptedLink)}
            onFocus={(event) => event.currentTarget.select()}
          />
        </label>
      )}
      {work?.error && <p role="alert">{work.error}</p>}
      {work?.request && (
        <p>
          <a href={requestPage(work.request)}>{t("calendar.tasks.draft.approval")}</a>
        </p>
      )}
      {todo.state === "open" && agent && (canAsk || work?.state === "in_review") && (
        <>
          <label className="cal-draft-field">
            {t(work?.state === "in_review" ? "calendar.tasks.draft.feedback" : "calendar.tasks.draft.instruction")}
            <textarea
              rows={2}
              disabled={!!actions.pending}
              maxLength={8192}
              value={instruction}
              onChange={(event) => setInstruction(event.target.value)}
            />
          </label>
          <div className="cal-draft-actions">
            {canAsk && (
              <button
                type="button"
                className="cal-tonal"
                {...actions.button("delegate")}
                onClick={() => decide("delegate", () => todosApi.delegate(todo.id, todo.version, instruction.trim()))}
              >
                {t("calendar.tasks.draft.delegate", { name: agent })}
              </button>
            )}
            {work?.state === "in_review" && (
              <>
                <button
                  type="button"
                  className="cal-text-button"
                  {...actions.button("revise", !instruction.trim() || !work.file)}
                  onClick={() =>
                    decide("revise", () => todosApi.review(todo.id, todo.version, "revise", instruction.trim()))
                  }
                >
                  {t("calendar.tasks.draft.revise")}
                </button>
                <button
                  type="button"
                  className="cal-tonal"
                  {...actions.button("accept", !work.file)}
                  onClick={() => decide("accept", () => todosApi.review(todo.id, todo.version, "accept"))}
                >
                  {t("calendar.tasks.draft.accept")}
                </button>
              </>
            )}
          </div>
        </>
      )}
    </>
  );
}
