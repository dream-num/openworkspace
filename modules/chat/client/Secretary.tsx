import { Popover as BasePopover } from "@base-ui/react/popover";
import { MESSAGE, SECRETARY_CONTINUE, SECRETARY_QUESTION, SECRETARY_TASK } from "@open-workspace/chat-contracts";
import type { ChatMessage, ChatPerson, ChatPost, ConversationView, Mention } from "@open-workspace/chat-contracts";
import { AgentAvatar } from "@open-workspace/client-core/AgentAvatar";
import { appById } from "@open-workspace/client-core/apps";
import { callCapability } from "@open-workspace/client-core/capabilities";
import { useT } from "@open-workspace/client-core/i18n";
import { useLiveEvents } from "@open-workspace/client-core/live";
import { errorText } from "@open-workspace/client-core/shell";
import { Button } from "@open-workspace/client-core/ui/Button";
import { Check, CircleAlert, ListChecks, Lock } from "@open-workspace/client-core/ui/icons";
import { Popover } from "@open-workspace/client-core/ui/Popover";
import { TextArea } from "@open-workspace/client-core/ui/TextArea";
import { requestOperations } from "@open-workspace/core/request";
import type { WorkspaceRequest } from "@open-workspace/core/request";
import type { ParsedPollRequest } from "@open-workspace/core/space-async";
import { createContext, lazy, Suspense, useCallback, useContext, useEffect, useRef, useState } from "react";
import type { ReactNode } from "react";
import { chatApi } from "./api";
import { conversationHref, useHomePane } from "./home-pane";
import { useWorkFor } from "./SecretaryWork";
import { MessageText } from "./Text";

const SecretaryResources = lazy(() => import("./SecretaryResources"));
/** A draft names no one: its mentions are made when it is sent. */
const nobody = new Map<string, ChatPerson>();

export function GroupSecretarySetting({
  conversation,
  changed,
}: {
  conversation: ConversationView;
  changed(view: ConversationView): void;
}) {
  const t = useT();
  const [saving, setSaving] = useState<boolean>();
  const [error, setError] = useState("");
  async function update(personalSecretaries: boolean) {
    setSaving(personalSecretaries);
    setError("");
    try {
      changed(await chatApi.update({ conversation: conversation.id, settings: { personalSecretaries } }));
    } catch (failure) {
      setError(errorText(failure));
    } finally {
      setSaving(undefined);
    }
  }
  return (
    <>
      <label className="ch-check">
        <input
          type="checkbox"
          checked={saving ?? conversation.settings.personalSecretaries === true}
          disabled={saving !== undefined}
          onChange={(event) => void update(event.target.checked)}
        />
        <span>{t("chat.secretary.allow")}</span>
      </label>
      <p className="ch-note">{t("chat.secretary.policy")}</p>
      {error && (
        <p className="ch-error" role="alert">
          {error}
        </p>
      )}
    </>
  );
}

interface Review {
  id: string;
  message: string;
  thread?: string;
  name: string;
  text: string;
  destination: string;
  survey?: boolean;
  poll?: ParsedPollRequest;
  post?: ChatPost;
  request: WorkspaceRequest;
  question: boolean;
  control?: string;
}
type Drafts = Map<string, Map<string, Review>>;
const Inbox = createContext<{ drafts: Drafts; refresh(): void } | undefined>(undefined);

// The drawer, open conversation and pop-up share one private read. Never cache replies in the Chat timeline.
export function SecretaryInbox({ me, enabled, children }: { me: string; enabled: boolean; children: ReactNode }) {
  const [drafts, setDrafts] = useState<Drafts>(() => new Map());
  const current = useRef(0);
  const refresh = useCallback(() => {
    const version = ++current.current;
    void callCapability<WorkspaceRequest[]>(requestOperations.list.id, {
      role: "decider",
      inPlace: true,
      states: ["waiting"],
      limit: 200,
    }).then(
      (requests) => {
        if (version !== current.current) return;
        const loaded: Drafts = new Map();
        for (const request of requests) {
          const input = request.input;
          const question = request.action === SECRETARY_QUESTION;
          if ((!question && request.action !== SECRETARY_TASK) || !request.mayDecide || !input || input.owner !== me)
            continue;
          if (
            typeof input.conversation !== "string" ||
            typeof input.message !== "string" ||
            typeof input.destination !== "string"
          )
            continue;
          const text = input.survey ? input.preview : input.text;
          if (typeof text !== "string" || !text.trim()) continue;
          const room = loaded.get(input.conversation) ?? new Map<string, Review>();
          room.set(input.message, {
            request,
            question,
            control: question && typeof input.control === "string" ? input.control : undefined,
            id: request.id,
            name: request.app?.name ?? "",
            destination: input.destination,
            message: input.message,
            thread: typeof input.thread === "string" ? input.thread : undefined,
            text,
            survey: Boolean(input.survey),
            poll: input.poll as ParsedPollRequest | undefined,
            post: input.post as ChatPost | undefined,
          });
          loaded.set(input.conversation, room);
        }
        setDrafts(loaded);
      },
      () => {
        if (version === current.current) setDrafts(new Map());
      },
    );
  }, [me]);
  useEffect(() => {
    if (!enabled) return;
    refresh();
    window.addEventListener("focus", refresh);
    return () => {
      current.current++;
      window.removeEventListener("focus", refresh);
    };
  }, [enabled, refresh]);
  useLiveEvents(
    enabled ? ["workspace.request.*"] : [],
    (event) => {
      if ((event.data as { resource?: { type?: string } }).resource?.type === MESSAGE) refresh();
    },
    (reason) => {
      if (reason !== "subscribed") refresh();
    },
  );
  return <Inbox.Provider value={enabled ? { drafts, refresh } : undefined}>{children}</Inbox.Provider>;
}

export function SecretaryMarker({ conversation }: { conversation: string }) {
  const t = useT();
  const room = useContext(Inbox)?.drafts.get(conversation);
  const first = room?.values().next().value;
  if (!room || !first) return null;
  const needsReply = [...room.values()].some((review) => review.question);
  const label = t(needsReply ? "chat.secretary.waiting" : "chat.secretary.pending", { count: room.size });
  return (
    <a
      draggable={false}
      className="ch-secretary-marker"
      title={label}
      aria-label={label}
      href={conversationHref({ conversation, message: first.message, thread: first.thread })}
    >
      <ListChecks size={16} />
    </a>
  );
}

const Reviews = createContext<
  | {
      view: ConversationView;
      drafts?: Map<string, Review>;
      onSend(thread?: string): void;
      observe(node: HTMLElement, id: string): () => void;
    }
  | undefined
>(undefined);
const Visible = createContext(new Map<HTMLElement, string>());

// Scope visibility to one window. The same room can also be open in a pop-up.
export function SecretaryReviews({
  view,
  onSend,
  children,
}: {
  view: ConversationView;
  onSend(thread?: string): void;
  children: ReactNode;
}) {
  const inbox = useContext(Inbox);
  const drafts = view.secretary ? inbox?.drafts.get(view.id) : undefined;
  const [visible, setVisible] = useState(() => new Map<HTMLElement, string>());
  const observe = useCallback((node: HTMLElement, id: string) => {
    let active = true;
    function update(shown: boolean) {
      node.toggleAttribute("data-visible", shown);
      setVisible((previous) => {
        if (previous.has(node) === shown) return previous;
        const next = new Map(previous);
        if (shown) next.set(node, id);
        else next.delete(node);
        return next;
      });
    }
    const observer = new IntersectionObserver((entries) => {
      if (active) update(!!entries.at(-1)?.isIntersecting);
    });
    observer.observe(node);
    return () => {
      active = false;
      observer.disconnect();
      update(false);
    };
  }, []);
  return (
    <Reviews.Provider value={{ view, drafts, observe, onSend }}>
      <Visible.Provider value={visible}>{children}</Visible.Provider>
    </Reviews.Provider>
  );
}

// Jump in place when possible. A closed thread or an older page opens at the original prompt.
export function SecretaryShortcut() {
  const t = useT();
  const inHome = useHomePane();
  const reviews = useContext(Reviews);
  const visible = new Set(useContext(Visible).values());
  if (!reviews?.drafts?.size) return null;
  const pending = [...reviews.drafts.values()].filter((review) => !visible.has(review.id));
  if (!pending.length) return null;
  const { id, message, thread } = pending[0];
  return (
    <a
      className="ch-secretary-shortcut"
      href={conversationHref({ conversation: reviews.view.id, message, thread }, inHome)}
      onClick={(event) => {
        if (event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
        const panel = event.currentTarget.closest(".ch-conversation");
        const review = panel?.querySelector<HTMLElement>(`[data-secretary-review="${CSS.escape(id)}"]`);
        if (!review?.getClientRects().length) return;
        event.preventDefault();
        review.scrollIntoView({ block: "center" });
        review.focus({ preventScroll: true });
      }}
    >
      {t(pending.some((review) => review.question) ? "chat.secretary.waiting" : "chat.secretary.pending", {
        count: pending.length,
      })}
    </a>
  );
}

/**
 * How the assistant answers a mention for everybody there: its face and a sign once it has taken it up, and dots while
 * it is at it. For the person who asked, the dots open what it does.
 */
export function SecretaryResponses({
  message,
  mention,
  own,
}: {
  message: ChatMessage;
  mention: Mention;
  /** The reader asked, and it is their assistant. */
  own?: boolean;
}) {
  const t = useT();
  const [hover, setHover] = useState(false);
  const name = message.text.slice(mention.start + 1, mention.start + mention.length);
  const label = t("chat.secretary.identity", { name, owner: message.sender.name });
  const received = t("chat.secretary.received", { name });
  const avatar = { agentId: mention.ref.id, agentName: name, face: mention.secretaryFace };
  const { sender } = message;
  const picture = sender.kind === "person" ? sender.picture : undefined;
  const profile = (
    <>
      <BasePopover.Arrow className="ch-readers-arrow" />
      <AgentAvatar
        {...avatar}
        size={36}
        still
        owner={{ kind: "person", id: sender.id, name: sender.name, ...(picture && { picture }) }}
      />
      <div>
        <strong dir="auto">{name}</strong>
        <span>{t("chat.secretary.profile", { owner: message.sender.name })}</span>
      </div>
    </>
  );
  return (
    <>
      <Popover
        className="ch-secretary-profile"
        side="bottom"
        align="center"
        sideOffset={10}
        triggerLabel={label}
        trigger={
          <span
            className="ch-secretary-face"
            onPointerEnter={(event) =>
              setHover(event.pointerType === "mouse" && !matchMedia("(prefers-reduced-motion: reduce)").matches)
            }
            onPointerLeave={() => setHover(false)}
          >
            <AgentAvatar {...avatar} size={18} still={!hover} state={hover ? "done" : "idle"} />
          </span>
        }
      >
        {profile}
      </Popover>
      <Popover
        className="ch-secretary-profile"
        side="bottom"
        align="center"
        sideOffset={10}
        triggerLabel={received}
        trigger="👌"
      >
        {profile}
      </Popover>
      {own ? (
        <SecretaryProgress message={message} name={name} />
      ) : (
        message.secretary === "working" && <Dots label={t("chat.secretary.working", { name })} />
      )}
    </>
  );
}

const Dots = ({ label }: { label?: string }) => (
  <span
    className="ch-secretary-dots"
    {...(label ? { role: "img", "aria-label": label, title: label } : { "aria-hidden": true })}
  >
    <i />
    <i />
    <i />
  </span>
);

function SecretaryProgress({ message, name }: { message: ChatMessage; name: string }) {
  const t = useT();
  const found = useWorkFor(message.id);
  if (!found) return message.secretary === "working" && <Dots label={t("chat.secretary.working", { name })} />;
  const { work, going, open, fold } = found;
  // What a program did stays under the message as a line of its own.
  if (!going && work.deviceName) return null;
  const failed = work.state === "failed";
  const label = t(going ? "chat.secretary.working" : failed ? "chat.secretary.unfinished" : "chat.secretary.finished", {
    name,
  });
  return (
    <button
      type="button"
      className="ch-secretary-progress"
      data-state={work.state}
      aria-expanded={open}
      aria-label={label}
      title={label}
      onClick={fold}
    >
      {going ? <Dots /> : failed ? <CircleAlert size={16} aria-hidden /> : <Check size={16} aria-hidden />}
    </button>
  );
}

export function SecretaryReview({ message }: { message: string }) {
  const reviews = useContext(Reviews);
  const review = reviews?.drafts?.get(message);
  return review && <PrivateReview key={review.id} review={review} />;
}

function PrivateReview({ review }: { review: Review }) {
  const t = useT();
  const reviews = useContext(Reviews);
  const [editing, setEditing] = useState(review.question);
  const [reply, setReply] = useState("");
  const field = useRef<HTMLTextAreaElement>(null);
  const typed = useRef("");
  const [pending, setPending] = useState(false);
  const [error, setError] = useState("");
  const inbox = useContext(Inbox);
  const section = useRef<HTMLElement>(null);
  const observe = reviews?.observe;
  useEffect(() => {
    if (section.current) return observe?.(section.current, review.id);
  }, [observe, review.id]);
  if (!reviews) return null;
  const privacy = t(review.question ? "chat.secretary.privateQuestion" : "chat.secretary.onlyYou");
  const Control = review.control && appById("copilot")?.ReplyControl;
  const limit = 1000 - SECRETARY_CONTINUE.length;
  const ready = !!reply.trim() && reply.trim().length <= limit;
  function insert(text: string) {
    // A different choice replaces only what the control filled. Preserve words the owner typed.
    const before = typed.current.trimEnd();
    setReply(before ? before + "\n" + text : text);
    field.current?.focus();
  }

  async function decide(decision: "approve" | "decline" | "continue") {
    if (pending || (decision === "continue" && !ready)) return;
    setPending(true);
    setError("");
    try {
      await callCapability(requestOperations.decide.id, {
        id: review.id,
        ...(decision === "continue"
          ? { decision: "decline", reason: SECRETARY_CONTINUE + reply.trim() }
          : { decision }),
      });
      if (decision === "approve") reviews?.onSend(review.thread);
      inbox?.refresh();
    } catch (failure) {
      setError(errorText(failure));
    } finally {
      setPending(false);
    }
  }
  // A reply is shown as it will stand in the conversation, with its marks drawn.
  const body =
    Control && review.request.input?.controlOnly ? null : (
      <div dir="auto" className="ch-secretary-content">
        {review.poll || review.survey ? (
          review.text
        ) : (
          <MessageText text={review.text} mentions={[]} everyone={false} people={nobody} me="" />
        )}
      </div>
    );
  const destination = t(review.thread ? "chat.secretary.threadDestination" : "chat.secretary.destination", {
    destination: review.destination,
  });
  return (
    <section
      ref={section}
      tabIndex={-1}
      data-secretary-review={review.id}
      className="ch-secretary-review"
      aria-label={privacy}
    >
      <div className="ch-secretary-caption">
        <strong>{review.name}</strong>
        <span className="ch-secretary-private">
          <Lock size={14} aria-hidden />
          {privacy}
        </span>
        {review.post && <span dir="auto">{destination}</span>}
      </div>
      {!review.question && !review.poll && !review.survey && (review.post || review.text.includes("/")) ? (
        <Suspense fallback={body}>
          <SecretaryResources key={review.id} request={review.request} post={review.post} view={reviews.view}>
            {body}
          </SecretaryResources>
        </Suspense>
      ) : (
        body
      )}
      {review.poll && (
        <>
          <ul>
            {review.poll.options.map((option) => (
              <li key={option}>{option}</li>
            ))}
          </ul>
          <div className="ch-secretary-caption">
            <span>{t(review.poll.anonymous ? "chat.secretary.anonymous" : "chat.secretary.named")}</span>
            <span>{t(review.poll.multiple ? "chat.secretary.multiple" : "chat.secretary.single")}</span>
            {review.poll.closeInMinutes && (
              <span>{t("chat.secretary.closes", { minutes: review.poll.closeInMinutes })}</span>
            )}
          </div>
        </>
      )}
      {!review.question && !review.post && <div className="ch-secretary-destination">{destination}</div>}
      {editing && (
        <div className="ch-secretary-reply">
          {Control && review.control && (
            <Suspense fallback={null}>
              <Control source={review.control} insert={pending ? undefined : insert} />
            </Suspense>
          )}
          <TextArea
            textareaRef={field}
            onKeyDown={(event) => event.stopPropagation()}
            aria-label={t("chat.secretary.feedback")}
            placeholder={t("chat.secretary.feedback")}
            rows={2}
            maxLength={limit}
            value={reply}
            disabled={pending}
            onChange={(event) => {
              typed.current = event.target.value;
              setReply(event.target.value);
            }}
          />
          {reply.length > limit && (
            <span role="alert">
              {reply.length} / {limit}
            </span>
          )}
        </div>
      )}
      {error && (
        <p className="ch-error" role="alert">
          {error}
        </p>
      )}
      <div className="ch-secretary-actions">
        {editing && !review.question ? (
          <Button variant="text" disabled={pending} onClick={() => setEditing(false)}>
            {t("chat.cancel")}
          </Button>
        ) : (
          <Button variant="text" disabled={pending} onClick={() => void decide("decline")}>
            {t("chat.secretary.discard")}
          </Button>
        )}
        {editing ? (
          <Button variant="filled" disabled={pending || !ready} onClick={() => void decide("continue")}>
            {t("chat.secretary.continue")}
          </Button>
        ) : (
          <>
            <Button disabled={pending} onClick={() => setEditing(true)}>
              {t("chat.secretary.revise")}
            </Button>
            <Button variant="filled" disabled={pending} onClick={() => void decide("approve")}>
              {t(
                review.survey
                  ? "chat.secretary.startSurvey"
                  : review.poll
                    ? "chat.secretary.startPoll"
                    : "chat.secretary.send",
              )}
            </Button>
          </>
        )}
      </div>
    </section>
  );
}
