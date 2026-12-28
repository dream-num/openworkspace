import {
  MESSAGE_STYLE_CHANGED,
  MESSAGE_STYLE_POLICY_CHANGED,
  changeMessageStyle,
  messageStyleFields,
  messageStyleLevels,
  messageStyleOptions,
  messageStylePreset,
  messageStylePresetIds,
  messageStylePresets,
  messageStyleSettingKeys,
  messageStyleText,
  parseMessageStyle,
} from "@open-workspace/chat-contracts/message-style";
import type {
  MessageStyle,
  MessageStyleChange,
  MessageStyleChoice,
  MessageStyleLevel,
  MessageStylePolicyView,
  MessageStyleView,
} from "@open-workspace/chat-contracts/message-style";
import type { JsonSchema } from "@open-workspace/core/capability";
import type { ConfigLayer, ConfigScope, EffectiveSetting } from "@open-workspace/core/configuration";
import type { ExecutionContext } from "@open-workspace/core/context";
import { WorkspaceError } from "@open-workspace/core/errors";
import { interfaceKeys } from "@open-workspace/server-core/config/interface";
import type { ConfigContext, ConfigurationService } from "@open-workspace/server-core/config/service";
import type { ServerConfigDefinition } from "@open-workspace/server-core/config/values";
import type { Events } from "@open-workspace/server-core/events";
import type { Memberships } from "@open-workspace/server-core/memberships";

/*
 * How messages are drawn (CHAT-175; docs/ui/chat.md, "Message style"). The style is one setting from the organization
 * down to the person, so a level sets a whole look and never half of one. A second setting says whether people choose:
 * a department or a group may allow it again where the level above does not. A person's own style is kept while they
 * may not choose, and applies again once they may. Until someone chooses, the style follows the interface pack.
 */

const { style: STYLE, personal: PERSONAL } = messageStyleSettingKeys;

export const messageStyleSettings: ServerConfigDefinition[] = [
  {
    key: STYLE,
    version: 1,
    type: "string",
    scopes: ["organization", "department", "group", "user"],
    effect: "live",
    defaultFrom: { key: interfaceKeys.pack, value: (pack) => (pack === "slack" ? "slack" : "google") },
    label: "Message style",
    description:
      "How messages look in Chat: google, slack or lark, or the five choices others, own, side, menu and names as JSON. An organization's style is its departments' and groups' default, and theirs is their people's (CHAT-175). Unset, it follows the interface pack.",
    normalize(value) {
      const style = parseMessageStyle(value);
      if (!style)
        throw new WorkspaceError(
          "invalid_input",
          `${STYLE} is ${messageStylePresetIds.join(", ")}, or JSON with ${messageStyleFields.join(", ")} whose menu beside the bubble goes with the side start.`,
        );
      return messageStyleText(style);
    },
  },
  {
    key: PERSONAL,
    version: 1,
    type: "boolean",
    default: true,
    scopes: ["organization", "department", "group"],
    effect: "live",
    restrictiveUnorderedGroups: true,
    label: "People choose their message style",
    description:
      "Whether people may choose their own message style in Chat. A department or a group may decide otherwise than the organization. Off: the style set here applies, and people's own choices are kept for later (CHAT-175).",
  },
];

const levelOf = (layer: ConfigLayer): MessageStyleLevel =>
  layer === "default"
    ? "default"
    : layer === "user"
      ? "person"
      : layer === "organization" || layer === "department" || layer === "group"
        ? layer
        : "deployment";

const fieldSchema = (field: keyof MessageStyle): JsonSchema => ({
  type: "string",
  enum: [...messageStyleOptions[field]],
});
const styleFields: Record<string, JsonSchema> = Object.fromEntries(
  messageStyleFields.map((field) => [field, fieldSchema(field)]),
);
const preset: JsonSchema = {
  type: "string",
  enum: [...messageStylePresetIds, "custom"],
  description: "The preset the style equals, or custom.",
};
const level: JsonSchema = { type: "string", enum: [...messageStyleLevels], description: "Whose choice it is." };
const choice = {
  preset,
  level,
  style: {
    type: "object",
    required: [...messageStyleFields],
    properties: styleFields,
    description: "The five choices of the style.",
  } satisfies JsonSchema,
};
const choiceSchema: JsonSchema = { type: "object", required: ["preset", "style", "level"], properties: choice };

export const messageStyleSchema: JsonSchema = {
  type: "object",
  required: ["preset", "style", "level", "personal", "chosen", "inherited"],
  properties: {
    ...choice,
    personal: { type: "boolean", description: "Whether the caller may choose their own style." },
    chosen: {
      type: "boolean",
      description: "Whether the caller chose one. It is kept, and not applied, while they may not.",
    },
    inherited: { ...choiceSchema, description: "What applies without a choice of their own." },
  },
};
const switched = { value: { type: "boolean" }, level } satisfies Record<string, JsonSchema>;
export const messageStylePolicySchema: JsonSchema = {
  type: "object",
  required: ["preset", "style", "level", "chosen", "inherited", "personal"],
  properties: {
    ...choice,
    departmentId: { type: "string" },
    groupId: { type: "string" },
    chosen: { type: "boolean", description: "Whether this place has a style of its own." },
    inherited: { ...choiceSchema, description: "What applies here without one." },
    personal: {
      type: "object",
      required: ["value", "level", "chosen", "inherited"],
      description: "Whether people here may choose their own style.",
      properties: {
        ...switched,
        chosen: { type: "boolean" },
        inherited: { type: "object", required: ["value", "level"], properties: switched },
      },
    },
    locked: {
      type: "object",
      required: ["level", "reason"],
      properties: { level, reason: { type: "string" } },
      description: "A lock above: this place cannot change the style.",
    },
  },
};
/** The fields that change a style, alike for a person and for a place. */
export const messageStyleChange: Record<string, JsonSchema> = {
  preset: {
    type: "string",
    enum: [...messageStylePresetIds],
    description:
      "Take a whole style: google (own messages in a light bubble at the end of the line, the menu above it), slack (no bubbles, the menu at the end of the row) or lark (bubbles at the start of the line, the menu right behind them, times on hover).",
  },
  others: { ...styleFields.others, description: "The bubble of other people's messages: neutral grey, or none." },
  own: {
    ...styleFields.own,
    description: "The bubble of one's own messages: the light accent color, neutral grey, or none.",
  },
  side: {
    ...styleFields.side,
    description: "Where one's own messages stand: at the end of the line, or at the start as everyone's.",
  },
  menu: {
    ...styleFields.menu,
    description:
      "Where a message's menu appears on hover: above its bubble, at the end of its row, or beside the bubble, which needs one's own messages at the start.",
  },
  names: {
    ...styleFields.names,
    description:
      "full: name and time over the first of someone's messages. compact: names in groups and spaces alone, and the time on hover.",
  },
  reset: {
    type: "boolean",
    description: "Drop the style kept here and inherit it again. Goes with no other field of the style.",
  },
};

export type MessageStylePlace = { departmentId?: string; groupId?: string };

export function messageStyles(deps: {
  configuration: ConfigurationService;
  events?: Events;
  memberships?: Memberships;
}) {
  const { configuration, events, memberships } = deps;
  const choiceOf = (setting: EffectiveSetting): MessageStyleChoice => {
    const style = parseMessageStyle(setting.value) ?? messageStylePresets.google;
    return { preset: messageStylePreset(style), style, level: levelOf(setting.source) };
  };
  const personOf = (context: ExecutionContext): ConfigContext => ({
    organization: context.workspace,
    ...(context.actor.kind === "person" ? { user: context.actor.id } : {}),
  });

  /** The style a change leads to from the one in effect; `undefined` inherits it again, `null` changes nothing. */
  function changed(current: MessageStyle, change: MessageStyleChange): MessageStyle | undefined | null {
    const single = Object.fromEntries(
      messageStyleFields.flatMap((field) => (change[field] === undefined ? [] : [[field, change[field]]])),
    ) as Partial<MessageStyle>;
    const some = Object.keys(single).length > 0;
    if (change.reset) {
      if (some || change.preset)
        throw new WorkspaceError("invalid_input", "Reset goes with no other choice of the style.");
      return undefined;
    }
    if (!some && !change.preset) return null;
    const base = change.preset ? messageStylePresets[change.preset] : current;
    // Two choices of one call that contradict each other are refused. What an earlier choice left gives way.
    if (single.menu === "beside" && single.side === "end")
      throw new WorkspaceError("invalid_input", "The menu beside the bubble needs one's own messages at the start.");
    return changeMessageStyle(base, single);
  }
  /** Writes one setting from the version it has now, once more when someone else was first. */
  async function write(key: string, scope: ConfigScope, at: ConfigContext, value: unknown, context: ExecutionContext) {
    for (let attempt = 0; ; attempt++) {
      const { version } = await configuration.stored(key, scope, at);
      try {
        await configuration.change(
          key,
          scope,
          at,
          { value, expectedVersion: version, actor: context.actor.id },
          context,
        );
        return;
      } catch (error) {
        if (attempt === 2 || !(error instanceof WorkspaceError) || error.code !== "conflict") throw error;
      }
    }
  }

  // Told from the setting, so that a change through Admin's own settings reaches open clients too.
  configuration.onChange("chat", async (scope, at, changes, _reader, context) => {
    if (!context || !events || !changes.some(({ key }) => key === STYLE || key === PERSONAL)) return;
    if (scope === "user")
      await events.publish(context, MESSAGE_STYLE_CHANGED, { user: at.user! }, { subject: at.user! });
    else
      await events.publish(
        context,
        MESSAGE_STYLE_POLICY_CHANGED,
        { level: levelOf(scope) },
        { subject: context.workspace },
      );
  });

  async function view(context: ExecutionContext): Promise<MessageStyleView> {
    const at = personOf(context);
    const [above, allowed, own] = await Promise.all([
      configuration.resolve(STYLE, at, "user"),
      configuration.value<boolean>(PERSONAL, at),
      at.user ? configuration.stored(STYLE, "user", at) : undefined,
    ]);
    const inherited = choiceOf(above);
    const chosen = parseMessageStyle(own?.value);
    const personal = Boolean(at.user) && allowed !== false && !above.locked;
    const effective =
      personal && chosen ? { preset: messageStylePreset(chosen), style: chosen, level: "person" as const } : inherited;
    return { ...effective, personal, chosen: Boolean(chosen), inherited };
  }

  async function placeOf(
    context: ExecutionContext,
    { departmentId, groupId }: MessageStylePlace,
  ): Promise<{ scope: ConfigScope; at: ConfigContext }> {
    const organization = context.workspace;
    if (departmentId && groupId) throw new WorkspaceError("invalid_input", "Name a department or a group, not both.");
    if (departmentId) {
      if (memberships?.departmentExists && !(await memberships.departmentExists(organization, departmentId)))
        throw new WorkspaceError("not_found", "This department is unavailable.");
      return { scope: "department", at: { organization, department: departmentId } };
    }
    if (groupId) {
      if (memberships?.groupExists && !(await memberships.groupExists(organization, groupId)))
        throw new WorkspaceError("not_found", "This group is unavailable.");
      return { scope: "group", at: { organization, group: groupId } };
    }
    return { scope: "organization", at: { organization } };
  }
  async function policy(context: ExecutionContext, place: MessageStylePlace): Promise<MessageStylePolicyView> {
    const { scope, at } = await placeOf(context, place);
    const [style, above, own, personal, personalAbove, personalOwn] = await Promise.all([
      configuration.resolve(STYLE, at),
      configuration.resolve(STYLE, at, scope),
      configuration.stored(STYLE, scope, at),
      configuration.resolve(PERSONAL, at),
      configuration.resolve(PERSONAL, at, scope),
      configuration.stored(PERSONAL, scope, at),
    ]);
    return {
      ...place,
      ...choiceOf(style),
      chosen: own.value !== undefined,
      inherited: choiceOf(above),
      personal: {
        value: personal.value !== false,
        level: levelOf(personal.source),
        chosen: personalOwn.value !== undefined,
        inherited: { value: personalAbove.value !== false, level: levelOf(personalAbove.source) },
      },
      ...(above.locked ? { locked: { level: levelOf(above.locked.by), reason: above.locked.reason } } : {}),
    };
  }

  return {
    view,
    async choose(context: ExecutionContext, change: MessageStyleChange): Promise<MessageStyleView> {
      const before = await view(context);
      if (context.actor.kind !== "person") throw new WorkspaceError("forbidden", "A message style is a person's own.");
      const next = changed(before.style, change);
      if (next === null) return before;
      // What a person chose before may always be dropped.
      if (next && !before.personal)
        throw new WorkspaceError("forbidden", "The message style is set by your organization.");
      if (next || before.chosen) await write(STYLE, "user", personOf(context), next && messageStyleText(next), context);
      return view(context);
    },
    policy,
    async setPolicy(
      context: ExecutionContext,
      {
        departmentId,
        groupId,
        personal,
        ...change
      }: MessageStylePlace & MessageStyleChange & { personal?: boolean | null },
    ): Promise<MessageStylePolicyView> {
      const place = { ...(departmentId ? { departmentId } : {}), ...(groupId ? { groupId } : {}) };
      const { scope, at } = await placeOf(context, place);
      const before = await policy(context, place);
      const next = changed(before.style, change);
      if (next !== null && (next || before.chosen))
        await write(STYLE, scope, at, next && messageStyleText(next), context);
      if (personal !== undefined && (personal !== null || before.personal.chosen))
        await write(PERSONAL, scope, at, personal ?? undefined, context);
      return policy(context, place);
    },
  };
}
export type MessageStyles = ReturnType<typeof messageStyles>;
