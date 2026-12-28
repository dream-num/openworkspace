import assert from "node:assert/strict";
import { test } from "node:test";
import { cycleOf, resolveCycle, workRelations, isProjectContentChange, PROJECT_EVENTS } from "./projects.ts";
import type { WorkField } from "./projects.ts";

test("Tasks and Calendar skip only project content changes that leave access and dates untouched", () => {
  const update = (fields: unknown) => isProjectContentChange({ type: PROJECT_EVENTS.goalUpdated, data: { fields } });
  for (const fields of [["work"], ["progress"], ["thread"], ["progress", "thread"]]) assert.equal(update(fields), true);
  for (const fields of [
    undefined,
    [],
    ["participants"],
    ["work", "state"],
    ["plan"],
    ["progress", "title"],
    ["health"],
    ["comment"],
  ])
    assert.equal(update(fields), false);
  assert.equal(isProjectContentChange({ type: "authorization.access.changed", data: { fields: ["work"] } }), false);
});

test("calendar cycles use date boundaries before the anchor, across leap days and across years", () => {
  const sprint: WorkField = {
    id: "s",
    name: "Sprint",
    kind: "cycle",
    cycleStart: "2028-03-04",
    cycleDays: 14,
    options: [],
  };
  assert.equal(cycleOf(sprint, "2028-02-29"), "2028-02-19");
  assert.equal(resolveCycle(sprint, "@previous", "2028-03-04"), "2028-02-19");
  assert.equal(resolveCycle(sprint, "@current", "2028-03-17"), "2028-03-04");
  assert.equal(resolveCycle(sprint, "@next", "2028-03-17"), "2028-03-18");
  assert.equal(cycleOf({ ...sprint, cycleDays: 0 }, "2027-12-31", 1), "2028-01-01");
  assert.equal(resolveCycle({ ...sprint, kind: "text" }, "@next", "2027-12-31"), "@next");
});

test("formulas distinguish a zero from a missing operand and ignore invalid quotients", () => {
  const fields: WorkField[] = [
    { id: "total", name: "Total", kind: "currency", options: [] },
    { id: "count", name: "Count", kind: "number", options: [], defaults: ["2"] },
    {
      id: "unit",
      name: "Unit price",
      kind: "formula",
      sourceField: "total",
      operand: "count",
      operation: "divide",
      options: [],
    },
  ];
  const model = workRelations({
    fields,
    stages: [],
    views: [],
    rows: [
      { taskId: "default", values: [{ fieldId: "total", values: ["6"] }] },
      { taskId: "zero", values: [{ fieldId: "total", values: ["0"] }] },
      {
        taskId: "empty",
        values: [
          { fieldId: "total", values: ["6"] },
          { fieldId: "count", values: [] },
        ],
      },
      {
        taskId: "invalid",
        values: [
          { fieldId: "total", values: ["6"] },
          { fieldId: "count", values: ["0"] },
        ],
      },
    ],
  });
  assert.deepEqual(model.values("default", "unit"), ["3"]);
  assert.deepEqual(model.values("zero", "unit"), ["0"]);
  for (const key of ["empty", "invalid", "missing"]) assert.deepEqual(model.values(key, "unit"), []);
});
