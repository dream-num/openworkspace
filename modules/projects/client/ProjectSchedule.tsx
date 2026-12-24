import { Fragment, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { PlanControls } from "./ProjectPlan";
import { TaskTimes, useProjectMeetings, useTaskTimes } from "./ProjectComposer";
import { hasRoom, useScheduleSurface } from "./ProjectMeetings";
import { callCapability } from "@open-workspace/client-core/capabilities";
import { Dialog } from "@open-workspace/client-core/home/dialogs";
import { errorText } from "@open-workspace/client-core/shell";
import { DISCUSSION_EVENT, type ProjectMilestone, type ProjectRecord, type ScheduleChange } from "@open-workspace/core/projects";
import { graphLink } from "./project-relations";
import { projectApi } from "./project-api";
import { invalidExtras, saveExtras, TaskExtras, taskExtras } from "./TaskExtras";
import { shiftBlock, type DragPart } from "./task-schedule";
import { PersonChip } from "@open-workspace/client-core/people/PersonCard";
import { translateParts, useLocale, useT } from "@open-workspace/client-core/i18n";
import { displayNumber, displayTimeZone } from "@open-workspace/client-core/localization";
import { displayDate, displayDateFormatter } from "@open-workspace/client-core/model";
import { ChangeHistory } from "@open-workspace/client-core/ui/ChangeHistory";
import { SelectControl } from "@open-workspace/client-core/ui/Select";
import { Video, CalendarDays, Check, ChevronDown, ChevronLeft, ChevronRight, ListChecks, Maximize, Minimize, Search, ZoomIn, ZoomOut, CenterFocus, ArrowLeft } from "@open-workspace/client-core/ui/icons";
import { addDays, calendarDays, createTimeService, instant, isPlainDate, weekDayOf } from "@open-workspace/intl/time";
import { ProjectMonth, stateOf } from "./ProjectMonth";
import { columnWidths, rowHeight, useTimelineData, useTimelineViewport } from "./use-timeline";
import { timelineEdge, type ProjectMonthGrid } from "./project-month";
import { task, type Task, type ProjectItem, type ProjectRow } from "./project-sources";
import { newId } from "@open-workspace/client-core/id";

async function moveTask(item: ProjectItem, days: number, part: DragPart) {
  const block = shiftBlock(item, days, part, displayTimeZone());
  if (!block) return false;
  const saved = await callCapability<Task>("due" in block ? "todos.item.update" : "todos.item.schedule", {
    item: item.id, expectedVersion: item.version, ...block,
  });
  return task(saved);
}

type ScheduleProps = {
  goal: ProjectRecord;
  reload(): void;
  saved(item: ProjectItem): void;
  create?(first: string, last: string): void;
};
type Drag = { baseline: boolean; id: string; pointer: number; x: number; y: number; scale: number; days: number; part: DragPart };

function Gantt({ track, mark: openMark, compare, reload, items, timeline, zoom, deadline, focusRequest, searching, goal, saved, create, adjust }: ScheduleProps & {
  track: boolean; mark?(item: ProjectMilestone): void; compare: boolean; adjust(item: ProjectItem): void;
  items: ProjectItem[]; timeline: ReturnType<typeof useTimelineData>; zoom: number; deadline?: number; focusRequest: number; searching: boolean;
}) {
  const t = useT();
  const locale = useLocale();
  const { axis } = timeline;
  const weekday = displayDateFormatter(locale, { weekday: "narrow" });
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
        if (invalidExtras(extras)) { setIssue(t("projects.plan.rangeError")); return; }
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
    } catch (reason) { setIssue(errorText(reason)); }
    finally { setSaving(false); }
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
    const plans = new Map((compare ? goal.plan?.baselines : undefined)?.map(plan => [plan.taskId, plan]));
    const featured = new Set(goal.plan?.featuredEvents);
    return items.flatMap(item => {
      if (item.kind === "event" && !featured.has(item.id)) return [];
      const plan = item.kind === "task" ? plans.get(item.id) : undefined;
      const current = axis.span(item);
      const baseline = plan && { first: axis.index(plan.start), last: axis.index(plan.end), continued: false, continues: false };
      const span = current ?? baseline;
      return span ? [{ item, span, current, baseline, plan }] : [];
    });
  }, [items, axis, goal.plan, compare]);

  const [link, setLink] = useState<{ from: string; to?: string; x: number; y: number }>();
  async function connectTasks(before: string, after: string) {
    const plan = goal.plan ?? { dependencies: [], milestones: [] };
    if (plan.dependencies.some(edge => edge.before === before && edge.after === after)) return;
    setSaving(true);
    setIssue("");
    try {
      await projectApi.updateGoal({ projectId: goal.id, expectedVersion: goal.version, plan: {
        ...plan, dependencies: [...plan.dependencies, { before, after }],
      } });
      setNotice(t("projects.plan.saved"));
      reload();
    } catch (error) { setIssue(errorText(error)); }
    finally { setSaving(false); }
  }

  const schedule = useMemo(() => {
    const index = new Map<string, number>();
    rows.forEach(({ item }, i) => { if (item.kind === "task") index.set(item.id, i); });
    type Path = { i: number; j: number; conflict: boolean; start: number; end: number };
    const lines = new Map<number, Path[]>();
    function connect(index: number, path: Path) {
      const bucket = lines.get(index) ?? [];
      bucket.push(path);
      lines.set(index, bucket);
    }
    const warnings = new Map<string, string>();
    const conflicts = new Set<string>();
    const tasks = new Map(items.filter(item => item.kind === "task").map(item => [item.id, item]));
    for (const { before, after } of goal.plan?.dependencies ?? []) {
      const from = tasks.get(before), to = tasks.get(after);
      if (!from || !to) continue;
      const conflict = from.status !== "done" && to.start !== undefined && (from.end ?? from.start ?? 0) > to.start;
      if (conflict && to.status !== "done") conflicts.add(after);
      if (from.status !== "done" && to.status !== "done" && (conflict || !warnings.has(after))) {
        warnings.set(after, t(conflict ? "projects.plan.overlap" : "projects.plan.blocked") + " · " + from.title);
      }
      const i = index.get(before), j = index.get(after);
      if (i === undefined || j === undefined) continue;
      const path = { i, j, conflict, start: rows[i].span.last + (from.end ? 1 : 0.5), end: rows[j].span.first + (to.end ? 0 : 0.5) };
      connect(i, path);
      connect(j, path);
    }
    return { lines, warnings, conflicts };
  }, [items, rows, goal.plan, t]);

  const { view, visible, window: slice, locate, width } = useTimelineViewport(axis, zoom, focusRequest,
    searching ? rows[0]?.span.first : undefined, timeline.setCenter, timeline.setRadius);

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
          setDrag(current => {
            if (!current) return current;
            const days = Math.round((x - current.x) / current.scale);
            return current.days === days ? current : { ...current, days };
          });
          setRange(current => {
            const last = Math.min(length - 1, Math.max(0, Math.floor((x - left) / width)));
            return !current || current.last === last ? current : { ...current, last };
          });
        }
      }
      frame = requestAnimationFrame(pan);
    };
    frame = requestAnimationFrame(pan);
    return () => { cancelAnimationFrame(frame); pointerX.current = undefined; };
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
    return indices.map(index => {
      const date = axis.dateAt(index);
      const weekday = weekDayOf(date);
      return { date, index, start: axis.startAt(index), today: index === today, off: weekday > 5, border: weekday === 1 };
    });
  }, [axis, slice.from, slice.to, today, range?.first]);
  const cell = (index: number) => ({ position: "absolute" as const, insetInlineStart: index * width, width, height: "100%" });
  return <>
    {(issue || saving || notice) && <span className={issue ? "pp-alert" : "pt-saved"} role={issue ? "alert" : "status"}>
      {issue || (saving ? t("projects.plan.saving") : notice)}</span>}
    <div className="pt-table" ref={view} role="region" tabIndex={0} aria-label={t("projects.panel.gantt")}>
      <div className="pt-content" style={{ minWidth: "calc(var(--pt-name) + " + (width * length) + "px)" }}>
        <div className="pt-sticky">
        <div className="pt-header">
          <div className="pt-name">{t("projects.plan.title")}<span>{rows.length}</span></div>
          <div className="pt-track">
            {columns.map(day => <div key={day.date} style={cell(day.index)} data-week={day.border} data-today={day.today}
              data-selected={range && day.index >= Math.min(range.first, range.last) && day.index <= Math.max(range.first, range.last)}
              data-off={day.off} data-first={day.date.endsWith("-01")} title={date(day.start)}>
              <span>{day.date.endsWith("-01") ? displayDate(day.start, locale, { month: "short" }) : weekday(day.start)}</span><b>{displayNumber(Number(day.date.slice(-2)))}</b>
              {create && <button type="button" className="pt-add-date" data-date={day.date}
                title={t("projects.plan.pickDay", { date: date(day.start) })}
                onClick={event => { if (!event.detail) create(day.date, day.date); }}
                onPointerDown={event => {
                  if (!event.isPrimary || event.button !== 0) return;
                  event.currentTarget.setPointerCapture(event.pointerId);
                  picking.current = true;
                  setRange({ first: day.index, last: day.index });
                }}
                onPointerMove={event => {
                  if (event.pointerType === "touch" || !picking.current || !event.currentTarget.hasPointerCapture(event.pointerId)) return;
                  pointerX.current = event.clientX;
                  const box = event.currentTarget.parentElement!.parentElement!.getBoundingClientRect();
                  const last = Math.max(0, Math.min(length - 1, Math.floor(length * (event.clientX - box.left) / box.width)));
                  if (last !== range?.last) setRange({ first: day.index, last });
                }}
                onPointerUp={event => {
                  if (!event.currentTarget.hasPointerCapture(event.pointerId)) return;
                  picking.current = false;
                  const index = day.index;
                  const last = range?.last ?? index;
                  setRange(undefined);
                  create(axis.dateAt(Math.min(index, last)), axis.dateAt(Math.max(index, last)));
                }}
                onLostPointerCapture={() => { picking.current = false; setRange(undefined); }}/>}

            </div>)}
          </div>
        </div>
        {track && <div className="pt-agenda">
          <div className="pt-name"><CalendarDays size={16}/>{t("projects.plan.track")}</div>
          <div className="pt-track">{columns.map(day => {
            const index = day.index;
            const entries = agenda.buckets.get(index);
            const Icon = entries?.some(hasRoom) ? Video : CalendarDays;
            const label = entries && (entries.length > 1 ? t("projects.plan.scheduleDate", { date: date(day.start), count: entries.length }) : entries[0].title);
            return <div key={day.date} style={cell(index)} data-off={day.off} data-week={day.border}>
              {entries && <button type="button" title={label} aria-label={label} data-group={entries.length > 1} data-zoom={zoom}
                onClick={() => entries.length > 1 ? setGroup(index) : adjust(entries[0])}>
                <Icon size={16}/>{entries.length > 1 ? <span>{entries.length}</span> : zoom >= 2 && <bdi>{entries[0].title}</bdi>}
              </button>}
            </div>;
          })}</div>
        </div>}
        </div>
        <div className="pt-rows" style={{ height: Math.max(1, rows.length) * rowHeight }}>
          <div className="pt-track pt-grid" aria-hidden="true">
            {columns.map(day => <div key={day.date} style={cell(day.index)} data-week={day.border} data-today={day.today} data-off={day.off}/>)}
            {target && <i className="pt-deadline" style={{ left: (target.first + 0.5) * 100 / length + "%" }}/>}
          </div>
          {!!paths.length && <svg className="pt-links" style={{ top: visible.start * rowHeight, height: (visible.end - visible.start) * rowHeight }}
            viewBox={"0 " + (visible.start * rowHeight) + " " + (length * width) + " " + ((visible.end - visible.start) * rowHeight)}
            preserveAspectRatio="none" aria-hidden>
            {paths.map(({ i, j, conflict, start, end }) => {
              const x1 = start * width, x2 = end * width;
              const y1 = (i + 0.5) * rowHeight, y2 = (j + 0.5) * rowHeight;
              const turn = y1 + Math.sign(j - i) * rowHeight / 2;
              const path = x2 > x1 + 18 ? `H${x2 - 10} V${y2}` : `h9 V${turn} H${x2 - 10} V${y2}`;
              return <path key={i + "/" + j} data-conflict={conflict} d={`M${x1} ${y1} ${path} H${x2 - 2} m-5 -4 l5 4 -5 4`}/>;
            })}
          </svg>}
          {(goal.plan?.milestones ?? []).map(mark => {
            const day = axis.index(mark.date);
            if (day < 0 || day >= length) return null;
            return <div key={mark.id} className="pt-marker" data-done={mark.done} title={mark.title}
              style={{ left: "calc(var(--pt-name) + (100% - var(--pt-name)) * " + ((day + 0.5) / length) + ")" }}>
              {openMark ? <button type="button" onClick={() => openMark(mark)} aria-label={mark.title}><i/></button> : <i/>}</div>;
          })}
          {rows.slice(visible.start, visible.end).map(({ item, current, baseline, plan, span: position }, i) => {
            const state = stateOf(item);
            const format = item.allDay ? date : detailed;
            const title = item.title || t(`projects.panel.kind.${item.kind}`);
            const when = item.start === undefined ? t("projects.plan.unscheduled") : item.end ? t("projects.plan.inRange", {
              start: format(item.start!), end: format(item.end - Number(!!item.allDay)),
            }) : t("projects.plan.due", { date: format(item.start!) });
            const hint = state === "late" ? t(item.overdue ? "projects.summary.overdue" : "projects.plan.afterDue") + " · " + when : when;
            const editable = item.kind === "task" && item.editable && item.version && item.status === "open" && goal.state === "active" && goal.canEdit && !saving;
            const warning = item.kind === "task" && schedule.warnings.get(item.id);
            const detail = [item.assignee, hint].filter(Boolean).join(" · ");
            const hasAssignee = item.assigneeId || item.assignee;
            const Icon = item.status === "done" ? Check : item.kind === "task" ? ListChecks : CalendarDays;
            const dueOnly = !!current && !item.end && item.kind === "task";
            const edge = drag?.id === item.id ? undefined : timelineEdge(position, visible, width, dueOnly);
            return <div key={[item.kind, item.id, item.start].join("/")} className="pt-row" data-state={state} data-task={item.kind === "task" ? item.id : undefined} data-target={link?.to === item.id}
              style={{ top: (visible.start + i) * rowHeight, height: rowHeight }}>
              <div className="pt-name">
                {!hasAssignee && <Icon size={18}/>}
                <div className="pt-caption">
                  <button type="button" className="pt-title" onClick={() => adjust(item)}
                    title={[title, plan ? t("projects.plan.compareTip", { current: hint, plan: plan.start + " – " + plan.end }) : detail, warning].filter(Boolean).join(" · ")}><bdi>{title}</bdi></button>
                  <div className="pt-byline">
                    {hasAssignee && <PersonChip id={item.assigneeId} name={item.assignee} size={20}/>}
                    <small data-warning={schedule.conflicts.has(item.id)}>{warning
                      ? t(schedule.conflicts.has(item.id) ? "projects.plan.overlap" : "projects.plan.blocked")
                      : item.end ? t("projects.plan.inRange", { start: date(item.start!), end: date(item.end - 1) })
                      : item.start === undefined ? when : date(item.start)}</small>
                  </div>
                </div>
              </div>
              {edge && <button type="button" className="pt-locate" data-side={edge}
                title={t("projects.plan.locate", { title })} aria-label={t("projects.plan.locate", { title })}
                onClick={event => {
                  event.stopPropagation();
                  if (!event.detail) view.current?.focus({ preventScroll: true });
                  locate((position.first + position.last) / 2);
                }}>
                <ArrowLeft size={18}/>
              </button>}
              <div className="pt-line" data-compare={compare && !!baseline}>
                {track && Array.from(agenda.pins.get(item.id) ?? [], ([day, event]) =>
                  <button className="pt-meeting-pin" type="button" key={day} title={event.title} aria-label={event.title}
                    style={{ left: (day + 0.5) * 100 / length + "%" }}
                    onClick={() => adjust(event)}><Video size={14}/></button>)}
                {[current, baseline].map((span, layer) => {
                  if (!span) return null;
                  const planned = layer === 1;
                  const milestone = !planned && dueOnly;
                  const active = drag?.id === item.id && drag.baseline === planned ? drag : undefined;
                  const first = span.first + (active && active.part !== "end" ? active.days : 0);
                  const last = span.last + (active && active.part !== "start" ? active.days : 0);
                  return <Fragment key={layer}>
                    <button type="button" tabIndex={-1} aria-label={title} className={planned ? "pt-baseline" : milestone ? "pt-point" : "pt-bar"}
                      data-edit={!!editable} data-drag={!!active}
                      title={planned && plan ? t("projects.plan.baseline") + " · " + plan.start + " – " + plan.end : editable ? t("projects.plan.move") : title}
                      onClick={event => {
                        if (!event.detail || !skipBarClick.current) adjust(item);
                      }}
                      onPointerDown={event => {
                        if (!event.isPrimary || event.button !== 0) return;
                        skipBarClick.current = false;
                        // A swipe browses the timeline. Touch users can edit exact dates in the task dialog.
                        if (!editable || event.pointerType === "touch") return;
                        const el = event.currentTarget;
                        el.setPointerCapture(event.pointerId);
                        const part = (event.target as HTMLElement).dataset.part as DragPart | undefined;
                        skipBarClick.current = !!part;
                        setDrag({ baseline: planned, id: item.id, pointer: event.pointerId, part: part ?? "move", days: 0,
                          x: event.clientX + view.current!.scrollLeft, y: event.clientY, scale: el.parentElement!.getBoundingClientRect().width / length });
                      }}
                      onPointerMove={event => {
                        if (!active || active.pointer !== event.pointerId) return;
                        pointerX.current = event.clientX;
                        const delta = event.clientX + view.current!.scrollLeft - active.x;
                        if (Math.hypot(delta, event.clientY - active.y) >= 5) skipBarClick.current = true;
                        const days = Math.round(delta / active.scale);
                        if (days !== active.days) setDrag({ ...active, days });
                      }}
                      onPointerUp={event => {
                        if (active?.pointer !== event.pointerId) return;
                        if (active.days) skipBarClick.current = true;
                        setDrag(undefined);
                        void drop(item, active);
                      }}
                      onLostPointerCapture={() => setDrag(undefined)}
                      onPointerCancel={() => setDrag(undefined)}
                      style={{
                      left: 100 * (first + Number(milestone) * 0.5) / length + "%",
                      width: milestone ? undefined : 100 * Math.max(0.5, last + 1 - first) / length + "%",
                      borderTopLeftRadius: span.continued ? 0 : undefined, borderBottomLeftRadius: span.continued ? 0 : undefined,
                      borderTopRightRadius: span.continues ? 0 : undefined, borderBottomRightRadius: span.continues ? 0 : undefined,
                    }}>
                      {!planned && !milestone && (last - first + 1) * width > 90 && title}
                      {!milestone && editable && <>
                        {!span.continued && <i data-part="start"/>}
                        {!span.continues && <i data-part="end"/>}
                      </>}
                    </button>
                    {active && !!active.days && <b className="pt-bubble" style={{ left: (100 * first / length) + "%" }}>
                      {active.days > 0 && "+"}{active.days} · {date(axis.startAt(first))}{!milestone && " – " + date(axis.startAt(last))}
                    </b>}
                    {!planned && editable && !span.continues && <i className="pt-connector" title={t("projects.plan.linkDrag")}
                      style={{ left: 100 * (last + 1) / length + "%" }}
                      onPointerDown={event => {
                        if (!event.isPrimary || event.button !== 0) return;
                        event.currentTarget.setPointerCapture(event.pointerId);
                        setLink({ from: item.id, x: event.clientX, y: event.clientY });
                      }}
                      onPointerMove={event => {
                        if (!link || !event.currentTarget.hasPointerCapture(event.pointerId)) return;
                        const row = document.elementFromPoint(event.clientX, event.clientY)?.closest<HTMLElement>(".pt-row");
                        const to = row?.dataset.task;
                        setLink({ from: item.id, to: to !== item.id ? to : undefined, x: event.clientX, y: event.clientY });
                      }}
                      onPointerUp={() => {
                        if (link?.to) void connectTasks(item.id, link.to);
                        setLink(undefined);
                      }}
                      onLostPointerCapture={() => setLink(undefined)}/>}
                  </Fragment>;
                })}
              </div>
            </div>;
          })}
        </div>
      </div>
    </div>
    {link && <span className="pt-link-hint" style={{ left: link.x, top: link.y }}>{t("projects.plan.linkDrag")}</span>}
    {group !== undefined && <Dialog className="psect-dialog pt-composer" title={date(axis.startAt(group))} onClose={() => setGroup(undefined)}>
      <div className="pt-related">{agenda.buckets.get(group)?.map(item => <button type="button" key={item.id + "/" + item.start}
        onClick={() => { setGroup(undefined); adjust(item); }}>
        {hasRoom(item) ? <Video size={18}/> : <CalendarDays size={18}/>}<bdi>{item.title}</bdi>{!item.allDay && detailed(item.start!)}
      </button>)}</div>
    </Dialog>}
    {!rows.length && !agenda.buckets.size && <p className="pt-empty">{t("projects.plan.inMonth")}</p>}
    <div className="pt-key">
      <span data-state="planned">{t("projects.plan.scheduled")}</span><span data-state="done">{t("projects.summary.done")}</span>
      <span data-state="late">{t("projects.summary.overdue")}</span><span data-state="event">{t("projects.panel.kind.event")}</span>
      {compare && <span className="pt-base-key">{t(goal.plan?.baselines?.length ? "projects.plan.baseline" : "projects.plan.noPlan")}</span>}
      <span className="pt-diamond">{t("projects.plan.landmark")}</span>
      {target && <b>{t("projects.panel.deadline", { date: date(deadline!) })}</b>}
    </div>
  </>;
}

function ScheduleList({ items, edit, open, filtered }: {
  open(item: ProjectItem): void;
  items: ProjectItem[]; edit?: (item: ProjectItem) => void; filtered: boolean;
}) {
  const t = useT(), locale = useLocale();
  const [page, setPage] = useState(0);
  const size = 50;
  const pages = Math.ceil(items.length / size);
  const current = Math.min(page, Math.max(0, pages - 1));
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
  return <div className="pt-list">
    <div className="pt-columns">
      <span>{t("projects.plan.item")}</span><span>{t("projects.team.owner")}</span>
      <span>{t("projects.plan.dates")}</span><span>{t("projects.filter.state")}</span>
    </div>
    {!items.length && <p className="pt-empty">{t(filtered ? "projects.plan.noResults" : "projects.panel.empty.progress")}</p>}
    {items.slice(current * size, (current + 1) * size).map(item => {
      const state = stateOf(item);
      const label = dates(item);
      const status = state === "done" ? "projects.panel.status.done" : state === "late" ? "projects.summary.overdue"
        : state === "event" ? "projects.panel.kind.event" : "projects.panel.status.open";
      return <div className="pt-entry" key={[item.kind, item.id, item.start].join("/")} data-state={state}>
        <a href={item.href} title={item.title} onClick={event => {
          if (!event.metaKey && !event.ctrlKey && !event.shiftKey) { event.preventDefault(); open(item); }
        }}>
          {state === "event" ? hasRoom(item) ? <Video size={18}/> : <CalendarDays size={18}/> : state === "done" ? <Check size={18}/> : <ListChecks size={18}/>}
          <bdi>{item.title}</bdi>
        </a>
        {item.assigneeId || item.assignee ? <PersonChip id={item.assigneeId} name={item.assignee}/> : <bdi>—</bdi>}
        {edit && item.kind === "task" && item.editable && item.status === "open" ?
          <button type="button" className="pt-edit-date" data-empty={item.start === undefined}
            title={t("projects.plan.adjust")} onClick={() => edit(item)}>{label}</button> : <span>{label}</span>}
        <span className="pt-state">{t(status)}</span>
      </div>;
    })}
    {pages > 1 && <div className="pt-pages">
      <button type="button" aria-label={t("projects.panel.previous")} disabled={!current} onClick={() => setPage(current - 1)}><ChevronLeft size={18}/></button>
      <span>{displayNumber(current + 1)} / {displayNumber(pages)}</span>
      <button type="button" aria-label={t("projects.panel.next")} disabled={current + 1 >= pages} onClick={() => setPage(current + 1)}><ChevronRight size={18}/></button>
    </div>}
  </div>;
}

export function ProjectSchedule({ rows, month, deadline, goal, reload, saved, create, composer, editGoal, actions, sources }: ScheduleProps & {
  composer?: ReactNode; editGoal?(): void;
  sources(open: (item: ProjectItem) => void): ReactNode;
  actions(commands: { newEvent?(): void; instant?(): void; milestone(): void }): ReactNode;
  rows: ProjectRow[]; month: ProjectMonthGrid; deadline?: number;
}) {
  const t = useT();
  const locale = useLocale();
  const [arrival] = useState(() => {
    const params = new URLSearchParams(location.hash.split("?")[1]);
    const date = params.get("on");
    if (!isPlainDate(date) || !goal.scheduleId || history.state?.projectProgress?.id === goal.id) return;
    const event = params.get("event");
    const occurrence = params.get("occurrence") ?? undefined;
    const linked = event && goal.bindings.some(b => b.resource.type === DISCUSSION_EVENT && b.resource.id === event);
    return { date, request: linked ? { kind: "open" as const, date, event, occurrence } : undefined };
  });
  const [view, setView] = useState<"list" | "gantt" | "calendar">(() => {
    if (arrival) return "calendar";
    // Returning from Calendar restores the last selected progress view.
    const previous = history.state?.projectProgress;
    return previous?.id === goal.id && (previous.tab === "calendar" || previous.tab === "gantt") ? previous.tab : "list";
  });
  useEffect(() => {
    history.replaceState({ ...history.state, projectProgress: { id: goal.id, tab: view } }, "");
  }, [goal.id, view]);
  const meeting = useProjectMeetings();
  const [mark, setMark] = useState<ProjectMilestone>();
  const [planning, setPlanning] = useState(false);
  const calendar = view === "calendar";
  const [adjusting, setAdjusting] = useState<ProjectItem>();
  const [focusRequest, setFocusRequest] = useState(0);
  const [track, setTrack] = useState(true);
  const [compare, setCompare] = useState(true);
  const [zoom, setZoom] = useState(0);
  const [filter, setFilter] = useState("");
  const [query, setQuery] = useState("");
  const [expanded, setExpanded] = useState(false);
  const host = useRef<HTMLElement>(null);
  useEffect(() => {
    const sync = () => setExpanded(document.fullscreenElement === host.current);
    document.addEventListener("fullscreenchange", sync);
    return () => document.removeEventListener("fullscreenchange", sync);
  }, []);
  const { unscheduled, tasks, completed, allTasks } = useMemo(() => {
    const tasks = rows.flatMap(({ item }) => item?.kind === "task" && item.status !== "dismissed" ? [item] : []);
    return {
      allTasks: tasks, unscheduled: tasks.filter(item => item.start === undefined),
      tasks: tasks.length, completed: tasks.filter(item => item.status === "done").length,
    };
  }, [rows]);
  const timeline = useTimelineData(goal, rows, month.today, view === "gantt");
  const { dated } = timeline;
  function fitProject() {
    const table = host.current?.querySelector<HTMLElement>(".pt-table");
    const header = table?.querySelector<HTMLElement>(".pt-name");
    if (!table || !header) return;
    const available = table.clientWidth - header.offsetWidth;
    const days = timeline.axis.last - timeline.axis.first + 3;
    setZoom(Math.max(0, columnWidths.filter(width => width * days <= available).length - 1));
    setFocusRequest(value => -Math.abs(value) - 1);
  }
  const items = useMemo(() => {
    const term = query.trim().toLocaleLowerCase();
    const all = view === "list" || view === "gantt" && compare ? [...unscheduled, ...dated] : dated;
    const matches = all.filter(item => item.status !== "dismissed" && (!term || item.title.toLocaleLowerCase().includes(term))
      && (!filter || (filter === "open" ? item.kind === "task" && item.status !== "done" : filter === item.kind)));
    // Keep the order within each group and leave the timeline in date order.
    if (view === "list") matches.sort((a, b) => Number(a.status === "done") - Number(b.status === "done"));
    return matches;
  }, [dated, unscheduled, query, filter, view, compare]);
  const heading = displayDate(calendarDays(displayTimeZone()).start(timeline.center || month.today), locale, { year: "numeric", month: "long" });
  const hasBaseline = !!goal.plan?.baselines?.length;
  const progress = t("projects.plan.completedCount", { done: completed, count: tasks });
  const canEdit = goal.canEdit && goal.state === "active";
  const surface = useScheduleSurface(goal, allTasks, calendar, arrival?.date ?? month.today, reload, setAdjusting, arrival?.request);
  const openMark = (existing?: ProjectMilestone) => setMark(existing ?? {
    id: newId(), date: view === "gantt" && timeline.center ? timeline.center : month.today, title: "", done: false, taskIds: [],
  });
  return <section ref={host} className="pt-schedule" aria-label={t("projects.panel.title.progress")}>
    <div className="pt-tools pt-primary">
      <div className="pt-switch" role="group" aria-label={t("projects.panel.title.progress")}>
        {(["list", "gantt", "calendar"] as const).map(mode => <button type="button" key={mode}
          aria-pressed={view === mode} onClick={() => setView(mode)}>
          {t(mode === "list" ? "projects.plan.list" : mode === "calendar" ? "projects.panel.kind.calendar" : "projects.panel.gantt")}
        </button>)}
      </div>
      <button type="button" className="pp-overview" aria-expanded={planning} onClick={() => setPlanning(!planning)}>
        <span>{t("projects.plan.overview")}</span>
        {!!tasks && <>
          <span className="pt-meter" aria-hidden><span style={{ width: 100 * completed / tasks + "%" }}/></span>
          <span className="pt-count">{progress}</span>
        </>}
        <ChevronDown size={16} aria-hidden/>
      </button>
      <div className="pt-controls">
        {!calendar && <><label className="pt-search"><Search size={16}/><input type="search" value={query} onChange={e => setQuery(e.target.value)}
          aria-label={t("projects.plan.search")} placeholder={t("projects.plan.search")}/></label>
        <SelectControl className="ow-ui-select" value={filter} aria-label={t("projects.plan.filter")} onChange={e => setFilter(e.target.value)}>
          <option value="">{t("projects.plan.all")}</option><option value="open">{t("projects.plan.focus")}</option>
          <option value="task">{t("projects.panel.kind.task")}</option><option value="event">{t("projects.panel.kind.event")}</option>
        </SelectControl></>}
        {actions({ newEvent: surface.create ? () => surface.create?.() : undefined, instant: meeting ? () => surface.start() : undefined, milestone: openMark })}
      </div>
    </div>
    {planning && <PlanControls goal={goal} edit={editGoal} reload={reload}/>}
    {mark && <PlanControls goal={goal} initial={mark} dismiss={() => setMark(undefined)} reload={reload}/>}
    {view === "gantt" && <div className="pt-tools pt-timeline">
      <div className="pt-controls">
        <button type="button" className="pt-today" disabled={timeline.axis.today < 0 || timeline.axis.today >= timeline.axis.length}
          onClick={() => setFocusRequest(value => Math.abs(value) + 1)}>{t("projects.month.today")}</button>
        <button type="button" title={t("projects.plan.fit")} aria-label={t("projects.plan.fit")}
          onClick={fitProject}><CenterFocus size={20}/></button>
        <strong aria-live="polite">{heading}</strong>
      </div>
      <div className="pt-controls">
        <button type="button" className="pt-compare" aria-pressed={track} onClick={() => setTrack(!track)}>
          <CalendarDays size={16}/>{t("projects.plan.track")}</button>
        {!!unscheduled.length && <button type="button" className="pt-undated" onClick={() => { setQuery(""); setFilter(""); setView("list"); }}>
          {t("projects.plan.unscheduled")} · {displayNumber(unscheduled.length)}</button>}
        {hasBaseline && <button type="button" className="pt-compare" aria-pressed={compare} onClick={() => setCompare(!compare)}>
          {compare && <Check size={16}/>}{t("projects.plan.compare")}</button>}
        <button type="button" title={t("projects.plan.zoomOut")} disabled={!zoom} onClick={() => setZoom(n => n - 1)}><ZoomOut size={18}/></button>
        <button type="button" title={t("projects.plan.zoomIn")} disabled={zoom === columnWidths.length - 1} onClick={() => setZoom(n => n + 1)}><ZoomIn size={18}/></button>
        {document.fullscreenEnabled && <button type="button" title={t(expanded ? "projects.plan.collapse" : "projects.plan.expand")}
          onClick={() => expanded ? void document.exitFullscreen() : void host.current?.requestFullscreen().catch(() => undefined)}>
          {expanded ? <Minimize size={18}/> : <Maximize size={18}/>}</button>}
      </div>
    </div>}
    {timeline.failed && <p className="pp-alert" role="status">{t("projects.summary.unavailable")}</p>}
    {view === "list" ? <ScheduleList key={JSON.stringify([query, filter])} items={items}
      open={surface.open} edit={canEdit ? setAdjusting : undefined} filtered={!!query || !!filter}/>
      : calendar ? (!surface.create && <ProjectMonth key={month.month} month={month} items={items} deadline={deadline} inspect={surface.open}/>)
      : <Gantt track={track} mark={canEdit ? openMark : undefined} compare={compare && hasBaseline} goal={goal} reload={reload} saved={saved} adjust={surface.open} create={create} focusRequest={focusRequest} searching={!!query.trim()} timeline={timeline} items={items} zoom={zoom} deadline={deadline}/>}
    {adjusting && <TaskTiming goal={goal} reload={reload} task={adjusting} close={() => setAdjusting(undefined)}
      editable={!!(canEdit && adjusting.editable && adjusting.status === "open")}
      start={meeting && canEdit ? () => { surface.start(adjusting); setAdjusting(undefined); } : undefined}
      schedule={meeting && canEdit && surface.create ? () => { surface.create?.(adjusting); setAdjusting(undefined); } : undefined}
      related={surface.related(adjusting, dated)}
      open={item => { setAdjusting(undefined); surface.open(item); }}/>}
    {surface.surface}
    {composer}
    {sources(surface.open)}
  </section>;
}

function TaskDiscussions({ items, open }: { items: ProjectItem[]; open(item: ProjectItem): void }) {
  const t = useT(), locale = useLocale();
  const [expanded, setExpanded] = useState(false);
  const date = displayDateFormatter(locale, { month: "short", day: "numeric", hour: "numeric", minute: "2-digit" });
  const row = (item: ProjectItem) =>
    <button key={[item.kind, item.id, item.start].join("/")} type="button" title={item.title} onClick={() => open(item)}>
      <Video size={16}/><bdi>{item.title}</bdi>
      <span>{item.kind === "meeting" ? t("projects.plan.roomReady") : date(item.start!)}</span>
    </button>;
  return <div className="pt-discussions">
    <div className="pt-related">{row(items[0])}</div>
    {items.length > 1 && <button type="button" className="pt-more-meetings" aria-expanded={expanded}
      onClick={() => setExpanded(!expanded)}>
      {expanded ? t("projects.plan.fewerMeetings") : t("projects.plan.moreMeetings", { count: displayNumber(items.length - 1) })}
      <ChevronDown size={16} aria-hidden/>
    </button>}
    {expanded && items.length > 1 && <div className="pt-related pt-other-meetings">{items.slice(1).map(row)}</div>}
  </div>;
}

function TaskTiming({ goal, reload, task, close, editable, start: call, schedule, related, open }: {
  editable: boolean; start?(): void; schedule?(): void; related: ProjectItem[]; open(item: ProjectItem): void;
  goal: ProjectRecord; reload(): void; task: ProjectItem; close(): void }) {
  const t = useT();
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
    if (!editable || busy || invalid || invalidExtras(extras)) return;
    setBusy(true);
    try {
      if (extras !== initial && !planSaved) {
        await saveExtras(snapshot, task.id, extras);
        setPlanSaved(true);
      }
      if (start !== originalStart || end !== originalEnd) {
        await callCapability(start ? "todos.item.schedule" : "todos.item.unschedule", {
          item: task.id, expectedVersion: task.version, ...(start && { start, end, timeZone: zone }),
        });
      }
      close();
      reload();
    } catch (reason) { setError(errorText(reason)); }
    finally { setBusy(false); }
  }
  return <Dialog className="psect-dialog pt-composer" title={t("projects.plan.timing")} onClose={() => { if (!busy) close(); }}>
    <form className="psect-stack" onSubmit={e => { e.preventDefault(); void save(); }}>
      <strong className="pt-task-name" dir="auto">{task.title}</strong>
      <div className="pt-choices pt-task-actions">
        {call && <button type="button" disabled={busy} onClick={call}><Video size={16}/>{t("projects.plan.instant")}</button>}
        {schedule && <button type="button" disabled={busy} onClick={schedule}><CalendarDays size={16}/>{t("projects.plan.scheduleMeeting")}</button>}
        <a href={graphLink(goal.id, "todos.item", task.id)}>{t("projects.plan.relations")}</a>
        <a href={task.href}>{t("projects.plan.taskOpen")}</a>
      </div>
      {!!related.length && <TaskDiscussions items={related} open={open}/>}
      {editable && <><TaskTimes times={times} zone={zone} disabled={busy}/>
      {invalid && <p className="pp-alert">{t("projects.plan.rangeError")}</p>}
      <fieldset className="pt-fields" disabled={busy || planSaved}>
        <TaskExtras id={task.id} goal={snapshot} value={extras} change={setExtras} first={start.slice(0, 10)} last={end.slice(0, 10)}/>
      </fieldset></>}
      <ChangeHistory<ScheduleChange> key={task.id} className="pt-history" label={t("projects.plan.history")}
        creator={creator && translateParts("projects.plan.author", {
          name: creator.kind === "person" ? <PersonChip key={creator.id} id={creator.id} name={creator.name} size={20}/>
            : <bdi key={creator.id}>{creator.name ?? creator.id}</bdi>,
        })}
        load={async signal => {
          const item = await callCapability<{ scheduleChanges?: ScheduleChange[] }>("todos.item.get", { item: task.id }, { signal });
          return item.scheduleChanges ?? [];
        }}
        describe={record => translateParts(record.fields.includes("created") ? "projects.plan.added"
          : record.fields.includes("done") ? "projects.plan.doneBy"
          : record.fields.includes("reopened") ? "projects.plan.reopenedBy"
          : record.fields.includes("planned") ? "projects.plan.scheduling" : "projects.plan.changed", {
            name: <PersonChip key={record.by} id={record.by} name={record.name} size={20}/>,
          })}
        details={record => <>
          {record.from && <small>{record.from.replace(/T(\d\d:\d\d)(:\d\d)?/g, " $1")}</small>}
          {record.to && <small>→ {record.to.replace(/T(\d\d:\d\d)(:\d\d)?/g, " $1")}</small>}
        </>}/>
      {error && <p role="alert" className="pp-alert">{error}</p>}
      <div className="dialog-actions pt-submit">
        <small>{zone}</small>
        <button type="button" disabled={busy} className="text-button" onClick={close}>{t("workspace.cancel")}</button>
        {editable && <button type="submit" className="psect-primary" disabled={busy || invalid || invalidExtras(extras)}>{t("projects.save")}</button>}
      </div>
    </form>
  </Dialog>;
}
