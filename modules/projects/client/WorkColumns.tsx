import { useT } from "@open-workspace/client-core/i18n";
import { displayNumber } from "@open-workspace/client-core/localization";
import { columnWindow, gridColumns, useGridResize } from "@open-workspace/client-core/ui/DataGrid";
import { ArrowDown, ArrowUp, ChevronDown, GripVertical } from "@open-workspace/client-core/ui/icons";
import { numericField } from "@open-workspace/core/projects";
import type { WorkView } from "@open-workspace/core/projects";
import { useRef, useState } from "react";
import type { RefObject } from "react";
import { createPortal } from "react-dom";
import type { Work } from "./use-work";
import { fieldIcon } from "./WorkCells";
import { useColumnDrag } from "./WorkColumnDrag";
import { defaultColumnWidth, freezeThrough } from "./WorkFields";
import type { useRange } from "./WorkRange";
import type { useTableMenu } from "./WorkTable";

type Columns = WorkView["columns"];

export function useColumnLayout(
  w: Work,
  columns: Columns,
  table: RefObject<HTMLDivElement | null>,
  port: { width: number; left: number },
) {
  const viewport = port.width;
  // Size the title against the original tracks. A manual resize must move the divider,
  // even when the title has room to shrink and absorb the entire drag.
  const addField = w.canEdit ? 40 : 0;
  const defaults = columns.map(({ field }) => defaultColumnWidth(field, w.model.fields.get(field)));
  const widths = columns.map((column, index) => column.width ?? defaults[index]);
  const natural = defaults.reduce((sum, width) => sum + width, addField);

  const minScrollable = 200;
  const subject = Math.max(w.model.progress.size ? 340 : 296, viewport - Math.max(natural, minScrollable));
  const desktop = viewport > 720;
  const { edges, count, limit, fields, scrolls, boundary } = gridColumns(
    widths,
    subject,
    addField,
    viewport,
    columns.filter((c) => c.pinned).length,
    minScrollable,
    desktop,
  );
  const window = columnWindow(edges, count, port.left, viewport);
  function revealColumn(index: number) {
    const element = table.current;
    if (!element || index < count || (index >= window.first && index < window.end)) return;
    const rtl = getComputedStyle(element).direction === "rtl";
    element.scrollLeft = (rtl ? -1 : 1) * Math.max(0, edges[index] - boundary);
  }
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
  const tracks = ["var(--pw-title-width)", ...widths.map((width) => width + "px")];
  if (addField) tracks.push(addField + "px");
  return {
    subject,
    window,
    revealColumn,
    fields,
    edges,
    count,
    cells,
    limit,
    boundary,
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
  const { begin, step, preview } = useGridResize(range.table, 96, 480, resize);
  const reorder = useColumnDrag(w, columns, grid, range.table);
  function resize(field: string, width: number) {
    const value = Math.round(Math.min(480, Math.max(96, width)));
    w.update({ columns: columns.map((c) => (c.field === field ? { ...c, width: value } : c)) });
  }
  const headers = grid.cells.map(({ field, style, width, edge, Icon }, index) => {
    const name = w.model.names.get(field);
    const order = w.view.sorts.findIndex((s) => s.field === field);
    const sort = w.view.sorts[order];
    const SortIcon = sort?.desc ? ArrowDown : ArrowUp;
    const selected = range.selectedColumn(index);
    return (
      <div
        key={field}
        className="pw-column-head"
        {...menu.handlers({ field })}
        style={style}
        data-fixed={!!style}
        data-edge={edge}
        data-selected={selected}
        onPointerDown={(event) => reorder.begin(event, index)}
      >
        <button
          type="button"
          title={name}
          aria-pressed={selected}
          aria-keyshortcuts="Control+Space Alt+ArrowLeft Alt+ArrowRight"
          onKeyDown={(event) => {
            if (!event.altKey || !["ArrowLeft", "ArrowRight"].includes(event.key)) return;
            event.preventDefault();
            const rtl = getComputedStyle(event.currentTarget).direction === "rtl";
            const forward = (event.key === "ArrowRight") !== rtl;
            reorder.move(event.currentTarget.parentElement!, index, index + (forward ? 1 : -1));
          }}
          onClick={(event) => {
            if (!event.detail || !reorder.dragged.current) range.selectColumn?.(field, event.shiftKey);
          }}
        >
          <span className="pw-column-grip" aria-hidden>
            <Icon size={16} />
            <GripVertical size={16} />
          </span>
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
          aria-label={w.label("columnMenu") + " · " + name}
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
          aria-valuetext={t("projects.work.columnPixels", { width })}
          onDoubleClick={() => resize(field, fitWidth(range.table.current!, index))}
          onPointerDown={(e) => begin(e, field, width)}
          onKeyDown={(e) => step(e, field, width)}
        />
      </div>
    );
  });
  return (
    <>
      {headers}
      {reorder.overlay}
      {preview &&
        range.table.current &&
        createPortal(
          <div className="pw-column-drag" aria-hidden>
            <div className="pw-column-line" style={{ insetInlineStart: preview.line }} />
            <span
              className="pw-size-preview"
              style={{ insetInlineStart: "clamp(4px, " + (preview.line + 8) + "px, 100% - 76px)" }}
            >
              {t("projects.work.columnPixels", { width: preview.width })}
            </span>
          </div>,
          range.table.current.parentElement!,
        )}
    </>
  );
}
