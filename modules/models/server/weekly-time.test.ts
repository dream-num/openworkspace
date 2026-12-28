import assert from "node:assert/strict";
import { test } from "node:test";
import { proposalLocalTime } from "@open-workspace/core/learning";
import { weeklyTime } from "./weekly-time.ts";

const dates = ["2026-02-23", "2026-03-02", "2026-03-09", "2026-03-16"];
function infer(hours: string[], burst = false) {
  const evidence = hours.map((hour, i) => ({ createdAt: Date.parse(dates[i] + "T" + hour + ":00Z") }));
  if (burst) for (let i = 0; i < 25; i++) evidence.push({ createdAt: Date.parse("2026-03-02T20:30:00Z") });
  evidence.push({ createdAt: Date.parse("2026-03-10T18:00:00Z") });
  return weeklyTime(evidence.reverse(), new Set(dates), "America/New_York");
}
test("a local weekly slot survives DST, an outlier, other weekdays and a burst of retries", () => {
  assert.equal(infer(["12:30", "12:30", "11:30", "11:30"], true), "07:30");
  assert.equal(infer(["12:30", "16:30", "11:30", "11:35"]), "07:30");
  assert.equal(infer(["05:00", "05:00", "04:00", "04:00"]), "00:00");
});
test("short observations, alternating shifts and a new shift keep the editable default", () => {
  assert.equal(infer(["12:30", "12:30", "11:30"]), undefined);
  assert.equal(infer(["12:30", "16:30", "11:30", "15:30"]), undefined);
  assert.equal(infer(["12:30", "12:30", "11:30", "15:30"]), undefined);
  assert.equal(proposalLocalTime({}), "09:00");
  assert.equal(proposalLocalTime({ suggestedLocalTime: "27:15" }), "09:00");
  assert.equal(proposalLocalTime({ suggestedLocalTime: "13:45", selectedLocalTime: "00:05" }), "00:05");
});
