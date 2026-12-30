import assert from "node:assert/strict";
import { test } from "node:test";
import { SYSTEM_ACTOR } from "@open-workspace/core/context";
import type { ExecutionContext } from "@open-workspace/core/context";
import { WorkspaceError } from "@open-workspace/core/errors";
import { spaceTodoListId } from "@open-workspace/core/space-todos";
import { deriveContext } from "@open-workspace/intl/context";
import { createTimeService, fixedClock, instant } from "@open-workspace/intl/time";
import type { Authorization, Placement } from "@open-workspace/server-core/authorization";
import type { Events } from "@open-workspace/server-core/events";
import type { LocalizationService } from "@open-workspace/server-core/localization";
import type { Notifications } from "@open-workspace/server-core/notifications";
import { memoryTodos } from "./memory.ts";
import { todoService } from "./service.ts";

const person = (id: string): ExecutionContext => ({
  workspace: "default",
  role: "member",
  actor: { id, name: id, kind: "person" },
  scopes: ["read", "write"],
  channel: "http",
  requestId: `req-${id}`,
});

test("ensureSpaceList recovers when a different member retries after a partial version-0 bootstrap", async () => {
  const repository = memoryTodos();
  const resolvers = new Map<
    string,
    { resolve(workspace: string, ids: string[], context: ExecutionContext): Promise<Map<string, Placement>> }
  >();
  const grants: { actor: string; resourceId: string; subject: { kind: string; id: string }; role: string }[] = [];
  let failNextGrant = true;

  const authorization = {
    register(entry: {
      type: string;
      resolve(workspace: string, ids: string[], context: ExecutionContext): Promise<Map<string, Placement>>;
    }) {
      resolvers.set(entry.type, entry);
    },
    async grant(
      context: ExecutionContext,
      resource: { workspace: string; type: string; id: string },
      subject: { kind: string; id: string },
      role: string,
    ) {
      const resolver = resolvers.get(resource.type);
      const placed = resolver
        ? (await resolver.resolve(resource.workspace, [resource.id], context)).get(resource.id)
        : undefined;
      if (!placed || placed.boundary || placed.owner !== context.actor.id) {
        throw new WorkspaceError("forbidden", "Only the unsealed list owner may grant access.");
      }
      if (failNextGrant) {
        failNextGrant = false;
        throw new WorkspaceError("unavailable", "Transient grant failure during bootstrap.");
      }
      grants.push({ actor: context.actor.id, resourceId: resource.id, subject, role });
    },
    async check() {
      return { role: "editor" as const };
    },
    async sharedWith() {
      return [];
    },
    async access() {
      return { grants: [] };
    },
    async revoke() {},
    async forget() {},
  } as unknown as Authorization;

  const events = { publish: async () => undefined } as unknown as Events;
  const service = todoService({ repository, events, time: createTimeService(), authorization });

  // First caller ("alice") persists version 0 with owner "alice", then grant fails transiently.
  await assert.rejects(
    service.spaceTodos.ensureSpaceList(person("alice"), "space-1", "Engineering"),
    (error: WorkspaceError) => error.code === "unavailable",
  );
  const partial = await repository.list("default", spaceTodoListId("space-1"));
  assert.equal(partial?.version, 0);
  assert.equal(partial?.owner, "alice");

  // A different member ("bob") retries: grant must run as persisted owner "alice" and finish bootstrap cleanly.
  const ensured = await service.spaceTodos.ensureSpaceList(person("bob"), "space-1", "Engineering");
  assert.equal(ensured.id, spaceTodoListId("space-1"));
  assert.equal(ensured.title, "Engineering");
  assert.equal(grants.length, 1);
  assert.equal(grants[0].actor, "alice");
  assert.deepEqual(grants[0].subject, { kind: "chat.conversation", id: "space-1" });
  const sealed = await repository.list("default", spaceTodoListId("space-1"));
  assert.equal(sealed?.version, 1);
});

test("ensureSpaceList succeeds when a concurrent caller finishes sealing version 1 mid-grant", async () => {
  const repository = memoryTodos();
  let raced = false;

  const authorization = {
    register() {},
    async grant(_context: ExecutionContext, resource: { workspace: string; type: string; id: string }) {
      if (!raced) {
        raced = true;
        // Simulate another concurrent caller sealing version 1 before this grant ran.
        const existing = await repository.list(resource.workspace, resource.id);
        if (existing) await repository.putList({ ...existing, version: 1, updatedAt: Date.now() });
        throw new WorkspaceError("forbidden", "Boundary already sealed.");
      }
    },
    async check() {
      return { role: "editor" as const };
    },
    async sharedWith() {
      return [];
    },
    async access() {
      return { grants: [] };
    },
    async revoke() {},
    async forget() {},
  } as unknown as Authorization;

  const events = { publish: async () => undefined } as unknown as Events;
  const service = todoService({ repository, events, time: createTimeService(), authorization });

  const ensured = await service.spaceTodos.ensureSpaceList(person("bob"), "space-race", "Launch");
  assert.equal(ensured.id, spaceTodoListId("space-race"));
  assert.equal(ensured.title, "Launch");
  assert.equal((await repository.list("default", spaceTodoListId("space-race")))?.version, 1);
});

test("Part T sweepDueAttention surfaces due-today & overdue tasks with idempotent keys and P0 for process deadlines", async () => {
  const repository = memoryTodos();
  const seenKeys = new Set<string>();
  const delivered: Array<{ key: string; level?: string; recipients: string[] }> = [];
  const notifications = {
    catalog() {},
    async notify(_ctx: ExecutionContext, req: { key: string; recipients: string[]; attention?: { level?: string } }) {
      if (seenKeys.has(req.key)) return { told: [] };
      seenKeys.add(req.key);
      delivered.push({ key: req.key, level: req.attention?.level, recipients: req.recipients });
      return { told: req.recipients };
    },
    async withdraw() {},
  };
  const clockMs = Date.UTC(2026, 10, 24, 10, 0, 0);
  const clock = fixedClock(instant(clockMs));
  const time = createTimeService({ clock });
  const events = { publish: async () => undefined } as unknown as Events;
  const service = todoService({
    repository,
    events,
    time,
    notifications: notifications as unknown as Notifications,
  });

  await repository.putTodo({
    id: "t-due",
    workspace: "default",
    list: "primary:ada",
    owner: "ada",
    title: "Due today",
    state: "open",
    due: { date: "2026-11-24", time: "11:00", timeZone: "UTC" },
    busy: false,
    starred: false,
    position: 0,
    related: [],
    membersCanEdit: false,
    createdBy: { kind: "person", id: "ada" },
    version: 1,
    createdAt: clockMs,
    updatedAt: clockMs,
  });
  await repository.putTodo({
    id: "t-approval",
    workspace: "default",
    list: "primary:ada",
    owner: "ada",
    title: "Approval SLA",
    state: "open",
    due: { date: "2026-11-23" },
    busy: false,
    starred: false,
    position: 1,
    related: [],
    membersCanEdit: false,
    source: { type: "approvals.request", id: "apr-1" },
    createdBy: { kind: "app", id: "approvals" },
    version: 1,
    createdAt: clockMs,
    updatedAt: clockMs,
  });
  await repository.putTodo({
    id: "t-future",
    workspace: "default",
    list: "primary:ada",
    owner: "ada",
    title: "Next week",
    state: "open",
    due: { date: "2026-12-01" },
    busy: false,
    starred: false,
    position: 2,
    related: [],
    membersCanEdit: false,
    createdBy: { kind: "person", id: "ada" },
    version: 1,
    createdAt: clockMs,
    updatedAt: clockMs,
  });

  const future = (await repository.todo("default", "t-due"))!;
  for (let i = 0; i < 501; i++) {
    await repository.putTodo({ ...future, id: "ahead-" + i, due: { date: "2099-01-01" } });
  }
  const first = await service.sweepDueAttention("default");
  assert.equal(first.checked, 504);
  assert.equal(first.notified, 2);
  assert.deepEqual(
    delivered.map((d) => ({ key: d.key, level: d.level })),
    [
      { key: "todos:t-approval:overdue:2026-11-23", level: "P0" },
      { key: "todos:t-due:due:2026-11-24", level: "P1" },
    ],
  );
  // Repeating the sweep on the same day is strictly idempotent.
  const second = await service.sweepDueAttention("default");
  assert.equal(second.notified, 0);
  clock.advance(86_400_000);
  assert.equal((await service.sweepDueAttention("default")).notified, 1);
  assert.equal(delivered.at(-1)?.key, "todos:t-due:overdue:2026-11-24");
  const late = await service.remind({ item: "t-due", at: Date.UTC(2026, 10, 24, 11) }, person("ada"));
  assert.deepEqual(late.told, []);
  clock.advance(4 * 86_400_000);
  assert.equal((await service.sweepDueAttention("default")).notified, 0);
});

test("approval reminders follow a moved deadline, completion retries and reassignment to the same approver", async () => {
  const keys = new Set<string>();
  const closed: string[] = [];
  const repository = memoryTodos();
  const dueAt = Date.UTC(2026, 10, 24, 10);
  const service = todoService({
    repository,
    events: { publish: async () => undefined } as unknown as Events,
    time: createTimeService({ clock: fixedClock(instant(dueAt)) }),
    notifications: {
      async notify(_ctx: ExecutionContext, input: { key: string; recipients: string[] }) {
        if (keys.has(input.key)) return { told: [] };
        keys.add(input.key);
        return { told: input.recipients };
      },
      async resolveDecision(
        _ctx: ExecutionContext,
        user: string,
        kind: string,
        resource: { id: string },
        action: string,
      ) {
        closed.push([user, kind, resource.id, action].join("/"));
      },
    } as unknown as Notifications,
  });
  const { upsertApprovalTodo, completeApprovalTodo } = service.approvalTodos;
  const assign = (date: number) =>
    upsertApprovalTodo(person("bob"), {
      approvalId: "review",
      assigneeId: "ada",
      title: "Review",
      dueAt: date,
    });
  const id = "approval:review:ada";
  await assign(dueAt);
  await assign(dueAt - 86_400_000);
  await assign(dueAt - 86_400_000);
  assert.equal((await service.sweepDueAttention("default")).notified, 0);
  assert.deepEqual(closed, [`ada/todos.task.due/${id}/superseded`]);
  await completeApprovalTodo("default", "ada", "review");
  const done = await repository.todo("default", id);
  assert.equal(done?.state, "done");
  await completeApprovalTodo("default", "ada", "review");
  assert.deepEqual(await repository.todo("default", id), done);
  assert.deepEqual(closed.slice(1), Array(2).fill(`ada/todos.task.due/${id}/complete`));
  await assign(dueAt);
  assert.equal(keys.size, 3);
});

test("an approval completed while a due sweep is preparing or sending cannot leave a new reminder", async () => {
  for (const stage of ["localize", "send"]) {
    const clock = fixedClock(instant(Date.UTC(2026, 10, 23, 10)));
    const sent: string[] = [];
    const withdrawn: string[] = [];
    let finish: (() => Promise<void>) | undefined;
    const service = todoService({
      repository: memoryTodos(),
      events: { publish: async () => undefined } as unknown as Events,
      time: createTimeService({ clock }),
      localization: {
        async resolve() {
          if (stage === "localize") await finish?.();
          return deriveContext({ uiLocale: "en-US", formatLocale: "en-US", timeZone: "UTC" }).context;
        },
      } as unknown as LocalizationService,
      notifications: {
        async notify(_context: ExecutionContext, request: { key: string; recipients: string[] }) {
          if (stage === "send") await finish?.();
          sent.push(request.key);
          return { told: request.recipients };
        },
        async withdraw(_context: ExecutionContext, key: string) {
          withdrawn.push(key);
        },
      } as unknown as Notifications,
    });
    await service.approvalTodos.upsertApprovalTodo(person("bob"), {
      assigneeId: "ada",
      approvalId: "review",
      title: "Review",
      dueAt: Date.UTC(2026, 10, 24, 10),
    });
    clock.advance(2 * 86_400_000);
    finish = () => service.approvalTodos.completeApprovalTodo("default", "ada", "review");
    assert.equal((await service.sweepDueAttention("default")).notified, 0);
    assert.equal(sent.length, stage === "send" ? 1 : 0);
    assert.deepEqual(withdrawn, sent);
  }
});

test("a deadline's reminder and a missing to-do are told in the reader's language, and only the hint names a capability", async () => {
  const reading = (uiLocale: string) => deriveContext({ uiLocale, formatLocale: uiLocale, timeZone: "UTC" }).context;
  const repository = memoryTodos();
  const clockMs = Date.UTC(2026, 10, 24, 10);
  const told = new Map<string, unknown[]>();
  const service = todoService({
    repository,
    events: { publish: async () => undefined } as unknown as Events,
    time: createTimeService({ clock: fixedClock(instant(clockMs)) }),
    localization: {
      resolve: async ({ user }: { user?: string }) => reading(user === "lin" ? "zh-CN" : "en-US"),
    } as unknown as LocalizationService,
    notifications: {
      async notify(
        _context: ExecutionContext,
        input: {
          recipients: string[];
          attention: { levelReason: string; account: string; secondLevelLinks: { label: string }[] };
        },
      ) {
        const { levelReason, account, secondLevelLinks } = input.attention;
        told.set(input.recipients[0], [
          ...(told.get(input.recipients[0]) ?? []),
          [levelReason, account, secondLevelLinks[0].label],
        ]);
        return { told: input.recipients };
      },
      async resolveDecision() {},
    } as unknown as Notifications,
  });
  for (const owner of ["ada", "lin"])
    for (const [position, [title, date, process]] of (
      [
        ["Late", "2026-11-23"],
        ["Today", "2026-11-24"],
        ["Sign-off", "2026-11-24", true],
      ] as const
    ).entries()) {
      await repository.putTodo({
        id: `${owner}-${position}-${title}`,
        workspace: "default",
        list: `primary:${owner}`,
        owner,
        title,
        state: "open",
        due: { date },
        busy: false,
        starred: false,
        position,
        related: [],
        membersCanEdit: false,
        ...(process ? { source: { type: "approvals.request", id: "apr-1" } } : {}),
        createdBy: { kind: "person", id: owner },
        version: 1,
        createdAt: clockMs,
        updatedAt: clockMs,
      });
    }
  // The clock writes these: no request says which language their owner reads.
  await service.sweepDueAttention("default");
  assert.deepEqual(told.get("ada"), [
    ["Task overdue since 2026-11-23", 'Task "Late" is overdue (2026-11-23).', "Open in Tasks"],
    ["Task due today", 'Task "Today" is due today (2026-11-24).', "Open in Tasks"],
    ["Process deadline task due today or overdue", 'Task "Sign-off" is due today (2026-11-24).', "Open in Tasks"],
  ]);
  assert.deepEqual(told.get("lin"), [
    ["任务自 2026-11-23 起逾期", "任务「Late」已逾期（截止 2026-11-23）。", "在任务中打开"],
    ["任务今日到期", "任务「Today」今日到期（2026-11-24）。", "在任务中打开"],
    ["流程任务今日到期或已逾期", "任务「Sign-off」今日到期（2026-11-24）。", "在任务中打开"],
  ]);

  // The reminder before a time is a timer's as well, and names no language either.
  told.clear();
  const at = Date.UTC(2026, 10, 24, 11);
  const timer: ExecutionContext = {
    workspace: "default",
    actor: SYSTEM_ACTOR,
    scopes: [],
    channel: "automation",
    requestId: "reminder",
  };
  for (const owner of ["ada", "lin"])
    for (const id of [`${owner}-1-Today`, `${owner}-2-Sign-off`]) {
      await repository.putTodo({
        ...(await repository.todo("default", id))!,
        due: { date: "2026-11-24", time: "11:00", timeZone: "UTC" },
      });
      await service.remind({ item: id, at }, timer);
    }
  assert.deepEqual(told.get("ada"), [
    ["Task due reminder", 'Task "Today" is due soon.', "Open in Tasks"],
    ["Process deadline task reminder", 'Task "Sign-off" is due soon.', "Open in Tasks"],
  ]);
  assert.deepEqual(told.get("lin"), [
    ["任务到期提醒", "任务「Today」即将到期。", "在任务中打开"],
    ["流程任务截止提醒", "任务「Sign-off」即将到期。", "在任务中打开"],
  ]);

  const get = service.capabilities.find(({ definition }) => definition.id === "todos.item.get")!;
  const list = service.capabilities.find(({ definition }) => definition.id === "todos.item.create")!;
  for (const [uiLocale, item, noList] of [
    ["en-US", "There is no such to-do, or you cannot see it.", "There is no such list, or it is not shared with you."],
    ["zh-CN", "这项待办不存在，或者你无权查看。", "这个列表不存在，或者没有与你共享。"],
  ]) {
    const context = { ...person("ada"), localization: reading(uiLocale) };
    const refusal = async (call: () => unknown) => {
      const error = await Promise.resolve()
        .then(call)
        .then(
          () => assert.fail("not refused"),
          (error: WorkspaceError) => error,
        );
      return error.toBody();
    };
    assert.deepEqual(await refusal(() => get.run({ item: "ada-Nothing" }, context)), {
      code: "not_found",
      message: item,
      hint: "`todos.item.list` lists the to-dos you can see.",
      hintCapabilities: ["todos.item.list"],
    });
    assert.deepEqual(await refusal(() => list.run({ title: "Lost", list: "no-such-list" }, context)), {
      code: "not_found",
      message: noList,
      hint: "`todos.list.list` names your lists.",
      hintCapabilities: ["todos.list.list"],
    });
  }
});

test("a changed or reopened deadline gets one new card and deleting a parent or list closes its steps", async () => {
  const keys = new Set<string>();
  const open = new Set<string>();
  const notifications = {
    async notify(_context: ExecutionContext, input: { key: string; resource: { id: string }; recipients: string[] }) {
      if (keys.has(input.key)) return { told: [] };
      keys.add(input.key);
      assert.ok(!open.has(input.resource.id));
      open.add(input.resource.id);
      return { told: input.recipients };
    },
    async resolveDecision(_context: ExecutionContext, _owner: string, _kind: string, resource: { id: string }) {
      open.delete(resource.id);
    },
  };
  const service = todoService({
    repository: memoryTodos(),
    events: { publish: async () => undefined } as unknown as Events,
    time: createTimeService({ clock: fixedClock(instant(Date.UTC(2026, 10, 24, 10))) }),
    notifications: notifications as unknown as Notifications,
  });
  const run = async (id: string, input: Record<string, unknown>) => {
    const action = service.capabilities.find((entry) => entry.definition.id === "todos." + id);
    assert.ok(action);
    return (await action.run(input, person("ada"))) as { id: string };
  };
  const { id: list } = await run("list.create", { title: "Launch" });
  const { id: item } = await run("item.create", { title: "Release", list, due: "2026-11-23" });
  assert.ok(open.has(item));
  await run("item.update", { item, due: "2026-11-24" });
  assert.ok(open.has(item));
  for (const hour of [12, 13]) {
    await run("item.update", { item, due: "2026-11-24T" + hour + ":00:00", dueTimeZone: "UTC" });
    assert.ok(open.has(item));
  }
  await run("item.complete", { item });
  assert.ok(!open.has(item));
  await run("item.reopen", { item });
  assert.ok(open.has(item));
  assert.equal(keys.size, 5);
  await run("item.update", { item, title: "Publish" });
  assert.equal((await service.sweepDueAttention("default")).notified, 0);
  assert.equal(keys.size, 5);
  const { id: parent } = await run("item.create", { list, title: "Checklist" });
  const { id: step } = await run("item.create", { parent, title: "Review", due: "2026-11-24" });
  assert.ok(open.has(step));
  await run("item.delete", { item: parent });
  assert.deepEqual([...open], [item]);
  await run("list.delete", { list });
  assert.equal(open.size, 0);
});
