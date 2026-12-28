import { defaultSpaceSettings } from "@open-workspace/chat-contracts";
import type { ChatMessage, ChatPerson, ConversationView, HistoryPolicy } from "@open-workspace/chat-contracts";
import type { MessageStyle } from "@open-workspace/chat-contracts/message-style";
import { useSession } from "@open-workspace/client-core/account";
import { useLocale, useT } from "@open-workspace/client-core/i18n";
import { usePresentation } from "@open-workspace/client-core/interface";
import { displayDate } from "@open-workspace/client-core/model";
import { CHAT_MESSAGE_PRESENTATION } from "@open-workspace/core/interface";
import { useMemo, useState } from "react";
import "./chat.css";
import { MessageView } from "./Message";
import type { MessageActions } from "./Message";
import { MessageStyleContext, messageStyleData } from "./message-style";

/*
 * A short group conversation in a message style, drawn by the code of a real one, with the menu open on its second
 * message. It is a picture: nothing in it takes the pointer or the keyboard, and a screen reader hears one name.
 */

const id = "message-style-preview";
const never: HistoryPolicy = { offers: [], mode: "all", count: 0, maxCount: 0, locked: true };
const conversation = {
  id,
  kind: "group",
  name: "",
  people: [],
  mentionableConnectors: [],
  memberCount: 3,
  role: "member",
  external: false,
  allowsGuests: false,
  discoverable: false,
  settings: defaultSpaceSettings,
  starred: false,
  muted: false,
  notify: "all",
  unread: 0,
  threadUnread: 0,
  mentions: 0,
  readPosition: 0,
  createdAt: 0,
  lastActivityAt: 0,
  history: { member: never, guest: never },
  voiceMessageSeconds: 0,
  capture: { screenshots: false, screenRecording: false, screenRecordingSeconds: 0 },
  historyEnabled: true,
  historyLocked: true,
  receiptsAvailable: false,
} satisfies Omit<ConversationView, "may">;
const nothing = () => {};
// What decides which buttons the menu has. Nobody can press them here.
const actions: MessageActions = { react: nothing, reply: nothing, copyLink: nothing, cancelTask: async () => {} };
const nobody = new Map<string, ChatPerson>();

export function MessageStylePreview({ style }: { style: MessageStyle }) {
  const t = useT();
  const locale = useLocale();
  const user = useSession()?.principal?.user;
  const presentation = usePresentation(CHAT_MESSAGE_PRESENTATION, "bubble");
  const [morning] = useState(() => new Date().setHours(10, 0, 0, 0));
  const rows = useMemo(() => {
    const other: ChatPerson = { id: `${id}-other`, name: t("chat.style.sampleName") };
    const own: ChatPerson = user
      ? { id: user.id, name: user.name, picture: user.picture }
      : { id: `${id}-own`, name: "" };
    const said = (place: number, sender: ChatPerson, minute: number, text: string): ChatMessage => ({
      id: `${id}-${place}`,
      conversation: id,
      position: place,
      sender: { ...sender, kind: "person" },
      sentAt: morning + minute * 60_000,
      text,
      mentions: [],
      everyone: false,
      files: [],
      reactions: [],
    });
    return [
      { message: said(1, other, 24, t("chat.style.sampleOne")) },
      { message: said(2, other, 25, t("chat.style.sampleTwo")), row: `${id}-1`, compact: true, actionsShown: true },
      { message: said(3, own, 27, t("chat.style.sampleOwn")) },
    ];
  }, [t, user, morning]);
  return (
    <div
      className="ch-style-preview"
      // oxlint-disable-next-line jsx-a11y/prefer-tag-over-role -- The picture is made of real messages, which an img element cannot hold.
      role="img"
      aria-label={t("chat.style.preview")}
      data-presentation-message={presentation}
      {...messageStyleData(style)}
    >
      <div inert>
        <MessageStyleContext value={style}>
          {rows.map((row) => (
            <MessageView
              key={row.message.id}
              {...row}
              conversation={conversation as unknown as ConversationView}
              me={user?.id ?? `${id}-own`}
              time={displayDate(row.message.sentAt, locale, { hour: "numeric", minute: "2-digit" })}
              people={nobody}
              actions={actions}
              meetReady={false}
            />
          ))}
        </MessageStyleContext>
      </div>
    </div>
  );
}
