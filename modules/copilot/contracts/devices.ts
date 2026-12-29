import type { ContextEnvelope } from "@open-workspace/core/surface";
import type { TimeAsk } from "./time.ts";

/*
 * An agent program on a person's own computer, as Codex or Claude Code, that answers for their assistant (decision
 * 0152). The program runs there, with its own sign-in and its own bill. The workspace keeps who may use one, which
 * programs a person connected, what they allowed, and the turns that go to it. It never keeps a path, a credential or
 * the arguments of a process.
 *
 * - An administrator opens it for everyone, groups or departments (`DEVICE_RULE`). It is off by default.
 * - The person connects a program in the desktop client's settings (`copilot.device.bind`) and may make it the source
 *   of their assistant (`copilot.device.update` with `main`).
 * - A turn starts with `copilot.device.start`. It is a run like any other: the same conversation, events, steps and
 *   questions. The client on that computer claims it (`DEVICE_WORK_ROUTE`), runs the program, and passes on what it
 *   says and asks. The workspace's own tools run on the server under the run's checks, so the program holds no
 *   credential of the workspace.
 * - The assistant on the organization's model can hand a task over with `copilot.device.ask`, asked first by the
 *   person's rules.
 * - The programs change often, and nobody waits for a new client: the models are the program's own list, which its
 *   computer reports, and which versions may do more than read is the administrator's to change for everybody at once
 *   (`DeviceVersionRule`).
 */

/**
 * The programs the client can talk to. How each is found and started is built into the client (`Kind` of `ows-harness`,
 * in the same order), so that nobody fills in a command. A person is offered the ones that are on their computer.
 */
export const deviceAgents = [
  "codex",
  "claude",
  "antigravity",
  "gemini",
  "copilot",
  "cursor",
  "opencode",
  "qwen",
  "kimi",
  "codebuddy",
  "grok",
  "goose",
  "droid",
  "kiro",
  "kilo",
  "deepseek",
] as const;
export type DeviceAgent = (typeof deviceAgents)[number];
export const deviceAgentNames: Record<DeviceAgent, string> = {
  codex: "Codex",
  claude: "Claude Code",
  antigravity: "Antigravity",
  gemini: "Gemini CLI",
  copilot: "GitHub Copilot",
  cursor: "Cursor",
  opencode: "OpenCode",
  qwen: "Qwen Code",
  kimi: "Kimi Code",
  codebuddy: "CodeBuddy",
  grok: "Grok",
  goose: "goose",
  droid: "Droid",
  kiro: "Kiro",
  kilo: "Kilo Code",
  deepseek: "DeepSeek Harness",
};
/** The ones that can be held to reading or to one folder. Any other runs as in its person's own terminal, or not at all. */
export const heldAgents: readonly DeviceAgent[] = ["codex", "claude", "antigravity"];
/** The ones that have a key of the person's account instead of a sign-in. Their problem `signed_out` is a key that is missing or no longer valid. */
export const keyedAgents: readonly DeviceAgent[] = ["deepseek"];

/** The setting that opens it, for the organization. An empty list is off. */
export const DEVICE_RULE = "copilot.devices.rule";
/** What of the workspace a turn may carry: only what is typed, what the person may read, or reads and changes as with the organization's model. */
export const deviceReaches = ["text", "read", "full"] as const;
export type DeviceReach = (typeof deviceReaches)[number];

/**
 * When the person is asked by a program that is held to its folder. `outside`: before anything beyond the folder. What
 * stays in it runs without a question. `always`: before each change and each command. A program that runs as in its
 * person's own terminal asks by its own settings, and not by this.
 */
export const deviceAsks = ["outside", "always"] as const;
export type DeviceAsks = (typeof deviceAsks)[number];

/**
 * What an administrator said about versions of a program. A client knows with which ones it can hold a program to its
 * folder, and holds any other to reading, or does not use it where it cannot hold it to that. `allow` lets such a
 * version do what a tested one may, once the client's own look at it passes. Otherwise it is stopped, whether it was
 * tested or not. What runs as in its person's own terminal is not held, so it runs in every version that is not stopped.
 */
export interface DeviceVersionRule {
  agent: DeviceAgent;
  /** One version, or the beginning of several: `2.2` is every 2.2.x as well. The longest that fits decides. */
  version: string;
  allow: boolean;
}
/** What was said about this version: allowed, stopped, or nothing. */
export function ruledVersion(
  rules: readonly DeviceVersionRule[],
  agent: DeviceAgent,
  version: string | undefined,
): boolean | undefined {
  const fits = rules.filter(
    (rule) =>
      rule.agent === agent &&
      version !== undefined &&
      (version === rule.version ||
        (version.startsWith(rule.version) && /^[.+-]/.test(version.slice(rule.version.length)))),
  );
  return fits.sort(
    (left, right) => right.version.length - left.version.length || Number(left.allow) - Number(right.allow),
  )[0]?.allow;
}

/** The rule as Admin draws it. The setting keeps it as one list, so that it changes at once and with one version. */
export interface DeviceRule {
  reach: DeviceReach;
  everyone: boolean;
  groups: string[];
  departments: string[];
  /** Every program that the client can talk to, now and later. Otherwise the ones in `agents`. */
  everyAgent: boolean;
  agents: DeviceAgent[];
  changes: boolean;
  /** As in the person's own terminal. Includes `changes`. */
  outside: boolean;
  remote: boolean;
  /**
   * `always` is for everybody: each command and each change is asked for, so every program is held in its sandbox and
   * none runs by its own settings. Otherwise each person chooses.
   */
  asks: DeviceAsks;
  versions: DeviceVersionRule[];
}

/** The rule in a list, or nothing when it is off or says nothing that can be followed. */
export function readDeviceRule(list: readonly string[]): DeviceRule | undefined {
  const after = (prefix: string) => [
    ...new Set(
      list
        .filter((entry) => entry.startsWith(prefix) && entry.length > prefix.length)
        .map((entry) => entry.slice(prefix.length)),
    ),
  ];
  const reach = deviceReaches.find((entry) => list.includes(entry));
  const everyAgent = list.includes("agent:all");
  const agents = everyAgent ? [] : deviceAgents.filter((entry) => list.includes("agent:" + entry));
  const everyone = list.includes("everyone");
  const groups = everyone ? [] : after("group:");
  const departments = everyone ? [] : after("department:");
  if (!reach || (!everyAgent && !agents.length) || (!everyone && !groups.length && !departments.length)) return;
  const outside = list.includes("outside");
  return {
    reach,
    everyone,
    groups,
    departments,
    everyAgent,
    agents,
    changes: outside || list.includes("changes"),
    outside,
    remote: list.includes("remote"),
    asks: list.includes("always") ? "always" : "outside",
    versions: list.flatMap((entry) => readVersion(entry) ?? []),
  };
}
/** `allowed:claude:2.2` or `stopped:codex:0.173.1`. */
function readVersion(entry: string): DeviceVersionRule | undefined {
  const [, word, agent, version] = /^(allowed|stopped):([a-z]+):(\d[\w.+-]{0,39})$/.exec(entry) ?? [];
  const known = deviceAgents.find((id) => id === agent);
  return known && { agent: known, version, allow: word === "allowed" };
}

export const writeDeviceRule = (rule: DeviceRule): string[] => [
  rule.reach,
  ...(rule.everyone
    ? ["everyone"]
    : [...rule.groups.map((id) => "group:" + id), ...rule.departments.map((id) => "department:" + id)]),
  ...(rule.everyAgent ? ["agent:all"] : rule.agents.map((id) => "agent:" + id)),
  ...(rule.changes ? ["changes"] : []),
  ...(rule.outside ? ["outside"] : []),
  ...(rule.remote ? ["remote"] : []),
  ...(rule.asks === "always" ? ["always"] : []),
  ...rule.versions.map(({ agent, version, allow }) => `${allow ? "allowed" : "stopped"}:${agent}:${version}`),
];

/** Whether programs may run as in their person's own terminal: allowed, and not asked for each step by the organization. */
export const allowsTerminal = ({ outside, asks }: Pick<DeviceRule, "outside" | "asks">): boolean =>
  outside && asks !== "always";
/** The programs a rule allows. One that cannot be held is among them only where programs may run as in the terminal. */
export const agentsOf = (rule: DeviceRule): DeviceAgent[] =>
  deviceAgents.filter(
    (id) => (rule.everyAgent || rule.agents.includes(id)) && (allowsTerminal(rule) || heldAgents.includes(id)),
  );

/** What the administrator's rule allows this person. Absent when it is off for them. */
export interface DeviceAllowance {
  agents: DeviceAgent[];
  reach: DeviceReach;
  /** Whether a program may change files in the folder its person chose. Otherwise it only reads. */
  changes: boolean;
  /**
   * Whether a program may run as in its person's own terminal: with its own settings, sign-ins, MCP servers and skills,
   * and with the network and what the computer is signed in to. What it asks for is by its own settings. Where `asks` is
   * `always` it is held in its sandbox instead and asks before each command that leaves it, as `git push`.
   */
  outside: boolean;
  /** Whether a person may let turns start from the web, a phone or another computer. */
  remote: boolean;
  /** `always` holds whatever the person chose. */
  asks: DeviceAsks;
  /** For the client that starts the program: which versions it may use beyond the ones it was tested with, and which not at all. */
  versions: DeviceVersionRule[];
}

/** A model as the program itself names it. */
export interface DeviceModel {
  id: string;
  name: string;
  /** How hard it may think, weakest first, and what the program takes when nothing is chosen. */
  efforts?: string[];
  effort?: string;
  /** Other speeds the program offers, as its own ids and names. */
  speeds?: { id: string; name: string }[];
  /** The one the program takes when nothing is chosen. */
  preset?: true;
}

/** What a person chose of a program. What is left out is the program's own default. */
export interface DeviceChoice {
  model?: string;
  effort?: string;
  speed?: string;
}

/** Why a connected program cannot take a turn now, as its computer said it. */
export const deviceProblems = ["signed_out", "missing", "failed"] as const;
export type DeviceProblem = (typeof deviceProblems)[number];

/** A connected program, as every client of its person shows it. */
export interface DeviceView {
  id: string;
  /** The computer, by the id its client gave itself, and the name its person gave it. */
  device: string;
  deviceName: string;
  agent: DeviceAgent;
  /** What to call it. */
  name: string;
  version?: string;
  /** The name of the folder it works in, never its path. */
  folder?: string;
  /** What the person allows it, already within the administrator's rule. */
  changes: boolean;
  outside: boolean;
  remote: boolean;
  handover: boolean;
  asks: DeviceAsks;
  /** It runs as in its person's own terminal, by its own settings. `asks` says nothing then. */
  terminal?: true;
  /** The source of the person's assistant. */
  main: boolean;
  models: DeviceModel[];
  choice: DeviceChoice;
  online: boolean;
  problem?: DeviceProblem;
  /** Refused by the administrator's rule as it is now. The connection stays, and works again when the rule allows it. */
  refused?: true;
  /** The administrator stopped this version. It works again with another one. */
  stopped?: true;
  /** It is held to its folder, its client was not tested with this version and nobody allowed it: it only reads at the most. */
  untested?: true;
  seenAt?: number;
  createdAt: number;
}

/** `copilot.device.list`. */
export interface DeviceList {
  allowed?: DeviceAllowance;
  devices: DeviceView[];
}

/** `copilot.device.bind`, from the client on that computer, after the person chose the program and it answered a test. */
export interface DeviceBind {
  device: string;
  deviceName: string;
  agent: DeviceAgent;
  version?: string;
  folder?: string;
  changes?: boolean;
  outside?: boolean;
  remote?: boolean;
  handover?: boolean;
  /** `always` when left out. */
  asks?: DeviceAsks;
  main?: boolean;
  untested?: true;
  models?: DeviceModel[];
  choice?: DeviceChoice;
}
/** The key proves later that a call comes from that computer. It is answered once and kept there, and the server keeps its digest. */
export interface DeviceBound {
  device: DeviceView;
  key: string;
}

/**
 * `copilot.device.update`. Every client may choose, rename, make it the source and take a permission back. What allows
 * more, `changes`, `outside`, `remote`, `handover` and `asks` with `outside`, needs the key of that computer.
 */
export interface DeviceUpdate {
  id: string;
  key?: string;
  deviceName?: string;
  folder?: string | null;
  changes?: boolean;
  outside?: boolean;
  remote?: boolean;
  handover?: boolean;
  asks?: DeviceAsks;
  main?: boolean;
  choice?: DeviceChoice;
}

/**
 * `copilot.device.hold`: the person's yes to a command outside the sandbox that a run waits for, and to the very same
 * command again for as long as the conversation goes on. `ask` is the question's request.
 */
export interface DeviceHold {
  run: string;
  ask: string;
}

/** `copilot.device.versions`, for administrators: the versions people's computers have, without whose they are. */
export interface DeviceVersion {
  agent: DeviceAgent;
  version: string;
  computers: number;
  /** At least one of their clients does not know how to hold it to a folder. */
  untested?: true;
}
export interface DeviceVersions {
  versions: DeviceVersion[];
}

/** `copilot.device.start`: a turn of the person's assistant that a connected program answers. */
export interface DeviceStart extends TimeAsk {
  prompt: string;
  session?: string;
  /** The connection's id. */
  device: string;
  /** Given by the client on that very computer. Without it the turn comes from elsewhere, and `remote` has to allow that. */
  key?: string;
  /** For this turn alone. Otherwise what the person chose for the connection. */
  choice?: DeviceChoice;
  context?: ContextEnvelope;
  attachments?: string[];
  skills?: string[];
  language?: string;
}

/** The person's assistant hands a piece of work to a connected program, and reads later how it went. */
export const DEVICE_ASK = "copilot.device.ask";
export const DEVICE_ANSWER = "copilot.device.answer";
/** Ends work that was handed over, also when the conversation it came from is over. */
export const DEVICE_STOP = "copilot.device.stop";
export interface DeviceAsk {
  prompt: string;
  device?: string;
}
/** `running` when the work goes on: `copilot.device.answer` reads it later by `task`. */
export interface DeviceAnswer {
  task: string;
  state: "running" | "done" | "failed" | "cancelled";
  answer?: string;
  error?: string;
}

/**
 * A permission a program asks for on its own computer: a command it wants to run or a file it wants to change. It is
 * asked and answered as this capability, under the person's rules, wherever its person is. The program asks for each,
 * and the server says yes by itself to what `asks` leaves out, or what the person allowed for the conversation.
 */
export const DEVICE_ACT = "copilot.device.act";
export const deviceActs = ["command", "edit", "read", "fetch", "other"] as const;
export type DeviceActKind = (typeof deviceActs)[number];
/** The kind of the question whether the assistant may hand a piece of work over. A program never asks it. */
export const DEVICE_HAND = "hand";

/** To the person who connected it, and nobody else: a turn waits for this computer, or a connection changed. */
export const deviceAsked = "copilot.device.asked";
export const deviceChanged = "copilot.device.changed";

/*
 * What the client on the computer itself exchanges. Routes and not capabilities: no person or program calls them, they
 * are frequent, and an audit record of each would hide what matters. The run they belong to is recorded.
 */

/** POST: that the computer is there. Answers what waits for it. */
export const DEVICE_SEEN_ROUTE = "/api/copilot/devices/seen";
/** POST: claims a turn, passes on what the program did, and waits for what the server has for it. */
export const DEVICE_WORK_ROUTE = "/api/copilot/devices/work";

/** A computer that was not heard of for this long is offline. */
export const DEVICE_SEEN_SECONDS = 60;
export const DEVICE_LOST_SECONDS = 150;
/** The most the work route waits for something new, in seconds. */
export const DEVICE_WAIT_SECONDS = 25;

export interface DeviceSeen {
  id: string;
  key: string;
  version?: string;
  /** Said with the version. */
  untested?: boolean;
  models?: DeviceModel[];
  /** Null clears it. */
  problem?: DeviceProblem | null;
  /** The client is closing: offline from now on. */
  leaving?: true;
}
export interface DeviceSeenAnswer {
  /** Ids of the turns that wait for it. */
  tasks: string[];
  refused?: true;
  /** The program runs as in its person's own terminal, so nothing has to be tried of what holds it. */
  terminal?: true;
  /** What the administrator says about versions now. The client looks at its program again when that changed. */
  versions?: DeviceVersionRule[];
}

/** What a program is given for one turn. Answered to the call that claims it. */
export interface DeviceWork {
  task: string;
  /** Names this claim. A client that was replaced by another, or came back too late, is refused with it. */
  attempt: string;
  purpose: "conversation" | "handover";
  /** The run, and the conversation it is a turn of. */
  run?: string;
  session?: string;
  /**
   * The run before this one in the conversation, when this connection answered it. A program that keeps threads
   * continues the one of that run. Without it, or without such a thread, it begins a new one with `history`.
   */
  previous?: string;
  instructions: string;
  /**
   * What was written around the prompt, as JSON, to understand it by. It is no request, so the program is given it apart
   * from `instructions` and marked as what it is.
   */
  material?: string;
  /** The turns before this one that the program may have, oldest first. */
  history: { prompt: string; answer: string }[];
  prompt: string;
  images?: { data: string; mimeType: string }[];
  /** The workspace's tools for this turn. The client offers them to the program over MCP and sends each call as `call`. */
  tools: { name: string; description: string; input: Record<string, unknown>; readOnly: boolean }[];
  choice: DeviceChoice;
  /** Whether it may change files at all. Each change is still asked with `ask`: the server knows whether the person has to be. */
  changes: boolean;
  /** Whether it may ask to run a command outside its sandbox. Each is asked with `outside` in its `ask`. */
  outside: boolean;
  /**
   * It runs as in its person's own terminal, whatever `changes` and `outside` say. What it asks for by its own settings
   * comes as `ask`, and a command always with `outside`, since no sandbox of the client's holds it.
   */
  terminal?: true;
}

/** From the computer to the server, in the order it happened. Every `id` is the client's own and names one thing. */
export type DeviceSaid =
  /** A piece of the answer, and the whole message once it is complete. */
  | { type: "text"; message: string; delta: string }
  | { type: "said"; message: string; text: string }
  /** The program calls a tool of the workspace. Answered with `result`. */
  | { type: "call"; id: string; tool: string; input: unknown }
  /**
   * What the program does on the computer by itself, shown as a step. The second time with how it ended. A step that
   * was asked about keeps the id of its `ask`: it is one step, which ends here.
   */
  | { type: "step"; id: string; kind: DeviceActKind; title: string; ended?: "done" | "failed"; detail?: string }
  /** The program asks for a permission. Answered with `answer`. `outside` is only for a command. */
  | { type: "ask"; id: string; kind: DeviceActKind; title: string; detail?: string; outside?: true }
  | { type: "done"; state: "done" | "failed" | "cancelled"; answer?: string; error?: string };

/** From the server to the computer. */
export type DeviceTold =
  | { type: "result"; id: string; text: string; isError: boolean }
  | { type: "answer"; id: string; allow: boolean }
  /** What the person added while it works. A program that cannot take it says so in its next words. */
  | { type: "steer"; text: string };

export interface DeviceWorkAsk {
  /** The connection and its key. */
  id: string;
  key: string;
  task: string;
  /** Left out to claim the turn. */
  attempt?: string;
  /** The number of the last message of the server it took. */
  after?: number;
  /** Its own messages, numbered from 1 by the client. One that came before is not taken twice. */
  said?: { seq: number; message: DeviceSaid }[];
  /** How many seconds to wait when there is nothing to tell yet. */
  wait?: number;
}
export interface DeviceWorkAnswer {
  /** Only for the call that claimed it. */
  work?: DeviceWork;
  told: { seq: number; message: DeviceTold }[];
  /** The turn ended, was stopped by its person, or belongs to another claim. The client stops the program. */
  over?: true;
}

export const DEVICE_LIMITS = {
  /** Messages in one exchange, and characters of a delta, a whole message, a title, a detail and a prompt. */
  said: 100,
  delta: 16_000,
  text: 100_000,
  title: 300,
  detail: 4_000,
  prompt: 8_000,
  /** Connections of one person, and models one reports. */
  devices: 20,
  models: 60,
  /** Commands of one connection that a person allowed for a conversation. The oldest goes first. */
  held: 50,
} as const;
