import { useT } from "@open-workspace/client-core/i18n";
import { displayNumber } from "@open-workspace/client-core/localization";
import { ArrowDown, ArrowUp, ChevronDown, GripVertical } from "@open-workspace/client-core/ui/icons";
import { numericField } from "@open-workspace/core/projects";
import type { WorkView } from "@open-workspace/core/projects";
import { useLayoutEffect, useRef, useState } from "react";
import type { RefObject } from "react";
import type { Work } from "./use-work";
import { fieldIcon } from "./WorkCells";
import { columnWidth, freezeThrough, moveColumn } from "./WorkFields";
import type { useRange } from "./WorkRange";
import type { useTableMenu } from "./WorkTable";

type Columns = WorkView["columns"];

export function useColumnLayout(w: Work, columns: Columns, table: RefObject<HTMLDivElement | null>) {
  const [viewport, measure] = useState(0);
  useLayoutEffect(() => {
    const element = table.current!;
    const resize = () => measure(element.clientWidth);
    resize();
    const observer = new ResizeObserver(resize);
    observer.observe(element);
    return () => observer.disconnect();
  }, [table]);

  const subject = w.model.progress.size ? 340 : 296;
  const widths = columns.map((c) => columnWidth(c, w.model.fields.get(c.field)));
  const fields = widths.reduce((sum, width) => sum + width, w.canEdit ? 40 : 0);
  const title = Math.max(subject, viewport - fields);
  const edges = [title];
  for (const width of widths) edges.push(edges[edges.length - 1] + width);

  // A narrower window can temporarily release fields without rewriting a shared view.
  const scrolls = subject + fields > viewport;
  const desktop = viewport > 720;
  let limit = columns.length;
  while (scrolls && limit > 0 && edges[limit] > viewport - 200) limit--;
  if (!desktop) limit = 0;
  const count = Math.min(limit, columns.filter((c) => c.pinned).length);
  const cells = columns.map(({ field: id }, index) => {
    const field = w.model.fields.get(id);
    const numeric =
      numericField(field?.kind) ||
      field?.kind === "formula" ||
      field?.kind === "rollup" ||
      (field?.kind === "lookup" && numericField(w.model.fields.get(field.sourceField ?? "")?.kind));
    const style = index < count ? { insetInlineStart: edges[index] } : undefined;
    return {
      field: id,
      width: widths[index],
      style,
      numeric,
      edge: count === index + 1,
      Icon: fieldIcon(field?.kind ?? id),
    };
  });
  const tracks = [
    "minmax(var(--pw-title-width), 1fr)",
    ...widths.map((width) => width + "px"),
    ...(w.canEdit ? ["40px"] : []),
  ];
  return {
    subject,
    fields,
    edges,
    count,
    cells,
    limit,
    boundary: desktop ? edges[count] : 0,
    desktop,
    divided: desktop && (scrolls || count > 0),
    layout: { gridTemplateColumns: tracks.join(" ") },
  };
}

type Layout = ReturnType<typeof useColumnLayout>;

export function FreezeHandle({ w, columns, grid }: { w: Work; columns: Columns; grid: Layout }) {
  const { count, limit, boundary, edges } = grid;
  const [preview, show] = useState<number>();
  const start = useRef<number | undefined>(undefined);
  const caption = (n: number) =>
    n ? w.label("pin") + " · " + w.model.names.get(columns[n - 1].field) : w.label("unpinColumn");
  function apply(next: number) {
    show(undefined);
    start.current = undefined;
    if (next !== count) w.update({ columns: freezeThrough(columns, next) });
  }
  function cancel() {
    start.current = undefined;
    show(undefined);
  }
  const target = preview !== undefined && preview <= limit ? preview : undefined;
  return (
    <>
      <span
        className="pw-freeze"
        // oxlint-disable-next-line jsx-a11y/prefer-tag-over-role -- This adjustable splitter handles pointer and keyboard input.
        role="separator"
        aria-orientation="vertical"
        // oxlint-disable-next-line jsx-a11y/no-noninteractive-tabindex -- The separator is keyboard adjustable.
        tabIndex={0}
        style={{ insetInlineStart: target === undefined ? boundary : edges[target] }}
        aria-label={w.label("freeze")}
        title={w.label("freeze")}
        aria-valuemin={0}
        aria-valuemax={limit}
        aria-valuenow={count}
        aria-valuetext={caption(count)}
        onPointerDown={(e) => {
          if (e.button !== 0) return;
          e.currentTarget.focus({ preventScroll: true });
          e.currentTarget.setPointerCapture(e.pointerId);
          start.current = e.clientX;
        }}
        onPointerMove={(e) => {
          if (start.current === undefined || !e.currentTarget.hasPointerCapture(e.pointerId)) return;
          const rtl = getComputedStyle(e.currentTarget).direction === "rtl";
          const x = boundary + (e.clientX - start.current) * (rtl ? -1 : 1);
          let next = 0;
          while (next < limit && x >= (edges[next] + edges[next + 1]) / 2) next++;
          show(next);
        }}
        onPointerUp={() => {
          if (target !== undefined) apply(target);
        }}
        onLostPointerCapture={cancel}
        onPointerCancel={cancel}
        onDoubleClick={() => apply(0)}
        onKeyDown={(e) => {
          if (e.key === "Escape") {
            cancel();
            return;
          }
          if (!["Home", "End", "ArrowLeft", "ArrowRight"].includes(e.key)) return;
          e.preventDefault();
          const forward = (e.key === "ArrowRight") !== (getComputedStyle(e.currentTarget).direction === "rtl");
          const step = Math.min(limit, Math.max(0, count + (forward ? 1 : -1)));
          apply(e.key === "Home" ? 0 : e.key === "End" ? limit : step);
        }}
      >
        <GripVertical size={16} aria-hidden />
      </span>
      {target !== undefined && (
        <>
          <span className="pw-freeze-preview" style={{ insetInlineStart: edges[target] }} />
          <span className="pw-freeze-caption">{caption(target)}</span>
        </>
      )}
    </>
  );
}

// Measure the rendered page only. Long titles outside this page must not resize a reader's view.
function fitWidth(table: HTMLElement, col: number) {
  const context = document.createElement("canvas").getContext("2d")!;
  const header = table.querySelectorAll<HTMLElement>(".pw-column-head > button:first-child")[col];
  context.font = getComputedStyle(header).font;
  let width = context.measureText(header.innerText).width + 80;
  for (const cell of table.querySelectorAll<HTMLElement>('[data-position$="-' + col + '"]')) {
    const content = cell.querySelector("bdi, button") ?? cell;
    context.font = getComputedStyle(content).font;
    const labels = cell.querySelectorAll<HTMLElement>(".pw-tag");
    const value = labels.length
      ? [...labels].reduce((sum, tag) => sum + context.measureText(tag.innerText).width + 32, 0)
      : context.measureText(cell.innerText).width + (cell.querySelector(".pw-owner") ? 58 : 0);
    width = Math.max(width, value + 28);
  }
  return Math.ceil(width);
}

export function ColumnHeaders({
  w,
  columns,
  grid,
  range,
  menu,
}: {
  w: Work;
  columns: Columns;
  grid: Layout;
  range: ReturnType<typeof useRange>;
  menu: ReturnType<typeof useTableMenu>;
}) {
  const t = useT();
  const drag = useRef<{ x: number; width: number; scale: number } | undefined>(undefined);
  const [drop, indicate] = useState<number>();
  function resize(field: string, width: number) {
    const value = Math.round(Math.min(480, Math.max(96, width)));
    w.update({ columns: columns.map((c) => (c.field === field ? { ...c, width: value } : c)) });
  }
  return grid.cells.map(({ field, style, width, edge, Icon }, index) => {
    const name = field === "due" ? t("projects.plan.dates") : w.model.names.get(field);
    const order = w.view.sorts.findIndex((s) => s.field === field);
    const sort = w.view.sorts[order];
    const SortIcon = sort?.desc ? ArrowDown : ArrowUp;
    const selected = range.selectedColumn(index);
    const insert = drop === index || (drop === index + 1 && index === columns.length - 1);
    return (
      <div
        key={field}
        className="pw-column-head"
        {...menu.handlers({ field })}
        style={style}
        data-fixed={!!style}
        data-edge={edge}
        data-selected={selected}
        data-insert={insert ? (drop === index ? "before" : "after") : undefined}
        draggable
        onDragStart={(e) => {
          e.dataTransfer.effectAllowed = "move";
          e.dataTransfer.setData("application/x-ows-column", field);
        }}
        onDragOver={(e) => {
          if (!e.dataTransfer.types.includes("application/x-ows-column")) return;
          e.preventDefault();
          const rect = e.currentTarget.getBoundingClientRect();
          const after =
            e.clientX > rect.left + rect.width / 2 !== (getComputedStyle(e.currentTarget).direction === "rtl");
          indicate(index + Number(after));
        }}
        onDragLeave={(e) => {
          if (!(e.relatedTarget instanceof Node) || !e.currentTarget.contains(e.relatedTarget)) indicate(undefined);
        }}
        onDragEnd={() => indicate(undefined)}
        onDrop={(e) => {
          const source = e.dataTransfer.getData("application/x-ows-column");
          const from = columns.findIndex((c) => c.field === source);
          if (from < 0) return;
          e.preventDefault();
          indicate(undefined);
          const to = drop === undefined ? index : drop - Number(drop > from);
          if (from !== to) w.update({ columns: moveColumn(columns, from, to) });
        }}
      >
        <button
          type="button"
          title={name}
          aria-pressed={selected}
          aria-keyshortcuts="Control+Space"
          onClick={(event) => range.selectColumn?.(field, event.shiftKey)}
        >
          <Icon size={16} aria-hidden />
          <bdi>{name}</bdi>
          {sort && (
            <span className="pw-sort" aria-label={w.label(sort.desc ? "desc" : "asc")}>
              <SortIcon size={14} />
              {w.view.sorts.length > 1 && displayNumber(order + 1)}
            </span>
          )}
        </button>
        <button
          type="button"
          className="pw-column-menu"
          aria-haspopup="menu"
          aria-label={w.label("columnMenu") + " · " + w.model.names.get(field)}
          onClick={(e) => menu.launch(e, { field })}
        >
          <ChevronDown size={16} />
        </button>
        <span
          className="pw-resize"
          // oxlint-disable-next-line jsx-a11y/prefer-tag-over-role -- This adjustable splitter handles pointer and keyboard input.
          role="separator"
          aria-orientation="vertical"
          // oxlint-disable-next-line jsx-a11y/no-noninteractive-tabindex -- The separator is keyboard adjustable.
          tabIndex={0}
          title={w.label("autoWidth")}
          aria-label={w.label("width") + " · " + name}
          aria-valuemin={96}
          aria-valuemax={480}
          aria-valuenow={width}
          onDoubleClick={() => resize(field, fitWidth(range.table.current!, index))}
          onPointerDown={(e) => {
            if (e.button !== 0) return;
            e.preventDefault();
            e.stopPropagation();
            drag.current = {
              x: e.clientX,
              width,
              scale: getComputedStyle(e.currentTarget).direction === "rtl" ? -1 : 1,
            };
            e.currentTarget.setPointerCapture(e.pointerId);
          }}
          onPointerMove={(e) => {
            const start = drag.current;
            if (start && e.currentTarget.hasPointerCapture(e.pointerId))
              resize(field, start.width + (e.clientX - start.x) * start.scale);
          }}
          onLostPointerCapture={() => {
            drag.current = undefined;
          }}
          onKeyDown={(e) => {
            if (e.key !== "ArrowLeft" && e.key !== "ArrowRight") return;
            e.preventDefault();
            const rtl = getComputedStyle(e.currentTarget).direction === "rtl";
            resize(field, width + ((e.key === "ArrowRight") !== rtl ? 8 : -8));
          }}
        />
      </div>
    );
  });
}
