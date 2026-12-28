import assert from "node:assert/strict";
import { test } from "node:test";
import { defaultProjectWork, projectProgressFacts } from "./projects.ts";
import type { GoalBinding, ProjectTaskSchedule } from "./projects.ts";

test("progress counts visible tasks once and separates total completions from completions since sharing", () => {
  const at = "2026-12-27T09:00:00Z";
  const task = (id: string, taskSchedule?: ProjectTaskSchedule): GoalBinding => ({
    id,
    projectId: "project",
    resource: { workspace: "ws", type: "todos.item", id },
    title: "Private title",
    bindingRole: "supporting",
    addedBy: "owner",
    addedAt: at,
    taskSchedule,
  });
  const bindings = [
    task("before", { state: "done", overdue: false, completedAt: "2026-12-27T16:30:00+08:00" }),
    task("at", { state: "done", overdue: true, completedAt: at }),
    task("after", { state: "done", overdue: false, completedAt: "2026-12-27T09:01:00Z" }),
    task("late", { state: "open", overdue: true }),
    task("late", { state: "open", overdue: true }),
    task("waiting", { state: "pending", overdue: false }),
    task("removed", { state: "dismissed", overdue: true }),
    task("unavailable"),
  ];
  assert.deepEqual(projectProgressFacts({ bindings }), {
    completed: 3,
    open: 2,
    overdue: 1,
    finished: 3,
    submitted: 0,
    waiting: 0,
    highPriorityOpen: 0,
    parentsWithOpenChildren: 0,
    firstShare: true,
  });
  assert.deepEqual(
    projectProgressFacts({
      bindings,
      plan: {
        milestones: [],
        dependencies: [
          { before: "late", after: "waiting" },
          { before: "unavailable", after: "late" },
          { before: "before", after: "late" },
          { before: "late", after: "removed" },
        ],
        work: {
          ...defaultProjectWork(),
          rows: [
            { taskId: "late", priority: "high", values: [] },
            { taskId: "waiting", parentTask: "late", values: [] },
            { taskId: "unavailable", parentTask: "waiting", priority: "high", values: [] },
            { taskId: "after", parentTask: "waiting", priority: "high", values: [] },
          ],
        },
      },
      progress: {
        version: 1,
        updates: [{ id: "update", at, text: "Shared text", author: "owner", health: "onTrack" }],
        pending: ["one", "two"].map((author) => ({ at, author, taskId: "late", message: "private-message" })),
      },
    }),
    {
      completed: 3,
      open: 2,
      overdue: 1,
      finished: 1,
      submitted: 1,
      waiting: 1,
      highPriorityOpen: 1,
      parentsWithOpenChildren: 1,
      firstShare: false,
    },
  );
});
