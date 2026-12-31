import assert from "node:assert/strict";
import { test } from "node:test";
import type { OwnProgramItem, OwnProgramMaterial } from "@open-workspace/server-core/own-programs";
import { materialOf } from "./programs.ts";
import { questionWithControl } from "./turns.ts";

const file = (id: string) => ({ id, name: id, kind: "doc", revision: 7 });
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

test("only files on the request and the messages that fit go to a program, each once", () => {
  const material: OwnProgramMaterial = {
    place: "Team",
    request: { attachments: [file("direct")] },
    pointed: [{ ...item("root", 1), attachments: [file("quoted")] }],
    around: [
      { ...item("old", 2, "a".repeat(2000)), attachments: [file("dropped")] },
      { ...item("recent", 3), attachments: [file("direct"), file("latest")] },
    ],
    more: { tool: "chat_message_list", input: {} },
  };
  const kept = materialOf(material, 1000);
  assert.deepEqual(kept.items, ["root", "recent"]);
  assert.deepEqual(kept.attachments, ["direct", "quoted", "latest"]);
  assert.doesNotMatch(kept.text, /dropped/);
});

test("only complete choices and forms can fill a private reply, with no action from the model", () => {
  const question = "How will you get there?";
  const ask = (source: string) => questionWithControl(question + "\n" + source);
  const choices = "```workspace-choices\nWalk\nCycle\n```";
  const form = '```workspace-view\n{"kind":"form","title":"Trip","fields":[{"label":"When","type":"date"}]}\n```';
  for (const control of [choices, form]) assert.deepEqual(ask(control), { text: question, control });
  assert.deepEqual(ask(choices + "\nI will wait."), { text: question + "\n\nI will wait.", control: choices });
  for (const broken of [choices.slice(0, -3), choices.replace("Walk", "Cycle"), form.replace("date", "password")])
    assert.deepEqual(ask(broken), { text: question });
  assert.equal(ask("```workspace-html\n<button>Send</button>\n```"), undefined);
  assert.equal(ask("```workspace-draft\nCycle\n```"), undefined);
});
