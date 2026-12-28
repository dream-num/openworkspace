import { useCallback, useLayoutEffect, useRef } from "react";
import type { KeyboardEvent, PointerEvent } from "react";
import { keyedWidth, withinLimits } from "./splitter-width.ts";
import type { SplitterLimits } from "./splitter-width.ts";

interface SplitterProps {
  className: string;
  label: string;
  /** The width the person chose. Without one the panel has its usual width. */
  width: number | undefined;
  /** Keeps a width the person chose; nothing brings the usual one back. */
  onWidth: (width: number | undefined) => void;
  /** The panel after the edge, whose width changes. */
  panel: (edge: HTMLElement) => Element | null;
  /** What the panel shares its room with, when more than the window decides how wide it may be. */
  room?: (edge: HTMLElement) => Element | null;
  /** The limits at this moment. Without any there is nothing to choose, and the edge is not offered. */
  limits: (edge: HTMLElement) => SplitterLimits | undefined;
  /**
   * Shows a width by writing a custom property, once a frame while dragging; nothing takes it away again. `byHand` says
   * that the person moves the edge at this moment, so that what they read beside it can keep its place.
   */
  draw: (width: number | undefined, edge: HTMLElement, byHand: boolean) => void;
}

// These are read from the page, so they are set there: a panel's usual width is known to the stylesheet alone.
function describe(edge: HTMLElement, limits: SplitterLimits, width: number | undefined) {
  edge.setAttribute("aria-valuemin", String(limits.least));
  edge.setAttribute("aria-valuemax", String(limits.most));
  edge.setAttribute("aria-valuenow", String(withinLimits(width ?? limits.least, limits)));
}
const rightToLeft = (edge: HTMLElement) => getComputedStyle(edge).direction === "rtl";

/**
 * The edge of a panel at the end of the line, which draws it wider and narrower: by dragging, with the arrow keys, to
 * the limits with Home and End, and back to the usual width with a double click or Enter. The width a person chose is
 * kept as it is where there is less room, and only the shown one gives way. While dragging React draws nothing.
 */
export function Splitter(props: SplitterProps) {
  const latest = useRef(props);
  const ref = useRef<HTMLDivElement>(null);
  const drag = useRef<
    | {
        pointer: number;
        start: number;
        from: number;
        rtl: boolean;
        limits: SplitterLimits;
        width?: number;
        frame?: number;
      }
    | undefined
  >(undefined);
  const { className, label, width } = props;
  useLayoutEffect(() => {
    latest.current = props;
  });

  const drawn = (edge: HTMLElement) => latest.current.panel(edge)?.getBoundingClientRect().width;
  const fit = useCallback(() => {
    const edge = ref.current;
    if (!edge || drag.current) return;
    const { draw, panel, width: chosen, ...given } = latest.current;
    const limits = given.limits(edge);
    edge.hidden = !limits;
    draw(limits && chosen !== undefined ? withinLimits(chosen, limits) : undefined, edge, false);
    if (limits) describe(edge, limits, panel(edge)?.getBoundingClientRect().width);
  }, []);

  useLayoutEffect(fit, [fit, width]);
  useLayoutEffect(() => {
    const edge = ref.current!;
    const room = latest.current.room?.(edge);
    const observer = room ? new ResizeObserver(fit) : undefined;
    if (room) observer?.observe(room);
    window.addEventListener("resize", fit);
    return () => {
      observer?.disconnect();
      window.removeEventListener("resize", fit);
      if (drag.current?.frame !== undefined) cancelAnimationFrame(drag.current.frame);
      drag.current = undefined;
      document.body.classList.remove("ow-splitting");
      latest.current.draw(undefined, edge, false);
    };
  }, [fit]);

  function show(edge: HTMLElement, limits: SplitterLimits, next: number) {
    latest.current.draw(next, edge, true);
    describe(edge, limits, next);
  }
  function reset(edge: HTMLElement) {
    latest.current.draw(undefined, edge, true);
    latest.current.onWidth(undefined);
    const limits = latest.current.limits(edge);
    if (limits) describe(edge, limits, drawn(edge));
  }
  function start(event: PointerEvent<HTMLDivElement>) {
    if (event.button !== 0 || drag.current) return;
    const edge = event.currentTarget;
    const limits = latest.current.limits(edge);
    const from = drawn(edge);
    if (!limits || from === undefined) return;
    edge.setPointerCapture(event.pointerId);
    edge.dataset.dragging = "true";
    document.body.classList.add("ow-splitting");
    drag.current = { pointer: event.pointerId, start: event.clientX, from, rtl: rightToLeft(edge), limits };
  }
  function move(event: PointerEvent<HTMLDivElement>) {
    const current = drag.current;
    if (current?.pointer !== event.pointerId) return;
    const distance = current.rtl ? event.clientX - current.start : current.start - event.clientX;
    // A press that goes nowhere must not take the shown width for the chosen one.
    if (!distance && current.width === undefined) return;
    current.width = withinLimits(current.from + distance, current.limits);
    const edge = event.currentTarget;
    current.frame ??= requestAnimationFrame(() => {
      current.frame = undefined;
      if (drag.current === current) show(edge, current.limits, current.width!);
    });
  }
  function end(event: PointerEvent<HTMLDivElement>) {
    const current = drag.current;
    if (current?.pointer !== event.pointerId) return;
    if (current.frame !== undefined) cancelAnimationFrame(current.frame);
    drag.current = undefined;
    delete event.currentTarget.dataset.dragging;
    document.body.classList.remove("ow-splitting");
    if (current.width === undefined) return;
    show(event.currentTarget, current.limits, current.width);
    latest.current.onWidth(current.width);
  }
  function press(event: KeyboardEvent<HTMLDivElement>) {
    if (event.altKey || event.ctrlKey || event.metaKey) return;
    const edge = event.currentTarget;
    const limits = latest.current.limits(edge);
    const shown = drawn(edge);
    if (!limits || shown === undefined) return;
    if (event.key === "Enter") reset(edge);
    else {
      const next = keyedWidth(event.key, shown, limits, rightToLeft(edge));
      if (next === undefined) return;
      show(edge, limits, next);
      latest.current.onWidth(next);
    }
    event.preventDefault();
  }

  return (
    <div
      ref={ref}
      className={`ow-splitter ${className}`}
      // oxlint-disable-next-line jsx-a11y/prefer-tag-over-role -- The adjustable splitter handles drag and arrow keys and must expose its value and orientation.
      role="separator"
      // oxlint-disable-next-line jsx-a11y/no-noninteractive-tabindex -- Arrow keys resize this focusable splitter.
      tabIndex={0}
      aria-orientation="vertical"
      aria-label={label}
      // Dragging leaves the cursor in the field the person is writing in, and selects no text.
      onMouseDown={(event) => event.preventDefault()}
      onPointerDown={start}
      onPointerMove={move}
      onPointerUp={end}
      onPointerCancel={end}
      onLostPointerCapture={end}
      onDoubleClick={(event) => reset(event.currentTarget)}
      onKeyDown={press}
    />
  );
}
