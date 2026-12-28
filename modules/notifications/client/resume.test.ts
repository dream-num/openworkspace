import assert from "node:assert/strict";
import test from "node:test";
import { resumedCard, SHORT_SNOOZE_MINUTES } from "./resume.ts";

test("repeated polls preserve the original cutoff and never extend a pause between old cards", () => {
  const now = 10_000;
  const gap = SHORT_SNOOZE_MINUTES * 60_000;
  const first = { busy: false, item: { id: "first" }, evaluatedAt: now, waitingCount: 2 };
  const quiet = resumedCard(undefined, { busy: true, focusUntil: now, waitingCount: 2 });
  assert.equal(quiet, "quiet");
  assert.equal(resumedCard(undefined, first), undefined);
  const back = resumedCard(quiet, first);
  assert.deepEqual(back, { resumedAt: now, lastId: "first", nextAt: now + gap });
  assert.equal(resumedCard(back, { ...first, evaluatedAt: now + 1 }), back);
  assert.equal(resumedCard(back, { busy: false, waitingCount: 1 }), back);
  assert.deepEqual(resumedCard(back, { ...first, item: { id: "fresh" }, evaluatedAt: now + 10 }), {
    resumedAt: now,
    lastId: "fresh",
    nextAt: now + 10 + gap,
  });
  assert.equal(resumedCard(back, { busy: false, waitingCount: 0 }), undefined);
});
