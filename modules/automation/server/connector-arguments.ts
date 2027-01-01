import { isExpression } from "@open-workspace/automation-contracts/expression";
import { escapePointer } from "@open-workspace/automation-contracts/tree";
import type { JsonSchema } from "@open-workspace/core/capability";
import type { StepFinding } from "./verify.ts";

function matches(type: unknown, value: unknown) {
  switch (type) {
    case "null":
      return value === null;
    case "object":
      return value !== null && typeof value === "object" && !Array.isArray(value);
    case "array":
      return Array.isArray(value);
    case "integer":
      return Number.isInteger(value);
    case "number":
    case "string":
    case "boolean":
      return typeof value === type;
    default:
      return true;
  }
}

function outsideRange(value: number, min: unknown, max: unknown) {
  return (typeof min === "number" && value < min) || (typeof max === "number" && value > max);
}

function invalidLength(value: string, node: JsonSchema) {
  if (typeof node.minLength !== "number" && typeof node.maxLength !== "number") return false;
  // JSON Schema counts unicode code points. Avoid copying large file contents into an array.
  let length = 0;
  for (const _ of value) length++;
  return outsideRange(length, node.minLength, node.maxLength);
}

/** Check the directly declared constraints. Never compile, resolve references or run patterns from an outside server. */
export function connectorArgumentFindings(schema: JsonSchema, args: unknown, phase: "draft" | "run") {
  const findings: StepFinding[] = [];
  function check(node: JsonSchema, value: unknown, path: string, depth: number) {
    if (!node || typeof node !== "object" || depth > 12 || findings.length >= 20) return;
    if (phase === "draft" && isExpression(value)) return;
    const types = Array.isArray(node.type) ? node.type : [node.type];
    const scalar = value === null || typeof value !== "object";
    if (
      (types.length && !types.some((type) => matches(type, value))) ||
      (scalar && Array.isArray(node.enum) && !node.enum.includes(value)) ||
      (scalar && Object.hasOwn(node, "const") && value !== node.const) ||
      (typeof value === "string" && invalidLength(value, node)) ||
      (typeof value === "number" && outsideRange(value, node.minimum, node.maximum)) ||
      (Array.isArray(value) && outsideRange(value.length, node.minItems, node.maxItems))
    ) {
      findings.push({
        severity: "error",
        code: "input_invalid",
        path,
        message: `The value at ${path} does not match the operation's input.`,
        fix: "Check the parameter type and allowed values.",
      });
      return;
    }
    if (Array.isArray(value)) {
      if (node.items && !Array.isArray(node.items) && !node.prefixItems) {
        for (let i = 0; i < value.length && findings.length < 20; i++)
          check(node.items as JsonSchema, value[i], path + "/" + i, depth + 1);
      }
      return;
    }
    if (!value || typeof value !== "object") return;
    const fields = (node.properties ?? {}) as Record<string, JsonSchema>;
    if (Array.isArray(node.required)) {
      for (const name of node.required) {
        if (findings.length >= 20) return;
        if (typeof name !== "string" || Object.hasOwn(value, name)) continue;
        const at = path + "/" + escapePointer(name);
        findings.push({
          severity: "error",
          code: "input_missing",
          path: at,
          message: `The operation needs ${at}.`,
          fix: `Fill in ${name}.`,
        });
      }
    }
    for (const [name, item] of Object.entries(value)) {
      if (findings.length >= 20) return;
      const at = path + "/" + escapePointer(name);
      if (Object.hasOwn(fields, name)) check(fields[name], item, at, depth + 1);
      else if (node.additionalProperties === false && !node.patternProperties) {
        findings.push({
          severity: "error",
          code: "input_unknown",
          path: at,
          message: `The operation has no input at ${at}.`,
          fix: `Remove ${name}.`,
        });
      }
    }
  }
  check(schema, args, "/arguments", 0);
  return findings;
}
