import assert from "node:assert/strict";
import { test } from "node:test";
import { keyedWidth, withinLimits } from "./splitter-width.ts";

const limits = { least: 320, most: 800 };

test("a panel's width stays between its limits, in whole pixels", () => {
  assert.equal(withinLimits(100, limits), 320);
  assert.equal(withinLimits(900, limits), 800);
  assert.equal(withinLimits(512.4, limits), 512);
});

test("an arrow moves the edge the way it points, in both reading directions, and Home and End go to the limits", () => {
  assert.equal(keyedWidth("ArrowLeft", 512, limits, false), 528);
  assert.equal(keyedWidth("ArrowRight", 512, limits, false), 496);
  assert.equal(keyedWidth("ArrowLeft", 512, limits, true), 496);
  assert.equal(keyedWidth("ArrowRight", 512, limits, true), 528);
  assert.equal(keyedWidth("ArrowRight", 325, limits, false), 320);
  assert.equal(keyedWidth("ArrowLeft", 795, limits, false), 800);
  assert.equal(keyedWidth("Home", 512, limits, true), 320);
  assert.equal(keyedWidth("End", 512, limits, true), 800);
  assert.equal(keyedWidth("ArrowUp", 512, limits, false), undefined);
});
