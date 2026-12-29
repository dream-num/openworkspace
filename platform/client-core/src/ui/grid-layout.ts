// Only record rows have cell coordinates. The other tracks occupy pixels
// in the same scroll surface, including when their DOM is outside the window.
export const groupHeaderHeight = 44;
export const groupGap = 12;
export const addRowHeight = 36;

type Section = { depth: number; lines: readonly unknown[]; quick: boolean };

export function rowLayout<T extends Section>(
  sections: T[],
  rowHeight: number,
  sizes = { groupGap, groupHeaderHeight, addRowHeight },
) {
  const offsets = [0];
  const slots: number[] = [];
  const blockAt: number[] = [];
  function append(height: number) {
    const index = offsets.length - 1;
    offsets.push(offsets[index] + height);
    return index;
  }
  const blocks = sections.map((section, index) => {
    const gap = index > 0 && section.depth === 1 ? append(sizes.groupGap) : -1;
    const header = section.depth ? append(sizes.groupHeaderHeight) : -1;
    const start = offsets.length - 1;
    const offset = slots.length;
    for (let i = 0; i < section.lines.length; i++) slots.push(append(rowHeight));
    const add = section.quick ? append(sizes.addRowHeight) : -1;
    while (blockAt.length < offsets.length - 1) blockAt.push(index);
    return { section, gap, header, start, offset, add };
  });
  return { offsets, slots, blocks, blockAt };
}

export function rowWindow(offsets: number[], top: number, height: number) {
  const total = offsets.length - 1;
  if (total <= 50) return { virtual: false, first: 0, end: total };
  const at = (y: number) => trackAt(offsets, y);
  // Collapsing a large group can leave the old scroll position beyond the new end.
  const y = Math.min(top, Math.max(0, offsets[total] - height));
  return { virtual: true, first: Math.max(0, at(y) - 8), end: Math.min(total, at(y + height) + 9) };
}

// End-exclusive edges work for both variable height rows and variable width columns.
export function trackAt(offsets: number[], y: number) {
  let low = 0,
    high = offsets.length - 1;
  while (low < high) {
    const middle = Math.floor((low + high) / 2);
    if (offsets[middle + 1] <= y) low = middle + 1;
    else high = middle;
  }
  return low;
}

export function gridColumns(
  widths: number[],
  leading: number,
  trailing: number,
  viewport: number,
  pinned: number,
  minimum: number,
  fixed: boolean,
) {
  const edges = [leading];
  for (const width of widths) edges.push(edges[edges.length - 1] + width);
  const fields = edges[widths.length] - leading + trailing;
  const scrolls = leading + fields > viewport;
  let limit = fixed ? widths.length : 0;
  if (scrolls) {
    while (limit > 0 && edges[limit] > viewport - minimum) limit--;
  }
  const count = Math.min(limit, pinned);
  return { fields, edges, count, limit, scrolls, boundary: fixed ? edges[count] : 0 };
}

// Keep the headers, frozen tracks and active cell available to keyboard and pointer interaction.
export function columnWindow(edges: number[], frozen: number, scroll: number, width: number) {
  const total = edges.length - 1;
  if (total <= 20) return { first: frozen, end: total };
  // Bound the initial mount before the ResizeObserver reports the real viewport.
  const right = scroll + (width || 1200);
  return {
    first: Math.max(frozen, trackAt(edges, scroll + (frozen ? edges[frozen] : 0)) - 2),
    end: Math.min(total, trackAt(edges, right) + 3),
  };
}
