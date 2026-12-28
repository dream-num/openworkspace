import { chatRoute, DEFAULT_QUICK_REACTIONS } from "@open-workspace/chat-contracts";
import type { ChatAuthor, ChatMessage, ConversationView } from "@open-workspace/chat-contracts";
import { snippet } from "@open-workspace/chat-contracts/text";
import { useSession } from "@open-workspace/client-core/account";
import type { WidgetProps } from "@open-workspace/client-core/apps";
import { useWidgetAction, useWidgetData, useWidgetReport, WidgetWaiting } from "@open-workspace/client-core/desk";
import { useLocale, useT } from "@open-workspace/client-core/i18n";
import { displayNumber } from "@open-workspace/client-core/localization";
import { formatWhen } from "@open-workspace/client-core/model";
import { PersonChip, PersonName } from "@open-workspace/client-core/people/PersonCard";
import { Avatar } from "@open-workspace/client-core/PersonAvatar";
import { canPreviewResource, ResourceCardThumbnail } from "@open-workspace/client-core/ResourceCard";
import { ProductIcon } from "@open-workspace/client-core/shell";
import { UserText } from "@open-workspace/client-core/text";
import { Button } from "@open-workspace/client-core/ui/Button";
import { IconButton } from "@open-workspace/client-core/ui/IconButton";
import { MarkChatRead, Users, X } from "@open-workspace/client-core/ui/icons";
import { Figure, QuickField, Widget, WidgetEmpty } from "@open-workspace/client-core/widget-kit";
import type { ResolvedCardOk } from "@open-workspace/core/resource-links";
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import type { CSSProperties, ReactNode } from "react";
import { chatApi } from "./api";
import type { Page } from "./api";
import { nameOf } from "./conversation-name";
import { ConversationAvatar } from "./GroupAvatar";
import type { GroupAvatarSource } from "./GroupAvatar";
import "./messages-widget.css";

const EVENTS = ["chat.message.*", "chat.read.*", "chat.conversation.*", "chat.reaction.*"];
const LIKE = DEFAULT_QUICK_REACTIONS[0];
/** How long one's own words stay beside what they answer before the next conversation takes the place. */
const LINGER = 4500;

type T = ReturnType<typeof useT>;
interface Somebody {
  id: string;
  name: string;
  picture?: string;
}

/** A conversation as the widget tells it: whom it is with, and the last thing said there. */
interface Talk {
  id: string;
  name: string;
  text: string;
  at: number;
  /** Someone's words here have not been read. */
  waiting: boolean;
  mine: boolean;
  /** The last message, and up to where this person has read. */
  last: string;
  read: number;
  person?: Somebody;
  group?: GroupAvatarSource;
  /** Who said the last thing in a group. */
  by?: Somebody;
  /** Those whose words this person does not want to see. */
  blocked?: string[];
  answerable: boolean;
  /** Plain text whose content the list keeps to itself: it is read in Chat alone. */
  sealed: boolean;
  takesBack: boolean;
}
interface Line {
  id: string;
  text: string;
  mine: boolean;
  at: number;
  by?: Somebody;
  href?: string;
  files: ResolvedCardOk[];
  emojis: string[];
}
/** What this person just answered, and the conversation as it was when they did. */
interface Said {
  at?: number;
  talk: Talk;
  id?: string;
  text?: string;
}

const href = (conversation: string) => "#" + chatRoute({ conversation });
/** The workspace's own notices end with the address of what they are about, which the bubble is a link to already. */
const plain = (text: string, length?: number) =>
  snippet(text.replace(/\s*\bOpen in [A-Z]\w+(?: [A-Z]\w+)?(?::\s*\S*)?\s*$/, ""), length);
const somebody = (author: ChatAuthor): Somebody | undefined => (author.kind === "person" ? author : undefined);

/** The latest conversations. Where the last message was taken back, what was said before it stands again. */
async function lately() {
  const views = await chatApi.conversations({ limit: 20 });
  return Promise.all(
    views.map(async (view, index) => {
      const { last } = view;
      if (!last || last.snippet || last.card || last.voice || view.kind === "ephemeral" || index > 5) return view;
      const page = await chatApi.messages({ conversation: view.id, limit: 6 }).catch(() => undefined);
      const before = page?.messages
        .filter(({ text, removed, notice, unavailable }) => text && !removed && !notice && !unavailable)
        .at(-1);
      return before
        ? {
            ...view,
            last: { id: before.id, sender: before.sender, sentAt: before.sentAt, snippet: snippet(before.text) },
          }
        : view;
    }),
  );
}

const hidden = (author: ChatAuthor, blocked?: readonly string[]) =>
  author.kind === "person" && !!blocked?.includes(author.id);

function talkOf(view: ConversationView, me: string, t: T): Talk | undefined {
  const { last } = view;
  if (!last || view.kind === "self" || (last.expiresAt ?? Infinity) <= Date.now()) return;
  const alone = view.kind === "direct" || view.kind === "ephemeral";
  const sealed = view.kind === "ephemeral" || !!view.encrypted;
  const mine = last.sender.kind === "person" && last.sender.id === me;
  const unwanted = hidden(last.sender, view.blockedSenders);
  const text = unwanted
    ? t("chat.dm.hiddenPost")
    : view.kind === "ephemeral"
      ? t("chat.ephemeral.preview")
      : last.card
        ? last.card.state === "ok"
          ? t("chat.desk.file", { name: last.card.name })
          : t("chat.preview.sharedFile")
        : plain(last.snippet) || t(last.voice ? "chat.voice.message" : "chat.attachment");
  return {
    id: view.id,
    name: nameOf(view, me, t),
    text,
    at: last.sentAt,
    mine,
    last: last.id,
    read: view.readPosition,
    sealed,
    waiting: !view.muted && !mine && (view.unread > 0 || view.mentions > 0 || !!view.markedUnread),
    person: alone ? view.people.find(({ id }) => id !== me) : undefined,
    group: alone ? undefined : view,
    by: mine || unwanted ? undefined : somebody(last.sender),
    blocked: view.blockedSenders,
    answerable: !sealed && view.may.post.allowed && !view.peerDeparted && !view.blockedByMe,
    takesBack: view.messageWindows?.deleteEnabled !== false,
  };
}

function lineOf(message: ChatMessage, me: string, t: T, blocked?: readonly string[]): Line | undefined {
  if (message.notice || message.removed || message.unavailable) return;
  // As in Chat, where one press shows it: that something was said, but neither what nor by whom.
  if (hidden(message.sender, blocked))
    return { id: message.id, at: message.sentAt, mine: false, text: t("chat.dm.hiddenPost"), files: [], emojis: [] };
  const files = [...message.files.map(({ card }) => card), ...(message.links ?? [])].filter(
    (card): card is ResolvedCardOk => card?.state === "ok",
  );
  // The address of a file that is drawn below says nothing more.
  const said = files.reduce((text, { url }) => (url ? text.split(url).join("") : text), message.text);
  return {
    id: message.id,
    at: message.sentAt,
    mine: message.sender.kind === "person" && message.sender.id === me,
    by: somebody(message.sender),
    files,
    text:
      plain(said, 400) ||
      (files.length
        ? ""
        : t(message.voice ? "chat.voice.message" : message.meeting ? "chat.meeting" : "chat.attachment")),
    href:
      message.sender.kind === "app"
        ? /(?:^|\s)(?:https?:\/\/[^\s/]+)?\/(#\/\S+)\s*$/.exec(message.text)?.[1]
        : undefined,
    emojis: message.reactions
      .map(({ emoji }) => emoji)
      .filter((emoji) => !emoji.startsWith(":"))
      .slice(0, 3),
  };
}

function sampleTalks(t: T): Talk[] {
  const now = Date.now();
  const people = ["maya", "team", "lin", "design", "li"] as const;
  return people.map((who, index): Talk => {
    const name = t(`chat.desk.sample.${who}`);
    const person = { id: "sample-" + who, name, picture: `/avatars/fluent/${[118, 113, 125, 123, 107][index]}.webp` };
    return {
      id: who,
      name,
      text: t(`chat.desk.sample.${who}Text`),
      at: now - [6, 24, 70, 1500, 2900][index] * 60000,
      waiting: index < 2,
      mine: false,
      last: who,
      read: 0,
      ...(who === "team" || who === "design"
        ? {
            group: {
              id: who,
              kind: "group",
              people: [113, 123, 125, 101]
                .slice(index === 1 ? 0 : 1)
                .map((face) => ({ id: "sample-" + face, name, picture: `/avatars/fluent/${face}.webp` })),
            },
            by: person,
          }
        : { person }),
      answerable: true,
      sealed: false,
      takesBack: true,
    };
  });
}
const sampleLines = (t: T): Line[] =>
  ["them1", "them2", "me1", "them3", "maya"].map((id): Line => ({
    id,
    text: t(id === "maya" ? "chat.desk.sample.mayaText" : `chat.desk.sample.${id}`),
    mine: id === "me1",
    at: Date.now(),
    files: [],
    emojis: id === "them1" ? [LIKE] : [],
  }));

/** Whom a conversation is with. Beside something said in a group, with `speaker`, it is the one who said it. */
function Face({
  talk,
  size,
  speaker,
  still,
  plain,
  children,
}: {
  talk: Talk;
  size: number;
  speaker?: boolean;
  still?: boolean;
  plain?: boolean;
  children?: ReactNode;
}) {
  const one = talk.group ? (speaker ? talk.by : undefined) : talk.person;
  return (
    <span className="cm-face" data-square={!one || undefined} style={{ "--size": size + "px" } as CSSProperties}>
      {!one ? (
        <ConversationAvatar conversation={talk.group ?? { id: talk.id, name: talk.name }} size={size} />
      ) : plain ? (
        <Avatar user={one} size={size} />
      ) : (
        <PersonChip id={one.id} name={one.name} picture={one.picture} size={size} avatarOnly defer={still} />
      )}
      {one && talk.group && (
        <i>
          <Users size={14} aria-hidden />
        </i>
      )}
      {children}
    </span>
  );
}

/** Shows only whole messages, the latest at the foot: those that did not fit wrapped into a column beside it. */
function useWhole(changed: unknown) {
  const list = useRef<HTMLOListElement>(null);
  useLayoutEffect(() => {
    const box = list.current;
    if (!box) return;
    const hide = () => {
      const items = [...box.children] as HTMLElement[];
      const column = items.at(-1)?.offsetLeft;
      for (const item of items) item.toggleAttribute("inert", item.offsetLeft !== column);
    };
    hide();
    const seen = new ResizeObserver(hide);
    seen.observe(box);
    return () => seen.disconnect();
  }, [changed]);
  return list;
}

/** What was said lately in one conversation, and beside it, where there is room, the files that came with it. */
function Exchange({
  talk,
  me,
  said,
  wide,
  preview,
}: {
  talk: Talk;
  me: string;
  said?: Said;
  wide: boolean;
  preview?: true;
}) {
  const t = useT();
  const { id, sealed } = talk;
  const load = useCallback(
    async (signal: AbortSignal) => ({
      id,
      messages: sealed ? [] : (await chatApi.messages({ conversation: id, limit: wide ? 20 : 12 }, signal)).messages,
    }),
    [id, sealed, wide],
  );
  const { data } = useWidgetData(load, { events: EVENTS, sample: preview && { id, messages: [] as ChatMessage[] } });
  const known = data?.id === id;
  const lines = useMemo(() => {
    const told =
      preview && id === "maya"
        ? sampleLines(t)
        : known
          ? data.messages.map((message) => lineOf(message, me, t, talk.blocked)).filter((line) => !!line)
          : [];
    // Until they are here, and where they stay sealed, the last thing said stands alone.
    if (!told.length)
      told.push({ id: talk.last, text: talk.text, mine: talk.mine, at: talk.at, by: talk.by, files: [], emojis: [] });
    if (said?.text && !told.some((line) => line.id === said.id))
      told.push({ id: said.id!, text: said.text, mine: true, at: said.at ?? talk.at, files: [], emojis: [] });
    return told;
  }, [preview, id, known, data, me, t, talk, said]);
  const list = useWhole(lines);
  const shared = useMemo(() => {
    const seen = new Map<string, ResolvedCardOk>();
    for (const { files } of [...lines].reverse())
      for (const card of files)
        if (card.url && canPreviewResource(card) && !seen.has(card.ref.id)) seen.set(card.ref.id, card);
    return [...seen.values()].slice(0, 2);
  }, [lines]);
  return (
    <>
      <ol className="cm-lines" ref={list} aria-label={t("chat.desk.lines", { name: talk.name })}>
        {lines.map((line, index) => {
          const ends = lines[index + 1]?.mine !== line.mine || lines[index + 1]?.by?.id !== line.by?.id;
          const words = <UserText>{line.text}</UserText>;
          return (
            <li
              key={line.id}
              data-mine={line.mine || undefined}
              data-ends={ends || undefined}
              style={{ order: -index }}
            >
              {talk.group && !line.mine && (
                <span className="cm-by">
                  {ends && line.by && (
                    <PersonChip id={line.by.id} name={line.by.name} picture={line.by.picture} size={26} avatarOnly />
                  )}
                </span>
              )}
              <div className="cm-line">
                {line.text && (
                  <p className="cm-said">
                    {line.href ? <a href={line.href}>{words}</a> : words}
                    {line.emojis.length > 0 && <span className="cm-emojis">{line.emojis.join("")}</span>}
                  </p>
                )}
                {(wide && line.text ? [] : line.files.slice(0, 2)).map((card) => (
                  <a key={card.ref.id} className="cm-file" href={card.url}>
                    <ProductIcon kind={card.kind} size={18} />
                    <UserText>{card.name}</UserText>
                  </a>
                ))}
              </div>
            </li>
          );
        })}
      </ol>
      {wide && (shared.length > 0 || preview) && (
        <aside className="cm-files">
          <p className="wk-note">{t("chat.desk.files")}</p>
          {preview
            ? [0, 1].map((index) => (
                <span key={index} className="cm-card">
                  <Paper chart={!index} />
                  <b>{t(`chat.desk.sample.file${index + 1}`)}</b>
                </span>
              ))
            : shared.map((card) => (
                <a key={card.ref.id} className="cm-card" href={card.url}>
                  <ResourceCardThumbnail card={card} className="cm-cover" />
                  <b>
                    <UserText>{card.name}</UserText>
                  </b>
                </a>
              ))}
        </aside>
      )}
    </>
  );
}

/** An invented file, for the gallery. */
function Paper({ chart }: { chart: boolean }) {
  return (
    <svg className="cm-cover" viewBox="0 0 160 96" preserveAspectRatio="xMidYMin slice" aria-hidden>
      {chart && (
        <>
          <rect x="14" y="14" width="132" height="44" rx="6" fill="var(--wk-hue-5)" opacity=".16" />
          <path
            d="M22 49 46 38 64 42 86 28 108 32 138 20"
            fill="none"
            stroke="var(--wk-hue-5)"
            strokeWidth="3.4"
            strokeLinecap="round"
            strokeLinejoin="round"
          />
        </>
      )}
      {(chart ? [72, 84] : [18, 32, 44, 56, 72, 84]).map((y, index) => (
        <rect
          key={y}
          x="14"
          y={y}
          width={!chart && !index ? 62 : [132, 118, 126, 84, 130, 102][index]}
          height={!chart && !index ? 5 : 3}
          rx="2"
          fill="currentColor"
          opacity={!chart && !index ? 0.4 : 0.16}
        />
      ))}
    </svg>
  );
}

/** What people wrote, one bubble above each, answered where it stands. */
export default function MessagesWidget({ size, columns, compact, preview }: WidgetProps) {
  const t = useT();
  const locale = useLocale();
  const who = useSession(!preview)?.principal;
  const me = who?.user.id ?? "";
  const workspace = who?.workspace?.id ?? "";
  const { data, failed, retry, change, again } = useWidgetData<ConversationView[]>(lately, {
    events: EVENTS,
    sample: preview && [],
  });
  const { busy, run } = useWidgetAction();
  const [front, setFront] = useState<string>();
  const [said, setSaid] = useState<Said>();
  /** What was taken back, to be put right and said again. */
  const [back, setBack] = useState<{ id: string; talk: string; text: string }>();
  const timer = useRef<number>(undefined);
  const board = useRef<HTMLDivElement>(null);
  useEffect(() => () => window.clearTimeout(timer.current), []);
  const talks = useMemo(
    () =>
      preview
        ? sampleTalks(t)
        : !data || !me
          ? undefined
          : data
              .map((view) => talkOf(view, me, t))
              .filter((talk) => !!talk)
              .sort((a, b) => Number(b.waiting) - Number(a.waiting) || b.at - a.at),
    [preview, data, me, t],
  );
  const count = talks?.filter(({ waiting }) => waiting).length ?? 0;
  useWidgetReport({ empty: talks?.length === 0, headline: count ? t("chat.desk.headline", { count }) : undefined });
  if (!talks)
    return (
      <Widget compact={compact}>
        <WidgetWaiting failed={failed} retry={retry} />
      </Widget>
    );
  if (!talks.length)
    return (
      <Widget compact={compact}>
        <WidgetEmpty title={t("chat.desk.none")} />
      </Widget>
    );

  const stays = size === "large" || size === "xlarge";
  const time = (at: number) => formatWhen(at, locale);
  /** Words being written keep their conversation in place, whatever comes in meanwhile. */
  const hold = (talk: Talk) => {
    window.clearTimeout(timer.current);
    setFront(talk.id);
  };
  function leave(talk?: Talk) {
    window.clearTimeout(timer.current);
    setSaid(undefined);
    if (stays) return;
    setBack(undefined);
    setFront(undefined);
    if (talk)
      requestAnimationFrame(() => board.current?.querySelector<HTMLElement>(`[data-talk="${talk.id}"]`)?.focus());
  }
  const linger = () => {
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(leave, LINGER);
  };
  const settle = (talk: Talk, more?: Partial<ConversationView>) =>
    change((views) =>
      views.map((view) =>
        view.id === talk.id ? { ...view, unread: 0, mentions: 0, markedUnread: false, ...more } : view,
      ),
    );
  async function unread(talk: Talk) {
    let first: ChatMessage | undefined;
    for (let after: number | undefined = talk.read; after !== undefined && !first;) {
      const page: Page = await chatApi.messages({ conversation: talk.id, after, limit: 20 });
      // That someone joined, or that a message was taken back, was never unread: the first words that still stand were.
      first = page.messages.find(({ notice, removed }) => !notice && !removed);
      after = page.newer ? page.messages.at(-1)?.position : undefined;
    }
    await chatApi.markUnread(talk.id, first?.id ?? talk.last);
    again();
  }
  async function reply(talk: Talk, text: string) {
    const id = crypto.randomUUID();
    const sent = await run(
      "reply",
      async () => {
        hold(talk);
        setSaid({ talk, id, text, at: Date.now() });
        try {
          const message = await chatApi.send(talk.id, { text, id }, workspace, me);
          settle(talk, {
            lastActivityAt: message.sentAt,
            last: { id: message.id, sender: message.sender, sentAt: message.sentAt, snippet: snippet(message.text) },
          });
        } catch (problem) {
          setSaid(undefined);
          throw problem;
        }
        // It was said: a mark that did not come through is no reason to call it undone.
        if (talk.waiting) await chatApi.readAll(talk.id).catch(again);
        setBack((now) => now && { ...now, text: "" });
        linger();
      },
      {
        text: t("chat.desk.replied", { name: talk.name }),
        undo: talk.takesBack
          ? async () => {
              await chatApi.removeMessage(talk.id, id);
              if (talk.waiting) await unread(talk).catch(() => {});
              hold(talk);
              setSaid(undefined);
              setBack({ id, talk: talk.id, text });
              again();
            }
          : undefined,
      },
    );
    return sent;
  }
  const mark = (talk: Talk) =>
    void run(
      "mark",
      async () => {
        await chatApi.readAll(talk.id);
        settle(talk);
        if (!stays) leave();
      },
      { text: t("chat.desk.marked", { name: talk.name }), undo: () => unread(talk) },
    );
  const like = (talk: Talk) =>
    void run(
      "like",
      async () => {
        await chatApi.react(talk.id, talk.last, LIKE, true);
        await chatApi.readAll(talk.id).catch(again);
        settle(talk);
        if (stays) return;
        hold(talk);
        setSaid({ talk });
        linger();
      },
      {
        text: t("chat.desk.liked", { name: talk.name }),
        undo: async () => {
          await chatApi.react(talk.id, talk.last, LIKE, false);
          if (talk.waiting) await unread(talk);
          leave();
          again();
        },
      },
    );

  const field = (talk: Talk, focus?: boolean, cancel?: () => void) => (
    <div
      className="cm-field"
      onInput={() => hold(talk)}
      onBlur={({ target, currentTarget, relatedTarget }) => {
        // Nothing was written after all: the place is free again for whoever writes next.
        if (
          size === "small" &&
          !said &&
          target instanceof HTMLInputElement &&
          !target.value.trim() &&
          !currentTarget.contains(relatedTarget)
        )
          leave();
      }}
    >
      <QuickField
        key={back?.talk === talk.id ? back.id : talk.id}
        value={back?.talk === talk.id ? back.text : ""}
        label={t("chat.desk.replyTo", { name: talk.name })}
        placeholder={size === "small" ? t("chat.desk.reply") : undefined}
        action={t("chat.desk.send", { name: talk.name })}
        focus={focus || back?.talk === talk.id}
        max={4096}
        cancel={cancel}
        send={(text) => reply(talk, text)}
      />
    </div>
  );
  const acts = (talk: Talk): ReactNode =>
    talk.waiting &&
    !talk.sealed && (
      <>
        {!compact && (
          <button
            type="button"
            className="cm-act"
            disabled={!!busy}
            aria-label={t("chat.desk.like")}
            title={t("chat.desk.like")}
            onClick={() => like(talk)}
          >
            <span aria-hidden>{LIKE}</span>
          </button>
        )}
        <IconButton
          icon={MarkChatRead}
          label={t("chat.markAsRead")}
          size="sm"
          className="cm-act"
          disabled={!!busy}
          onClick={() => mark(talk)}
        />
      </>
    );
  const words = (talk: Talk) => <UserText>{talk.mine ? t("chat.desk.mine", { text: talk.text }) : talk.text}</UserText>;
  const open = (talk: Talk) => ({ href: href(talk.id), title: t("chat.desk.open", { name: talk.name }) });
  const held = !stays && said ? said.talk : talks.find(({ id }) => id === front);
  const talk = held ?? talks[0];
  const own = said?.talk.id === talk.id ? said : undefined;

  if (size === "icon") {
    const faces = (count ? talks.filter(({ waiting }) => waiting) : talks).slice(0, compact || !count ? 1 : 3);
    const label = t("chat.desk.latest", { name: talk.name, text: talk.text, count });
    const sender = compact && (faces[0].person ?? faces[0].by);
    const heap = (
      <span className="cm-heap">
        {faces.map((each) => (
          <Face key={each.id} talk={each} size={compact ? 48 : 46} speaker still={preview} plain={compact} />
        ))}
        {compact && count > 0 && <b>{displayNumber(count)}</b>}
      </span>
    );
    // On a phone the picture is the whole shortcut, even when it shows the sender in a group.
    if (sender)
      return (
        <Widget compact={compact} className="cm">
          <PersonName
            id={sender.id}
            entry={sender}
            label={label}
            defer={preview}
            className="cm-icon"
            onActivate={() => {
              window.location.hash = href(talk.id);
            }}
          >
            {heap}
          </PersonName>
        </Widget>
      );
    return (
      <Widget compact={compact} className="cm">
        <div className="cm-icon">
          {heap}
          {!compact &&
            (count ? (
              <span className="cm-count">
                <Figure>{displayNumber(count)}</Figure>
                <small>{t("chat.desk.unread")}</small>
              </span>
            ) : (
              <span className="cm-count">
                <strong>
                  <UserText>{talk.name}</UserText>
                </strong>
                <small>{time(talk.at)}</small>
              </span>
            ))}
          <a {...open(talk)} aria-label={label} />
        </div>
      </Widget>
    );
  }
  if (size === "small") {
    const writing = compact && !!held && !own;
    return (
      <Widget compact={compact} className="cm">
        <div ref={board} className="cm-small">
          <div className="cm-top" data-answered={own?.text ? "" : undefined}>
            <a className="cm-bubble" data-long={talk.text.length > (compact ? 24 : 32) || undefined} {...open(talk)}>
              <span>{words(talk)}</span>
              {own && !own.text && (
                <i className="cm-liked" aria-hidden>
                  {LIKE}
                </i>
              )}
            </a>
            {own?.text ? (
              <p className="cm-bubble cm-own">
                <span>
                  <UserText>{own.text}</UserText>
                </span>
              </p>
            ) : (
              !compact && talk.waiting && <span className="cm-quick">{acts(talk)}</span>
            )}
          </div>
          <div className="cm-foot">
            {!writing && (
              <div className="cm-who">
                <Face talk={talk} size={compact ? 36 : 44} speaker still={preview} />
                <a {...open(talk)}>
                  <b className="wk-head">
                    <UserText>{talk.name}</UserText>
                  </b>
                  {!compact && <small className="wk-note">{time(talk.at)}</small>}
                </a>
              </div>
            )}
            {talk.answerable &&
              (compact
                ? writing
                  ? field(talk, true, () => leave(talk))
                  : !own && (
                      <Button variant="tonal" size="sm" data-talk={talk.id} onClick={() => hold(talk)}>
                        {t("chat.desk.reply")}
                      </Button>
                    )
                : field(talk))}
          </div>
        </div>
      </Widget>
    );
  }
  if (size === "medium" && held)
    return (
      <Widget compact={compact} className="cm">
        <div ref={board} className="cm-answer">
          <div className="cm-with">
            <Face talk={held} size={compact ? 40 : 64} speaker still={preview} />
            <a {...open(held)}>
              <b>
                <UserText>{held.name}</UserText>
              </b>
              <small className="wk-note">{time(held.at)}</small>
            </a>
          </div>
          <div className="cm-top" data-answered={own?.text ? "" : undefined}>
            <a className="cm-bubble" {...open(held)}>
              <span>{words(held)}</span>
              {own && !own.text && (
                <i className="cm-liked" aria-hidden>
                  {LIKE}
                </i>
              )}
            </a>
            {own?.text && (
              <p className="cm-bubble cm-own">
                <span>
                  <UserText>{own.text}</UserText>
                </span>
              </p>
            )}
          </div>
          <div className="cm-foot">
            {/* oxlint-disable-next-line react/refs -- The quick field receives a cancellation callback that reads refs only on dismissal. */}
            {field(held, true, () => leave(held))}
            {!own && acts(held)}
            <IconButton icon={X} label={t("chat.desk.back")} size="sm" className="cm-act" onClick={() => leave(held)} />
          </div>
        </div>
      </Widget>
    );
  if (size === "medium") {
    const row = talks.slice(0, compact ? 3 : 5);
    return (
      <Widget compact={compact} className="cm">
        <div ref={board} className="cm-row-frame">
          <ul className="cm-row" style={{ "--n": row.length } as CSSProperties}>
            {row.map((each) => (
              <li key={each.id} data-tone={each.waiting ? "loud" : "quiet"}>
                {each.answerable ? (
                  <button
                    type="button"
                    className="cm-bubble"
                    data-talk={each.id}
                    title={t("chat.desk.replyTo", { name: each.name })}
                    onClick={() => hold(each)}
                  >
                    <span>{words(each)}</span>
                  </button>
                ) : (
                  <a className="cm-bubble" {...open(each)}>
                    <span>{words(each)}</span>
                  </a>
                )}
                <div className="cm-under">
                  <Face talk={each} size={compact ? 38 : 46} speaker still={preview}>
                    {each.waiting && (
                      <>
                        <i className="cm-dot" aria-hidden />
                        <span className="sr-only">{t("chat.desk.unread")}</span>
                      </>
                    )}
                  </Face>
                  <a {...open(each)}>
                    <b>
                      <UserText>{each.name}</UserText>
                    </b>
                  </a>
                </div>
                {each.waiting && !compact && (
                  <IconButton
                    icon={MarkChatRead}
                    label={t("chat.desk.markOne", { name: each.name })}
                    title={t("chat.markAsRead")}
                    size="sm"
                    className="cm-tick"
                    disabled={!!busy}
                    onClick={() => mark(each)}
                  />
                )}
              </li>
            ))}
          </ul>
        </div>
      </Widget>
    );
  }

  // Upright, as on a phone, the people stand in a row above what they said.
  const beside = size === "xlarge" && columns === 6;
  const across = size === "xlarge" && !beside;
  const others = across
    ? talks.slice(0, compact ? 6 : 9)
    : talks.filter((each) => each !== talk).slice(0, compact ? 3 : 6);
  return (
    <Widget compact={compact} className="cm">
      <div
        ref={board}
        className="cm-room"
        onPointerEnter={() => setFront((now) => now ?? talk.id)}
        onFocusCapture={() => setFront((now) => now ?? talk.id)}
        data-beside={beside || undefined}
        data-across={across || undefined}
      >
        {beside && (
          <ul className="cm-list">
            {talks.slice(0, 6).map((each) => (
              <li key={each.id}>
                <Face talk={each} size={40} still={preview} />
                <button type="button" aria-pressed={each === talk} onClick={() => hold(each)}>
                  <span>
                    <b>
                      <UserText>{each.name}</UserText>
                    </b>
                    <small>{words(each)}</small>
                  </span>
                  {each.waiting ? (
                    <>
                      <i className="cm-dot" aria-hidden />
                      <span className="sr-only">{t("chat.desk.unread")}</span>
                    </>
                  ) : (
                    <time>{time(each.at)}</time>
                  )}
                </button>
              </li>
            ))}
          </ul>
        )}
        {across && (
          <div className="cm-others">
            {others.map((each) => (
              <Other
                key={each.id}
                talk={each}
                size={compact ? 42 : 48}
                on={each === talk}
                pick={hold}
                still={preview}
              />
            ))}
          </div>
        )}
        <header className="cm-head">
          <div className="cm-who">
            {!across && <Face talk={talk} size={compact ? 40 : 44} still={preview} />}
            <a {...open(talk)}>
              <b className="wk-head">
                <UserText>{talk.name}</UserText>
              </b>
              <small className="wk-note">{time(talk.at)}</small>
            </a>
          </div>
          {size === "large" && (
            <div className="cm-others">
              {others.map((each) => (
                <Other key={each.id} talk={each} size={36} pick={hold} still={preview} />
              ))}
            </div>
          )}
        </header>
        <Exchange talk={talk} me={me} said={own} wide={size === "xlarge" && !compact} preview={preview} />
        <div className="cm-foot">
          {talk.answerable ? (
            field(talk)
          ) : (
            <Button variant="tonal" href={href(talk.id)}>
              {t("chat.desk.openChat")}
            </Button>
          )}
          {acts(talk)}
        </div>
      </div>
    </Widget>
  );
}

/** Another conversation, as a face to turn to. */
function Other({
  talk,
  size,
  on,
  pick,
  still,
}: {
  talk: Talk;
  size: number;
  on?: boolean;
  pick(talk: Talk): void;
  still?: boolean;
}) {
  const t = useT();
  const label = t(talk.waiting ? "chat.desk.showNew" : "chat.desk.show", { name: talk.name });
  const dot = talk.waiting && <i className="cm-dot" />;
  // The face is the entire shortcut. Keep its action on the trigger, outside the profile and its controls.
  if (talk.person)
    return (
      <PersonName
        id={talk.person.id}
        entry={talk.person}
        label={label}
        defer={still}
        onActivate={() => pick(talk)}
        pressed={on}
      >
        <span className="cm-other">
          <Avatar user={talk.person} size={size} />
          {dot}
        </span>
      </PersonName>
    );
  return (
    <button
      type="button"
      className="cm-other"
      aria-pressed={!!on}
      aria-label={label}
      title={talk.name}
      onClick={() => pick(talk)}
    >
      <Face talk={talk} size={size} still={still} />
      {dot}
    </button>
  );
}
