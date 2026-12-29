import assert from "node:assert/strict";
import { test } from "node:test";
import { rowLayout, rowWindow, gridColumns, columnWindow, trackAt } from "./grid-layout.ts";

test("nested headings, group gaps and quick entry occupy space without consuming cell coordinates", () => {
  const layout = rowLayout(
    [
      { depth: 1, quick: false, lines: [] },
      { depth: 2, quick: true, lines: ["first", "second"] },
      { depth: 1, quick: false, lines: [] },
      { depth: 2, quick: false, lines: [] },
      { depth: 2, quick: true, lines: ["last"] },
    ],
    34,
  );
  assert.deepEqual(layout.offsets, [0, 44, 88, 122, 156, 192, 204, 248, 292, 336, 370, 406]);
  assert.deepEqual(layout.slots, [2, 3, 9]);
  assert.deepEqual(layout.blockAt, [0, 1, 1, 1, 1, 2, 2, 3, 4, 4, 4]);
  assert.deepEqual(
    layout.blocks.map((block) => block.offset),
    [0, 0, 2, 2, 2],
  );
  assert.deepEqual(rowWindow(layout.offsets, 0, 100), { virtual: false, first: 0, end: 11 });
});

test("the window follows the available height and counts group headings toward the rendering limit", () => {
  const lines = Array.from({ length: 50 }, (_, i) => i);
  const flat = rowLayout([{ depth: 0, quick: false, lines }], 40);
  assert.deepEqual(rowWindow(flat.offsets, 0, 400), { virtual: false, first: 0, end: 50 });
  const grouped = rowLayout([{ depth: 1, quick: false, lines }], 40);
  const top = grouped.offsets[grouped.slots[15]];
  const tall = rowWindow(grouped.offsets, top, 640);
  const short = rowWindow(grouped.offsets, top, 160);
  assert.ok(tall.virtual && short.virtual);
  assert.equal(short.first, tall.first);
  assert.equal(tall.end - short.end, 12);
  assert.ok(grouped.offsets[short.end] >= top + 160);
});

test("a window at a distant row includes that row and clamps after collapsing a large group", () => {
  const groups = Array.from({ length: 1000 }, () => ({ depth: 1, quick: true, lines: ["task"] }));
  const { slots, offsets } = rowLayout(groups, 40);
  const target = slots[900];
  const { first, end } = rowWindow(offsets, offsets[target], 400);
  assert.ok(first <= target && end > target && end - first < 40);
  const folded = rowLayout(groups.slice(0, 100), 40);
  const last = rowWindow(folded.offsets, offsets[target], 400);
  assert.equal(last.end, folded.offsets.length - 1);
  assert.ok(folded.offsets[last.first] <= folded.offsets[last.end] - 400);
});

test("the render window remains bounded across large projections and narrower screens", () => {
  for (const count of [1000, 10000, 50000]) {
    const { offsets } = rowLayout([{ depth: 0, quick: false, lines: Array.from({ length: count }) }], 40);
    for (const top of [0, count * 20 + 13, count * 40]) {
      const { first, end } = rowWindow(offsets, top, 720);
      assert.ok(end - first <= 35);
      assert.ok(offsets[first] <= top && offsets[end] >= Math.min(top + 720, count * 40));
    }
  }
  const widths = Array.from({ length: 120 }, (_, i) => (i % 2 ? 120 : 200));
  const { edges, count, boundary } = gridColumns(widths, 300, 40, 960, 5, 200, true);
  assert.equal(count, 2);
  assert.equal(boundary, 620);
  assert.equal(trackAt(edges, edges[60]), 60);
  assert.equal(trackAt(edges, edges[60] - 1), 59);
  const middle = columnWindow(edges, count, edges[60] - boundary, 960);
  assert.equal(middle.first, 58);
  assert.ok(middle.end > 60 && middle.end - middle.first < 10);
  assert.equal(columnWindow(edges, count, edges[120] - 960, 960).end, 120);
  const phone = gridColumns(widths, 300, 40, 390, 5, 200, false);
  assert.equal(phone.boundary, 0);
  assert.equal(phone.count, 0);
  assert.equal(columnWindow(edges, 0, 0, 390).first, 0);
});
