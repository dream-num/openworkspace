import { useSession } from "@open-workspace/client-core/account";
import { callCapability } from "@open-workspace/client-core/capabilities";
import { useLocale, useT } from "@open-workspace/client-core/i18n";
import { useLiveEvents } from "@open-workspace/client-core/live";
import { displayTimeZone } from "@open-workspace/client-core/localization";
import { formatWhen } from "@open-workspace/client-core/model";
import { PersonChip } from "@open-workspace/client-core/people/PersonCard";
import type { TaskDiscussionProps } from "@open-workspace/client-core/project-identity";
import { errorText } from "@open-workspace/client-core/shell";
import { ArrowUp, MessagesSquare } from "@open-workspace/client-core/ui/icons";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { SelectControl } from "@open-workspace/client-core/ui/Select";
import { groupBusinessEvents } from "@open-workspace/core/groups";
import { conversationRoute } from "@open-workspace/core/navigation";
import { PROJECT_CAPABILITIES, PROJECT_EVENTS } from "@open-workspace/core/projects";
import type { ProjectRecord } from "@open-workspace/core/projects";
import { useEffect, useRef, useState } from "react";
import { projectApi } from "./project-api";
import { available } from "./project-groups";
import type { Message } from "./ProjectChat";
import { Follow } from "./ProjectProgress";
import { useProjectPreferences } from "./use-project-preferences";

type Props = { goal: ProjectRecord; taskId: string; reload(): void; compact?: boolean };
type Timeline = { root?: Message; messages: Message[] };

function readable(row: Message) {
  return !row.removed && !row.unavailable && !row.notice && !row.ephemeral && row.expiresAt === undefined;
}

export function TaskDiscussion({ goal, taskId, reload, compact }: Props) {
  const t = useT(),
    locale = useLocale();
  const me = useSession()?.principal?.user.id;
  const prefs = useProjectPreferences("home");
  const rooms = goal.bindings.filter((b) => b.space);
  const linked = goal.threads?.find((row) => row.taskId === taskId);
  const source = goal.bindings.find((b) => b.resource.type === "todos.item" && b.resource.id === taskId)?.taskSchedule
    ?.source;
  const origin = source?.type === "chat.conversation" && source.anchor?.kind === "message" ? source : undefined;
  const [choice, select] = useState("");
  const conversation = linked?.conversation ?? (choice || origin?.id || goal.progress?.roomId);
  const room = rooms.find((b) => b.resource.id === conversation)?.space;
  const root = linked?.root;
  const [revision, refresh] = useState(0);
  const [page, setPage] = useState<Timeline | null>();
  const [draft, setDraft] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const retry = useRef<{ text: string; id: string; room: string } | undefined>(undefined);
  const active = available("chat") && !!room;
  const editing = goal.canEdit && goal.state === "active";
  const submitted = goal.progress?.pending.some((row) => row.author === me && row.taskId === taskId);
  const history = goal.progress?.history?.filter((row) => row.taskId === taskId);
  useLiveEvents(
    active && root ? ["chat.*"] : [],
    (event) => {
      if (
        (event.data as { conversation?: string })?.conversation === conversation ||
        event.type.endsWith(".policy.changed")
      )
        refresh((value) => value + 1);
    },
    (reason) => {
      if (reason !== "subscribed") refresh((value) => value + 1);
    },
  );
  useEffect(() => {
    if (!active || !root) return;
    const controller = new AbortController();
    const { signal } = controller;
    void callCapability<Timeline>("chat.message.list", { conversation, thread: root, limit: 40 }, { signal }).then(
      (result) => {
        if (!signal.aborted) setPage(result.root && readable(result.root) ? result : null);
      },
      () => {
        if (!signal.aborted) setPage(null);
      },
    );
    return () => controller.abort();
  }, [conversation, root, active, revision]);

  async function run(action: () => Promise<void>) {
    if (busy) return;
    setBusy(true);
    setError("");
    try {
      await action();
    } catch (reason) {
      setError(errorText(reason));
    } finally {
      setBusy(false);
    }
  }

  async function submit(message?: string) {
    await projectApi.progress({
      projectId: goal.id,
      version: goal.progress?.version ?? 0,
      action: submitted ? "withdraw" : "submit",
      taskId,
      message,
    });
    reload();
  }

  async function send() {
    const text = draft.trim();
    if (!text || !me || !conversation || !room?.mayPost || !active) return;
    if (retry.current?.text !== text || retry.current.room !== conversation) {
      retry.current = { text, id: "m-" + crypto.randomUUID(), room: conversation };
    }
    const sender = { conversation, expectedWorkspace: goal.workspaceId, expectedUser: me };
    let thread = root;
    if (!thread) {
      if (origin?.id === conversation && origin.anchor) thread = origin.anchor.thread ?? origin.anchor.id;
      else {
        // Only the explicit first send creates a root. Do not copy restricted task text into the room.
        const card = "task-" + taskId;
        const sent = await callCapability<{ id: string }>("chat.message.send", {
          ...sender,
          id: card,
          text: t("projects.updates.comment"),
          links: [
            {
              url: "#/tasks/item/" + encodeURIComponent(taskId),
              ref: { workspace: goal.workspaceId, type: "todos.item", id: taskId },
            },
          ],
        });
        thread = sent.id;
      }
      await callCapability(PROJECT_CAPABILITIES.attachThread, {
        projectId: goal.id,
        taskId,
        conversation,
        root: thread,
      });
      reload();
    }
    await callCapability("chat.message.send", { ...sender, text, thread, id: retry.current.id });
    retry.current = undefined;
    setDraft("");
    refresh((n) => n + 1);
  }
  const messages = page?.root ? [page.root, ...page.messages].filter(readable) : [];
  return (
    <section className="pc-discussion pd-updates">
      <header className="prj-bar">
        {!compact && <strong>{t("projects.updates.comment")}</strong>}
        <div className="prj-actions">
          {!compact && <Follow prefs={prefs} projectId={goal.id} kind="task" id={taskId} />}
          {editing && (
            <button type="button" disabled={busy} aria-pressed={!!submitted} onClick={() => void run(() => submit())}>
              {t(submitted ? "projects.collab.withdraw" : "projects.collab.submit")}
            </button>
          )}
        </div>
      </header>
      {submitted && (
        <p className="pc-facts">
          <output>{t("projects.collab.queued")}</output>
        </p>
      )}
      {!!history?.length && (
        <details>
          <summary>{t("projects.collab.history")}</summary>
          {history.map((row) => (
            <article key={row.id}>
              <PersonChip id={row.author} defer />
              <small>{formatWhen(Date.parse(row.at), locale)}</small>
              <p dir="auto">{row.text}</p>
            </article>
          ))}
        </details>
      )}
      {goal.unavailableDiscussions?.includes(taskId) ? (
        <p className="pd-note">{t("projects.panel.unavailable")}</p>
      ) : !available("chat") || (linked && !room) || !rooms.length ? (
        <p className="pd-note">{t("projects.collab.noRoom")}</p>
      ) : (
        <>
          {!linked && editing && (
            <SelectControl
              disabled={busy || !!draft}
              aria-label={t("projects.collab.room")}
              value={room ? conversation : ""}
              onChange={(e) => select(e.target.value)}
            >
              <option value="">{t("projects.collab.choose")}</option>
              {rooms.map((b) => (
                <option key={b.id} value={b.resource.id}>
                  {b.space?.name}
                </option>
              ))}
            </SelectControl>
          )}
          {room && conversation && (
            <>
              <a className="pc-room" href={"#" + conversationRoute(conversation, root)}>
                <MessagesSquare size={16} />
                {room.name} · {t("projects.communication.openChat")}
              </a>
              {root &&
                !page &&
                (page === null ? (
                  <p>
                    <output>{t("projects.panel.unavailable")}</output>
                  </p>
                ) : (
                  <LoadingBar label={t("projects.loading")} />
                ))}
              {root &&
                messages
                  .filter((row) => row.id !== "task-" + taskId)
                  .map((row) => (
                    <div className="pc-message" key={row.id}>
                      <PersonChip
                        id={row.sender.kind === "person" ? row.sender.id : undefined}
                        name={row.sender.name}
                        picture={row.sender.picture}
                        size={20}
                        defer
                      />
                      <small>{formatWhen(row.sentAt, locale)}</small>
                      {editing && !submitted && row.id !== root && (
                        <button
                          type="button"
                          className="text-button pc-highlight"
                          disabled={busy}
                          onClick={() => void run(() => submit(row.id))}
                        >
                          {t("projects.collab.submit")}
                        </button>
                      )}
                      <p dir="auto">{row.text || t("projects.summary.inChat")}</p>
                    </div>
                  ))}
              {editing && room.mayPost && (!root || page) && (
                <>
                  <small>
                    {t(!root && origin?.id !== conversation ? "projects.collab.first" : "projects.collab.visible", {
                      room: room.name,
                    })}
                  </small>
                  <div className="pc-input">
                    <textarea
                      rows={2}
                      maxLength={4096}
                      aria-label={t("projects.updates.comment")}
                      placeholder={t("projects.updates.comment")}
                      disabled={busy}
                      value={draft}
                      onChange={(e) => setDraft(e.target.value)}
                      onKeyDown={(e) => {
                        if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) {
                          e.preventDefault();
                          void run(send);
                        }
                      }}
                    />
                    <button
                      type="button"
                      className="primary"
                      disabled={!draft.trim() || busy}
                      aria-label={t("projects.summary.send")}
                      onClick={() => void run(send)}
                    >
                      <ArrowUp size={16} />
                    </button>
                  </div>
                </>
              )}
            </>
          )}
        </>
      )}
      {error && <p role="alert">{error}</p>}
    </section>
  );
}

// Calendar and Tasks own the task editor. The slot never edits their dates or submits their form.
export default function EmbeddedDiscussion({ projectId, taskId }: TaskDiscussionProps) {
  const [revision, setRevision] = useState(0);
  const [goal, setGoal] = useState<ProjectRecord>();
  const refresh = () => setRevision((n) => n + 1);
  useLiveEvents(
    [PROJECT_EVENTS.goalUpdated, "authorization.access.changed", groupBusinessEvents.groupMemberChanged.type],
    (event) => {
      if (event.type !== PROJECT_EVENTS.goalUpdated || (event.data as { id?: string }).id === projectId) refresh();
    },
  );
  useEffect(() => {
    let active = true;
    void projectApi.getGoal(projectId, displayTimeZone()).then(
      (result) => {
        if (active) setGoal(result);
      },
      () => {
        if (active) setGoal(undefined);
      },
    );
    return () => {
      active = false;
    };
  }, [projectId, revision]);
  if (
    !goal ||
    goal.id !== projectId ||
    !goal.bindings.some((b) => b.resource.type === "todos.item" && b.resource.id === taskId)
  )
    return null;
  return <TaskDiscussion goal={goal} taskId={taskId} reload={refresh} />;
}
