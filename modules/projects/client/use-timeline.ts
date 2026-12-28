import { displayTimeZone } from "@open-workspace/client-core/localization";
import type { ProjectRecord } from "@open-workspace/core/projects";
import { addDays, calendarDays, daysBetween } from "@open-workspace/intl/time";
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { projectTimeline, timelineWindow } from "./project-month";
import { scheduledItems, timelineOccurrences } from "./project-sources";
import type { ProjectItem, ProjectRow } from "./project-sources";

export const rowHeight = 46;
export const columnWidths = [26, 36, 55, 86];
type Axis = ReturnType<typeof projectTimeline>;

export function useTimelineData(goal: ProjectRecord, rows: ProjectRow[], today: string, enabled: boolean) {
  const zone = displayTimeZone();
  const axis = useMemo(() => {
    const dates = (goal.plan?.milestones ?? []).map((mark) => mark.date);
    for (const plan of goal.plan?.baselines ?? []) dates.push(plan.start, plan.end);
    if (goal.deadlineAt) dates.push(calendarDays(zone).day(Date.parse(goal.deadlineAt)));
    const scheduled = rows.flatMap(({ item }) =>
      item && (item.kind === "event" || (item.kind === "task" && item.status !== "dismissed")) ? [item] : [],
    );
    return projectTimeline(zone, today, scheduled, dates);
  }, [goal, rows, today, zone]);
  const [chunk, setChunk] = useState<{ rows: ProjectRow[]; events: ProjectItem[]; failed?: boolean }>();
  const [center, setCenter] = useState("");
  const [radius, setRadius] = useState(0);
  // Quantize the center so adjacent dates share a request. Keep the last
  // window during a pan, but never reuse it across a refreshed access check.
  const slot = center ? Math.floor(daysBetween(today, center) / 28) : 0;
  useEffect(() => {
    if (!enabled || !radius || !rows.some((row) => row.kind === "calendar" || row.item?.status === "series")) return;
    const controller = new AbortController();
    const { signal } = controller;
    const first = addDays(today, slot * 28 - radius);
    const end = addDays(today, slot * 28 + 28 + radius);
    const timer = window.setTimeout(() => {
      void timelineOccurrences(rows, first, end, signal).then(
        (events) => {
          if (!signal.aborted) setChunk({ rows, events });
        },
        () => {
          if (!signal.aborted) setChunk({ rows, events: [], failed: true });
        },
      );
    }, 110);
    return () => {
      controller.abort();
      clearTimeout(timer);
    };
  }, [enabled, rows, radius, slot, today, zone]);
  const dated = useMemo(() => {
    if (!enabled || chunk?.rows !== rows || !chunk.events.length) return scheduledItems(rows);
    const byId = new Map<string, ProjectItem>();
    for (const item of [...scheduledItems(rows), ...chunk.events]) {
      byId.set([item.kind, item.id, Math.floor(item.start! / 1000)].join("/"), item);
    }
    return [...byId.values()].sort((a, b) => a.start! - b.start!);
  }, [rows, enabled, chunk]);
  return { axis, dated, center, setCenter, setRadius, failed: enabled && chunk?.rows === rows && chunk.failed };
}

export function useTimelineViewport(
  axis: Axis,
  zoom: number,
  focus: number,
  search: number | undefined,
  setCenter: (date: string) => void,
  setRadius: (days: number) => void,
) {
  const view = useRef<HTMLDivElement>(null);
  const [visible, setVisible] = useState({ start: 0, end: 22, width: 0, left: 0 });
  const width = columnWidths[zoom];
  const previous = useRef<{ width: number; origin: string; focus: number; search?: number; area: number } | undefined>(
    undefined,
  );
  function locate(day: number) {
    const el = view.current;
    el?.scrollTo({
      left: (day + 0.5) * width - visible.width / 2,
      behavior: matchMedia("(prefers-reduced-motion: reduce)").matches ? "instant" : "smooth",
    });
  }
  useLayoutEffect(() => {
    const el = view.current!;
    const name = el.querySelector<HTMLElement>(".pt-name")!;
    const measure = () => {
      const start = Math.max(0, Math.floor(el.scrollTop / rowHeight) - 5);
      const end = Math.ceil((el.scrollTop + el.clientHeight) / rowHeight) + 5;
      const width = Math.max(1, el.clientWidth - name.getBoundingClientRect().width);
      const left = el.scrollLeft;
      setVisible((old) =>
        old.start === start && old.end === end && old.width === width && old.left === left
          ? old
          : { start, end, width, left },
      );
    };
    const observer = new ResizeObserver(measure);
    observer.observe(el);
    observer.observe(name);
    el.addEventListener("scroll", measure, { passive: true });
    measure();
    return () => {
      observer.disconnect();
      el.removeEventListener("scroll", measure);
    };
  }, []);
  useLayoutEffect(() => {
    const el = view.current!;
    const area = visible.width;
    if (!area) return;
    const old = previous.current;
    previous.current = { width, origin: axis.origin, focus, search, area };
    let center: number;
    if (search !== undefined && old?.search !== search) {
      center = search;
      el.scrollTop = 0;
    } else if (!old || old.focus !== focus) {
      center =
        focus > 0
          ? axis.today
          : focus < 0
            ? (axis.first + axis.last) / 2
            : axis.last - axis.first < area / width
              ? (axis.first + axis.last) / 2
              : axis.first + area / width / 3;
    } else {
      // Prepending an earlier task and zooming preserve the date under the center.
      center = (el.scrollLeft + old.area / 2) / old.width - 0.5 + daysBetween(axis.origin, old.origin);
    }
    el.scrollLeft = (center + 0.5) * width - area / 2;
    setVisible((old) => ({ ...old, left: el.scrollLeft }));
  }, [width, visible.width, axis.origin, axis.first, axis.last, axis.today, focus, search]);
  const window = timelineWindow(visible.left, visible.width, width, axis.length);
  useEffect(() => {
    if (!visible.width) return;
    setCenter(axis.dateAt(window.center));
    setRadius(Math.min(45, Math.ceil(visible.width / width / 2) + 8));
  }, [axis, window.center, visible.width, width, setCenter, setRadius]);
  return { view, visible, window, locate, width };
}
