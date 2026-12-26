import assert from "node:assert/strict";
import { test } from "node:test";
import { panelLimits } from "./panel-width.ts";

test("a panel is 320 to 800 pixels wide and leaves the conversation 360", () => {
  assert.deepEqual(panelLimits(1600), { least: 320, most: 800 });
  assert.deepEqual(panelLimits(1160), { least: 320, most: 800 });
  assert.deepEqual(panelLimits(1159.6), { least: 320, most: 799 });
  assert.deepEqual(panelLimits(900), { least: 320, most: 540 });
  assert.deepEqual(panelLimits(681), { least: 320, most: 321 });
});

test("there is nothing to choose where the two have no room to give", () => {
  assert.equal(panelLimits(680), undefined);
  assert.equal(panelLimits(500), undefined);
});
