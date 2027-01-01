import assert from "node:assert/strict";
import { test } from "node:test";
import type { ExecutionContext } from "@open-workspace/core/context";
import { WorkspaceError } from "@open-workspace/core/errors";
import { createRegistry } from "@open-workspace/server-core/capabilities";
import { learningReview } from "./learning-review.ts";
import { memoryCopilot } from "./memory.ts";
import type { StoredNotice, StoredWork } from "./repository.ts";

test("overlapping wakes resume an interrupted daily review without losing a saved recommendation", async () => {
  const context: ExecutionContext = {
    actor: { kind: "person", id: "ada", name: "Ada" },
    role: "member",
    workspace: "default",
    scopes: ["read", "write"],
    channel: "page",
    requestId: "wake",
  };
  const at = Date.UTC(2026, 4, 1, 9);
  const repository = memoryCopilot();
  const registry = createRegistry();
  let calls = 0;
  const deliveries: string[] = [];
  registry.register([
    {
      definition: {
        id: "models.learning.proposals.scan",
        module: "models",
        version: 1,
        kind: "command",
        description: "Find proposals",
        input: { type: "object" },
        output: { type: "object" },
        channels: ["http", "mcp", "cli", "automation"],
        acts: [{ resource: "models.learning", act: "create" }],
        requires: { scopes: ["write"] },
        effect: "write",
        execution: "inline",
        idempotent: false,
      },
      async run() {
        calls++;
        if (calls === 1) throw new WorkspaceError("unavailable", "Queue full");
        return {
          created:
            calls === 5
              ? [{ id: "later", createdAt: at + 9 * 86_400_000, kind: "skill", draftPayload: {}, status: "proposed" }]
              : calls === 3
                ? [{ id: "new", createdAt: at + 86_400_000, kind: "skill", draftPayload: {}, status: "proposed" }]
                : [],
          proposals: [
            ...(calls === 6
              ? [
                  {
                    id: "later",
                    kind: "skill",
                    status: "accepted",
                    targetScope: "personal",
                    targetUserId: "ada",
                    decidedBy: "ada",
                    decidedAt: at + 17 * 86_400_000,
                    draftPayload: {},
                  },
                  {
                    id: "withheld",
                    createdAt: at + 11 * 86_400_000,
                    kind: "skill",
                    draftPayload: {},
                    status: "proposed",
                  },
                ]
              : []),
            ...(calls === 5
              ? [{ id: "later", createdAt: at + 9 * 86_400_000, kind: "skill", draftPayload: {}, status: "proposed" }]
              : []),
            ...(calls >= 3 && calls < 5
              ? [{ id: "new", createdAt: at + 86_400_000, kind: "skill", draftPayload: {}, status: "proposed" }]
              : []),
            {
              id: "saved",
              createdAt: at,
              kind: "skill",
              draftPayload: {},
              status: calls >= 5 ? "declined" : "proposed",
            },
            { id: "declined", createdAt: at, kind: "skill", draftPayload: {}, status: "declined" },
            { id: "old", createdAt: at - 1, kind: "skill", draftPayload: {}, status: "proposed" },
          ],
        };
      },
    },
  ]);
  const initial: StoredWork = {
    workspace: context.workspace,
    person: context.actor.id,
    day: "2026-05-01",
    calls: 0,
    version: 0,
  };
  let current = initial;
  const build = () =>
    learningReview({
      repository,
      registry,
      acting: async (context) => context,
      session: () => "private",
      memory: async () => false,
      async deliver(_, notice) {
        deliveries.push(notice.id);
      },
      async change(_, __, change) {
        const changed = change(current);
        if (changed) {
          current = { ...changed, version: current.version + 1 };
          assert.ok(await repository.putWork(current, current.version - 1));
        }
        return current;
      },
    });
  const run = (time: number) => build().run(context, time, AbortSignal.timeout(10000));
  await Promise.all([run(at), run(at)]);
  assert.equal(calls, 1);
  assert.equal(current.learning?.day, undefined);
  assert.equal(await build().due(context, at + 60000), false);
  const later = at + 10 * 60000;
  assert.equal(await build().due(context, later), true);
  await Promise.all([run(later), run(later)]);
  assert.equal(calls, 2);
  assert.equal(deliveries.length, 1);
  assert.equal(current.learning?.pending, undefined);
  assert.equal(current.learning?.day, "2026-05-01");
  assert.equal(await build().due(context, later + 3600000), false);
  await run(at + 86_400_000);
  assert.equal(deliveries.length, 1);
  assert.deepEqual(current.learning?.announcedSkills, ["saved", "new"]);
  assert.equal(current.learning?.deferredSkills, undefined);
  await run(later + 7 * 86_400_000);
  assert.equal(deliveries.length, 1);
  await run(later + 10 * 86_400_000);
  assert.equal(deliveries.length, 2);
  assert.deepEqual(current.learning?.announcedSkills, ["later"]);
  // Restore a deferred item. The employee just acted on the previous
  // list. Re-ranking may release that item without a second alert.
  current = {
    ...current,
    learning: { ...current.learning, deferredSkills: ["withheld"] },
    version: current.version + 1,
  };
  assert.ok(await repository.putWork(current, current.version - 1));
  await run(later + 18 * 86_400_000);
  assert.equal(deliveries.length, 2);
  assert.deepEqual(current.learning?.announcedSkills, ["withheld"]);
});

test("review reasons share a retryable notice and a dismissed skill link cannot hide new work", async () => {
  const context: ExecutionContext = {
    actor: { kind: "person", id: "ada", name: "Ada" },
    role: "member",
    workspace: "default",
    scopes: ["read", "write"],
    channel: "page",
    requestId: "wake",
  };
  const repository = memoryCopilot();
  const registry = createRegistry();
  const at = Date.UTC(2026, 4, 1, 9);
  const day = 86_400_000;
  let current: StoredWork = {
    workspace: context.workspace,
    person: context.actor.id,
    day: "2026-05-01",
    calls: 0,
    version: 0,
  };
  const deliveries: StoredNotice[] = [];
  let failed = "";
  let alert = "blocked";
  let state = "new";
  let reviewKeys = ["expired", "held", "expired"];
  const proposals = [{ id: "first", createdAt: at, status: "proposed", kind: "skill", draftPayload: {} }];
  const query = {
    version: 1,
    input: { type: "object" as const },
    output: { type: "object" as const },
    channels: ["http" as const],
    requires: { scopes: ["read" as const] },
    execution: "inline" as const,
    idempotent: true,
  };
  registry.register([
    {
      definition: {
        ...query,
        id: "models.learning.proposals.scan",
        module: "models",
        description: "Find proposals",
        kind: "command",
        effect: "write",
        acts: [{ resource: "models.learning", act: "create" }],
      },
      run: async () => ({ created: proposals.slice(-1), proposals, reviewKeys }),
    },
    {
      definition: {
        ...query,
        id: "notifications.attention.list",
        module: "notifications",
        description: "Read inbox",
        kind: "query",
        effect: "none",
        acts: [{ resource: "notifications.attention", act: "read" }],
      },
      run: async () => ({
        items: [
          { state, resource: { type: "copilot.learning.assets", id: deliveries[0]?.id } },
          { state, resource: { type: "copilot.learning.skill", id: deliveries[2]?.id } },
        ],
      }),
    },
  ]);
  const review = learningReview({
    repository,
    registry,
    acting: async (c) => c,
    session: () => "private",
    memory: async () => false,
    assets: {
      revalidate: async () => ({ alert, reasons: [alert], idleSchedules: [] }),
      blocked: async () => new Set<string>(),
      suggestedSkillIds: undefined,
    },
    async change(_, __, fn) {
      const changed = fn(current);
      if (changed) {
        current = { ...changed, version: current.version + 1 };
        assert.ok(await repository.putWork(current, current.version - 1));
      }
      return current;
    },
    async deliver(_, notice) {
      if (!failed) {
        failed = notice.id;
        throw new WorkspaceError("unavailable", "Retry delivery");
      }
      deliveries.push(notice);
    },
  });
  const run = (time: number) => review.run(context, time, AbortSignal.timeout(10000));
  await run(at);
  assert.equal(current.learning?.assetDigest, undefined);
  await run(at + 600_000);
  assert.equal(deliveries[0].id, failed);
  assert.deepEqual(
    deliveries.map((item) => item.learning),
    ["assets", "skill"],
  );
  proposals.push({ ...proposals[0], id: "later", createdAt: at + day });
  await run(at + day);
  assert.deepEqual(current.learning?.deferredSkills, ["later"]);
  reviewKeys = ["held"];
  await run(at + 2 * day);
  assert.equal(deliveries.length, 2, "resolving one of the issues does not require another review notice");
  await run(at + 8 * day);
  assert.deepEqual(
    deliveries.map((item) => item.learning),
    ["assets", "skill", "skill"],
  );
  alert = "";
  reviewKeys = [];
  await run(at + 9 * day);
  assert.equal(current.learning?.assetDigest, undefined);
  alert = "new-policy";
  await run(at + 10 * day);
  assert.equal(deliveries.length, 3, "the still-unread review already opens the latest list");
  state = "seen";
  alert = "changed-authority";
  await run(at + 11 * day);
  assert.deepEqual(
    deliveries.map((item) => item.learning),
    ["assets", "skill", "skill", "assets"],
  );
  state = "new";
  proposals.push({ ...proposals[0], id: "next-month", createdAt: at + 40 * day });
  await run(at + 40 * day);
  assert.equal(deliveries.length, 4, "an unread live skill link can carry next month's additions");
  assert.ok(current.learning?.announcedSkills?.includes("next-month"));
  state = "dismissed";
  proposals.push({ ...proposals[0], id: "after-dismissal", createdAt: at + 41 * day });
  await run(at + 41 * day);
  assert.equal(deliveries.length, 5);
});
