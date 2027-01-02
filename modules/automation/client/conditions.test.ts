import assert from "node:assert/strict";
import { test } from "node:test";
import type { FlowDocument } from "@open-workspace/automation-contracts";
import { expressionBody, resolve } from "@open-workspace/automation-contracts/expression";
import {
  addPath,
  checkIfTask,
  insertTask,
  readFlow,
  unfinishedCondition,
} from "@open-workspace/automation-contracts/tree";
import { joinRules, previewPath, readRules, writeCondition } from "./conditions.ts";

test("Studio preserves quoted values and nested conditions when editing another comparison", () => {
  const when =
    '${ $workflow.input.code == "001" and ($workflow.input.title | tostring | contains("and or ()")) and ($workflow.input.note == null or $workflow.input.note == "") }';
  const rules = readRules(when);
  assert.ok(rules);
  assert.deepEqual(
    rules.rows.map((row) => "operator" in row && row.operator),
    ["==", "contains", "empty"],
  );
  assert.ok(!("rows" in rules.rows[0]) && !("rows" in rules.rows[1]));
  assert.equal(rules.rows[0].quoted, true);
  assert.equal(rules.rows[1].right, "and or ()");
  assert.equal(joinRules(rules.parts, rules.join), when);
  const scope = { input: null, variables: { workflow: { input: { code: "001", title: "and or ()", note: "sent" } } } };
  assert.equal(resolve(when, scope), false);
  assert.equal(resolve(joinRules(rules.parts, "or"), scope), true);
  const raw = readRules('${ $workflow.input.title | contains("and or ()") }');
  assert.ok(raw);
  assert.equal(resolve(joinRules([...raw.parts, rules.parts[2]], "and"), scope), false);
  assert.equal(readRules('${ $workflow.input.title | contains("a") and $workflow.input.code == "001" }'), undefined);
  assert.equal(
    readRules("${ $workflow.input.a == 1 and $workflow.input.b == 2 or $workflow.input.c == 3 }"),
    undefined,
  );
  assert.equal(readRules("${ $workflow.input.a == $workflow.input.other }"), undefined);
  assert.equal(readRules('${ ($workflow.input.title | tostring | contains("bad"quote")) }'), undefined);
});

test("Fields named 'and' and 'or' stay editable beside a logical operator", () => {
  const when = "${ $workflow.input.and == true or $workflow.input.or == false }";
  const rules = readRules(when);
  assert.ok(rules);
  assert.equal(rules.join, "or");
  assert.deepEqual(rules.parts, ["$workflow.input.and == true", "$workflow.input.or == false"]);
  assert.equal(joinRules(rules.parts, rules.join), when);
});

test("A group keeps its own operator, parentheses and incomplete rows when a sibling changes", () => {
  const when =
    '${ $workflow.input.amount > 5000 and ($workflow.input.urgent == true or ($workflow.input.team == "Sales" and $workflow.input.approved == false)) }';
  const rules = readRules(when);
  assert.ok(rules && rules.join === "and");
  const child = rules.rows[1];
  assert.ok("rows" in child && child.join === "or");
  assert.ok("rows" in child.rows[1] && child.rows[1].join === "and");
  assert.equal(joinRules(rules.parts, rules.join), when);
  const pending = readRules("${ $workflow.input.amount > 5000 and (() or ()) }");
  assert.ok(pending && "rows" in pending.rows[1]);
  assert.deepEqual(
    pending.rows[1].rows.map((row) => "missing" in row && row.missing),
    [true, true],
  );
  assert.equal(
    readRules("${ ($workflow.input.a == 1) and ($workflow.input.b == 2) or ($workflow.input.c == 3) }"),
    undefined,
  );
});

test("Studio distinguishes an incomplete draft from zero, false, text and an explicit always condition", () => {
  const left = { variable: "workflow", path: ["input", "amount"] };
  const condition = { left, operator: "==" as const, right: "" };
  assert.equal(readRules("${ true }")?.always, true);
  assert.partialDeepStrictEqual(readRules(unfinishedCondition)?.rows[0], { missing: true });
  for (const operator of ["==", "contains"] as const) {
    const partial = writeCondition({ ...condition, operator });
    assert.partialDeepStrictEqual(readRules(partial)?.rows[0], { missing: true });
    assert.throws(() => resolve(partial, { input: null, variables: {} }));
  }
  assert.equal(expressionBody(writeCondition({ ...condition, right: "0" })), "$workflow.input.amount == 0");
  assert.equal(expressionBody(writeCondition({ ...condition, right: "false" })), "$workflow.input.amount == false");
  assert.equal(
    expressionBody(writeCondition({ ...condition, right: "001" }, false, true)),
    '$workflow.input.amount == "001"',
  );
});

test("A preview uses the first matching case, requires the compared inputs and never guesses a step result", () => {
  const empty: FlowDocument = {
    document: { dsl: "1.0.0", namespace: "default", name: "review", version: "1.0.0" },
    do: [],
  };
  const check = checkIfTask(empty, { yes: "Large", no: "Small" }, "${ $workflow.input.amount > 1000 }");
  const added = insertTask(empty, "/do", 0, check.name, check.task);
  const [first] = readFlow(addPath(added.document, added.pointer, "Medium", "${ $workflow.input.amount >= 500 }"));
  assert.equal(previewPath(first, {}), undefined);
  assert.equal(previewPath(first, { amount: 0 }), "Small");
  assert.equal(previewPath(first, { amount: 1000 }), "Medium");
  assert.equal(previewPath(first, { amount: 1001 }), "Large");
  const [dependent] = readFlow(
    addPath(added.document, added.pointer, "Reviewed", "${ $context.inspect.approved == true }"),
  );
  assert.equal(previewPath(dependent, { amount: 10 }), undefined);
  const [outer] = readFlow(added.document);
  assert.ok(outer.kind === "branch");
  const inner = checkIfTask(
    added.document,
    { yes: "Finance", no: "Manager" },
    '${ $workflow.input.amount > 5000 and ($workflow.input.urgent == true or $workflow.input.team == "Sales") }',
  );
  const [nested] = readFlow(insertTask(added.document, outer.paths[0].sequence, 0, inner.name, inner.task).document);
  assert.equal(previewPath(nested, { amount: 1100 }), "Large");
  assert.equal(previewPath(nested, { amount: 5000, urgent: true, team: "Sales" }), "Large → Manager");
  assert.equal(previewPath(nested, { amount: 5001, urgent: false, team: "Sales" }), "Large → Finance");
  assert.equal(previewPath(nested, { amount: 5001, urgent: true, team: "HR" }), "Large → Finance");
  assert.equal(previewPath(nested, { amount: 5001, urgent: false, team: "HR" }), "Large → Manager");
});

test("Bracketed field names containing comparison or pipe operators round-trip in conditions and rules", () => {
  const left = { variable: "workflow", path: ["input", "a == b"] };
  const eq = writeCondition({ left, operator: "==", right: "hello" });
  assert.equal(eq, '${ $workflow.input["a == b"] == "hello" }');
  const parsedEq = readRules(eq);
  assert.ok(parsedEq && parsedEq.rows.length === 1 && !("rows" in parsedEq.rows[0]));
  assert.deepEqual(parsedEq.rows[0].left, left);
  assert.equal(parsedEq.rows[0].operator, "==");
  assert.equal(parsedEq.rows[0].right, "hello");
  assert.equal(joinRules(parsedEq.parts, parsedEq.join), eq);

  const contains = writeCondition({ left, operator: "contains", right: "x == y" });
  const parsedContains = readRules(contains);
  assert.ok(parsedContains && !("rows" in parsedContains.rows[0]));
  assert.equal(parsedContains.rows[0].operator, "contains");
  assert.equal(parsedContains.rows[0].right, "x == y");
  assert.equal(joinRules(parsedContains.parts, parsedContains.join), contains);

  const empty = writeCondition({ left, operator: "empty", right: "" });
  const parsedEmpty = readRules(empty);
  assert.ok(parsedEmpty && !("rows" in parsedEmpty.rows[0]));
  assert.equal(parsedEmpty.rows[0].operator, "empty");
  assert.deepEqual(parsedEmpty.rows[0].left, left);

  // Re-serializing a quoted numeric/boolean Condition keeps string comparison instead of coercing to number/boolean.
  const quotedCode = readRules('${ $workflow.input.code == "001" }');
  assert.ok(quotedCode && !("rows" in quotedCode.rows[0]));
  assert.equal(writeCondition(quotedCode.rows[0]), '${ $workflow.input.code == "001" }');
});
