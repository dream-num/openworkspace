import assert from "node:assert/strict";
import { test } from "node:test";
import { actionMessages, parseActions } from "./project-actions.ts";

test("only readable cited suggestions survive and model-generated links cannot replace sources", () => {
  const sources = [{ text: "Check totals next week", href: "#/mail/1" }];
  const messages = actionMessages(sources, "en");
  assert.equal(messages[1].content.includes("#/mail"), false);
  const rows = parseActions(
    JSON.stringify({
      actions: [
        { index: 0, title: "Check totals", href: "https://invalid.example/", quote: "different" },
        { index: 0, title: "CHECK TOTALS" },
        { index: -1, title: "Missing" },
        { index: 0.4, title: "Wrong" },
      ],
    }),
    sources,
  );
  assert.deepEqual(rows, [{ title: "Check totals", quote: sources[0].text, href: sources[0].href }]);
  assert.throws(() => parseActions("unstructured", sources));
});
test("separate requests with identical wording keep their own evidence", () => {
  const sources = ["first", "second"].map((id) => ({ href: "#/chat/" + id, text: "Please review" }));
  const actions = [0, 1, 1].map((index) => ({ index, title: "Review" }));
  assert.deepEqual(
    parseActions(JSON.stringify({ actions }), sources).map((item) => item.href),
    sources.map((source) => source.href),
  );
});
