import type { DeskWidget, WidgetSize } from "@open-workspace/core/desk";

/*
 * Where the widgets of a desk stand. The saved arrangement is only an order: each widget takes the first free place
 * that fits, so the same list fills six columns, four columns and a phone, and no saved coordinate can go stale.
 */

export type Columns = 4 | 6;
export interface Place {
  x: number;
  y: number;
  w: number;
  h: number;
}

const spans: Record<WidgetSize, readonly [number, number]> = {
  icon: [1, 1],
  small: [2, 2],
  medium: [4, 2],
  large: [4, 4],
  xlarge: [6, 4],
};

/** Columns and rows of a size. The largest turns upright where there are only four columns. */
export function spanOf(size: WidgetSize, columns: Columns): readonly [number, number] {
  return size === "xlarge" && columns === 4 ? [4, 6] : spans[size];
}

export function place(widgets: readonly DeskWidget[], columns: Columns): { places: Map<string, Place>; rows: number } {
  const taken: boolean[][] = [];
  const places = new Map<string, Place>();
  let rows = 0;
  const free = (x: number, y: number, w: number, h: number) => {
    for (let row = y; row < y + h; row++)
      for (let column = x; column < x + w; column++) if (taken[row]?.[column]) return false;
    return true;
  };
  for (const { widget, size } of widgets) {
    const [w, h] = spanOf(size, columns);
    let x = 0;
    let y = 0;
    while (!free(x, y, w, h))
      if (++x > columns - w) {
        x = 0;
        y++;
      }
    for (let row = y; row < y + h; row++)
      for (let column = x; column < x + w; column++) (taken[row] ??= [])[column] = true;
    places.set(widget, { x, y, w, h });
    rows = Math.max(rows, y + h);
  }
  return { places, rows };
}

export function moved(widgets: readonly DeskWidget[], id: string, index: number): DeskWidget[] {
  const item = widgets.find(({ widget }) => widget === id);
  if (!item) return [...widgets];
  const rest = widgets.filter((entry) => entry !== item);
  rest.splice(Math.max(0, Math.min(index, rest.length)), 0, item);
  return rest;
}

/** A smaller widget can fill the same gap before or after a larger one. Skip those invisible steps. */
export function moveTargets(widgets: readonly DeskWidget[], columns: Columns) {
  const { places } = place(widgets, columns);
  function next(id: string, index: number, by: number) {
    const from = places.get(id)!;
    for (let at = index + by; at >= 0 && at < widgets.length; at += by) {
      const to = place(moved(widgets, id, at), columns).places.get(id)!;
      if (from.y !== to.y || from.x !== to.x) return { index: at, horizontal: from.y === to.y };
    }
  }
  return new Map(
    widgets.map(({ widget }, index) => [
      widget,
      {
        earlier: next(widget, index, -1),
        later: next(widget, index, 1),
      },
    ]),
  );
}

export const resized = (widgets: readonly DeskWidget[], id: string, size: WidgetSize): DeskWidget[] =>
  widgets.map((entry) => (entry.widget === id ? { ...entry, size } : entry));

/**
 * On phones a small card moved across a wide one can refill an earlier gap and skip the target
 * row. Move the wide card across the small card and any neighbor sharing its row, provided
 * the two rows exchange places and everything else stays put.
 */
function acrossWideRow(
  widgets: readonly DeskWidget[],
  columns: Columns,
  places: Map<string, Place>,
  from: Place,
  y: number,
) {
  const small = widgets.filter(({ widget }) => {
    const spot = places.get(widget)!;
    return spot.y === from.y && spot.w === from.w && spot.h === from.h;
  });
  const upward = y < from.y;
  const wide = widgets.find(({ widget }) => {
    const spot = places.get(widget)!;
    return spot.w === columns && (upward ? spot.y + spot.h === from.y : from.y + from.h === spot.y);
  });
  if (!wide) return;
  const neighbor = places.get(wide.widget)!;
  const row = upward ? neighbor.y : from.y + neighbor.h;
  if (Math.abs(row - y) >= neighbor.h / 2) return;
  const wideRow = upward ? neighbor.y + from.h : from.y;
  const order = moved(widgets, wide.widget, widgets.indexOf(small[0]));
  const next = place(order, columns).places;
  for (const entry of widgets) {
    const before = places.get(entry.widget)!;
    const after = next.get(entry.widget)!;
    const expected = entry === wide ? wideRow : small.includes(entry) ? row : before.y;
    if (after.x !== before.x || after.y !== expected) return;
  }
  return { order, row };
}

/**
 * The order in which a widget held at this place, in cells, would stand closest to it. The order it has already wins
 * over one that is only a little closer, so that the desk does not flicker between two while the pointer rests.
 */
export function orderAt(
  widgets: readonly DeskWidget[],
  id: string,
  x: number,
  y: number,
  columns: Columns,
): DeskWidget[] {
  const { places } = place(widgets, columns);
  const from = places.get(id);
  if (!from) return [...widgets];
  const distance = (at: Place) => Math.hypot(at.x - x, at.y - y);
  let best = [...widgets];
  let least = distance(from) - 0.25;
  for (let index = 0; index < widgets.length; index++) {
    const order = moved(widgets, id, index);
    const far = distance(place(order, columns).places.get(id)!);
    if (far < least) {
      best = order;
      least = far;
    }
  }
  if (from.w * 2 === columns && Math.abs(y - from.y) > from.h / 2) {
    const swapped = acrossWideRow(widgets, columns, places, from, y);
    if (swapped && Math.hypot(from.x - x, swapped.row - y) < least) return swapped.order;
  }
  return best;
}

/** Only the widgets on the grid trade places. Empty widgets and unavailable apps keep their saved slots. */
export function reordered(all: readonly DeskWidget[], order: readonly DeskWidget[]): DeskWidget[] {
  const visible = new Set(order.map(({ widget }) => widget));
  let index = 0;
  return all.map((entry) => (visible.has(entry.widget) ? order[index++] : entry));
}
