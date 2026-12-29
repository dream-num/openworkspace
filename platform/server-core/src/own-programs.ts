import type { ExecutionContext } from "@open-workspace/core/context";
import type { ProgramWorkPlace } from "@open-workspace/core/program-work";
import { token } from "./module.ts";

/** An agent program that a person connected on their own computer and lets their assistant hand work to (decision 0152). */
export interface OwnProgram {
  id: string;
  name: string;
  deviceName: string;
}

export interface OwnProgramWork extends ProgramWorkPlace {
  person: string;
  state: "done" | "failed" | "cancelled";
  answer: string;
}

/**
 * For an app in which people address their own assistant. The caller has checked that the words are the person's own.
 * What they allowed their programs, the administrator's rule and every question before a command or a change hold as
 * they do in the conversation with the assistant.
 */
export interface OwnPrograms {
  /** The program that the words name, or the one that worked in the same thread before. Nothing when it is not about one. */
  named(context: ExecutionContext, words: string, from: ProgramWorkPlace): Promise<OwnProgram | undefined>;
  /**
   * Gives it the work and answers at once. `material` is what stands around the words there, passed on as data. A
   * reason why it could not begin is kept with the work, for its person. Says whether it began.
   */
  start(
    context: ExecutionContext,
    program: OwnProgram,
    input: { prompt: string; material?: string; from: ProgramWorkPlace },
  ): Promise<boolean>;
  /** The work a run was, once it ended. The run ends with the event `copilot.run.ended`. */
  ended(workspace: string, run: string): Promise<OwnProgramWork | undefined>;
}
export const OWN_PROGRAMS = token<OwnPrograms>(
  "copilot.own-programs",
  "work by agent programs on people's own computers, asked for in another app",
  "on-use",
);
