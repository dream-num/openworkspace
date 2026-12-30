import type { ChatMessage } from "@open-workspace/chat-contracts";
import { useLocale, useT } from "@open-workspace/client-core/i18n";
import { displayDate } from "@open-workspace/client-core/model";
import { ChevronDown, ChevronUp } from "@open-workspace/client-core/ui/icons";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { useEffect, useId, useState } from "react";
import { chatApi } from "./api";
import { conversationHref, useHomePane } from "./home-pane";

/**
 * Which messages went to a program on the person's computer beside their own words (decision 0152). Each is read here as
 * it is now, so that one which was taken back is not shown again, and leads to where it stands.
 */
export function GivenMessages({ conversation, ids }: { conversation: string; ids: string[] }) {
  const t = useT(),
    locale = useLocale();
  const inHome = useHomePane();
  const list = useId();
  const [open, setOpen] = useState(false);
  const [today] = useState(() => new Date().toDateString());
  const [messages, setMessages] = useState<(ChatMessage | undefined)[]>();
  const wanted = ids.join(" ");
  useEffect(() => {
    if (!open) return;
    let left = false;
    void Promise.all(wanted.split(" ").map((id) => chatApi.message(conversation, id).catch(() => undefined))).then(
      (found) => {
        if (!left) setMessages(found);
      },
    );
    return () => {
      left = true;
    };
  }, [open, conversation, wanted]);
  const time = (at: number) =>
    displayDate(at, locale, {
      ...(new Date(at).toDateString() !== today && { month: "short", day: "numeric" }),
      hour: "numeric",
      minute: "2-digit",
    });
  return (
    <div className="ch-given">
      <button type="button" aria-expanded={open} aria-controls={list} onClick={() => setOpen(!open)}>
        {t("chat.secretary.given", { count: ids.length })}
        {open ? <ChevronUp size={18} aria-hidden /> : <ChevronDown size={18} aria-hidden />}
      </button>
      {open && (
        <div id={list} className="ch-given-list">
          {messages ? (
            <ol>
              {messages.map((message, at) => (
                <li key={ids[at]}>
                  {message && !message.removed ? (
                    <a href={conversationHref({ conversation, thread: message.thread, message: message.id }, inHome)}>
                      <span>
                        <b dir="auto">{message.sender.name}</b> <time>{time(message.sentAt)}</time>
                      </span>
                      <span dir="auto">{message.text.slice(0, 160) || t("chat.files")}</span>
                    </a>
                  ) : (
                    <span>{t("chat.secretary.givenGone")}</span>
                  )}
                </li>
              ))}
            </ol>
          ) : (
            <LoadingBar />
          )}
        </div>
      )}
    </div>
  );
}
