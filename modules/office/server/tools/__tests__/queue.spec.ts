import assert from "node:assert/strict";
import { test } from "node:test";
import { setImmediate as nextTurn } from "node:timers/promises";
import { createTasks } from "@open-workspace/server-core/tasks";
import { memoryTasks } from "@open-workspace/server-core/tasks/memory";
import { waitForTask } from "../queue.ts";

test("stopping a minutes poll leaves the queued document available to the next worker", async () => {
  const tasks = createTasks({ repository: memoryTasks() });
  tasks.defineQueue({
    name: "documents",
    concurrency: 1,
    organizationShare: 1,
    maxWaiting: 10,
    maxWaitingPerOrganization: 10,
    timeoutMs: 1000,
  });
  tasks.define({
    kind: "office.minutes.create",
    description: "File meeting minutes",
    queue: "documents",
    async run() {
      return { file: "notes" };
    },
  });
  const task = await tasks.enqueue(
    "office.minutes.create",
    {},
    {
      workspace: "default",
      actor: { id: "ada", name: "Ada", kind: "person" },
      scopes: ["read", "write"],
      channel: "http",
      requestId: "file-minutes",
    },
  );
  const caller = new AbortController();
  const stopped = assert.rejects(waitForTask(tasks, task.id, caller.signal), { name: "AbortError" });
  await nextTurn();
  caller.abort();
  await tasks.tick();
  await tasks.idle();
  await stopped;
  const result = await waitForTask(tasks, task.id);
  assert.equal(result.state, "done");
  assert.deepEqual(result.output, { file: "notes" });
});
