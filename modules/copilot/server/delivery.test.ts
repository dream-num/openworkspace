import assert from "node:assert/strict";
import test from "node:test";
import { delivery, DEVICE_ACT } from "@open-workspace/copilot-contracts";
import type { RunStep } from "@open-workspace/copilot-contracts";

const step = (change: Partial<RunStep> = {}): RunStep => ({
  call: "first",
  capability: "office.document.create",
  effect: "write",
  target: false,
  title: "Create",
  at: 1,
  outcome: "done",
  outputFile: "sheet",
  ...change,
});
const file = { id: "sheet", name: "Summary", kind: "sheet", parentId: "folder" };
const doc = { name: "Summary", kind: "doc", parentId: "folder" };

test("delivery needs one accessible receipt per requested file, independent of the order", () => {
  assert.equal(delivery("done", [step()]).taskOutcome, "unverified");
  assert.equal(delivery("done", [step()], [doc, file], [file]).taskOutcome, "partial");
  assert.equal(delivery("done", [step()], [file, file], [file, file]).taskOutcome, "partial");
  assert.equal(delivery("done", [step()], [file], [{ ...file, parentId: "other" }]).taskOutcome, "failed");
  assert.equal(delivery("done", [step()], [file], [{ ...file, name: "Other" }]).taskOutcome, "failed");
  assert.equal(delivery("done", [step()], [doc], [{ ...doc, id: "unrelated" }]).taskOutcome, "failed");
  const both = [step(), step({ outputFile: "second" })];
  const actual = [file, { ...file, id: "second" }];
  assert.equal(delivery("done", both, [{ kind: "sheet" }, file], actual).taskOutcome, "success");
  assert.equal(delivery("done", both, [file], actual).taskOutcome, "unverified");
  assert.equal(delivery("done", [step({ outputWorktree: "private" })], [file], [file]).taskOutcome, "unverified");
});

test("failed writes, including lost acknowledgements, remain visible after a different save", () => {
  const failed = step({ outcome: "failed", outputFile: undefined, issue: { code: "unavailable", task: "original" } });
  const result = delivery("done", [failed, step({ call: "second" })], [file], [file]);
  assert.equal(result.taskOutcome, "partial");
  assert.deepEqual(result.recovery, {
    code: "unavailable",
    task: "original",
    nextAction: "check_original_task",
    safeToReplay: false,
    writeState: "unknown",
    call: "first",
  });
  assert.equal(delivery("done", [failed]).taskOutcome, "failed");
  assert.equal(delivery("failed", [step()]).taskOutcome, "partial");
});

test("an unresolved write takes precedence over a lookup miss or a declined step", () => {
  const write = step({ call: "save", outcome: "conflict", outputFile: undefined });
  const miss = step({ call: "search", effect: "none", outcome: "failed", outputFile: undefined });
  const declined = step({ call: "cancel", outcome: "declined", outputFile: undefined });
  assert.equal(delivery("done", [write, miss]).recovery?.call, "save");
  assert.equal(delivery("done", [write, declined]).recovery?.call, "save");
  assert.equal(delivery("done", [miss]).recovery?.writeState, "not_attempted");
});

test("an empty board fails a populated checklist, an unreadable one remains unverified", () => {
  const board = { id: "board", kind: "board" };
  const steps = [step({ outputFile: board.id })];
  assert.equal(delivery("done", steps, [board], [board]).taskOutcome, "unverified");
  assert.equal(delivery("done", steps, [board], [{ ...board, itemCount: 0 }]).taskOutcome, "partial");
  assert.equal(delivery("done", steps, [{ ...board, minimumItems: 0 }], [board]).taskOutcome, "success");
  assert.equal(
    delivery("done", steps, [{ ...board, minimumItems: 4 }], [{ ...board, itemCount: 3 }]).taskOutcome,
    "partial",
  );
});

test("a correction must identify the failed call, and cannot clear an unknown write", () => {
  const failure = step({ call: "bad", outcome: "failed", outputFile: undefined, issue: { code: "invalid_input" } });
  assert.equal(delivery("done", [failure, step()], [file], [file]).taskOutcome, "partial");
  assert.equal(delivery("done", [failure, step({ corrects: "bad" })], [file], [file]).taskOutcome, "recovered");
  const retry = step({ ...failure, call: "retry", corrects: "bad" });
  const fixed = step({ corrects: "retry" });
  assert.equal(delivery("done", [failure, retry, fixed], [file], [file]).taskOutcome, "recovered");
  assert.equal(delivery("done", [failure, retry, step()], [file], [file]).taskOutcome, "partial");
  assert.equal(
    delivery("done", [failure, retry, { ...fixed, capability: "office.slide.compile" }], [file], [file]).taskOutcome,
    "partial",
  );
  const unknown = step({ ...failure, issue: { code: "unavailable" } });
  assert.equal(delivery("done", [unknown, retry, fixed], [file], [file]).taskOutcome, "partial");
  assert.equal(delivery("done", [unknown, step({ corrects: "bad" })], [file], [file]).taskOutcome, "partial");
});

test("approval, rejection, throttling, version conflicts and cancellation are not retry instructions", () => {
  for (const state of ["waiting", "running", "cancelled"]) {
    assert.deepEqual(delivery(state, [step()], [file], [file]), { taskOutcome: state });
  }
  for (const [code, nextAction] of [
    ["forbidden", "review_access"],
    ["conflict", "reload"],
    ["rate_limited", "wait"],
    ["invalid_input", "correct_input"],
  ] as const) {
    const result = delivery("done", [step({ outcome: "failed", issue: { code }, outputFile: undefined })]);
    assert.equal(result.recovery?.nextAction, nextAction);
    assert.equal(result.recovery?.safeToReplay, false);
  }
  assert.equal(delivery("done", [step({ retried: true })], [file], [file]).taskOutcome, "recovered");
});

test("a command that failed for a program on the person's computer asks them for nothing", () => {
  const tried = step({ capability: DEVICE_ACT, effect: "external", outcome: "failed", outputFile: undefined });
  assert.deepEqual(delivery("done", [tried]), { taskOutcome: "unverified" });
  assert.equal(delivery("done", [tried, step()], [file], [file]).taskOutcome, "success");
  assert.equal(delivery("failed", [tried]).taskOutcome, "failed");
  assert.ok(delivery("done", [tried, step({ outcome: "failed" })]).recovery);
});
