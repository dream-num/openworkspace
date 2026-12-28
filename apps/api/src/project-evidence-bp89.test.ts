import assert from "node:assert/strict";
import { randomUUID } from "node:crypto";
import { test } from "node:test";
import type { ExecutionContext } from "@open-workspace/core/context";
import {
  memoryDecisionEvidenceRepository,
  type StoredDecisionEvidence,
} from "@open-workspace/projects-server/evidence-repository";
import {
  computeLineage,
  createDecisionEvidenceService,
  MAX_LINEAGE_DEPTH,
} from "@open-workspace/projects-server/evidence-service";
import { createDecisionPassageSource } from "@open-workspace/projects-server/knowledge-decision-anchor";
import { memoryProjectRecordsRepository, type StoredDecision } from "@open-workspace/projects-server/repository";

function makeSystemCtx(workspace: string): ExecutionContext {
  return {
    workspace,
    actor: { kind: "system", id: "system:bp89-test", name: "BP89 Test" },
    role: "owner",
    scopes: ["read", "write", "admin"],
    channel: "http",
    requestId: randomUUID(),
    correlationId: randomUUID(),
  };
}

function makePersonCtx(workspace: string, userId: string, name: string): ExecutionContext {
  return {
    workspace,
    actor: { kind: "person", id: userId, name },
    role: "member",
    scopes: ["read", "write"],
    channel: "http",
    requestId: randomUUID(),
    correlationId: randomUUID(),
  };
}

test("E.4 pure unit check: computeLineage detects cycles deterministically without infinite recursion", () => {
  const mk = (id: string, derivedFrom: string[]): StoredDecisionEvidence => ({
    id,
    workspaceId: "default",
    decisionId: "dec-cyc",
    kind: "position",
    stance: "agree",
    anchor: {
      resource: { workspace: "default", type: "projects.decision", id: "dec-cyc" },
      anchor: { kind: "decision", decisionId: "dec-cyc" },
    },
    authorId: "u-ada",
    authorKind: "person",
    validFrom: 1000,
    validTo: null,
    recordedAt: 1000,
    supersededAt: null,
    assertion: "stated",
    provenance: {
      wasAttributedTo: "u-ada",
      wasGeneratedBy: { kind: "person_act", actorId: "u-ada" },
      wasDerivedFrom: derivedFrom,
      generatedAtTime: new Date(1000).toISOString(),
      assertion: "stated",
    },
  });

  const a = mk("ev-a", ["ev-b"]);
  const b = mk("ev-b", ["ev-a"]);
  const map = new Map<string, StoredDecisionEvidence>([
    ["ev-a", a],
    ["ev-b", b],
  ]);

  const linA = computeLineage("ev-a", map);
  const linB = computeLineage("ev-b", map);
  assert.equal(linA.rootOriginId, "ev-a");
  assert.equal(linB.rootOriginId, "ev-a", "Both cycle members must converge to the same deterministic root origin");
  assert.ok(linA.chainIds.includes("ev-a") && linA.chainIds.includes("ev-b"));
  assert.equal(linA.hasUnresolvedAncestor, false);
  assert.equal(linA.truncated, false);
});

test("E.4 pure unit check: computeLineage is O(V + E) on 30-level diamond DAG and enforces MAX_LINEAGE_DEPTH", () => {
  const mk = (id: string, derivedFrom: string[]): StoredDecisionEvidence => ({
    id,
    workspaceId: "default",
    decisionId: "dec-dag",
    kind: "fact",
    anchor: {
      resource: { workspace: "default", type: "projects.decision", id: "dec-dag" },
      anchor: { kind: "decision", decisionId: "dec-dag" },
    },
    authorId: "u-ada",
    authorKind: "person",
    validFrom: 1000,
    validTo: null,
    recordedAt: 1000,
    supersededAt: null,
    assertion: "stated",
    provenance: {
      wasAttributedTo: "u-ada",
      wasGeneratedBy: { kind: "person_act", actorId: "u-ada" },
      wasDerivedFrom: derivedFrom,
      generatedAtTime: new Date(1000).toISOString(),
      assertion: "stated",
    },
  });

  // 30-level diamond DAG -> 2^30 (~1 billion) paths if unmemoized, only 91 nodes & 120 edges.
  const dag = new Map<string, StoredDecisionEvidence>();
  dag.set("d-0", mk("d-0", []));
  for (let i = 1; i <= 30; i++) {
    const prev = `d-${i - 1}`;
    const left = `d-${i}-L`;
    const right = `d-${i}-R`;
    const join = `d-${i}`;
    dag.set(left, mk(left, [prev]));
    dag.set(right, mk(right, [prev]));
    dag.set(join, mk(join, [left, right]));
  }
  const t0 = performance.now();
  const dagLin = computeLineage("d-30", dag);
  const elapsedMs = performance.now() - t0;
  assert.equal(dagLin.rootOriginId, "d-0");
  assert.equal(dagLin.hasUnresolvedAncestor, false);
  assert.equal(dagLin.truncated, false);
  assert.ok(
    elapsedMs < 200,
    `30-level diamond DAG must resolve in O(V + E) milliseconds (took ${elapsedMs.toFixed(1)}ms)`,
  );

  // Depth cap check: 70-node linear chain exceeds MAX_LINEAGE_DEPTH (64) and flags `truncated: true`.
  const deep = new Map<string, StoredDecisionEvidence>();
  deep.set("chain-0", mk("chain-0", []));
  for (let i = 1; i <= MAX_LINEAGE_DEPTH + 6; i++) {
    deep.set(`chain-${i}`, mk(`chain-${i}`, [`chain-${i - 1}`]));
  }
  const deepLin = computeLineage(`chain-${MAX_LINEAGE_DEPTH + 6}`, deep);
  assert.equal(deepLin.truncated, true, "Lineage deeper than MAX_LINEAGE_DEPTH must flag truncated");
});

test("Fix #12 pure unit check: DECISION_RIGHTS_PORT dynamically grants consulted user read & setStance access", async () => {
  const decisionsRepo = memoryProjectRecordsRepository();
  const evidenceRepo = memoryDecisionEvidenceRepository();
  const nowMs = Date.parse("2026-12-09T12:00:00.000Z");

  const stored: StoredDecision = {
    id: "dec-dyn-1",
    workspaceId: "default",
    question: "Approve vendor SLA exception?",
    typeId: "vendor_exception",
    state: "open",
    sourcePath: "manual",
    source: { path: "manual" },
    ownerId: "u-owner",
    deciderIds: ["u-owner"],
    consultedIds: [],
    informedIds: [],
    deadlineAt: null,
    chosenOptionId: null,
    chosenOptionVersion: null,
    decidedBy: null,
    decidedByKind: null,
    decidedAt: null,
    rationale: null,
    rationaleDraftedByAi: false,
    conditions: [],
    scope: "this_case_only",
    reversibility: "reversible",
    departmentId: null,
    projectId: null,
    sensitivityLabelId: null,
    expectedOutcome: null,
    time: {},
    contextCompleteness: {
      score: 1,
      workspaceItemsCount: 0,
      outsideReferencesCount: 0,
      bySourcePath: {},
      knownGaps: [],
      partialOutsideWorkspace: false,
    },
    reopenCount: 0,
    recommendations: [],
    agentDecision: null,
    policiesApplied: [],
    exceptions: [],
    assumptions: [],
    dependsOnIds: [],
    outcomeSteps: [],
    fields: null,
    version: 1,
    createdBy: "u-owner",
    createdAt: nowMs,
    updatedAt: nowMs,
  };
  await decisionsRepo.putDecision(stored);
  await decisionsRepo.putOption({
    id: "opt-1",
    workspaceId: "default",
    decisionId: stored.id,
    title: "Option 1",
    currentVersion: 1,
    createdAt: nowMs,
    updatedAt: nowMs,
  });
  await decisionsRepo.putOptionVersion({
    id: "opt-1-v1",
    workspaceId: "default",
    decisionId: stored.id,
    optionId: "opt-1",
    version: 1,
    summary: "Standard SLA",
    risks: [],
    needs: [],
    createdAt: nowMs,
  });

  const svc = createDecisionEvidenceService({
    evidenceRepository: evidenceRepo,
    projectRecordsRepository: decisionsRepo,
    events: { publish: async () => undefined } as unknown as Parameters<
      typeof createDecisionEvidenceService
    >[0]["events"],
    decisionRights: () => ({
      whoDecides: async (_ctx, query) => ({
        decisionTypeId: query.decisionTypeId,
        matchedRuleIds: ["rule-1"],
        deciders: [{ userId: "u-owner", sourceRuleId: "rule-1" }],
        consulted: [{ userId: "u-dynamic-consulted", sourceRuleId: "rule-1" }],
        informed: [],
        drivers: [],
        agentDecision: "not_allowed",
        callerMayDecide: false,
        explanation: "Dynamic consulted role via BP74 rule",
      }),
      canUserDecide: async () => false,
      agentDecisionMode: async () => ({ mode: "not_allowed" }),
    }),
    now: () => nowMs,
  });

  const dynCtx = makePersonCtx("default", "u-dynamic-consulted", "Dynamic Consulted");
  const stance = await svc.evidencePort.setStance(dynCtx, {
    decisionId: stored.id,
    optionId: "opt-1",
    optionVersion: 1,
    stance: "agree",
    anchor: {
      resource: { workspace: "default", type: "projects.decision", id: stored.id },
      anchor: { kind: "decision", decisionId: stored.id, optionId: "opt-1", version: 1 },
    },
    sourcePlatform: "slack",
  });
  assert.equal(stance.stance, "agree");
  assert.equal(stance.authorId, "u-dynamic-consulted");
  const listed = await svc.evidencePort.listEvidence(dynCtx, stored.id);
  assert.equal(listed.length, 1);

  // Unrelated outsider still gets 404!
  const outsiderCtx = makePersonCtx("default", "u-outsider", "Outsider");
  await assert.rejects(() => svc.evidencePort.listEvidence(outsiderCtx, stored.id), /Decision not found/);
});

test("Fix #17 pure unit check: createDecisionPassageSource.existing paginates past 500 decisions", async () => {
  const repo = memoryProjectRecordsRepository();
  const baseMs = Date.parse("2026-12-09T12:00:00.000Z");
  const total = 540;
  for (let i = 0; i < total; i++) {
    const id = `dec-${String(i).padStart(4, "0")}`;
    await repo.putDecision({
      id,
      workspaceId: "default",
      question: `Question ${i}`,
      typeId: null,
      state: "open",
      sourcePath: "manual",
      source: { path: "manual" },
      ownerId: "u-owner",
      deciderIds: ["u-owner"],
      consultedIds: [],
      informedIds: [],
      deadlineAt: null,
      chosenOptionId: null,
      chosenOptionVersion: null,
      decidedBy: null,
      decidedByKind: null,
      decidedAt: null,
      rationale: null,
      rationaleDraftedByAi: false,
      conditions: [],
      scope: "this_case_only",
      reversibility: "reversible",
      departmentId: null,
      projectId: null,
      sensitivityLabelId: null,
      expectedOutcome: null,
      time: {},
      contextCompleteness: {
        score: 1,
        workspaceItemsCount: 0,
        outsideReferencesCount: 0,
        bySourcePath: {},
        knownGaps: [],
        partialOutsideWorkspace: false,
      },
      reopenCount: 0,
      recommendations: [],
      agentDecision: null,
      policiesApplied: [],
      exceptions: [],
      assumptions: [],
      dependsOnIds: [],
      outcomeSteps: [],
      fields: null,
      version: 1,
      createdBy: "u-owner",
      createdAt: baseMs + i,
      updatedAt: baseMs + i,
    });
  }

  const source = createDecisionPassageSource({ repository: repo });
  const collected: string[] = [];
  let cursor: string | undefined;
  do {
    const page = await source.existing("default", cursor, 200);
    collected.push(...page.resources.map((r) => r.id));
    cursor = page.nextCursor;
  } while (cursor);
  assert.equal(collected.length, total, "PassageSource.existing must paginate past 500 decisions without dropping any");
  assert.equal(new Set(collected).size, total);
});
