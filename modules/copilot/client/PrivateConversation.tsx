import { useSession } from "@open-workspace/client-core/account";
import { appById } from "@open-workspace/client-core/apps";
import { showAttentionInline } from "@open-workspace/client-core/attention";
import { callCapability } from "@open-workspace/client-core/capabilities";
import { Dialog } from "@open-workspace/client-core/home/dialogs";
import { useT } from "@open-workspace/client-core/i18n";
import { useLiveEvents } from "@open-workspace/client-core/live";
import { Mic, Trash2 } from "@open-workspace/client-core/ui/icons";
import { scheduleLoad } from "@open-workspace/client-core/ui/lifecycle";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { conversationChanged, copilotSessionRemoved, COPILOT_VOICE_USE } from "@open-workspace/copilot-contracts";
import type { AgentConversation, RunSourceSelection } from "@open-workspace/copilot-contracts";
import type { VoiceState } from "@open-workspace/core/voice";
import { Suspense, useCallback, useEffect, useRef, useState } from "react";
import { useAgent } from "./agent-store";
import AgentCallSettings from "./AgentCallSettings";
import { AgentMark } from "./AgentIntro";
import { HighlightSettings } from "./ChatHighlights";
import { Conversation } from "./Conversation";
import { usePrivateThread } from "./private-thread";

function Recorder({
  session,
  generation,
  selection,
  sent,
}: {
  session: string;
  generation?: number;
  selection: RunSourceSelection[];
  sent(): Promise<void>;
}) {
  const t = useT();
  const Capture = appById("chat")?.voiceRecorder;
  const [voice, setVoice] = useState<VoiceState>();
  const [error, setError] = useState("");
  useEffect(() => {
    let here = true;
    void callCapability<VoiceState>("models.voice.get", { use: COPILOT_VOICE_USE }).then(
      (state) => {
        if (here) setVoice(state);
      },
      (failure) => {
        if (here) setError(failure instanceof Error ? failure.message : String(failure));
      },
    );
    return () => {
      here = false;
    };
  }, [session]);
  if (!Capture) return null;
  if (voice?.state !== "ready" || voice.engine !== "server") {
    return (
      <button
        type="button"
        className="cp-round"
        disabled
        aria-label={t("copilot.private.record")}
        title={error || voice?.reason || t("copilot.loading")}
      >
        <Mic size={18} />
      </button>
    );
  }
  return (
    <Suspense fallback={null}>
      <Capture
        maxSeconds={voice.maxSeconds}
        onSend={async (clip, id) => {
          await callCapability("copilot.agent.voice.send", {
            id,
            session,
            generation,
            ...(selection.length ? { sourceSelection: selection } : {}),
            audio: clip.audio,
            mediaType: clip.mediaType,
            ...(voice.language ? { language: voice.language } : {}),
          });
          await sent();
        }}
      />
    </Suspense>
  );
}

function DeleteHistory({ onRemove }: { onRemove(): Promise<void> }) {
  const t = useT();
  const [confirming, setConfirming] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const close = () => {
    if (!busy) {
      setConfirming(false);
      setError("");
    }
  };
  const remove = async () => {
    setBusy(true);
    try {
      await onRemove();
      setConfirming(false);
    } catch (failure) {
      setError(failure instanceof Error ? failure.message : String(failure));
    } finally {
      setBusy(false);
    }
  };
  return (
    <>
      <button
        type="button"
        className="cp-icon"
        aria-label={t("copilot.private.delete")}
        title={t("copilot.private.delete")}
        onClick={() => setConfirming(true)}
      >
        <Trash2 size={20} />
      </button>
      {confirming && (
        <Dialog title={t("copilot.private.delete")} onClose={close}>
          <p>{t("copilot.private.deleteMessage")}</p>
          {error && <p role="alert">{error}</p>}
          <div className="dialog-actions">
            <button type="button" className="text-button" disabled={busy} onClick={close}>
              {t("workspace.cancel")}
            </button>
            <button type="button" className="text-button" disabled={busy} onClick={() => void remove()}>
              {t("workspace.deleteForever2")}
            </button>
          </div>
        </Dialog>
      )}
    </>
  );
}

export default function PrivateConversation() {
  const t = useT();
  const chatOff = useSession()?.servicesOff?.includes("chat");
  const { agent } = useAgent();
  const [conversation, setConversation] = useState<AgentConversation>();
  const [error, setError] = useState("");
  const request = useRef(0);
  const thread = usePrivateThread(conversation?.session ?? "");
  const load = useCallback(async () => {
    const current = ++request.current;
    try {
      const view = await callCapability<AgentConversation>("copilot.agent.conversation.get");
      if (current === request.current) {
        setConversation(view);
        setError("");
      }
    } catch (failure) {
      if (current === request.current) {
        setConversation(undefined);
        setError(failure instanceof Error ? failure.message : String(failure));
      }
    }
  }, []);
  useEffect(
    () =>
      scheduleLoad(() => {
        void load();
        return () => {
          ++request.current;
        };
      }),
    [load],
  );
  useLiveEvents(
    [conversationChanged, copilotSessionRemoved],
    (event) => {
      if (event.type === copilotSessionRemoved && event.subject !== conversation?.session) return;
      void load();
    },
    () => void load(),
  );
  useEffect(() => {
    if (!thread.ready || !conversation?.notices.length || error) return;
    const links = new Set(["/#/chat/agent", "/#/notifications?source=copilot"]);
    for (const notice of conversation.notices) {
      const tasks =
        notice.projects?.flatMap((project) =>
          project.items.flatMap((item) => [
            item.taskId,
            item.openTask?.id,
            item.prerequisite?.id,
            item.overlapWith?.id,
          ]),
        ) ?? [];
      for (const id of [notice.todo?.id, ...tasks, ...(notice.agenda?.map((slot) => slot.taskId) ?? [])]) {
        if (id) links.add("/#/calendar/tasks/item/" + encodeURIComponent(id));
      }
    }
    return showAttentionInline(links);
  }, [conversation, thread.ready, error]);
  const failure = error || (!thread.ready && thread.error);
  const name = agent?.name ?? t("copilot.agent.title");
  return (
    <section className="cp-agent-thread" aria-label={name}>
      <header className="cp-agent-heading">
        <AgentMark store={thread.store} size={32} />
        <div className="cp-agent-heading-title">
          <h1>{name}</h1>
          {agent?.name && <span className="cp-agent-heading-subtitle">{t("copilot.agent.title")}</span>}
        </div>
        {conversation && (
          <div className="cp-agent-heading-actions">
            {!chatOff && conversation.highlightPreferences && (
              <HighlightSettings
                key={conversation.highlightPreferences.version}
                preferences={conversation.highlightPreferences}
              />
            )}
            <AgentCallSettings />
            {(thread.hasTurns || conversation.notices.length > 0) && (
              <DeleteHistory
                onRemove={async () => {
                  await thread.store.remove(conversation.session);
                  await load();
                }}
              />
            )}
          </div>
        )}
      </header>
      {conversation && thread.ready ? (
        <Conversation
          key={JSON.stringify([thread.scope, conversation.session, conversation.generation ?? 0])}
          wide
          privateThread={{
            session: conversation.session,
            generation: conversation.generation,
            store: thread.store,
            notices: conversation.notices,
            refresh: load,
            recorder: (selection, sent) => (
              <Recorder
                session={conversation.session}
                generation={conversation.generation}
                selection={selection}
                sent={async () => {
                  sent();
                  await thread.store.open(conversation.session);
                }}
              />
            ),
          }}
        />
      ) : failure ? (
        <p role="alert">
          {failure}{" "}
          <button type="button" onClick={() => void (conversation ? thread.load() : load())}>
            {t("workspace.tryAgain")}
          </button>
        </p>
      ) : (
        <LoadingBar label={t("copilot.loading")} />
      )}
    </section>
  );
}
