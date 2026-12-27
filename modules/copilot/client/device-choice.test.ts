import assert from "node:assert/strict";
import { test } from "node:test";
import type { DeviceAllowance, DeviceView } from "@open-workspace/copilot-contracts";
import { choose, chosen, obstacle, trouble } from "./device-choice.ts";

const models: DeviceView["models"] = [
  { id: "large", name: "Large", efforts: ["low", "medium", "high"], effort: "medium", speeds: [{ id: "fast", name: "Fast" }], preset: true },
  { id: "small", name: "Small", efforts: ["low", "medium"], effort: "low" },
  { id: "plain", name: "Plain" },
];
const allowed: DeviceAllowance = { agents: ["codex"], reach: "read", changes: false, outside: false, remote: true };
const device = { remote: true, online: true, models, choice: {} } as unknown as DeviceView;

test("a connected program answers with its own defaults until its person chooses", () => {
  assert.deepEqual(chosen(device), { model: models[0], effort: "medium", speed: undefined });
  // A program that did not say what it takes by itself is not said to take the first of its list.
  assert.deepEqual(chosen({ models: models.slice(1), choice: {} }), {});
  assert.deepEqual(chosen({ models: [], choice: { model: "large" } }), {});
  // What the program no longer offers is not sent on as if it did.
  assert.deepEqual(chosen({ models, choice: { model: "gone", effort: "extreme", speed: "gone" } }), { model: models[0], effort: "medium", speed: undefined });
});

test("a change keeps what the new model offers too, and leaves the program's defaults out", () => {
  assert.deepEqual(choose(device, { effort: "high" }), { effort: "high" });
  assert.deepEqual(choose({ models, choice: { effort: "high", speed: "fast" } }, { model: "small" }), { model: "small" });
  assert.deepEqual(choose({ models, choice: { model: "small", effort: "medium" } }, { model: "large" }), {});
  assert.deepEqual(choose({ models, choice: { model: "small" } }, { model: "plain" }), { model: "plain" });
  assert.deepEqual(choose(device, { speed: "fast" }), { speed: "fast" });
  assert.deepEqual(choose({ models, choice: { speed: "fast", effort: "low" } }, { speed: null }), { effort: "low" });
  assert.deepEqual(choose({ models: [], choice: {} }, { effort: "high" }), {});
});

test("the page says first what is furthest from working", () => {
  assert.equal(obstacle(device, allowed), undefined);
  assert.equal(obstacle({ ...device, online: false }, allowed), "offline");
  assert.equal(obstacle({ ...device, online: false, remote: false }, allowed), "person");
  assert.equal(obstacle({ ...device, remote: false }, { ...allowed, remote: false }), "organization");
  assert.equal(obstacle({ ...device, remote: false, problem: "signed_out" }, allowed), "signed_out");
  assert.equal(obstacle({ ...device, problem: "missing", refused: true }, allowed), "refused");
  assert.equal(obstacle(device, undefined), "refused");
  // On its own computer it works without being let start from elsewhere.
  assert.equal(trouble({ ...device, remote: false, online: false }, allowed), undefined);
});
