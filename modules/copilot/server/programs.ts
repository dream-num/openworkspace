import { randomUUID } from "node:crypto";
import { DEVICE_ACT, DEVICE_LIMITS } from "@open-workspace/copilot-contracts";
import type { DeviceStart, ResolvedContext, RunView } from "@open-workspace/copilot-contracts";
import type { CapabilityDefinition, JsonSchema } from "@open-workspace/core/capability";
import type { ExecutionContext } from "@open-workspace/core/context";
import { WorkspaceError } from "@open-workspace/core/errors";
import { PROGRAM_WORK_LIST } from "@open-workspace/core/program-work";
import type { ProgramWork, ProgramWorkAsk, ProgramWorkPlace } from "@open-workspace/core/program-work";
import type { Capability } from "@open-workspace/server-core/capabilities";
import { materialBudget, textCost } from "@open-workspace/server-core/models";
import type { OwnProgramMaterial, OwnPrograms, ProgramConversation } from "@open-workspace/server-core/own-programs";
import type { Devices, DeviceTurn } from "./devices.ts";
import { programIn } from "./program-names.ts";
import type { CopilotRepository, StoredDevice, StoredDeviceTask } from "./repository.ts";
import { DEVICE_PROVIDER } from "./runs.ts";
import type { createRuns } from "./runs.ts";
import { themself } from "./turns.ts";

/*
 * Work for the agent programs on people's own computers that they ask their assistant for in another app, as with a
 * mention of it in a Chat conversation (decision 0152). Each piece is a run of their assistant that the program
 * answers, so the steps, the questions, the stop and the answer are those of any other. The other app says where it
 * was asked, shows a small window of it there to its person alone, and hears when it ended.
 */

/** How many of its latest turns are looked through, and how many steps the window shows. */
const LOOKED = 100,
  SHOWN = 10,
  STEPS = 6;
/** How much of what stands around the words a program is given, in characters. */
export const MATERIAL = 24_000;
/** How much of what a call would write the window shows, in characters. */
const WRITTEN = 2_000;

/** What a program is given of it, with the items that are in it. Of too much the oldest goes, and first what the words do not point to. */
export function materialOf(material: OwnProgramMaterial, most = MATERIAL) {
  const pointed = [...material.pointed],
    around = [...material.around];
  const serialize = () => JSON.stringify({ ...material, pointed, around });
  while (around.length || pointed.length) {
    const value = serialize();
    if (value.length <= most && textCost(value) <= materialBudget / 2) break;
    (around.length ? around : pointed).shift();
  }
  const items = [...pointed, ...around].toSorted((left, right) => Date.parse(left.at) - Date.parse(right.at));
  const files = [material.request, ...pointed, ...around.toReversed()].flatMap(
    (item) => item?.attachments?.map(({ id }) => id) ?? [],
  );
  return { text: serialize(), items: items.map(({ id }) => id), attachments: [...new Set(files)] };
}

/** Only the verified, single conversation read from a Chat composer supplies ambient material. */
export async function openProgramMaterial(
  provider: ProgramConversation | undefined,
  context: ExecutionContext,
  open: ResolvedContext,
  attached: string[],
) {
  if (!provider || open.moduleId !== "chat" || open.providerId !== "chat.conversation" || open.refused.length) return;
  const [source] = open.contentRefs;
  if (
    open.resources.length !== 1 ||
    open.contentRefs.length !== 1 ||
    source.resource.type !== "chat.conversation" ||
    source.capability !== "chat.message.list" ||
    source.input.forAssistant !== true ||
    source.input.conversation !== source.resource.id
  )
    return;
  const { thread } = source.input;
  if (thread !== undefined && (typeof thread !== "string" || !thread)) return;
  if (open.surfaceId !== (thread ? "chat:thread" : "chat:conversation")) return;
  const material = await provider.read(context, { conversation: source.resource.id, thread, attached });
  if (!material) return;
  const { recheck, ...initial } = material;
  return {
    ...materialOf(initial),
    ...(recheck && {
      recheck: async () => {
        const current = await recheck();
        return current && materialOf(current);
      },
    }),
  };
}

/** Without the earlier session keep the original request and the latest complete corrections that fit. */
function promptWithReplies(prompt: string, replies: string[]) {
  let suffix = "";
  for (const reply of replies.toReversed()) {
    if (prompt.length + 1 + reply.length + suffix.length > DEVICE_LIMITS.prompt) break;
    suffix = "\n" + reply + suffix;
  }
  return (prompt + suffix).slice(0, DEVICE_LIMITS.prompt);
}

type Runs = Pick<ReturnType<typeof createRuns>, "start" | "read">;

export function createOwnPrograms({
  repository,
  devices,
  runs,
  localization,
  now = Date.now,
  changed,
}: {
  repository: CopilotRepository;
  devices: Pick<Devices, "turn" | "allowance" | "online">;
  runs: Runs;
  localization?(workspace: string, person: string): Promise<ExecutionContext["localization"]>;
  /** Tells the person's clients that one of these pieces of work began or could not. */
  changed(context: ExecutionContext, device: string): Promise<void>;
  now?: () => number;
}): OwnPrograms & {
  list(place: Pick<ProgramWorkPlace, "app" | "place">, context: ExecutionContext): Promise<ProgramWork[]>;
} {
  async function programs(workspace: string, person: string): Promise<StoredDevice[]> {
    const allowed = await devices.allowance(workspace, person);
    if (!allowed?.remote) return [];
    const ready = (device: StoredDevice) => Number(devices.online(device) && !device.problem) * 2 + Number(device.main);
    return (await repository.devices(workspace, person))
      .filter((device) => device.handover && allowed.agents.includes(device.agent))
      .sort((left, right) => ready(right) - ready(left));
  }
  /** What was asked from a place, newest first. */
  async function works(workspace: string, person: string, app: string, place: string): Promise<StoredDeviceTask[]> {
    const own = await repository.devices(workspace, person);
    const all = await Promise.all(own.map((device) => repository.recentDeviceTasks(workspace, device.id, LOOKED)));
    return all
      .flat()
      .filter((task) => task.person === person && task.from?.app === app && task.from.place === place)
      .sort((left, right) => right.createdAt - left.createdAt);
  }
  /** The last work asked for in the same thread, which may have begun it. */
  const before = async (context: ExecutionContext, { app, place, thread, item }: ProgramWorkPlace) => {
    const recent = await works(context.workspace, context.actor.id, app, place);
    return (
      recent.find(({ from }) => from!.item === item) ??
      (thread ? recent.find(({ from }) => from!.thread === thread || from!.item === thread) : undefined)
    );
  };
  const going = (task: StoredDeviceTask) => task.state === "waiting" || task.state === "running";

  return {
    async primary(context) {
      return (await programs(context.workspace, context.actor.id)).find((device) => device.main)?.id;
    },

    async named(context, words, from, resume) {
      const all = await programs(context.workspace, context.actor.id);
      if (!all.length) return;
      const spoken = resume ? undefined : programIn(words, all);
      // In a thread the work goes on with the program that did it, unless the words name another.
      const earlier = spoken ? undefined : (resume ?? (from.thread && (await before(context, from))?.device));
      const found = spoken ?? all.find((device) => device.id === earlier);
      if (!found) return;
      const allowed = await devices.allowance(context.workspace, context.actor.id);
      return {
        id: found.id,
        name: found.name,
        deviceName: found.deviceName,
        readsAround: !!allowed && allowed.reach !== "text",
      };
    },

    async start(context, program, { prompt, replies = [], material, from }) {
      const { workspace, actor } = context;
      const known = await localization?.(workspace, actor.id);
      const own = themself(context, known);
      try {
        const last = await before(own, from.previousRequest ? { ...from, thread: undefined } : from);
        // The same program goes on where it was, unless it still works on that.
        const session = last && last.device === program.id && !going(last) ? last.from!.session : undefined;
        const kept = session === undefined ? undefined : await repository.session(workspace, session);
        // Another request in the thread may have advanced the program since this question.
        // Only resume the exact turn. Otherwise rebuild the request with its own replies.
        const latest =
          kept?.user === actor.id ? (await repository.runs(workspace, kept.id, actor.id)).at(-1) : undefined;
        const resume = latest && latest.id === last?.from?.run ? latest.session : undefined;
        // The session already holds the request. Repeating it can repeat an action the program took.
        const words =
          resume && last?.state === "done" && replies.length ? replies.at(-1)! : promptWithReplies(prompt, replies);
        const given = material && materialOf(material);
        const attachments = given?.attachments.length ? given.attachments : undefined;
        const input: DeviceStart = { device: program.id, prompt: words, attachments };
        const turn: DeviceTurn = await devices.turn(input, own, {
          from,
          ...(given && { material: given }),
        });
        await runs.start(
          { prompt: words, attachments, ...(resume && { session: resume }) },
          own,
          undefined,
          undefined,
          undefined,
          turn,
        );
      } catch (error) {
        if (!(error instanceof WorkspaceError)) throw error;
        const ended = now();
        await repository.addDeviceTask({
          workspace,
          person: actor.id,
          id: randomUUID(),
          device: program.id,
          state: "failed",
          createdAt: ended,
          contactAt: ended,
          endedAt: ended,
          from,
          error: error.message.slice(0, 1000),
        });
        await changed(own, program.id);
        return false;
      }
      await changed(own, program.id);
      return true;
    },

    async ended(workspace, run) {
      const record = await repository.run(workspace, run);
      if (!record?.provider.startsWith(DEVICE_PROVIDER) || !record.endedAt) return;
      const task = (
        await repository.recentDeviceTasks(workspace, record.provider.slice(DEVICE_PROVIDER.length), LOOKED)
      ).find(({ from }) => from?.run === run);
      if (!task?.from) return;
      const { app, place, item, thread, revision, previousRequest } = task.from;
      return {
        program: task.device,
        startedAt: record.startedAt,
        revision,
        previousRequest,
        app,
        place,
        item,
        ...(thread && { thread }),
        person: record.user,
        state: record.state === "done" ? "done" : record.state === "cancelled" ? "cancelled" : "failed",
        answer: record.answer,
      };
    },

    async list({ app, place }, context) {
      const own = new Map(
        (await repository.devices(context.workspace, context.actor.id)).map((device) => [device.id, device]),
      );
      const tasks = (await works(context.workspace, context.actor.id, app, place)).slice(0, SHOWN);
      return Promise.all(
        tasks.map(async (task): Promise<ProgramWork> => {
          const device = own.get(task.device)!;
          const { run, session, item, thread, given } = task.from!;
          const view: RunView | undefined = run ? await runs.read(run, context).catch(() => undefined) : undefined;
          const ask = view?.state === "waiting" ? asked(view) : undefined;
          const state = view
            ? view.state === "waiting" && !ask
              ? "running"
              : view.state
            : going(task)
              ? "running"
              : task.state;
          const error = view?.error ?? task.error;
          const ended = view ? view.endedAt : task.endedAt;
          return {
            item,
            ...(thread && { thread }),
            ...(view && { run, session }),
            name: device.name,
            deviceName: device.deviceName,
            state: state as ProgramWork["state"],
            ...(given?.length && { given }),
            steps: (view?.steps ?? []).slice(-STEPS).map((step) => ({
              id: step.call,
              capability: step.capability,
              title: step.title,
              outcome: step.outcome,
            })),
            stepCount: view?.steps.length ?? 0,
            ...(ask && { ask }),
            ...(state === "failed" && error && { error }),
            startedAt: task.createdAt,
            ...(ended !== undefined && { endedAt: ended }),
          };
        }),
      );
    },
  };
}

function asked({ ask }: RunView): ProgramWorkAsk | undefined {
  if (!ask) return;
  if (ask.capability !== DEVICE_ACT) {
    const detail = written(ask.input);
    return {
      id: ask.id,
      kind: "workspace",
      title: ask.question,
      capability: ask.capability,
      effect: ask.effect,
      ...(detail && { detail }),
      ...(ask.link && { link: ask.link }),
    };
  }
  const input = (ask.input ?? {}) as Partial<ProgramWorkAsk>;
  return {
    id: ask.id,
    kind: input.kind ?? "other",
    title: input.title ?? ask.question,
    ...(input.detail && { detail: input.detail }),
    ...(input.outside && { outside: true as const }),
    ...(input.holds && { holds: true as const }),
  };
}
/** What a call would write, so that nobody allows a message they have not read. The rest is on the request's page. */
function written(input: unknown): string | undefined {
  if (!input || typeof input !== "object") return;
  const said = ["text", "body", "content", "message", "description", "title", "subject", "name"].map(
    (key) => (input as Record<string, unknown>)[key],
  );
  const first = said.find((value): value is string => typeof value === "string" && value.trim() !== "");
  return first && first.length > WRITTEN ? first.slice(0, WRITTEN) + "\u2026" : first;
}

const word: JsonSchema = { type: "string" };
const object = (properties: Record<string, JsonSchema>, required: string[]): JsonSchema & { type: "object" } => ({
  type: "object",
  additionalProperties: false,
  required,
  properties,
});
const inPerson =
  "What a person's assistant or own computer does for them is shown to them alone, at a client of theirs. A program that works for them reads its run.";
const definition: CapabilityDefinition = {
  version: 1,
  module: "copilot",
  execution: "inline",
  openWorld: false,
  id: PROGRAM_WORK_LIST,
  kind: "query",
  effect: "none",
  idempotent: true,
  requires: { scopes: ["read"] },
  channels: ["http"],
  leftOut: { mcp: inPerson, cli: inPerson, automation: inPerson },
  acts: [{ act: "read", resource: "copilot.run" }],
  description:
    "Lists the work that the caller asked their assistant for in one place of another app, as a Chat conversation, and that it or an agent program on their computer does or did: where it stands, its last steps, what it writes and what it asks permission for.",
  input: object(
    { app: { type: "string", minLength: 1, maxLength: 40 }, place: { type: "string", minLength: 1, maxLength: 200 } },
    ["app", "place"],
  ),
  output: object(
    {
      work: {
        type: "array",
        items: object(
          {
            item: word,
            thread: word,
            run: word,
            session: word,
            name: word,
            deviceName: word,
            state: { enum: ["running", "waiting", "done", "failed", "cancelled"] },
            given: { type: "array", items: word },
            steps: {
              type: "array",
              items: object({ id: word, capability: word, title: word, outcome: word }, [
                "id",
                "capability",
                "title",
                "outcome",
              ]),
            },
            stepCount: { type: "integer" },
            ask: object(
              {
                id: word,
                kind: word,
                title: word,
                detail: word,
                outside: { type: "boolean", enum: [true] },
                holds: { type: "boolean", enum: [true] },
                capability: word,
                effect: word,
                link: word,
              },
              ["id", "kind", "title"],
            ),
            written: word,
            error: word,
            startedAt: { type: "number" },
            endedAt: { type: "number" },
          },
          ["item", "name", "state", "steps", "stepCount", "startedAt"],
        ),
      },
    },
    ["work"],
  ),
};
type Listed = Pick<ReturnType<typeof createOwnPrograms>, "list">;
export const programCapabilities = (sources: Listed[]): Capability[] => [
  {
    definition,
    run: async (input: { app: string; place: string }, context) => ({
      work: (await Promise.all(sources.map((source) => source.list(input, context))))
        .flat()
        .sort((left, right) => right.startedAt - left.startedAt)
        .slice(0, SHOWN),
    }),
  } as Capability,
];
