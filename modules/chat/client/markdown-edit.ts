import { MESSAGE_LIMIT } from "@open-workspace/chat-contracts/text";
import gfm from "remark-gfm";
import parse from "remark-parse";
import { unified } from "unified";
import type { ComposerDraft } from "./mentions.ts";

// Use the same grammar as MarkdownMessage. Offsets are UTF-16 on the page.
const parser = unified().use(parse).use(gfm);
export type Root = ReturnType<typeof parser.parse>;
export type MarkdownNode = Root | Root["children"][number];
type Table = Extract<MarkdownNode, { type: "table" }>;

export interface DraftBlockRange {
  start: number;
  end: number;
  table?: number;
}

// A block's source position skips its quote or list marker. Remove the
// whole line, unless a continuation still needs the same list marker.
export function blockDeletion(text: string, { start, end }: DraftBlockRange, markdown = true) {
  const after = text.slice(end);
  if (markdown && start) {
    const line = text.lastIndexOf("\n", start - 1) + 1;
    const prefix = text.slice(line, start);
    if (prefix.trim()) {
      const indent = " ".repeat(prefix.length);
      const gap = after.match(/^\n+/)?.[0].length ?? 0;
      if (gap && after.startsWith(indent, gap) && !prefix.includes(">")) {
        return { start, end: end + gap + indent.length };
      }
    }
    start = line;
  }
  const before = text.slice(0, start);
  const left = before.match(/\n{1,2}$/)?.[0].length ?? 0;
  const right = after.match(/^\n{1,2}/)?.[0].length ?? 0;
  if (!before.trim()) start = 0;
  if (!after.trim()) end = text.length;
  if (!start) end = Math.min(text.length, end + right);
  else if (end === text.length) start -= left;
  else {
    // Without a blank line GFM may consume the next paragraph as a table row.
    const keep = markdown ? 2 : 1;
    end += Math.min(right, Math.max(0, left + right - keep));
  }
  return { start, end };
}

export function bounds(node: MarkdownNode) {
  return { start: node.position!.start.offset!, end: node.position!.end.offset! };
}

// CommonMark can pair the middle two delimiters in "use**C++**and**C#**here".
// Only consider markers in prose or strong nodes. Code, URLs and escaped
// markers keep their normal meaning. The joiners exist only while parsing.
export function chatBold(text: string, root: Root) {
  if (!text.includes("**") || !/[\p{L}\p{N}\p{M}]\*\*[\p{P}\p{S}]|[\p{P}\p{S}]\*\*[\p{L}\p{N}\p{M}]/u.test(text))
    return root;
  const added = new Set<number>();
  let copy = "",
    from = 0;
  function insert(at: number) {
    copy += text.slice(from, at);
    added.add(copy.length);
    copy += "\u2060";
    from = at;
  }
  let opening: number | undefined;
  function marker(at: number) {
    const start = opening;
    opening = undefined;
    if (/[\\*]/.test(text.charAt(at - 1)) || text[at + 2] === "*") return;
    const inner = start === undefined ? "" : text.slice(start + 2, at);
    if (start === undefined || !inner || /^\s|\s$|[*\r\n]/u.test(inner)) {
      opening = at;
      return;
    }
    if (/^[\p{P}\p{S}]/u.test(inner) && /[\p{L}\p{N}\p{M}]$/u.test(text.slice(0, start))) insert(start + 2);
    if (/[\p{P}\p{S}]$/u.test(inner) && /^[\p{L}\p{N}\p{M}]/u.test(text.slice(at + 2))) insert(at);
  }
  function visit(node: MarkdownNode) {
    const { start, end } = bounds(node);
    if (node.type === "text") {
      for (const match of text.slice(start, end).matchAll(/\*\*/g)) marker(start + match.index);
      return;
    }
    if (node.type === "strong" && text.startsWith("**", start)) {
      marker(start);
      node.children.forEach(visit);
      marker(end - 2);
      return;
    }
    opening = undefined;
    // Autolinks use the same bytes for both the label and the destination.
    if (node.type === "link" && text[start] !== "[") return;
    if ("children" in node) node.children.forEach(visit);
    opening = undefined;
  }
  visit(root);
  if (!added.size) return root;
  copy += text.slice(from);
  const parsed = parser.parse(copy);
  const offsets: number[] = [];
  let original = 0;
  for (let i = 0; i <= copy.length; i++) {
    offsets.push(original);
    if (!added.has(i)) original++;
  }
  function restore(node: MarkdownNode) {
    const { start, end } = bounds(node);
    if (node.type === "text") {
      if (added.has(start)) node.value = node.value.slice(1);
      if (added.has(end - 1)) node.value = node.value.slice(0, -1);
    }
    node.position!.start.offset = offsets[start];
    node.position!.end.offset = offsets[end];
    if ("children" in node) node.children.forEach(restore);
  }
  restore(parsed);
  return parsed;
}

export function literal(text: string, node: MarkdownNode) {
  let { start, end } = bounds(node);
  if (node.type === "tableCell" && !node.children.length) {
    start += /^\|? ?/.exec(text.slice(start, end))![0].length;
    end = start;
  } else if (node.type === "code" || node.type === "inlineCode") {
    const raw = text.slice(start, end);
    const prefix = node.type === "code" ? /^ {0,3}(?:`{3,}|~{3,})[^\n]*(?:\n|$)/ : /^`+/;
    const at = raw.indexOf(node.value, raw.match(prefix)?.[0].length ?? 0);
    start += at < 0 ? 0 : at;
    end = start + node.value.length;
    return { start, end, value: node.value };
  } else if (node.type === "image") {
    start += 2;
    end = start + (node.alt?.length ?? 0);
  } else if (node.type === "break") {
    start = end - 1;
  } else if (node.type === "heading") {
    start = end;
  }
  return { start, end, value: text.slice(start, end) };
}

export function visualDraft(draft: ComposerDraft) {
  const { text, picked } = draft;
  const root = chatBold(text, parser.parse(text));
  const tables: Table[] = [];
  // Match desktop's table order. A paragraph, list or quote above the grid
  // can change its source offsets and tree path without moving a column.
  const tableOrder = new Map<Table, number>();
  const plain: ComposerDraft = { text: text.match(/^\n*/)?.[0] ?? "", picked: [] };
  function visit(node: MarkdownNode) {
    if (node.type === "table") {
      tableOrder.set(node, tables.length);
      tables.push(node);
    }
    if ("children" in node && node.children.length) {
      let last = 0;
      for (const child of node.children) {
        const { start, end } = bounds(child);
        if (last) {
          if (node.type === "tableRow") plain.text += "\t";
          else if (node.type === "table") plain.text += "\n";
          else plain.text += text.slice(last, start).replace(/[^\n]/g, "");
        }
        visit(child);
        last = end;
      }
    } else if (node.type !== "root" && node.type !== "thematicBreak") {
      const { start, end, value } = literal(text, node);
      for (const entry of picked) {
        if (entry.start >= start && entry.start + entry.length <= end)
          plain.picked.push({ ...entry, start: plain.text.length + entry.start - start });
      }
      plain.text += node.type === "text" ? node.value : value;
    }
  }
  visit(root);
  plain.text += text.slice(root.children.at(-1)?.position?.end.offset ?? text.length).replace(/[^\n]/g, "");
  return { root, tables, tableOrder, plain };
}

export function tableAt(tables: Table[], at: number) {
  return tables.find((node) => bounds(node).start <= at && at <= bounds(node).end);
}

/** Only leave a block at its outer row or line. Let the browser move within it. */
export function blockExit(text: string, root: Root, at: number, down: boolean) {
  const i = root.children.findIndex((node) => bounds(node).start <= at && at <= bounds(node).end);
  const block = root.children[i];
  if (block?.type === "table") {
    const row = bounds(down ? block.children.at(-1)! : block.children[0]);
    if (down ? at < row.start : at > row.end) return;
  } else if (block?.type === "code") {
    const { start, end } = literal(text, block);
    if (down ? text.slice(at, end).includes("\n") : text.slice(start, at).includes("\n")) return;
    if (down && bounds(block).end === text.length) {
      // The parser accepts an unfinished fence. Blank lines alone cannot leave it.
      const raw = text.slice(bounds(block).start);
      const fence = /^ {0,3}(`{3,}|~{3,})/.exec(raw)?.[1];
      const closing = /\n {0,3}(`{3,}|~{3,})[ \t]*$/.exec(raw)?.[1];
      if (fence && !closing?.startsWith(fence)) {
        return { at: text.length, insert: (text.endsWith("\n") ? "" : "\n") + fence + "\n\n" };
      }
    }
  } else return;

  const next = root.children[i + (down ? 1 : -1)];
  if (next) {
    let leaf: MarkdownNode = next;
    while ("children" in leaf && leaf.children.length) leaf = down ? leaf.children[0] : leaf.children.at(-1)!;
    const range = literal(text, leaf);
    return { at: down ? range.start : range.end, insert: "" };
  }
  // A single line break would make the next words another GFM table row.
  const gap = down ? text.length - bounds(block).end : bounds(block).start;
  return { at: down ? text.length : 0, insert: "\n".repeat(Math.max(0, 2 - gap)) };
}

export function cellAt(text: string, table: Table, at: number, shift = 0) {
  const cells = table.children.flatMap((row) => row.children);
  // In an unpadded row the end of the visible word is also the next pipe.
  const index = cells.findIndex((cell) => bounds(cell).start <= at && at <= bounds(cell).end);
  const cell = cells[(index < 0 ? cells.length - 1 : index) + shift];
  if (!cell) return;
  let first: MarkdownNode = cell;
  while ("children" in first && first.children.length) first = first.children[0];
  return literal(text, first).start;
}

/** Text entered in one cell cannot add a column or end the table. */
export function cellInput(value: string, styles?: string[]) {
  let text = "";
  const marks: string[] = [];
  for (let at = 0; at < value.length; at++) {
    const letter = value[at];
    const word = letter === "|" || letter === "\\" ? "\\" + letter : /[\t\r\n]/.test(letter) ? " " : letter;
    text += word;
    const style = styles?.[at] ?? "";
    for (let i = 0; i < word.length; i++) marks.push(style === "pre" ? "`" : style);
  }
  return { text, styles: marks };
}

function tableRow(values: string[]) {
  return "| " + values.join(" | ") + " |";
}

export function tableText(rows: number, columns: number, data?: string[][], align?: Table["align"]) {
  if (
    !Number.isSafeInteger(rows) ||
    !Number.isSafeInteger(columns) ||
    rows < 1 ||
    columns < 1 ||
    rows * columns > MESSAGE_LIMIT / 3
  )
    return;
  if (data?.some((row, y) => row.some((value, x) => (y >= rows || x >= columns) && value))) return;
  const lines = Array.from({ length: rows }, (_, y) =>
    tableRow(Array.from({ length: columns }, (_cell, x) => data?.[y]?.[x] ?? "")),
  );
  lines.splice(
    1,
    0,
    tableRow(
      Array.from({ length: columns }, (_, x) => {
        const side = align?.[x];
        return (
          (side === "left" || side === "center" ? ":" : "") + "---" + (side === "right" || side === "center" ? ":" : "")
        );
      }),
    ),
  );
  const result = lines.join("\n");
  if (result.length <= MESSAGE_LIMIT) return result;
}

export function tableData(text: string, table: Table) {
  return table.children.map((row) =>
    row.children.map((cell) => {
      const { start, end } = bounds(cell);
      return text
        .slice(start, end)
        .replace(/^\||(?<!\\)\|$/g, "")
        .trim();
    }),
  );
}

export function sheetTable(plain: string) {
  const rows = plain
    .replace(/\r\n?/g, "\n")
    .replace(/\n$/, "")
    .split("\n")
    .map((row) => row.split("\t").map((cell) => cell.replace(/[\\|*_~`[\]]/g, "\\$&")));
  const columns = rows[0].length;
  if (columns > 1 && rows.every((row) => row.length === columns)) return tableText(rows.length, columns, rows);
}

export function insertBlock(text: string, start: number, end: number, value: string) {
  return (
    (start && text[start - 1] !== "\n" ? "\n\n" : "") + value + (end < text.length && text[end] !== "\n" ? "\n\n" : "")
  );
}
