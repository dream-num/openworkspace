import { Popover as BasePopover } from "@base-ui/react/popover";
import type { ChatMessage, ConversationView, ReceiptPage, ReceiptStatus } from "@open-workspace/chat-contracts";
import { useT } from "@open-workspace/client-core/i18n";
import { displayNumber } from "@open-workspace/client-core/localization";
import { PersonName } from "@open-workspace/client-core/people/PersonCard";
import { Avatar } from "@open-workspace/client-core/PersonAvatar";
import { errorText, Modal } from "@open-workspace/client-core/shell";
import { Button } from "@open-workspace/client-core/ui/Button";
import { IconButton } from "@open-workspace/client-core/ui/IconButton";
import { Check, X } from "@open-workspace/client-core/ui/icons";
import { scheduleLoad } from "@open-workspace/client-core/ui/lifecycle";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { Popover } from "@open-workspace/client-core/ui/Popover";
import { Tabs } from "@open-workspace/client-core/ui/Tabs";
import { createContext, useContext, useEffect, useRef, useState } from "react";
import type { ReactNode, RefObject } from "react";
import { chatApi, openRecipient } from "./api";
import { External, personCardOf } from "./PersonLabel";

type Watch = (element: HTMLElement) => () => void;
interface ReaderNavigation {
  me: string;
  onFound(conversation: string): void;
}
const Receipts = createContext<{
  observe?: Watch;
  counts: ReadonlyMap<string, number>;
  disabled?: boolean;
  navigation?: ReaderNavigation;
}>({ counts: new Map() });

// Only outgoing bubbles register. Batch visible ids on each timeline and never poll individual reader lists.
export function VisibleReceipts({
  conversation,
  children,
  me,
  onFound,
}: ReaderNavigation & { conversation: ConversationView; children: ReactNode }) {
  const [observe, setObserve] = useState<Watch>();
  const [counts, setCounts] = useState<ReadonlyMap<string, number>>(() => new Map());
  const [disabled, setDisabled] = useState(false);
  useEffect(() => {
    const direct = conversation.kind === "direct";
    if (
      conversation.receiptsAvailable === false ||
      (!direct && conversation.kind !== "group" && conversation.kind !== "space")
    )
      return;
    const visible = new Set<HTMLElement>();
    let active = true;
    let running = false;
    let dirty = false;
    let timer: number | undefined;
    function schedule(delay: number) {
      window.clearTimeout(timer);
      if (!active || document.hidden || !visible.size) return;
      if (running) {
        dirty = true;
        return;
      }
      timer = window.setTimeout(refresh, delay);
    }
    async function refresh() {
      running = true;
      dirty = false;
      const timelines = new Map<string, Set<string>>();
      for (const element of visible) {
        const thread = element.dataset.thread ?? "";
        const ids = timelines.get(thread) ?? new Set<string>();
        ids.add(element.dataset.receipt!);
        timelines.set(thread, ids);
      }
      const next = new Map<string, number>();
      let off = false;
      try {
        for (const ids of timelines.values()) {
          const messages = [...ids];
          for (let index = 0; index < messages.length; index += 100) {
            if (!active || document.hidden) return;
            const batch = messages.slice(index, index + 100);
            const result = await chatApi.receipts(conversation.id, batch, direct ? {} : { summary: true });
            if (result.disabled) {
              off = true;
              break;
            }
            for (const id of result.seen) next.set(id, 1);
            for (const entry of result.counts ?? []) next.set(entry.message, entry.count);
          }
          if (off) break;
        }
        if (active) {
          setDisabled(off);
          setCounts((previous) => {
            if (off) return new Map();
            if (previous.size === next.size && [...next].every(([id, count]) => previous.get(id) === count))
              return previous;
            return next;
          });
        }
      } catch {
        if (active) setCounts(new Map());
      } finally {
        running = false;
        schedule(dirty ? 150 : 5000);
      }
    }
    const watch = new IntersectionObserver((entries) => {
      for (const entry of entries) {
        const element = entry.target as HTMLElement;
        if (!element.isConnected) continue;
        if (entry.isIntersecting) visible.add(element);
        else visible.delete(element);
      }
      schedule(150);
    });
    // oxlint-disable-next-line react/set-state-in-effect -- Publish the live IntersectionObserver subscription to receipt markers and disconnect it on cleanup.
    setObserve(() => (element: HTMLElement) => {
      watch.observe(element);
      return () => {
        watch.unobserve(element);
        visible.delete(element);
      };
    });
    const resume = () => schedule(0);
    document.addEventListener("visibilitychange", resume);
    window.addEventListener("focus", resume);
    return () => {
      active = false;
      watch.disconnect();
      window.clearTimeout(timer);
      document.removeEventListener("visibilitychange", resume);
      window.removeEventListener("focus", resume);
      setObserve(undefined);
      setCounts(new Map());
      setDisabled(false);
    };
  }, [conversation.id, conversation.kind, conversation.receiptsAvailable]);
  return (
    <Receipts.Provider value={{ observe, counts, disabled, navigation: { me, onFound } }}>{children}</Receipts.Provider>
  );
}

interface ReceiptPlacement {
  side: "left" | "right" | "top" | "bottom";
  sideOffset?: number;
  maxHeight?: number;
}

// Let the shared popover shift along the viewport edge, but avoid flipping across the message.
function receiptPlacement(marker: HTMLElement): ReceiptPlacement {
  const viewport = window.visualViewport;
  const left = viewport?.offsetLeft ?? 0;
  const top = viewport?.offsetTop ?? 0;
  const width = viewport?.width ?? window.innerWidth;
  const height = viewport?.height ?? window.innerHeight;
  const anchor = marker.getBoundingClientRect();
  const rtl = getComputedStyle(marker).direction === "rtl";
  const beside = rtl ? left + width - anchor.right : anchor.left - left;
  const gap = 6;
  const inset = 10 + gap; // Leave clearance beyond the popover's 8px flip boundary.
  if (beside >= 320 + inset) return { side: rtl ? "right" : "left" };

  const row = marker.closest(".ch-receipt-line")?.getBoundingClientRect() ?? anchor;
  const below = top + height - anchor.bottom - inset;
  const above = row.top - top - inset;
  const oneRow = height <= 360 ? 92 : 108;
  const borders = 2;
  // A screen-filling message can leave no usable space. Let the popover fit around the marker.
  if (Math.max(above, below) < oneRow) return { side: "bottom" };
  // Prefer the marker's lower edge when it fits several people, otherwise use the larger gap.
  if (below >= 240 || below >= above) return { side: "bottom", maxHeight: below - borders };
  return { side: "top", sideOffset: gap + anchor.top - row.top, maxHeight: above - borders };
}

export function MessageReceipt({ message, direct }: { message: ChatMessage; direct: boolean }) {
  const t = useT();
  const { observe, counts, disabled } = useContext(Receipts);
  const [placement, setPlacement] = useState<ReceiptPlacement>();
  if (disabled && placement) setPlacement(undefined);
  const open = !!placement;
  const ref = useRef<HTMLSpanElement>(null);
  useEffect(() => {
    const target = ref.current;
    if (target && observe) return observe(target);
  }, [observe, message.id, message.thread]);
  useEffect(() => {
    const target = ref.current;
    if (!open || !target) return;
    if (disabled) return;
    const position = () => {
      const next = receiptPlacement(target);
      setPlacement((previous) => {
        if (!previous) return previous;
        if (
          previous.side === next.side &&
          previous.sideOffset === next.sideOffset &&
          previous.maxHeight === next.maxHeight
        )
          return previous;
        return next;
      });
    };
    const onScroll = (event: Event) => {
      if (event.target instanceof Element && !event.target.contains(target)) return;
      position();
    };
    const watch = new IntersectionObserver(([entry]) => {
      if (!entry.isIntersecting) setPlacement(undefined);
    });
    watch.observe(target);
    const resize = new ResizeObserver(position);
    resize.observe(target.closest(".ch-receipt-line") ?? target);
    const timeline = target.closest(".ch-timeline");
    if (timeline) resize.observe(timeline);
    window.addEventListener("resize", position);
    window.addEventListener("scroll", onScroll, true);
    window.visualViewport?.addEventListener("resize", position);
    window.visualViewport?.addEventListener("scroll", position);
    return () => {
      watch.disconnect();
      resize.disconnect();
      window.removeEventListener("resize", position);
      window.removeEventListener("scroll", onScroll, true);
      window.visualViewport?.removeEventListener("resize", position);
      window.visualViewport?.removeEventListener("scroll", position);
    };
  }, [open, disabled]);
  const count = counts.get(message.id);
  const label = direct
    ? t(count ? "chat.receipts.read" : "chat.receipts.pending")
    : count === undefined
      ? t("chat.receipts.show")
      : t("chat.receipts.count", { count });
  return (
    <span
      className="ch-receipt"
      ref={ref}
      data-receipt={message.id}
      data-thread={message.thread}
      data-read={Boolean(count)}
    >
      {!disabled &&
        (direct ? (
          // oxlint-disable-next-line jsx-a11y/prefer-tag-over-role -- The receipt indicator is a CSS ring wrapping an inline SVG check, not an external image.
          <span className="ch-receipt-ring" role="img" aria-label={label} title={label}>
            {!!count && <Check size={14} />}
          </span>
        ) : (
          <Popover
            className="ch-readers"
            side={placement?.side}
            sideOffset={placement?.sideOffset}
            align="center"
            open={open}
            onOpenChange={(show) => setPlacement(show && ref.current ? receiptPlacement(ref.current) : undefined)}
            triggerLabel={label}
            trigger={
              <span className="ch-receipt-ring" title={label}>
                {count === undefined ? "…" : displayNumber(count)}
              </span>
            }
          >
            <BasePopover.Arrow className="ch-readers-arrow" />
            {placement && (
              <div className="ch-readers-content" style={{ maxHeight: placement.maxHeight }}>
                <ReaderTabs conversation={message.conversation} message={message.id} marker={ref} />
              </div>
            )}
          </Popover>
        ))}
    </span>
  );
}

interface ReadersProps {
  conversation: string;
  message: string;
  marker?: RefObject<HTMLElement | null>;
}

// Incoming messages have no receipt marker. Keep their More options entry available.
export function Readers(props: ReadersProps & { close(): void }) {
  const t = useT();
  return (
    <Modal className="ch-readers" labelledBy="ch-readers-title" onClose={props.close}>
      <header className="ch-settings-head">
        <h2 id="ch-readers-title">{t("chat.receipts.show")}</h2>
        <IconButton className="ch-icon-button" icon={X} label={t("chat.close")} onClick={props.close} />
      </header>
      <ReaderTabs conversation={props.conversation} message={props.message} />
    </Modal>
  );
}

function ReaderTabs({ conversation, message, marker }: ReadersProps) {
  const t = useT();
  const { disabled } = useContext(Receipts);
  const [status, setStatus] = useState<ReceiptStatus>("read");
  const [totals, setTotals] = useState<ReceiptPage["totals"]>();
  const [off, setOff] = useState(false);
  // Keep both tabs in place when switching from a long list to a short or empty one.
  const rows = totals ? Math.min(10, Math.max(2, totals.read, totals.unread)) : undefined;
  if (disabled || off) return <p>{t("chat.receipts.forcedOff")}</p>;
  return (
    <Tabs
      value={status}
      onValueChange={(value) => setStatus(value === "read" ? "read" : "unread")}
      aria-label={t("chat.receipts.title")}
      items={(["read", "unread"] as const).map((value) => ({
        value,
        label: (
          <>
            <strong>{totals ? displayNumber(totals[value]) : "…"}</strong>
            {t(value === "read" ? "chat.receipts.read" : "chat.unread")}
          </>
        ),
        panel:
          value === status ? (
            <ReaderList
              conversation={conversation}
              message={message}
              marker={marker}
              status={value}
              rows={rows}
              onTotals={setTotals}
              onDisabled={setOff}
            />
          ) : undefined,
      }))}
    />
  );
}

// Keep the person and the dismissal target clickable even after the full profile loads.
function positionReaderCard(
  trigger: HTMLElement,
  card: { left: number; width: number; height: number },
  marker?: HTMLElement | null,
) {
  const roster = trigger.closest(".ch-readers")?.getBoundingClientRect();
  const list = trigger.closest(".ch-readers-list")?.getBoundingClientRect();
  if (!roster || !list) return;
  const row = trigger.getBoundingClientRect();
  if (row.bottom <= list.top || row.top >= list.bottom) return { visibility: "hidden" as const };
  const edge = 8;
  const gap = 4;
  const bottom = window.innerHeight - edge;
  const anchor = marker?.getBoundingClientRect();
  const before = Math.min(roster.left, anchor?.left ?? roster.left) - gap - card.width;
  const after = Math.max(roster.right, anchor?.right ?? roster.right) + gap;
  if (before >= edge || after + card.width <= window.innerWidth - edge) {
    const top = Math.max(edge, Math.min(row.top, bottom - card.height));
    return { top, left: before >= edge ? before : after, width: card.width };
  }
  // In narrow windows the preview can share the list's column. Pick the largest free interval.
  const blocked = [{ top: roster.top, bottom: list.top }, row];
  if (anchor && anchor.left < card.left + card.width && anchor.right > card.left) blocked.push(anchor);
  let start = edge;
  let top = edge;
  let maxHeight = 0;
  for (const rect of blocked.sort((a, b) => a.top - b.top)) {
    const end = rect.top - gap;
    if (end - start > maxHeight) {
      maxHeight = end - start;
      top = Math.max(start, end - card.height);
    }
    start = Math.max(start, rect.bottom + gap);
  }
  if (bottom - start > maxHeight) {
    top = start;
    maxHeight = bottom - start;
  }
  return { left: card.left, top, width: card.width, maxHeight };
}

function ReaderList({
  conversation,
  message,
  marker,
  status,
  rows,
  onTotals,
  onDisabled,
}: ReadersProps & {
  status: ReceiptStatus;
  rows?: number;
  onTotals(totals: ReceiptPage["totals"]): void;
  onDisabled(disabled: boolean): void;
}) {
  const t = useT();
  const { navigation } = useContext(Receipts);
  const [members, setMembers] = useState<ReceiptPage["readers"]>([]);
  const [opening, setOpening] = useState<string>();
  const [failure, setFailure] = useState<{ id: string; text: string }>();
  const selection = useRef(0);
  // Closing the roster or changing tabs cancels navigation from a late response.
  useEffect(
    () => () => {
      selection.current++;
    },
    [],
  );
  async function openChat(reader: ReceiptPage["readers"][number]) {
    if (!navigation || opening) return;
    const request = ++selection.current;
    setOpening(reader.id);
    setFailure(undefined);
    try {
      const id = await openRecipient(
        reader.id === navigation.me ? { kind: "me", name: reader.name } : { kind: "member", ...reader },
      );
      if (id && request === selection.current) navigation.onFound(id);
    } catch (reason) {
      if (request === selection.current) setFailure({ id: reader.id, text: errorText(reason) });
    } finally {
      if (request === selection.current) setOpening(undefined);
    }
  }
  const [request, setRequest] = useState<{ after?: string }>({});
  const [next, setNext] = useState<string>();
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(true);
  useEffect(
    () =>
      scheduleLoad(() => {
        let active = true;
        setBusy(true);
        setError("");
        void chatApi
          .receipts(conversation, [message], { status, after: request.after })
          .then((result) => {
            if (!active) return;
            if (result.disabled) {
              onDisabled(true);
              return;
            }
            if (!request.after) onTotals(result.totals);
            const page = status === "read" ? result.readers : (result.unread ?? []);
            setMembers((previous) => (request.after ? [...previous, ...page] : page));
            setNext(result.next);
          })
          .catch((failure) => {
            if (active) setError(errorText(failure));
          })
          .finally(() => {
            if (active) setBusy(false);
          });
        return () => {
          active = false;
        };
      }),
    [conversation, message, status, request, onTotals, onDisabled],
  );
  return (
    <div
      className="ch-readers-list"
      style={{ height: rows && 16 + rows * 44 }}
      onScroll={({ currentTarget }) => {
        if (!next || busy || error) return;
        if (currentTarget.scrollHeight - currentTarget.scrollTop - currentTarget.clientHeight < 100)
          setRequest({ after: next });
      }}
    >
      {members.length > 0 && (
        <ul>
          {members.map((reader) => (
            <li key={reader.id}>
              <PersonName
                defer
                fitViewport
                id={reader.id}
                entry={reader}
                fallbackCard={personCardOf(reader)}
                className="ch-reader"
                onActivate={() => void openChat(reader)}
                positionCard={(trigger, card) => positionReaderCard(trigger, card, marker?.current)}
              >
                <span aria-hidden>
                  <Avatar user={reader} size={32} className="ch-avatar" />
                </span>
                <span className="ch-reader-name" dir="auto">
                  {reader.name}
                </span>
                {reader.external && <External />}
              </PersonName>
              {opening === reader.id && <LoadingBar placement="overlay" label={t("chat.loading")} />}
              {failure?.id === reader.id && (
                <p className="ch-error" role="alert">
                  {failure.text}
                </p>
              )}
            </li>
          ))}
        </ul>
      )}
      {busy ? (
        <LoadingBar placement={members.length ? undefined : "list"} label={t("chat.loading")} />
      ) : error ? (
        <div className="ch-readers-error">
          <p className="ch-error" role="alert">
            {error}
          </p>
          <Button size="sm" onClick={() => setRequest({ ...request })}>
            {t("chat.retry")}
          </Button>
        </div>
      ) : (
        !members.length && (
          <p>
            <output>{t(status === "read" ? "chat.receipts.empty" : "chat.receipts.emptyUnread")}</output>
          </p>
        )
      )}
    </div>
  );
}
