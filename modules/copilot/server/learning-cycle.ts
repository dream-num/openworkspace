import { createHash } from "node:crypto";
import type { LearningTrial } from "@open-workspace/core/learning";
import type { Observation } from "./asset-value.ts";
import type { AssetRef } from "./assets.ts";

const day = 86_400_000;
export const evidenceWindow = 90 * day;

export function trialKey(scope: string, goal: string, record: string) {
  return createHash("sha256")
    .update(JSON.stringify([scope, goal, record]))
    .digest("hex")
    .slice(0, 32);
}

// Execution, a checked answer and a business outcome have different
// meanings. Neither a recommendation decision nor a retry is a delivery.
export function evidenceOf(use: Observation) {
  if (use.result === "corrected" || use.delivery === "business") return "corrected";
  if (use.result === "conflict" || use.result === "failed") return "failed";
  if (use.delivery === "edited") return "unknown";
  if (use.result === "endorsed" || use.delivery !== undefined || use.outcome === "opened" || use.outcome === "applied")
    return "delivered";
  return use.trial?.version === 1 ? "checked" : "executed";
}

const strength = { executed: 0, checked: 1, delivered: 2, unknown: 3, failed: 4, corrected: 5 };

// Resolve feedback before deduplication. A late correction or a contradiction
// must displace the original positive observation even at equal timestamps.
export function revisionHistory(asset: AssetRef, revision: string, observations: Observation[], now: number) {
  const outputs = new Map<string, Observation>();
  for (const use of observations) {
    if (
      use.kind !== asset.kind ||
      use.id !== asset.id ||
      String(use.revision) !== revision ||
      !Number.isFinite(use.at) ||
      use.at > now ||
      use.at < now - evidenceWindow
    )
      continue;
    const previous = outputs.get(use.output);
    if (!previous || strength[evidenceOf(previous)] < strength[evidenceOf(use)]) outputs.set(use.output, use);
  }
  return [...outputs.values()].toSorted((left, right) => right.at - left.at || left.output.localeCompare(right.output));
}

export function deliveryWindow(recent: Observation[]) {
  const daily = new Map<number, Observation>();
  for (const use of recent) {
    const evidence = evidenceOf(use);
    if (evidence !== "corrected" && evidence !== "failed" && evidence !== "delivered") continue;
    const date = Math.floor(use.at / day);
    const previous = daily.get(date);
    if (!previous || strength[evidenceOf(previous)] < strength[evidence]) daily.set(date, use);
  }
  const last = [...daily.values()].slice(0, 3);
  const negative = last.filter((use) => evidenceOf(use) !== "delivered");
  return { verifiedDays: last.length - negative.length, negative };
}

export type StrategyDecision = {
  goal: string;
  candidate: string;
  stage: "observe" | "validate" | "released" | "withdrawn";
  wins: number;
  validatedAt?: number;
};

// Replay from private, current-scope receipts. This is a projection, never a
// second source of truth. Withdrawal of consent or removal of evidence takes
// effect on the next decision without rebuilding a profile.
export function replayStrategies(uses: Observation[]): StrategyDecision[] {
  const days = new Map<number, Observation[]>();
  for (const use of uses) {
    const date = Math.floor((use.adverseAt ?? use.at) / day);
    const observations = days.get(date) ?? [];
    observations.push(use);
    days.set(date, observations);
  }
  const decisions = new Map<string, StrategyDecision>();
  const seen = new Set<string>();
  for (const [, group] of [...days].toSorted(([a], [b]) => a - b)) {
    // Do not reward the policy for choosing itself. Only independent
    // instructions can nominate or validate a candidate. A business
    // correction still applies to an automatically selected strategy.
    const adverse = group.some((use) => {
      const evidence = evidenceOf(use);
      return (
        evidence === "failed" ||
        evidence === "corrected" ||
        (use.trial?.version === 1 && use.trial.difference === "loss")
      );
    });
    if (adverse) {
      for (const use of group) if (use.trial?.version === 1) seen.add(use.trial.caseKey);
      for (const [goal, entry] of decisions)
        decisions.set(goal, { goal, candidate: entry.candidate, stage: "withdrawn", wins: 0 });
      continue;
    }
    const alternatives = new Map<string, Map<string, number>>();
    for (const use of group) {
      const trial = use.trial;
      if (
        !trial ||
        trial.version !== 1 ||
        trial.mode !== "observed" ||
        !trial.caseKey ||
        trial.difference !== "gain" ||
        evidenceOf(use) === "unknown" ||
        seen.has(trial.caseKey)
      )
        continue;
      const candidates = alternatives.get(trial.goal) ?? new Map<string, number>();
      candidates.set(trial.candidate, Math.min(use.at, candidates.get(trial.candidate) ?? Infinity));
      alternatives.set(trial.goal, candidates);
    }
    // One case may be investigated over many days. Count it once, and
    // never let an applied strategy validate itself through a later retry.
    for (const use of group) if (use.trial?.version === 1) seen.add(use.trial.caseKey);
    for (const [goal, candidates] of alternatives) {
      if (candidates.size !== 1) {
        decisions.delete(goal);
        continue;
      }
      const [[candidate, at]] = [...candidates];
      const prior = decisions.get(goal);
      const wins = (prior?.candidate === candidate ? prior.wins : 0) + 1;
      // Two distinct discovery days, then a later out-of-sample check.
      // A change in the candidate restarts qualification.
      decisions.set(goal, {
        goal,
        candidate,
        wins,
        stage: wins === 1 ? "observe" : wins === 2 ? "validate" : "released",
        ...(wins >= 3 && { validatedAt: prior?.validatedAt ?? at }),
      });
    }
  }
  return [...decisions.values()];
}

export type Strategy = Pick<LearningTrial, "goal" | "candidate">;
