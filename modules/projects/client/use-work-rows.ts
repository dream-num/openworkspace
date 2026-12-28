import { useLayoutEffect, useMemo, useRef, useState } from "react";
import type { ProjectItem } from "./project-sources";
import type { Work } from "./use-work";
import { groups } from "./WorkBoard";
import { outline } from "./WorkTable";

// Headers and add buttons take up space but are never selection or paste targets.
export function useWorkRows(w: Work, items: ProjectItem[], folded: Set<string>) {
  const table = useRef<HTMLDivElement>(null);
  const { sections, slots, rows, total, hierarchical } = useMemo(() => {
    const all = w.group ? groups(w, items) : [{ id: "", name: "", items, color: "slate" }];
    const rows: ProjectItem[] = [];
    const slots: number[] = [];
    let total = 0;
    const quick = w.canEdit && w.goal.scheduleId && w.group !== "state";
    const sections = all.map((section) => {
      const closed = !!w.group && w.collapsed.includes(section.id);
      const lines = closed ? [] : outline(w, section.items, folded);
      const header = w.group ? total++ : -1;
      const start = total;
      const offset = rows.length;
      for (const line of lines) {
        slots.push(total++);
        rows.push(line.item);
      }
      const add =
        quick &&
        (w.group || w.view.scope !== "event") &&
        !closed &&
        (w.group !== "owner" || w.model.people.has(section.id))
          ? total++
          : -1;
      return { ...section, lines, closed, header, start, offset, add };
    });
    const hierarchical = sections.some((section) => section.lines.some((line) => line.branch));
    return { sections, slots, rows, total, hierarchical };
  }, [w, items, folded]);
  const virtual = total > 50;
  const [viewport, set] = useState({ start: 0, size: 40 });
  const height = useRef(40);
  useLayoutEffect(() => {
    const element = table.current!;
    if (!virtual) return;
    function measure() {
      height.current = parseFloat(getComputedStyle(element).getPropertyValue("--pw-row-size"));
      const size = Math.ceil(element.clientHeight / height.current) + 16;
      const start = Math.max(0, Math.floor(element.scrollTop / height.current) - 8);
      set((old) => (old.size === size && old.start === start ? old : { start, size }));
    }
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    element.addEventListener("scroll", measure);
    return () => {
      element.removeEventListener("scroll", measure);
      observer.disconnect();
    };
  }, [virtual, total, w.view.compact]);
  const first = virtual ? Math.min(viewport.start, Math.max(0, total - viewport.size)) : 0;
  const end = virtual ? Math.min(first + viewport.size, total) : total;
  const visible = (index: number) => index >= first && index < end;
  const windowed = sections.flatMap((section) => {
    const skip = Math.max(0, first - section.start);
    const lines = section.lines.slice(skip, Math.max(0, end - section.start));
    const heading = visible(section.header);
    const quick = visible(section.add);
    if (!lines.length && !heading && !quick) return [];
    return [{ ...section, lines, heading, quick, offset: section.offset + skip }];
  });
  function reveal(index: number) {
    if (virtual && !visible(slots[index]) && table.current) table.current.scrollTop = slots[index] * height.current;
  }
  return {
    table,
    rows,
    virtual,
    first,
    after: total - end,
    sections: windowed,
    hierarchical,
    reveal,
    ids: sections.map((section) => section.id),
  };
}
