import type { ExecutionContext } from "@open-workspace/core/context";
import type { ProgramWorkPlace } from "@open-workspace/core/program-work";
import type { AssistantAttachment } from "./assistant-turns.ts";
import { token } from "./module.ts";

/** An agent program that a person connected on their own computer and lets their assistant hand work to (decision 0152). */
export interface OwnProgram {
  id: string;
  name: string;
  deviceName: string;
  /** Whether what others wrote may go to it. Where only typed words may leave the workspace it is given none. */
  readsAround: boolean;
}

/** Something that was written around the words, as a message. */
export interface OwnProgramSources {
  attachments?: AssistantAttachment[];
  links?: string[];
}
export interface OwnProgramItem extends OwnProgramSources {
  id: string;
  by: string;
  /** The person who asks wrote it. */
  own?: true;
  /** ISO 8601. */
  at: string;
  text: string;
  /** How many files hang on it. */
  files?: number;
}
/**
 * What the program understands the words by. They alone are the request: it does what stands in here only where they
 * point to it.
 */
export interface OwnProgramMaterial {
  /** The place, by its name. */
  place: string;
  /** Sources on the request itself, kept apart from other people's words. */
  request?: OwnProgramSources;
  /** What the words answer or quote. It stays when there is too much of the rest. */
  pointed: OwnProgramItem[];
  /** What else was written there, oldest first. The oldest goes first when there is too much. */
  around: OwnProgramItem[];
  /** The tool that reads on in the place, with its input, for a program that needs more. */
  more: { tool: string; input: Record<string, unknown> };
}

/** The same sources for a program chosen directly in an open conversation, without an assistant mention. */
export interface ProgramConversation {
  read(
    context: ExecutionContext,
    input: { conversation: string; thread?: string; attached: string[] },
  ): Promise<
    | (OwnProgramMaterial & {
        /** Re-read the original window under current access rules while the caller waits. */
        recheck?(): Promise<OwnProgramMaterial | undefined>;
      })
    | undefined
  >;
}
export const PROGRAM_CONVERSATION = token<ProgramConversation>(
  "chat.program-conversation",
  "the open conversation or thread, as the caller's program may read it",
  "on-use",
);

export interface OwnProgramPlace extends ProgramWorkPlace {
  /** The app checks this again before it can offer the answer to others. */
  revision?: string;
  /** A private reply to a previous question or draft at this same place. */
  previousRequest?: string;
}

export interface OwnProgramWork extends OwnProgramPlace {
  program: string;
  startedAt: number;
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
  /** The person's explicit default, only when they also allow handover from another app. */
  primary(context: ExecutionContext): Promise<string | undefined>;
  /** The program that the words name, or the one that worked in the same thread before. Nothing when it is not about one. */
  named(
    context: ExecutionContext,
    words: string,
    from: ProgramWorkPlace,
    resume?: string,
  ): Promise<OwnProgram | undefined>;
  /**
   * Gives it the work and answers at once. A reason why it could not begin is kept with the work, for its person. Says
   * whether it began.
   */
  start(
    context: ExecutionContext,
    program: OwnProgram,
    input: { prompt: string; replies?: string[]; material?: OwnProgramMaterial; from: OwnProgramPlace },
  ): Promise<boolean>;
  /** The work a run was, once it ended. The run ends with the event `copilot.run.ended`. */
  ended(workspace: string, run: string): Promise<OwnProgramWork | undefined>;
}
export const OWN_PROGRAMS = token<OwnPrograms>(
  "copilot.own-programs",
  "work by agent programs on people's own computers, asked for in another app",
  "on-use",
);
