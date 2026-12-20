import assert from "node:assert/strict";
import { test } from "node:test";
import { projectAlertKinds } from "@open-workspace/copilot-contracts";
import { argumentsOf, compareCatalogs } from "@open-workspace/intl/messages";
import english from "./messages.ts";
import chinese from "./messages.zh-CN.ts";

test("every project alert has a short reminder label in both languages (WA2, GLB-021)", () => {
  for (const kind of [...projectAlertKinds, "meeting", "recap", "pending", "slot"] as const) {
    const id = `copilot.reminder.status.${kind}` as const;
    assert.ok(english[id], id);
    assert.ok(chinese[id], id);
  }
});

test("Copilot's Chinese catalog has every message, with its English source's arguments (GLB-021)", async () => {
  const own = Object.fromEntries(Object.entries(chinese).filter(([id]) => id in english));
  assert.deepEqual(await compareCatalogs(english, own), []);
  // The others translate texts whose English is kept in code: the app's name and what it does, its Admin pages' names, and the skill's kind of file.
  for (const [id, text] of Object.entries(chinese).filter(([id]) => !(id in english))) {
    assert.match(id, /^copilot\.(app|admin|kind)\./);
    assert.equal((await argumentsOf(text)).size, 0, id);
  }
});
