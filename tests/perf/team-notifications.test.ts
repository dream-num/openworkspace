import assert from "node:assert/strict";
import { test } from "node:test";
import { monthlyNotifications } from "./team-notifications.mts";

test("exposure includes resolved reviews, repeated reminders and unrelated deliveries to each person", () => {
  const initial = { user: "ada", app: "copilot", type: "copilot.learning.skill", category: "proposal", listed: true };
  const first = { ...initial, day: 1, id: "first" };
  const reminder = { ...initial, day: 32, id: "again" };
  const rows = [
    first,
    reminder,
    { ...reminder, id: "second", user: "bob" },
    { ...reminder, id: "review", type: "copilot.learning.assets" },
    { ...reminder, id: "other", app: "approvals", category: "request", type: "", listed: false },
  ];
  const count = monthlyNotifications({ rows, visible: 2, unmatched: 0 }, [first]);
  assert.equal(count.notices, 4);
  assert.equal(count.recipients, 2);
  assert.equal(count.recommendations, 2);
  assert.equal(count.reviews, 1);
  assert.equal(count.otherNotices, 1);
  assert.equal(count.listed, 3);
  assert.equal(count.byCategory["approvals/request"], 1);
  assert.equal(monthlyNotifications({ rows, visible: 0, unmatched: 0 }, rows).notices, 0);
  assert.throws(() => monthlyNotifications({ rows, visible: 3, unmatched: 1 }, []));
  assert.throws(() => monthlyNotifications({ rows: rows.slice(1), visible: 2, unmatched: 0 }, [first]));
});
