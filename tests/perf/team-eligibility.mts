import type { Suggestion } from "./team-decisions.mts";
import { field } from "./team-field.mts";

const fresh = process.env.EVAL_FRESH === "1";
// Check explicitly incompatible offers separately from a reviewer choosing not to adopt.
// A transfer, existing schedule or changed expense policy is visible in the
// freshness scenario. Future changes of individual duties are held out.
export function mismatch({ user, kind, title, sources }: Suggestion) {
  const role = user % 10;
  const cadence = (role + Math.floor(user / 10)) % 5;
  // These roles either switched purpose or had no supported answer. Neither
  // has three successful instances of one job in the intent workload.
  if (process.env.EVAL_RELATIONS === "1" && sources) {
    // Ground truth comes from the simulated actions, never the vote.
    // Reversed threshold, missing result or opposite transaction's rate.
    return [1, 4, 9].includes(role) || (process.env.EVAL_VALUE === "1" && role === 6);
  }
  if (process.env.EVAL_INTENT === "1" && sources && [1, 4, 9].includes(role)) return true;
  if (fresh && role === 5 && kind !== "memory") return true;
  if (fresh && kind === "approval" && title.includes(field ? "Inspection repair authorization" : "Delivery expenses"))
    return true;
  if (kind === "memory") return role === 4 || role === 8;
  if (kind === "skill")
    return (cadence === 0 && title.includes("Project review")) || (cadence === 1 && title.includes("Channel review"));
  if (kind === "weekly")
    return (
      cadence === 0 || (cadence === 2 && title.includes("checklist")) || (cadence === 4 && title.includes("planning"))
    );
  return kind === "approval" && role === 5;
}
