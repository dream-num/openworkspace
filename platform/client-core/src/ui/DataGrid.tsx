import { useLayoutEffect, useRef, useState } from "react";
import type { HTMLAttributes, KeyboardEvent, PointerEvent, RefObject } from "react";

export {
  gridColumns,
  columnWindow,
  rowLayout,
  rowWindow,
  trackAt,
  groupHeaderHeight,
  groupGap,
  addRowHeight,
} from "./grid-layout";
export type { GridDragPreview } from "./grid-drag";
export { useGridColumnDrag } from "./grid-drag";

export type GridPosition = { top: number; left: number };
export type GridMemory = Map<string, GridPosition>;

interface GridProps extends HTMLAttributes<HTMLDivElement> {
  ref: RefObject<HTMLDivElement | null>;
  memory: GridMemory;
  view: string;
  virtual: boolean;
}

// Keep a single native scroll port. The shared overlay owns both thumbs.
// Position keys describe the view, never the record contents.
export function DataGrid({ ref, memory, view, virtual, children, ...props }: GridProps) {
  const active = useRef<string | null>(null);
  useLayoutEffect(() => {
    const element = ref.current!;
    const position = memory.get(view);
    element.scrollTo(position?.left ?? 0, position?.top ?? 0);
    function remember() {
      memory.delete(view);
      memory.set(view, { top: element.scrollTop, left: element.scrollLeft });
      if (memory.size > 32) memory.delete(memory.keys().next().value!);
    }
    function track(e: FocusEvent) {
      const node = e.target;
      active.current = node instanceof HTMLElement && element.contains(node) ? (node.dataset.position ?? null) : null;
    }
    element.addEventListener("scroll", remember);
    document.addEventListener("focusin", track);
    return () => {
      remember();
      element.removeEventListener("scroll", remember);
      document.removeEventListener("focusin", track);
    };
  }, [ref, memory, view]);
  // A virtual cell may leave the DOM without a focusin event. Restore only if
  // focus has not moved to another control, dialog or editor in the meantime.
  useLayoutEffect(() => {
    if (active.current && document.activeElement === document.body) {
      ref.current
        ?.querySelector<HTMLElement>('[data-position="' + CSS.escape(active.current) + '"]')
        ?.focus({ preventScroll: true });
    }
  });
  return (
    <div {...props} ref={ref} data-virtual={virtual}>
      {children}
    </div>
  );
}

// Quantize scroll updates. The overscan buffer covers the remainder of a track.
export function useGridViewport(ref: RefObject<HTMLDivElement | null>, rowSize: string, density: boolean) {
  const [port, set] = useState({ top: 0, left: 0, size: 800, width: 0, height: 40 });
  useLayoutEffect(() => {
    const element = ref.current!;
    let height = 40;
    function measure() {
      const top = Math.floor(element.scrollTop / height) * height;
      const left = Math.floor(Math.abs(element.scrollLeft) / 64) * 64;
      const size = element.clientHeight,
        width = element.clientWidth;
      set((old) =>
        old.top === top && old.left === left && old.size === size && old.width === width && old.height === height
          ? old
          : { top, left, size, width, height },
      );
    }
    function resize() {
      height = parseFloat(getComputedStyle(element).getPropertyValue(rowSize)) || 40;
      measure();
    }
    resize();
    const observer = new ResizeObserver(resize);
    observer.observe(element);
    element.addEventListener("scroll", measure);
    return () => {
      element.removeEventListener("scroll", measure);
      observer.disconnect();
    };
  }, [ref, rowSize, density]);
  return port;
}

export function useGridResize(
  host: RefObject<HTMLElement | null>,
  min: number,
  max: number,
  commit: (key: string, width: number) => void,
  edgeSide: "start" | "end" = "end",
) {
  const [preview, show] = useState<{ key: string; width: number; line: number }>();
  const stop = useRef<() => void>(undefined);
  useLayoutEffect(() => () => stop.current?.(), []);
  const direction = edgeSide === "end" ? 1 : -1;
  const clamp = (width: number) => Math.round(Math.max(min, Math.min(max, width)));
  function begin(e: PointerEvent<HTMLElement>, key: string, original: number, startEdge?: number) {
    if (e.button !== 0 || !e.isPrimary) return;
    e.preventDefault();
    e.stopPropagation();
    stop.current?.();
    const node = e.currentTarget;
    const port = host.current!;
    const rect = port.getBoundingClientRect();
    const rtl = getComputedStyle(port).direction === "rtl";
    const start = e.clientX;
    const edge = startEdge ?? (rtl ? rect.right - start : start - rect.left);
    const id = e.pointerId;
    const listeners = new AbortController();
    const { signal } = listeners;
    const width = (x: number) => clamp(original + (x - start) * (rtl ? -1 : 1) * direction);
    function move(event: globalThis.PointerEvent) {
      if (event.pointerId !== id) return;
      const value = width(event.clientX);
      show({ key, width: value, line: edge + (value - original) * direction });
    }
    function cancel() {
      listeners.abort();
      if (node.hasPointerCapture(id)) node.releasePointerCapture(id);
      show(undefined);
      stop.current = undefined;
    }
    function finish(event: globalThis.PointerEvent) {
      if (event.pointerId !== id) return;
      cancel();
      const value = width(event.clientX);
      if (value !== original) commit(key, value);
    }
    stop.current = cancel;
    node.setPointerCapture(id);
    node.addEventListener("pointermove", move, { signal });
    node.addEventListener("pointerup", finish, { signal });
    node.addEventListener("pointercancel", cancel, { signal });
    node.addEventListener("lostpointercapture", cancel, { signal });
    window.addEventListener("blur", cancel, { signal });
    window.addEventListener(
      "keydown",
      (event) => {
        if (event.key === "Escape") {
          event.preventDefault();
          event.stopPropagation();
          cancel();
        }
      },
      { capture: true, signal },
    );
  }
  function step(e: KeyboardEvent<HTMLElement>, key: string, width: number) {
    if (e.key !== "ArrowLeft" && e.key !== "ArrowRight") return;
    e.preventDefault();
    const rtl = getComputedStyle(e.currentTarget).direction === "rtl";
    commit(key, clamp(width + ((e.key === "ArrowRight") !== rtl ? 8 : -8) * direction));
  }
  return { preview, begin, step };
}
