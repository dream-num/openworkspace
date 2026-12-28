import { automationDstPolicy } from "@open-workspace/core/localization";
import { addDays, atTime, createTimeService, dateOf, weekDayOf } from "@open-workspace/intl/time";
import type { ITimeService } from "@open-workspace/intl/time";

// Mirror the scheduler's local weekday and DST policy. Recompute when
// the owner edits the time instead of displaying a stale proposal date.
export function nextWeeklyRun(weekday: number, hour: string, zone: string, time: ITimeService = createTimeService()) {
  if (weekday < 0 || weekday > 6 || !/^(?:[01]\d|2[0-3]):[0-5]\d$/.test(hour) || !time.isZone(zone)) return;
  const now = time.now();
  const today = dateOf(time.toLocal(now, zone));
  const first = addDays(today, (weekday - weekDayOf(today) + 7) % 7);
  // Today may have passed and next week's local time may be skipped.
  for (const days of [0, 7, 14]) {
    const local = atTime(addDays(first, days), hour + ":00");
    const next = time.toInstant(local, zone, automationDstPolicy).instant;
    if (next && next > now) return next;
  }
}
