import { createHash, randomUUID } from "node:crypto";
import { isDeepStrictEqual } from "node:util";
import { MESSAGE_LIMIT } from "@open-workspace/chat-contracts/text";
import type { ExecutionContext } from "@open-workspace/core/context";
import { WorkspaceError } from "@open-workspace/core/errors";
import { administers } from "@open-workspace/core/organization";
import type { AdminPrivilegeService } from "@open-workspace/server-core/admin-roles";
import type { Authorization, Placement } from "@open-workspace/server-core/authorization";
import { holdToConfirmed } from "@open-workspace/server-core/capabilities";
import type { Capability } from "@open-workspace/server-core/capabilities";
import type { Memberships } from "@open-workspace/server-core/memberships";
import type { Notifications } from "@open-workspace/server-core/notifications";
import type { ServiceAccounts } from "@open-workspace/server-core/service-accounts";
import type { ChatProvider } from "./provider.ts";
import { confirmedPushChange, group, personal, pushAudiences } from "./push-audiences.ts";
import type { Chat } from "./service.ts";

type Target = { conversation?: string; user?: string };
type Push = Target & { text: string };
const unavailable = () => new WorkspaceError("not_found", "This service account cannot post to that destination.");

function destination(workspace: string, input: Target) {
  if (input.conversation && input.user === undefined) return { workspace, type: group, id: input.conversation };
  if (input.user && input.conversation === undefined) return { workspace, type: personal, id: input.user };
  throw new WorkspaceError("invalid_input", "Specify exactly one conversation or user.");
}

const base = { module: "chat", version: 1, execution: "inline", openWorld: false, idempotent: true } as const;
const identifier = { type: "string", minLength: 1 };
const target = {
  conversation: { ...identifier, description: "The ID of an internal group or space." },
  user: { ...identifier, description: "The ID of one active internal member to notify privately." },
};
const management = {
  ...base,
  channels: ["http", "cli"],
  leftOut: {
    mcp: "Only people acting directly may manage service account push permissions.",
    automation: "A flow cannot grant itself delivery rights.",
  },
} as const;

export function servicePush(options: {
  chat: Pick<Chat, "repository" | "projectSent" | "limitRate" | "emoji">;
  provider: ChatProvider;
  privileges?: AdminPrivilegeService;
  accounts?: ServiceAccounts;
  authorization?: Authorization;
  memberships?: Memberships;
  notifications?: Notifications;
  available(workspace: string): Promise<boolean>;
  perMinute(workspace: string): Promise<number>;
}): Capability[] {
  const { chat, memberships, notifications } = options;
  const { repository } = chat;
  const policy = pushAudiences({ ...options, repository });
  // A publisher never acquires a membership, the recipient's inbox, or a reviewed announcement grant.
  for (const type of [group, personal]) {
    options.authorization?.register({
      type,
      async resolve(workspace, ids, context) {
        const placements = new Map<string, Placement>();
        for (const id of ids) {
          if (context.actor.kind === "service") {
            const placement = type === personal ? await policy.recipient(context, id) : { owner: "", parents: [] };
            if (placement) placements.set(id, placement);
            continue;
          }
          if (
            context.actor.kind !== "person" ||
            context.delegation ||
            (context.actor.agent && !(type === personal && confirmedPushChange(context)))
          )
            continue;
          if (type === personal) {
            if (!administers(context.role)) continue;
          } else {
            const entry = await repository.conversationMembership(workspace, id, context.actor.id);
            if (
              !entry ||
              entry.member.state !== "active" ||
              context.role === "guest" ||
              entry.conversation.ownerId !== context.actor.id ||
              entry.conversation.deletedAt ||
              !["group", "space"].includes(entry.conversation.kind)
            )
              continue;
          }
          placements.set(id, { owner: "", parents: [], boundary: { id, role: "manager" } });
        }
        return placements;
      },
    });
  }

  async function manager(input: Target, context: ExecutionContext) {
    const { authorization, accounts } = options;
    if (!authorization || !accounts || context.actor.kind !== "person" || context.actor.agent || context.delegation)
      throw new WorkspaceError("forbidden", "The group owner or an organization administrator must manage delivery.");
    const ref = destination(context.workspace, input);
    await authorization.check(context, ref, "manage_access");
    return { ref, authorization, accounts };
  }

  const list: Capability<Target> = {
    definition: {
      ...management,
      id: "chat.push.list",
      kind: "query",
      effect: "none",
      requires: { scopes: ["read"] },
      acts: [
        { act: "read", resource: "chat.conversation", target: "conversation", when: "conversation" },
        { act: "read", resource: "organization.member", target: "user", when: "user" },
      ],
      description:
        "List service accounts and their push permission for one group or space you own, or as an administrator for one employee.",
      input: { type: "object", additionalProperties: false, properties: target },
      output: {
        type: "object",
        required: ["accounts"],
        properties: {
          accounts: {
            type: "array",
            items: {
              type: "object",
              required: ["id", "name", "enabled"],
              properties: { id: identifier, name: { type: "string" }, enabled: { type: "boolean" } },
            },
          },
        },
      },
    },
    async run(input, context) {
      const { ref, authorization, accounts } = await manager(input, context);
      const { grants } = await authorization.access(context, ref);
      const enabled = new Set(grants.flatMap(({ subject }) => (subject.kind === "user" ? [subject.id] : [])));
      const publishers = await accounts.publishers?.(context.workspace);
      const active = publishers?.filter((account) => account.active && account.writable) ?? [];
      const activeIds = new Set(active.map((entry) => entry.id));
      // Keep disabled publishers visible until the owner explicitly takes their grant back.
      const inactive = await accounts.people(
        context.workspace,
        [...enabled].filter((id) => !activeIds.has(id)),
      );
      return { accounts: [...active, ...inactive].map(({ id, name }) => ({ id, name, enabled: enabled.has(id) })) };
    },
  };

  const set: Capability<Target & { account: string; enabled: boolean }> = {
    definition: {
      ...management,
      id: "chat.push.set",
      kind: "command",
      effect: "write",
      requires: { scopes: ["write"] },
      acts: [
        {
          act: "manage_access",
          resource: "chat.conversation",
          target: "conversation",
          when: "conversation",
          reaches: ["people"],
        },
        { act: "manage_access", resource: "organization.member", target: "user", when: "user", reaches: ["people"] },
      ],
      description:
        "Allow or stop a named service account's text posts to one group or space you own, or as an administrator its private notifications to one employee.",
      input: {
        type: "object",
        additionalProperties: false,
        required: ["account", "enabled"],
        properties: { ...target, account: identifier, enabled: { type: "boolean" } },
      },
      output: { type: "object", required: ["enabled"], properties: { enabled: { type: "boolean" } } },
    },
    async run(input, context) {
      const { ref, authorization, accounts } = await manager(input, context);
      const account = await accounts.of(input.account);
      if (account?.workspace !== context.workspace) throw unavailable();
      const subject = { kind: "user" as const, id: input.account };
      if (input.enabled) {
        if (!account.active || !account.scopes?.includes("write")) throw unavailable();
        await audience(ref);
        await authorization.grant(context, ref, subject, "editor");
      } else await authorization.revoke(context, ref, subject);
      return { enabled: input.enabled };
    },
  };

  async function audience({ workspace, type, id }: ReturnType<typeof destination>) {
    const room = type === group ? await repository.conversation(workspace, id) : undefined;
    if (type === group && (!room?.room || room.deletedAt || room.encrypted || !["group", "space"].includes(room.kind)))
      throw unavailable();
    const members = room ? (await repository.activeMemberIds(workspace, room.id)).toSorted() : [id];
    const roles = await memberships?.roles?.(workspace, members);
    if (!roles || !members.length || members.some((user) => !roles.has(user) || roles.get(user) === "guest"))
      throw unavailable();
    return { members, room };
  }

  async function resolve(input: Push, context: ExecutionContext) {
    const { workspace, actor } = context;
    const { authorization, accounts } = options;
    const ref = destination(workspace, input);
    if (actor.kind !== "service" || !authorization || !(await options.available(workspace))) throw unavailable();
    await authorization.check(context, ref, "edit");
    const account = await accounts?.of(actor.id);
    if (!account?.active || account.workspace !== workspace || !account.scopes?.includes("write")) throw unavailable();
    const { members, room } = await audience(ref);
    const bound = {
      members,
      account: account.id,
      name: account.name,
      type: ref.type,
      id: ref.id,
      room: room?.room ?? null,
      text: createHash("sha256").update(input.text).digest("hex"),
    };
    // Bind the membership for confirmation without returning a roster to a send-only caller.
    return { account, room, members, act: { shown: { audience: ref.id }, bound } };
  }

  const send: Capability<Push> = {
    definition: {
      ...base,
      id: "chat.push.send",
      kind: "command",
      effect: "write",
      channels: ["http", "mcp", "cli", "automation"],
      requires: { scopes: ["write"] },
      acts: [
        {
          act: "post",
          resource: "chat.conversation",
          target: "conversation",
          when: "conversation",
          reaches: ["people"],
        },
        { act: "post", resource: "notifications.notice", target: "user", when: "user", reaches: ["people"] },
      ],
      description:
        "As a service account, send text to exactly one authorized destination. Use conversation for an internal group or space, or user for an employee's private notification. No membership or history access is granted.",
      input: {
        type: "object",
        additionalProperties: false,
        required: ["text"],
        properties: { ...target, text: { type: "string", minLength: 1, maxLength: MESSAGE_LIMIT, pattern: "\\S" } },
      },
      output: { type: "object", required: ["id"], properties: { id: identifier } },
    },
    authorizeCaller(context) {
      if (context.actor.kind !== "service")
        throw new WorkspaceError("forbidden", "Only a service account can send a push.");
    },
    resources(input, context) {
      return [{ resource: destination(context.workspace, input), action: "edit" }];
    },
    async authorizeResult(input, context) {
      await resolve(input, context);
    },
    async confirmation(input, context) {
      return (await resolve(input, context)).act;
    },
    async run(input, context) {
      const { workspace } = context;
      const { room, members, account, act } = await resolve(input, context);
      holdToConfirmed(context, act);
      await chat.emoji.check(workspace, input.text);
      await chat.limitRate(context, await options.perMinute(workspace));
      const key = context.idempotencyKey ?? context.operationId ?? randomUUID();
      const id =
        "push:" +
        createHash("sha256")
          .update(JSON.stringify([workspace, account.id, key]))
          .digest("hex");
      const verify = async () => {
        const current = await resolve(input, context);
        if (!isDeepStrictEqual(current.act.bound, act.bound))
          throw new WorkspaceError("conflict", "The destination, audience or service account changed.");
      };
      if (room?.room) {
        const message = {
          id,
          text: input.text,
          everyone: false,
          files: [],
          mentions: [],
          audience: members,
          app: { connector: account.id, name: account.name, organizationAgent: true as const, requester: account.id },
        };
        const sent = await options.provider.send(workspace, room.room, account.id, message, id, verify);
        if (sent.message.id !== id || sent.message.app?.connector !== account.id || sent.message.text !== input.text)
          throw new WorkspaceError("conflict", "This message ID is already in use.");
        await chat.projectSent(context, room, sent);
      } else {
        if (!notifications || (notifications.available && !(await notifications.available(workspace))))
          throw new WorkspaceError("not_enabled", "Notifications are unavailable.");
        await verify();
        await notifications.notify(context, {
          recipients: members,
          app: "chat",
          category: "message",
          key: id,
          title: { id: "chat.push.sender", params: { name: account.name } },
          body: { id: "chat.push.body", params: { text: input.text } },
        });
      }
      return { id };
    },
  };
  return [list, set, send, ...policy.capabilities] as Capability[];
}
