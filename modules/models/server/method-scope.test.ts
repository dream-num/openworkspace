import assert from "node:assert/strict";
import { test } from "node:test";
import { methodEffort, recurringCalls, scheduleKey } from "./method-scope.ts";

test("pagination does not imply a saving but reading separate verified documents does", () => {
  const repeated = ["items.list", "items.list"];
  assert.equal(methodEffort(repeated, 0).potentialReduction, 0);
  assert.deepEqual(methodEffort(repeated, 2), {
    distinctActions: 1,
    sources: 2,
    requestsPerUse: 1,
    potentialReduction: 0,
  });
  assert.equal(methodEffort(["office.doc.read"], 2).potentialReduction, 1);
  assert.equal(methodEffort(["office.doc.read", "office.doc.read"], 1).potentialReduction, 0);
  assert.equal(methodEffort([...repeated, "events.list", "files.list"], 0).potentialReduction, 2);
});

test("only the same ordered weekly operation in the same timezone suppresses a proposal", () => {
  const ids = ["tasks.list", "events.list"];
  const steps = ids.map((id, index) => ({ ["step" + index]: { call: id + ":1@default", with: {} } }));
  const definition = {
    document: { metadata: { schedule: { timeZone: "Europe/Paris" } } },
    schedule: { cron: "30 8 * * 7" },
    do: steps,
  };
  const existing = recurringCalls([{ definition }]);
  assert.ok(existing.has(scheduleKey(0, "Europe/Paris", ids)));
  assert.ok(!existing.has(scheduleKey(0, "UTC", ids)));
  assert.ok(!existing.has(scheduleKey(0, "Europe/Paris", ids.toReversed())));
  assert.ok(!existing.has(scheduleKey(1, "Europe/Paris", ids)));
  assert.equal(recurringCalls([{ definition: { ...definition, schedule: { cron: "0 8 * * *" } } }]).size, 0);
  assert.equal(
    recurringCalls([
      {
        definition: {
          ...definition,
          do: [...steps, { source: { call: "tasks.get:1@default", with: { id: "private" } } }],
        },
      },
    ]).size,
    0,
  );
});
