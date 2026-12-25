import assert from "node:assert/strict";
import { test } from "node:test";
import { computeRequestFacts, requestFact, type PendingChangeComputedFacts } from "./pending-changes.ts";

const money = (amount: number, currency: string) => `${currency}=${amount}`;

test("request lines keep the English that is signed and stored, and each one names its message (GLB-021)", () => {
  const people = Array.from({ length: 7 }, (_, index) => `p${index + 1}@example.com`);
  const facts = computeRequestFacts({
    capability: "mail.message.send", effect: "external", organizationDomains: ["example.com"],
    shown: { to: [...people, "vendor@outside.example"], text: "Pay USD 12500 and eur 1,234.50 today, or $40." },
  });
  assert.deepEqual(facts.summaryLines, [
    `Recipients: ${people.slice(0, 5).join(", ")} (+3 more)`,
    "Reaches outside organization (vendor@outside.example)",
    "Amounts: USD 12500, eur 1,234.50, $40",
    "Affects 8 people",
    "Cannot be undone once confirmed",
  ]);
  assert.deepEqual(facts.summaryLines.map(line => requestFact(facts, line, money)), [
    { key: "recipients", params: { names: people.slice(0, 5).join(", "), more: 3 } },
    { key: "externalNames", params: { names: "vendor@outside.example" } },
    // A symbol does not say which currency it is, so that amount stays as it was written.
    { key: "amounts", params: { amounts: "USD=12500, EUR=1234.5, $40" } },
    { key: "people", params: { count: 8 } },
    { key: "irreversible", params: {} },
  ]);
});

test("an amount that does not read as one number stays as written", () => {
  const facts = computeRequestFacts({ capability: "mail.message.send", shown: { text: "EUR 1,50 and JPY 1000" } });
  assert.deepEqual(requestFact(facts, facts.summaryLines[0], money)?.params, { amounts: "EUR 1,50, JPY=1000" });
});

test("only a line backed by the computed fields is matched", () => {
  const internal = computeRequestFacts({ capability: "calendar.event.create", effect: "write" });
  assert.deepEqual(internal.summaryLines, ["Action: calendar.event.create"]);
  assert.equal(requestFact(internal, internal.summaryLines[0], money), undefined);
  const custom: PendingChangeComputedFacts = {
    kind: "request", reachesExternal: true, amounts: ["USD 5"], summaryLines: ["Amounts: USD 500", "Affects mail relay"],
  };
  for (const line of custom.summaryLines) assert.equal(requestFact(custom, line, money), undefined, line);
  assert.equal(requestFact({ ...custom, kind: "document" }, "Amounts: USD 5", money), undefined);
});
