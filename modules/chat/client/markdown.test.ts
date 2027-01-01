import assert from "node:assert/strict";
import { test } from "node:test";
import { inCodeFence } from "@open-workspace/chat-contracts/text";
import { formatMarkdown } from "./formatting.ts";
import cases from "./markdown-cases.json" with { type: "json" };
import cellCases from "./markdown-cell-cases.json" with { type: "json" };
import {
  blockDeletion,
  blockExit,
  bounds,
  cellAt,
  cellInput,
  sheetTable,
  tableData,
  tableText,
  visualDraft,
} from "./markdown-edit.ts";
import { continuesMarkdown, markdownSource } from "./markdown.ts";
import { changeRich, readRich, writeRich } from "./rich-draft.ts";

test("CHAT-010: removing the first, middle, last or only block keeps neighbouring markup", () => {
  for (const block of ["| A | B |\n| --- | --- |\n| 1 | 2 |", "```ts\nconst n = 1;\n```"]) {
    for (const before of ["", "**👩‍💻 Ready**\n\n"]) {
      for (const after of ["", "\n\n_Keep_"]) {
        const text = before + block + after;
        const { root } = visualDraft({ text, picked: [] });
        const node = root.children.find((part) => part.type === "table" || part.type === "code")!;
        const { start, end } = blockDeletion(text, bounds(node));
        const remaining = text.slice(0, start) + text.slice(end);
        assert.equal(remaining, [before.trim(), after.trim()].filter(Boolean).join("\n\n"));
      }
    }
  }
});

test("CHAT-010: deleting fenced code leaves the next paragraph outside the preceding table", () => {
  const table = "| A | B |\n| --- | --- |\n| 1 | 2 |";
  for (const gap of ["\n", "\n\n"]) {
    const text = table + "\n```ts\nx\n```" + gap + "Keep";
    const { root } = visualDraft({ text, picked: [] });
    const { start, end } = blockDeletion(text, bounds(root.children[1]));
    const remaining = text.slice(0, start) + text.slice(end);
    assert.equal(remaining, table + "\n\nKeep");
    const result = visualDraft({ text: remaining, picked: [] });
    assert.deepEqual(
      result.root.children.map((node) => node.type),
      ["table", "paragraph"],
    );
  }
});

test("CHAT-010: a removed block leaves no quote or list marker on a sibling", () => {
  for (const [container, expected] of [
    ["> ```ts\n> x\n> ```\n\nKeep", "Keep"],
    ["> | A | B |\n> | --- | --- |\n> | 1 | 2 |\n\nKeep", "Keep"],
    ["- ```ts\n  x\n  ```\n\nKeep", "Keep"],
    ["- ```ts\n  x\n  ```\n  Keep", "- Keep"],
  ]) {
    const { root } = visualDraft({ text: container, picked: [] });
    const parent = root.children[0];
    assert.ok(parent.type === "blockquote" || parent.type === "list");
    const child = parent.type === "list" ? parent.children[0].children[0] : parent.children[0];
    const { start, end } = blockDeletion(container, bounds(child));
    assert.equal(container.slice(0, start) + container.slice(end), expected);
  }
});

test("CHAT-010: surrounding paragraphs do not renumber identical draft tables", () => {
  const table = "| A | B |\n| --- | --- |\n| 1 | 2 |";
  for (const prefix of ["", "Before\n\n", "## Status\n\nBefore\n\n", ""]) {
    const text = `${prefix}${table}\n\nBetween\n\n${table}`;
    const { tables, tableOrder } = visualDraft({ text, picked: [] });
    assert.deepEqual(
      tables.map((node) => tableOrder.get(node)),
      [0, 1],
    );
  }
});

test("CHAT-010: punctuation bold preserves the exact cell selection and literal code", () => {
  const text = "| A | B |\n|---|---|\n| 用**C++**写**（测试）**程序 | `a**C++**b` |";
  const { plain, tables } = visualDraft({ text, picked: [] });
  assert.equal(plain.text, "A\tB\n用C++写（测试）程序\ta**C++**b");
  const cell = tables[0].children[1].children[0];
  const strong = cell.children.filter((node) => node.type === "strong");
  assert.deepEqual(
    strong.map((node) => text.slice(node.position!.start.offset, node.position!.end.offset)),
    ["**C++**", "**（测试）**"],
  );
  for (const source of [
    "a\\**C++**b",
    "`a**C++**b`",
    "```\na**C++**b\n```",
    "[x](https://example.org/a**C++**b)",
    "***OK!***",
  ]) {
    const { root } = visualDraft({ text: source, picked: [] });
    assert.ok(!JSON.stringify(root).includes("\u2060"));
  }
});

test("CHAT-010: literal markers and autolinks never consume adjacent bold or change destinations", () => {
  const url = "https://example.org/a**C++**b";
  for (const link of [url, "<" + url + ">"]) {
    for (const suffix of ["", " `**` use**C++**here"]) {
      const text = link + suffix;
      const { plain, root } = visualDraft({ text, picked: [] });
      assert.equal(plain.text, url + (suffix ? " ** useC++here" : ""));
      const paragraph = root.children[0];
      assert.ok(paragraph.type === "paragraph");
      const first = paragraph.children[0];
      assert.ok(first.type === "link");
      assert.equal(first.url, url);
    }
  }
  const text = "`**` use**C++**here [try**C#**now](" + url + ")";
  assert.equal(visualDraft({ text, picked: [] }).plain.text, "** useC++here tryC#now");
});

test("CHAT-010: vertical arrows leave only the outer lines and reuse nearby paragraphs", () => {
  for (const block of ["|A|B|\n|---|---|\n|C|D|", "```ts\nA\nD\n```"]) {
    for (const pad of ["", "\n\n", "Hello\n\n"]) {
      const text = pad + block + (pad ? "\n\n" + pad.trim() : "");
      const { root } = visualDraft({ text, picked: [] });
      const first = text.indexOf("A"),
        last = text.indexOf("D");
      assert.equal(blockExit(text, root, first, true), undefined);
      assert.equal(blockExit(text, root, last, false), undefined);
      const size = pad.trim().length;
      assert.deepEqual(blockExit(text, root, first, false), { at: size, insert: pad ? "" : "\n\n" });
      assert.deepEqual(blockExit(text, root, last, true), { at: text.length - size, insert: pad ? "" : "\n\n" });
    }
  }
});

test("CHAT-010: finish a partial separator or an open fence before typing below it", () => {
  for (const [text, insert] of [
    ["|A|B|\n|---|---|\n|C|D|\n", "\n"],
    ["```ts\nD", "\n```\n\n"],
    ["~~~~js\nD\n", "~~~~\n\n"],
  ]) {
    const { root } = visualDraft({ text, picked: [] });
    assert.deepEqual(blockExit(text, root, text.indexOf("D"), true), { at: text.length, insert });
    const result = visualDraft({ text: text + insert + "After", picked: [] });
    assert.equal(result.root.children[1].type, "paragraph");
  }
});

test("CHAT-151: a paste in one cell preserves its neighbors and Markdown marks", () => {
  const text = "|A|B|\n|---|---|\n|QA|UI|";
  const draft = { text, picked: [] };
  const [table] = visualDraft(draft).tables;
  const at = text.indexOf("QA") + 1;
  assert.equal(cellAt(text, table, at + 1, 1), text.indexOf("UI"));
  for (const bold of [false, true]) {
    const words = "a|b\nc";
    const part = cellInput(words, bold ? Array<string>(words.length).fill("*") : undefined);
    const sent = writeRich(changeRich(readRich(draft), at, at, part.text, part.styles));
    assert.ok(sent.text.includes(bold ? "Q**a\\|b c**A|UI|" : "Qa\\|b cA|UI|"));
    assert.equal(visualDraft(sent).plain.text, "A\tB\nQa|b cA\tUI");
  }
});

test("CHAT-010: visual drafts flatten headings and tables, keeping line breaks, code and mentions", () => {
  const text = "## Plan\n**Done**\n**Next**\n| A | B |\n| --- | --- |\n| @Ada |  |\n```ts\nlet n = 1;\n```";
  const { plain, tables } = visualDraft({ text, picked: [{ start: text.indexOf("@Ada"), length: 4 }] });
  assert.equal(plain.text, "Plan\nDone\nNext\nA\tB\n@Ada\t\nlet n = 1;");
  assert.equal(plain.picked[0].start, plain.text.indexOf("@Ada"));
  assert.equal(cellAt(text, tables[0], text.indexOf("@Ada"), 1), text.indexOf("  |") + 1);
  assert.deepEqual(tableData(text, tables[0]), [
    ["A", "B"],
    ["@Ada", ""],
  ]);
});

test("CHAT-151: sheet data and custom sizes preserve empty and escaped cells", () => {
  const text = sheetTable("A\tB\tC\r\n1\t\t**two**|three\r\n")!;
  const { plain, tables } = visualDraft({ text, picked: [] });
  assert.equal(plain.text, "A\tB\tC\n1\t\t**two**|three");
  const data = tableData(text, tables[0]);
  assert.equal(tableText(1, 3, data), undefined);
  assert.equal(tableText(3, 2, data), undefined);
  assert.equal(tableText(0, 4), undefined);
  assert.equal(tableText(2.5, 4), undefined);
  assert.equal(tableText(1e9, 1e9), undefined);
  assert.equal(tableText(2, 3, data), text);
  assert.equal(visualDraft({ text: tableText(3, 4)!, picked: [] }).plain.text, "\t\t\t\n\t\t\t\n\t\t\t");
});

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
