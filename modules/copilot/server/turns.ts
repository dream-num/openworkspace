import { randomUUID } from "node:crypto";
import { endedStates } from "@open-workspace/copilot-contracts";
import type { ExecutionContext } from "@open-workspace/core/context";
import { isWorkspaceError } from "@open-workspace/core/errors";
import type { ProgramWork, ProgramWorkPlace } from "@open-workspace/core/program-work";
import type { AssistantTurn, AssistantTurns } from "@open-workspace/server-core/assistant-turns";
import type { AgentTool } from "./agent.ts";
import type { DeviceTurn } from "./devices.ts";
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

export function createAssistantTurns({
  repository,
  runs,
  localization,
}: {
  repository: CopilotRepository;
  runs: Pick<ReturnType<typeof createRuns>, "start" | "read">;
  localization?(workspace: string, person: string): Promise<ExecutionContext["localization"]>;
}): AssistantTurns & {
  list(place: Pick<ProgramWorkPlace, "app" | "place">, context: ExecutionContext): Promise<ProgramWork[]>;
} {
  const latest = (workspace: string, person: string, place: Pick<ProgramWorkPlace, "app" | "place">) =>
    repository.answeredBy(workspace, person, APP_PROVIDER + providerOf(place), LOOKED);

  return {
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
        const before =
          from.thread === undefined
            ? undefined
            : (await latest(workspace, actor.id, from)).find((run) => {
                const asked = askedIn(run);
                return (
                  endedStates.includes(run.state) && (asked?.thread === from.thread || asked?.item === from.thread)
                );
              })?.session;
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
