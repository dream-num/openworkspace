import assert from "node:assert/strict";
import { test } from "node:test";
import { highlights, reviewClaims } from "./highlights.ts";

const passage = (index: number, text: string) => ({ segmentId: "voice:" + index, text, language: "en" });

test("short transcripts use the original identifiers without a selection request", async () => {
  const lines = [passage(0, "We agreed on Friday.")];
  const result = await highlights(lines, async () => assert.fail("Unexpected selection"));
  assert.equal(result.passages, lines);
  assert.equal(result.originals, undefined);
});

test("a brief corrected outcome survives long remarks, with distinct aliases even when sections restart at one", async () => {
  const input = Array.from({ length: 18 }, (_, i) => passage(i, ("Report " + i).padEnd(1120, "x")));
  input[0].text = "Correction accepted.";
  let requests = 0;
  const commitments: string[] = [];
  const result = await highlights(input, async (lines) => {
    const group = JSON.parse(lines);
    assert.equal(group[0][0], 1);
    requests++;
    if (requests === 3) return { outcomes: [1], commitments: [], open: [], context: [] };
    commitments.push(group[3][2]);
    return { outcomes: [1, 2, 3], commitments: [4], open: [5], context: requests === 1 ? [1] : [] };
  });
  assert.equal(requests, 3);
  assert.equal(result.passages[0].text, input[0].text);
  assert.deepEqual(
    result.passages.slice(1).map((p) => p.text),
    commitments,
  );
  assert.equal(result.originals?.get("18"), "voice:17");
  assert.ok(result.work?.some((s) => s.text === input[3].text));
  await assert.rejects(
    highlights(input, async () => ({ outcomes: [], commitments: [], open: [], context: [18] })),
    /outside the source/,
  );
});

test("a passage that fits the provider budget is allowed above the selection target", async () => {
  const input = [passage(0, "a".repeat(15000)), passage(1, "b".repeat(4000))];
  const result = await highlights(input, async () => assert.fail("Singleton sections need no selection"));
  assert.equal(result.passages.at(-1)?.text, input.at(-1)?.text);
});

test("an evidence review can only drop claims and cannot hide an invalid source", async () => {
  const batch = [passage(1, "We decided to stay."), passage(2, "Should we go?")];
  const kept = { kind: "decision", text: "Stay.", segments: ["voice:1"] };
  const suggestion = { kind: "decision", text: "Go.", segments: ["voice:2"] };
  assert.deepEqual(await reviewClaims([kept, suggestion], batch, async () => [2]), [kept]);
  await assert.rejects(
    reviewClaims([kept], batch, async () => [0]),
    /unknown summary item/,
  );
  await assert.rejects(
    reviewClaims([kept], [], async () => [1]),
    /outside the source/,
  );
});

test("the decision reviewer sees later replies, without expanding the allowed citation set", async () => {
  const transcript = [passage(0, "Use the old entrance."), passage(1, "No, the lift is closed.")];
  const original = [{ ...transcript[0], segmentId: "1" }];
  const suggestion = { text: "Use the old entrance.", segments: ["1"] };
  const reviewed = await reviewClaims(
    [suggestion],
    original,
    async (input) => {
      assert.deepEqual(JSON.parse(input).following, [["2", transcript[1].text]]);
      return [1];
    },
    transcript,
  );
  assert.deepEqual(reviewed, []);
  await assert.rejects(
    reviewClaims([{ ...suggestion, segments: ["2"] }], original, async () => [], transcript),
    /outside the source/,
  );
});

test("a tutorial can keep steps and examples across sections without drafting assignments", async () => {
  const input = ["Open the report.", "Select a date.", "For example, Monday.", "Check the totals."].map((text, i) =>
    passage(i, text.padEnd(5000, "x")),
  );
  const result = await highlights(input, async (lines) => ({
    outcomes: [],
    commitments: [],
    open: [],
    context: JSON.parse(lines).map(([id]: [number]) => id),
  }));
  assert.deepEqual(
    result.passages.map((p) => p.text),
    [input[0].text, input[2].text, input[3].text],
  );
  assert.deepEqual(result.work, []);
});

test("a second correction can change a commitment without repeating the owner", async () => {
  const input = [
    passage(0, "Ada will send the report by Monday."),
    passage(1, "Cost corrected to 5k."),
    passage(2, "Correction to its deadline. Friday."),
    ...Array.from({ length: 20 }, (_, i) => passage(i + 3, ("Appendix " + i).padEnd(1120, "x"))),
  ];
  const result = await highlights(input, async (lines) => {
    const first = JSON.parse(lines)[0][2];
    return first === input[0].text
      ? { outcomes: [], commitments: [1], open: [], context: [2, 3] }
      : { outcomes: [], commitments: [], open: [], context: [] };
  });
  assert.deepEqual(
    result.work?.map((p) => p.text),
    input.slice(0, 3).map((p) => p.text),
  );
  assert.ok(result.passages.some((p) => p.text === input[2].text));
});

test("the narrative can see a later commitment that resolves a previously unknown date", async () => {
  const input = [
    passage(0, "We agreed to meet but the date for the report is open."),
    passage(1, "Ada will send the report on Friday."),
    ...Array.from({ length: 20 }, (_, i) => passage(i + 2, ("Other " + i).padEnd(1120, "x"))),
  ];
  let first = true;
  const result = await highlights(input, async (lines) => {
    if (first) {
      first = false;
      return { outcomes: [1], commitments: [2], open: [1], context: [] };
    }
    return { outcomes: JSON.parse(lines).length === 2 ? [1] : [], commitments: [], open: [], context: [] };
  });
  assert.deepEqual(
    result.passages.map((p) => p.text),
    input.slice(0, 2).map((p) => p.text),
  );
});

test("a false saving does not erase an independently supported launch budget", async () => {
  const cited = [passage(0, "We set the budget at 12.5 million.")];
  const item = {
    kind: "decision",
    text: "Budget\n\nThe cap is 12.5 million. The team saved 8 million.",
    segments: ["voice:0"],
  };
  const result = await reviewClaims([item], cited, async (request) => {
    const { claims } = JSON.parse(request);
    assert.equal(claims.length, 2);
    return [2];
  });
  assert.equal(result[0].text, "Budget\n\nThe cap is 12.5 million.");
  assert.equal(result[0].segments, item.segments);
  assert.equal((await reviewClaims([item], cited, async () => [1])).length, 0);
});
