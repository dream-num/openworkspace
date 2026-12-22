import assert from "node:assert/strict";
import { test } from "node:test";
import { argumentsOf, compareCatalogs } from "@open-workspace/intl/messages";
import { categories } from "./activity.ts";
import english from "./messages.ts";
import chinese from "./messages.zh-CN.ts";

test("Workbench's Chinese catalog has every message, with its English source's arguments (GLB-021)", async () => {
  const own = Object.fromEntries(Object.entries(chinese).filter(([id]) => id in english));
  assert.deepEqual(await compareCatalogs(english, own), []);
  // The others translate texts whose English is kept in code: the app's name and what it does.
  for (const [id, text] of Object.entries(chinese).filter(([id]) => !(id in english))) {
    assert.match(id, /^workbench\.(app|kind|template|menu)\./);
    assert.equal((await argumentsOf(text)).size, 0, id);
  }
});

test("every Workbench metric has a label, explanation and destination in both languages", () => {
  for (const kind of categories) {
    const fields = ["stat", "tab", "noActivity", "counts", "open"];
    if (kind === "tasks" || kind === "chat" || kind === "calendar") fields.push("now");
    for (const field of fields) {
      const id = `workbench.${field}.${kind}`;
      assert.ok(id in english && id in chinese, id);
    }
  }
});
