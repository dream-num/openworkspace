import assert from "node:assert/strict";
import { readFileSync, writeFileSync } from "node:fs";
import { test } from "node:test";
import type { InlineMark } from "@open-workspace/chat-contracts/text";
import { changeRich, readRich, styleAt, styled, toggleMark, writeRich } from "./rich-draft.ts";
import type { RichDraft } from "./rich-draft.ts";
import { breakLine, formatLines, lineFormat } from "./rich-lines.ts";
import type { LineFormat } from "./rich-lines.ts";

/*
 * What is written and formatted in the composer, step by step: what the field shows and what is sent. The desktop
 * client has the same editor in Rust, and its own test (apps/desktop/apps/chat/src/looks/tests.rs) holds it to this
 * same file. After a change of the editor, or for a new case, this writes what the page makes of the steps into it:
 * `node --experimental-strip-types modules/chat/client/rich-cases.test.ts --write`. The client is changed with it.
 */
type Step = { start: number; end: number } & (
  | { mark: InlineMark }
  | { line: LineFormat }
  | { break: "hard" | "soft" }
  | { write: string }
);
interface Shown {
  /** What is sent. */
  sent: string;
  /** What the field shows, and where it looks otherwise than plain words. */
  text: string;
  looks: [start: number, end: number, style: string][];
  styled: boolean;
  chosen: [start: number, end: number];
  line: LineFormat | null;
}
interface Case {
  name: string;
  text: string;
  steps?: Step[];
  shown?: Shown[];
}

const file = new URL("./rich-cases.json", import.meta.url);
const cases = JSON.parse(readFileSync(file, "utf8")) as Case[];

function shown(draft: RichDraft, start: number, end: number): Shown {
  const looks: Shown["looks"] = [];
  for (const [at, style] of draft.styles.entries()) {
    const last = looks.at(-1);
    if (last && last[1] === at && last[2] === style) last[1]++;
    else if (style) looks.push([at, at + 1, style]);
  }
  return {
    sent: writeRich(draft).text,
    text: draft.text,
    looks,
    styled: styled(draft),
    chosen: [start, end],
    line: lineFormat(draft, start) ?? null,
  };
}

function read(one: Case): Shown[] {
  let draft = readRich({ text: one.text, picked: [] });
  const all = [shown(draft, draft.text.length, draft.text.length)];
  for (const step of one.steps ?? []) {
    let { start, end } = step;
    let next: RichDraft;
    if ("mark" in step) next = toggleMark(draft, start, end, step.mark);
    else if ("line" in step) ({ next, start, end } = formatLines(draft, start, end, step.line));
    else if ("break" in step) {
      const broken = breakLine(draft, start, end, step.break === "soft");
      next = broken.next;
      start = end = broken.caret;
    } else {
      next = changeRich(
        draft,
        start,
        end,
        step.write,
        Array<string>(step.write.length).fill(styleAt(draft, start, end)),
      );
      start = end = start + step.write.length;
    }
    draft = readRich(writeRich(next));
    all.push(shown(draft, start, end));
  }
  return all;
}

if (process.argv.includes("--write")) {
  // A case is a line, so that a change shows which of them are edited differently.
  writeFileSync(file, `[\n${cases.map((one) => JSON.stringify({ ...one, shown: read(one) })).join(",\n")}\n]\n`);
} else {
  for (const one of cases) {
    test(`a draft is edited as the desktop client expects it: ${one.name}`, () =>
      assert.deepEqual(read(one), one.shown));
  }
}
