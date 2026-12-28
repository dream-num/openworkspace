import type { PlainDate, TimeZoneId } from "@open-workspace/core/localization";
import {
  addDays,
  createTimeService,
  daysBetween,
  isPlainDate,
  isPlainTime,
  localMilliseconds,
} from "@open-workspace/intl/time";
import type { BusyAnswer } from "./api";
import type { EventSlot } from "./EventAvailability";
import { busyWallTimes } from "./layout.ts";

const time = createTimeService();
export function nextAppointment(date: string, zone: string) {
  const now = time.toLocal(time.now(), zone);
  const today = now.slice(0, 10);
  if (date > today) return { date, minutes: 540 };
  const minutes = Number(now.slice(11, 13)) * 60 + (Number(now.slice(14, 16)) < 30 ? 30 : 60);
  return minutes >= 1440 ? { date: addDays(today, 1), minutes: 540 } : { date: today, minutes };
}

export const dayMinutes = 1440;
export const minuteOf = (value: string) => Number(value.slice(0, 2)) * 60 + Number(value.slice(3, 5));
export const clock = (minutes: number) =>
  String(Math.floor(minutes / 60) % 24).padStart(2, "0") + ":" + String(minutes % 60).padStart(2, "0");
export interface Interval {
  start: number;
  end: number;
}
export interface Guest {
  id: string;
  name?: string;
}
export interface Lane extends Guest {
  blocks?: Interval[];
}
export type Mode = "start" | "end" | "move" | "draw";

export function selection(slot: EventSlot): Interval | undefined {
  if (!isPlainDate(slot.date) || !isPlainDate(slot.endDate)) return;
  const days = daysBetween(slot.date, slot.endDate);
  if (slot.allDay) return { start: 0, end: (days + 1) * dayMinutes };
  if (!isPlainTime(slot.startTime) || !isPlainTime(slot.endTime)) return;
  const start = minuteOf(slot.startTime);
  const end = days * dayMinutes + minuteOf(slot.endTime);
  if (end > start) return { start, end };
}

export function eventSlot(date: PlainDate, range: Interval): EventSlot {
  return {
    date,
    endDate: addDays(date, Math.floor(range.end / dayMinutes)),
    allDay: false,
    startTime: clock(range.start),
    endTime: clock(range.end),
  };
}

export function dragRange(mode: Mode, initial: Interval, anchor: number, cursor: number): Interval {
  if (mode === "start")
    return { start: Math.max(0, Math.min(cursor, initial.end - 15, dayMinutes - 15)), end: initial.end };
  if (mode === "end") return { start: initial.start, end: Math.max(initial.start + 15, cursor) };
  const duration = initial.end - initial.start;
  if (mode === "move") {
    const start = Math.max(0, Math.min(initial.start + cursor - anchor, dayMinutes - 15));
    return { start, end: start + duration };
  }
  if (anchor === cursor) return { start: anchor, end: anchor + duration };
  return { start: Math.min(anchor, cursor), end: Math.max(anchor, cursor) };
}

/** Times on a single civil axis, including any continuation after midnight. */
export function personLanes(people: Guest[], answers: BusyAnswer[], date: PlainDate, zone: TimeZoneId): Lane[] {
  const midnight = localMilliseconds(date + "T00:00");
  const byId = new Map(answers.map((row) => [row.person, row]));
  return people.map((person) => {
    const row = byId.get(person.id);
    const blocks = row?.busy?.flatMap((span) =>
      busyWallTimes(time, zone, span.start, span.end).map((block) => ({
        start: (block.start - midnight) / 60000,
        end: (block.end - midnight) / 60000,
      })),
    );
    return { ...person, blocks };
  });
}

export function overlaps(block: Interval, range: Interval) {
  return block.start < range.end && block.end > range.start;
}

export function attendance(lanes: Lane[], range: Interval) {
  const conflicts: number[] = [];
  let unknown = 0;
  lanes.forEach((lane, index) => {
    if (!lane.blocks) unknown++;
    else if (lane.blocks.some((block) => overlaps(block, range))) conflicts.push(index);
  });
  return { conflicts, unknown, free: lanes.length - conflicts.length - unknown };
}

/** Show a few distinct openings of the same length. With unknown calendars these are only candidates. */
export function openings(lanes: Lane[], range: Interval, earliest: number) {
  const duration = range.end - range.start;
  if (duration <= 0 || duration > 540 || !lanes.some((person) => person.blocks)) return [];
  const choices: Interval[] = [];
  for (let start = Math.max(540, Math.ceil(earliest / 15) * 15); start + duration <= 1080; start += 15) {
    const candidate = { start, end: start + duration };
    if (start !== range.start && !lanes.some((person) => person.blocks?.some((block) => overlaps(block, candidate))))
      choices.push(candidate);
  }
  choices.sort((a, b) => Math.abs(a.start - range.start) - Math.abs(b.start - range.start));
  const best: Interval[] = [];
  for (const choice of choices) {
    if (!best.some((other) => overlaps(other, choice))) best.push(choice);
    if (best.length === 3) break;
  }
  return best.sort((a, b) => a.start - b.start);
}
