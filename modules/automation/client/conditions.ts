import {
  conditionParts,
  expressionBody,
  isExpression,
  parse,
  pathOf,
  resolve,
  writePath,
} from "@open-workspace/automation-contracts/expression";
import type { Reference } from "@open-workspace/automation-contracts/expression";
import { unfinishedCondition } from "@open-workspace/automation-contracts/tree";
import type { FlowNode } from "@open-workspace/automation-contracts/tree";

export const OPERATORS = ["==", "!=", ">", ">=", "<", "<=", "contains", "empty"] as const;
export type Operator = (typeof OPERATORS)[number];
export interface Condition {
  left?: Reference;
  operator: Operator;
  right: string;
  missing?: boolean;
  quoted?: boolean;
  directContains?: boolean;
}

export const operatorLabels = {
  "==": "flows.operator.is",
  "!=": "flows.operator.isNot",
  ">": "flows.operator.more",
  ">=": "flows.operator.atLeast",
  "<": "flows.operator.less",
  "<=": "flows.operator.atMost",
  contains: "flows.operator.contains",
  empty: "flows.operator.empty",
};

function literal(value: string) {
  if (value === "()") return { right: "", missing: true };
  try {
    const parsed = JSON.parse(value);
    if (typeof parsed === "string") return { right: parsed, quoted: true };
    if (typeof parsed === "number" || typeof parsed === "boolean") return { right: value };
  } catch {
    /* A computed value stays in the expression editor. */
  }
  return undefined;
}

/** True when the opening "(" at index 0 closes only at the very end of the text, ignoring strings. */
function isWrappedParens(source: string): boolean {
  if (!source.startsWith("(") || !source.endsWith(")")) return false;
  let depth = 0;
  let inString = false;
  for (let i = 0; i < source.length; i++) {
    const ch = source[i];
    if (inString) {
      if (ch === "\\") i++;
      else if (ch === '"') inString = false;
      continue;
    }
    if (ch === '"') inString = true;
    else if (ch === "(") depth++;
    else if (ch === ")") {
      depth--;
      if (depth === 0 && i !== source.length - 1) return false;
      if (depth < 0) return false;
    }
  }
  return depth === 0;
}

/** Finds the first occurrence of any marker outside quoted strings and nested brackets/parentheses. */
function findTopLevel(source: string, markers: readonly string[]): { index: number; marker: string } | undefined {
  let depth = 0;
  let inString = false;
  for (let i = 0; i < source.length; i++) {
    const ch = source[i];
    if (inString) {
      if (ch === "\\") i++;
      else if (ch === '"') inString = false;
      continue;
    }
    if (ch === '"') {
      inString = true;
      continue;
    }
    if (ch === "(" || ch === "[" || ch === "{") {
      depth++;
      continue;
    }
    if (ch === ")" || ch === "]" || ch === "}") {
      depth--;
      continue;
    }
    if (depth !== 0) continue;
    for (const marker of markers) {
      if (source.startsWith(marker, i)) return { index: i, marker };
    }
  }
  return undefined;
}

const COMPARE_MARKERS = [" == ", " != ", " >= ", " <= ", " > ", " < "] as const;

/** A condition the form can show: a variable, how it compares, and a value. */
export function readCondition(when: string | undefined, item = false): Condition | undefined {
  if (!when) return undefined;
  const body = isExpression(when) ? expressionBody(when) : when;
  const wrapped = isWrappedParens(body);
  const inner = wrapped ? body.slice(1, -1) : body;
  const left = (source: string) => {
    if (item && source.startsWith("."))
      source = "$item" + (source === "." ? "" : source.startsWith(".[") ? source.slice(1) : source);
    try {
      const reference = pathOf(parse(source));
      // Do not simplify optional or computed paths when editing an adjacent comparison.
      return reference && (item || writePath(reference) === source) ? reference : undefined;
    } catch {
      return undefined;
    }
  };
  const containsHit = findTopLevel(inner, [" | tostring | contains(", " | contains("]);
  if (containsHit && inner.endsWith(")")) {
    const lhs = inner.slice(0, containsHit.index);
    const arg = inner.slice(containsHit.index + containsHit.marker.length, -1);
    const reference = left(lhs);
    const value = literal(arg);
    if (reference && value) {
      return {
        left: reference,
        operator: "contains",
        directContains: containsHit.marker === " | contains(",
        ...value,
      };
    }
  }
  if (wrapped) {
    const emptyHit = findTopLevel(inner, [" == null or "]);
    if (emptyHit) {
      const lhs = inner.slice(0, emptyHit.index);
      const rhs = inner.slice(emptyHit.index + emptyHit.marker.length);
      if (rhs === `${lhs} == ""`) {
        const reference = left(lhs);
        if (reference) return { left: reference, operator: "empty", right: "" };
      }
    }
  }
  const compareHit = findTopLevel(body, COMPARE_MARKERS);
  if (compareHit) {
    const lhs = body.slice(0, compareHit.index);
    const operator = compareHit.marker.trim() as Operator;
    const rhs = body.slice(compareHit.index + compareHit.marker.length);
    const reference = left(lhs);
    const value = literal(rhs);
    if (reference && value) return { left: reference, operator, ...value };
  }
  if (body === "true" || body === "()") return { operator: "==", right: "", missing: body === "()" };
  return undefined;
}

export function writeCondition(
  { left, operator, right, quoted, directContains }: Condition,
  item = false,
  textValue = false,
): string {
  if (!left) return unfinishedCondition;
  let path = writePath(left);
  if (item) {
    const fields = path.slice(left.variable.length + 1);
    path = fields.startsWith(".") ? fields : "." + fields;
  }
  // The blank operand deliberately has no runtime value. Never turn an unfinished comparison into true.
  const blank = !item && right === "";
  const text = blank ? "()" : JSON.stringify(right);
  if (operator === "contains") return `\${ (${path} | ${directContains ? "" : "tostring | "}contains(${text})) }`;
  let value = text;
  if (!textValue && !quoted && !blank) {
    if (right.trim() !== "" && Number.isFinite(Number(right))) value = String(Number(right));
    else if (right === "true" || right === "false") value = right;
  }
  if (operator === "empty") return `\${ (${path} == null or ${path} == "") }`;
  return `\${ ${path} ${operator} ${value} }`;
}

export const maxRuleDepth = 8;
export interface RuleGroup {
  parts: string[];
  join: "and" | "or";
  rows: (Condition | RuleGroup)[];
  always: boolean;
}

/** Keep the original source of each sibling. Only an explicit pair of parentheses can introduce a subgroup. */
function readGroup(body: string, depth: number): RuleGroup | undefined {
  if (depth > maxRuleDepth) return;
  const group = conditionParts(body);
  if (!group) return;
  const rows: RuleGroup["rows"] = [];
  for (const [index, part] of group.parts.entries()) {
    const row = readCondition(part);
    if (!row) {
      if (!part.startsWith("(") || !conditionParts(part)?.wrapped) return;
      const nested = readGroup(part.slice(1, -1).trim(), depth + 1);
      if (!nested) return;
      rows.push(nested);
      continue;
    }
    if (part === "true" && (depth > 1 || group.parts.length > 1)) return;
    // A bare pipe spans the whole expression. Group it before adding another comparison.
    if (row.operator === "contains" && !part.startsWith("(")) {
      if (group.parts.length > 1) return;
      group.parts[index] = `(${part})`;
    }
    rows.push(row);
  }
  return { parts: group.parts, join: group.join, rows, always: body === "true" };
}

export function readRules(when: string) {
  if (!isExpression(when) && when !== "true") return;
  const body = isExpression(when) ? expressionBody(when) : when;
  try {
    return readGroup(body, 1);
  } catch {
    return undefined;
  }
}

export function joinRules(parts: string[], join: "and" | "or") {
  return `\${ ${parts.join(` ${join} `)} }`;
}

function knownInputs(group: RuleGroup, input: Record<string, unknown>): boolean {
  return group.rows.every((row) => {
    if ("rows" in row) return knownInputs(row, input);
    const { left, missing } = row;
    if (missing || left?.variable !== "workflow" || left.path.length !== 2 || left.path[0] !== "input") return false;
    const key = left.path[1];
    return Object.hasOwn(input, key) && (typeof input[key] !== "number" || Number.isFinite(input[key]));
  });
}

/** Follow only consecutive decisions with known manual inputs. Never speculate past an action or a missing input. */
export function previewPath(first: FlowNode | undefined, input: Record<string, unknown>): string | undefined {
  if (first?.kind !== "branch" || first.task.if) return;
  for (const path of first.paths) {
    if (path.when !== undefined) {
      const rules = readRules(path.when);
      if (!rules || rules.always || !knownInputs(rules, input)) return;
      try {
        if (!resolve(path.when, { input: null, variables: { workflow: { input } } })) continue;
      } catch {
        return undefined;
      }
    }
    const child = previewPath(path.steps[0], input);
    return child ? `${path.label} → ${child}` : path.label;
  }
}
