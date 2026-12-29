/*
 * Work that a person's agent program, as Codex on their own computer, does because they asked their assistant for it
 * in another app (decision 0152). In Chat, `@` their own assistant with "let Codex …" begins one. It is a run of their
 * assistant, private to them. The app shows a small window of it where it was asked, and to nobody else. What the app
 * itself prepares for a mention, with the organization's model, is shown in the same way (decision 0153).
 */

/** Lists the caller's own, newest first, begun from one place. */
export const PROGRAM_WORK_LIST = "copilot.device.work.list";
/** How often a page asks again while one goes on, in milliseconds. */
export const PROGRAM_WORK_LOOK_MS = 2_000;

/** Where it was asked: the app, the place in it, as a conversation, and the thing there that asked, as a message. */
export interface ProgramWorkPlace {
  app: string;
  place: string;
  item: string;
  thread?: string;
}

/** What the program wants to do and its person has to allow, on the computer as `copilot.device.act` carries it. */
export interface ProgramWorkAsk {
  /** The request, for `workspace.request.decide`. */
  id: string;
  kind: string;
  title: string;
  detail?: string;
  /** The command runs outside the program's sandbox: with the network and the sign-ins of the computer. */
  outside?: true;
  /** The person may allow this very command for the rest of the conversation: `copilot.device.hold` with the run and `id`. */
  holds?: true;
  /**
   * What it would do in the workspace, and not on the computer: the capability, its effect, and the page of the request
   * with all it would be called with. `kind` is then `workspace`, `title` the question and `detail` what it would write.
   */
  capability?: string;
  effect?: string;
  link?: string;
}

export interface ProgramWorkStep {
  id: string;
  /** The capability of a step in the workspace, or `copilot.device.act` for one on the computer, whose `title` is the command or the file. */
  capability: string;
  title: string;
  outcome: string;
}

export interface ProgramWork extends Omit<ProgramWorkPlace, "app" | "place"> {
  /** The run, for `copilot.run.cancel`, and the conversation with the assistant that holds all of it. Absent when it could not begin. */
  run?: string;
  session?: string;
  /** The program, or the assistant itself where no program does it. */
  name: string;
  /** The computer of the program. */
  deviceName?: string;
  /** `waiting`: for its person's answer to `ask`. */
  state: "running" | "waiting" | "done" | "failed" | "cancelled";
  /**
   * What of the place it was given beside the words, as the ids of messages, oldest first. The app draws them itself, so
   * that one which is gone by now is not read here.
   */
  given?: string[];
  /** The last ones, oldest first, and how many there were. */
  steps: ProgramWorkStep[];
  stepCount: number;
  /** What the assistant has written so far, while it goes on. The end of a long one. */
  written?: string;
  ask?: ProgramWorkAsk;
  error?: string;
  startedAt: number;
  endedAt?: number;
}
