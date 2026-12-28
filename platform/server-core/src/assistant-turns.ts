import type { ExecutionContext } from "@open-workspace/core/context";
import type { ProgramWorkPlace } from "@open-workspace/core/program-work";
import { token } from "./module.ts";

/** What an app tells of a turn while it works on it. */
export interface AssistantTurn {
  /** Ends when the person stops the turn, or when the app's own work is cancelled. */
  signal: AbortSignal;
  /** A thing it did, named by the capability that people know it by. */
  did(capability: string): void;
  /** The answer as it is written. Only words that the person may read as they stand. */
  wrote(delta: string): void;
}

/**
 * For an app in which people address their own assistant and which prepares the answer itself, as Chat does for a
 * mention (decision 0153). The work is a turn of that person's assistant: they see it where they asked and in the
 * assistant's history, and stop it there. The caller has checked that the words are the person's own.
 */
export interface AssistantTurns {
  /**
   * Answers with what the work gave, or with nothing where the person stopped it. `failed` is why there is no answer,
   * in the person's language, and `failure` what they read where the work throws, which is thrown on to the caller.
   */
  take<T>(
    context: ExecutionContext,
    input: { prompt: string; from: ProgramWorkPlace; failure: string; signal?: AbortSignal },
    work: (turn: AssistantTurn) => Promise<{ answer: string; value: T } | { failed: string; value: T }>,
  ): Promise<{ value: T } | undefined>;
}
export const ASSISTANT_TURNS = token<AssistantTurns>(
  "copilot.assistant-turns",
  "work that another app does as a turn of a person's own assistant",
  "on-use",
);
