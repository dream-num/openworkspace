import assert from "node:assert/strict";
import { test } from "node:test";
import { createTimeService, fixedClock, instant } from "@open-workspace/intl/time";
import { nextWeeklyRun } from "./weekly-preview.ts";

test("a weekly preview follows the schedule time zone, skips missing hours and respects the earlier repeated hour", () => {
  const clock = fixedClock(instant(Date.parse("2026-03-07T19:00Z")));
  const time = createTimeService({ clock });
  const next = (hour: string) => nextWeeklyRun(0, hour, "America/New_York", time);
  assert.equal(next("02:30"), instant(Date.parse("2026-03-15T06:30Z")));
  assert.equal(next("03:00"), instant(Date.parse("2026-03-08T07:00Z")));
  assert.equal(next(""), undefined);
  assert.equal(nextWeeklyRun(1, "08:00", "Unlisted/Zone", time), undefined);
  assert.equal(nextWeeklyRun(0, "00:00", "Asia/Shanghai", time), instant(Date.parse("2026-03-14T16:00Z")));
  const fall = createTimeService({ clock: fixedClock(instant(Date.parse("2026-11-01T05:35Z"))) });
  assert.equal(nextWeeklyRun(0, "01:30", "America/New_York", fall), instant(Date.parse("2026-11-08T06:30Z")));
});
