import {
  conditionParts,
  evaluate,
  expressionBody,
  isExpression,
  parse,
} from "@open-workspace/automation-contracts/expression";
import type { FlowNode } from "@open-workspace/automation-contracts/tree";
import type { ApprovalRoutePreview } from "@open-workspace/core/approvals";

export interface TerminalPath {
  name: string;
  when?: string;
  target: FlowNode;
  approval?: ReturnType<typeof approvalExample>;
  review: boolean;
}

// A flat switch jumps to named siblings. Only fold the tail when every exit is
// accounted for and no earlier jump can enter the middle of a path.
export function terminalPaths(nodes: FlowNode[], pointer: string) {
  const index = nodes.findIndex((n) => n.pointer === pointer);
  const node = nodes[index];
  if (node?.kind !== "unknown" || node.what !== "switch") return;
  const rules = (node.task as { switch?: Record<string, { when?: string; then: string }>[] }).switch;
  if (!Array.isArray(rules) || rules.length < 2 || rules.length !== nodes.length - index - 1) return;
  if (
    node.task.if !== undefined ||
    node.task.then !== undefined ||
    new Set(nodes.map((n) => n.name)).size !== nodes.length
  )
    return;
  if (nodes.slice(0, index).some((n) => n.task.then !== undefined || (n.kind !== "call" && n.kind !== "set"))) return;
  const targets = new Map(nodes.slice(index + 1).map((n) => [n.name, n]));
  const paths: TerminalPath[] = [];
  for (const [i, entry] of rules.entries()) {
    if (!entry || Object.keys(entry).length !== 1) return;
    const [name, rule] = Object.entries(entry)[0];
    const target = targets.get(rule?.then);
    if (
      !target ||
      target.task.if !== undefined ||
      target.task.then !== "exit" ||
      (target.kind !== "set" && target.kind !== "call")
    )
      return;
    if (i === rules.length - 1 ? rule.when !== undefined : typeof rule.when !== "string") return;
    targets.delete(target.name);
    const review =
      target.kind === "set" && (target.task as { set?: { needsReview?: boolean } }).set?.needsReview === true;
    paths.push({
      name,
      target,
      when: rule.when,
      review,
      approval: rule.when && index === 1 ? approvalExample(nodes[0], target, rule.when) : undefined,
    });
  }
  return paths;
}

// Summarize only the known input comparisons. The full guard remains available
// for inspection. Preview runs only on a click and never calls the write step.
function approvalExample(first: FlowNode, target: FlowNode, when: string) {
  if (
    first.kind !== "call" ||
    first.function !== "approvals.request.preview:1@default" ||
    target.kind !== "call" ||
    target.function !== "approvals.request.create:1@default" ||
    !isExpression(when)
  )
    return;
  const args = (target.task as { with?: Record<string, unknown> }).with;
  const preview = (first.task as { with?: Record<string, unknown> }).with;
  if (
    typeof args?.templateId !== "string" ||
    args.requireHumanReview !== true ||
    args.templateId !== preview?.templateId ||
    args.formValues !== "${ $workflow.input.values }" ||
    args.formValues !== preview.formValues
  )
    return;
  const conditions: string[] = [];
  const stages: { mode: string; count?: number }[] = [];
  const values: Record<string, number | string> = Object.create(null);
  try {
    const group = conditionParts(expressionBody(when));
    if (!group || group.join !== "and") return;
    for (const part of group.parts) {
      const input = /^\$workflow\.input\.values\.(\w+) (==|>|>=|<=) (.+)$/u.exec(part);
      if (input) {
        const [, field, operator, raw] = input;
        const value = JSON.parse(raw);
        if (operator === "==" ? typeof value !== "string" : !Number.isSafeInteger(value)) return;
        if (operator === ">" || operator === ">=") values[field] = value + Number(operator === ">");
        if (operator === "==") values[field] = value;
        if (operator === "<=" && value === Number.MAX_SAFE_INTEGER) continue;
        const op = operator === "==" ? "=" : operator === "<=" ? "≤" : operator === ">=" ? "≥" : ">";
        conditions.push(field + " " + op + " " + value);
        continue;
      }
      const mode = /^\$context\.route\.steps\[(\d+)\]\.mode == "(any_one|all)"$/u.exec(part);
      if (mode && Number(mode[1]) === stages.length) stages.push({ mode: mode[2] });
      const all = /^\(\$context\.route\.steps\[(\d+)\]\.approvers \| length\) == (\d+)$/u.exec(part);
      if (all && stages[Number(all[1])]) stages[Number(all[1])].count = Number(all[2]);
      if (!/^\(?\$context\.route\./u.test(part)) return;
    }
    if (!conditions.length || !stages.length) return;
    const guard = parse(expressionBody(when));
    return {
      conditions,
      stages,
      templateId: args.templateId,
      formValues: values,
      matches: (route: ApprovalRoutePreview) =>
        route.templateId === args.templateId &&
        route.templateVersion === args.expectedTemplateVersion &&
        evaluate(guard, { input: null, variables: { context: { route }, workflow: { input: { values } } } }) === true,
    };
  } catch {
    return;
  }
}
