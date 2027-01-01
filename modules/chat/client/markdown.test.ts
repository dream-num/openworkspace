import assert from "node:assert/strict";
import { test } from "node:test";
import { inCodeFence } from "@open-workspace/chat-contracts/text";
import { formatMarkdown } from "./formatting.ts";
import cases from "./markdown-cases.json" with { type: "json" };
import cellCases from "./markdown-cell-cases.json" with { type: "json" };
import { continuesMarkdown, markdownSource } from "./markdown.ts";
import { readRich, writeRich } from "./rich-draft.ts";

test("CHAT-010: Markdown source survives a draft round trip, including code and table spacing", () => {
  for (const [source, markdown] of cases) {
    const text = String(source);
    assert.equal(markdownSource(text), markdown, text);
    if (!markdown) continue;
    const draft = { text, picked: [] };
    const visible = readRich(draft);
    assert.equal(visible.text, text);
    assert.deepEqual(writeRich(visible), draft);
  }
});

test("CHAT-010: Enter continues an unfinished table or code fence", () => {
  for (const text of ["| Name | Cost", "Name | Cost", "Name|Cost", "```"]) assert.ok(continuesMarkdown(text));
  assert.equal(continuesMarkdown("Send now"), false);
});

test("CHAT-011: a picked name in a code example stays literal through a nested fence", () => {
  assert.ok(inCodeFence("````ts\n```\n@Ada"));
  assert.ok(inCodeFence("~~~py\n```\n@Ada"));
  assert.equal(inCodeFence("~~~py\npass\n~~~~\n@Ada"), false);
});

test("CHAT-010: bold stays in the selected table cells and a second press removes it", () => {
  for (const [text, selection, expected] of cellCases) {
    const start = text.indexOf(selection);
    const draft = { text, picked: [] };
    const result = formatMarkdown(draft, start, start + selection.length, "*");
    assert.equal(result?.draft.text ?? text, expected, selection);
    if (result) assert.deepEqual(formatMarkdown(result.draft, result.start, result.end, "*")?.draft, draft);
  }
});

test("CHAT-010: formatting next to a table pipe toggles without padding", () => {
  const header = "|A|B|\n|---|---|\n|";
  const draft = { text: header + "QA|UI|", picked: [] };
  for (const mark of ["*", "_", "`", "~"] as const) {
    const signs = mark === "*" || mark === "~" ? mark.repeat(2) : mark;
    const result = formatMarkdown(draft, header.length, header.length + 5, mark);
    assert.ok(result);
    assert.equal(result.draft.text, header + signs + "QA" + signs + "|" + signs + "UI" + signs + "|");
    assert.deepEqual(formatMarkdown(result.draft, result.start, result.end, mark)?.draft, draft);
  }
});

test("CHAT-010: toolbar buttons wrap and unwrap Markdown source without turning bold into italic", () => {
  const draft = { text: "## Review\nReady", picked: [] };
  const start = draft.text.indexOf("Ready");
  const bold = formatMarkdown(draft, start, draft.text.length, "*");
  assert.ok(bold);
  assert.equal(bold.draft.text, "## Review\n**Ready**");
  assert.deepEqual(formatMarkdown(bold.draft, bold.start, bold.end, "*")?.draft, draft);
  const empty = formatMarkdown(draft, start, start, "~");
  assert.equal(empty?.draft.text, "## Review\n~~~~Ready");
  assert.equal(empty?.start, start + 2);
  assert.equal(formatMarkdown(draft, start, start, "U"), undefined);
});
