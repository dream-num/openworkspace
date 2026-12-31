import type { FeedbackRecord } from "@open-workspace/core/ai-feedback";
import type { AssetUseReceipt, DraftEdit } from "@open-workspace/core/learning";
import type { AssetRef } from "./assets.ts";

const day = 86_400_000;
export const evidenceWindow = 90 * day;
// A busy unrelated flow can consume the whole first page. Recover small
// histories without counting any launch twice or issuing unbounded reads.
export async function flowHistories<T extends { flow: string }>(
  ids: readonly string[],
  read: (limit: number, flow?: string) => Promise<T[] | undefined>,
) {
  const limit = 200;
  const first = await read(limit);
  const incomplete = new Set<string>();
  if (first && first.length < limit) return { runs: first, incomplete };
  const runs: T[] = [];
  let budget = first ? 8 : 0;
  for (const id of ids) {
    const page = budget-- > 0 ? await read(limit, id) : undefined;
    if (!page || page.length >= limit) incomplete.add(id);
    for (const row of page ?? first ?? []) if (row.flow === id) runs.push(row);
  }
  return { runs, incomplete };
}

export interface Observation extends AssetRef {
  at: number;
  revision: number;
  output: string;
  combinedActions?: number;
  delivery?: "unchanged" | "edited" | DraftEdit;
  outcome?: "opened" | "applied" | "unobserved";
  result: AssetUseReceipt["result"] | "corrected" | "endorsed";
}

export interface AssetValue {
  action: "keep" | "update" | "retire" | "promote" | "schedule";
  completed: number;
  verifiedDays?: number;
  adverseDays?: number;
  combinedActions?: number;
  fewerRequests?: number;
  opened?: number;
  applied?: number;
  unobserved?: number;
  deliveries?: number;
  edited?: number;
  negativeFeedback?: number;
  businessEdits?: number;
  correctionDays?: number;
  formatEdits?: number;
  requiredSignatures?: number;
  unclassifiedEdits?: number;
  priorEdits?: { tasks: number; edited: number };
  editRateChange?: number;
  corrected: number;
  failed: number;
  endorsed: number;
  days: number;
  lastUsed: number;
}

interface FollowUp {
  id: string;
  owner?: { id: string };
  state: string;
  completedBy?: string;
  createdAt: string;
  completedAt?: string;
  source?: { type: string; id?: string; available?: boolean };
}

// Automatic approver reminders close with the decision. Only a separate
// task linked to that exact request and completed afterwards is evidence.
export function appliedRequest(tasks: FollowUp[], id: string, user: string, approvedAt: number, at: number) {
  return tasks.some(
    (task) =>
      task.source?.type === "approvals.request" &&
      task.source.id === id &&
      task.source.available === true &&
      !task.id.startsWith("approval:") &&
      task.state === "done" &&
      task.owner?.id === user &&
      task.completedBy === user &&
      Date.parse(task.createdAt) >= approvedAt &&
      !!task.completedAt &&
      Date.parse(task.completedAt) >= Date.parse(task.createdAt) &&
      Date.parse(task.completedAt) <= at,
  );
}

// A request can be submitted without the business operation being approved.
// Keep actual launches and successful outcomes separate, including for drafts.
export function flowStarted(state: string) {
  return ["running", "waiting", "retrying", "done", "failed"].includes(state);
}

export interface FlowRevision {
  draftRevision: number;
  enabled: boolean;
  activeRevision?: number;
  enabledBy?: { id: string };
}

// A newer draft can coexist with a live older revision. Neither its starts
// nor another operator's executions belong to the current personal draft.
export function flowActivation(flow: FlowRevision | undefined, revision: string, user: string) {
  if (!flow || String(flow.draftRevision) !== revision) return "unknown";
  if (flow.activeRevision === undefined) return flow.enabled ? "unknown" : "draft";
  if (flow.activeRevision !== flow.draftRevision) return "changed";
  if (flow.enabledBy?.id !== user) return "unknown";
  return flow.enabled ? "enabled" : "paused";
}

function sustained(days: number[], at: number) {
  if (days.length < 3) return false;
  const last = days[days.length - 1];
  return last - days[0] >= 28 && Math.floor(at / day) - last < 14;
}

export function flowActivity(
  acceptedAt: number,
  at: number,
  launches: number[],
  completions: number[],
  partial: boolean,
  activation: ReturnType<typeof flowActivation> = "unknown",
  outcomes?: number[],
) {
  const current = (time: number) => time >= acceptedAt && time >= at - evidenceWindow && time <= at;
  const runs = launches.filter(current);
  const distinctDays = (events: number[]) =>
    [...new Set(events.filter(current).map((time) => Math.floor(time / day)))].toSorted((a, b) => a - b);
  const days = distinctDays(completions);
  const completed = new Set(completions);
  const verified = outcomes && distinctDays(outcomes.filter((time) => completed.has(time)));
  const eligible = at - acceptedAt >= 28 * day;
  const active = sustained(days, at);
  // A draft can wait for weeks before its owner enables it. A retention
  // cohort starts at the first real execution, never at the save date.
  const firstRun = runs.length ? Math.min(...runs) : undefined;
  const mature = firstRun !== undefined && at - firstRun >= 28 * day;
  return {
    acceptedAt,
    activation,
    outcomeDays: verified?.length,
    ...(mature && !partial && verified && { sustainedReuse: sustained(verified, at) }),
    started: runs.length > 0,
    successDays: days.length,
    ...(runs.length && { lastRunAt: Math.max(...runs) }),
    ...(!partial && acceptedAt >= at - evidenceWindow && firstRun !== undefined && { firstRunAt: firstRun }),
    eligible,
    ...(eligible && (active || !partial) && { active }),
    partial,
  };
}

// A saved schedule is inventory, not permission to run or discard it.
// Only apply this to the original, still-authorized weekly draft.
export function idleWeeklyDraft(activity: ReturnType<typeof flowActivity>, at: number, lastTestAt?: number) {
  return (
    activity.activation === "draft" &&
    !activity.partial &&
    !activity.started &&
    activity.acceptedAt <= at - 28 * day &&
    (lastTestAt === undefined || lastTestAt <= at - 28 * day)
  );
}

// A recent successful rehearsal is a reason to revisit an inactive schedule,
// never a live receipt. Let the owner dismiss the suggestion for this draft.
export function scheduleReview(
  acceptedAt: number,
  at: number,
  testedAt: number,
  reviewedAt?: number,
): AssetValue | undefined {
  if (
    (reviewedAt !== undefined && reviewedAt >= acceptedAt) ||
    at - acceptedAt < 7 * day ||
    testedAt < acceptedAt ||
    testedAt > at ||
    at - testedAt > 14 * day
  )
    return;
  return { action: "schedule", completed: 0, failed: 0, corrected: 0, endorsed: 0, days: 0, lastUsed: testedAt };
}

export function withFeedback(uses: Observation[], feedback: FeedbackRecord[]) {
  const latest = new Map<string, FeedbackRecord>();
  for (const row of feedback) {
    if (!row.verdict || (latest.get(row.outputId)?.createdAt ?? -1) > row.createdAt) continue;
    latest.set(row.outputId, row);
  }
  const memoryCounts = new Map<string, number>();
  for (const use of uses)
    if (use.kind === "memory") memoryCounts.set(use.output, (memoryCounts.get(use.output) ?? 0) + 1);
  for (const use of uses) {
    if (use.kind === "memory" && (memoryCounts.get(use.output) ?? 0) > 1) continue;
    const rating = latest.get(use.output);
    if (!rating || rating.createdAt < use.at || use.result !== "completed") continue;
    if (rating.skillId && (use.kind !== "skill" || rating.skillId !== use.id)) continue;
    // A rating of a comparison cannot be attributed to any one of its documents.
    if (use.kind === "knowledge") continue;
    use.result = rating.verdict === "good" ? "endorsed" : "corrected";
  }
}

// Compare one revision at a time. A burst of retries counts as one day,
// and a new successful run can displace old problems in the decision window.
export function assetValue(
  asset: AssetRef,
  revision: string,
  observations: Observation[],
  now: number,
  promotable: boolean,
  priorEdits?: AssetValue["priorEdits"],
): AssetValue | undefined {
  const eligible = observations
    .filter(
      (o) =>
        o.kind === asset.kind &&
        o.id === asset.id &&
        String(o.revision) === revision &&
        o.at <= now &&
        o.at >= now - evidenceWindow,
    )
    .toSorted((a, b) => b.at - a.at);
  const seen = new Set<string>();
  const uses = eligible.filter((o) => !seen.has(o.output) && seen.add(o.output));
  if (!uses.length) return;
  const days = (items: Observation[]) => new Set(items.map((o) => Math.floor(o.at / day))).size;
  const corrected = (o: Observation) => o.result === "corrected" || o.delivery === "business";
  const succeeded = (o: Observation) =>
    !corrected(o) && o.delivery !== "edited" && (o.result === "completed" || o.result === "endorsed");
  const deliveries = uses.filter((o) => o.delivery !== undefined).length;
  const businessEdits = uses.filter((o) => o.delivery === "business").length;
  const formatEdits = uses.filter((o) => o.delivery === "format").length;
  const requiredSignatures = uses.filter((o) => o.delivery === "signature").length;
  const unclassifiedEdits = uses.filter((o) => o.delivery === "edited").length;
  const edited = businessEdits + formatEdits + requiredSignatures + unclassifiedEdits;
  // Compare rates only for the same task and observed deliveries. Missing
  // evidence of a human edit is not evidence of a clean delivery.
  const editRateChange =
    priorEdits && priorEdits.tasks >= 3 && deliveries >= 2
      ? edited / deliveries - priorEdits.edited / priorEdits.tasks
      : undefined;
  const recent = uses.filter((o) => o.at >= now - 30 * day);
  // Use independent work days. Repeated successes on one day must not
  // hide previous failures. An explicit correction wins within a day.
  const adverse = (o: Observation) => corrected(o) || o.result === "failed" || o.result === "conflict";
  const verified = (o: Observation) =>
    succeeded(o) &&
    (o.result === "endorsed" || o.delivery !== undefined || o.outcome === "opened" || o.outcome === "applied");
  const daily = new Map<number, Observation>();
  for (const use of recent) {
    // Unobserved consumption cannot displace a confirmed correction.
    if (!adverse(use) && !verified(use)) continue;
    const date = Math.floor(use.at / day);
    const previous = daily.get(date);
    if (!previous || (!adverse(previous) && (adverse(use) || verified(use)))) daily.set(date, use);
  }
  const last = [...daily.values()].slice(0, 3);
  const verifiedDays = last.filter(verified).length;
  // An unattributed edit is neutral. Recognized signatures and layout edits
  // preserve the business result but still count towards raw editing effort.
  const negative = last.filter(adverse);
  let action: AssetValue["action"] = "keep";
  if (asset.kind !== "knowledge") {
    if (days(negative.filter((o) => o.result === "failed" || o.result === "conflict")) >= 3) action = "retire";
    else if (days(negative) >= 2) action = "update";
    else if (
      promotable &&
      (editRateChange === undefined || editRateChange <= 0 || edited === formatEdits + requiredSignatures) &&
      asset.kind === "skill" &&
      verifiedDays >= 3 &&
      recent.every(succeeded) &&
      recent.some((o) => verified(o) && (o.combinedActions ?? 0) > 1) &&
      recent.some((o) => o.result === "endorsed")
    )
      action = "promote";
  }
  // Never count retries, partial failures or a corrected output as saved requests.
  const combined = uses.filter((o) => asset.kind === "skill" && succeeded(o) && (o.combinedActions ?? 0) > 1);
  const combinedActions = combined.reduce((n, use) => n + use.combinedActions!, 0);
  return {
    action,
    verifiedDays,
    adverseDays: negative.length,
    completed: uses.filter(succeeded).length,
    ...(combinedActions && { combinedActions, fewerRequests: combinedActions - combined.length }),
    ...(deliveries && {
      deliveries,
      edited,
      negativeFeedback: uses.filter((o) => o.result === "corrected").length,
      businessEdits,
      // Only independently delivered numeric corrections on successful
      // checks may justify revising the original sequence.
      correctionDays: negative.filter(
        (o) => o.delivery === "business" && o.result === "completed" && (o.combinedActions ?? 0) > 1,
      ).length,
      formatEdits,
      requiredSignatures,
      unclassifiedEdits,
      ...(editRateChange !== undefined && { priorEdits, editRateChange }),
    }),
    ...(uses.some((o) => o.outcome) && {
      opened: uses.filter((o) => o.outcome === "opened").length,
      applied: uses.filter((o) => o.outcome === "applied").length,
      unobserved: uses.filter((o) => o.outcome === "unobserved").length,
    }),
    corrected: uses.filter(corrected).length,
    failed: uses.filter((o) => o.result === "failed" || o.result === "conflict").length,
    endorsed: uses.filter((o) => o.result === "endorsed" && !corrected(o)).length,
    days: days(uses),
    lastUsed: uses[0].at,
  };
}
