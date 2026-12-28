import assert from "node:assert/strict";
import { test } from "node:test";
import {
  changeMessageStyle,
  messageStyleFits,
  messageStylePreset,
  messageStylePresetIds,
  messageStylePresets,
  messageStyleText,
  parseMessageStyle,
} from "./message-style.ts";

test("a preset is kept by its name and any other style by its choices", () => {
  for (const id of messageStylePresetIds) {
    assert.equal(messageStylePreset(messageStylePresets[id]), id);
    assert.equal(messageStyleText({ ...messageStylePresets[id] }), id);
    assert.deepEqual(parseMessageStyle(id), messageStylePresets[id]);
    assert.ok(messageStyleFits(messageStylePresets[id]));
  }
  const mixed = changeMessageStyle(messageStylePresets.google, { own: "neutral" });
  assert.equal(messageStylePreset(mixed), "custom");
  assert.deepEqual(parseMessageStyle(messageStyleText(mixed)), mixed);
  assert.equal(messageStylePreset(changeMessageStyle(mixed, { own: "accent" })), "google");
});

test("the menu beside the bubble and own messages at the end give way to each other", () => {
  assert.deepEqual(changeMessageStyle(messageStylePresets.lark, { side: "end" }), {
    ...messageStylePresets.lark,
    side: "end",
    menu: "above",
  });
  assert.deepEqual(changeMessageStyle(messageStylePresets.google, { menu: "beside" }), {
    ...messageStylePresets.google,
    side: "start",
    menu: "beside",
  });
});

test("a text that is no whole style is none", () => {
  const whole = { ...messageStylePresets.google, own: "none" };
  assert.deepEqual(parseMessageStyle(JSON.stringify(whole)), whole);
  for (const text of [
    "",
    "teams",
    "toString",
    "[]",
    "null",
    JSON.stringify({ own: "none" }),
    JSON.stringify({ ...whole, own: "#ff0000" }),
    JSON.stringify({ ...whole, corner: "round" }),
    JSON.stringify({ ...whole, menu: "beside" }),
    3,
    undefined,
  ]) {
    assert.equal(parseMessageStyle(text), undefined, String(text));
  }
});
