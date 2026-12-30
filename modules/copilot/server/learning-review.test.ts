import assert from "node:assert/strict";
import { test } from "node:test";
import type { ExecutionContext } from "@open-workspace/core/context";
import { WorkspaceError } from "@open-workspace/core/errors";
import { createRegistry } from "@open-workspace/server-core/capabilities";
import { learningReview } from "./learning-review.ts";
import { memoryCopilot } from "./memory.ts";
import type { StoredWork } from "./repository.ts";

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
