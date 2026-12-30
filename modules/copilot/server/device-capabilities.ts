import {
  DEVICE_ACT,
  DEVICE_ANSWER,
  DEVICE_ASK,
  DEVICE_LIMITS,
  DEVICE_SEEN_ROUTE,
  DEVICE_STOP,
  DEVICE_WAIT_SECONDS,
  DEVICE_WORK_ROUTE,
  deviceActs,
  deviceAgents,
  deviceAsks,
  deviceProblems,
  deviceReaches,
} from "@open-workspace/copilot-contracts";
import type {
  DeviceAsk,
  DeviceBind,
  DeviceHold,
  DeviceSaid,
  DeviceSeen,
  DeviceStart,
  DeviceUpdate,
  DeviceWorkAsk,
} from "@open-workspace/copilot-contracts";
import { administrationLeftOut } from "@open-workspace/core/capability";
import type { CapabilityDefinition, JsonSchema } from "@open-workspace/core/capability";
import { WorkspaceError } from "@open-workspace/core/errors";
import { contextEnvelopeSchema } from "@open-workspace/core/surface";
import { contextFor, isInOwnConversation } from "@open-workspace/server-core/capabilities";
import type { Capability } from "@open-workspace/server-core/capabilities";
import type { ServerContext } from "@open-workspace/server-core/module";
import type { FastifyInstance } from "fastify";
import { MAX_ATTACHMENTS } from "./attachments.ts";
import type { Devices } from "./devices.ts";
import { copilotMessages } from "./run-messages.ts";
import type { Runs } from "./runs.ts";

/*
 * The agent programs on people's own computers as capabilities (decision 0152), and the two routes the client on such
 * a computer speaks over.
 */

const id = { type: "string", minLength: 1, maxLength: 100 };
const word = { type: "string", minLength: 1, maxLength: 200 };
const key = {
  type: "string",
  minLength: 1,
  maxLength: 200,
  writeOnly: true,
  description: "The key that connecting the program answered, which only its computer has.",
};
const object = (
  properties: Record<string, JsonSchema>,
  required = Object.keys(properties),
): JsonSchema & { type: "object" } => ({ type: "object", required, additionalProperties: false, properties });
const deviceName = {
  type: "string",
  minLength: 1,
  maxLength: 80,
  pattern: "\\S",
  description: "What its person calls the computer.",
};
const folder = {
  type: "string",
  minLength: 1,
  maxLength: 120,
  pattern: "^[^/\\\\]+$",
  description: "The name of the folder the program works in, never its path.",
};
const models: JsonSchema = {
  type: "array",
  maxItems: DEVICE_LIMITS.models,
  description: "The models the program offers, as it names them.",
  items: object(
    {
      id: word,
      name: word,
      efforts: { type: "array", maxItems: 12, items: word, description: "How hard it may think, weakest first." },
      effort: word,
      speeds: { type: "array", maxItems: 6, items: object({ id: word, name: word }) },
      preset: { type: "boolean", enum: [true], description: "What it takes when nothing is chosen." },
    },
    ["id", "name"],
  ),
};
const choice = object({ model: word, effort: word, speed: word }, []);
const permissions = {
  changes: { type: "boolean", description: "Whether it may change files in its folder." },
  outside: {
    type: "boolean",
    description:
      "Whether it runs as in its person's own terminal: with its own settings, sign-ins, MCP servers and skills, the network and the computer's sign-ins. Its own settings decide what it asks for. Where the organization has it ask every time, it is held in its sandbox and asks before each command that leaves it, as git push.",
  },
  remote: { type: "boolean", description: "Whether turns may start from the web, a phone or another computer." },
  handover: { type: "boolean", description: "Whether the person's assistant may hand it work." },
  main: { type: "boolean", description: "Whether it is the source of the person's assistant. One is at a time." },
};
const asks = {
  enum: [...deviceAsks],
  description:
    "When a program that is held to its folder asks its person. outside: before anything beyond the folder. always: before each change and each command. One that runs as in the terminal asks by its own settings.",
};
const untested = {
  type: "boolean",
  enum: [true],
  description:
    "It is held to its folder and its client was not tested with this version, so it only reads at the most until an administrator allows the version.",
};
const versionRules: JsonSchema = {
  type: "array",
  description: "What the administrator said about versions of the programs. The longest that fits a version decides.",
  items: object({
    agent: { enum: [...deviceAgents] },
    version: {
      type: "string",
      maxLength: 40,
      description: "One version, or the beginning of several: 2.2 is every 2.2.x as well.",
    },
    allow: { type: "boolean", description: "Allowed beyond the tested ones, or stopped." },
  }),
};
const device: JsonSchema & { type: "object" } = object(
  {
    id,
    device: id,
    deviceName,
    agent: { enum: [...deviceAgents] },
    name: word,
    version: word,
    folder,
    ...permissions,
    asks,
    terminal: { type: "boolean", enum: [true], description: "It runs as in its person's own terminal now." },
    models,
    choice,
    online: { type: "boolean" },
    problem: { enum: [...deviceProblems] },
    refused: { type: "boolean", enum: [true], description: "The administrator's rule refuses it now." },
    stopped: { type: "boolean", enum: [true], description: "The administrator stopped this version." },
    untested,
    seenAt: { type: "number" },
    createdAt: { type: "number" },
  },
  [
    "id",
    "device",
    "deviceName",
    "agent",
    "name",
    ...Object.keys(permissions),
    "asks",
    "models",
    "choice",
    "online",
    "createdAt",
  ],
);
const allowance = object({
  agents: { type: "array", items: { enum: [...deviceAgents] } },
  reach: {
    enum: [...deviceReaches],
    description:
      "text: only what is typed. read: what the person may read. full: reads and changes, as with the organization's model.",
  },
  changes: { type: "boolean" },
  outside: { type: "boolean" },
  remote: { type: "boolean" },
  asks: { ...asks, description: "always: its people are asked every time, whatever they chose." },
  versions: versionRules,
});
const answer = object(
  {
    task: id,
    state: { enum: ["running", "done", "failed", "cancelled"] },
    answer: { type: "string" },
    error: { type: "string" },
  },
  ["task", "state"],
);

const inPerson =
  "The program runs on the person's own computer under their own account. Only they connect, choose and use it, at a client of theirs.";
const personal = {
  version: 1,
  module: "copilot",
  execution: "inline",
  openWorld: false,
  channels: ["http"],
  leftOut: { mcp: inPerson, cli: inPerson, automation: inPerson },
} satisfies Partial<CapabilityDefinition>;
const change = {
  ...personal,
  kind: "command",
  effect: "write",
  requires: { scopes: ["write"] },
} satisfies Partial<CapabilityDefinition>;
const inRun = "Only the person's assistant hands work over, in its conversation with them.";
const assisting = {
  version: 1,
  module: "copilot",
  execution: "inline",
  channels: ["mcp"],
  leftOut: { http: inRun, cli: inRun, automation: inRun },
} satisfies Partial<CapabilityDefinition>;

export function deviceCapabilities(devices: Devices, runs: Pick<Runs, "start" | "read" | "answer">): Capability[] {
  const define = <Input>(
    definition: CapabilityDefinition,
    run: Capability<Input>["run"],
    extra: Partial<Capability<Input>> = {},
  ) => ({ definition, run, ...extra }) as Capability;
  const conversation: Capability["availability"] = async (context) =>
    isInOwnConversation(context) ? { state: "ready" } : { state: "not_enabled", reason: inRun };
  return [
    define(
      {
        ...personal,
        id: "copilot.device.list",
        kind: "query",
        effect: "none",
        idempotent: true,
        requires: { scopes: ["read"] },
        acts: [{ act: "read", resource: "copilot.agent" }],
        description:
          "Lists the agent programs the caller connected on their computers, such as Codex or Claude Code, whether each is online, and what the organization allows them.",
        input: object({}),
        output: object({ allowed: allowance, devices: { type: "array", items: device } }, ["devices"]),
      },
      (_input, context) => devices.list(context),
    ),

    define<DeviceBind>(
      {
        ...change,
        id: "copilot.device.bind",
        idempotent: false,
        acts: [{ act: "edit", resource: "copilot.agent" }],
        description:
          "Connects an agent program on the computer the caller is at to their assistant, within what the organization allows. Answers a key once, which that computer keeps.",
        input: object(
          {
            device: { ...id, description: "The computer's id, as its client gave itself one." },
            deviceName,
            agent: { enum: [...deviceAgents] },
            version: word,
            untested,
            folder,
            ...permissions,
            asks,
            models,
            choice,
          },
          ["device", "deviceName", "agent"],
        ),
        output: object({ device, key }),
      },
      (input, context) => devices.bind(input, context),
      { retainResult: false },
    ),

    define<DeviceUpdate>(
      {
        ...change,
        id: "copilot.device.update",
        idempotent: true,
        acts: [{ act: "edit", resource: "copilot.agent" }],
        description:
          "Changes a connected agent program of the caller's: its model, effort and speed, its names, whether it is their assistant's source, what it may do and when they are asked. What allows it more is changed on its own computer.",
        input: object(
          { id, key, deviceName, folder: { anyOf: [folder, { type: "null" }] }, ...permissions, asks, choice },
          ["id"],
        ),
        output: device,
      },
      (input, context) => devices.update(input, context),
    ),

    define<DeviceHold>(
      {
        ...change,
        id: "copilot.device.hold",
        effect: "external",
        openWorld: true,
        idempotent: false,
        acts: [{ act: "run_once", resource: "copilot.run", reaches: ["outside"] }],
        description:
          "Allows the command with the network and the sign-ins that an agent program on the caller's computer waits to run, and the very same command again in this conversation. Any other command is still asked for.",
        input: object({
          run: { ...id, description: "The run that waits." },
          ask: { ...id, description: "Its question, by the id of its request." },
        }),
        output: object({ run: id }),
      },
      async ({ run, ask }, context) => {
        const { ask: asked, session } = await runs.read(run, context);
        if (asked?.id !== ask || asked.capability !== DEVICE_ACT)
          throw new WorkspaceError("conflict", (await copilotMessages(context))("copilot.device.refused.hold"));
        await devices.hold({ session, call: asked.call }, context);
        await runs.answer(run, ask, true, context);
        return { run };
      },
    ),

    define(
      {
        version: 1,
        module: "copilot",
        execution: "inline",
        openWorld: false,
        id: "copilot.device.versions",
        kind: "query",
        effect: "none",
        idempotent: true,
        administrative: true,
        audited: true,
        requires: { scopes: ["read"] },
        channels: ["http", "cli"],
        leftOut: administrationLeftOut,
        acts: [{ act: "read", resource: "copilot.agent" }],
        description:
          "Lists for the organization's administrators which versions of the agent programs people have connected on their computers, on how many, and which of them their client was not tested with. Names nobody. The setting copilot.devices.rule allows a version for everybody or stops it.",
        input: object({}),
        output: object({
          versions: {
            type: "array",
            items: object(
              {
                agent: { enum: [...deviceAgents] },
                version: word,
                computers: { type: "integer", minimum: 1 },
                untested,
              },
              ["agent", "version", "computers"],
            ),
          },
        }),
      },
      (_input, context) => devices.versions(context),
    ),

    define<{ id: string }>(
      {
        ...change,
        id: "copilot.device.remove",
        idempotent: true,
        acts: [{ act: "edit", resource: "copilot.agent" }],
        description:
          "Removes the connection to an agent program of the caller's and stops what it does for them. The program itself stays on the computer.",
        input: object({ id }),
        output: object({ id }),
      },
      (input, context) => devices.remove(input.id, context),
    ),

    define<DeviceStart>(
      {
        ...change,
        id: "copilot.device.start",
        effect: "external",
        openWorld: true,
        idempotent: false,
        acts: [{ act: "run_once", resource: "copilot.run", reaches: ["outside"] }],
        description:
          "Asks the caller's assistant something and has a connected agent program on their computer answer it, within what the organization lets it see and do. Answers the run at once, which copilot.run.read and the run's events follow.",
        input: object(
          {
            prompt: { type: "string", minLength: 1, maxLength: DEVICE_LIMITS.prompt },
            session: {
              type: "string",
              minLength: 8,
              maxLength: 100,
              description: "The conversation to continue, or the id of a new one.",
            },
            device: { ...id, description: "The connection's id." },
            key,
            choice,
            context: contextEnvelopeSchema,
            attachments: {
              type: "array",
              maxItems: MAX_ATTACHMENTS,
              uniqueItems: true,
              items: id,
              description: "Drive files of this turn, by id.",
            },
            skills: { type: "array", maxItems: 5, uniqueItems: true, items: id },
            timeZone: { type: "string", minLength: 1, maxLength: 64 },
            firstDayOfWeek: { type: "integer", minimum: 1, maximum: 7 },
            businessCalendar: object({ id, version: { type: "integer", minimum: 1 } }, ["id"]),
            language: { type: "string", minLength: 2, maxLength: 64 },
          },
          ["prompt", "device"],
        ),
        output: {
          type: "object",
          required: ["id", "session", "state"],
          properties: { id, session: { type: "string" }, state: { type: "string" } },
          description: "The run, as copilot.run.read answers it.",
        },
      },
      async (input, context) => {
        const turn = await devices.turn(input, context);
        const { device: _device, key: _key, choice: _choice, context: open, skills, ...asked } = input;
        // Where only what is typed may leave, what is open does not come along.
        return runs.start(
          { ...asked, ...(turn.reach !== "text" && { ...(open && { context: open }), ...(skills && { skills }) }) },
          context,
          undefined,
          undefined,
          undefined,
          turn,
        );
      },
      { retainResult: false },
    ),

    define<DeviceAsk>(
      {
        ...assisting,
        id: DEVICE_ASK,
        kind: "command",
        effect: "external",
        openWorld: true,
        idempotent: false,
        requires: { scopes: ["write"] },
        acts: [{ act: "run_once", resource: "copilot.run", reaches: ["outside"] }],
        description:
          "Hands a piece of work to an agent program on the person's own computer, such as Codex or Claude Code, that they allowed to take it: work on code or files there. Waits some minutes for the answer; when the work goes on, answers its task.",
        input: object(
          {
            prompt: {
              type: "string",
              minLength: 1,
              maxLength: DEVICE_LIMITS.prompt,
              description:
                "The whole work in words, with all it needs to know. It sees nothing of this conversation or the workspace.",
            },
            device: { ...id, description: "Which program, when several are ready. Left out: the first." },
          },
          ["prompt"],
        ),
        output: answer,
      },
      (input, context, signal) => devices.handOver(input, context, signal),
      { availability: conversation, retainResult: false },
    ),

    define<{ task: string }>(
      {
        ...assisting,
        id: DEVICE_ANSWER,
        kind: "query",
        effect: "none",
        openWorld: false,
        idempotent: true,
        requires: { scopes: ["read"] },
        acts: [{ act: "read", resource: "copilot.run" }],
        description: "Reads how work went that the assistant handed to an agent program on the person's computer.",
        input: object({ task: id }),
        output: answer,
      },
      (input, context) => devices.answerOf(input.task, context),
      { availability: conversation },
    ),

    define<{ task: string }>(
      {
        ...assisting,
        id: DEVICE_STOP,
        kind: "command",
        effect: "write",
        openWorld: false,
        idempotent: true,
        requires: { scopes: ["write"] },
        acts: [{ act: "run_once", resource: "copilot.run" }],
        description:
          "Stops work that the assistant handed to an agent program on the person's computer, when the person wants it to end. What it did so far stays.",
        input: object({ task: id }),
        output: answer,
      },
      (input, context) => devices.stopTask(input.task, context),
      { availability: conversation },
    ),

    // Never called to do something here: the program does it on its computer once this was allowed.
    define(
      {
        ...assisting,
        id: DEVICE_ACT,
        kind: "command",
        effect: "external",
        openWorld: true,
        idempotent: false,
        requires: { scopes: ["write"] },
        leftOut: {
          http: "Asked for by a program at work, never by a person.",
          cli: "Asked for by a program at work, never by a person.",
          automation: "Asked for by a program at work, never by a flow.",
        },
        acts: [{ act: "run_once", resource: "copilot.run", reaches: ["outside"] }],
        description:
          "Asks the person whether an agent program that works for them may run a command or change a file on their computer.",
        input: object(
          {
            device: id,
            name: word,
            deviceName,
            kind: { enum: [...deviceActs] },
            title: { type: "string", minLength: 1, maxLength: DEVICE_LIMITS.title },
            detail: { type: "string", maxLength: DEVICE_LIMITS.detail },
            outside: { type: "boolean", enum: [true], description: "The command runs outside the program's sandbox." },
            holds: {
              type: "boolean",
              enum: [true],
              description:
                "The person may allow this very command for the rest of the conversation, with copilot.device.hold.",
            },
          },
          ["device", "name", "deviceName", "kind", "title"],
        ),
        output: object({ allowed: { type: "boolean" } }),
      },
      () => ({ allowed: true }),
      {
        availability: (context) =>
          devices.asks(context)
            ? { state: "ready" }
            : { state: "not_enabled", reason: "Only a program at work asks for this." },
      },
    ),
  ];
}

/** What a message must have to be followed: the schema below bounds its fields, and which it needs goes by its type. */
function sound(message: DeviceSaid): boolean {
  const has = (...fields: string[]) =>
    fields.every((field) => (message as unknown as Record<string, unknown>)[field] !== undefined);
  switch (message.type) {
    case "text":
      return has("message", "delta");
    case "said":
      return has("message", "text");
    case "call":
      return has("id", "tool");
    case "step":
    case "ask":
      return has("id", "kind", "title");
    case "done":
      return has("state");
  }
}

export function registerDeviceRoutes(
  { app, allow }: Pick<ServerContext, "allow"> & { app: FastifyInstance },
  devices: Devices,
) {
  const guard = { preHandler: allow("write") };
  app.post<{ Body: DeviceSeen }>(
    DEVICE_SEEN_ROUTE,
    {
      ...guard,
      schema: {
        summary: "Says that an agent program's computer is there",
        tags: ["copilot"],
        body: object(
          {
            id,
            key,
            version: word,
            untested: { type: "boolean" },
            models,
            problem: { anyOf: [{ enum: [...deviceProblems] }, { type: "null" }] },
            leaving: { type: "boolean", enum: [true] },
          },
          ["id", "key"],
        ),
      },
    },
    (request) => devices.seen(request.body, contextFor(request.principal!, "http", request.id)),
  );

  app.post<{ Body: DeviceWorkAsk }>(
    DEVICE_WORK_ROUTE,
    {
      ...guard,
      bodyLimit: 4 * 1024 * 1024,
      schema: {
        summary: "Takes a turn for an agent program and exchanges what it does",
        tags: ["copilot"],
        body: object(
          {
            id,
            key,
            task: id,
            attempt: id,
            after: { type: "integer", minimum: 0 },
            wait: { type: "integer", minimum: 0, maximum: DEVICE_WAIT_SECONDS },
            said: {
              type: "array",
              maxItems: DEVICE_LIMITS.said,
              items: object({
                seq: { type: "integer", minimum: 1 },
                message: object(
                  {
                    type: { enum: ["text", "said", "call", "step", "ask", "done"] },
                    message: id,
                    delta: { type: "string", maxLength: DEVICE_LIMITS.delta },
                    text: { type: "string", maxLength: DEVICE_LIMITS.text },
                    id,
                    tool: word,
                    input: {},
                    outside: { type: "boolean", enum: [true] },
                    kind: { enum: [...deviceActs] },
                    title: { type: "string", minLength: 1, maxLength: DEVICE_LIMITS.title },
                    ended: { enum: ["done", "failed"] },
                    detail: { type: "string", maxLength: DEVICE_LIMITS.detail },
                    state: { enum: ["done", "failed", "cancelled"] },
                    answer: { type: "string", maxLength: DEVICE_LIMITS.text },
                    error: { type: "string", maxLength: DEVICE_LIMITS.detail },
                  },
                  ["type"],
                ),
              }),
            },
          },
          ["id", "key", "task"],
        ),
      },
    },
    async (request, reply) => {
      if (request.body.said?.some((entry) => !sound(entry.message)))
        throw new WorkspaceError("invalid_input", "A message lacks what its type needs.");
      const gone = new AbortController();
      reply.raw.on("close", () => gone.abort());
      return devices.exchange(request.body, contextFor(request.principal!, "http", request.id), gone.signal);
    },
  );
}
