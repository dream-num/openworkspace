import { useT } from "@open-workspace/client-core/i18n";
import { composing } from "@open-workspace/client-core/text";
import { useInputsChanged } from "@open-workspace/client-core/ui/lifecycle";
import { TextField } from "@open-workspace/client-core/ui/TextField";
import { useEffect, useMemo, useRef, useState } from "react";
import type { ClipboardEvent, KeyboardEvent, MouseEvent as ReactMouseEvent } from "react";
import type { ProjectItem } from "./project-sources";
import type { Work } from "./use-work";
import type { useWorkRows } from "./use-work-rows";
import { formatCell, parseCell, validInput, writableCell } from "./work-grid";
import type { GridArea } from "./work-grid";

interface Point {
  row: number;
  col: number;
}
interface Area {
  start: Point;
  end: Point;
  extra?: GridArea[];
}

function bounds({ start, end }: Area) {
  return {
    top: Math.min(start.row, end.row),
    bottom: Math.max(start.row, end.row),
    left: Math.min(start.col, end.col),
    right: Math.max(start.col, end.col),
  };
}
function includes(area: GridArea, row: number, col: number) {
  return row >= area.top && row <= area.bottom && col >= area.left && col <= area.right;
}
function single(point: Point) {
  return { start: point, end: point };
}
function expanded(source: Area, point: Point) {
  const { top, bottom, left, right } = bounds(source);
  return {
    start: { row: Math.min(top, point.row), col: Math.min(left, point.col) },
    end: { row: Math.max(bottom, point.row), col: Math.max(right, point.col) },
  };
}

// Re-hit-test while the pointer stays still. Scrolling replaces the cells under it.
function autoScroll(element: HTMLElement, x: number, y: number) {
  const rect = element.getBoundingClientRect();
  const header = element.querySelector(".pt-columns")!.getBoundingClientRect();
  const edge = element.querySelector(".pt-columns > [data-edge=true]")?.getBoundingClientRect();
  const rtl = getComputedStyle(element).direction === "rtl";
  const left = !rtl && edge ? edge.right : rect.left;
  const right = rtl && edge ? edge.left : rect.right;
  function speed(value: number, low: number, high: number) {
    if (value < low + 24) return -Math.min(26, Math.ceil((low + 24 - value) / 2));
    if (value > high - 24) return Math.min(26, Math.ceil((value - high + 24) / 2));
    return 0;
  }
  const dx = speed(x, left, right);
  const dy = speed(y, header.bottom, rect.bottom);
  const beforeX = element.scrollLeft,
    beforeY = element.scrollTop;
  element.scrollBy(dx, dy);
  const hitX = Math.min(rect.right - 4, Math.max(rect.left + 4, x));
  const hitY = Math.min(rect.bottom - 5, Math.max(header.bottom + 3, y));
  const hit = (at: number) => document.elementFromPoint(at, hitY)?.closest<HTMLElement>(".pw-data");
  const target = hit(hitX) ?? hit(dx < 0 ? left + 6 : right - 6);
  const position = target && element.contains(target) && target.dataset.position;
  const [row, col] = position ? position.split("-").map(Number) : [];
  return {
    point: position ? { row, col } : undefined,
    moving: beforeX !== element.scrollLeft || beforeY !== element.scrollTop,
  };
}

export function useRange(
  w: Work,
  rows: ProjectItem[],
  fields: string[],
  { table, reveal, groupsByRow }: ReturnType<typeof useWorkRows>,
  revealColumn: (index: number) => void,
) {
  const t = useT();
  const [range, set] = useState<Area>();
  const [editing, edit] = useState<Point & { original: string; task: string; field: string }>();
  // A native input is disposable. Keep its uncommitted text outside the virtual row.
  const buffer = useRef("");
  const editingNode = useRef<HTMLInputElement | HTMLTextAreaElement | null>(null);
  const cancel = useRef<() => void>(undefined);
  const dragged = useRef(false);
  const saving = useRef(false);
  const layout = useMemo(() => JSON.stringify(rows.map((item) => [item.kind, item.id, item.start])), [rows]);
  const columns = JSON.stringify(fields);
  const changed = useInputsChanged(layout, columns);
  // The old coordinates can already refer to a different field during this render.
  const draft = changed ? undefined : editing;
  if (changed) {
    set(undefined);
    edit(undefined);
  }
  useEffect(() => {
    const reset = (e: MouseEvent) => {
      if (!(e.target instanceof Element) || e.target.closest(".pw-data, .pw-menu, .pw-column-head")) return;
      // A blank press must leave typing and Escape with the current editor.
      if (
        document.activeElement?.matches(".pw-cell-input") &&
        table.current?.contains(document.activeElement) &&
        !e.target.closest(
          'button, a, input, textarea, select, label, summary, [contenteditable], [tabindex]:not([tabindex="-1"])',
        )
      ) {
        e.preventDefault();
        return;
      }
      set(undefined);
    };
    document.addEventListener("mousedown", reset);
    return () => {
      cancel.current?.();
      document.removeEventListener("mousedown", reset);
    };
  }, [layout, columns, table]);
  const area = range && bounds(range);
  const areas = area ? [...(range?.extra ?? []), area] : [];
  function targets(row: number, col: number) {
    return areas.some((box) => includes(box, row, col)) ? areas : [bounds(single({ row, col }))];
  }
  function text(item: ProjectItem, key: string) {
    const options = w.model.options.get(key);
    return w.model
      .values(item, key)
      .map((id) => options?.find((o) => o.id === id)?.name ?? id)
      .join(w.model.fields.get(key)?.kind === "range" ? " – " : ", ");
  }
  function copyText(row: number, col: number) {
    return targets(row, col)
      .map((box) => {
        const keys = fields.slice(box.left, box.right + 1);
        const items = rows.slice(box.top, box.bottom + 1);
        return items.map((item) => keys.map((key) => formatCell(text(item, key))).join("\t")).join("\n");
      })
      .join("\n");
  }
  function focus({ row, col }: Point) {
    reveal(row);
    revealColumn(col);
    let attempts = 0;
    function find() {
      const target = table.current?.querySelector<HTMLElement>('[data-position="' + row + "-" + col + '"]');
      if (!target && attempts++ < 4) {
        requestAnimationFrame(find);
        return;
      }
      target?.focus({ preventScroll: true });
      target?.scrollIntoView({ block: "nearest", inline: "nearest" });
    }
    find();
  }
  function fill(source: Area, destination: Area) {
    const from = bounds(source),
      to = bounds(destination);
    const height = from.bottom - from.top + 1,
      width = from.right - from.left + 1;
    if (groupsByRow[to.top] !== groupsByRow[to.bottom]) return w.setError(w.label("groupBoundary"));
    const changes = [];
    if ((to.bottom - to.top + 1) * (to.right - to.left + 1) - height * width > 500)
      return w.setError(w.label("rangeLimit"));
    for (let row = to.top; row <= to.bottom; row++) {
      for (let col = to.left; col <= to.right; col++) {
        if (includes(from, row, col)) continue;
        const original = rows[from.top + ((((row - from.top) % height) + height) % height)];
        const key = fields[from.left + ((((col - from.left) % width) + width) % width)];
        const field = fields[col];
        if (rows[row].kind !== "task" || original.kind !== "task" || !writableCell(field, w.model.fields.get(field))) {
          return w.setError(w.label("rangeLimit"));
        }
        const values =
          key === field
            ? w.model.values(original, key)
            : parseCell(text(original, key), w.model.fields.get(field), w.model.options.get(field));
        if (!values) return w.setError(t("projects.work.pasteInvalid", { row: row + 1, column: col + 1 }));
        changes.push({ taskId: rows[row].id, field, values });
      }
    }
    if (changes.length) void w.fill(changes);
  }
  function drag(e: ReactMouseEvent, start: Point, source?: Area, extra?: GridArea[]) {
    cancel.current?.();
    const host = table.current!;
    const originX = e.clientX,
      originY = e.clientY;
    let x = originX,
      y = originY,
      frame = 0;
    let last = start;
    let selection: Area = source ?? single(start);
    dragged.current = false;
    function tick() {
      frame = 0;
      const { point, moving } = autoScroll(host, x, y);
      if (point && (point.row !== last.row || point.col !== last.col)) {
        last = point;
        selection = source ? expanded(source, point) : { start, end: point, extra };
        set(selection);
      }
      if (moving) frame = requestAnimationFrame(tick);
    }
    function move(event: MouseEvent) {
      x = event.clientX;
      y = event.clientY;
      if (!dragged.current && Math.hypot(x - originX, y - originY) < 4) return;
      dragged.current = true;
      if (!frame) frame = requestAnimationFrame(tick);
    }
    function stop() {
      cancelAnimationFrame(frame);
      document.removeEventListener("mousemove", move);
      document.removeEventListener("mouseup", finish);
      window.removeEventListener("blur", stop);
      cancel.current = undefined;
    }
    function finish() {
      if (frame) {
        cancelAnimationFrame(frame);
        tick();
      }
      stop();
      if (!dragged.current) return;
      if (source) fill(source, selection);
      focus(source ? selection.end : last);
    }
    cancel.current = stop;
    document.addEventListener("mousemove", move);
    document.addEventListener("mouseup", finish);
    window.addEventListener("blur", stop);
  }
  async function commit(input: HTMLInputElement | HTMLTextAreaElement, next?: Point) {
    if (!draft || saving.current || input.dataset.finished) return;
    const { row, col } = draft;
    const item = rows[row],
      key = fields[col];
    const field = w.model.fields.get(key)!;
    const raw = buffer.current;
    const values = raw ? [raw] : [];
    const current = w.model.values(item, key)[0] ?? "";
    if (item.id !== draft.task || key !== draft.field || (current !== draft.original && current !== raw)) {
      w.setError(w.label("unsaved"));
      input.focus();
      return;
    }
    if (!validInput(field, values)) {
      input.setAttribute("aria-invalid", "true");
      w.setError(w.label("invalidValue"));
      input.focus();
      return;
    }
    saving.current = true;
    const ok = raw === current || (await w.change([item.id], key, values));
    saving.current = false;
    if (!ok) {
      input.focus();
      return;
    }
    // The next cell can get focus before React unmounts this input. Submit only once.
    input.dataset.finished = "true";
    edit(undefined);
    if (next) {
      const target = rows[next.row] && fields[next.col] ? next : { row, col };
      set(single(target));
      focus(target);
    }
  }
  function editor(row: number, col: number) {
    if (!draft || row !== draft.row || col !== draft.col) return null;
    const field = w.model.fields.get(fields[col])!;
    const props = {
      className: "pw-cell-input",
      readOnly: w.busy,
      onChange: (e: React.ChangeEvent<HTMLInputElement | HTMLTextAreaElement>) => {
        buffer.current = e.target.value;
        if (!e.target.hasAttribute("aria-invalid")) return;
        e.target.removeAttribute("aria-invalid");
        w.setError("");
      },
      "aria-label": field.name,
      defaultValue: buffer.current,
      maxLength: 4000,
      onKeyDown: (e: KeyboardEvent<HTMLInputElement | HTMLTextAreaElement>) => {
        e.stopPropagation();
        if (composing(e)) return;
        const step = e.shiftKey ? -1 : 1;
        if (e.key === "Escape") {
          e.preventDefault();
          if (saving.current) return;
          e.currentTarget.dataset.finished = "true";
          edit(undefined);
          w.setError("");
          focus({ row, col });
        } else if ((e.key === "Enter" && !(e.altKey && field.kind === "longText")) || e.key === "Tab") {
          e.preventDefault();
          const next = { row, col };
          if (e.key === "Enter") next.row += step;
          else {
            next.col += step;
            if (!fields[next.col]) {
              next.row += step;
              next.col = step > 0 ? 0 : fields.length - 1;
            }
          }
          void commit(e.currentTarget, next);
        }
      },
    };
    const track = (node: HTMLInputElement | HTMLTextAreaElement | null) => {
      const previous = editingNode.current;
      if (!node || node === previous) return;
      editingNode.current = node;
      if (!previous || document.activeElement === document.body) {
        node.focus({ preventScroll: true });
        const start = previous?.selectionStart ?? node.value.length;
        node.setSelectionRange(start, previous?.selectionEnd ?? start);
      }
    };
    return field.kind === "longText" ? <textarea {...props} ref={track} /> : <TextField {...props} inputRef={track} />;
  }
  function cell(row: number, col: number) {
    const point = { row, col };
    const selected = area && includes(area, row, col);
    const box = selected ? area : range?.extra?.find((other) => includes(other, row, col));
    const key = fields[col],
      item = rows[row],
      field = w.model.fields.get(key);
    const inline =
      item.kind === "task" &&
      w.canEdit &&
      field &&
      ["text", "longText", "number", "percent", "currency", "url"].includes(field.kind);
    function begin(initial: string) {
      set(single(point));
      w.setError("");
      if (saving.current || (draft && (row !== draft.row || col !== draft.col))) return;
      editingNode.current = null;
      buffer.current = initial;
      edit({ row, col, original: w.model.values(item, key)[0] ?? "", task: item.id, field: key });
    }
    const outside = (event: React.SyntheticEvent) =>
      !event.currentTarget.contains(event.target as Node) ||
      (event.target as Element).closest("input, textarea, [contenteditable]");
    return {
      tabIndex: 0,
      "data-selected": !!box,
      "data-position": row + "-" + col,
      ...(box && {
        "data-top": box.top === row,
        "data-bottom": box.bottom === row,
        "data-start": box.left === col,
        "data-end": box.right === col,
      }),
      onFocus(e: React.FocusEvent<HTMLDivElement>) {
        // Only moving to a different cell accepts an edit, even after a visit to the toolbar.
        if (!draft || outside(e) || (draft.row === row && draft.col === col)) return;
        const input = editingNode.current;
        if (input) void commit(input);
      },
      onMouseDown(e: ReactMouseEvent<HTMLDivElement>) {
        if (e.button !== 0 || outside(e)) return;
        if (e.shiftKey && range) {
          e.preventDefault();
          set({ ...range, end: point });
        } else {
          const extra = e.ctrlKey || e.metaKey ? areas.filter((box) => !includes(box, row, col)) : undefined;
          set({ ...single(point), extra });
          drag(e, point, undefined, extra);
        }
      },
      onClickCapture(e: ReactMouseEvent<HTMLDivElement>) {
        if (e.detail && (dragged.current || e.ctrlKey || e.metaKey || (e.shiftKey && range)) && !outside(e)) {
          // Selecting a range across a label must not activate the associated checkbox.
          if ((e.target as Element).closest("label")) e.preventDefault();
          e.stopPropagation();
        }
      },
      onKeyDown(e: KeyboardEvent<HTMLDivElement>) {
        if (outside(e)) return;
        if (e.key === "Escape") {
          cancel.current?.();
          set(undefined);
          return;
        }
        const edge = e.ctrlKey || e.metaKey;
        if (
          edge &&
          ["d", "r"].includes(e.key.toLowerCase()) &&
          selected &&
          w.canEdit &&
          range &&
          (area.left !== area.right || area.top !== area.bottom)
        ) {
          e.preventDefault();
          if (range.extra?.length) return w.setError(w.label("pasteError"));
          const { top, left, bottom, right } = area;
          const down = e.key.toLowerCase() === "d";
          fill({ start: { row: top, col: left }, end: { row: down ? top : bottom, col: down ? right : left } }, range);
          return;
        }
        if (e.ctrlKey && e.code === "Space") {
          e.preventDefault();
          selectColumn(key);
          return;
        }
        if (e.key === " " && !edge && !e.altKey && !e.shiftKey && e.target === e.currentTarget) {
          const checkbox = e.currentTarget.querySelector<HTMLInputElement>('input[type="checkbox"]');
          if (checkbox) {
            e.preventDefault();
            if (!e.repeat) checkbox.click();
            return;
          }
        }
        if (inline && !edge && !e.altKey && !w.busy && (e.key === "F2" || e.key.length === 1 || composing(e))) {
          if (!composing(e)) e.preventDefault();
          begin(e.key === "F2" ? (w.model.values(item, key)[0] ?? "") : composing(e) ? "" : e.key);
          return;
        }
        if ((e.key === "Delete" || e.key === "Backspace") && w.canEdit && !w.busy && writableCell(key, field)) {
          e.preventDefault();
          w.paste(rows, fields, "", targets(row, col), groupsByRow);
          return;
        }
        if ((e.key === "Enter" || e.key === "F2") && e.target === e.currentTarget) {
          e.preventDefault();
          e.currentTarget.querySelector<HTMLElement>('button, input[type="checkbox"]')?.click();
          return;
        }
        if (!["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown", "Home", "End"].includes(e.key)) return;
        e.preventDefault();
        const rtl = getComputedStyle(e.currentTarget).direction === "rtl";
        const next = { row, col };
        switch (e.key) {
          case "Home":
            next.col = 0;
            if (edge) next.row = 0;
            break;
          case "End":
            next.col = fields.length - 1;
            if (edge) next.row = rows.length - 1;
            break;
          case "ArrowUp":
            next.row = edge ? 0 : row - 1;
            break;
          case "ArrowDown":
            next.row = edge ? rows.length - 1 : row + 1;
            break;
          default: {
            const forward = (e.key === "ArrowRight") !== rtl;
            next.col = edge ? (forward ? fields.length - 1 : 0) : col + (forward ? 1 : -1);
          }
        }
        if (!rows[next.row] || !fields[next.col]) return;
        set(
          e.shiftKey
            ? { start: selected && range ? range.start : point, end: next, extra: selected ? range?.extra : undefined }
            : single(next),
        );
        focus(next);
      },
      onCopy(e: ClipboardEvent<HTMLDivElement>) {
        if (outside(e)) return;
        e.clipboardData.setData("text/plain", copyText(row, col));
        e.preventDefault();
      },
      onPaste(e: ClipboardEvent<HTMLDivElement>) {
        if (!w.canEdit || outside(e)) return;
        e.preventDefault();
        w.paste(rows, fields, e.clipboardData.getData("text/plain"), targets(row, col), groupsByRow);
      },
    };
  }
  function handle(row: number, col: number) {
    if (
      !range ||
      !area ||
      range.extra?.length ||
      row !== area.bottom ||
      col !== area.right ||
      !w.canEdit ||
      !writableCell(fields[col], w.model.fields.get(fields[col])) ||
      rows[row].kind !== "task"
    )
      return null;
    return (
      <span
        className="pw-fill"
        role="presentation"
        title={w.label("fillDown")}
        onMouseDown={(e) => {
          if (e.button !== 0) return;
          e.stopPropagation();
          e.preventDefault();
          drag(e, { row, col }, range);
        }}
      />
    );
  }
  function selectColumn(field: string, extend = false) {
    const col = fields.indexOf(field);
    if (col < 0 || !rows.length) return;
    const first = extend && range ? range.start.col : col;
    set({ start: { row: 0, col: first }, end: { row: rows.length - 1, col } });
    requestAnimationFrame(() => {
      const host = table.current;
      if (!host) return;
      const top = (host.querySelector(".pw-trail > div") ?? host.querySelector(".pt-columns")!).getBoundingClientRect()
        .bottom;
      const firstVisible = Array.from(host.querySelectorAll<HTMLElement>('[data-position$="-' + col + '"]')).find(
        (el) => el.getBoundingClientRect().top >= top - 1,
      );
      if (firstVisible) firstVisible.focus({ preventScroll: true });
      else if (host.scrollTop === 0) focus({ row: 0, col });
    });
  }
  const selectedColumn = (col: number) =>
    !!area && area.left <= col && col <= area.right && area.top === 0 && area.bottom === rows.length - 1;
  return {
    table,
    editing: draft,
    cell,
    handle,
    editor,
    text,
    copyText,
    selectedColumn,
    selectColumn: rows.length ? selectColumn : undefined,
  };
}
