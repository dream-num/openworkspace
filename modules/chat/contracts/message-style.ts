/*
 * How messages are drawn in a conversation (CHAT-175; docs/ui/chat.md, "Message style"): the bubbles, the side one's
 * own stand on, where the menu of a message appears and how names and times show. A preset names a whole style; a
 * style that equals none is the person's own mix. Data and pure functions only, shared by the server, the page and
 * every other client.
 */

export const messageStyleOptions = {
  /** The bubble of the others: the surface's grey, or none. */
  others: ["neutral", "none"],
  /** One's own bubble: the light color of the palette, the grey of the others, or none. */
  own: ["accent", "neutral", "none"],
  /** Where one's own messages stand: at the end of the line, or at its start as everyone's. */
  side: ["end", "start"],
  /** Where a message's menu appears: above its bubble, at the end of its row, or right behind its bubble. */
  menu: ["above", "row", "beside"],
  /** Names and times always, or a name only where it is needed and the time on hover. */
  names: ["full", "compact"],
} as const;

export type MessageStyle = { [Field in keyof typeof messageStyleOptions]: (typeof messageStyleOptions)[Field][number] };
export type MessageStyleField = keyof MessageStyle;
export const messageStyleFields = Object.keys(messageStyleOptions) as MessageStyleField[];

export const messageStylePresets = {
  google: { others: "neutral", own: "accent", side: "end", menu: "above", names: "full" },
  slack: { others: "none", own: "none", side: "start", menu: "row", names: "full" },
  lark: { others: "neutral", own: "accent", side: "start", menu: "beside", names: "compact" },
} as const satisfies Record<string, MessageStyle>;

export type MessageStylePreset = keyof typeof messageStylePresets;
export const messageStylePresetIds = Object.keys(messageStylePresets) as MessageStylePreset[];

export const messageStyleSettingKeys = {
  /** The style itself, at every level: a preset's id, or the five choices as JSON. */
  style: "chat.messageStyle",
  /** Whether people choose their own. */
  personal: "chat.messageStyle.personal",
} as const;

/** Which preset a style is, or `custom`. */
export function messageStylePreset(style: MessageStyle): MessageStylePreset | "custom" {
  return (
    messageStylePresetIds.find((id) =>
      messageStyleFields.every((field) => messageStylePresets[id][field] === style[field]),
    ) ?? "custom"
  );
}

/** Behind a bubble at the end of the line there is no room for a menu. */
export const messageStyleFits = (style: MessageStyle) => style.menu !== "beside" || style.side === "start";

/** A style with some of its choices changed. What does not go together with the change gives way to it. */
export function changeMessageStyle(style: MessageStyle, change: Partial<MessageStyle>): MessageStyle {
  const next = { ...style, ...change };
  if (messageStyleFits(next)) return next;
  return change.menu === "beside" ? { ...next, side: "start" } : { ...next, menu: "above" };
}

/** The text a style is kept as. */
export function messageStyleText(style: MessageStyle): string {
  const preset = messageStylePreset(style);
  return preset === "custom"
    ? JSON.stringify(Object.fromEntries(messageStyleFields.map((field) => [field, style[field]])))
    : preset;
}

/** The style a kept text stands for, or nothing when it is not one. */
export function parseMessageStyle(text: unknown): MessageStyle | undefined {
  if (typeof text !== "string") return undefined;
  const id = text.trim();
  if (Object.hasOwn(messageStylePresets, id)) return messageStylePresets[id as MessageStylePreset];
  let given: unknown;
  try {
    given = JSON.parse(id);
  } catch {
    return undefined;
  }
  if (!given || typeof given !== "object" || Array.isArray(given)) return undefined;
  const fields = given as Record<string, unknown>;
  if (Object.keys(fields).some((name) => !Object.hasOwn(messageStyleOptions, name))) return undefined;
  const complete = messageStyleFields.every((field) =>
    (messageStyleOptions[field] as readonly unknown[]).includes(fields[field]),
  );
  const style = fields as MessageStyle;
  return complete && messageStyleFits(style) ? style : undefined;
}

/** Whose choice a style is. */
export const messageStyleLevels = ["default", "deployment", "organization", "department", "group", "person"] as const;
export type MessageStyleLevel = (typeof messageStyleLevels)[number];

/** A style with whose choice it is. */
export interface MessageStyleChoice {
  preset: MessageStylePreset | "custom";
  style: MessageStyle;
  level: MessageStyleLevel;
}

/** What `chat.style.get` answers: the style in effect for the caller. */
export interface MessageStyleView extends MessageStyleChoice {
  /** Whether the caller may choose their own. */
  personal: boolean;
  /** Whether they chose one. It is kept, and not applied, while they may not. */
  chosen: boolean;
  /** What applies to them without a choice of their own. */
  inherited: MessageStyleChoice;
}

/** What `chat.style.policy.get` answers: the style and the rule for an organization, a department or a group. */
export interface MessageStylePolicyView extends MessageStyleChoice {
  departmentId?: string;
  groupId?: string;
  /** Whether this place has a style of its own. */
  chosen: boolean;
  /** What applies here without one. */
  inherited: MessageStyleChoice;
  personal: {
    value: boolean;
    level: MessageStyleLevel;
    chosen: boolean;
    inherited: { value: boolean; level: MessageStyleLevel };
  };
  /** Set above with a lock, so this place cannot change it. */
  locked?: { level: MessageStyleLevel; reason: string };
}

/** What changes a style: a preset, single choices on top of it or of the style in effect, or neither to inherit again. */
export type MessageStyleChange = Partial<MessageStyle> & { preset?: MessageStylePreset; reset?: boolean };

/** What every member of an organization may follow: that its style changed. */
export const MESSAGE_STYLE_RESOURCE = "chat.style";
export const MESSAGE_STYLE_CHANGED = "chat.style.changed";
export const MESSAGE_STYLE_POLICY_CHANGED = "chat.style.policy.changed";
