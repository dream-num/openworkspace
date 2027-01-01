import assert from "node:assert/strict";
import { test } from "node:test";
import type { SummaryItem } from "@open-workspace/core/call-artifacts";
import { combineOverviews, overviewFromPoints, overviewInputs } from "./overview.ts";

function point(text: string, startMs: number, kind: SummaryItem["kind"] = "decision"): SummaryItem {
  return {
    kind,
    text,
    evidence: [{ segmentId: String(startMs), transcriptRevision: 3, startMs, endMs: startMs + 100 }],
  };
}

test("a long recap resolves the final agreement to original passages, even across reductions", async () => {
  const parts = Array.from({ length: 22 }, (_, i) => point(String(i).padEnd(900, " "), i * 100));
  let requests = 0;
  const recap = await combineOverviews(parts, async (entries) => {
    requests++;
    const last = entries.at(-1)!;
    return { text: last.text, sources: [last.id, last.id] };
  });
  assert.ok(requests > 2);
  assert.deepEqual(recap, { text: "21", evidence: parts.at(-1)!.evidence });
  await assert.rejects(
    combineOverviews(parts, async () => ({ text: "No source", sources: ["not-in-this-section"] })),
    /unknown meeting section/,
  );
});

test("a correction in a later section without an overview still reaches the final summary", async () => {
  const early = point("The budget is 300,000.", 0);
  const intro = { ...early, kind: "overview" };
  const correction = point("Correction accepted. The final budget is 500,000.", 4000);
  const sources = overviewInputs([[intro, early], [], [correction]]);
  const recap = await combineOverviews(sources, async (entries) => {
    assert.deepEqual(
      entries.map((entry) => entry.text),
      [intro.text, correction.text],
    );
    return { text: correction.text, sources: [entries[1].id] };
  });
  assert.deepEqual(recap, { text: correction.text, evidence: correction.evidence });
  assert.deepEqual(overviewInputs([[early], [correction]]), []);
});

test("older or edited minutes use distinct conclusions and tasks without requesting a model", async () => {
  const points = [
    point("Maybe Friday", 0, "topic"),
    point("Agreed on Monday.", 100),
    point("Send the plan.", 200, "action"),
  ];
  assert.deepEqual(overviewFromPoints(points), {
    text: "Agreed on Monday. Send the plan.",
    evidence: [...points[1].evidence, ...points[2].evidence],
  });
  assert.equal(overviewFromPoints([]), undefined);
  assert.equal(overviewFromPoints([points[1], points[1]]), undefined);
  assert.equal(await combineOverviews([], async () => assert.fail()), undefined);
});
