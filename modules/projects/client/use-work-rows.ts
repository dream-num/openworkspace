import { rowLayout, rowWindow, trackAt, useGridViewport } from "@open-workspace/client-core/ui/DataGrid";
import { useInputsChanged } from "@open-workspace/client-core/ui/lifecycle";
import { useMemo, useRef, useState } from "react";
import type { ProjectItem } from "./project-sources";
import type { Work } from "./use-work";
import { listGroups } from "./work-groups";
import { outline } from "./WorkTable";

export function rowKey(item: ProjectItem) {
  return item.kind === "task" ? item.id : JSON.stringify([item.kind, item.id, item.start]);
}

export function useListProjection(w: Work, items: ProjectItem[], activeId?: string) {
  const [folded, fold] = useState(new Set<string>());
  const projection = useMemo(() => {
    const quick = w.canEdit && !!w.goal.scheduleId && !w.levels.includes("state") && w.view.scope !== "event";
    const groups = (w.view.layout === "list" ? listGroups(w, items) : []).map((group) => {
      const depth = group.path.length;
      const leaf = !group.closed && depth === w.levels.length;
      const owner = group.path.find(([field]) => field === "owner");
      return {
        ...group,
        depth,
        lines: leaf ? outline(w, group.items, folded) : [],
        quick: leaf && quick && (!owner || w.model.people.has(owner[1])),
      };
    });
    const lines = groups.flatMap((section) => section.lines);
    return {
      sections: groups,
      groupsByRow: groups.flatMap((group, index) => group.lines.map(() => index)),
      rows: lines.map((line) => line.item),
      hierarchical: lines.some((line) => line.branch),
    };
  }, [w, items, folded]);

  const [match, setMatch] = useState<string>();
  if (useInputsChanged(w.viewportKey, activeId)) setMatch(undefined);
  function moveMatch(reverse: boolean) {
    const { rows } = projection;
    if (!rows.length) return;
    const index = rows.findIndex((item) => rowKey(item) === match);
    const start = index < 0 && reverse ? 0 : index;
    setMatch(rowKey(rows[(start + (reverse ? -1 : 1) + rows.length) % rows.length]));
  }
  return { ...projection, folded, fold, match, moveMatch };
}

export function useWorkRows(
  w: Work,
  { sections, rows, hierarchical, groupsByRow }: ReturnType<typeof useListProjection>,
) {
  const table = useRef<HTMLDivElement>(null);
  const viewport = useGridViewport(table, "--pw-row-size", !!w.view.compact);
  const { offsets, slots, blocks, blockAt } = useMemo(
    () => rowLayout(sections, viewport.height),
    [sections, viewport.height],
  );
  const { virtual, first, end } = rowWindow(offsets, viewport.top, viewport.size);
  const current = trackAt(offsets, viewport.top);
  const block = blocks[blockAt[current]];
  const trail =
    block && block.header >= 0 && current > block.header
      ? block.section.path.map(([field, value], index) => ({
          key: JSON.stringify(block.section.path.slice(0, index + 1)),
          count: block.section.items.length,
          name: w.model.options.get(field)?.find((option) => option.id === value)?.name ?? w.label("ungrouped"),
        }))
      : [];
  function locate(key: string) {
    const group = blocks.find((entry) => entry.section.key === key);
    if (group && table.current) table.current.scrollTop = offsets[group.header] ?? 0;
  }
  const visible = (index: number) => index >= first && index < end;
  const visibleBlocks = virtual ? blocks.slice(blockAt[first], blockAt[end - 1] + 1) : blocks;
  const windowed = visibleBlocks.map(({ section, gap, header, start, offset, add }) => {
    const skip = Math.max(0, first - start);
    const lines = section.lines.slice(skip, Math.max(0, end - start));
    return {
      ...section,
      lines,
      gap: visible(gap),
      heading: visible(header),
      quick: visible(add),
      offset: offset + skip,
    };
  });
  function reveal(index: number) {
    if (virtual && !visible(slots[index]) && table.current) table.current.scrollTop = offsets[slots[index]];
  }
  return {
    table,
    rows,
    groupsByRow,
    viewport,
    trail,
    locate,
    virtual,
    first: offsets[first],
    after: offsets[offsets.length - 1] - offsets[end],
    sections: windowed,
    hierarchical,
    reveal,
  };
}
