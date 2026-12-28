import assert from "node:assert/strict";
import { test } from "node:test";
import {
  monthLanes,
  onProjectDay,
  projectMonth,
  projectTimeline,
  timelineEdge,
  timelineWindow,
  scheduleSpan,
} from "./project-month.ts";

test("the month range follows local weeks, including a short day, exclusive ends and milestones", () => {
  const month = projectMonth("America/New_York", 1, 0, Date.parse("2026-03-31T12:00:00Z"));
  assert.equal(month.days[0].date, "2026-02-23");
  assert.equal(month.range.from, "2026-02-23T05:00:00.000Z");
  assert.equal(month.range.to, "2026-04-06T04:00:00.000Z");
  const day = month.days.find((cell) => cell.date === "2026-03-08")!;
  assert.equal(day.end - day.start, 23 * 3_600_000);
  assert.equal(onProjectDay({ start: day.start - 1, end: day.start }, day), false);
  assert.equal(onProjectDay({ start: day.start - 1, end: day.end + 1 }, day), true);
  assert.equal(onProjectDay({ start: day.start }, day), true);
  assert.equal(onProjectDay({ start: day.end }, day), false);
  assert.equal(onProjectDay({}, day), false);
  const index = month.days.indexOf(day);
  assert.deepEqual(scheduleSpan({ start: day.start, end: day.end }, month.days), {
    first: index,
    last: index,
    continued: false,
    continues: false,
  });
  assert.equal(scheduleSpan({ start: day.end }, month.days)?.first, index + 1);
  const first = month.days[0].start,
    last = month.days.at(-1)!.end;
  assert.deepEqual(scheduleSpan({ start: first - 500, end: last + 500 }, month.days), {
    first: 0,
    last: month.days.length - 1,
    continued: true,
    continues: true,
  });
  assert.equal(scheduleSpan({ start: first - 500, end: first }, month.days), undefined);
  assert.equal(scheduleSpan({ start: last }, month.days), undefined);
  assert.equal(scheduleSpan({}, month.days), undefined);
  assert.equal(projectMonth("Asia/Shanghai", 7, 1, Date.parse("2026-12-31T15:00:00Z")).month, "2027-01-01");
});

test("the month reserves continuous lanes and exposes hidden items on every affected day", () => {
  const { days } = projectMonth("Asia/Tokyo", 1, 0, Date.parse("2026-12-01T12:00:00Z"));
  const span = { start: days[4].start, end: days[8].end };
  const overlap = { start: days[5].start, end: days[6].end };
  const { dates, weeks } = monthLanes([overlap, span, { start: days[8].end }], days, 1);
  assert.deepEqual(weeks[0].bars, [{ item: span, first: 4, last: 6, lane: 0, continued: false, continues: true }]);
  assert.equal(weeks[1].bars[0].continued, true);
  assert.equal(weeks[1].bars[1].lane, 0);
  assert.equal(dates[5].hidden, 1);
  assert.deepEqual(dates[6].entries, [span, overlap]);
  assert.equal(dates[7].hidden, 0);
});

test("continuous schedule uses local inclusive bounds and a small moving window", () => {
  const start = Date.parse("2026-03-08T05:00:00Z");
  const end = Date.parse("2026-03-09T04:00:00Z");
  const axis = projectTimeline("America/New_York", "2026-01-01", [{ start, end }], ["2026-03-15", "2026-03-06"]);
  assert.equal(axis.first, 90);
  assert.equal(axis.last, axis.length - 91);
  assert.equal(axis.dateAt(90), "2026-03-06");
  assert.equal(axis.dateAt(axis.last), "2026-03-15");
  assert.equal(axis.span({ start, end })?.first, 92);
  assert.equal(axis.span({ start, end })?.last, 92);
  const long = projectTimeline("UTC", "2026-12-01", [], ["2010-03-01", "2070-05-01"]);
  const view = timelineWindow(60000, 1100, 26, long.length);
  assert.ok(view.to - view.from < 61 && view.from > 2000);
  assert.equal(projectTimeline("UTC", "2026-10-01", [], []).length, 181);
});

test("a lane arrow appears only after the last visible pixel of the bar or due date leaves the timeline", () => {
  const span = { first: 10, last: 12 };
  const direction = (left: number, width = 100) => timelineEdge(span, { left, width }, 36, false);
  assert.equal(direction(260), "right");
  assert.equal(direction(260.5), undefined);
  assert.equal(direction(363), undefined);
  assert.equal(direction(467.5), undefined);
  assert.equal(direction(468), "left");
  assert.equal(direction(0, 0), undefined);
  const due = { first: 10, last: 10 };
  const point = (left: number) => timelineEdge(due, { left, width: 100 }, 36, true);
  assert.equal(point(269), "right");
  assert.equal(point(272), undefined);
  assert.equal(point(384), undefined);
  assert.equal(point(387), "left");
});
