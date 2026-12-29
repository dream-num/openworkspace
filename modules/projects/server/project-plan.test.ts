import assert from "node:assert/strict";
import { test } from "node:test";
import { workRelations } from "@open-workspace/core/projects";
import type { ProjectPlan } from "@open-workspace/core/projects";
import { matchesProjectVersion, preparePlan, projectPlanFor, projectPlanWhere } from "./project-plan.ts";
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
  const grouped = structuredClone(plan);
  const view = grouped.work!.views[0];
  view.layout = "list";
  view.columnNames = [{ field: "due", name: "Delivery" }];
  assert.deepEqual(check(grouped).work, grouped.work);
  for (const names of [
    [{ field: "missing", name: "Obsolete" }],
    [{ field: "state", name: "   " }],
    [
      { field: "due", name: "Review" },
      { field: "due", name: "Delivery" },
    ],
    [
      { field: "state", name: "Review" },
      { field: "due", name: "review" },
    ],
  ]) {
    view.columnNames = names;
    assert.throws(() => check(grouped), { code: "invalid_input" });
  }
  view.columnNames = [{ field: "checked", name: "Signed off" }];
  view.subgroups = ["stage", "checked"];
  assert.deepEqual(check(grouped).work, grouped.work);
  view.subgroups = ["stage", "checked", "state", "owner"];
  assert.deepEqual(check(grouped).work, grouped.work);
  for (const fields of [[...view.subgroups, "parentTask"], ["stage", "stage"], ["priority"], ["score"], ["missing"]]) {
    view.subgroups = fields;
    assert.throws(() => check(grouped), { code: "invalid_input" });
  }
  view.group = "";
  view.subgroups = ["stage"];
  assert.throws(() => check(grouped), { code: "invalid_input" });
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

test("only readable project relationships contribute to lookups and rollups, and hidden edges survive an edit", () => {
  const plan: ProjectPlan = {
    milestones: [],
    dependencies: [],
    work: {
      stages: [],
      views: [
        {
          id: "tree",
          name: "Parents",
          layout: "board",
          group: "parentTask",
          query: "",
          scope: "",
          any: false,
          filters: [],
          sorts: [],
          columns: [],
          hidden: ["b", "private"],
        },
      ],
      fields: [
        { id: "points", name: "Points", kind: "number", options: [] },
        { id: "links", name: "Links", kind: "relation", options: [] },
        { id: "estimate", name: "Estimate", kind: "lookup", operand: "parentTask", sourceField: "points", options: [] },
        {
          id: "sum",
          name: "Total",
          kind: "rollup",
          operand: "links",
          operation: "sum",
          sourceField: "points",
          options: [],
        },
      ],
      rows: [
        { taskId: "a", parentTask: "private", values: [{ fieldId: "links", values: ["private", "b"] }] },
        { taskId: "private", values: [{ fieldId: "points", values: ["30"] }] },
        { taskId: "b", values: [{ fieldId: "points", values: ["5"] }] },
      ],
    },
  };
  const all = [task("a"), task("b"), task("private")];
  const visible = all.slice(0, 2);
  const stored = preparePlan(plan, all);
  const view = projectPlanFor(stored, visible);
  assert.equal(JSON.stringify(view).includes("private"), false);
  assert.deepEqual(view.work!.views[0].hidden, ["b"]);
  view.work!.views[0].hidden = [];
  const projected = workRelations(view.work!);
  assert.deepEqual(projected.values("a", "estimate"), []);
  assert.deepEqual(projected.values("a", "sum"), ["5"]);
  view.work!.rows[0].priority = "high";
  const merged = preparePlan(view, visible, stored);
  assert.deepEqual(merged.work!.views[0].hidden, ["private"]);
  const many = Array.from({ length: 100 }, (_, index) => "parent-" + index);
  view.work!.views[0].hidden = many;
  assert.throws(() => preparePlan(view, [...visible, ...many.map(task)], stored));
  view.work!.views[0].hidden = [];
  assert.deepEqual(projectPlanWhere(merged, (id) => id !== "private").work!.views[0].hidden, []);
  const complete = workRelations(merged.work!);
  assert.deepEqual(complete.values("a", "sum"), ["35"]);
  assert.deepEqual(complete.values("a", "estimate"), ["30"]);
  assert.equal(complete.rows.get("a")?.priority, "high");
  view.work!.rows[0].parentTask = "b";
  assert.throws(() => preparePlan(view, visible, stored));
  view.work!.rows[0].parentTask = "private";
  assert.throws(() => preparePlan(view, visible, stored));
});

test("a project hierarchy has no cycles and calculations cannot be stored or chained", () => {
  const visible = [task("a"), task("b")];
  const plan: ProjectPlan = {
    milestones: [],
    dependencies: [],
    work: {
      stages: [],
      views: [],
      fields: [
        { id: "cost", name: "Cost", kind: "number", options: [] },
        {
          id: "total",
          name: "Total",
          kind: "rollup",
          operand: "children",
          operation: "average",
          sourceField: "cost",
          options: [],
        },
      ],
      rows: [
        { taskId: "a", parentTask: "b", values: [{ fieldId: "cost", values: ["9"] }] },
        { taskId: "b", values: [] },
      ],
    },
  };
  const work = plan.work!;
  assert.deepEqual(workRelations(preparePlan(plan, visible).work!).values("b", "total"), ["9"]);
  work.rows[1].parentTask = "a";
  assert.throws(() => preparePlan(plan, visible));
  delete work.rows[1].parentTask;
  work.rows[1].values = [{ fieldId: "total", values: ["0"] }];
  assert.throws(() => preparePlan(plan, visible));
  work.rows[1].values = [];
  work.fields[1].sourceField = "total";
  assert.throws(() => preparePlan(plan, visible));
});

test("new task columns leave earlier custom fields, saved views and rules editable", () => {
  const ids = ["parentTask", "children", "completedAt", "custom:parentTask"];
  const stored: ProjectPlan = {
    milestones: [],
    dependencies: [],
    work: {
      stages: [],
      fields: ids.map((id) => ({ id, name: id, kind: "text", options: [] })),
      rows: ["a", "other"].map((taskId) => ({
        taskId,
        values: ids.map((fieldId) => ({ fieldId, values: [fieldId] })),
      })),
      views: [
        {
          id: "team",
          name: "Team",
          layout: "list",
          group: "",
          query: "",
          scope: "",
          any: false,
          hidden: [],
          columns: ids.map((field) => ({ field })),
          filters: [{ field: "children", op: "is", value: "children" }],
          sorts: [{ field: "completedAt", desc: false }],
        },
      ],
      gates: [{ stage: "qa", required: ["parentTask"] }],
    },
  };
  const visible = [task("a")];
  const view = projectPlanFor(stored, visible);
  const keys = ["custom:parentTask:2", "custom:children", "custom:completedAt", "custom:parentTask"];
  assert.deepEqual(
    view.work!.fields.map((f) => f.id),
    keys,
  );
  assert.deepEqual(
    view.work!.views[0].columns.map((c) => c.field),
    keys,
  );
  assert.equal(view.work!.views[0].filters[0].field, keys[1]);
  assert.equal(view.work!.views[0].sorts[0].field, keys[2]);
  assert.deepEqual(view.work!.gates?.[0].required, [keys[0]]);
  view.work!.rows[0].priority = "high";
  const saved = preparePlan(view, visible, stored);
  for (const row of saved.work!.rows) {
    assert.deepEqual(
      row.values.map((c) => c.fieldId),
      keys,
    );
    assert.deepEqual(
      row.values.flatMap((c) => c.values),
      ids,
    );
  }
  assert.deepEqual(projectPlanFor(saved, visible).work, view.work);
});
