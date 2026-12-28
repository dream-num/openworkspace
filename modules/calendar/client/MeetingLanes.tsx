import { useSession } from "@open-workspace/client-core/account";
import type { AvailabilityCardProps } from "@open-workspace/client-core/apps";
import { useT } from "@open-workspace/client-core/i18n";
import { useFormatLocale } from "@open-workspace/client-core/localization";
import { PersonChip } from "@open-workspace/client-core/people/PersonCard";
import { IconButton } from "@open-workspace/client-core/ui/IconButton";
import { ChevronLeft, ChevronRight, Clock3 } from "@open-workspace/client-core/ui/icons";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { CALL_DEFAULTS } from "@open-workspace/core/call";
import type { TimeZoneId } from "@open-workspace/core/localization";
import { addDays, createTimeService, daysBetween, isPlainDate } from "@open-workspace/intl/time";
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import type { CSSProperties, PointerEvent } from "react";
import { calendarApi } from "./api";
import type { BusyAnswer } from "./api";
import {
  attendance,
  clock,
  dayMinutes,
  dragRange,
  eventSlot,
  minuteOf,
  openings,
  overlaps,
  personLanes,
  selection,
} from "./availability";
import type { Guest, Interval, Mode } from "./availability";
import type { EventSlot } from "./EventAvailability";
import { dateText, hourText, offsetLabel, wallClockText } from "./format";
import { snapMinutes } from "./layout";
import "./meeting-lanes.css";

const time = createTimeService();
const hour = 52;
const y = (minute: number) => (minute * hour) / 60;
const position = (start: number, end: number) => ({ top: y(start), height: y(end - start) });

/** One query per date window and guest list. Moving within a day never refetches a person's agenda. */
export function useAvailability(
  slot: EventSlot,
  zone: TimeZoneId,
  guests: readonly Guest[],
  enabled: boolean,
  excludeEventId?: string,
) {
  const user = useSession()?.principal?.user;
  const people = useMemo(() => {
    if (!enabled || !user) return [];
    const unique = new Map(guests.map((person) => [person.id, person]));
    unique.delete(user.id);
    return [{ id: user.id, name: user.name }, ...unique.values()];
  }, [guests, user?.id, user?.name, enabled]);
  const date = isPlainDate(slot.date) ? slot.date : time.today(zone);
  const days = isPlainDate(slot.endDate) ? daysBetween(date, slot.endDate) : 0;
  const tooLong = days > 30;
  const from = time.dayBounds(date, zone).start;
  const to = time.dayBounds(addDays(date, Math.min(30, Math.max(2, days))), zone).end;
  const query = useMemo(() => ({ from, to, timeZone: zone, excludeEventId }), [from, to, zone, excludeEventId]);
  const [result, setResult] = useState<{ query: typeof query; people: Guest[]; rows: BusyAnswer[]; failed: boolean }>();
  const [retry, setRetry] = useState(0);
  useEffect(() => {
    if (!people.length || tooLong) return;
    let live = true;
    async function load() {
      const ids = people
        .map((row) => row.id)
        .filter((id) => !id.startsWith("google-guest:") && !id.startsWith("group:"));
      const rows: BusyAnswer[] = [];
      let failed = false;
      for (let i = 0; live && i < ids.length; i += 50) {
        try {
          rows.push(...(await calendarApi.freeBusy({ ...query, people: ids.slice(i, i + 50) })));
        } catch {
          failed = true;
        }
      }
      if (live) setResult({ query, people, rows, failed });
    }
    void load();
    return () => {
      live = false;
    };
  }, [query, people, tooLong, retry]);
  const current = result?.query === query && result.people === people && !tooLong ? result : undefined;
  const lanes = useMemo(() => personLanes(people, current?.rows ?? [], date, zone), [people, current, date, zone]);
  return {
    slot,
    zone,
    date,
    lanes,
    range: selection(slot),
    loading: !current && !tooLong,
    failed: current?.failed,
    refresh: () => {
      setResult(undefined);
      setRetry((n) => n + 1);
    },
  };
}

type Availability = ReturnType<typeof useAvailability>;

/** Standalone contribution. Editors with separate summary and grid views share the same query across tabs. */
export default function AvailabilityCard({ slot, zone, guests, excludeEventId, select }: AvailabilityCardProps) {
  const data = useAvailability(slot, zone, guests, true, excludeEventId);
  return <MeetingLanes data={data} select={select} />;
}

export function AvailabilitySummary({
  data,
  range = data.range,
  jump,
}: {
  data: Availability;
  range?: Interval;
  jump?: (indices: number[]) => void;
}) {
  const t = useT();
  if (!range) return null;
  if (data.loading)
    return (
      <div className="ml-loading">
        <LoadingBar label={t("calendar.lanes.loading")} />
      </div>
    );
  const { conflicts, free, unknown } = attendance(data.lanes, range);
  const text = t("calendar.lanes.conflicts", { count: conflicts.length });
  return (
    <div className="ml-counts" aria-live="polite">
      {jump && conflicts.length > 0 ? (
        <button
          type="button"
          className="ml-conflict"
          title={t("calendar.lanes.locate")}
          onClick={() => jump(conflicts)}
        >
          {text}
        </button>
      ) : (
        <span className={conflicts.length ? "ml-conflict" : "ml-free"}>{text}</span>
      )}
      <span className="ml-free">{t("calendar.lanes.free", { count: free })}</span>
      {!!unknown && <span className="ml-muted">{t("calendar.lanes.unknown", { count: unknown })}</span>}
      {data.failed && (
        <button type="button" onClick={data.refresh}>
          {t("calendar.lanes.retry")}
        </button>
      )}
    </div>
  );
}

export function MeetingLanes({ data, select }: { data: Availability; select(slot: EventSlot): void }) {
  const t = useT(),
    locale = useFormatLocale();
  const { slot, date, zone, lanes } = data;
  const scroll = useRef<HTMLDivElement>(null);
  const grid = useRef<HTMLDivElement>(null);
  const drag = useRef<{ mode: Mode; anchor: number; initial: Interval; id: number }>(undefined);
  const [preview, setPreview] = useState<Interval>();
  const [edges, setEdges] = useState({ left: false, right: false });
  const [located, setLocated] = useState<number>();
  const initial = data.range && !slot.allDay ? data.range : { start: 540, end: 540 + CALL_DEFAULTS.scheduledMinutes };
  const range = preview ?? data.range;
  const now = time.toLocal(time.now(), zone);
  const earliest = date < now.slice(0, 10) ? dayMinutes : date === now.slice(0, 10) ? minuteOf(now.slice(11)) : 0;
  const choices = useMemo(
    () => (!slot.allDay && data.range ? openings(lanes, data.range, earliest) : []),
    [lanes, slot.allDay, data.range?.start, data.range?.end, earliest],
  );
  const label = (n: number) => wallClockText(clock(n), locale);
  const describe = ({ start, end }: Interval) => label(start) + " – " + label(end);
  useLayoutEffect(() => {
    const el = scroll.current!;
    function measure() {
      const x = Math.abs(el.scrollLeft);
      const left = x > 1,
        right = x < el.scrollWidth - el.clientWidth - 1;
      setEdges((prev) => (prev.left === left && prev.right === right ? prev : { left, right }));
    }
    const observer = new ResizeObserver(measure);
    observer.observe(el);
    el.addEventListener("scroll", measure);
    measure();
    return () => {
      observer.disconnect();
      el.removeEventListener("scroll", measure);
    };
  }, [lanes.length]);
  useLayoutEffect(() => {
    const el = scroll.current!;
    const start = y(initial.start);
    if (!el.scrollTop || start < el.scrollTop || start + hour > el.scrollTop + el.clientHeight - 64) {
      el.scrollTop = Math.max(0, start - Math.min(2 * hour, el.clientHeight / 3));
    }
  }, [initial.start, date]);
  const [laneSelection, setLaneSelection] = useState([lanes, initial.start, initial.end] as const);
  if (laneSelection[0] !== lanes || laneSelection[1] !== initial.start || laneSelection[2] !== initial.end) {
    setLaneSelection([lanes, initial.start, initial.end] as const);
    setLocated(undefined);
  }
  function scrollPeople(direction: number) {
    const el = scroll.current!,
      columns = grid.current!;
    const width = columns.clientWidth / lanes.length;
    const ruler = el.scrollWidth - columns.clientWidth;
    const page = Math.max(1, Math.floor((el.clientWidth - ruler) / width));
    const offset = Math.abs(el.scrollLeft) / width;
    const start = direction > 0 ? Math.floor(offset) : Math.ceil(offset);
    const sign = getComputedStyle(el).direction === "rtl" ? -1 : 1;
    el.scrollTo({ left: sign * (start + direction * page) * width, behavior: "smooth" });
  }
  function jump(indices: number[]) {
    const index = indices[(indices.indexOf(located ?? -1) + 1) % indices.length];
    setLocated(index);
    const el = scroll.current!;
    const cell = grid.current!.children[index] as HTMLElement;
    const delta =
      cell.getBoundingClientRect().left - el.getBoundingClientRect().left - (el.clientWidth - cell.offsetWidth) / 2;
    const block = cell.querySelector<HTMLElement>(".ml-block:has(i)");
    const top = block ? block.offsetTop + block.offsetHeight / 2 - el.scrollTop - (el.clientHeight - 64) / 2 : 0;
    el.scrollBy({ left: delta, top, behavior: "smooth" });
  }
  function moveDay(days: number) {
    select({
      ...slot,
      date: addDays(date, days),
      endDate: addDays(isPlainDate(slot.endDate) ? slot.endDate : date, days),
    });
  }
  function cursor(e: PointerEvent) {
    return snapMinutes(e.clientY - grid.current!.getBoundingClientRect().top, hour);
  }
  function startDrag(e: PointerEvent<HTMLDivElement>) {
    if (e.button !== 0 || !e.isPrimary) return;
    const mode = ((e.target as HTMLElement).closest<HTMLElement>("[data-drag]")?.dataset.drag ?? "draw") as Mode;
    if (e.pointerType === "touch" && mode === "draw") return;
    e.currentTarget.setPointerCapture(e.pointerId);
    const anchor = Math.min(dayMinutes - 15, cursor(e));
    drag.current = { mode, initial, anchor, id: e.pointerId };
    setPreview(mode === "draw" ? dragRange(mode, initial, anchor, anchor) : initial);
  }
  function update(e: PointerEvent<HTMLDivElement>, commit: boolean) {
    const active = drag.current;
    if (!active || active.id !== e.pointerId) return;
    const minute = cursor(e);
    const next =
      minute === active.anchor && active.mode !== "draw"
        ? active.initial
        : dragRange(active.mode, active.initial, active.anchor, minute);
    if (!commit) {
      if (next.start !== preview?.start || next.end !== preview?.end) setPreview(next);
      return;
    }
    drag.current = undefined;
    setPreview(undefined);
    select(eventSlot(date, next));
  }
  const conflicts = new Set(range && attendance(lanes, range).conflicts);
  const selected = slot.allDay ? preview : range;
  const showEnd = selected && selected.end <= dayMinutes;
  return (
    <section className="meeting-lanes" aria-label={t("calendar.findTime")}>
      <div className="ml-toolbar">
        <div className="ml-date">
          <IconButton icon={ChevronLeft} label={t("calendar.previous.day")} onClick={() => moveDay(-1)} />
          <strong>{dateText(date, locale, { month: "short", day: "numeric", weekday: "short" })}</strong>
          <IconButton icon={ChevronRight} label={t("calendar.next.day")} onClick={() => moveDay(1)} />
        </div>
        {selected && (
          <span className="ml-period">
            {describe(selected)}
            {selected.end >= dayMinutes && t("calendar.lanes.days", { count: Math.floor(selected.end / dayMinutes) })}
          </span>
        )}
        {(edges.left || edges.right) && (
          <div className="ml-arrows">
            {([-1, 1] as const).map((dir) => (
              <IconButton
                key={dir}
                icon={dir < 0 ? ChevronLeft : ChevronRight}
                disabled={dir < 0 ? !edges.left : !edges.right}
                label={t(dir < 0 ? "calendar.lanes.prior" : "calendar.lanes.more")}
                onClick={() => scrollPeople(dir)}
              />
            ))}
          </div>
        )}
      </div>
      <AvailabilitySummary data={data} range={range} jump={jump} />
      {/* oxlint-disable-next-line jsx-a11y/no-noninteractive-tabindex -- The time grid must be focusable to scroll busy intervals by keyboard. */}
      <section className="ml-scroll" ref={scroll} tabIndex={0} aria-label={t("calendar.timeGrid")}>
        <div className="ml-canvas" style={{ "--ml-count": lanes.length, "--ml-hour": hour + "px" } as CSSProperties}>
          <div className="ml-head">
            <div className="ml-zone">{offsetLabel(zone, new Date(time.dayBounds(date, zone).start))}</div>
            {lanes.map((person, index) => {
              const state =
                data.loading || !range
                  ? undefined
                  : !person.blocks
                    ? "unknown"
                    : conflicts.has(index)
                      ? "conflict"
                      : "free";
              return (
                <div className="ml-person" key={person.id} data-located={located === index}>
                  <PersonChip id={person.id} name={person.name} size={26} defer />
                  <small className={state && "ml-" + state}>
                    {index === 0 && t("calendar.lanes.me")}
                    {state &&
                      t(
                        {
                          free: "calendar.lanes.state.free",
                          conflict: "calendar.lanes.state.conflict",
                          unknown: "calendar.lanes.state.unknown",
                        }[state],
                      )}
                  </small>
                </div>
              );
            })}
          </div>
          <div className="ml-body">
            <div className="ml-ruler">
              {Array.from({ length: 23 }, (_, i) => (
                <span key={i} style={{ top: y((i + 1) * 60) }}>
                  {hourText(i + 1, locale)}
                </span>
              ))}
            </div>
            <div
              className="ml-grid"
              ref={grid}
              // oxlint-disable-next-line jsx-a11y/prefer-tag-over-role -- The keyboard-operated scheduling surface contains separate draggable time blocks.
              role="button"
              tabIndex={0}
              aria-label={t("calendar.lanes.move")}
              onKeyDown={(e) => {
                if (!["ArrowUp", "ArrowDown"].includes(e.key)) return;
                e.preventDefault();
                const delta = e.key === "ArrowUp" ? -15 : 15;
                const next = e.shiftKey
                  ? dragRange("end", initial, initial.end, initial.end + delta)
                  : dragRange("move", initial, 0, delta);
                select(eventSlot(date, next));
              }}
              onClick={(e) => {
                if (
                  e.nativeEvent instanceof PointerEvent &&
                  e.nativeEvent.pointerType === "touch" &&
                  !(e.target as HTMLElement).closest("[data-drag]")
                ) {
                  const start = Math.min(
                    dayMinutes - 15,
                    snapMinutes(e.clientY - e.currentTarget.getBoundingClientRect().top, hour),
                  );
                  select(eventSlot(date, { start, end: start + initial.end - initial.start }));
                }
              }}
              onPointerDown={startDrag}
              onPointerMove={(e) => update(e, false)}
              onPointerUp={(e) => update(e, true)}
              onLostPointerCapture={() => {
                drag.current = undefined;
                setPreview(undefined);
              }}
            >
              {lanes.map((person) => (
                <div className="ml-column" key={person.id} data-unknown={!data.loading && !person.blocks}>
                  {person.blocks?.map((block, i) => {
                    const start = Math.max(0, block.start),
                      end = Math.min(dayMinutes, block.end);
                    if (start >= end) return null;
                    const conflict = range && overlaps(block, range);
                    const top = conflict ? Math.max(start, range.start) : start;
                    const bottom = conflict ? Math.min(end, range.end) : end;
                    const segments = [
                      [start, top],
                      [top, bottom],
                      [bottom, end],
                    ];
                    const [a, b] = segments.sort(([x, y], [p, q]) => q - p - (y - x))[0];
                    return (
                      <div className="ml-block" key={i} style={position(start, end)} title={describe(block)}>
                        {conflict && <i style={position(top - start, bottom - start)} />}
                        {y(b - a) >= 16 && <span style={position(a - start, b - start)}>{describe(block)}</span>}
                      </div>
                    );
                  })}
                </div>
              ))}
              {selected && (
                <div
                  className="ml-band cal-selected-time"
                  data-drag="move"
                  style={position(selected.start, Math.min(selected.end, dayMinutes))}
                >
                  <div className="ml-handle" data-drag="start" />
                  {showEnd && <div className="ml-handle" data-drag="end" />}
                </div>
              )}
            </div>
          </div>
        </div>
      </section>
      {!!choices.length && (
        <div className="ml-suggestions">
          <Clock3 size={16} aria-hidden />
          {t("calendar.lanes.suggestions")}
          {choices.map((choice) => (
            <button key={choice.start} type="button" onClick={() => select(eventSlot(date, choice))}>
              {describe(choice)}
            </button>
          ))}
        </div>
      )}
    </section>
  );
}
