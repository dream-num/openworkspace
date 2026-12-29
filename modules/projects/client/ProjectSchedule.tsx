import { callCapability } from "@open-workspace/client-core/capabilities";
import { Dialog } from "@open-workspace/client-core/home/dialogs";
import { translateParts, useLocale, useT } from "@open-workspace/client-core/i18n";
import { displayNumber, displayTimeZone } from "@open-workspace/client-core/localization";
import { displayDate, displayDateFormatter } from "@open-workspace/client-core/model";
import { PersonChip } from "@open-workspace/client-core/people/PersonCard";
import { errorText } from "@open-workspace/client-core/shell";
import { ChangeHistory } from "@open-workspace/client-core/ui/ChangeHistory";
import { DataGrid, addRowHeight, groupGap, groupHeaderHeight } from "@open-workspace/client-core/ui/DataGrid";
import {
  Ellipsis,
  ExternalLink,
  GripVertical,
  Link,
  Pencil,
  Plus,
  Video,
  CalendarDays,
  Check,
  ChevronDown,
  ChevronLeft,
  ChevronRight,
  X,
  ListChecks,
  Maximize,
  Minimize,
  ZoomIn,
  ZoomOut,
  CenterFocus,
  ArrowLeft,
} from "@open-workspace/client-core/ui/icons";
import { DISCUSSION_EVENT } from "@open-workspace/core/projects";
import type { ProjectMilestone, ProjectRecord, ScheduleChange } from "@open-workspace/core/projects";
import { addDays, calendarDays, createTimeService, instant, isPlainDate, weekDayOf } from "@open-workspace/intl/time";
import { Fragment, useEffect, useEffectEvent, useId, useMemo, useRef, useState } from "react";
import type { CSSProperties, ReactNode } from "react";
import { createPortal } from "react-dom";
import "./project-work.css";
import { projectApi } from "./project-api";
import { timelineEdge } from "./project-month";
import type { ProjectMonthGrid } from "./project-month";
import { graphLink } from "./project-relations";
import { task } from "./project-sources";
import type { Task, ProjectItem, ProjectRow } from "./project-sources";
import { TaskTimes, useProjectMeetings, useTaskTimes } from "./ProjectComposer";
import { hasRoom, useScheduleSurface } from "./ProjectMeetings";
import { ProjectMonth, stateOf } from "./ProjectMonth";
import { PlanControls } from "./ProjectPlan";
import { PlanningTools } from "./ProjectProgress";
import { shiftBlock } from "./task-schedule";
import type { DragPart } from "./task-schedule";
import { TaskDiscussion } from "./TaskDiscussion";
import { invalidExtras, saveExtras, TaskExtras, taskExtras } from "./TaskExtras";
import { DependencyPreview, TaskLink, TaskHandoff } from "./TaskHandoff";
import { TaskPanel } from "./TaskPanel";
import { useDay } from "./use-day";
import { columnWidths, rowHeight, useTimelineData, useTimelineViewport } from "./use-timeline";
import { useWork } from "./use-work";
import type { Work } from "./use-work";
import { rowKey, useListProjection, useWorkRows } from "./use-work-rows";
import { groups } from "./work-groups";
import { Complete, QuickTask, Rename, SelectItem, WorkBoard } from "./WorkBoard";
import { Cell, TaskContext, TaskProperties } from "./WorkCells";
import { ColumnHeaders, FreezeHandle, useColumnLayout } from "./WorkColumns";
import { columnsOf, FieldsDialog } from "./WorkFields";
import { Slices, Summary } from "./WorkOptions";
import { useRange } from "./WorkRange";
import { TableMenu, useTableMenu } from "./WorkTable";
import { WorkTools } from "./WorkViews";

async function moveTask(item: ProjectItem, days: number, part: DragPart) {
  const block = shiftBlock(item, days, part, displayTimeZone());
  if (!block) return false;
  const saved = await callCapability<Task>("due" in block ? "todos.item.update" : "todos.item.schedule", {
    item: item.id,
    expectedVersion: item.version,
    ...block,
  });
  return task(saved);
}

type ScheduleProps = {
  goal: ProjectRecord;
  reload(): void;
  saved(item: ProjectItem): void;
  create?(first: string, last: string): void;
};
type Drag = {
  baseline: boolean;
  id: string;
  pointer: number;
  x: number;
  y: number;
  scale: number;
  days: number;
  part: DragPart;
  below: boolean;
};

function Gantt({
  track,
  mark: openMark,
  compare,
  reload,
  items,
  timeline,
  zoom,
  deadline,
  focusRequest,
  searching,
  goal,
  saved,
  create,
  adjust,
}: ScheduleProps & {
  track: boolean;
  mark?(item: ProjectMilestone): void;
  compare: boolean;
  adjust(item: ProjectItem): void;
  items: ProjectItem[];
  timeline: ReturnType<typeof useTimelineData>;
  zoom: number;
  deadline?: number;
  focusRequest: number;
  searching: boolean;
}) {
  const t = useT();
  const locale = useLocale();
  const { axis } = timeline;
  const weekday = displayDateFormatter(locale, { weekday: "narrow" });
  const dayText = useDay();
  const date = displayDateFormatter(locale, { month: "short", day: "numeric" });
  const detailed = displayDateFormatter(locale, { month: "short", day: "numeric", hour: "numeric", minute: "2-digit" });
  const { length, today } = axis;
  const target = deadline === undefined ? undefined : axis.span({ start: deadline });
  const [drag, setDrag] = useState<Drag>();
  const [range, setRange] = useState<{ first: number; last: number }>();
  const picking = useRef(false);
  const pointerX = useRef<number | undefined>(undefined);

  const [saving, setSaving] = useState(false);
  const [notice, setNotice] = useState("");
  const [issue, setIssue] = useState("");
  const skipBarClick = useRef(false);
  useEffect(() => {
    if (!notice) return;
    const timer = window.setTimeout(() => setNotice(""), 4000);
    return () => clearTimeout(timer);
  }, [notice]);

  async function drop(item: ProjectItem, active: Drag) {
    if (!Number.isFinite(active.days) || !active.days) return;
    setSaving(true);
    setIssue("");
    setNotice("");
    try {
      if (active.baseline) {
        const extras = taskExtras(goal.plan, item.id);
        if (active.part !== "end") extras.start = addDays(extras.start, active.days);
        if (active.part !== "start") extras.end = addDays(extras.end, active.days);
        if (invalidExtras(extras)) {
          setIssue(t("projects.plan.rangeError"));
          return;
        }
        await saveExtras(goal, item.id, extras);
        setNotice(t("projects.plan.saved"));
        reload();
        return;
      }
      const updated = await moveTask(item, active.days, active.part);
      if (!updated) {
        setIssue(t("projects.plan.rangeError"));
        return;
      }
      setNotice(t("projects.plan.saved"));
      saved(updated);
    } catch (reason) {
      setIssue(errorText(reason));
    } finally {
      setSaving(false);
    }
  }
  const [group, setGroup] = useState<number>();
  const agenda = useMemo(() => {
    const buckets = new Map<number, ProjectItem[]>();
    const linked = new Map<string, Set<string>>();
    const pins = new Map<string, Map<number, ProjectItem>>();
    for (const link of goal.plan?.discussions ?? []) {
      if (link.type !== DISCUSSION_EVENT) continue;
      const tasks = linked.get(link.id) ?? new Set();
      linked.set(link.id, tasks.add(link.taskId));
    }
    for (const item of items) {
      if (item.kind !== "event") continue;
      const day = axis.span(item)?.first;
      if (day === undefined) continue;
      const group = buckets.get(day) ?? [];
      group.push(item);
      buckets.set(day, group);
      for (const task of linked.get(item.id) ?? []) {
        const byDay = pins.get(task) ?? new Map();
        if (!byDay.has(day)) byDay.set(day, item);
        pins.set(task, byDay);
      }
    }
    return { buckets, pins };
  }, [goal.plan, items, axis]);
  const rows = useMemo(() => {
    const plans = new Map((compare ? goal.plan?.baselines : undefined)?.map((plan) => [plan.taskId, plan]));
    const featured = new Set(goal.plan?.featuredEvents);
    return items.flatMap((item) => {
      if (item.kind === "event" && !featured.has(item.id)) return [];
      const plan = item.kind === "task" ? plans.get(item.id) : undefined;
      const current = axis.span(item);
      const baseline = plan && {
        first: axis.index(plan.start),
        last: axis.index(plan.end),
        continued: false,
        continues: false,
      };
      const span = current ?? baseline;
      return span ? [{ item, span, current, baseline, plan }] : [];
    });
  }, [items, axis, goal.plan, compare]);

  const [link, setLink] = useState<{ from: string; to?: string; x: number; y: number }>();
  async function connectTasks(before: string, after: string) {
    const plan = goal.plan ?? { dependencies: [], milestones: [] };
    if (plan.dependencies.some((edge) => edge.before === before && edge.after === after)) return;
    setSaving(true);
    setIssue("");
    try {
      await projectApi.updateGoal({
        projectId: goal.id,
        expectedVersion: goal.version,
        plan: {
          ...plan,
          dependencies: [...plan.dependencies, { before, after }],
        },
      });
      setNotice(t("projects.plan.saved"));
      reload();
    } catch (error) {
      setIssue(errorText(error));
    } finally {
      setSaving(false);
    }
  }

  const schedule = useMemo(() => {
    const index = new Map<string, number>();
    rows.forEach(({ item }, i) => {
      if (item.kind === "task") index.set(item.id, i);
    });
    type Path = { i: number; j: number; conflict: boolean; start: number; end: number };
    const lines = new Map<number, Path[]>();
    function connect(index: number, path: Path) {
      const bucket = lines.get(index) ?? [];
      bucket.push(path);
      lines.set(index, bucket);
    }
    const warnings = new Map<string, string>();
    const conflicts = new Set<string>();
    const tasks = new Map(items.filter((item) => item.kind === "task").map((item) => [item.id, item]));
    for (const { before, after } of goal.plan?.dependencies ?? []) {
      const from = tasks.get(before),
        to = tasks.get(after);
      if (!from || !to) continue;
      const conflict = from.status !== "done" && to.start !== undefined && (from.end ?? from.start ?? 0) > to.start;
      if (conflict && to.status !== "done") conflicts.add(after);
      if (from.status !== "done" && to.status !== "done" && (conflict || !warnings.has(after))) {
        warnings.set(after, t(conflict ? "projects.plan.overlap" : "projects.plan.blocked") + " · " + from.title);
      }
      const i = index.get(before),
        j = index.get(after);
      if (i === undefined || j === undefined) continue;
      const path = {
        i,
        j,
        conflict,
        start: rows[i].span.last + (from.end ? 1 : 0.5),
        end: rows[j].span.first + (to.end ? 0 : 0.5),
      };
      connect(i, path);
      connect(j, path);
    }
    return { lines, warnings, conflicts };
  }, [items, rows, goal.plan, t]);

  const {
    view,
    visible,
    window: slice,
    locate,
    width,
  } = useTimelineViewport(
    axis,
    zoom,
    focusRequest,
    searching ? rows[0]?.span.first : undefined,
    timeline.setCenter,
    timeline.setRadius,
  );

  // Pan while a captured pointer is held against the timeline edge. Include
  // the scroll distance in the drag delta so the preview and drop agree.
  const moving = !!drag || !!range;
  useEffect(() => {
    if (!moving) return;
    let frame: number;
    const pan = () => {
      const el = view.current;
      if (el && pointerX.current !== undefined) {
        const box = el.getBoundingClientRect();
        const left = box.right - visible.width;
        const dx = pointerX.current - Math.max(left + 24, Math.min(box.right - 24, pointerX.current));
        if (dx) {
          el.scrollLeft += Math.max(-16, Math.min(16, dx / 3));
          const x = el.scrollLeft + pointerX.current;
          setDrag((current) => {
            if (!current) return current;
            const days = Math.round((x - current.x) / current.scale);
            return current.days === days ? current : { ...current, days };
          });
          setRange((current) => {
            const last = Math.min(length - 1, Math.max(0, Math.floor((x - left) / width)));
            return !current || current.last === last ? current : { ...current, last };
          });
        }
      }
      frame = requestAnimationFrame(pan);
    };
    frame = requestAnimationFrame(pan);
    return () => {
      cancelAnimationFrame(frame);
      pointerX.current = undefined;
    };
  }, [moving, visible.width, width, length, view]);

  // Only draw paths incident to this window. A long dependency crossing it
  // with neither task here conveys no information and can cost thousands of paths.
  const paths = useMemo(() => {
    const result = [];
    for (let row = visible.start; row < visible.end; row++) {
      for (const path of schedule.lines.get(row) ?? []) {
        if (path.i === row || path.i < visible.start || path.i >= visible.end) result.push(path);
      }
    }
    return result;
  }, [schedule, visible]);
  const columns = useMemo(() => {
    const indices = Array.from({ length: Math.max(0, slice.to - slice.from) }, (_, i) => slice.from + i);
    // Retain the capture target even when a range drag scrolls beyond the buffer.
    if (range && !indices.includes(range.first)) indices.push(range.first);
    return indices.map((index) => {
      const date = axis.dateAt(index);
      const weekday = weekDayOf(date);
      return {
        date,
        index,
        start: axis.startAt(index),
        today: index === today,
        off: weekday > 5,
        border: weekday === 1,
      };
    });
  }, [axis, slice.from, slice.to, today, range?.first]);
  const cell = (index: number) => ({
    position: "absolute" as const,
    insetInlineStart: index * width,
    width,
    height: "100%",
  });
  return (
    <>
      {(issue || saving || notice) && (
        <span className={issue ? "pp-alert" : "pt-saved"} role={issue ? "alert" : "status"}>
          {issue || (saving ? t("projects.plan.saving") : notice)}
        </span>
      )}
      {/* oxlint-disable-next-line jsx-a11y/no-noninteractive-tabindex -- The timeline scrolls in both directions and needs an independent keyboard focus target. */}
      <section className="pt-table" ref={view} tabIndex={0} aria-label={t("projects.panel.gantt")}>
        <div className="pt-content" style={{ minWidth: "calc(var(--pt-name) + " + width * length + "px)" }}>
          <div className="pt-sticky">
            <div className="pt-header">
              <div className="pt-name">
                {t("projects.plan.title")}
                <span>{rows.length}</span>
              </div>
              <div className="pt-track">
                {columns.map((day) => (
                  <div
                    key={day.date}
                    style={cell(day.index)}
                    data-week={day.border}
                    data-today={day.today}
                    data-selected={
                      range &&
                      day.index >= Math.min(range.first, range.last) &&
                      day.index <= Math.max(range.first, range.last)
                    }
                    data-off={day.off}
                    data-first={day.date.endsWith("-01")}
                    title={date(day.start)}
                  >
                    <span>
                      {day.date.endsWith("-01")
                        ? displayDate(day.start, locale, { month: "short" })
                        : weekday(day.start)}
                    </span>
                    <b>{displayNumber(Number(day.date.slice(-2)))}</b>
                    {create && (
                      <button
                        type="button"
                        className="pt-add-date"
                        data-date={day.date}
                        title={t("projects.plan.pickDay", { date: date(day.start) })}
                        aria-label={t("projects.plan.pickDay", { date: date(day.start) })}
                        onClick={(event) => {
                          if (!event.detail) create(day.date, day.date);
                        }}
                        onPointerDown={(event) => {
                          if (!event.isPrimary || event.button !== 0) return;
                          event.currentTarget.setPointerCapture(event.pointerId);
                          picking.current = true;
                          setRange({ first: day.index, last: day.index });
                        }}
                        onPointerMove={(event) => {
                          if (
                            event.pointerType === "touch" ||
                            !picking.current ||
                            !event.currentTarget.hasPointerCapture(event.pointerId)
                          )
                            return;
                          pointerX.current = event.clientX;
                          const box = event.currentTarget.parentElement!.parentElement!.getBoundingClientRect();
                          const last = Math.max(
                            0,
                            Math.min(length - 1, Math.floor((length * (event.clientX - box.left)) / box.width)),
                          );
                          if (last !== range?.last) setRange({ first: day.index, last });
                        }}
                        onPointerUp={(event) => {
                          if (!event.currentTarget.hasPointerCapture(event.pointerId)) return;
                          picking.current = false;
                          const index = day.index;
                          const last = range?.last ?? index;
                          setRange(undefined);
                          create(axis.dateAt(Math.min(index, last)), axis.dateAt(Math.max(index, last)));
                        }}
                        onLostPointerCapture={() => {
                          picking.current = false;
                          setRange(undefined);
                        }}
                      />
                    )}
                  </div>
                ))}
              </div>
            </div>
            {track && (
              <div className="pt-agenda">
                <div className="pt-name">
                  <CalendarDays size={16} />
                  {t("projects.plan.track")}
                </div>
                <div className="pt-track">
                  {columns.map((day) => {
                    const index = day.index;
                    const entries = agenda.buckets.get(index);
                    const Icon = entries?.some(hasRoom) ? Video : CalendarDays;
                    const label =
                      entries &&
                      (entries.length > 1
                        ? t("projects.plan.scheduleDate", { date: date(day.start), count: entries.length })
                        : entries[0].title);
                    return (
                      <div key={day.date} style={cell(index)} data-off={day.off} data-week={day.border}>
                        {entries && (
                          <button
                            type="button"
                            title={label}
                            aria-label={label}
                            data-group={entries.length > 1}
                            data-zoom={zoom}
                            onClick={() => (entries.length > 1 ? setGroup(index) : adjust(entries[0]))}
                          >
                            <Icon size={16} />
                            {entries.length > 1 ? (
                              <span>{entries.length}</span>
                            ) : (
                              zoom >= 2 && <bdi>{entries[0].title}</bdi>
                            )}
                          </button>
                        )}
                      </div>
                    );
                  })}
                </div>
              </div>
            )}
          </div>
          <div className="pt-rows" style={{ height: Math.max(1, rows.length) * rowHeight }}>
            <div className="pt-track pt-grid" aria-hidden="true">
              {columns.map((day) => (
                <div
                  key={day.date}
                  style={cell(day.index)}
                  data-week={day.border}
                  data-today={day.today}
                  data-off={day.off}
                />
              ))}
              {target && <i className="pt-deadline" style={{ left: ((target.first + 0.5) * 100) / length + "%" }} />}
            </div>
            {!!paths.length && (
              <svg
                className="pt-links"
                style={{ top: visible.start * rowHeight, height: (visible.end - visible.start) * rowHeight }}
                viewBox={
                  "0 " +
                  visible.start * rowHeight +
                  " " +
                  length * width +
                  " " +
                  (visible.end - visible.start) * rowHeight
                }
                preserveAspectRatio="none"
                aria-hidden
              >
                {paths.map(({ i, j, conflict, start, end }) => {
                  const x1 = start * width,
                    x2 = end * width;
                  const y1 = (i + 0.5) * rowHeight,
                    y2 = (j + 0.5) * rowHeight;
                  const turn = y1 + (Math.sign(j - i) * rowHeight) / 2;
                  const path = x2 > x1 + 18 ? `H${x2 - 10} V${y2}` : `h9 V${turn} H${x2 - 10} V${y2}`;
                  return (
                    <path
                      key={i + "/" + j}
                      data-conflict={conflict}
                      d={`M${x1} ${y1} ${path} H${x2 - 2} m-5 -4 l5 4 -5 4`}
                    />
                  );
                })}
              </svg>
            )}
            {(goal.plan?.milestones ?? []).map((mark) => {
              const day = axis.index(mark.date);
              if (day < 0 || day >= length) return null;
              return (
                <div
                  key={mark.id}
                  className="pt-marker"
                  data-done={mark.done}
                  title={mark.title}
                  style={{ left: "calc(var(--pt-name) + (100% - var(--pt-name)) * " + (day + 0.5) / length + ")" }}
                >
                  {openMark ? (
                    <button type="button" onClick={() => openMark(mark)} aria-label={mark.title}>
                      <i />
                    </button>
                  ) : (
                    <i />
                  )}
                </div>
              );
            })}
            {rows.slice(visible.start, visible.end).map(({ item, current, baseline, plan, span: position }, i) => {
              const state = stateOf(item);
              const format = item.allDay ? date : detailed;
              const title = item.title || t(`projects.panel.kind.${item.kind}`);
              // What begins and ends on one day names it once.
              const between = (start: string, end: string) =>
                start === end ? start : t("projects.plan.inRange", { start, end });
              const when =
                item.start === undefined
                  ? t("projects.plan.unscheduled")
                  : item.end
                    ? between(format(item.start), format(item.end - Number(!!item.allDay)))
                    : t("projects.plan.due", { date: format(item.start) });
              const hint =
                state === "late"
                  ? t(item.overdue ? "projects.summary.overdue" : "projects.plan.afterDue") + " · " + when
                  : when;
              const editable =
                item.kind === "task" &&
                item.editable &&
                item.version &&
                item.status === "open" &&
                goal.state === "active" &&
                goal.canEdit &&
                !saving;
              const warning = item.kind === "task" && schedule.warnings.get(item.id);
              const detail = [item.assignee, hint].filter(Boolean).join(" · ");
              const hasAssignee = item.assigneeId || item.assignee;
              const Icon = item.status === "done" ? Check : item.kind === "task" ? ListChecks : CalendarDays;
              const dueOnly = !!current && !item.end && item.kind === "task";
              const edge = drag?.id === item.id ? undefined : timelineEdge(position, visible, width, dueOnly);
              return (
                <div
                  key={[item.kind, item.id, item.start].join("/")}
                  className="pt-row"
                  data-state={state}
                  data-task={item.kind === "task" ? item.id : undefined}
                  data-target={link?.to === item.id}
                  style={{ top: (visible.start + i) * rowHeight, height: rowHeight }}
                >
                  <div className="pt-name">
                    {!hasAssignee && <Icon size={18} />}
                    <div className="pt-caption">
                      <button
                        type="button"
                        className="pt-title"
                        onClick={() => adjust(item)}
                        title={[
                          title,
                          plan
                            ? t("projects.plan.compareTip", {
                                current: hint,
                                plan: dayText(plan.start) + " – " + dayText(plan.end),
                              })
                            : detail,
                          warning,
                        ]
                          .filter(Boolean)
                          .join(" · ")}
                      >
                        <bdi>{title}</bdi>
                      </button>
                      <div className="pt-byline">
                        {hasAssignee && <PersonChip id={item.assigneeId} name={item.assignee} size={20} />}
                        <small data-warning={schedule.conflicts.has(item.id)}>
                          {warning
                            ? t(schedule.conflicts.has(item.id) ? "projects.plan.overlap" : "projects.plan.blocked")
                            : item.end
                              ? between(date(item.start!), date(item.end - 1))
                              : item.start === undefined
                                ? when
                                : date(item.start)}
                        </small>
                      </div>
                    </div>
                  </div>
                  {edge && (
                    <button
                      type="button"
                      className="pt-locate"
                      data-side={edge}
                      title={t("projects.plan.locate", { title })}
                      aria-label={t("projects.plan.locate", { title })}
                      onClick={(event) => {
                        event.stopPropagation();
                        if (!event.detail) view.current?.focus({ preventScroll: true });
                        locate((position.first + position.last) / 2);
                      }}
                    >
                      <ArrowLeft size={18} />
                    </button>
                  )}
                  <div className="pt-line" data-compare={compare && !!baseline}>
                    {track &&
                      Array.from(agenda.pins.get(item.id) ?? [], ([day, event]) => (
                        <button
                          className="pt-meeting-pin"
                          type="button"
                          key={day}
                          title={event.title}
                          aria-label={event.title}
                          style={{ left: ((day + 0.5) * 100) / length + "%" }}
                          onClick={() => adjust(event)}
                        >
                          <Video size={14} />
                        </button>
                      ))}
                    {[current, baseline].map((span, layer) => {
                      if (!span) return null;
                      const planned = layer === 1;
                      const milestone = !planned && dueOnly;
                      const active = drag?.id === item.id && drag.baseline === planned ? drag : undefined;
                      const first = span.first + (active && active.part !== "end" ? active.days : 0);
                      const last = span.last + (active && active.part !== "start" ? active.days : 0);
                      return (
                        <Fragment key={layer}>
                          <button
                            type="button"
                            tabIndex={-1}
                            aria-label={title}
                            className={planned ? "pt-baseline" : milestone ? "pt-point" : "pt-bar"}
                            data-edit={!!editable}
                            data-drag={!!active}
                            title={
                              planned && plan
                                ? t("projects.plan.baseline") + " · " + dayText(plan.start) + " – " + dayText(plan.end)
                                : editable
                                  ? t("projects.plan.move")
                                  : title
                            }
                            onClick={(event) => {
                              if (!event.detail || !skipBarClick.current) adjust(item);
                            }}
                            onPointerDown={(event) => {
                              if (!event.isPrimary || event.button !== 0) return;
                              skipBarClick.current = false;
                              // A swipe browses the timeline. Touch users can edit exact dates in the task dialog.
                              if (!editable || event.pointerType === "touch") return;
                              const el = event.currentTarget;
                              el.setPointerCapture(event.pointerId);
                              const part = (event.target as HTMLElement).dataset.part as DragPart | undefined;
                              const head = view.current!.querySelector(".pt-sticky")!.getBoundingClientRect();
                              skipBarClick.current = !!part;
                              setDrag({
                                baseline: planned,
                                id: item.id,
                                pointer: event.pointerId,
                                part: part ?? "move",
                                days: 0,
                                x: event.clientX + view.current!.scrollLeft,
                                y: event.clientY,
                                scale: el.parentElement!.getBoundingClientRect().width / length,
                                // Right under the days there is no room above the bar for its bubble.
                                below: el.getBoundingClientRect().top - head.bottom < 30,
                              });
                            }}
                            onPointerMove={(event) => {
                              if (!active || active.pointer !== event.pointerId) return;
                              pointerX.current = event.clientX;
                              const delta = event.clientX + view.current!.scrollLeft - active.x;
                              if (Math.hypot(delta, event.clientY - active.y) >= 5) skipBarClick.current = true;
                              const days = Math.round(delta / active.scale);
                              if (days !== active.days) setDrag({ ...active, days });
                            }}
                            onPointerUp={(event) => {
                              if (active?.pointer !== event.pointerId) return;
                              if (active.days) skipBarClick.current = true;
                              setDrag(undefined);
                              void drop(item, active);
                            }}
                            onLostPointerCapture={() => setDrag(undefined)}
                            onPointerCancel={() => setDrag(undefined)}
                            style={{
                              left: (100 * (first + Number(milestone) * 0.5)) / length + "%",
                              width: milestone ? undefined : (100 * Math.max(0.5, last + 1 - first)) / length + "%",
                              borderTopLeftRadius: span.continued ? 0 : undefined,
                              borderBottomLeftRadius: span.continued ? 0 : undefined,
                              borderTopRightRadius: span.continues ? 0 : undefined,
                              borderBottomRightRadius: span.continues ? 0 : undefined,
                            }}
                          >
                            {!planned && !milestone && (last - first + 1) * width > 90 && title}
                            {!milestone && editable && (
                              <>
                                {!span.continued && <i data-part="start" />}
                                {!span.continues && <i data-part="end" />}
                              </>
                            )}
                          </button>
                          {active && !!active.days && (
                            <b
                              className="pt-bubble"
                              data-below={active.below}
                              style={{ left: (100 * first) / length + "%" }}
                            >
                              {active.days > 0 && "+"}
                              {active.days} · {date(axis.startAt(first))}
                              {!milestone && " – " + date(axis.startAt(last))}
                            </b>
                          )}
                          {!planned && editable && !span.continues && (
                            <i
                              className="pt-connector"
                              title={t("projects.plan.linkDrag")}
                              style={{ left: (100 * (last + 1)) / length + "%" }}
                              onPointerDown={(event) => {
                                if (!event.isPrimary || event.button !== 0) return;
                                event.currentTarget.setPointerCapture(event.pointerId);
                                setLink({ from: item.id, x: event.clientX, y: event.clientY });
                              }}
                              onPointerMove={(event) => {
                                if (!link || !event.currentTarget.hasPointerCapture(event.pointerId)) return;
                                const row = document
                                  .elementFromPoint(event.clientX, event.clientY)
                                  ?.closest<HTMLElement>(".pt-row");
                                const to = row?.dataset.task;
                                setLink({
                                  from: item.id,
                                  to: to !== item.id ? to : undefined,
                                  x: event.clientX,
                                  y: event.clientY,
                                });
                              }}
                              onPointerUp={() => {
                                if (link?.to) void connectTasks(item.id, link.to);
                                setLink(undefined);
                              }}
                              onLostPointerCapture={() => setLink(undefined)}
                            />
                          )}
                        </Fragment>
                      );
                    })}
                  </div>
                </div>
              );
            })}
          </div>
        </div>
      </section>
      {link && (
        <span className="pt-link-hint" style={{ left: link.x, top: link.y }}>
          {t("projects.plan.linkDrag")}
        </span>
      )}
      {group !== undefined && (
        <Dialog
          className="psect-dialog pt-composer"
          title={date(axis.startAt(group))}
          onClose={() => setGroup(undefined)}
        >
          <div className="pt-related">
            {agenda.buckets.get(group)?.map((item) => (
              <button
                type="button"
                key={item.id + "/" + item.start}
                onClick={() => {
                  setGroup(undefined);
                  adjust(item);
                }}
              >
                {hasRoom(item) ? <Video size={18} /> : <CalendarDays size={18} />}
                <bdi>{item.title}</bdi>
                {!item.allDay && detailed(item.start!)}
              </button>
            ))}
          </div>
        </Dialog>
      )}
      {!rows.length && !agenda.buckets.size && <p className="pt-empty">{t("projects.plan.inMonth")}</p>}
      <div className="pt-key">
        <span data-state="planned">{t("projects.plan.scheduled")}</span>
        <span data-state="done">{t("projects.summary.done")}</span>
        <span data-state="late">{t("projects.summary.overdue")}</span>
        <span data-state="event">{t("projects.panel.kind.event")}</span>
        {compare && (
          <span className="pt-base-key">
            {t(goal.plan?.baselines?.length ? "projects.plan.baseline" : "projects.plan.noPlan")}
          </span>
        )}
        <span className="pt-diamond">{t("projects.plan.landmark")}</span>
        {target && <b>{t("projects.panel.deadline", { date: date(deadline!) })}</b>}
      </div>
    </>
  );
}

function MatchTitle({ title, query }: { title: string; query: string }) {
  const search = query.trim();
  if (!search) return title;
  const parts = title.split(new RegExp("(" + search.replace(/[.*+?^${}()|[\]\\]/g, "\\$&") + ")", "iu"));
  return parts.map((part, index) => (index % 2 ? <mark key={index}>{part}</mark> : part));
}

function ScheduleList({
  items,
  activeId,
  projection,
  edit,
  open,
  filtered,
  linkTask,
  w,
}: {
  w: Work;
  open(item: ProjectItem): void;
  items: ProjectItem[];
  activeId?: string;
  projection: ReturnType<typeof useListProjection>;
  edit?: (item: ProjectItem) => void;
  filtered: boolean;
  linkTask?(): void;
}) {
  const t = useT(),
    locale = useLocale();
  const [renaming, rename] = useState<ProjectItem>();
  const subject = useRef<HTMLDivElement>(null);
  const [titleDraft, saveTitleDraft] = useState<string>();
  const [newTaskDraft, saveNewTaskDraft] = useState("");
  function startRename(item: ProjectItem) {
    saveTitleDraft(undefined);
    rename(item);
  }
  function closeRename() {
    saveTitleDraft(undefined);
    rename(undefined);
    const row = subject.current;
    requestAnimationFrame(() => row?.querySelector("a")?.focus());
  }
  const { folded, fold } = projection;
  const [adding, add] = useState<string>();
  const [fieldForm, newField] = useState(false);
  const [over, hover] = useState<string>();
  const windowed = useWorkRows(w, projection);
  const { sections, hierarchical, rows } = windowed;
  const count = rows.length;
  const anchor = useRef<string>(undefined);
  function toggleRow(row: number, checked: boolean, shift: boolean) {
    const index = shift && anchor.current ? rows.findIndex((item) => item.id === anchor.current) : -1;
    const start = index === -1 ? row : index;
    const selected = new Set(w.selected);
    for (const item of rows.slice(Math.min(start, row), Math.max(start, row) + 1)) {
      if (item.kind !== "task") continue;
      if (checked) selected.add(item.id);
      else selected.delete(item.id);
    }
    anchor.current = rows[row].id;
    w.select([...selected]);
  }
  const targetId = projection.match ?? activeId;
  const targetIndex = targetId ? rows.findIndex((item) => rowKey(item) === targetId) : -1;
  const revealTarget = useEffectEvent((index: number) => windowed.reveal(index));
  const scrollPort = windowed.table;
  useEffect(() => {
    if (targetIndex < 0) return;
    revealTarget(targetIndex);
    const frame = requestAnimationFrame(() => {
      const row = scrollPort.current?.querySelector<HTMLElement>('.pt-entry[data-current="true"]');
      row?.scrollIntoView({ block: "nearest", inline: "nearest" });
    });
    return () => cancelAnimationFrame(frame);
  }, [targetId, targetIndex, scrollPort]);
  const date = displayDateFormatter(locale, { month: "short", day: "numeric" });
  const hour = displayDateFormatter(locale, { hour: "numeric", minute: "2-digit" });
  function dates(item: ProjectItem) {
    if (item.start === undefined) return t("projects.plan.unscheduled");
    const start = date(item.start);
    if (!item.end) return t("projects.plan.due", { date: item.allDay ? start : start + " " + hour(item.start) });
    const end = date(item.end - Number(!!item.allDay));
    if (start !== end) return start + " – " + end;
    return item.allDay ? start : start + " · " + hour(item.start) + " – " + hour(item.end);
  }
  const columns = columnsOf(w.view, w.work.fields);
  const menu = useTableMenu();
  const grid = useColumnLayout(w, columns, windowed.table, windowed.viewport);
  const range = useRange(
    w,
    rows,
    columns.map((column) => column.field),
    windowed,
    grid.revealColumn,
  );
  const { cells, layout } = grid;
  const mounted = cells
    .map((cell, col) => ({ ...cell, col }))
    .filter(
      ({ col }) =>
        col < grid.count || (col >= grid.window.first && col < grid.window.end) || col === range.editing?.col,
    );
  const pendingExpand = useRef<ReturnType<typeof setTimeout>>(undefined);
  function cancelExpand() {
    clearTimeout(pendingExpand.current);
    pendingExpand.current = undefined;
  }
  useEffect(() => cancelExpand, []);
  function expand(key: string) {
    w.collapse(w.collapsed.filter((k) => k !== key));
  }
  function keys(event: React.KeyboardEvent) {
    if (
      event.defaultPrevented ||
      event.nativeEvent.isComposing ||
      (event.target as Element).closest("input, textarea, [contenteditable], [role=dialog]")
    )
      return;
    if (!(event.ctrlKey || event.metaKey) || event.altKey) return;
    const key = event.key.toLowerCase();
    if (key !== "z" && key !== "y") return;
    const action = key === "y" || event.shiftKey ? w.redo : w.undo;
    if (action && !w.busy) {
      event.preventDefault();
      void action();
    }
  }
  function target(section: (typeof sections)[number], before: string | null) {
    const key = before ?? "group." + section.key;
    return {
      "data-drop": over === key,
      onDragOver(event: React.DragEvent) {
        if (!event.dataTransfer.types.includes("application/x-ows-row")) return;
        event.preventDefault();
        hover(key);
        if (section.closed && !pendingExpand.current)
          pendingExpand.current = setTimeout(() => {
            expand(section.key);
            cancelExpand();
          }, 650);
      },
      onDragLeave(event: React.DragEvent) {
        if (event.relatedTarget instanceof Node && event.currentTarget.contains(event.relatedTarget)) return;
        cancelExpand();
        hover(undefined);
      },
      onDrop(event: React.DragEvent) {
        cancelExpand();
        hover(undefined);
        const id = event.dataTransfer.getData("application/x-ows-row");
        if (!id || !w.canEdit || w.busy || w.levels.includes("state")) return;
        event.preventDefault();
        // A refresh can hide the source or another selected task between drag start and drop.
        const visible = new Set(rows.filter((item) => item.kind === "task").map((item) => item.id));
        if (!visible.has(id)) return;
        const ids =
          w.selected.includes(id) && !w.levels.includes("owner")
            ? w.selected.filter((taskId) => visible.has(taskId))
            : [id];
        if (before && ids.includes(before)) return;
        void w.move(ids, section.path, w.view.sorts.length ? undefined : before);
      },
    };
  }
  return (
    <div
      className="pt-list pw-table"
      data-compact={!!w.view.compact}
      data-divided={items.length > 0 && grid.divided}
      style={
        {
          "--pw-index-width": Math.max(2, String(count).length) + "ch",
          "--pw-title-width": grid.subject + "px",
          "--pw-fields-width": grid.fields + "px",
          "--pw-boundary": grid.boundary + "px",
          "--pw-group-height": groupHeaderHeight + "px",
          "--pw-add-height": addRowHeight + "px",
        } as CSSProperties
      }
    >
      {grid.desktop && items.length > 0 && <FreezeHandle w={w} columns={columns} grid={grid} />}
      <TableMenu
        menu={menu}
        w={w}
        columns={columns}
        limit={grid.limit}
        range={range}
        open={open}
        rename={startRename}
        add={(id) => {
          saveNewTaskDraft("");
          add("child." + id);
          fold(new Set([...folded].filter((key) => key !== id)));
        }}
      />
      {fieldForm && <FieldsDialog w={w} stages={false} initial="" close={() => newField(false)} />}
      <DataGrid
        className="pw-scroll"
        ref={range.table}
        view={w.viewportKey}
        memory={w.positions}
        virtual={windowed.virtual}
        onKeyDown={keys}
        data-trail={windowed.trail.length > 0}
      >
        <div className="pt-columns" style={layout}>
          <span data-edge={!grid.count}>
            <ListChecks size={16} aria-hidden />
            {t("projects.plan.item")}
            {items.length > 0 && <span className="pw-count">{displayNumber(items.length)}</span>}
          </span>
          <ColumnHeaders w={w} grid={grid} columns={columns} range={range} menu={menu} />
          {w.canEdit && (
            <button type="button" className="pw-plus" aria-label={w.label("addField")} onClick={() => newField(true)}>
              <Plus size={16} />
            </button>
          )}
        </div>
        {!!windowed.trail.length && (
          <div className="pw-trail">
            <div>
              {windowed.trail.map(({ key, name }, i) => (
                <Fragment key={key}>
                  {i > 0 && <ChevronRight aria-hidden size={14} />}
                  <button type="button" onClick={() => windowed.locate(key)} title={name}>
                    <bdi>{name}</bdi>
                  </button>
                </Fragment>
              ))}
              {windowed.trail.length > 0 && (
                <span className="pw-count">{displayNumber(windowed.trail.at(-1)!.count)}</span>
              )}
            </div>
          </div>
        )}
        {!items.length && (
          <div className="pw-empty">
            <span className="pw-empty-mark">
              <ListChecks size={24} aria-hidden />
            </span>
            <strong>{t(filtered ? "projects.plan.noResults" : "projects.panel.empty.progress")}</strong>
            <div className="pw-empty-actions">
              {filtered && (
                <button
                  type="button"
                  onClick={() => {
                    w.update({ filters: [], query: "", scope: "", any: false });
                    w.setSlice(undefined);
                  }}
                >
                  {t("projects.graph.clear")}
                </button>
              )}
              {!w.group && sections[0]?.quick && (
                <QuickTask
                  w={w}
                  destination=""
                  adding={adding === "group."}
                  set={(on) => add(on ? "group." : undefined)}
                />
              )}
              {!filtered && linkTask && !adding && (
                <button type="button" onClick={linkTask}>
                  <Link size={16} aria-hidden />
                  {t("projects.panel.add.task")}
                </button>
              )}
            </div>
          </div>
        )}
        {!!windowed.first && <div aria-hidden style={{ height: windowed.first }} />}
        {sections.map((section) => (
          <Fragment key={section.key}>
            {section.gap && <div aria-hidden className="pw-group-gap" style={{ height: groupGap }} />}
            {section.heading && (
              <button
                type="button"
                className="pw-heading"
                data-level={section.depth}
                style={{ "--pw-level": section.depth - 1 } as CSSProperties}
                {...target(section, null)}
                aria-expanded={!section.closed}
                onClick={() =>
                  w.collapse(
                    section.closed ? w.collapsed.filter((key) => key !== section.key) : [...w.collapsed, section.key],
                  )
                }
              >
                <ChevronDown size={16} />
                <span className="pw-dot" data-tone={section.color} />
                {section.depth > 1 && (
                  <bdi className="pw-group-field">{w.model.names.get(w.levels[section.depth - 1])}</bdi>
                )}
                <bdi className="pw-group-name" title={section.name}>
                  {section.name}
                </bdi>
                <span className="pw-count">{displayNumber(section.items.length)}</span>
                {(w.view.aggregate || (w.levels[section.depth - 1] === "parentTask" && section.id)) && (
                  <Summary w={w} items={section.items} />
                )}
              </button>
            )}
            {section.lines.map(({ item, depth, branch }, index) => {
              const row = section.offset + index;
              const progress = item.kind === "task" && w.model.progress.get(item.id);
              const state = stateOf(item);
              const label = dates(item);
              const writable = w.canEdit && item.kind === "task" && item.editable && item.status === "open";
              const editing = writable && renaming?.id === item.id;
              return (
                <Fragment key={rowKey(item)}>
                  <div
                    className="pt-entry"
                    data-state={state}
                    data-current={targetIndex === row}
                    data-record={item.id}
                    style={layout}
                    {...(item.kind === "task" && !editing && menu.handlers({ item, row }))}
                    {...target(section, item.kind === "task" ? item.id : null)}
                  >
                    <div
                      ref={editing ? subject : undefined}
                      className="pw-inline pw-subject"
                      data-edge={!grid.count}
                      data-tone={w.model.color(item, w.view)}
                    >
                      <span className="pw-index">
                        <span aria-hidden>{displayNumber(row + 1)}</span>
                        <SelectItem item={item} w={w} toggle={(checked, shift) => toggleRow(row, checked, shift)} />
                      </span>
                      {hierarchical && (
                        <span
                          className="pw-indent"
                          data-nested={depth > 0}
                          style={{ "--pw-depth": Math.min(4, depth) } as CSSProperties}
                        >
                          {branch && (
                            <button
                              type="button"
                              className="pw-tree"
                              aria-expanded={!folded.has(item.id)}
                              aria-label={w.label("children") + " · " + item.title}
                              onClick={() => {
                                const next = new Set(folded);
                                if (folded.has(item.id)) next.delete(item.id);
                                else next.add(item.id);
                                w.select([]);
                                fold(next);
                              }}
                            >
                              <ChevronDown size={16} />
                            </button>
                          )}
                        </span>
                      )}
                      {item.kind === "task" ? (
                        <Complete w={w} item={item} />
                      ) : hasRoom(item) ? (
                        <Video size={18} />
                      ) : (
                        <CalendarDays size={18} />
                      )}
                      {editing ? (
                        <Rename
                          w={w}
                          initial={renaming.title}
                          draft={titleDraft}
                          onDraft={saveTitleDraft}
                          label={w.label("title")}
                          close={closeRename}
                          save={(title) => w.edit(renaming, { title })}
                        />
                      ) : (
                        <>
                          <a
                            href={item.href}
                            title={item.title}
                            aria-keyshortcuts={writable ? "F2" : undefined}
                            onKeyDown={(event) => {
                              if (event.key === " ") {
                                event.preventDefault();
                                open(item);
                              }
                              if (writable && event.key === "F2") {
                                event.preventDefault();
                                startRename(item);
                              }
                            }}
                            onClick={(event) => {
                              if (!event.metaKey && !event.ctrlKey && !event.shiftKey) {
                                event.preventDefault();
                                open(item);
                              }
                            }}
                          >
                            <bdi>
                              <MatchTitle title={item.title} query={w.view.query} />
                            </bdi>
                          </a>
                          {progress && (
                            <span className="pw-count" title={w.label("children")}>
                              {displayNumber(progress.done)}/{displayNumber(progress.total)}
                            </span>
                          )}
                          {item.kind === "task" && (
                            <>
                              {w.canEdit && !w.levels.includes("state") && !(w.view.sorts.length && !w.group) && (
                                <span
                                  className="pw-handle"
                                  title={w.label("moveRow")}
                                  draggable={!w.busy}
                                  onDragEnd={() => {
                                    cancelExpand();
                                    hover(undefined);
                                  }}
                                  onDragStart={(e) => {
                                    e.dataTransfer.effectAllowed = "move";
                                    e.dataTransfer.setData("application/x-ows-row", item.id);
                                  }}
                                >
                                  <GripVertical size={16} />
                                </span>
                              )}
                              <button
                                type="button"
                                className="pw-row-menu"
                                aria-haspopup="menu"
                                aria-label={w.label("rowMenu") + " · " + item.title}
                                onClick={(e) => menu.launch(e, { item, row })}
                              >
                                <Ellipsis size={16} />
                              </button>
                            </>
                          )}
                          {writable && (
                            <button
                              type="button"
                              className="pw-edit"
                              aria-label={w.label("edit") + " · " + item.title}
                              disabled={w.busy}
                              onClick={() => startRename(item)}
                            >
                              <Pencil size={16} />
                            </button>
                          )}
                        </>
                      )}
                    </div>
                    {mounted.map(({ field, style, numeric, edge, col }) => (
                      <div
                        key={field}
                        style={{ ...style, gridColumn: col + 2 }}
                        data-edge={edge}
                        data-fixed={!!style}
                        data-numeric={numeric}
                        className="pw-data"
                        {...range.cell(row, col)}
                      >
                        {range.handle(row, col)}
                        {range.editor(row, col) ??
                          (field === "due" ? (
                            edit && item.kind === "task" && item.editable && item.status === "open" ? (
                              <button
                                type="button"
                                className="pt-edit-date"
                                data-empty={item.start === undefined}
                                title={t("projects.plan.adjust")}
                                onClick={() => edit(item)}
                              >
                                {label}
                              </button>
                            ) : (
                              <span>{label}</span>
                            )
                          ) : item.kind !== "task" && field !== "state" && field !== "id" ? null : (
                            <Cell w={w} item={item} id={field} />
                          ))}
                      </div>
                    ))}
                    {w.canEdit && <span style={{ gridColumn: cells.length + 2 }} />}
                  </div>
                  {adding === "child." + item.id && (
                    <QuickTask
                      w={w}
                      destination={section.path}
                      parent={item.id}
                      draft={newTaskDraft}
                      onDraft={saveNewTaskDraft}
                      adding
                      set={() => add(undefined)}
                    />
                  )}
                </Fragment>
              );
            })}
            {section.quick && (items.length > 0 || !!w.group) && (
              <div className="pw-group-add" {...(w.group ? target(section, null) : {})}>
                <QuickTask
                  w={w}
                  destination={section.path}
                  draft={adding === "group." + section.key ? newTaskDraft : undefined}
                  onDraft={saveNewTaskDraft}
                  adding={adding === "group." + section.key}
                  set={(on) => {
                    saveNewTaskDraft("");
                    add(on ? "group." + section.key : undefined);
                  }}
                />
              </div>
            )}
          </Fragment>
        ))}
        {!!windowed.after && <div aria-hidden style={{ height: windowed.after }} />}
      </DataGrid>
    </div>
  );
}

export function ProjectSchedule({
  rows,
  month,
  deadline,
  goal,
  reload,
  saved,
  create,
  composer,
  progressHost,
  linkTask,
  editGoal,
  actions,
  sources,
}: ScheduleProps & {
  composer(onCreated: (item: ProjectItem) => Promise<void>): ReactNode;
  progressHost: HTMLDivElement | null;
  linkTask?(): void;
  editGoal?(): void;
  sources(open: (item: ProjectItem) => void): ReactNode;
  actions(commands: { newEvent?(): void; instant?(): void; milestone(): void }): ReactNode;
  rows: ProjectRow[];
  month: ProjectMonthGrid;
  deadline?: number;
}) {
  const t = useT();
  const locale = useLocale();
  const [arrival] = useState(() => {
    const params = new URLSearchParams(location.hash.split("?")[1]);
    const date = params.get("on");
    if (!isPlainDate(date) || !goal.scheduleId || history.state?.projectProgress?.id === goal.id) return;
    const event = params.get("event");
    const occurrence = params.get("occurrence") ?? undefined;
    const linked = event && goal.bindings.some((b) => b.resource.type === DISCUSSION_EVENT && b.resource.id === event);
    return { date, request: linked ? { kind: "open" as const, date, event, occurrence } : undefined };
  });
  const [initialView] = useState(() => {
    if (arrival) return "calendar" as const;
    const previous = history.state?.projectProgress;
    if (previous?.id !== goal.id) return;
    if (previous.tab === "calendar" || previous.tab === "gantt" || previous.tab === "board")
      return previous.tab as "calendar" | "gantt" | "board";
  });
  const meeting = useProjectMeetings();
  const [mark, setMark] = useState<ProjectMilestone>();
  const [planning, setPlanning] = useState(false);
  const [adjusting, setAdjusting] = useState<ProjectItem>();
  const [focusRequest, setFocusRequest] = useState(0);
  const [track, setTrack] = useState(true);
  const [compare, setCompare] = useState(true);
  const [zoom, setZoom] = useState(0);
  const [expanded, setExpanded] = useState(false);
  const host = useRef<HTMLElement>(null);
  useEffect(() => {
    const sync = () => setExpanded(document.fullscreenElement === host.current);
    document.addEventListener("fullscreenchange", sync);
    return () => document.removeEventListener("fullscreenchange", sync);
  }, []);
  const { unscheduled, tasks, completed, allTasks } = useMemo(() => {
    const tasks = rows.flatMap(({ item }) => (item?.kind === "task" && item.status !== "dismissed" ? [item] : []));
    return {
      allTasks: tasks,
      unscheduled: tasks.filter((item) => item.start === undefined),
      tasks: tasks.length,
      completed: tasks.filter((item) => item.status === "done").length,
    };
  }, [rows]);
  const w = useWork(goal, allTasks, initialView, reload, saved);
  const { layout: view, scope: filter, query } = w.view;
  const calendar = view === "calendar";
  useEffect(() => {
    history.replaceState({ ...history.state, projectProgress: { id: goal.id, tab: view } }, "");
  }, [goal.id, view]);
  const timeline = useTimelineData(goal, rows, month.today, view === "gantt");
  const { dated } = timeline;
  function fitProject() {
    const table = host.current?.querySelector<HTMLElement>(".pt-table");
    const header = table?.querySelector<HTMLElement>(".pt-name");
    if (!table || !header) return;
    const available = table.clientWidth - header.offsetWidth;
    const days = timeline.axis.last - timeline.axis.first + 3;
    setZoom(Math.max(0, columnWidths.filter((width) => width * days <= available).length - 1));
    setFocusRequest((value) => -Math.abs(value) - 1);
  }
  const candidates = useMemo(() => {
    if (view === "board") return allTasks;
    const all = view === "list" || (view === "gantt" && compare) ? [...unscheduled, ...dated] : dated;
    return all.filter((item) => item.status !== "dismissed");
  }, [dated, unscheduled, allTasks, view, compare]);
  const matched = useMemo(
    () =>
      view === "list" || view === "board"
        ? w.model.sorted(candidates, w.view)
        : candidates.filter((item) => w.model.matches(item, w.view)),
    [candidates, w.model, w.view, view],
  );
  const sliced = (view === "list" || view === "board") && w.view.sliceBy;
  const inSlice = (item: ProjectItem) =>
    !sliced || w.slice === undefined || (w.model.values(item, sliced)[0] ?? "") === w.slice;
  // Use the same ungrouped fallback as the board for counts, bulk actions and creation feedback.
  const visibleGroups = (items: ProjectItem[]) => {
    if (!w.group || !w.view.hidden.length || (view !== "list" && view !== "board")) return items;
    const visible = new Set(groups(w, items).flatMap((column) => column.items));
    return items.filter((item) => visible.has(item));
  };
  const visible = visibleGroups(matched);
  const items = sliced && w.slice !== undefined ? visible.filter(inSlice) : visible;
  const heading = displayDate(calendarDays(displayTimeZone()).start(timeline.center || month.today), locale, {
    year: "numeric",
    month: "long",
  });
  const hasBaseline = !!goal.plan?.baselines?.length;
  const progress = t("projects.plan.completedCount", { done: completed, count: tasks });
  const canEdit = goal.canEdit && goal.state === "active";
  const surface = useScheduleSurface(
    goal,
    allTasks,
    calendar,
    arrival?.date ?? month.today,
    reload,
    setAdjusting,
    arrival?.request,
    calendar && (query || filter || w.view.filters.length) ? items : undefined,
  );
  const requested = new URLSearchParams(location.hash.split("?")[1]).get("task");
  const [followed, setFollowed] = useState<string | null>(null);
  if (requested && requested !== followed) {
    const item = allTasks.find((task) => task.id === requested);
    if (item) {
      setFollowed(requested);
      setAdjusting(item);
    }
  }
  const activeItem = adjusting && allTasks.find((task) => task.id === adjusting.id);
  const [panelWidth, setPanelWidth] = useState(480);
  const projection = useListProjection(w, items, activeItem?.id);
  const records = view === "list" ? projection.rows : items;
  const sequence = activeItem ? records.filter((item) => item.kind === "task") : [];
  function closeTask() {
    setAdjusting(undefined);
    if (requested) {
      const params = new URLSearchParams(location.hash.split("?")[1]);
      params.delete("task");
      history.replaceState(history.state, "", location.hash.split("?")[0] + "?" + params);
      setFollowed(null);
    }
  }
  const position = sequence.findIndex((item) => activeItem?.id === item.id);
  const openMark = (existing?: ProjectMilestone) =>
    setMark(
      existing ?? {
        id: crypto.randomUUID(),
        date: view === "gantt" && timeline.center ? timeline.center : month.today,
        title: "",
        done: false,
        taskIds: [],
      },
    );
  return (
    <section
      ref={host}
      className="pt-schedule"
      style={{ "--pw-panel-width": panelWidth + "px" } as CSSProperties}
      aria-label={t("projects.panel.title.progress")}
    >
      {progressHost &&
        !expanded &&
        createPortal(
          <>
            <button
              type="button"
              className="pp-overview"
              title={tasks ? progress : t("projects.plan.overview")}
              aria-label={t("projects.plan.overview")}
              aria-describedby={tasks ? "project-plan-progress" : undefined}
              aria-expanded={planning}
              onClick={() => setPlanning(!planning)}
            >
              <span>{w.label("planShort")}</span>
              {!!tasks && (
                <>
                  <span className="pt-meter" aria-hidden>
                    <span style={{ width: (100 * completed) / tasks + "%" }} />
                  </span>
                  <span id="project-plan-progress" hidden>
                    {progress}
                  </span>
                  <span className="pw-ratio" title={progress}>
                    {displayNumber(completed)}/{displayNumber(tasks)}
                  </span>
                </>
              )}
              <ChevronDown size={18} aria-hidden />
            </button>
            {actions({
              newEvent: surface.create ? () => surface.create?.() : undefined,
              instant: meeting ? () => surface.start() : undefined,
              milestone: openMark,
            })}
          </>,
          progressHost,
        )}
      <WorkTools
        w={w}
        total={candidates.length}
        records={records}
        moveMatch={view === "list" ? projection.moveMatch : undefined}
        items={items}
        count={(draft) =>
          visibleGroups(candidates.filter((item) => inSlice(item) && w.model.matches(item, draft))).length
        }
        openTask={setAdjusting}
      />
      {sliced && <Slices w={w} items={visible} />}
      {w.view.aggregate && view === "list" && !w.group && <Summary w={w} items={items} />}
      {planning && (
        <div className="pt-planning">
          <PlanControls goal={goal} edit={editGoal} reload={reload} />
          <PlanningTools goal={goal} reload={reload} />
        </div>
      )}
      {mark && <PlanControls goal={goal} initial={mark} dismiss={() => setMark(undefined)} reload={reload} />}
      {view === "gantt" && (
        <div className="pt-tools pt-timeline">
          <div className="pt-controls">
            <button
              type="button"
              className="pt-today"
              disabled={timeline.axis.today < 0 || timeline.axis.today >= timeline.axis.length}
              onClick={() => setFocusRequest((value) => Math.abs(value) + 1)}
            >
              {t("projects.month.today")}
            </button>
            <button
              type="button"
              title={t("projects.plan.fit")}
              aria-label={t("projects.plan.fit")}
              onClick={fitProject}
            >
              <CenterFocus size={20} />
            </button>
            <strong aria-live="polite">{heading}</strong>
          </div>
          <div className="pt-controls">
            <button type="button" className="pt-compare" aria-pressed={track} onClick={() => setTrack(!track)}>
              <CalendarDays size={16} />
              {t("projects.plan.track")}
            </button>
            {!!unscheduled.length && (
              <button
                type="button"
                className="pt-undated"
                onClick={() => {
                  w.update({ query: "", scope: "", layout: "list" });
                }}
              >
                {t("projects.plan.unscheduled")} · {displayNumber(unscheduled.length)}
              </button>
            )}
            {hasBaseline && (
              <button type="button" className="pt-compare" aria-pressed={compare} onClick={() => setCompare(!compare)}>
                {compare && <Check size={16} />}
                {t("projects.plan.compare")}
              </button>
            )}
            <button
              type="button"
              title={t("projects.plan.zoomOut")}
              disabled={!zoom}
              onClick={() => setZoom((n) => n - 1)}
            >
              <ZoomOut size={18} />
            </button>
            <button
              type="button"
              title={t("projects.plan.zoomIn")}
              disabled={zoom === columnWidths.length - 1}
              onClick={() => setZoom((n) => n + 1)}
            >
              <ZoomIn size={18} />
            </button>
            {document.fullscreenEnabled && (
              <button
                type="button"
                title={t(expanded ? "projects.plan.collapse" : "projects.plan.expand")}
                onClick={() =>
                  expanded
                    ? void document.exitFullscreen()
                    : void host.current?.requestFullscreen().catch(() => undefined)
                }
              >
                {expanded ? <Minimize size={18} /> : <Maximize size={18} />}
              </button>
            )}
          </div>
        </div>
      )}
      {timeline.failed && (
        <p className="pp-alert">
          <output>{t("projects.summary.unavailable")}</output>
        </p>
      )}
      {view === "board" ? (
        <WorkBoard reload={reload} w={w} items={items} open={surface.open} />
      ) : view === "list" ? (
        <ScheduleList
          w={w}
          key={w.viewportKey}
          activeId={activeItem?.id}
          projection={projection}
          items={items}
          open={surface.open}
          edit={canEdit ? setAdjusting : undefined}
          linkTask={linkTask}
          filtered={!!query || !!filter || !!w.view.filters.length || w.slice !== undefined}
        />
      ) : calendar ? (
        !surface.create && (
          <ProjectMonth key={month.month} month={month} items={items} deadline={deadline} inspect={surface.open} />
        )
      ) : (
        <Gantt
          track={track}
          mark={canEdit ? openMark : undefined}
          compare={compare && hasBaseline}
          goal={goal}
          reload={reload}
          saved={saved}
          adjust={surface.open}
          create={create}
          focusRequest={focusRequest}
          searching={!!query.trim()}
          timeline={timeline}
          items={items}
          zoom={zoom}
          deadline={deadline}
        />
      )}
      {activeItem && (
        <TaskTiming
          key={activeItem.id}
          panel={view === "list" ? { width: panelWidth, set: setPanelWidth } : undefined}
          w={w}
          goal={w.current}
          previous={position > 0 ? () => setAdjusting(sequence[position - 1]) : undefined}
          next={
            position >= 0 && position + 1 < sequence.length ? () => setAdjusting(sequence[position + 1]) : undefined
          }
          reload={reload}
          task={activeItem}
          close={closeTask}
          editable={!!(canEdit && activeItem.editable && activeItem.status === "open")}
          start={
            meeting && canEdit
              ? () => {
                  surface.start(adjusting);
                  setAdjusting(undefined);
                }
              : undefined
          }
          schedule={
            meeting && canEdit && surface.create
              ? () => {
                  surface.create?.(adjusting);
                  setAdjusting(undefined);
                }
              : undefined
          }
          related={surface.related(activeItem, dated)}
          open={(item) => {
            setAdjusting(undefined);
            surface.open(item);
          }}
        />
      )}
      {surface.surface}
      {composer(w.created)}
      {sources(surface.open)}
    </section>
  );
}

function TaskDiscussions({ items, open }: { items: ProjectItem[]; open(item: ProjectItem): void }) {
  const t = useT(),
    locale = useLocale();
  const [expanded, setExpanded] = useState(false);
  const date = displayDateFormatter(locale, { month: "short", day: "numeric", hour: "numeric", minute: "2-digit" });
  const row = (item: ProjectItem) => (
    <button
      key={[item.kind, item.id, item.start].join("/")}
      type="button"
      title={item.title}
      onClick={() => open(item)}
    >
      <Video size={16} />
      <bdi>{item.title}</bdi>
      <span>{item.kind === "meeting" ? t("projects.plan.roomReady") : date(item.start!)}</span>
    </button>
  );
  return (
    <div className="pt-discussions">
      <div className="pt-related">{row(items[0])}</div>
      {items.length > 1 && (
        <button
          type="button"
          className="pt-more-meetings"
          aria-expanded={expanded}
          onClick={() => setExpanded(!expanded)}
        >
          {expanded
            ? t("projects.plan.fewerMeetings")
            : t("projects.plan.moreMeetings", { count: displayNumber(items.length - 1) })}
          <ChevronDown size={16} aria-hidden />
        </button>
      )}
      {expanded && items.length > 1 && <div className="pt-related pt-other-meetings">{items.slice(1).map(row)}</div>}
    </div>
  );
}

function TaskTiming({
  w,
  panel,
  goal,
  reload,
  task,
  close,
  editable,
  start: call,
  schedule,
  related,
  open,
  previous,
  next,
}: {
  w: Work;
  panel?: { width: number; set(width: number): void };
  previous?(): void;
  next?(): void;
  editable: boolean;
  start?(): void;
  schedule?(): void;
  related: ProjectItem[];
  open(item: ProjectItem): void;
  goal: ProjectRecord;
  reload(): void;
  task: ProjectItem;
  close(): void;
}) {
  const t = useT();
  const [editing, setEditing] = useState(false);
  const scheduleForm = useId();
  const creator = task.createdBy;
  const zone = task.timeZone ?? displayTimeZone();
  const local = (at: number) => createTimeService().toLocal(instant(at), zone).slice(0, 16);
  const originalStart = task.end ? local(task.start!) : "";
  const originalEnd = task.end ? local(task.end) : "";
  const times = useTaskTimes(originalStart, originalEnd, 1);
  const { start, end, invalid } = times;
  const [snapshot] = useState(goal);
  const [initial] = useState(() => taskExtras(snapshot.plan, task.id));
  const [extras, setExtras] = useState(initial);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const [planSaved, setPlanSaved] = useState(false);
  async function save() {
    if (!editable || busy || w.busy || !rescheduled || invalid || invalidExtras(extras)) return;
    setBusy(true);
    try {
      if (extras !== initial && !planSaved) {
        if (JSON.stringify(taskExtras(goal.plan, task.id)) !== JSON.stringify(initial)) {
          throw new Error(t("projects.head.changed"));
        }
        await saveExtras(goal, task.id, extras);
        setPlanSaved(true);
      }
      if (start !== originalStart || end !== originalEnd) {
        await callCapability(start ? "todos.item.schedule" : "todos.item.unschedule", {
          item: task.id,
          expectedVersion: task.version,
          ...(start && { start, end, timeZone: zone }),
        });
      }
      close();
      reload();
    } catch (reason) {
      setError(errorText(reason));
    } finally {
      setBusy(false);
    }
  }
  const rescheduled = extras !== initial || start !== originalStart || end !== originalEnd;
  const pending = editing || busy || w.busy || rescheduled;
  return (
    <TaskPanel
      panel={panel}
      pending={pending}
      previous={previous}
      next={next}
      title={w.label("taskDetails")}
      onClose={() => {
        if (busy || w.busy) return;
        if (editing) setEditing(false);
        else close();
      }}
      navigation={
        <>
          <bdi title={goal.title}>{goal.title}</bdi>
          <button
            type="button"
            disabled={!previous || pending}
            aria-label={t("projects.plan.previousTask")}
            onClick={previous}
          >
            <ChevronLeft size={18} />
          </button>
          <button type="button" disabled={!next || pending} aria-label={t("projects.plan.nextTask")} onClick={next}>
            <ChevronRight size={18} />
          </button>
        </>
      }
      dismiss={
        <button type="button" disabled={busy || w.busy} aria-label={t("workspace.close")} onClick={close}>
          <X size={18} />
        </button>
      }
    >
      <div className="psect-stack pw-task-body">
        <TaskProperties w={w} item={task} editing={editing} setEditing={setEditing} />
        <TaskHandoff w={w} item={task} />
        <details className="pw-related pt-task-menu">
          <summary>
            <ChevronDown size={16} />
            {t("projects.plan.taskActions")}
          </summary>
          <div className="pt-choices pt-task-actions">
            {call && (
              <button type="button" disabled={busy} onClick={call}>
                <Video size={16} />
                {t("projects.plan.instant")}
              </button>
            )}
            {schedule && (
              <button type="button" disabled={busy} onClick={schedule}>
                <CalendarDays size={16} />
                {t("projects.plan.scheduleMeeting")}
              </button>
            )}
            <a href={graphLink(goal.id, "todos.item", task.id)}>
              <Link size={16} />
              {t("projects.plan.relations")}
            </a>
            <a href={task.href}>
              <ExternalLink size={16} />
              {t("projects.plan.taskOpen")}
            </a>
            <TaskLink goalId={goal.id} taskId={task.id} />
          </div>
        </details>
        <TaskContext w={w} item={task} />
        <TaskDiscussion key={task.id} goal={goal} taskId={task.id} reload={reload} />
        {!!related.length && <TaskDiscussions items={related} open={open} />}
        {editable && (
          <form
            id={scheduleForm}
            className="pw-task-plan"
            onSubmit={(e) => {
              e.preventDefault();
              if (!editing) void save();
            }}
          >
            <div className="pw-inline">
              <CalendarDays size={16} />
              <strong>{t("projects.plan.timing")}</strong>
              <small>{zone}</small>
            </div>
            <TaskTimes times={times} zone={zone} disabled={busy || editing} />
            {invalid ? (
              <p className="pp-alert">{t("projects.plan.rangeError")}</p>
            ) : (
              <DependencyPreview goal={goal} taskId={task.id} end={end} zone={zone} />
            )}
            <fieldset className="pt-fields" disabled={busy || planSaved || editing}>
              <TaskExtras
                id={task.id}
                goal={snapshot}
                value={extras}
                change={setExtras}
                first={start.slice(0, 10)}
                last={end.slice(0, 10)}
              />
            </fieldset>
          </form>
        )}
        <ChangeHistory<ScheduleChange>
          key={task.id}
          className="pt-history"
          label={t("projects.plan.history")}
          creator={
            creator &&
            translateParts("projects.plan.author", {
              name:
                creator.kind === "person" ? (
                  <PersonChip key={creator.id} id={creator.id} name={creator.name} size={20} />
                ) : (
                  <bdi key={creator.id}>{creator.name ?? creator.id}</bdi>
                ),
            })
          }
          load={async (signal) => {
            const item = await callCapability<{ scheduleChanges?: ScheduleChange[] }>(
              "todos.item.get",
              { item: task.id },
              { signal },
            );
            return item.scheduleChanges ?? [];
          }}
          describe={(record) =>
            translateParts(
              record.fields.includes("created")
                ? "projects.plan.added"
                : record.fields.includes("done")
                  ? "projects.plan.doneBy"
                  : record.fields.includes("reopened")
                    ? "projects.plan.reopenedBy"
                    : record.fields.includes("planned")
                      ? "projects.plan.scheduling"
                      : "projects.plan.changed",
              {
                name: <PersonChip key={record.by} id={record.by} name={record.name} size={20} />,
              },
            )
          }
          details={(record) => (
            <>
              {record.from && <small>{record.from.replace(/T(\d\d:\d\d)(:\d\d)?/g, " $1")}</small>}
              {record.to && <small>→ {record.to.replace(/T(\d\d:\d\d)(:\d\d)?/g, " $1")}</small>}
            </>
          )}
        />
        {error && (
          <p role="alert" className="pp-alert">
            {error}
          </p>
        )}
      </div>
      {editable && rescheduled && !editing && (
        <div className="dialog-actions pt-submit">
          <small>{t("projects.plan.timing")}</small>
          <button type="button" disabled={busy || w.busy} className="text-button" onClick={close}>
            {t("workspace.cancel")}
          </button>
          <button
            form={scheduleForm}
            type="submit"
            className="psect-primary"
            disabled={busy || w.busy || invalid || invalidExtras(extras)}
          >
            {t("projects.save")}
          </button>
        </div>
      )}
    </TaskPanel>
  );
}
