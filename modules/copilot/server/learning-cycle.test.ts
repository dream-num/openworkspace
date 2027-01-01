import assert from "node:assert/strict";
import test from "node:test";
import type { Observation } from "./asset-value.ts";
import { deliveryWindow, evidenceOf, replayStrategies, revisionHistory } from "./learning-cycle.ts";

const day = 86_400_000;
function trial(i: number, overrides: Partial<Observation> = {}): Observation {
  return {
    kind: "skill",
    id: "private",
    revision: 1,
    at: i * day,
    output: "run" + i,
    result: "completed",
    trial: {
      version: 1,
      caseKey: "case" + i,
      goal: "proof",
      candidate: "messages",
      difference: "gain",
      mode: "observed",
    },
    ...overrides,
  };
}
const gains = [trial(1), trial(2), trial(3)];
const policy = (rows: Observation[]) => replayStrategies(rows)[0];
test("a later independent day validates a proposal and an applied choice cannot train itself", () => {
  assert.equal(policy(gains.slice(0, 1)).stage, "observe");
  const repeat = trial(2, { output: "another" });
  const applied = trial(3, { trial: { ...trial(3).trial!, mode: "applied" } });
  assert.equal(policy([repeat, ...gains.slice(0, 2), applied]).stage, "validate");
  assert.equal(policy([...gains.slice(0, 2), trial(3, { trial: trial(1).trial })]).stage, "validate");
  assert.equal(policy([...gains, trial(0, { result: "corrected", adverseAt: 4 * day })]).stage, "withdrawn");
  const released = policy(gains);
  assert.equal(released.stage, "released");
  assert.equal(released.validatedAt, 3 * day);
  assert.deepEqual(policy(gains.toReversed()), released);
  for (const override of [
    { result: "corrected" },
    { result: "failed" },
    { delivery: "business" },
    { trial: { ...trial(4).trial!, difference: "loss" } },
  ] as const) {
    const rows = [...gains, trial(4, override)];
    assert.equal(policy(rows).stage, "withdrawn");
    assert.equal(policy([...rows, trial(5)]).stage, "observe");
  }
  const alternative = trial(4, { trial: { ...trial(4).trial!, candidate: "events" } });
  assert.equal(policy([...gains, alternative]).wins, 1);
  assert.equal(policy([...gains, alternative, trial(4, { output: "another" })]), undefined);
  assert.equal(
    policy([trial(1, { delivery: "edited" }), trial(2, { trial: { ...trial(2).trial!, difference: "equal" } })]),
    undefined,
  );
});
test("replay keeps the strongest evidence per output inside one revision and the business clock", () => {
  for (const kind of ["knowledge", "memory", "skill", "flow"] as const) {
    const current = trial(2, { kind });
    const corrected = { ...current, result: "corrected" as const };
    const rows = [
      trial(1, { kind }),
      trial(93, { kind }),
      trial(2, { kind, revision: 2 }),
      trial(2, { kind, id: "other" }),
      current,
      corrected,
    ];
    for (const order of [rows, rows.toReversed()]) {
      const active = revisionHistory(current, "1", order, 92 * day);
      assert.deepEqual(active, [corrected]);
      assert.deepEqual(deliveryWindow(active), { verifiedDays: 0, negative: [corrected] });
    }
  }
});
test("verified reads, tool executions and unseen outputs cannot count as business delivery", () => {
  assert.equal(evidenceOf(trial(0, { trial: undefined })), "executed");
  assert.equal(evidenceOf(trial(1)), "checked");
  const rows = [
    ...gains,
    trial(4, { outcome: "unobserved" }),
    trial(5, { delivery: "edited" }),
    trial(6, { delivery: "format" }),
    trial(7, { outcome: "applied" }),
    trial(8, { outcome: "opened" }),
  ];
  assert.equal(deliveryWindow(rows).verifiedDays, 3);
  assert.equal(deliveryWindow(rows.slice(0, 5)).verifiedDays, 0);
});
