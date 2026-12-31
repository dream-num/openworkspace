import { randomUUID } from "node:crypto";
import { answerBlock, endedStates } from "@open-workspace/copilot-contracts";
import type { ExecutionContext } from "@open-workspace/core/context";
import { isWorkspaceError } from "@open-workspace/core/errors";
import type { ProgramWork, ProgramWorkPlace } from "@open-workspace/core/program-work";
import { words } from "@open-workspace/server-core/agent-access";
import type { AssistantAttachment, AssistantTurn, AssistantTurns } from "@open-workspace/server-core/assistant-turns";
import type { CapabilityRegistry } from "@open-workspace/server-core/capabilities";
import type { MessagePart } from "@open-workspace/server-core/models";
import type { BlobStorage } from "@open-workspace/server-core/storage";
import type { AgentTool } from "./agent.ts";
import {
  attachmentReadCapability,
  loadAttachmentImages,
  MAX_ATTACHMENTS,
  resolveTurnAttachments,
  selectedAttachment,
} from "./attachments.ts";
import type { AttachmentDocuments } from "./attachments.ts";
import type { DeviceTurn } from "./devices.ts";
import { excerptStart } from "./project-excerpts.ts";
import type { CopilotRepository, StoredRun } from "./repository.ts";
import { APP_PROVIDER } from "./runs.ts";
import type { createRuns } from "./runs.ts";

/*
 * What another app prepares for a person's mention of their own assistant, as Chat does the reply to one, kept as a
 * turn of that assistant (decision 0153). The app does the work and tells of it here. The run around it is an ordinary
 * one, so its person reads it as it goes, stops it, and finds it among their conversations with the assistant.
 */

/** How many of the latest from one place are looked through, and how much of an answer that is being written is shown. */
const LOOKED = 10,
  WRITTEN = 4_000;

const providerOf = ({ app, place }: Pick<ProgramWorkPlace, "app" | "place">) => `${app}:${place}`;
const askedIn = ({ context }: StoredRun) => (context && "asked" in context ? context.asked : undefined);

/** The person at a client of theirs. They wrote it themself, and the app that carries it on has checked that. */
export const themself = (
  { workspace, role, actor }: ExecutionContext,
  localization: ExecutionContext["localization"],
): ExecutionContext => ({
  workspace,
  role,
  actor: { id: actor.id, kind: "person", name: actor.name },
  requestId: randomUUID(),
  channel: "http",
  scopes: ["read", "write"],
  ...(localization && { localization }),
});

/** Only the assistant's choices and forms can fill a reply. Code, pages and actions stay out of it. */
export function questionWithControl(answer: string) {
  const source = answer.trim();
  const start = /^```workspace-(choices|form|view)\s*$/m.exec(source);
  if (!start) return;
  const rest = source.slice(start.index);
  // Some programs put a closing sentence after the choice. Validate the block alone.
  const close = /^```[ \t]*\r?$/m.exec(rest);
  const control = close ? rest.slice(0, close.index + 3) : rest;
  const block = answerBlock(control);
  const text = [source.slice(0, start.index).trim(), rest.slice(control.length).trim()].filter(Boolean).join("\n\n");
  if (block?.kind === "choices" || (block?.kind === "visual" && block.view.kind === "form")) {
    return { text, control };
  }
  // An unfinished form or choice is still private. The owner can answer in words.
  if (start[1] !== "view" || /"kind"\s*:\s*"form"/.test(control)) return { text };
}

export function createAssistantTurns({
  repository,
  runs,
  localization,
  documents,
  blobs,
  registry,
}: {
  repository: CopilotRepository;
  documents?: AttachmentDocuments;
  blobs?: BlobStorage;
  registry: CapabilityRegistry;
  runs: Pick<ReturnType<typeof createRuns>, "start" | "read">;
  localization?(workspace: string, person: string): Promise<ExecutionContext["localization"]>;
}): AssistantTurns & {
  list(place: Pick<ProgramWorkPlace, "app" | "place">, context: ExecutionContext): Promise<ProgramWork[]>;
} {
  const latest = (workspace: string, person: string, place: Pick<ProgramWorkPlace, "app" | "place">) =>
    repository.answeredBy(workspace, person, APP_PROVIDER + providerOf(place), LOOKED);

  return {
    question: questionWithControl,

    async attachments(context, ids, attached = []) {
      const files: AssistantAttachment[] = [];
      // Explicit attachments keep their slots. An id present in both sources still counts only once.
      const kept = new Set(attached);
      for (const id of ids.slice(0, MAX_ATTACHMENTS * 3)) {
        if (!kept.has(id) && kept.size >= MAX_ATTACHMENTS) continue;
        try {
          const { attachments, revisions } = await resolveTurnAttachments({ documents }, context, [id]);
          kept.add(id);
          files.push({ ...attachments[0], revision: revisions[0] });
        } catch (error) {
          // One restricted file must not reveal its title or suppress the rest of the conversation.
          if (!isWorkspaceError(error)) throw error;
        }
      }
      return files;
    },

    async read(context, files, vision, turn, query) {
      const { images, inlineIds } = await loadAttachmentImages({ documents, blobs }, context, files, vision);
      const parts: MessagePart[] = [];
      const terms = words(query);
      let next = 0;
      for (const file of files) {
        turn.signal.throwIfAborted();
        if (inlineIds.has(file.id)) {
          const { data, mimeType } = images[next++];
          parts.push(
            { type: "text", text: JSON.stringify({ image: file.id }) },
            { type: "image", data, mediaType: mimeType },
          );
          continue;
        }
        const capability = attachmentReadCapability(file);
        let excerpt: string | undefined;
        let truncated = false;
        if (capability) {
          const selection = selectedAttachment(file);
          try {
            const output = await registry.execute(capability, selection.read.input, context, turn.signal);
            turn.did(capability);
            const material = selection.material(output);
            const text = typeof material === "string" ? material : JSON.stringify(material);
            if (text) {
              // A question can point to the middle of a long file. Rank only the text this reader returned.
              const start = excerptStart(text, terms, WRITTEN);
              truncated = text.length > WRITTEN;
              excerpt = text.slice(start, start + WRITTEN);
            }
          } catch (error) {
            if (!isWorkspaceError(error)) throw error;
          }
        }
        parts.push({ type: "text", text: JSON.stringify({ file: file.id, excerpt: excerpt || null, truncated }) });
      }
      return parts;
    },

    async take<T>(
      context: ExecutionContext,
      { prompt, from, failure, signal }: Parameters<AssistantTurns["take"]>[1],
      work: (turn: AssistantTurn) => Promise<{ answer: string; value: T } | { failed: string; value: T }>,
    ) {
      const { workspace, actor } = context;
      const own = themself(context, await localization?.(workspace, actor.id));
      let made: Promise<{ value: T } | undefined> | undefined;
      const turn: DeviceTurn = {
        app: from,
        id: providerOf(from),
        name: "",
        deviceName: "",
        reach: "text",
        async check() {},
        start(_task, { hooks }) {
          const stop = new AbortController();
          const message = randomUUID();
          const working = work({
            signal: signal ? AbortSignal.any([signal, stop.signal]) : stop.signal,
            did(capability) {
              const call = randomUUID();
              const tool: AgentTool = {
                name: capability,
                capability,
                description: "",
                input: {},
                effect: "none",
                execute: async () => ({ text: "", isError: false }),
              };
              hooks.event({ type: "tool.started", call, tool, input: {} });
              hooks.event({ type: "tool.ended", call, tool, text: "", isError: false });
            },
            wrote: (delta) => hooks.event({ type: "text.delta", message, delta }),
          });
          made = working.then(
            ({ value }) => ({ value }),
            (error) => {
              if (stop.signal.aborted) return undefined;
              throw error;
            },
          );
          // It may fail before anybody waits for it.
          made.catch(() => undefined);
          const done = working.then(
            (result) =>
              "failed" in result
                ? { state: "failed" as const, answer: "", error: result.failed }
                : { state: "done" as const, answer: result.answer },
            () =>
              stop.signal.aborted
                ? { state: "cancelled" as const, answer: "" }
                : { state: "failed" as const, answer: "", error: failure },
          );
          return { steer() {}, abort: () => stop.abort(), done };
        },
      };
      try {
        // A thread goes on in the conversation that it began, as with a program on the person's computer.
        const previous = (await latest(workspace, actor.id, from)).filter((run) => endedStates.includes(run.state));
        const same = previous.find((run) => askedIn(run)?.item === from.item);
        const before =
          same?.session ??
          (from.thread &&
            previous.find((run) => {
              const asked = askedIn(run);
              return asked?.thread === from.thread || asked?.item === from.thread;
            })?.session);
        const { state } = await runs.start(
          { prompt, ...(before && { session: before }) },
          own,
          undefined,
          undefined,
          undefined,
          turn,
        );
        if (!made && endedStates.includes(state)) return undefined;
      } catch (error) {
        // The assistant may keep no conversations here. The person's request does not depend on that.
        if (!made && !isWorkspaceError(error)) throw error;
      }
      if (made) return made;
      const alone = await work({ signal: signal ?? new AbortController().signal, did() {}, wrote() {} });
      return { value: alone.value };
    },

    async list(place, context) {
      const { workspace, actor } = context;
      const stored = await latest(workspace, actor.id, place);
      if (!stored.length) return [];
      const name = (await repository.agent(workspace, actor.id))?.name ?? "";
      const shown = await Promise.all(
        stored.map(async (run): Promise<ProgramWork | undefined> => {
          const asked = askedIn(run);
          const view = asked && (await runs.read(run.id, context).catch(() => undefined));
          if (!view) return;
          const { state, answer, steps, error, startedAt, endedAt } = view;
          // Once it ended, its person reviews the whole of it below their message.
          const written = state === "running" ? answer.slice(-WRITTEN).trim() : "";
          return {
            item: asked.item,
            ...(asked.thread && { thread: asked.thread }),
            run: view.id,
            session: view.session,
            name,
            state,
            steps: steps.map(({ call, capability, title, outcome }) => ({ id: call, capability, title, outcome })),
            stepCount: steps.length,
            ...(written && { written }),
            ...(state === "failed" && error && { error }),
            startedAt,
            ...(endedAt !== undefined && { endedAt }),
          };
        }),
      );
      return shown.filter((work) => work !== undefined);
    },
  };
}
