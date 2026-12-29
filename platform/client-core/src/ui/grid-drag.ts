import { useLayoutEffect, useRef } from "react";
import type { PointerEvent as ReactPointerEvent, RefObject } from "react";
type Layout = { boundary: number; count: number; subject: number; edges: number[] };
export type GridDragPreview = {
  host: HTMLElement;
  from: number;
  to: number;
  x: number;
  y: number;
  line: number;
  start: number;
  width: number;
};
type Paint = (preview?: GridDragPreview) => void;

// Use logical coordinates for both directions. Only the tracks beyond the frozen
// boundary move with scrollLeft. The same edges drive the marker and the drop.
function placement(grid: Layout, edges: number[], from: number, x: number, scroll: number, width: number) {
  const fixed = x < grid.boundary && grid.count > 0;
  const offset = fixed ? 0 : scroll;
  const end = fixed ? grid.count : edges.length - 1;
  let slot = fixed ? 0 : grid.count;
  while (slot < end) {
    const middle = (edges[slot] + edges[slot + 1]) / 2 - offset;
    if (x < middle || (x === middle && slot < from)) break;
    slot++;
  }
  const sourceOffset = from < grid.count ? 0 : scroll;
  const start = Math.max(from < grid.count ? 0 : grid.boundary, edges[from] - sourceOffset);
  return {
    to: slot > from ? slot - 1 : slot,
    line: Math.min(width - 2, Math.max(fixed ? 0 : grid.boundary, edges[slot] - offset)),
    start,
    width: Math.max(0, edges[from + 1] - sourceOffset - start),
  };
}

export function useGridColumnDrag(
  grid: Layout,
  table: RefObject<HTMLDivElement | null>,
  order: string,
  onMove: (from: number, to: number) => void,
  handles: { exclude: string; touch: string },
) {
  const paint = useRef<Paint>(null);
  const count = grid.edges.length - 1;
  const cancel = useRef<() => void>(undefined);
  const dragged = useRef(false);
  useLayoutEffect(() => () => cancel.current?.(), [order, grid.boundary, grid.subject]);

  function move(header: HTMLElement, from: number, to: number) {
    if (to === from || to < 0 || to >= count) return;
    onMove(from, to);
    requestAnimationFrame(() => {
      if (!header.isConnected) return;
      header.querySelector("button")?.focus({ preventScroll: true });
      if (header.dataset.fixed !== "true") header.scrollIntoView({ block: "nearest", inline: "nearest" });
      if (!window.matchMedia("(prefers-reduced-motion: reduce)").matches)
        header.animate([{ backgroundColor: "var(--ow-color-primary-container)" }, {}], 420);
    });
  }

  function begin(event: ReactPointerEvent<HTMLDivElement>, from: number) {
    if (!event.isPrimary || event.button !== 0) return;
    dragged.current = false;
    const node = event.target as Element;
    if (count < 2 || node.closest(handles.exclude)) return;
    if (event.pointerType === "touch" && !node.closest(handles.touch)) return;
    cancel.current?.();
    const header = event.currentTarget;
    const handle: HTMLElement = node.closest("button") ?? header;
    const { pointerId, clientX: origin } = event;
    const host = table.current!;
    const rtl = getComputedStyle(host).direction === "rtl";
    // On a phone CSS sizes the title against the container instead of the desktop grid.
    const title = header.parentElement!.firstElementChild!.getBoundingClientRect().width;
    const edges = grid.edges.map((edge) => edge - grid.subject + title);
    let x = origin;
    let y = event.clientY;
    let frame = 0;
    handle.setPointerCapture(pointerId);
    const listeners = new AbortController();
    const { signal } = listeners;

    function locate(scroll: boolean) {
      const rect = host.getBoundingClientRect();
      const inline = rtl ? rect.right - x : x - rect.left;
      if (inline < -32 || inline > rect.width + 32 || y < rect.top - 16 || y > rect.bottom + 16) return;
      if (scroll) {
        const before = host.scrollLeft;
        const distance = inline - grid.boundary;
        const end = rect.width - inline;
        let speed = 0;
        if (end < 32) speed = Math.min(18, (32 - end) / 2);
        // Let the pointer cross into pinned columns without scrolling underneath them.
        else if (distance < 32 && (distance >= 0 || !grid.count)) speed = Math.max(-18, (distance - 32) / 2);
        if (speed) host.scrollLeft += rtl ? -speed : speed;
        if (host.scrollLeft !== before) schedule();
      }
      const target = placement(grid, edges, from, inline, Math.abs(host.scrollLeft), rect.width);
      return { from, host, ...target, x: x - rect.left, y: y - rect.top };
    }
    function tick() {
      frame = 0;
      paint.current?.(locate(true));
    }
    function schedule() {
      if (dragged.current && !frame) frame = requestAnimationFrame(tick);
    }
    function track(e: PointerEvent) {
      if (e.pointerId !== pointerId) return;
      x = e.clientX;
      y = e.clientY;
      if (Math.abs(x - origin) >= 5) dragged.current = true;
      schedule();
    }
    function stop() {
      cancelAnimationFrame(frame);
      listeners.abort();
      cancel.current = undefined;
      paint.current?.();
    }
    function finish(e: PointerEvent) {
      if (e.pointerId !== pointerId) return;
      stop();
      if (!dragged.current) return;
      x = e.clientX;
      y = e.clientY;
      const target = locate(false);
      if (target) move(header, from, target.to);
    }
    function escape(e: KeyboardEvent) {
      if (e.key !== "Escape") return;
      e.preventDefault();
      e.stopPropagation();
      stop();
    }
    cancel.current = stop;
    handle.addEventListener("pointermove", track, { signal });
    handle.addEventListener("pointerup", finish, { signal });
    handle.addEventListener("pointercancel", stop, { signal });
    handle.addEventListener("lostpointercapture", stop, { signal });
    host.addEventListener("scroll", schedule, { signal });
    window.addEventListener("blur", stop, { signal });
    window.addEventListener("keydown", escape, { signal, capture: true });
  }

  return { begin, dragged, move, paint };
}
