import assert from "node:assert/strict";
import { test } from "node:test";
import { automationRepositoryContract } from "@open-workspace/automation-server/testing";
import { calendarRepositoryContract } from "@open-workspace/calendar-server/testing";
import { copilotRepositoryContract } from "@open-workspace/copilot-server/testing";
import { SYSTEM_ACTOR } from "@open-workspace/core/context";
import type { ExecutionContext } from "@open-workspace/core/context";
import { modelsRepositoryContract, voiceAuditContract } from "@open-workspace/models-server/testing";
import { regionRepositoryContract } from "@open-workspace/region-server/testing";
import { outboxContract } from "@open-workspace/server-core/events/testing";
import { requestRepositoryContract } from "@open-workspace/server-core/requests/testing";
import { createTasks } from "@open-workspace/server-core/tasks";
import { taskRepositoryContract } from "@open-workspace/server-core/tasks/testing";
import { auditContract, idempotencyContract } from "@open-workspace/server-core/work/testing";
import { openTestDatabase } from "../testing/sqlite.ts";
import { sqliteAutomation } from "./automation.ts";
import { sqliteCalendar } from "./calendar.ts";
import { sqliteCopilot } from "./copilot.ts";
import { sqliteModels } from "./models.ts";
import { sqliteRegions } from "./region.ts";
import { sqliteAudit, sqliteIdempotency, sqliteOutbox, sqliteRequests, sqliteTasks } from "./work.ts";

/* The platform's stores in SQLite keep the contracts their memory stores keep. */
function database() {
  const opened = openTestDatabase("workspace-work-");
  // The tests' organizations.
  opened.exec(
    "INSERT INTO workspaces (id, name, join_policy, created_at, created_by) VALUES ('other', 'Other', 'invitation', 1, 'system')",
  );
  return opened;
}

taskRepositoryContract("sqlite", () => sqliteTasks(database()));

test("sqlite: outbox deliveries share capacity checks, deduplicate replays and roll back the whole page", async () => {
  const repository = sqliteTasks(database());
  const tasks = createTasks({ repository, now: () => 1000 });
  tasks.defineQueue({
    name: "events",
    concurrency: 1,
    organizationShare: 1,
    maxWaiting: 3,
    maxWaitingPerOrganization: 2,
    timeoutMs: 5000,
  });
  const kind = "workspace.event.deliver";
  tasks.define({ kind, queue: "events", description: "Deliver a test event.", async run() {} });
  const delivery = (workspace: string, key: string) => {
    const context: ExecutionContext = {
      workspace,
      actor: SYSTEM_ACTOR,
      scopes: [],
      channel: "automation",
      requestId: key,
    };
    return { context, key, input: { event: key, subscriber: "test" } };
  };
  const first = delivery("default", "a");
  const second = delivery("default", "b");
  const other = delivery("other", "a");
  assert.ok(tasks.enqueueDeliveries);
  await tasks.enqueueDeliveries(kind, [first, first, second]);
  assert.deepEqual(await repository.due("events", 1000, 10, ["default"]), []);
  await assert.rejects(tasks.enqueueDeliveries(kind, [other, delivery("default", "c")]), { code: "rate_limited" });
  assert.equal(await repository.waiting("events", "other"), 0);
  await tasks.enqueueDeliveries(kind, [first, other]);
  await tasks.enqueueDeliveries(kind, [first, second, other]);
  await assert.rejects(tasks.enqueueDeliveries(kind, [first, delivery("other", "b")]), { code: "rate_limited" });
  assert.equal(await repository.waiting("events"), 3);
  assert.equal(await repository.waiting("events", "other"), 1);
  assert.deepEqual(
    (await repository.due("events", 1000, 10, ["default"])).map((task) => task.workspace),
    ["other"],
  );
  assert.equal((await repository.due("events", 1000, 10, ["other"])).length, 2);
});

requestRepositoryContract("sqlite", () => sqliteRequests(database()));
outboxContract("sqlite", () => sqliteOutbox(database()));
auditContract("sqlite", () => sqliteAudit(database()));
idempotencyContract("sqlite", () => sqliteIdempotency(database()));

test("sqlite: the events and audit records of one person are sought by person, not read among everyone's", async (context) => {
  const opened = database();
  const prepare = context.mock.method(opened, "prepare");
  const period = { workspace: "default", limit: 500 };
  const planOf = (values: unknown[]) => {
    const sql = String(prepare.mock.calls.at(-1)!.arguments[0]);
    return (opened.prepare("EXPLAIN QUERY PLAN " + sql).all(...values) as { detail: string }[])
      .map((row) => row.detail)
      .join("\n");
  };
  await sqliteOutbox(opened).list({
    ...period,
    actorId: "ada",
    since: 1,
    until: 9,
    reader: { id: "ada", kind: "person" },
  });
  assert.match(
    planOf(["default", 1, 9, "ada", "ada", 500]),
    /SEARCH outbox USING INDEX outbox_actor \(workspace_id=\? AND <expr>=\?\)/,
  );
  await sqliteAudit(opened).list({ ...period, actor: "ada", outcome: "done", from: 1, to: 9 });
  assert.match(
    planOf(["default", "ada", "done", 1, 9, 500]),
    /SEARCH audit_log USING INDEX audit_log_actor \(workspace_id=\? AND actor_id=\?\)/,
  );
  // A period without a person is still found by time.
  await sqliteAudit(opened).list({ ...period, from: 1, to: 9 });
  assert.match(planOf(["default", 1, 9, 500]), /audit_log_at/);
});
automationRepositoryContract("sqlite", () => sqliteAutomation(database()));
calendarRepositoryContract("sqlite", () => sqliteCalendar(database()));
regionRepositoryContract("sqlite", () => sqliteRegions(database()));
voiceAuditContract("sqlite", () => sqliteAudit(database()));
modelsRepositoryContract("sqlite", () => sqliteModels(database()));
copilotRepositoryContract("sqlite", () => sqliteCopilot(database()));
