import assert from "node:assert/strict";
import { test } from "node:test";
import type { ExecutionContext } from "@open-workspace/core/context";
import type { LearningProposalRecord } from "@open-workspace/core/process-ops";
import { memoryAudit } from "@open-workspace/server-core/audit";
import { createRegistry } from "@open-workspace/server-core/capabilities";
import { createTasks } from "@open-workspace/server-core/tasks";
import type { Tasks } from "@open-workspace/server-core/tasks";
import { memoryTasks } from "@open-workspace/server-core/tasks/memory";
import { createLearningLoopService } from "./learning-loop.ts";
import { memoryLearning } from "./learning-repository.ts";
import { memoryModels } from "./memory.ts";
import { methodScope } from "./method-scope.ts";
import { memoryProcessOps } from "./process-ops-repository.ts";

const owner: ExecutionContext = {
  workspace: "default",
  role: "member",
  actor: { id: "ada", kind: "person", name: "Ada" },
  scopes: ["read", "write"],
  channel: "page",
  requestId: "review",
};
const proposal = (id: string, kind: "skill" | "flow"): LearningProposalRecord => ({
  id,
  kind,
  workspace: owner.workspace,
  targetScope: "personal",
  targetUserId: owner.actor.id,
  patternKey: "example:" + id,
  title: "Review assignments",
  description: "Check assignments",
  draftPayload: { app: "todos", observedDepartment: null, observedProject: null, capabilityIds: ["todos.item.list"] },
  evidenceCount: 5,
  status: "proposed",
  createdAt: Date.now(),
});

for (const kind of ["skill", "flow"] as const)
  test(kind + ": a committed asset survives a failed decision write and competing workers", async () => {
    const repository = memoryProcessOps();
    const registry = createRegistry();
    let creations = 0;
    const id = kind === "skill" ? "copilot.skill.create" : "automation.flow.create";
    registry.register([
      {
        definition: {
          id,
          module: id.split(".")[0],
          version: 1,
          kind: "command",
          description: "Save an asset for the reviewer.",
          input: { type: "object" },
          output: { type: "object" },
          channels: ["http", "cli", "mcp", "automation"],
          acts: [{ act: "create", resource: "drive.file" }],
          requires: { scopes: ["write"] },
          effect: "write",
          execution: "inline",
          idempotent: false,
        },
        run: async () => ({ id: kind + "-" + ++creations }),
      },
    ]);
    const build = (tasks?: Tasks) =>
      createLearningLoopService({
        tasks,
        processOpsRepository: repository,
        learningRepository: memoryLearning(),
        modelsRepository: { ...memoryModels(), hasEnabledModel: async () => true },
        audit: memoryAudit(),
        capabilitiesRegistry: () => registry,
      });
    const service = build();
    const offer = proposal("pending", kind);
    await repository.putProposal(offer);
    const decide = () =>
      service.capabilities
        .find((c) => c.definition.id === "models.learning.proposals.decide")!
        .run({ id: offer.id, decision: "accept" }, owner);
    let interrupted = true;
    const update = repository.updateClaim;
    let commits = 0;
    repository.updateClaim = async (p, at) => {
      if (interrupted && p.status === "accepted") throw Error("Decision store offline");
      const won = await update(p, at);
      if (won && p.status === "accepted") commits++;
      if (won && p.status === "proposed") throw Error("Lost receipt acknowledgement");
      return won;
    };
    await decide();
    assert.equal((await repository.pendingClaims(10)).length, 1);
    const status = methodScope(repository, memoryLearning(), () => registry);
    const asset = kind + "-1";
    assert.equal((await status(owner, [asset])).get(asset)?.issue, "unverified");
    await assert.rejects(async () => decide(), /already/);
    interrupted = false;
    await Promise.all([build().reconcileDecisions(), build().reconcileDecisions()]);
    await service.reconcileDecisions();
    assert.equal(creations, 1);
    assert.equal(commits, 1);
    const final = await repository.getProposal(owner.workspace, offer.id);
    assert.equal(final?.status, "accepted");
    assert.equal((await status(owner, [asset])).get(asset)?.origin, "recorded");
    assert.equal(final.decidedBy, owner.actor.id);
    assert.deepEqual(final.draftPayload, { ...offer.draftPayload, assetId: kind + "-1" });
    assert.deepEqual(await repository.pendingClaims(10), []);

    // During a longer outage the original proposal row may not take even a receipt.
    // Only the claim still held by this reviewer may be linked when service resumes.
    const tasks = createTasks({ repository: memoryTasks() });
    const capability = build(tasks).capabilities.find((c) => c.definition.id === "models.learning.proposals.decide")!;
    repository.updateClaim = async () => {
      throw Error("Store unavailable");
    };
    for (const id of ["delayed", "reassigned"]) {
      await repository.putProposal(proposal(id, kind));
      await capability.run({ id, decision: "accept" }, owner);
    }
    await repository.putProposal({ ...proposal("reassigned", kind), decidedBy: "bob" });
    repository.updateClaim = update;
    await tasks.tick();
    await tasks.idle();
    await tasks.tick();
    await tasks.idle();
    assert.equal(creations, 3);
    const delayed = await repository.getProposal(owner.workspace, "delayed");
    assert.equal(delayed?.status, "accepted");
    assert.equal(delayed.draftPayload.assetId, kind + "-2");
    const reassigned = await repository.getProposal(owner.workspace, "reassigned");
    assert.equal(reassigned?.status, "proposed");
    assert.equal(reassigned.decidedBy, "bob");
    assert.equal(reassigned.draftPayload.assetId, undefined);
  });

test("cleanup keeps explicit, recent, claimed, accepted and other owners' suggestions", async () => {
  const repository = memoryProcessOps();
  const ids = ["stale", "explicit", "recent", "claimed", "accepted", "other"];
  for (const id of ids) {
    const p = proposal(id, "skill");
    p.draftPayload.discovered = id !== "explicit";
    p.createdAt = id === "recent" ? 20 : 10;
    if (id === "claimed") p.decidedBy = "ada";
    if (id === "accepted") p.status = "accepted";
    if (id === "other") p.targetUserId = "bob";
    await repository.putProposal(p);
  }
  await repository.purgePendingSkills(owner.workspace, owner.actor.id, 20, ids);
  for (const id of ids) assert.equal(!!(await repository.getProposal(owner.workspace, id)), id !== "stale");
});

test("a worker pages past failing claims and never invents completion for an interrupted creation", async () => {
  const repository = memoryProcessOps();
  const service = createLearningLoopService({
    processOpsRepository: repository,
    learningRepository: memoryLearning(),
    modelsRepository: memoryModels(),
    audit: memoryAudit(),
  });
  for (let i = 0; i < 101; i++) {
    const p = proposal(String(i).padStart(3, "0"), "skill");
    await repository.putProposal({
      ...p,
      decidedBy: "ada",
      decidedAt: 42,
      draftPayload: { pendingDecision: "accept", assetId: "skill-" + i },
    });
  }
  await repository.putProposal({ ...proposal("unconfirmed", "flow"), decidedBy: "ada" });
  const update = repository.updateClaim;
  repository.updateClaim = async (p, at) => {
    if (p.id !== "100") throw Error("Unavailable");
    return update(p, at);
  };
  await service.reconcileDecisions();
  assert.equal((await repository.pendingClaims(110)).length, 101);
  await service.reconcileDecisions();
  assert.equal((await repository.getProposal("default", "100"))?.status, "accepted");
  assert.equal((await repository.getProposal("default", "unconfirmed"))?.status, "proposed");
});

test("a delayed flow notification respects current ownership, role and decision", async () => {
  const tasks = createTasks({ repository: memoryTasks() });
  const repository = memoryProcessOps();
  const told: string[] = [];
  createLearningLoopService({
    tasks,
    processOpsRepository: repository,
    learningRepository: memoryLearning(),
    modelsRepository: memoryModels(),
    audit: memoryAudit(),
    notifications: {
      catalog() {},
      async withdraw() {},
      async notify(context, request) {
        assert.deepEqual(request.recipients, [context.actor.id]);
        told.push(request.key);
        return { told: request.recipients.slice() };
      },
    },
  });
  for (const id of ["declined", "claimed", "transferred", "other", "current"]) {
    const p = proposal(id, "flow");
    p.draftPayload = { ...p.draftPayload, weekday: "Monday", timeZone: "UTC", label: "Weekly review" };
    if (id === "declined") p.status = "declined";
    if (id === "claimed") p.decidedBy = "ada";
    if (id === "transferred") p.draftPayload.observedRole = "owner";
    if (id === "other") p.targetUserId = "bob";
    await repository.putProposal(p);
    await tasks.enqueue("models.learning.deliver", { id }, owner);
    await tasks.tick();
    await tasks.idle();
  }
  assert.deepEqual(told, ["models.learning.proposal:current"]);
});
