import assert from "node:assert/strict";
import { test } from "node:test";
import type { LearningCapture } from "@open-workspace/core/learning";
import type { LearningProposalRecord } from "@open-workspace/core/process-ops";
import { preferenceGroup, rankOffers, workEvidence } from "./recommendation.ts";

const day = 86_400_000;
const now = 100 * day;
function proposal(id: string, payload: Record<string, unknown> = {}): LearningProposalRecord {
  return {
    workspace: "one",
    id,
    title: id,
    description: "",
    createdAt: now - day,
    patternKey: id,
    targetScope: "personal",
    targetUserId: "ada",
    kind: "skill",
    status: "proposed",
    evidenceCount: 3,
    draftPayload: {
      observedRole: "member",
      observedDepartment: "south",
      observedProject: null,
      observedDuties: "planning",
      app: "calendar",
      capabilityIds: ["calendar.event.list"],
      ...payload,
    },
  };
}
function choice(id: string, p: LearningProposalRecord): LearningCapture {
  return {
    workspace: "one",
    userId: "ada",
    id,
    kind: "ai_outcome",
    audience: "private",
    app: "models",
    captureMode: "structure_only",
    capabilityIds: ["models.learning.proposals.decide"],
    objectTypes: [preferenceGroup(p)!],
    approvals: [],
    timings: { startedAt: now, endedAt: now, durationMs: 0 },
    outcome: "rejected",
    deletedSinceCapture: false,
    sensitivityLabels: [],
    createdAt: now,
  };
}

test("verified results cannot cross operations or steamroll edits on a related task", () => {
  const fresh = proposal("new");
  const past = {
    ...proposal("earlier", { assetId: "saved" }),
    status: "accepted" as const,
    decidedAt: now - day,
    decidedBy: "ada",
  };
  const score = (item: LearningProposalRecord, editedDays = 0) => {
    const evidence = { cleanDays: 3, editedDays, fewerRequests: 1, verifiedSources: 0 };
    const [ranked] = rankOffers(
      [item],
      new Map([[item.id, evidence]]),
      "ada",
      now,
      [],
      [past, { ...past, id: "other", draftPayload: { ...past.draftPayload, assetId: "other" } }],
      new Map(["saved", "other"].map((id) => [id, { verifiedDays: 4, adverseDays: 0 }])),
    );
    return (ranked.draftPayload.recommendation as { results: number }).results;
  };
  assert.equal(score(fresh), 3);
  assert.equal(score(fresh, 1), 0);
  assert.equal(score(proposal("new", { capabilityIds: ["calendar.calendar.list"] })), 0);
  assert.equal(score(proposal("new", { capabilityIds: undefined })), 0);
  assert.equal(score(proposal("earlier")), 10);
  assert.notEqual(
    preferenceGroup(proposal("budget", { documentStamp: "same" })),
    preferenceGroup(proposal("hiring", { documentStamp: "same" })),
  );
  assert.notEqual(
    preferenceGroup(proposal("a", { preserveSteps: true, weekday: "Monday" })),
    preferenceGroup(proposal("b", { preserveSteps: true, weekday: "Friday" })),
  );
});

test("one final check can vary only after distinct, clean work days in the current role", () => {
  const common = ["calendar.calendar.list", "calendar.event.list"];
  const past = {
    ...proposal("earlier", { assetId: "saved", capabilityIds: common }),
    status: "accepted" as const,
    decidedAt: now - day,
    decidedBy: "ada",
  };
  const routine = proposal("extended", { capabilityIds: [...common, "todos.item.list"] });
  const task = (d: number, outcome: "accepted" | "edited" = "accepted"): LearningCapture => ({
    ...choice("day" + d, routine),
    kind: "trajectory",
    createdAt: day * d,
    outcome,
  });
  const record = [task(4), task(2, "edited"), task(3)];
  const outcome = (item: LearningProposalRecord, events = record) => {
    const work = workEvidence(events, (at) => String(Math.floor(at / day)), 2, 0);
    const [row] = rankOffers(
      [item],
      new Map([[item.id, work]]),
      "ada",
      now,
      [],
      [past, { ...past, id: "replacement", draftPayload: { ...past.draftPayload, assetId: "copy" } }],
      new Map(["saved", "copy"].map((key) => [key, { verifiedDays: 2, adverseDays: 0 }])),
    );
    return row.draftPayload.recommendation as { results: number; editedDays: number };
  };
  assert.equal(outcome(routine).results, 5);
  assert.equal(outcome(routine).editedDays, 1);
  assert.equal(outcome(routine, [task(2), task(1), task(3, "edited"), task(4), task(4)]).results, 0);
  assert.equal(outcome(routine, [...record, task(1, "edited")]).results, 0);
  assert.equal(outcome(routine, [task(1), task(2, "edited"), task(2), task(3)]).results, 0);
  for (const extra of [
    { capabilityIds: common.toReversed() },
    { capabilityIds: common.slice(0, 1) },
    { capabilityIds: [...common, common[0]] },
    { capabilityIds: [...common, "todos.item.list", "projects.project.list"] },
    { capabilityIds: [common[0], "todos.item.list", common[1]] },
    { capabilityIds: [...common, null] },
    { observedDuties: "support" },
    { observedDepartment: "north" },
    { documentStamp: "different" },
    { recurringDay: 1 },
  ]) {
    assert.equal(outcome({ ...routine, draftPayload: { ...routine.draftPayload, ...extra } }).results, 0);
  }
});

test("scope boundaries, limited history and delayed events cannot teach a preference", () => {
  const a = proposal("first"),
    b = proposal("other", { app: "tasks" });
  const c = choice("one", a);
  const order = (choices: LearningCapture[]) =>
    rankOffers([a, b], new Map(), "ada", now, choices, [], new Map()).map((p) => p.id);
  const second = choice("two", a);
  assert.deepEqual(
    order([
      c,
      c,
      { ...second, createdAt: now + 1 },
      { ...second, createdAt: now - 91 * day },
      { ...second, userId: "other" },
      { ...second, workspace: "other" },
      { ...second, audience: "org_wide" },
      { ...second, deletedSinceCapture: true },
      { ...second, capabilityIds: [] },
    ]),
    [a.id, b.id],
  );
  assert.deepEqual(order([c, second]), [b.id, a.id]);
  for (const field of ["observedRole", "observedDuties", "observedDepartment", "observedProject", "app"]) {
    assert.deepEqual(order([c, choice("another", proposal("another", { [field]: "new" }))]), [a.id, b.id]);
  }
  assert.equal(preferenceGroup(proposal("legacy", { observedDepartment: undefined })), undefined);
  assert.equal(a.draftPayload.recommendation, undefined);
});

test("separate clean work days outweigh retries and repeated manual edits", () => {
  const a = proposal("repeat"),
    b = proposal("result");
  const task: LearningCapture = { ...choice("id", a), kind: "trajectory", outcome: "accepted" };
  const date = (t: number) => String(Math.floor(t / day));
  const repeated = workEvidence([task, task, { ...task, outcome: "edited" }], date, 6, 0);
  const clean = workEvidence([task, { ...task, createdAt: now - day }], date, 1, 2);
  assert.equal(repeated.cleanDays, 0);
  const history = { ...proposal("past"), status: "declined" as const };
  const ranked = rankOffers(
    [a, history, b],
    new Map([
      [a.id, repeated],
      [b.id, clean],
    ]),
    "ada",
    now,
    [],
    [],
    new Map(),
  );
  assert.deepEqual(
    ranked.map((p) => p.id),
    [b.id, history.id, a.id],
  );
  assert.equal(ranked[1], history);
  assert.ok(ranked[2].draftPayload.recommendation);
  assert.equal(repeated.editedDays, 1);
});

test("a pending weekly companion discounts the duplicate until the person decides", () => {
  const a = proposal("method"),
    b = proposal("unrelated");
  const companion = { ...proposal("weekly", { companionSkillId: a.id }), kind: "flow" as const };
  const ids = (p: LearningProposalRecord) =>
    rankOffers([a, p, b], new Map(), "ada", now, [], [], new Map()).map((r) => r.id);
  assert.deepEqual(ids(companion), [b.id, companion.id, a.id]);
  assert.deepEqual(ids({ ...companion, status: "declined" }), [a.id, companion.id, b.id]);
});

test("actual repeated use reverses a weak preference, with no credit for a single delivery", () => {
  const a = proposal("first"),
    b = proposal("second", { app: "tasks" });
  const past = {
    ...proposal("past", { assetId: "method" }),
    patternKey: a.patternKey,
    status: "accepted" as const,
    decidedAt: now - day,
    decidedBy: "ada",
  };
  const order = (verifiedDays: number, adverseDays: number) =>
    rankOffers(
      [a, b],
      new Map(),
      "ada",
      now,
      [choice("one", a), choice("two", a)],
      [past, past],
      new Map([["method", { verifiedDays, adverseDays }]]),
    );
  assert.equal(order(1, 0)[0].id, b.id);
  assert.equal(order(2, 0)[0].id, a.id);
  assert.equal(order(2, 1)[0].id, b.id);
  assert.equal(order(0, 2)[0].id, b.id);
  assert.ok(!JSON.stringify(order(2, 0)).includes("proposal-signal:"));
});

test("recent refusals lose influence and adoption alone cannot mask a failing method", () => {
  const a = proposal("first");
  const rank = (captures: LearningCapture[], problems = false) => {
    const past = {
      ...proposal("saved", { assetId: "asset" }),
      patternKey: a.patternKey,
      status: "accepted" as const,
      decidedAt: now - day,
      decidedBy: "ada",
    };
    const [p] = rankOffers(
      [a],
      new Map(),
      "ada",
      now,
      captures,
      [past],
      new Map([["asset", { verifiedDays: 0, adverseDays: problems ? 2 : 0 }]]),
    );
    return p.draftPayload.recommendation as { preference: number; results: number };
  };
  const votes = [choice("one", a), choice("two", a)];
  assert.ok(rank(votes).preference < rank(votes.map((c) => ({ ...c, createdAt: now - 31 * day }))).preference);
  const attempted = votes.map((c) => ({ ...c, outcome: "accepted" as const }));
  assert.ok(rank(attempted).preference > 0);
  assert.equal(rank(attempted, true).preference, 0);
  assert.ok(rank(attempted, true).results < 0);
});
