// Keep the paired fixtures and evaluator ballots for each scenario separate.
export function teamFolder(fresh: boolean) {
  if (process.env.EVAL_SELECTION === "1") return ".ref/team-learning/selection/";
  if (process.env.EVAL_IMPACT === "1")
    return process.env.EVAL_REVISED === "1" ? ".ref/team-learning/impact/revised/" : ".ref/team-learning/impact/";
  if (process.env.EVAL_YIELD === "1")
    return process.env.EVAL_REVISED === "1" ? ".ref/team-learning/yield/revised/" : ".ref/team-learning/yield/";
  if (process.env.EVAL_UTILITY === "1")
    return process.env.EVAL_BOUND === "1" ? ".ref/team-learning/utility/bound/" : ".ref/team-learning/utility/";
  if (process.env.EVAL_VALUE === "1") return ".ref/team-learning/value/";
  if (process.env.EVAL_RELATIONS === "1") return ".ref/team-learning/relations/";
  if (process.env.EVAL_INTENT === "1") return ".ref/team-learning/intent/";
  if (process.env.EVAL_MULTI === "1") return ".ref/team-learning/multi/";
  if (!fresh) return ".ref/team-learning/";
  if (process.env.EVAL_LIFECYCLE !== "1") return ".ref/team-learning/freshness/";
  if (process.env.EVAL_GUARDED === "1") return ".ref/team-learning/lifecycle/verified/";
  return process.env.EVAL_REFINED === "1" ? ".ref/team-learning/lifecycle/final/" : ".ref/team-learning/lifecycle/";
}
