import assert from "node:assert/strict";
import { test } from "node:test";
import type { ProjectPlan } from "@open-workspace/core/projects";
import { matchesProjectVersion, preparePlan, projectPlanFor } from "./project-plan.ts";
import type { StoredGoalBinding } from "./project-repository.ts";

function task(id: string): StoredGoalBinding {
  return {
    id,
    workspaceId: "alpha",
    projectId: "release",
    resourceType: "todos.item",
    resourceId: id,
    bindingRole: "supporting",
    title: null,
    pinnedRevision: null,
    pinnedNativeRevision: null,
    addedBy: "owner",
    addedAt: 0,
  };
}

test("a manager edits visible links without overwriting or disclosing hidden predecessors", () => {
  const visible = [task("a"), task("c")];
  const saved: ProjectPlan = {
    baselines: [{ taskId: "b", start: "2028-02-23", end: "2028-02-28" }],
    milestones: [{ id: "1", title: "Launch", done: false, date: "2028-02-29", taskIds: ["a", "b"] }],
    dependencies: [
      { before: "a", after: "b" },
      { before: "b", after: "c" },
    ],
  };
  const view = projectPlanFor(saved, visible);
  assert.deepEqual(view.dependencies, []);
  assert.deepEqual(view.milestones[0].taskIds, ["a"]);
  const update = preparePlan({ ...view, objective: "Launch" }, visible, saved);
  assert.deepEqual(update.milestones, saved.milestones);
  assert.deepEqual(view.baselines, []);
  assert.deepEqual(update.baselines, saved.baselines);
  const invalid = (start: string, end: string) =>
    preparePlan({ ...view, baselines: [{ taskId: "a", start, end }] }, visible);
  assert.throws(() => invalid("2027-02-29", "2027-03-01"));
  assert.throws(() => invalid("2027-03-02", "2027-03-01"));
  assert.deepEqual(update.dependencies, saved.dependencies);
  assert.throws(() => preparePlan({ ...view, dependencies: [{ before: "c", after: "a" }] }, visible, saved));
  assert.throws(() => preparePlan({ ...view, milestones: [] }, visible, saved));
  assert.throws(() => preparePlan({ ...view, milestones: [{ ...view.milestones[0], date: "2027-02-29" }] }, visible));
});

test("a deep task chain and a cycle through its tail are checked without stack recursion", () => {
  const rows = Array.from({ length: 10000 }, (_, index) => task(String(index)));
  const dependencies = rows.slice(1).map((row, i) => ({ before: rows[i].resourceId, after: row.resourceId }));
  assert.equal(preparePlan({ milestones: [], dependencies }, rows).dependencies.length, 9999);
  dependencies.push({ before: "9999", after: "0" });
  assert.throws(() => preparePlan({ milestones: [], dependencies }, rows), /cannot depend on itself/);
});

test("discussion links and featured dates require both authorized resources and survive an unrelated edit", () => {
  const event = { ...task("review"), resourceType: "calendar.event" };
  const room = { ...task("call"), resourceType: "meet.meeting" };
  const rows = [task("work"), event, room];
  const plan: ProjectPlan = {
    milestones: [],
    dependencies: [],
    featuredEvents: ["review"],
    discussions: [
      { taskId: "work", type: "calendar.event", id: "review" },
      { taskId: "work", type: "meet.meeting", id: "call" },
    ],
  };
  const saved = preparePlan(plan, rows);
  const partial = projectPlanFor(saved, [task("work")]);
  assert.deepEqual(partial.discussions, []);
  assert.deepEqual(partial.featuredEvents, []);
  assert.deepEqual(projectPlanFor(saved, [event, room]).discussions, []);
  assert.deepEqual(preparePlan(partial, [task("work")], saved), saved);
  assert.throws(() => preparePlan(plan, [task("work"), event]));
  assert.throws(() => preparePlan({ ...plan, featuredEvents: ["call"] }, rows));
});

test("work rows, file references and hidden predecessor data stay private through edits", () => {
  const plan: ProjectPlan = {
    milestones: [],
    dependencies: [],
    work: {
      views: [],
      stages: [{ id: "review", name: "Review", color: "purple" }],
      fields: [
        { id: "budget", name: "Budget", kind: "number", options: [] },
        { id: "asset", name: "Asset", kind: "file", options: [] },
      ],
      rows: [
        { taskId: "a", stage: "review", values: [{ fieldId: "asset", values: ["secret"] }] },
        { taskId: "private", values: [{ fieldId: "budget", values: ["50"] }] },
      ],
    },
  };
  const bindings = [task("a"), task("private"), { ...task("secret"), resourceType: "drive.file" }];
  const stored = preparePlan(plan, bindings);
  const visible = projectPlanFor(stored, [task("a")]);
  assert.doesNotMatch(JSON.stringify(visible), /private|secret|50/);
  assert.deepEqual(preparePlan(visible, [task("a")], stored).work, stored.work);
  assert.equal(preparePlan({ dependencies: [], milestones: [] }, bindings, stored).work, stored.work);
  assert.throws(() => preparePlan(plan, [task("a")], stored));
  const row = visible.work!.rows[0];
  row.values.push({ fieldId: "budget", values: ["NaN"] });
  assert.throws(() => preparePlan(visible, [task("a")], stored));
  row.values[0].values = ["0"];
  row.stage = "missing";
  assert.throws(() => preparePlan(visible, [task("a")], stored));
});

test("project types validate defaults, typed values, membership and a multi-column view together", () => {
  const plan: ProjectPlan = {
    milestones: [],
    dependencies: [],
    work: {
      stages: [],
      fields: [
        { id: "score", name: "Progress", kind: "percent", required: true, defaults: ["0"], options: [] },
        { id: "cost", name: "Cost", kind: "currency", currency: "EUR", options: [] },
        { id: "window", name: "Window", kind: "range", options: [] },
        { id: "people", name: "Reviewers", kind: "people", options: [] },
        {
          id: "tags",
          name: "Tags",
          kind: "multiple",
          options: [
            { id: "a", name: "Engineering", color: "blue" },
            { id: "b", name: "Quality", color: "purple" },
          ],
        },
        { id: "page", name: "Page", kind: "url", options: [] },
        { id: "checked", name: "Reviewed", kind: "checkbox", options: [] },
      ],
      rows: [
        {
          taskId: "launch",
          priority: "high",
          values: [
            { fieldId: "score", values: ["80"] },
            { fieldId: "cost", values: ["0.01"] },
            { fieldId: "window", values: ["2028-02-29", "2028-03-01"] },
            { fieldId: "people", values: ["ada", "bob"] },
            { fieldId: "tags", values: ["a", "b"] },
            { fieldId: "page", values: ["https://example.test/"] },
            { fieldId: "checked", values: ["1"] },
          ],
        },
      ],
      defaultView: "mine",
      views: [
        {
          id: "mine",
          name: "My open work",
          layout: "board",
          query: "",
          scope: "open",
          group: "priority",
          any: false,
          filters: [{ field: "owner", op: "is", value: "@me" }],
          hidden: [],
          columns: [
            { field: "score", pinned: true },
            { field: "cost", width: 150 },
          ],
          sorts: [
            { field: "score", desc: true },
            { field: "cost", desc: false },
          ],
        },
      ],
    },
  };
  const check = (input: ProjectPlan) => preparePlan(input, [task("launch")], undefined, new Set(["ada", "bob"]));
  assert.deepEqual(check(plan).work, plan.work);
  for (const [index, values] of [
    [0, ["101"]],
    [0, []],
    [1, ["Infinity"]],
    [2, ["2028-04-01", "2028-02-01"]],
    [2, ["2027-02-29", "2028-02-29"]],
    [3, ["eve"]],
    [4, ["b", "b"]],
    [4, ["unknown"]],
    [5, ["data:,test"]],
    [6, ["true"]],
  ] as const) {
    const copy = structuredClone(plan);
    copy.work!.rows[0].values[index].values = [...values];
    assert.throws(() => check(copy), { code: "invalid_input" });
  }
  const stale = structuredClone(plan);
  stale.work!.defaultView = "missing";
  assert.throws(() => check(stale), { code: "invalid_input" });
});
test("new pins make earlier approvals historical without invalidating the saved evidence", () => {
  const pin = { ...task("contract"), resourceType: "drive.file", pinnedRevision: "collab:4", pinnedNativeRevision: 4 };
  const original = { contentRevision: 101, note: "collab:4 · first draft" };
  const revised = { contentRevision: 102, note: "collab:5" };
  const pins = [pin, { ...pin, pinnedRevision: "collab:5", pinnedNativeRevision: 5 }];
  assert.ok(matchesProjectVersion([pin], original, true));
  assert.ok(matchesProjectVersion(pins, original, false));
  assert.equal(matchesProjectVersion(pins, original, true), false);
  assert.ok(matchesProjectVersion(pins, revised, true));
  const files = [100, 200].map((stamp) => ({ ...pin, pinnedRevision: String(stamp), pinnedNativeRevision: null }));
  assert.equal(matchesProjectVersion(files, { contentRevision: 100 }, true), false);
  assert.ok(matchesProjectVersion(files, { contentRevision: 200 }, true));
});

test("editing a visible row preserves interleaved rules on restricted tasks", () => {
  const plan: ProjectPlan = {
    milestones: [],
    dependencies: [],
    work: {
      rows: [],
      views: [],
      fields: [],
      stages: [{ id: "qa", name: "QA", color: "blue" }],
      gates: ["hidden", "public"].map((taskId) => ({ stage: "qa", dependencies: true, taskId })),
    },
  };
  const visible = [task("public")];
  const patch = projectPlanFor(plan, visible);
  assert.equal(patch.work?.gates?.length, 1);
  assert.deepEqual(preparePlan(patch, visible, plan).work?.gates, plan.work?.gates);
});
