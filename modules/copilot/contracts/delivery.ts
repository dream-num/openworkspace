import type { ErrorCode } from "@open-workspace/core/errors";
import { DEVICE_ACT } from "./devices.ts";
import type { RunStep } from "./runs.ts";

/** A caller's independent checklist. A receipt proves a save, not the contents of a file. */
export interface ExpectedFile {
  kind: string;
  id?: string;
  name?: string;
  parentId?: string | null;
  minimumItems?: number;
}
export interface DeliveryFile extends ExpectedFile {
  id: string;
  itemCount?: number;
}

export function minimumItems(file: ExpectedFile) {
  return file.minimumItems ?? (file.kind === "board" || file.kind === "slide" ? 1 : 0);
}
export const taskOutcomes = [
  "running",
  "waiting",
  "cancelled",
  "partial",
  "failed",
  "unverified",
  "success",
  "recovered",
] as const;
export const recoveryActions = [
  "check_original_task",
  "correct_input",
  "reload",
  "wait",
  "review_access",
  "configure_action",
  "inspect",
] as const;
export interface StepIssue {
  code: ErrorCode;
  task?: string;
  circularTotal?: { row: number; column: number };
  fields?: string[];
  draftNeeds?: "action";
  retryAfter?: number;
}
export interface Delivery {
  taskOutcome: (typeof taskOutcomes)[number];
  recovery?: StepIssue & {
    nextAction: (typeof recoveryActions)[number];
    safeToReplay: false;
    writeState: "unknown" | "not_attempted" | "check_required";
    call: string;
  };
  /** Indices in expectedFiles which could not be matched to distinct current receipts. */
  missing?: number[];
  verified?: string[];
}
type Step = Pick<
  RunStep,
  "effect" | "outcome" | "call" | "issue" | "outputFile" | "outputWorktree" | "retried" | "corrects" | "capability"
>;

type CorrectionStep = {
  call?: string;
  capability: string;
  outcome: string;
  issue?: { code: string };
  corrects?: string;
};

/** Follow only explicit same-target links ending in a confirmed success. A failed retry
 * alone never clears a failure, and an unknown write or refusal breaks the chain. */
export function resolvedInputCorrections(steps: readonly CorrectionStep[]) {
  const resolved = new Set<string>();
  const pending = new Map<string, string>();
  for (let i = steps.length - 1; i >= 0; i--) {
    const step = steps[i];
    if (step.outcome !== "done") {
      if (
        !step.call ||
        pending.get(step.call) !== step.capability ||
        step.outcome !== "failed" ||
        step.issue?.code !== "invalid_input"
      )
        continue;
      resolved.add(step.call);
    }
    if (step.corrects) pending.set(step.corrects, step.capability);
  }
  return resolved;
}

function recovery(step: Step): Delivery["recovery"] {
  const issue = step.issue ?? {
    code: step.outcome === "conflict" ? "conflict" : step.outcome === "failed" ? "internal" : "forbidden",
  };
  const { code } = issue;
  const unknown = step.effect !== "none" && ["unavailable", "internal"].includes(code);
  const nextAction =
    unknown || issue.task
      ? "check_original_task"
      : issue.draftNeeds === "action"
        ? "configure_action"
        : code === "invalid_input"
          ? "correct_input"
          : code === "conflict" || code === "precondition_failed" || code === "not_found"
            ? "reload"
            : code === "rate_limited"
              ? "wait"
              : code === "forbidden" || code === "unauthenticated"
                ? "review_access"
                : "inspect";
  return {
    ...issue,
    call: step.call,
    nextAction,
    safeToReplay: false,
    writeState: unknown ? "unknown" : step.effect === "none" ? "not_attempted" : "check_required",
  };
}

export function delivery(state: string, all: Step[], expected?: ExpectedFile[], actual?: DeliveryFile[]): Delivery {
  if (state === "running" || state === "waiting" || state === "cancelled") return { taskOutcome: state };
  // A program on the person's computer tries another way by itself. A command that failed there is no fault of the task.
  const steps = all.filter((step) => step.capability !== DEVICE_ACT);
  const resolved = resolvedInputCorrections(steps);
  const faults = steps.filter((step) => step.outcome !== "done" && !resolved.has(step.call));
  // A later lookup miss or a decision the person already made must not displace a save that still needs attention.
  const issue =
    faults.find((step) => recovery(step)?.writeState === "unknown") ??
    [...faults]
      .reverse()
      .find(
        (step) =>
          step.outcome !== "declined" && step.outcome !== "proposed" && (step.effect !== "none" || step.issue?.task),
      ) ??
    faults.at(-1);
  const saved = steps.filter((step) => step.outcome === "done" && step.outputFile);
  const ids = new Set(saved.map((step) => step.outputFile!));
  const result: Delivery = {
    taskOutcome: state === "failed" || issue ? (ids.size ? "partial" : "failed") : "unverified",
    ...(issue && { recovery: recovery(issue) }),
  };
  if (!expected?.length || !actual) return result;
  const checklist = expected;
  const files = actual.filter((file) => ids.has(file.id));
  const matches = (want: ExpectedFile, file: DeliveryFile) =>
    want.kind === file.kind &&
    (minimumItems(want) === 0 || (file.itemCount !== undefined && file.itemCount >= minimumItems(want))) &&
    (want.id === undefined || want.id === file.id) &&
    (want.name === undefined || want.name === file.name) &&
    (want.parentId === undefined || want.parentId === (file.parentId ?? null));
  // A broad match must not consume the only possible match for a more specific requirement.
  const taken = new Map<string, number>();
  function assign(index: number, seen: Set<string>): boolean {
    for (const file of files) {
      if (seen.has(file.id) || !matches(checklist[index], file)) continue;
      seen.add(file.id);
      const prior = taken.get(file.id);
      if (prior !== undefined && !assign(prior, seen)) continue;
      taken.set(file.id, index);
      return true;
    }
    return false;
  }
  result.missing = expected.flatMap((_, i) => (assign(i, new Set()) ? [] : [i]));
  result.verified = [...taken.keys()];
  if (state !== "done" || issue) return result;
  if (
    result.missing.length &&
    expected.some(
      (item) => minimumItems(item) && files.some((file) => file.kind === item.kind && file.itemCount === undefined),
    )
  )
    return result;
  if (result.missing.length) {
    const incomplete = result.missing.some((index) =>
      files.some((file) => matches({ ...checklist[index], minimumItems: 0 }, file)),
    );
    result.taskOutcome = taken.size || incomplete ? "partial" : "failed";
  } else if (taken.size === ids.size && !saved.some((step) => step.outputWorktree)) {
    result.taskOutcome = resolved.size || steps.some((step) => step.retried) ? "recovered" : "success";
  }
  return result;
}
