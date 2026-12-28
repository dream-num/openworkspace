import type { DeskWidget } from "@open-workspace/core/desk";
import { useLayoutEffect, useEffect, useRef, useState } from "react";
import type { PointerEvent as ReactPointerEvent, RefObject } from "react";
import { orderAt } from "./layout";
import type { Columns } from "./layout";

export interface Grid {
  columns: Columns;
  cell: number;
  row: number;
  gap: number;
}
export interface Held {
  id: string;
  /** Pixels from the grid's start and top. */
  x: number;
  y: number;
  widgets: DeskWidget[];
}
interface Options {
  board: RefObject<HTMLElement | null>;
  /** Whether widgets can be held now. */
  editing: boolean;
  grid: Grid | undefined;
  widgets: DeskWidget[];
  hold(held: boolean): void;
  drop(widgets: DeskWidget[], id: string): void;
}

const EDGE = 64;
const STILL = 5;
/** As long as phones hold an icon before it can be moved. */
const PRESS = 260;

function scroller(element: HTMLElement) {
  for (let parent = element.parentElement; parent; parent = parent.parentElement) {
    if (parent.scrollHeight > parent.clientHeight && /^(auto|scroll)$/.test(getComputedStyle(parent).overflowY))
      return parent;
  }
  return document.scrollingElement ?? document.documentElement;
}

/**
 * A mouse or pen moves a widget at once. A finger holds it for a
 * moment first, so that a swipe over a desk full of widgets still scrolls the page. Escape puts it back.
 */
export function useDrag(options: Options) {
  const [held, setHeld] = useState<Held>();
  const latest = useRef(options);
  useLayoutEffect(() => {
    latest.current = options;
  }, [options]);
  const stop = useRef<(() => void) | undefined>(undefined);

  // A touch that has begun cannot be claimed later, so the board listens as long as it is edited and claims only a held one.
  const holding = useRef(false);
  const { board, editing } = options;
  useEffect(() => {
    if (!editing) return;
    const element = board.current;
    const claim = (event: TouchEvent) => {
      if (holding.current) event.preventDefault();
    };
    element?.addEventListener("touchmove", claim, { passive: false });
    return () => {
      element?.removeEventListener("touchmove", claim);
      stop.current?.();
    };
  }, [board, editing]);

  function start(event: ReactPointerEvent<HTMLElement>, id: string) {
    const { grid, widgets } = latest.current;
    const surface = board.current;
    if (event.button !== 0 || !event.isPrimary || stop.current || !surface || !grid) return;
    const { pointerId, pointerType, clientX, clientY } = event;
    const step = { x: grid.cell + grid.gap, y: grid.row + grid.gap };
    const rtl = getComputedStyle(surface).direction === "rtl";
    const fromStart = (rect: DOMRect, x: number) => (rtl ? rect.right - x : x - rect.left);
    const box = event.currentTarget.getBoundingClientRect();
    const grab = { x: fromStart(box, clientX), y: clientY - box.top };
    const parent = scroller(surface);
    let pointer = { x: clientX, y: clientY };
    let order = widgets;
    let active = false;
    let frame = 0;
    let timer: number | undefined;

    const follow = () => {
      const rect = surface.getBoundingClientRect();
      const x = fromStart(rect, pointer.x) - grab.x;
      const y = pointer.y - rect.top - grab.y;
      order = orderAt(order, id, x / step.x, y / step.y, grid.columns);
      setHeld({ id, x, y, widgets: order });
    };
    const scroll = () => {
      const view =
        parent === document.scrollingElement ? { top: 0, bottom: window.innerHeight } : parent.getBoundingClientRect();
      const speed =
        pointer.y < view.top + EDGE
          ? pointer.y - view.top - EDGE
          : pointer.y > view.bottom - EDGE
            ? pointer.y - view.bottom + EDGE
            : 0;
      if (speed) {
        parent.scrollTop += Math.max(-EDGE, Math.min(EDGE, speed)) / 5;
        follow();
      }
      frame = requestAnimationFrame(scroll);
    };
    const begin = () => {
      active = true;
      holding.current = true;
      latest.current.hold(true);
      follow();
      frame = requestAnimationFrame(scroll);
    };
    const end = (keep: boolean) => {
      window.clearTimeout(timer);
      cancelAnimationFrame(frame);
      for (const [type, listener] of listeners) window.removeEventListener(type, listener as EventListener, true);
      stop.current = undefined;
      holding.current = false;
      if (!active) return;
      setHeld(undefined);
      if (keep && JSON.stringify(order) !== JSON.stringify(widgets)) latest.current.drop(order, id);
      latest.current.hold(false);
    };
    const move = (moved: PointerEvent) => {
      if (moved.pointerId !== pointerId) return;
      const far = Math.hypot(moved.clientX - clientX, moved.clientY - clientY) > STILL;
      pointer = { x: moved.clientX, y: moved.clientY };
      if (active) follow();
      else if (far && timer !== undefined) end(false);
      else if (far) begin();
    };
    const listeners: [string, (event: never) => void][] = [
      ["pointermove", move],
      [
        "pointerup",
        (up: PointerEvent) => {
          if (up.pointerId === pointerId) end(true);
        },
      ],
      [
        "pointercancel",
        (gone: PointerEvent) => {
          if (gone.pointerId === pointerId) end(false);
        },
      ],
      [
        "keydown",
        (key: KeyboardEvent) => {
          if (key.key === "Escape" && active) {
            key.preventDefault();
            key.stopPropagation();
            end(false);
          }
        },
      ],
    ];
    for (const [type, listener] of listeners) window.addEventListener(type, listener as EventListener, true);
    stop.current = () => end(false);
    if (pointerType === "touch")
      timer = window.setTimeout(() => {
        timer = undefined;
        begin();
      }, PRESS);
  }
  return { held, start };
}
