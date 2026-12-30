import { useSession } from "@open-workspace/client-core/account";
import { appById } from "@open-workspace/client-core/apps";
import { callCapability } from "@open-workspace/client-core/capabilities";
import { useLocale, useT } from "@open-workspace/client-core/i18n";
import { WorkspaceSearch } from "@open-workspace/client-core/knowledge";
import { displayDateFormatter } from "@open-workspace/client-core/model";
import { errorText } from "@open-workspace/client-core/shell";
import {
  ArrowUp,
  ChevronRight,
  CircleHelp,
  FileText,
  History,
  Info,
  ListChecks,
  Lock,
  Mic,
  Search,
  Users,
} from "@open-workspace/client-core/ui/icons";
import { usePendingAction } from "@open-workspace/client-core/ui/usePendingAction";
import type { CallSourceCitation } from "@open-workspace/core/call-agent";
import type { MeetAssistantMode, MeetAssistantReply } from "@open-workspace/core/call-management";
import { useLayoutEffect, useRef, useState } from "react";
import type { FormEvent } from "react";
import { AgentMark } from "./AgentTile";
import type { HostingAgent } from "./AgentTile";

/*
 * In-call AI assistance & "Ask about the meeting in progress" side panel (BP27; S9).
 *
 * - Quick assistance actions: Summarize so far, Action items, Open questions, and Catch me up.
 * - "Ask about this meeting" form wired to the in-call assistant capability (and delegating public Q&A to the
 *   MA6 hosting agent when one is appointed, preserving AX2 audience safety and Sources citations).
 */

const QUICK_MODES = [
  ["summary", FileText],
  ["actions", ListChecks],
  ["questions", CircleHelp],
  ["catchup", History],
] as const;

// Keep drafts and in-flight private answers in this call while another panel is open.
export function useAssistantHistory(call?: string, agent?: HostingAgent) {
  const current = useRef(call);
  const [room, setRoom] = useState(call);
  const [question, setQuestion] = useState("");
  const [publicFor, setPublicFor] = useState<string>();
  const delegation = agent?.participant && agent.state !== "held" ? agent.delegation?.id : undefined;
  const actions = usePendingAction();
  const [problem, setProblem] = useState<string>();
  const [replies, setReplies] = useState<MeetAssistantReply[]>([]);

  // A public choice ends with this appointment or a host takeover, even while the panel is closed.
  if (publicFor && (room !== call || publicFor !== delegation)) setPublicFor(undefined);
  if (room !== call) {
    setRoom(call);
    setQuestion("");
    setProblem(undefined);
    setReplies([]);
  }
  useLayoutEffect(() => {
    current.current = call;
    return () => {
      current.current = undefined;
    };
  }, [call]);

  const runAssist = (mode: MeetAssistantMode, text: string | undefined, isPrivate: boolean) =>
    actions.run(mode, async () => {
      if (!call) return;
      setProblem(undefined);
      try {
        const { reply } = await callCapability<{ reply: MeetAssistantReply }>("meet.assistant.ask", {
          call,
          mode,
          ...(text ? { question: text } : {}),
          private: isPrivate,
        });
        if (current.current !== call) return;
        setReplies((prev) => [reply, ...prev]);
        if (mode === "ask") setQuestion("");
      } catch (error) {
        if (current.current === call) setProblem(errorText(error));
      }
    });

  return { actions, problem, question, setQuestion, delegation, publicFor, setPublicFor, replies, runAssist };
}

export function AssistantPanel({
  call,
  history,
  search,
  agent,
  listening,
}: {
  call: string;
  history: ReturnType<typeof useAssistantHistory>;
  search: boolean;
  agent?: HostingAgent;
  listening: boolean;
}) {
  const t = useT();
  const locale = useLocale();
  const workspace = useSession()?.principal?.workspace?.id;
  const Identity = search && appById("agent")?.Identity;
  const [searchOpen, setSearchOpen] = useState(false);
  const time = displayDateFormatter(locale, { hour: "numeric", minute: "2-digit" });
  const { actions, problem, question, setQuestion, delegation, publicFor, setPublicFor, replies, runAssist } = history;
  const privateMode = !delegation || publicFor !== delegation;
  const submit = (event: FormEvent) => {
    event.preventDefault();
    const trimmed = question.trim();
    if (!trimmed) return;
    void runAssist("ask", trimmed, privateMode);
  };

  const renderCitation = (citation: CallSourceCitation) => (
    <li key={citation.id} className="ms-citation" data-testid="assistant-citation">
      <div className="ms-citation-head">
        <span className="ms-kind">{t(`meet.sources.kind.${citation.kind}`)}</span>
        {citation.href ? (
          <a className="ms-link" href={citation.href} target="_blank" rel="noopener noreferrer">
            {citation.title}
          </a>
        ) : (
          <strong className="ms-title">{citation.speaker ?? citation.title}</strong>
        )}
        {citation.at !== undefined && <time>{time(citation.at)}</time>}
      </div>
      {citation.excerpt && (
        <blockquote className="ms-excerpt" dir="auto">
          {citation.excerpt}
        </blockquote>
      )}
    </li>
  );

  const hearing = listening && agent?.delegation && agent.state !== "held" ? agent.delegation.agent : undefined;
  const content = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    if (content.current) content.current.scrollTop = 0;
  }, [replies, problem]);

  return (
    <div className="ma-panel ma-assistant" data-testid="assistant-panel">
      <div className="ma-content" ref={content}>
        <p className="ms-intro">
          {hearing ? <Mic size={18} /> : <Info size={18} />}
          {hearing ? t("meet.agent.roomActive", { name: hearing.name }) : t("meet.assistant.intro")}
        </p>
        {problem && (
          <p className="mp-problem" role="alert">
            {problem}
          </p>
        )}

        {replies.length > 0 && (
          <div className="ms-list" data-testid="assistant-replies">
            {replies.map((entry) => (
              <article
                key={entry.id}
                className={`ms-card ${entry.visibility === "private" ? "ms-card-private" : ""}`}
                data-testid="assistant-reply"
                data-mode={entry.mode}
                data-visibility={entry.visibility}
              >
                <header className="ms-card-head">
                  <span className="ms-agent-name">
                    <strong>{t(`meet.assistant.mode.${entry.mode}`)}</strong>
                    <AgentMark />
                  </span>
                  <span className="ms-meta">
                    {entry.visibility === "private" ? t("meet.sources.scopePrivate") : t("meet.sources.scopePublic")} ·{" "}
                    <time>{time(entry.at)}</time>
                  </span>
                </header>
                {entry.question && (
                  <p className="ms-question" dir="auto">
                    {entry.question}
                  </p>
                )}
                <p className="ms-answer" dir="auto">
                  {entry.answer}
                </p>
                {entry.citations.length > 0 && <ol className="ms-citations">{entry.citations.map(renderCitation)}</ol>}
              </article>
            ))}
          </div>
        )}
        <fieldset className="ma-quick ow-group" aria-label={t("meet.assistant.quickActions")}>
          {QUICK_MODES.map(([mode, Icon]) => (
            <button
              key={mode}
              type="button"
              className="ma-shortcut"
              data-testid={`assistant-mode-${mode}`}
              {...actions.button(mode)}
              onClick={() => void runAssist(mode, undefined, true)}
            >
              <Icon size={20} />
              {t(`meet.assistant.mode.${mode}`)}
              <ChevronRight size={18} />
            </button>
          ))}
        </fieldset>

        {workspace && Identity && (
          <Identity>
            {(identity) =>
              identity?.active && identity.name ? (
                <>
                  <button type="button" className="ma-search" onClick={() => setSearchOpen(true)}>
                    <Search size={18} />
                    {t("workspace.search.meetingAction", { name: identity.name })}
                  </button>
                  {searchOpen && (
                    <WorkspaceSearch
                      key={workspace + call + identity.id}
                      scope={{ place: { workspace, type: "rtc.call", id: call }, label: t("workspace.search.meeting") }}
                      newTab
                      close={() => setSearchOpen(false)}
                    />
                  )}
                </>
              ) : null
            }
          </Identity>
        )}
      </div>
      <form className="ms-ask" onSubmit={submit} data-testid="assistant-ask-form">
        {delegation ? (
          <div className="ms-scope" role="radiogroup" aria-label={t("meet.sources.scopeLabel")}>
            <button
              type="button"
              // oxlint-disable-next-line jsx-a11y/prefer-tag-over-role -- The segmented control uses styled buttons to expose a mutually exclusive answer scope.
              role="radio"
              aria-checked={privateMode}
              className={privateMode ? "active" : ""}
              onClick={() => setPublicFor(undefined)}
            >
              <Lock size={14} />
              {t("meet.sources.scopePrivate")}
            </button>
            <button
              type="button"
              // oxlint-disable-next-line jsx-a11y/prefer-tag-over-role -- The segmented control uses styled buttons to expose a mutually exclusive answer scope.
              role="radio"
              aria-checked={!privateMode}
              className={!privateMode ? "active" : ""}
              onClick={() => setPublicFor(delegation)}
            >
              <Users size={16} />
              {t("meet.sources.scopePublic")}
            </button>
          </div>
        ) : (
          <span className="ms-private-note">
            <Lock size={14} />
            {t("meet.sources.scopePrivate")}
          </span>
        )}
        <div className="ms-ask-row">
          <input
            value={question}
            onChange={(event) => setQuestion(event.target.value)}
            placeholder={t("meet.assistant.askPlaceholder")}
            aria-label={t("meet.assistant.askPlaceholder")}
            disabled={!!actions.pending}
            maxLength={4000}
          />
          <button
            type="submit"
            aria-label={t("meet.sources.askSend")}
            title={t("meet.sources.askSend")}
            {...actions.button("ask", !question.trim())}
          >
            <ArrowUp size={20} />
          </button>
        </div>
      </form>
    </div>
  );
}
