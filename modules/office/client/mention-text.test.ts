import assert from "node:assert/strict";
import { test } from "node:test";
import {
  holdsMention,
  mentionBody,
  mentionQuery,
  mentionSpans,
  wholeMention,
  withoutSpan,
  writableName,
} from "./mention-text.ts";

const text = (dataStream: string) => ({ dataStream: `${dataStream}\r\n` });

test("an @ that begins a word asks for a person, in a document and in a cell that is no formula", () => {
  assert.deepEqual(mentionQuery(text("Ask @li"), 7, false), { start: 4, caret: 7, search: "li" });
  assert.deepEqual(mentionQuery(text("@"), 1, true), { start: 0, caret: 1, search: "" });
  // An address, a formula, forced text and a caret elsewhere ask nothing.
  assert.equal(mentionQuery(text("ada@example"), 11, false), undefined);
  assert.equal(mentionQuery(text("=1+ @li"), 7, true), undefined);
  assert.equal(mentionQuery(text("'@li"), 4, true), undefined);
  assert.deepEqual(mentionQuery(text("=1+ @li"), 7, false), { start: 4, caret: 7, search: "li" });
  assert.equal(mentionQuery(text("Ask @li"), 2, false), undefined);
});

test("a picked person is a field with their id, styled, with a space after it; the field is found again and taken out", () => {
  const body = mentionBody({ id: "u1", name: "Lina" }, { unit: "doc-1", mentionId: "r1" });
  assert.equal(body.dataStream, "\u001f@Lina\u001e ");
  assert.deepEqual(body.customRanges?.[0], {
    rangeType: 1,
    rangeId: "r1",
    startIndex: 0,
    endIndex: 6,
    wholeEntity: false,
    properties: {
      fieldType: "APP_MENTION",
      instruction: 'APP_MENTION "u1"',
      sourceKind: "complex",
      pickedIn: "doc-1",
      mentionId: "r1",
    },
  });
  assert.deepEqual([body.textRuns?.[0].st, body.textRuns?.[0].ed], [0, 7]);

  // "Ask " + the field + " " + "now", as the cell holds it.
  const cell = {
    dataStream: `Ask ${body.dataStream}now\r\n`,
    paragraphs: [{ startIndex: 15, paragraphId: "p" }],
    customRanges: body.customRanges!.map((range) => ({ ...range, startIndex: 4, endIndex: 10 })),
    textRuns: [{ st: 4, ed: 11, ts: {} }],
  };
  assert.equal(holdsMention(cell), true);
  // Inside the field, nobody is asked for.
  assert.equal(mentionQuery(cell, 6, true), undefined);
  const [span] = mentionSpans(cell, "r1");
  assert.deepEqual(span, { start: 4, end: 12 });
  const after = withoutSpan(cell, span.start, span.end);
  assert.deepEqual(
    [after.dataStream, after.paragraphs, after.customRanges, after.textRuns],
    ["Ask now\r\n", [{ startIndex: 7, paragraphId: "p" }], [], []],
  );
  assert.equal(holdsMention(after), false);
  assert.deepEqual(mentionSpans(cell, "other"), []);
  // A pasted copy has a range id of its own and the mention's id: both copies are found, the last first.
  const twice = {
    dataStream: `${body.dataStream}${body.dataStream}\r\n`,
    customRanges: [
      { ...body.customRanges![0] },
      { ...body.customRanges![0], rangeId: "r2", startIndex: 8, endIndex: 14 },
    ],
  };
  assert.deepEqual(mentionSpans(twice, "r1"), [
    { start: 8, end: 16 },
    { start: 0, end: 8 },
  ]);
  assert.deepEqual([writableName("Lina"), writableName(" "), writableName("a\nb")], [true, false, false]);
});

test("a partial edit includes the whole mention but leaves adjacent text and other fields alone", () => {
  const body = mentionBody({ id: "u1", name: "Lina" }, { unit: "doc", mentionId: "a" });
  const range = body.customRanges![0];
  const both = {
    dataStream: body.dataStream.repeat(2),
    customRanges: [range, { ...range, rangeId: "b", startIndex: 8, endIndex: 14 }],
  };
  for (const [start, end] of [
    [0, 1],
    [6, 7],
    [3, 3],
    [1, 5],
  ]) {
    assert.deepEqual(wholeMention(both, start, end), { startOffset: 0, endOffset: 7, collapsed: false });
  }
  assert.deepEqual(wholeMention(both, 3, 10), { startOffset: 0, endOffset: 15, collapsed: false });
  for (const [start, end] of [
    [0, 0],
    [7, 7],
    [8, 8],
    [7, 8],
    [0, 7],
  ])
    assert.equal(wholeMention(both, start, end), undefined);
  assert.equal(
    wholeMention({ ...body, customRanges: [{ ...range, properties: { fieldType: "DATE" } }] }, 3, 3),
    undefined,
  );
});
