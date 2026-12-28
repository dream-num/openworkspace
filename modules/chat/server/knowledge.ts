import { createHash } from "node:crypto";
import { CONVERSATION, MESSAGE } from "@open-workspace/chat-contracts";
import { WorkspaceError } from "@open-workspace/core/errors";
import type { ResourceRef } from "@open-workspace/core/resource";
import type { CapabilityRegistry } from "@open-workspace/server-core/capabilities";
import type { IndexedSource } from "@open-workspace/server-core/knowledge";
import { needsProductGrant } from "@open-workspace/server-core/knowledge-query";
import { collectPage } from "@open-workspace/server-core/tasks";
import { canReadMessage, isMessageExpired } from "./lifecycle.ts";
import type { ChatProvider } from "./provider.ts";
import type { ChatRepository, StoredConversation, StoredMember, StoredMessage } from "./repository.ts";
import type { Chat } from "./service.ts";

/*
 * Chat's messages for the content index (KG1, KNO-001). A message is a source of one passage, its text in effect,
 * found at its conversation and thread; the conversation is the place an administrator switches indexing off for
 * (KAT-05). The index reads a message as the workspace itself; a person is answered only by what they read in Chat
 * at that moment: an active member of the conversation, from the first message they were given, not removed (KAT-03,
 * KAT-04, CHAT-004). Nothing here widens what Chat shows.
 */

const ref = (workspace: string, type: string, id: string): ResourceRef => ({ workspace, type, id });
const own = (resource: ResourceRef, type: string) => resource.type === type && resource.source === undefined;
/** The text in effect is the last edit's, or the message's own; a move to another conversation never happens. */
const topicsAllowed = (space: StoredConversation, message: StoredMessage) =>
  space.kind === "space" &&
  !space.encrypted &&
  !space.allowsGuests &&
  space.settings.knowledgeTopics === true &&
  !message.app;
const revisionOf = (message: StoredMessage, space: StoredConversation) =>
  createHash("sha256")
    .update(
      JSON.stringify([
        message.conversation,
        message.eventId,
        message.editEvent ?? null,
        message.linkPreview?.title ?? null,
        ...(topicsAllowed(space, message) ? ["topics"] : []),
      ]),
    )
    .digest("hex");
const indexable = (message: StoredMessage | undefined): message is StoredMessage =>
  Boolean(message && !message.removedAt && !message.notice);

export function chatPassages(
  chat: Pick<Chat, "within" | "currentReader"> & { now?: () => number },
  repository: ChatRepository,
  provider: ChatProvider,
  registry: CapabilityRegistry | undefined,
  enabled: (workspace: string) => Promise<boolean>,
  now: () => number = chat.now ?? Date.now,
): IndexedSource {
  // Share only concurrent index reads. A later edit, withdrawal or change
  // of room settings must start a new lookup, even for the same message.
  const messageForIndex = collectPage<string, StoredMessage | undefined>(
    32,
    async (workspace, ids) => {
      if (ids.length === 1) return [await repository.message(workspace, ids[0])];
      const rows = await repository.messagesById(workspace, [...new Set(ids)]);
      const byId = new Map(rows.map((row) => [row.id, row]));
      return ids.map((id) => byId.get(id));
    },
    queueMicrotask,
  );
  type ReadEvent = { workspace: string; conversation: string; event: string };
  const eventForIndex = collectPage(
    32,
    async (_room, requests: ReadEvent[]) => {
      const { workspace, conversation: id } = requests[0];
      const conversation = await repository.conversation(workspace, id);
      if (
        !conversation ||
        conversation.deletedAt ||
        conversation.encrypted ||
        conversation.kind === "ephemeral" ||
        !conversation.room
      )
        return requests.map(() => undefined);
      const events = await provider.read(workspace, conversation.room, [...new Set(requests.map((r) => r.event))]);
      return requests.map((r) => ({ conversation, content: events.get(r.event) }));
    },
    queueMicrotask,
  );
  return {
    module: "chat",
    indexingPlace: {
      type: CONVERSATION,
      async ancestors(place) {
        if (!own(place, CONVERSATION)) return undefined;
        const conversation = await repository.conversation(place.workspace, place.id);
        return conversation && !conversation.deletedAt ? [] : undefined;
      },
    },
    // A voice message's passage is its transcript, which arrives after the message (VOI-033).
    events: [
      "chat.message.created",
      "chat.message.edited",
      "chat.message.transcribed",
      "chat.message.removed",
      "chat.conversation.deleted",
      "chat.conversation.changed",
    ],
    async existing(workspace, after, limit) {
      // Notices and removed messages are listed too: the cursor is the organization's order, and `read` leaves them out.
      const found = await repository.messagesAfter(workspace, after ? Number(after) : 0, limit + 1);
      const page = found.slice(0, limit);
      return {
        resources: page.map((message) => ref(workspace, MESSAGE, message.id)),
        ...(found.length > limit ? { nextCursor: String(page[page.length - 1].position) } : {}),
      };
    },
    directOriginal(event) {
      if (
        event.type !== "chat.message.created" &&
        event.type !== "chat.message.edited" &&
        event.type !== "chat.message.transcribed"
      )
        return;
      const { message } = event.data as { message?: string };
      if (message) return ref(event.workspace, MESSAGE, message);
    },
    async affected(event) {
      const data = event.data as { conversation?: string; message?: string; fields?: string[] };
      if (event.type === "chat.conversation.changed" && !data.fields?.includes("knowledgeTopics")) return [];
      if (event.type !== "chat.conversation.deleted" && event.type !== "chat.conversation.changed")
        return data.message ? [ref(event.workspace, MESSAGE, data.message)] : [];
      if (!data.conversation) return [];
      const gone: ResourceRef[] = [];
      for (let position = 0; ;) {
        const page = await repository.messagesAfter(event.workspace, position, 500, data.conversation);
        gone.push(...page.map((message) => ref(event.workspace, MESSAGE, message.id)));
        if (page.length < 500) return gone;
        position = page[page.length - 1].position;
      }
    },
    async read(resource) {
      if (!own(resource, MESSAGE)) return undefined;
      const message = await messageForIndex(resource.workspace, resource.id);
      if (!indexable(message) || isMessageExpired(message, now())) return undefined;
      const { workspace } = resource;
      const event = message.editEvent ?? message.eventId;
      const found = await eventForIndex(JSON.stringify([workspace, message.conversation]), {
        workspace,
        conversation: message.conversation,
        event,
      });
      if (!found || isMessageExpired(message, now())) return undefined;
      const { conversation, content } = found;
      // The provider leaves out what it cannot give at the moment. Failing keeps what is indexed and lets the task try again.
      if (!content || (content.type !== "message" && content.type !== "edit" && content.type !== "transcript"))
        throw new Error("The message server did not give this message's text.");
      const text = [content.message.text.trim(), message.linkPreview?.title?.trim()].filter(Boolean).join("\n");
      return {
        resource,
        places: [ref(resource.workspace, CONVERSATION, conversation.id)],
        revision: revisionOf(message, conversation),
        updatedAt: message.editedAt ?? message.sentAt,
        ...(topicsAllowed(conversation, message) && {
          extraction: {
            subject: { type: "Message", resource },
            points: new Map([["text", { kind: "Topic" as const }]]),
          },
        }),
        passages: text
          ? [
              {
                key: "text",
                language: "und",
                text,
                anchor: {
                  kind: "message",
                  conversation: conversation.id,
                  ...(message.thread ? { thread: message.thread } : {}),
                },
              },
            ]
          : [],
      };
    },
    async readableRevisions(context, resources, mode) {
      if (!(await enabled(context.workspace))) return resources.map(() => undefined);
      const reader = await chat.currentReader(context);
      if (!reader) return resources.map(() => undefined);
      const at = now();
      const memberships = new Map<string, { member: StoredMember; conversation: StoredConversation } | undefined>();
      const revisions: (string | undefined)[] = [];
      const eligible = (ref: ResourceRef) => ref.workspace === context.workspace && own(ref, MESSAGE);
      const ids = [...new Set(resources.filter(eligible).map((ref) => ref.id))];
      const messages = new Map<string, StoredMessage>();
      // Keep the original order and holes in the permission result. Sharing
      // one lookup across a page must never share membership across readers.
      for (let offset = 0; offset < ids.length; offset += 100) {
        if (ids.length === 1) {
          const row = await repository.message(context.workspace, ids[0]);
          if (row) messages.set(row.id, row);
        } else {
          for (const row of await repository.messagesById(context.workspace, ids.slice(offset, offset + 100)))
            messages.set(row.id, row);
        }
      }
      for (const resource of resources) {
        const message = eligible(resource) ? messages.get(resource.id) : undefined;
        if (!indexable(message) || isMessageExpired(message, at)) {
          revisions.push(undefined);
          continue;
        }
        if (!memberships.has(message.conversation)) {
          // The rule Chat's own reads use: an active member, in a conversation that still exists and admits them.
          memberships.set(
            message.conversation,
            await chat.within(reader, message.conversation).then(
              (found) => (found.conversation.encrypted || found.conversation.kind === "ephemeral" ? undefined : found),
              (error: unknown) => {
                if (error instanceof WorkspaceError) return undefined;
                throw error;
              },
            ),
          );
        }
        const current = memberships.get(message.conversation);
        const readable =
          current &&
          canReadMessage(current.member, message, at) &&
          (!needsProductGrant(reader) ||
            (await registry?.admitRead(
              "chat.message.get",
              { conversation: message.conversation, message: message.id },
              reader,
              mode,
            )));
        revisions.push(readable ? revisionOf(message, current.conversation) : undefined);
      }
      return revisions.some(Boolean) && !(await enabled(context.workspace))
        ? resources.map(() => undefined)
        : revisions;
    },
  };
}
