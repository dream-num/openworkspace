import assert from "node:assert/strict";
import { test } from "node:test";
import { readChromeCommand } from "./editor-chrome.ts";

test("a command is taken with what belongs to it and nothing else", () => {
  assert.deepEqual(readChromeCommand({ do: "say", more: 1 }), { do: "say" });
  assert.deepEqual(readChromeCommand({ do: "list", ask: 3, in: "menu", id: "file" }), {
    do: "list",
    ask: 3,
    in: "menu",
    id: "file",
  });
  assert.deepEqual(readChromeCommand({ do: "choose", id: "tool.font", value: "Arial" }), {
    do: "choose",
    id: "tool.font",
    value: "Arial",
  });
  assert.deepEqual(readChromeCommand({ do: "step", id: "tool.size", value: 11.5 }), {
    do: "step",
    id: "tool.size",
    value: 11.5,
  });
  assert.deepEqual(readChromeCommand({ do: "table", in: "tool", id: "insert.table", rows: 3, columns: 20 }), {
    do: "table",
    in: "tool",
    id: "insert.table",
    rows: 3,
    columns: 20,
  });
  assert.deepEqual(readChromeCommand({ do: "panel", in: "menu", id: "insert.drawing", x: 120 }), {
    do: "panel",
    in: "menu",
    id: "insert.drawing",
    x: 120,
  });
  assert.deepEqual(readChromeCommand({ do: "rename", name: "Plan" }), { do: "rename", name: "Plan" });
});

test("what is no command is left alone", () => {
  for (const given of [
    undefined,
    null,
    "say",
    {},
    { do: "erase" },
    { do: "run" },
    { do: "run", id: 4 },
    { do: "list", ask: "1", in: "menu", id: "file" },
    { do: "list", ask: 1, in: "page", id: "file" },
    { do: "step", id: "tool.size", value: Number.NaN },
    { do: "step", id: "tool.size", value: "12" },
    { do: "table", in: "menu", id: "insert.table", rows: 0, columns: 2 },
    { do: "table", in: "menu", id: "insert.table", rows: 1.5, columns: 2 },
    { do: "panel", in: "menu", id: "insert.drawing", x: -1 },
    { do: "choose", id: "tool.font", value: "a".repeat(1001) },
  ])
    assert.equal(readChromeCommand(given), undefined, JSON.stringify(given));
});
