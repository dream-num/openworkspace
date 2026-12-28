import assert from "node:assert/strict";
import { test } from "node:test";
import { widgetSizes } from "@open-workspace/core/desk";
import type { DeskWidget, WidgetSize } from "@open-workspace/core/desk";
import { moved, moveTargets, orderAt, place, reordered, resized, spanOf } from "./layout.ts";
import type { Columns } from "./layout.ts";

const desk = (...entries: [string, WidgetSize][]): DeskWidget[] =>
  entries.map(([widget, size]) => ({ widget: "app." + widget, size }));
const at = (widgets: DeskWidget[], columns: Columns) =>
  Object.fromEntries([...place(widgets, columns).places].map(([id, { x, y }]) => [id.slice(4), [x, y]]));
const ids = (widgets: DeskWidget[]) => widgets.map(({ widget }) => widget.slice(4)).join("");

test("each widget takes the first free place that fits, on six columns and on four", () => {
  const widgets = desk(["a", "medium"], ["b", "small"], ["c", "icon"], ["d", "large"], ["e", "icon"]);
  assert.deepEqual(at(widgets, 6), { a: [0, 0], b: [4, 0], c: [0, 2], d: [1, 2], e: [5, 2] });
  assert.deepEqual(at(widgets, 4), { a: [0, 0], b: [0, 2], c: [2, 2], d: [0, 4], e: [3, 2] });
  assert.equal(place(widgets, 6).rows, 6);
  assert.equal(place([], 6).rows, 0);
});

test("no two widgets overlap and none leaves the grid, whatever the order and sizes", () => {
  for (const columns of [4, 6] as const) {
    for (let seed = 0; seed < 60; seed++) {
      const widgets = Array.from({ length: 1 + (seed % 12) }, (_, i) => ({
        widget: "app.w" + i,
        size: widgetSizes[(seed * 7 + i * i * 3 + i) % 5],
      }));
      const { places, rows } = place(widgets, columns);
      const cells = new Set<string>();
      for (const { x, y, w, h } of places.values()) {
        assert.ok(x >= 0 && x + w <= columns && y + h <= rows);
        for (let i = 0; i < w * h; i++) {
          const cell = [x + (i % w), y + Math.floor(i / w)].join();
          assert.ok(!cells.has(cell), `${columns} columns, seed ${seed}: ${cell}`);
          cells.add(cell);
        }
      }
      assert.equal(places.size, widgets.length);
    }
  }
});

test("the largest size turns upright on four columns", () => {
  assert.deepEqual(
    [spanOf("xlarge", 6), spanOf("xlarge", 4)],
    [
      [6, 4],
      [4, 6],
    ],
  );
});

test("moves skip a gap that the same widget would fill again and stop at the last visible position", () => {
  const widgets = desk(["a", "medium"], ["b", "small"], ["c", "medium"]);
  const wide = moveTargets(widgets, 6);
  assert.deepEqual(wide.get("app.c")?.earlier, { index: 0, horizontal: false });
  assert.deepEqual(wide.get("app.b")?.earlier, { index: 0, horizontal: true });
  assert.equal(wide.get("app.b")?.later, undefined);
  const narrow = moveTargets(widgets, 4);
  assert.deepEqual(narrow.get("app.c")?.earlier, { index: 1, horizontal: false });
  assert.deepEqual(narrow.get("app.b")?.later, { index: 2, horizontal: false });
});

test("each enabled move goes in the direction its arrow indicates, across mixed sizes", () => {
  for (const columns of [4, 6] as const) {
    for (const first of widgetSizes)
      for (const second of widgetSizes)
        for (const third of widgetSizes) {
          const widgets = desk(["a", first], ["b", second], ["c", third]);
          const { places } = place(widgets, columns);
          for (const [id, targets] of moveTargets(widgets, columns)) {
            const from = places.get(id)!;
            for (const [direction, target] of [
              [-1, targets.earlier],
              [1, targets.later],
            ] as const) {
              if (!target) continue;
              const to = place(moved(widgets, id, target.index), columns).places.get(id)!;
              assert.equal(target.horizontal, from.y === to.y);
              assert.equal(Math.sign(target.horizontal ? to.x - from.x : to.y - from.y), direction);
            }
          }
        }
  }
});

test("a held widget goes where it stands closest, and stays while the pointer rests", () => {
  const widgets = desk(["a", "small"], ["b", "small"], ["c", "small"]);
  assert.equal(ids(orderAt(widgets, "app.a", 4, 0, 6)), "bca");
  assert.equal(ids(orderAt(widgets, "app.c", 0, 0, 6)), "cab");
  assert.equal(ids(orderAt(widgets, "app.a", 1, 0, 6)), "abc");
  assert.equal(ids(orderAt(widgets, "app.b", 2.1, 0.3, 6)), "abc");
  assert.equal(ids(orderAt([], "app.a", 0, 0, 6)), "");
});

test("a card can cross a full row on a phone without disturbing the rows around it", () => {
  const widgets = desk(
    ["a", "medium"],
    ["b", "small"],
    ["c", "medium"],
    ["d", "medium"],
    ["e", "small"],
    ["f", "small"],
    ["g", "small"],
  );
  const start = at(widgets, 4);
  const upward = orderAt(widgets, "app.e", 2, 0, 4);
  assert.deepEqual(at(upward, 4), { ...start, a: [0, 2], b: [0, 0], e: [2, 0] });
  assert.deepEqual(orderAt(upward, "app.e", 2, 2, 4), widgets);
  for (const [id, x] of [
    ["app.f", 0],
    ["app.g", 2],
  ] as const) {
    const next = orderAt(widgets, id, x, 6, 4);
    assert.deepEqual(at(next, 4), { ...start, d: [0, 8], f: [0, 6], g: [2, 6] });
    assert.deepEqual(orderAt(next, id, x, 6, 4), next);
  }
});

test("a small card can cross a taller neighbor in either direction on a phone", () => {
  for (const size of ["large", "xlarge"] as const) {
    const widgets = desk(["a", "small"], ["b", "small"], ["c", size], ["d", "medium"]);
    const height = spanOf(size, 4)[1];
    // Each pointer move starts from the previous preview, including while crossing the middle of the tall card.
    let next = widgets;
    for (let y = 0; y <= height; y += 0.5) next = orderAt(next, "app.b", 2, y, 4);
    assert.deepEqual(at(next, 4), { c: [0, 0], a: [0, height], b: [2, height], d: [0, height + 2] });
    for (let y = height; y >= 0; y -= 0.5) next = orderAt(next, "app.b", 2, y, 4);
    assert.deepEqual(at(next, 4), at(widgets, 4));
  }
});

test("the last small card moves up one row even when an earlier gap was filled late", () => {
  const widgets = desk(["a", "small"], ["b", "medium"], ["c", "small"], ["d", "small"]);
  const next = orderAt(widgets, "app.d", 0, 2, 4);
  assert.deepEqual(at(next, 4), { a: [0, 0], c: [2, 0], d: [0, 2], b: [0, 4] });
  assert.deepEqual(at(orderAt(next, "app.d", 0, 4, 4), 4), at(widgets, 4));
});

test("moving and resizing leave the other widgets as they are", () => {
  const widgets = desk(["a", "small"], ["b", "medium"], ["c", "icon"]);
  assert.equal(ids(moved(widgets, "app.a", 99)), "bca");
  assert.equal(ids(moved(widgets, "app.c", -1)), "cab");
  assert.deepEqual(moved(widgets, "app.x", 0), widgets);
  assert.deepEqual(
    resized(widgets, "app.b", "small").map(({ size }) => size),
    ["small", "small", "icon"],
  );
});

test("moving visible widgets leaves empty and unavailable widgets at their saved sizes and positions", () => {
  const all = desk(["a", "small"], ["x", "large"], ["b", "medium"], ["y", "icon"]);
  assert.deepEqual(reordered(all, [all[2], all[0]]), [all[2], all[1], all[0], all[3]]);
  assert.deepEqual(reordered(all, []), all);
});
