import {
  MESSAGE_STYLE_CHANGED,
  MESSAGE_STYLE_POLICY_CHANGED,
  changeMessageStyle,
  messageStyleFields,
  messageStylePreset,
  messageStylePresets,
  messageStyleText,
  parseMessageStyle,
} from "@open-workspace/chat-contracts/message-style";
import type {
  MessageStyle,
  MessageStyleChange,
  MessageStylePolicyView,
  MessageStyleView,
} from "@open-workspace/chat-contracts/message-style";
import { useLiveEvents } from "@open-workspace/client-core/live";
import { createContext, useCallback, useContext, useEffect, useMemo, useState, useSyncExternalStore } from "react";
import { chatApi } from "./api";
import { serverValue } from "./server-value.ts";
import type { ServerValue } from "./server-value.ts";

/*
 * How messages look to the reader (CHAT-175; docs/ui/chat.md, "Message style"). A container that shows messages carries
 * the five choices as attributes for the stylesheet, and the context tells a message what its markup needs of them.
 */

export const MessageStyleContext = createContext<MessageStyle>(messageStylePresets.google);

/** The attributes the stylesheet reads, one for each choice. */
export const messageStyleData = (style: MessageStyle) =>
  Object.fromEntries(messageStyleFields.map((field) => [`data-${field}`, style[field]])) as Record<
    `data-${keyof MessageStyle}`,
    string
  >;

/** Without any bubble the rows are flat: bigger pictures with small corners. */
export const flatMessages = (style: MessageStyle) => style.others === "none" && style.own === "none";

/** The style a change leads to, as the server decides it. */
function changed(style: MessageStyle, { preset, reset: _reset, ...fields }: MessageStyleChange): MessageStyle {
  return changeMessageStyle(preset ? messageStylePresets[preset] : style, fields);
}
const styled = (style: MessageStyle) => ({ style, preset: messageStylePreset(style) });

const kept = (scope: string) => `open-workspace.chat.style.${scope}`;
/** What this person last saw here, so that a conversation opens in their style. */
function lastSeen(scope: string): MessageStyleView | undefined {
  try {
    const view = JSON.parse(localStorage.getItem(kept(scope)) ?? "") as MessageStyleView;
    return parseMessageStyle(messageStyleText(view.style)) && view.inherited ? view : undefined;
  } catch {
    return undefined;
  }
}
function remember(scope: string, view: MessageStyleView) {
  try {
    localStorage.setItem(kept(scope), JSON.stringify(view));
  } catch {
    /* storage full or off */
  }
}

// Chat, its settings dialog and personal settings show one value, so that a choice in one is in the others at once.
const styles = new Map<string, ServerValue<MessageStyleView, MessageStyleChange>>();
function styleOf(workspace: string, user: string) {
  const scope = JSON.stringify([workspace, user]);
  let value = styles.get(scope);
  if (!value) {
    value = serverValue<MessageStyleView, MessageStyleChange>({
      first: lastSeen(scope),
      keep: (view) => remember(scope, view),
      load: chatApi.style,
      send: chatApi.changeStyle,
      apply: (view, change) =>
        change.reset
          ? { ...view, ...view.inherited, chosen: false }
          : { ...view, ...styled(changed(view.style, change)), level: "person", chosen: true },
    });
    styles.set(scope, value);
  }
  return value;
}

const STYLE_EVENTS = [MESSAGE_STYLE_CHANGED, MESSAGE_STYLE_POLICY_CHANGED];

/** Shows a value of the server, asks for it on opening, and again when `events` say that it changed. */
function useServerValue<View, Change>(value: ServerValue<View, Change> | undefined, events: readonly string[]) {
  const [failure, setFailure] = useState<unknown>();
  const view = useSyncExternalStore(
    useCallback((listener) => value?.listen(listener) ?? (() => {}), [value]),
    () => value?.shown(),
  );
  const refresh = useCallback(() => {
    value?.refresh().then(() => setFailure(undefined), setFailure);
  }, [value]);
  useEffect(refresh, [refresh]);
  useLiveEvents(value ? events : [], refresh, refresh);
  return { view, failure: view ? undefined : failure, change: value?.change };
}

/** The caller's message style with whose choice it is, following their other pages and their organization. */
export function useMessageStyle(workspace: string | undefined, user: string | undefined) {
  return useServerValue(
    useMemo(() => (workspace && user ? styleOf(workspace, user) : undefined), [workspace, user]),
    STYLE_EVENTS,
  );
}

export type MessageStylePlace = { departmentId?: string; groupId?: string };
export type MessageStylePolicyChange = MessageStyleChange & { personal?: boolean | null };

/** The style and the rule an administrator sets for one place. */
export function useMessageStylePolicy({ departmentId, groupId }: MessageStylePlace) {
  const value = useMemo(() => {
    const place = departmentId ? { departmentId } : groupId ? { groupId } : {};
    return serverValue<MessageStylePolicyView, MessageStylePolicyChange>({
      load: () => chatApi.stylePolicy(place),
      send: (change) => chatApi.changeStylePolicy({ ...place, ...change }),
      apply(view, { personal, ...change }) {
        const level = departmentId ? ("department" as const) : groupId ? ("group" as const) : ("organization" as const);
        const next = change.reset
          ? { ...view, ...view.inherited, chosen: false }
          : Object.keys(change).length
            ? { ...view, ...styled(changed(view.style, change)), level, chosen: true }
            : view;
        if (personal === undefined) return next;
        return {
          ...next,
          personal:
            personal === null
              ? { ...view.personal, ...view.personal.inherited, chosen: false }
              : { ...view.personal, value: personal, level, chosen: true },
        };
      },
    });
  }, [departmentId, groupId]);
  return useServerValue(value, POLICY_EVENTS);
}
const POLICY_EVENTS = [MESSAGE_STYLE_POLICY_CHANGED];

/**
 * The time shown beside the name of a row of someone's messages: the one of the message pointed at, or whose actions
 * are open. Kept outside React's state, so that moving the pointer along a conversation draws one line again.
 */
export function rowTimes() {
  const rows = new Map<string, Map<string, string>>();
  const listeners = new Set<() => void>();
  return {
    /** The latest reason to show a time wins, and the one before it returns when it ends. */
    show(row: string, reason: string, time: string | undefined) {
      const times = rows.get(row) ?? new Map<string, string>();
      if (time === undefined && !times.has(reason)) return;
      times.delete(reason);
      if (time !== undefined) times.set(reason, time);
      if (times.size) rows.set(row, times);
      else rows.delete(row);
      for (const listener of listeners) listener();
    },
    of: (row: string) => [...(rows.get(row)?.values() ?? [])].at(-1),
    listen(listener: () => void) {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
  };
}
/** One for the page: a row is named after its first message, whose id no other conversation has. */
const times = rowTimes();
export const showRowTime = times.show;
export const useRowTime = (row: string) => useSyncExternalStore(times.listen, () => times.of(row));

export const useStyleOfMessages = () => useContext(MessageStyleContext);
