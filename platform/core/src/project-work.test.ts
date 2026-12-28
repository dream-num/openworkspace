import assert from "node:assert/strict";
import { test } from "node:test";
import { isProjectContentChange, PROJECT_EVENTS } from "./projects.ts";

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
