import assert from "node:assert/strict";
import { test } from "node:test";
import type { OwnProgramItem, OwnProgramMaterial } from "@open-workspace/server-core/own-programs";
import { materialOf } from "./programs.ts";

const item = (id: string, minute: number, text = "Text"): OwnProgramItem => ({
  id,
  by: "Lee",
  at: new Date(Date.UTC(2026, 11, 29, 12, minute)).toISOString(),
  text,
});

test("of too much a program is not given the oldest, and what the words point to stays longest (decision 0152)", () => {
  const material: OwnProgramMaterial = {
    place: "Launch team",
    pointed: [item("quoted", 5)],
    around: [item("old", 1, "x".repeat(400)), item("later", 6), item("last", 7)],
    more: { tool: "chat_message_list", input: { conversation: "room", before: 9 } },
  };
  const all = materialOf(material);
  assert.deepEqual(JSON.parse(all.text), material);
  assert.deepEqual(all.items, ["old", "quoted", "later", "last"]);

  const less = materialOf(material, 500);
  assert.deepEqual(less.items, ["quoted", "later", "last"]);
  assert.ok(less.text.length <= 500);
  // It stays whole JSON, whatever had to go.
  assert.deepEqual(JSON.parse(less.text), { ...material, around: material.around.slice(1) });
  assert.deepEqual(materialOf(material, 260).items, ["quoted"]);
  const none = materialOf(material, 1);
  assert.deepEqual(none.items, []);
  assert.deepEqual((JSON.parse(none.text) as OwnProgramMaterial).more, material.more);
});
