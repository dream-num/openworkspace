import assert from "node:assert/strict";
import test from "node:test";
import type { FeedbackRecord } from "@open-workspace/core/ai-feedback";
import { classifyDelivery } from "@open-workspace/core/learning";
import {
  appliedRequest,
  assetValue,
  flowActivation,
  flowActivity,
  flowHistories,
  idleWeeklyDraft,
  flowStarted,
  scheduleReview,
  withFeedback,
} from "./asset-value.ts";
import type { Observation } from "./asset-value.ts";

const day = 86_400_000;
const now = 100 * day;
test("a busy flow does not hide another flow's complete history or cause unbounded reads", async () => {
  const ids = Array.from({ length: 12 }, (_, i) => String(i));
  const calls: (string | undefined)[] = [];
  const { runs, incomplete } = await flowHistories(ids, async (limit, flow) => {
    calls.push(flow);
    if (flow === "2") return undefined;
    if (flow === "1") return [{ flow }];
    if (flow && flow !== "0") return [];
    return Array.from({ length: limit }, (_, i) => ({ flow: flow ?? (i === 0 ? "1" : "0") }));
  });
  assert.equal(calls.length, 9);
  assert.equal(runs.filter((r) => r.flow === "1").length, 1);
  assert.equal(incomplete.has("1"), false);
  assert.deepEqual([...incomplete], ["0", "2", "8", "9", "10", "11"]);
  const denied = await flowHistories(ids, async () => undefined);
  assert.equal(denied.incomplete.size, ids.length);
  const empty = await flowHistories(ids, async () => []);
  assert.equal(empty.incomplete.size, 0);
});
test("a recent rehearsal can prompt a schedule review without earning a live completion", () => {
  const saved = now - 7 * day;
  assert.equal(scheduleReview(saved, now - 1, saved), undefined);
  assert.equal(scheduleReview(saved, now, saved - 1), undefined);
  assert.equal(scheduleReview(saved, now, now + 1), undefined);
  assert.equal(scheduleReview(saved, now + 15 * day, saved), undefined);
  assert.equal(scheduleReview(saved, now, now, saved + 1), undefined);
  const advice = scheduleReview(saved, now, now);
  assert.equal(advice?.action, "schedule");
  assert.equal(advice?.completed, 0);
});

test("only a subsequent completed personal task can evidence adoption of a decision", () => {
  const request = { type: "approvals.request", id: "A", available: true };
  const task = {
    id: "one",
    owner: { id: "ada" },
    state: "done",
    completedBy: "ada",
    createdAt: "2026-01-03",
    completedAt: "2026-01-04",
    source: request,
  };
  const adopted = (patch: Partial<typeof task>) =>
    appliedRequest([{ ...task, ...patch }], "A", "ada", Date.parse("2026-01-02"), Date.parse("2026-01-05"));
  assert.ok(adopted({}));
  for (const invalid of [
    { id: "approval:A" },
    { owner: { id: "bob" } },
    { completedBy: "bob" },
    { state: "todo" },
    { createdAt: "2026-01-01" },
    { completedAt: "2026-01-02" },
    { completedAt: "2026-01-06" },
    { source: { ...request, available: false } },
    { source: { ...request, id: "B" } },
  ])
    assert.equal(adopted(invalid), false);
});

const skill = { kind: "skill" as const, id: "allocation" };
const event = (daysAgo: number, result: Observation["result"], output = String(daysAgo)): Observation => ({
  ...skill,
  revision: 1,
  output,
  result,
  at: now - daysAgo * day,
});
const decide = (observations: Observation[]) => assetValue(skill, "1", observations, now, true);
const rating = (outputId: string, verdict: "bad" | "good", createdAt: number): FeedbackRecord => ({
  id: outputId,
  outputId,
  workspace: "one",
  userId: "ada",
  outputKind: "copilot_answer",
  level: 2,
  channel: "page",
  reasons: [],
  knowledgeSources: [],
  evalCandidateState: "none",
  verdict,
  createdAt,
});

test("a rate change needs comparable earlier tasks and two distinct deliveries", () => {
  const before = { tasks: 4, edited: 2 };
  const first: Observation = { ...event(5, "completed"), delivery: "unchanged" };
  const revised: Observation = { ...event(4, "completed"), delivery: "edited", combinedActions: 3 };
  const uses = [first, revised, { ...event(1, "completed"), delivery: "unchanged" as const }, event(2, "corrected")];
  const value = assetValue(skill, "1", uses, now, true, before);
  assert.equal(value?.deliveries, 3);
  assert.equal(value?.edited, 1);
  assert.equal(value?.corrected, 1);
  assert.equal(value?.action, "keep");
  assert.equal(value?.fewerRequests, undefined);
  assert.equal(value?.editRateChange, 1 / 3 - 0.5);
  assert.equal(assetValue(skill, "1", [first, first], now, true, before)?.editRateChange, undefined);
  assert.equal(assetValue(skill, "1", uses, now, true, { tasks: 2, edited: 1 })?.editRateChange, undefined);
});

test("editing every delivery does not suppress a skill without evidence of mistakes", () => {
  const uses: Observation[] = [3, 2, 1].map((daysAgo) => ({
    ...event(daysAgo, "completed"),
    combinedActions: 3,
    delivery: "edited",
  }));
  const value = assetValue(skill, "1", uses, now, true, { tasks: 4, edited: 1 });
  assert.equal(value?.action, "keep");
  assert.equal(value?.corrected, 0);
  assert.equal(value?.editRateChange, 0.75);
  assert.equal(value?.fewerRequests, undefined);
  withFeedback(uses, [rating("1", "bad", now), rating("2", "bad", now)]);
  assert.equal(decide(uses)?.action, "update");
  assert.equal(decide(uses)?.corrected, 2);
});

test("repeated views count once and absent evidence remains unknown", () => {
  const flow = { kind: "flow" as const, id: "audit" };
  const run = { ...event(2, "completed"), ...flow, outcome: "opened" as const };
  const other = { ...event(1, "completed"), ...flow, outcome: "unobserved" as const };
  const value = assetValue(flow, "1", [run, run, other], now, false);
  assert.equal(value?.completed, 2);
  assert.equal(value?.opened, 1);
  assert.equal(value?.unobserved, 1);
  assert.equal(value?.failed, 0);
});

test("retries, old revisions, unrelated assets and future or expired observations do not inflate value", () => {
  const a = event(1, "completed");
  const value = decide([
    a,
    a,
    event(91, "completed"),
    event(-1, "completed"),
    { ...event(2, "failed"), revision: 2 },
    { ...event(3, "corrected"), id: "other" },
  ]);
  assert.equal(value?.action, "keep");
  assert.equal(value?.completed, 1);
  assert.equal(value?.failed, 0);
  assert.equal(value?.corrected, 0);
  assert.equal(decide([]), undefined);
});

test("review repeated errors across days, then recover on verified executions", () => {
  const failed = [event(3, "failed"), event(4, "failed"), event(5, "conflict")];
  assert.equal(decide([failed[0], event(3, "failed", "retry")])?.action, "keep");
  assert.equal(decide(failed.slice(0, 2))?.action, "update");
  assert.equal(decide(failed)?.action, "retire");
  assert.equal(decide([...failed, event(1, "completed"), event(2, "completed")])?.action, "retire");
  const delivered = [1, 2].map((n) => ({ ...event(n, "completed"), delivery: "unchanged" as const }));
  assert.equal(decide([...failed, ...delivered])?.action, "keep");
  assert.equal(assetValue(skill, "1", failed, now + 31 * day, true)?.action, "keep");
  withFeedback(failed, [rating("3", "good", now)]);
  assert.equal(decide(failed)?.failed, 3);
});

test("one busy day cannot erase two days of corrections or manufacture sustained benefit", () => {
  const clean = (daysAgo: number, output: string): Observation => ({
    ...event(daysAgo, "completed", output),
    delivery: "unchanged",
  });
  const repeated = [clean(0, "one"), clean(0, "two"), clean(0, "three")];
  const held = decide([...repeated, event(1, "corrected"), event(2, "failed")]);
  assert.equal(held?.action, "update");
  assert.equal(held?.adverseDays, 2);
  assert.equal(held?.verifiedDays, 1);
  assert.equal(decide([...repeated, clean(1, "four"), event(2, "completed")])?.verifiedDays, 2);
  assert.equal(decide([event(0, "completed"), event(1, "completed")])?.verifiedDays, 0);
  assert.equal(decide([...repeated, event(0, "corrected")])?.verifiedDays, 0);
  assert.equal(
    decide([event(1, "failed"), event(2, "failed"), event(3, "failed"), ...repeated, clean(1, "four")])?.action,
    "update",
  );
});

test("skipped schedules, queued work and cancellations do not prove execution", () => {
  for (const state of ["queued", "suppressed", "cancelled"]) assert.equal(flowStarted(state), false);
  for (const state of ["running", "waiting", "retrying", "done", "failed"]) assert.equal(flowStarted(state), true);
});

test("inventory distinguishes an off draft from a pause and a newer unactivated revision", () => {
  const draft = { draftRevision: 2, enabled: false };
  const enabled = { ...draft, activeRevision: 2, enabledBy: { id: "ada" }, enabled: true };
  assert.equal(flowActivation(draft, "2", "ada"), "draft");
  assert.equal(flowActivation(enabled, "2", "ada"), "enabled");
  assert.equal(flowActivation({ ...enabled, enabled: false }, "2", "ada"), "paused");
  assert.equal(flowActivation({ ...enabled, activeRevision: 1 }, "2", "ada"), "changed");
  assert.equal(flowActivation(enabled, "3", "ada"), "unknown");
  assert.equal(flowActivation(enabled, "2", "bob"), "unknown");
  assert.equal(flowActivation(undefined, "2", "ada"), "unknown");
});

test("only untouched original drafts can age into the four-week backlog", () => {
  const draft = flowActivity(now - 28 * day, now, [], [], false, "draft");
  assert.equal(idleWeeklyDraft(draft, now), true);
  assert.equal(idleWeeklyDraft(draft, now - 1), false);
  assert.equal(idleWeeklyDraft(draft, now, now - day), false);
  assert.equal(idleWeeklyDraft({ ...draft, started: true }, now), false);
  assert.equal(idleWeeklyDraft({ ...draft, partial: true }, now), false);
  for (const activation of ["paused", "enabled", "changed", "unknown"] as const)
    assert.equal(idleWeeklyDraft({ ...draft, activation }, now), false);
});

test("draft age and successful jobs alone cannot establish sustained business use", () => {
  const saved = now - 55 * day;
  const runs = [now - 28 * day, now - 7 * day, now];
  const observe = (launches: number[], used: number[], partial = false) =>
    flowActivity(saved, now, launches, launches, partial, "enabled", used);
  assert.equal(observe([], []).sustainedReuse, undefined);
  assert.equal(observe(runs.slice(1), runs).sustainedReuse, undefined);
  const hidden = flowActivity(saved, now, runs, runs, false, "enabled");
  assert.equal(hidden.started, true);
  assert.equal(hidden.outcomeDays, undefined);
  assert.equal(hidden.sustainedReuse, undefined);
  assert.equal(observe(runs, []).sustainedReuse, false);
  assert.equal(observe(runs, [runs[1], runs[1], now - day]).outcomeDays, 1);
  assert.equal(observe(runs, runs, true).sustainedReuse, undefined);
  assert.equal(observe(runs, runs).sustainedReuse, true);
  assert.equal(observe(runs, runs.slice(1)).sustainedReuse, false);
});

test("only a successful live history across four weeks establishes ongoing use", () => {
  const at = now - 35 * day;
  const runs = [at, at + 14 * day, at + 28 * day];
  assert.equal(flowActivity(at, now, [], [], false).started, false);
  assert.equal(flowActivity(at, now, runs, [], false).active, false);
  assert.equal(flowActivity(at, now, runs, runs.slice(0, 2), false).active, false);
  assert.equal(flowActivity(at, now, runs, runs, false).active, true);
  assert.equal(flowActivity(at, now + 21 * day, runs, runs, false).active, false);
  assert.equal(flowActivity(at, now, runs, [], true).active, undefined);
  assert.equal(flowActivity(at, now, runs, runs, true).firstRunAt, undefined);
  assert.equal(flowActivity(at, at + day, runs, runs, false).active, undefined);
  assert.equal(flowActivity(at, now, [at - 1, now + 1], [], false).started, false);
});

test("ambiguous feedback cannot penalize both layout preferences", () => {
  const notes = ["heading", "format"].map((id) => ({ ...event(2, "completed"), kind: "memory" as const, id }));
  withFeedback(notes, [rating("2", "bad", now)]);
  assert.ok(notes.every((note) => note.result === "completed"));
});

test("promotion requires a human endorsement and eligible personal work across days", () => {
  const uses = [event(1, "completed"), event(2, "completed"), event(3, "completed")];
  assert.equal(decide(uses)?.action, "keep");
  withFeedback(uses, [
    rating("1", "good", now),
    rating("1", "bad", now - 1),
    { ...rating("2", "bad", now), skillId: "unrelated" },
  ]);
  assert.equal(decide(uses)?.action, "keep", "a frequent single lookup has no demonstrated reduction");
  uses[0].combinedActions = 3;
  assert.equal(decide(uses)?.action, "keep", "bare completions cannot establish repeat value");
  uses[1].outcome = "opened";
  assert.equal(decide(uses)?.action, "keep");
  uses[2].outcome = "applied";
  assert.equal(decide(uses)?.action, "promote");
  assert.equal(decide([...uses, uses[0]])?.fewerRequests, 2);
  assert.equal(assetValue(skill, "1", uses, now, false)?.action, "keep");
  const memory = { ...skill, kind: "memory" as const };
  assert.equal(
    assetValue(
      memory,
      "1",
      uses.map((use) => ({ ...use, ...memory })),
      now,
      true,
    )?.action,
    "keep",
  );
  withFeedback(uses, [rating("2", "bad", now), rating("3", "bad", now)]);
  assert.equal(decide(uses)?.action, "update");
});

test("private delivery comparison separates layout, explicit sign-off and changed amounts", () => {
  const draft = "Return 6 units at 14:30.";
  assert.equal(classifyDelivery(draft, draft), "sent");
  assert.equal(classifyDelivery(draft, draft.replace(" at ", "\n at ")), "format");
  assert.equal(classifyDelivery(draft, draft + "\nDuty lead"), "edited");
  assert.equal(classifyDelivery(draft, draft + "\nDuty lead", "Duty lead"), "signature");
  assert.equal(classifyDelivery(draft, draft + "\nAwait approval", "Ada"), "edited");
  assert.equal(classifyDelivery(draft, draft + "\nChanged terms\nAda", "Ada"), "edited");
  assert.equal(classifyDelivery(draft, draft + "\n-- \nAda", "Ada"), "signature");
  assert.equal(classifyDelivery(draft, draft + "\n\u2014 Ada", "Ada"), "signature");
  assert.equal(classifyDelivery(draft, draft + "\nAda", "Bob"), "edited");
  assert.equal(classifyDelivery(draft, "Return 7 units at 14:30.\nAda", "Ada"), "business");
  assert.equal(classifyDelivery(draft, "Return 6 units at 14:35."), "business");
  assert.equal(classifyDelivery("Amount -5", "Amount 5"), "business");
  assert.equal(classifyDelivery("Amount 1,500", "Amount 1.500"), "edited");
  assert.equal(classifyDelivery("Amend the terms", "Do not change the terms"), "edited");
  assert.equal(classifyDelivery("A B", "AB"), "edited");
});

test("a revision needs recent completed multi-action corrections on independent days", () => {
  const correction = (days: number): Observation => ({
    ...event(days, "completed"),
    combinedActions: 2,
    delivery: "business",
  });
  const first = correction(2);
  assert.equal(decide([first, correction(1)])?.correctionDays, 2);
  for (const other of [
    { ...first, output: "retry" },
    { ...correction(1), revision: 2 },
    { ...correction(1), combinedActions: 1 },
    { ...correction(1), delivery: "signature" as const },
    { ...correction(1), delivery: "format" as const },
    { ...correction(1), result: "failed" as const },
    correction(31),
  ])
    assert.equal(decide([first, other])?.correctionDays, 1);
});

test("signatures and layout are raw edits, repeated business corrections call for review", () => {
  const uses: Observation[] = [
    { ...event(4, "completed"), delivery: "format", combinedActions: 3 },
    { ...event(3, "completed"), delivery: "signature", combinedActions: 3 },
  ];
  const good = assetValue(skill, "1", uses, now, true);
  assert.equal(good?.verifiedDays, 2);
  assert.equal(good?.edited, 2);
  assert.equal(good?.fewerRequests, 4);
  assert.equal(good?.corrected, 0);
  uses.push({ ...event(2, "endorsed"), delivery: "business" }, { ...event(1, "corrected"), delivery: "business" });
  const changed = assetValue(skill, "1", uses, now, true);
  assert.equal(changed?.action, "update");
  assert.equal(changed?.corrected, 2);
  assert.equal(changed?.endorsed, 0);
  assert.equal(changed?.adverseDays, 2);
  assert.equal(changed?.completed, 2);
  const bad = { ...event(1, "corrected"), delivery: "signature" as const };
  assert.equal(assetValue(skill, "1", [bad], now, true)?.verifiedDays, 0);
});
