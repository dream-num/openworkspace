import { strict as assert } from "node:assert";
import { test } from "node:test";
import { attendance, dragRange, eventSlot, openings, personLanes, selection } from "./availability.ts";
import type { Lane } from "./availability.ts";

test("busy counts cover offscreen people once each and keep unavailable calendars unknown", () => {
  const lanes: Lane[] = Array.from({ length: 105 }, (_, i) => ({ id: String(i), blocks: [] }));
  lanes[1].blocks = undefined;
  lanes[53].blocks = [
    { start: 600, end: 630 },
    { start: 645, end: 660 },
  ];
  lanes[90].blocks = [
    { start: 540, end: 600 },
    { start: 660, end: 720 },
  ];
  const range = { start: 600, end: 660 };
  assert.deepEqual(attendance(lanes, range), { conflicts: [53], unknown: 1, free: 103 });
  assert.deepEqual(openings(lanes, range, 540)[0], { start: 720, end: 780 });
});

test("movement and edge resizing preserve duration, snap direction and next-day busy times", () => {
  const first = { start: 120, end: 180 };
  assert.deepEqual(dragRange("start", first, 120, 195), { start: 165, end: 180 });
  assert.deepEqual(dragRange("end", first, 180, 90), { start: 120, end: 135 });
  assert.deepEqual(dragRange("draw", first, 300, 195), { start: 195, end: 300 });
  const late = dragRange("move", first, 120, 1410);
  const slot = eventSlot("2026-12-31", late);
  assert.equal(slot.endDate, "2027-01-01");
  assert.deepEqual(selection(slot), late);
  const lanes = personLanes(
    [{ id: "a" }],
    [{ calendar: "x", person: "a", busy: [{ start: "2026-12-31T16:15:00Z", end: "2026-12-31T17:15:00Z" }] }],
    slot.date,
    "Asia/Shanghai",
  );
  assert.deepEqual(attendance(lanes, late).conflicts, [0]);
});
