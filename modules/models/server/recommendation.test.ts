import assert from "node:assert/strict";
import { test } from "node:test";
import type { LearningCapture } from "@open-workspace/core/learning";
import type { LearningProposalRecord } from "@open-workspace/core/process-ops";
import {
  deferWeeklyPurpose,
  equivalentMethodKey,
  feedbackWeight,
  preferenceGroup,
  rankOffers,
  routineSignal,
  subjectSignal,
  suggestedSkills,
  weeklyJob,
  workEvidence,
} from "./recommendation.ts";

const day = 86_400_000;
const now = 100 * day;
test("a matching method needs the same scope, business object, cadence and ordered checks", () => {
  const ids = ["todos.list.list", "todos.item.list"];
  const job = { objectTypes: ["Claims review"], capabilityIds: ids };
  const key = (overrides: Record<string, unknown>) => equivalentMethodKey(proposal("job", { ...job, ...overrides }));
  const original = key({});
  assert.ok(original);
  assert.equal(original, key({ objectTypes: ["  CLAIMS   review "] }));
  for (const change of [
    { objectTypes: ["Claims refunds"] },
    { observedDepartment: "east" },
    { observedDuties: "procurement" },
    { observedProject: "launch" },
    { capabilityIds: ids.toReversed() },
    { documentStamp: "v2" },
    { approvalRoute: {} },
    { recurringDay: 3 },
    { timeZone: "Europe/Paris" },
  ])
    assert.notEqual(original, key(change));
  const weekly = {
    ...proposal("job", {
      ...job,
      preserveSteps: true,
      label: "Budget",
      weekday: "Monday",
      suggestedLocalTime: "09:00",
    }),
    kind: "flow" as const,
  };
  const other = (extra: Record<string, unknown>) =>
    equivalentMethodKey({ ...weekly, draftPayload: { ...weekly.draftPayload, ...extra } });
  assert.ok(other({}));
  assert.equal(other({}), other({ label: " budget " }));
  assert.notEqual(other({}), other({ suggestedLocalTime: "10:00" }));
  assert.notEqual(other({}), other({ label: "Expenses" }));
  const scheduled = (changes: Record<string, unknown>) =>
    weeklyJob({ ...weekly, draftPayload: { ...weekly.draftPayload, timeZone: "UTC", ...changes } });
  const weeklyKey = scheduled({});
  assert.ok(weeklyKey);
  assert.equal(scheduled({ weekday: "Friday", suggestedLocalTime: "10:00", label: " BUDGET " }), weeklyKey);
  for (const change of [
    { label: "Expenses" },
    { observedDuties: "finance" },
    { observedProject: "expansion" },
    { documentStamp: "new" },
    { approvalRoute: {} },
    { timeZone: "Asia/Shanghai" },
    { capabilityIds: ids.toReversed() },
  ])
    assert.notEqual(scheduled(change), weeklyKey);
});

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
      discovered: true,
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

test("quiet suggestions need clean work and preserve the owner's other pending decisions", () => {
  const ids = ["calendar.calendar.list", "calendar.event.list"];
  const candidate = proposal("inspect", { capabilityIds: ids, discovered: true });
  const variant = proposal("agenda", { capabilityIds: [...ids, "todos.list.list"], discovered: true });
  const other = { ...proposal("flow"), kind: "flow" as const };
  const ready = (cleanDays: number, recovered: boolean) => {
    const evidence = { cleanDays, editedDays: 1, recovered, fewerRequests: 1, verifiedSources: 0 };
    const ranked = rankOffers(
      [candidate, variant, other],
      new Map([
        [candidate.id, evidence],
        [variant.id, evidence],
      ]),
      "ada",
      now,
      [],
      [],
      new Map(),
    );
    assert.equal(ranked.length, 3);
    return suggestedSkills(ranked).map((p) => p.id);
  };
  const explicit = proposal("requested", { discovered: undefined, capabilityIds: ids });
  const oneDay = { cleanDays: 1, editedDays: 0, fewerRequests: 1, verifiedSources: 0 };
  const listed = rankOffers([explicit], new Map([[explicit.id, oneDay]]), "ada", now, [], [], new Map());
  assert.deepEqual(suggestedSkills(listed), listed);
  assert.deepEqual(ready(2, true), ["flow"]);
  assert.deepEqual(ready(3, false), ["flow"]);
  assert.deepEqual(ready(3, true), ["inspect", "flow"]);
});

test("a new assignment starts with one variant until the owner confirms a related job", () => {
  const ids = ["calendar.calendar.list", "calendar.event.list"];
  const short = proposal("short", { capabilityIds: ids });
  const long = proposal("long", { capabilityIds: [...ids, "todos.list.list"] });
  const other = proposal("other", { capabilityIds: [...ids, "todos.item.list"] });
  const vote = (p: LearningProposalRecord, accepted: boolean): LearningCapture => ({
    ...choice(p.id, p),
    outcome: accepted ? "accepted" : "rejected",
    objectTypes: [preferenceGroup(p), routineSignal(p), routineSignal(p, "extension")].filter(
      (id): id is string => !!id,
    ),
  });
  const show = (items: LearningProposalRecord[], choices: LearningCapture[], cleanDays = 3) => {
    const work = { cleanDays, editedDays: 0, fewerRequests: 1, verifiedSources: 0 };
    return suggestedSkills(
      rankOffers(items, new Map(items.map((p) => [p.id, work])), "ada", now, choices, [], new Map()),
    ).map((p) => p.id);
  };
  assert.deepEqual(show([short, long], []), ["short"]);
  assert.deepEqual(show([long, short], []), ["long"]);
  assert.deepEqual(show([short, long], [vote(short, true)]), ["short", "long"]);
  assert.deepEqual(show([short], [vote(long, false)]), ["short"]);
  assert.deepEqual(show([long], [vote(short, false)]), ["long"]);
  const declines = [vote(short, false), vote(long, false)];
  assert.deepEqual(show([short], declines), []);
  assert.deepEqual(show([short], declines, 4), ["short"]);
  const older = declines.map((c) => ({ ...c, createdAt: now - 40 * day }));
  assert.deepEqual(show([short], [older[0], declines[1]]), []);
  assert.deepEqual(show([short], [declines[0], older[1]]), []);
  assert.deepEqual(show([short], older), []);
  assert.deepEqual(
    show(
      [short],
      older.map((c) => ({ ...c, createdAt: now - 70 * day })),
    ),
    ["short"],
  );
  const returns = proposal("returns", { ...short.draftPayload, objectTypes: ["Harbor returns"] });
  const repairs = proposal("repairs", { ...long.draftPayload, objectTypes: ["Harbor repairs"] });
  const extra = proposal("extended", { ...long.draftPayload, objectTypes: ["  HARBOR RETURNS"] });
  assert.deepEqual(show([returns, repairs], []), ["returns", "repairs"]);
  assert.deepEqual(show([returns, extra], []), ["returns"]);
  assert.deepEqual(show([short], [{ ...vote(long, false), createdAt: now - 31 * day }]), ["short"]);
  assert.deepEqual(show([other], [vote(long, false)]), ["other"]);
  assert.deepEqual(show([long, other], []), ["long", "other"]);
  for (const field of ["observedDuties", "observedRole", "observedDepartment", "observedProject", "documentStamp"]) {
    const moved = proposal("new", { ...short.draftPayload, [field]: "new" });
    assert.deepEqual(show([moved], [vote(long, false)]), ["new"]);
    assert.deepEqual(show([short, long], [vote(moved, true)]), ["short"]);
  }
});

test("an idle weekly draft defers the same job, not a new source, assignment or approval", () => {
  const ids = ["todos.item.list", "calendar.calendar.list"];
  const flow = (extra: Record<string, unknown> = {}) => ({
    ...proposal("weekly", { label: "Dispatch", capabilityIds: ids, preserveSteps: true, ...extra }),
    kind: "flow" as const,
    evidenceCount: 4,
  });
  const idle = { ...flow(), status: "accepted" as const, decidedBy: "ada" };
  for (const change of [
    { weekday: "Friday" },
    { label: "New title", capabilityIds: ids.toReversed() },
    { label: " DISPATCH ", capabilityIds: ["drive.file.list"] },
  ])
    assert.equal(deferWeeklyPurpose(flow(change), [idle]), true);
  for (const change of [{ approvalRoute: {} }, { observedDuties: "new" }, { observedProject: "new" }])
    assert.equal(deferWeeklyPurpose(flow(change), [idle]), false);
  assert.equal(
    deferWeeklyPurpose(flow({ documentStamp: "current", weeklyPurpose: "calculate" }), [
      { ...idle, draftPayload: { ...idle.draftPayload, documentStamp: "earlier", weeklyPurpose: "extract" } },
    ]),
    false,
  );
  assert.equal(
    deferWeeklyPurpose(flow({ documentStamp: "new", weeklyPurpose: "inspect" }), [
      { ...idle, draftPayload: { ...idle.draftPayload, documentStamp: "old", weeklyPurpose: "inspect" } },
    ]),
    true,
  );
  assert.equal(deferWeeklyPurpose(flow(), [{ ...idle, decidedBy: "bob" }]), false);
  const next = flow({ label: "Payroll", capabilityIds: ["drive.file.list"] });
  const backlog = [idle, { ...idle, id: "other" }];
  const independent = flow({
    label: "Claims",
    suggestedLocalTime: "09:00",
    capabilityIds: ["drive.file.list", "projects.project.list"],
  });
  assert.equal(deferWeeklyPurpose(independent, backlog), false);
  assert.equal(deferWeeklyPurpose({ ...independent, evidenceCount: 3 }, backlog), true);
  const shared = flow({ label: "Claims", suggestedLocalTime: "09:00", capabilityIds: ["drive.file.list", ids[0]] });
  const sameFinish = flow({ label: "Claims", suggestedLocalTime: "09:00", capabilityIds: ["drive.file.list", ids[1]] });
  const saved = [{ ...idle, decidedAt: now - 30 * day }];
  assert.equal(
    deferWeeklyPurpose(sameFinish, saved, () => true),
    true,
  );
  assert.equal(
    deferWeeklyPurpose(shared, saved, (at) => at === now - 30 * day),
    false,
  );
  assert.equal(
    deferWeeklyPurpose(shared, saved, () => false),
    true,
  );
  assert.equal(
    deferWeeklyPurpose(flow({ suggestedLocalTime: "09:00" }), saved, () => true),
    true,
  );
  assert.equal(
    deferWeeklyPurpose(
      flow({ label: "Claims", suggestedLocalTime: "09:00", capabilityIds: ["drive.file.list", ids[0]] }),
      backlog,
    ),
    true,
  );
  assert.equal(deferWeeklyPurpose(next, [idle]), true);
  assert.equal(deferWeeklyPurpose(next, backlog), true);
  assert.equal(deferWeeklyPurpose({ ...flow(), evidenceCount: 5 }, [idle]), true);
  assert.equal(deferWeeklyPurpose({ ...next, evidenceCount: 5 }, backlog), false);
});

test("a recent refusal is scoped to the routine and a single refusal never vetoes a new job", () => {
  const ids = ["calendar.calendar.list", "calendar.event.list"];
  const task = proposal("new", { capabilityIds: ids });
  const sibling = proposal("different", { capabilityIds: ids });
  const alternative = proposal("other", { capabilityIds: ids.toReversed() });
  const signal = routineSignal(task)!;
  assert.equal(signal, routineSignal(sibling));
  assert.notEqual(signal, routineSignal(proposal("other", { capabilityIds: [...ids, "todos.list.list"] })));
  assert.notEqual(signal, routineSignal(alternative));
  assert.notEqual(signal, routineSignal(proposal("moved", { capabilityIds: ids, observedDepartment: "north" })));
  for (const extra of [
    { recurringDay: 1 },
    { documentStamp: "terms" },
    { approvalRoute: true },
    { capabilityIds: [...ids, ids[0]] },
  ])
    assert.equal(routineSignal({ ...task, draftPayload: { ...task.draftPayload, ...extra } }), undefined);
  const rank = (votes: LearningCapture[]) => {
    const work = { cleanDays: 3, editedDays: 0, fewerRequests: 1, verifiedSources: 0 };
    const items = rankOffers(
      [sibling, alternative],
      new Map([
        [sibling.id, work],
        [alternative.id, work],
      ]),
      "ada",
      now,
      votes,
      [],
      new Map(),
    );
    assert.ok(!JSON.stringify(items).includes(signal));
    return suggestedSkills(items).map((p) => p.id);
  };
  const first = { ...choice("one", task), objectTypes: [preferenceGroup(task)!, signal] };
  const second = { ...first, id: "two" };
  assert.deepEqual(rank([first, first]), ["other", "different"]);
  assert.deepEqual(rank([first, second]), ["other"]);
  assert.deepEqual(rank([first, { ...second, createdAt: now - 45 * day }]), ["other"]);
  assert.deepEqual(rank([first, { ...second, createdAt: now - 91 * day }]), ["other", "different"]);
  assert.deepEqual(rank([first, second].map((c) => ({ ...c, createdAt: now - 31 * day }))), ["other"]);
  assert.deepEqual(rank([first, second].map((c) => ({ ...c, createdAt: now - 90 * day }))), ["different", "other"]);
  assert.deepEqual(rank([first, { ...second, deletedSinceCapture: true }]), ["other", "different"]);
});

test("a monthly review does not release declined work when the clock crosses 30 days", () => {
  const p = proposal("renewal", { objectTypes: ["Accounts"], capabilityIds: ["todos.list.list", "todos.item.list"] });
  const votes = [30, 60].map((age) => ({
    ...choice(String(age), p),
    objectTypes: [preferenceGroup(p)!, routineSignal(p)!, subjectSignal(p)!],
    createdAt: now - age * day,
  }));
  const evidence = new Map([
    [p.id, { cleanDays: 5, editedDays: 0, fewerRequests: 1, verifiedSources: 0, continued: true }],
  ]);
  for (const delta of [-day, -1, 0, 1, day]) {
    const ranked = rankOffers([p], evidence, "ada", now + delta, votes, [], new Map());
    assert.equal(suggestedSkills(ranked).length, 0);
  }
  assert.equal(feedbackWeight(now + 1, now), 0);
  assert.equal(feedbackWeight(now - 90 * day, now), 0);
  assert.ok(feedbackWeight(now - 30 * day, now) - feedbackWeight(now - 30 * day - 1, now) < 0.000001);
});

test("a clean related method cannot override a correction on the same sequence", () => {
  const ids = ["calendar.calendar.list", "calendar.event.list"];
  const item = proposal("today", { capabilityIds: ids });
  const prior = (id: string, capabilityIds: string[]) => ({
    ...proposal(id, { assetId: id, capabilityIds }),
    status: "accepted" as const,
    decidedAt: now - day,
    decidedBy: "ada",
  });
  const work = { cleanDays: 3, editedDays: 0, fewerRequests: 1, verifiedSources: 0 };
  const evaluate = (adverseDays: number, verifiedDays = 0) => {
    const ranked = rankOffers(
      [item],
      new Map([[item.id, work]]),
      "ada",
      now,
      [],
      [prior("same", ids), prior("related", [...ids, "todos.item.list"])],
      new Map([
        ["same", { verifiedDays, adverseDays }],
        ["related", { verifiedDays: 2, adverseDays: 0 }],
      ]),
    );
    return suggestedSkills(ranked).length;
  };
  assert.equal(evaluate(2), 0);
  assert.equal(evaluate(1, 1), 0);
  assert.equal(evaluate(0), 1);
  assert.equal(evaluate(0, 2), 1);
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

test("a returning employee needs fresh work and cannot inherit prior delivery or refusal history", () => {
  const before = proposal("routine", { assetId: "saved" });
  const fresh = proposal("routine", { afterTransfer: true, evidenceAfter: now - day });
  const saved = { ...before, status: "accepted" as const, decidedBy: "ada", decidedAt: now - 2 * day };
  const votes = ["a", "b"].map((id) => ({ ...choice(id, before), createdAt: now - day }));
  function review(cleanDays: number, verifiedSources = 0, sustained = false, continued = false) {
    return rankOffers(
      [fresh],
      new Map([[fresh.id, { cleanDays, verifiedSources, sustained, continued, editedDays: 0, fewerRequests: 1 }]]),
      "ada",
      now,
      votes,
      [saved],
      new Map([["saved", { adverseDays: 0, verifiedDays: 2 }]]),
    );
  }
  const pending = review(3);
  const rank = pending[0].draftPayload.recommendation as { preference: number; results: number };
  assert.equal(rank.results, 0);
  assert.equal(rank.preference, 0);
  assert.equal(suggestedSkills(pending).length, 0);
  assert.equal(suggestedSkills(review(4)).length, 0);
  assert.equal(suggestedSkills(review(4, 0, true)).length, 0);
  assert.equal(suggestedSkills(review(5, 0, true, true)).length, 1);
  assert.equal(suggestedSkills(review(3, 1)).length, 1);
});

test("two independent periods can confirm a transferred duty without inflating recent work or clearing a refusal", () => {
  const item = proposal("review", {
    afterTransfer: true,
    objectTypes: ["Dispatch"],
    capabilityIds: ["calendar.calendar.list", "todos.item.list"],
  });
  const work = (age: number): LearningCapture => ({
    ...choice(String(age), item),
    kind: "trajectory",
    outcome: "accepted",
    createdAt: now - age * day,
  });
  const recent = [1, 4, 8].map(work);
  const eligible = (prior: LearningCapture[], refused = false) => {
    const evidence = workEvidence(recent, (at) => String(Math.floor(at / day)), 1, 0, prior);
    assert.equal(evidence.cleanDays, 3);
    const vote = {
      ...choice("refusal", item),
      objectTypes: [preferenceGroup(item)!, routineSignal(item)!, subjectSignal(item)!],
    };
    return suggestedSkills(
      rankOffers([item], new Map([[item.id, evidence]]), "ada", now, refused ? [vote] : [], [], new Map()),
    ).length;
  };
  const earlier = [31, 34, 38].map(work);
  assert.equal(eligible(earlier), 1);
  assert.equal(eligible(earlier, true), 0);
  assert.equal(eligible([work(31), work(31), work(35)]), 0);
  assert.equal(eligible([...earlier, { ...work(37), outcome: "edited" }]), 0);
});

test("a sustained extension after reassignment needs continuing work on the same subject and in the same scope", () => {
  const ids = ["calendar.calendar.list", "todos.list.list"];
  const short = proposal("short", { afterTransfer: true, capabilityIds: ids, objectTypes: ["Exceptions"] });
  const extended = proposal("long", {
    afterTransfer: true,
    capabilityIds: [...ids, "todos.item.list"],
    objectTypes: [" EXCEPTIONS "],
  });
  function review(changes: Record<string, unknown> = {}, sustained = true, continued = true) {
    const work = { cleanDays: 4, editedDays: 0, fewerRequests: 1, verifiedSources: 0, sustained: true };
    const items = rankOffers(
      [extended, { ...short, draftPayload: { ...short.draftPayload, ...changes } }],
      new Map([
        [short.id, { ...work, continued }],
        [extended.id, { ...work, sustained, continued: false }],
      ]),
      "ada",
      now,
      [],
      [],
      new Map(),
    );
    return suggestedSkills(items).some((p) => p.id === extended.id);
  }
  assert.equal(review(), true);
  assert.equal(review({}, false), false);
  assert.equal(review({}, true, false), false);
  for (const changes of [
    { objectTypes: ["Escalations"] },
    { objectTypes: [] },
    { observedDepartment: "elsewhere" },
    { observedDuties: "new" },
    { observedProject: "other" },
    { capabilityIds: ids.toReversed() },
    { documentStamp: "old" },
  ]) {
    assert.equal(review(changes), false);
  }
});

test("fresh repeated work on a different subject can recover from tool-level fatigue", () => {
  const method = (label: string) =>
    proposal(label, { capabilityIds: ["todos.list.list", "todos.item.list"], objectTypes: [label] });
  const previous = method("Road repairs"),
    fresh = method("Supplier renewals");
  const votes = ["a", "b"].map((id) => ({
    ...choice(id, previous),
    objectTypes: [preferenceGroup(previous)!, routineSignal(previous)!, subjectSignal(previous)!],
  }));
  const consider = (p: LearningProposalRecord, history: LearningCapture[], days: number[], reduction = 1) => {
    const observations = days.map((d) => ({
      ...choice(String(d), p),
      createdAt: now - d * day,
      outcome: "accepted" as const,
    }));
    const work = workEvidence(observations, String, reduction, 0);
    return suggestedSkills(rankOffers([p], new Map([[p.id, work]]), "ada", now, history, [], new Map()), now);
  };
  const days = [24, 20, 16, 6, 2];
  const recent = votes.slice(0, 1);
  const burst = [12, 9, 7, 3, 1];
  assert.equal(consider(previous, recent, burst).length, 0);
  assert.equal(consider(previous, recent, days).length, 1);
  assert.equal(consider(fresh, recent, burst).length, 1);
  assert.equal(consider(previous, [{ ...recent[0], userId: "other" }], burst).length, 1);
  assert.equal(consider(previous, [{ ...recent[0], createdAt: now - 91 * day }], burst).length, 1);
  assert.equal(consider(previous, votes, days).length, 0);
  assert.equal(consider(method("  ROAD repairs "), votes, days).length, 0);
  assert.equal(consider(fresh, votes, days).length, 1);
  assert.equal(consider(fresh, votes, [24, 20, 16, 6, 6]).length, 0);
  assert.equal(consider(fresh, votes, [24, 20, 16, 12, 6], 2).length, 1);
  assert.equal(consider(previous, votes, [24, 20, 16, 12, 6], 2).length, 0);
  assert.equal(consider({ ...fresh, createdAt: now - 30 * day }, votes, days).length, 0);
  assert.equal(
    consider(
      fresh,
      votes.map((c) => ({ ...c, objectTypes: c.objectTypes.slice(0, 2) })),
      days,
    ).length,
    0,
  );
  assert.ok(!JSON.stringify(votes.map((v) => v.objectTypes)).includes("Road repairs"));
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
