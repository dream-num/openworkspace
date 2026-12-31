import {
  hasInlineTag,
  inCodeFence,
  inlineDelimiters,
  inlineTags,
  MESSAGE_LIMIT,
} from "@open-workspace/chat-contracts/text";
import type { InlineMark } from "@open-workspace/chat-contracts/text";
import { replaceText } from "./mentions.ts";
import type { ComposerDraft } from "./mentions.ts";

/** In Markdown source, keep the selection between the marks, including an empty caret. */
export function formatMarkdown(draft: ComposerDraft, start: number, end: number, mark: InlineMark) {
  if (mark !== "*" && mark !== "~" && mark !== "_" && mark !== "`") return;
  if (inCodeFence(draft.text.slice(0, start))) return;
  const signs = mark === "*" || mark === "~" ? mark.repeat(2) : mark;
  const remove = draft.text.slice(0, start).endsWith(signs) && draft.text.startsWith(signs, end);
  const shift = remove ? -signs.length : signs.length;
  if (draft.text.length + 2 * shift > MESSAGE_LIMIT) return;
  const add = remove ? "" : signs;
  const trim = remove ? signs.length : 0;
  const next = replaceText(draft, end, end + trim, add, "format");
  const result = replaceText(next, start - trim, start, add, "format");
  return { draft: result, start: start + shift, end: end + shift };
}

/** The selection may include one or both visible delimiters, particularly across lines. */
function enclosed(text: string, start: number, end: number, mark: InlineMark, open: string, close: string) {
  const from = hasInlineTag(text, start - open.length, open)
    ? start
    : hasInlineTag(text, start, open)
      ? start + open.length
      : -1;
  const to = hasInlineTag(text, end, close)
    ? end
    : hasInlineTag(text, end - close.length, close)
      ? end - close.length
      : -1;
  if (from < 0 || from > to) return;
  if (open.length === 1 && inlineDelimiters(text, from - 1, to + 1, mark).open !== open) return;
  return { from, to, open, close, marked: true };
}

/** Put the marks inside each list item or paragraph, leaving the user's selection on the words. */
export function formatSelection(draft: ComposerDraft, start: number, end: number, mark: InlineMark) {
  const { text } = draft;
  const spans: { from: number; to: number; open: string; close: string; marked: boolean }[] = [];
  let lineStart = 0;
  let inCodeBlock = false;
  for (const line of text.split("\n")) {
    const lineEnd = lineStart + line.length;
    const fence = line.trim() === "```";
    if (!inCodeBlock && !fence && lineStart <= end && lineEnd >= start) {
      const prefix = /^(?:\s*(?:[-*•]|\d+[.)])\s+)/.exec(line)?.[0].length ?? 0;
      let from = Math.max(start, lineStart + prefix);
      let to = Math.min(end, lineEnd);
      while (from < to && /\s/.test(text[from])) from++;
      while (from < to && /\s/.test(text[to - 1])) to--;
      if (from < to || (start === end && from === to)) {
        const tag = inlineTags[mark];
        const existing =
          enclosed(text, from, to, mark, tag.open, tag.close) ?? enclosed(text, from, to, mark, mark, mark);
        spans.push(existing ?? { from, to, ...inlineDelimiters(text, from, to, mark), marked: false });
      }
    }
    if (fence) inCodeBlock = !inCodeBlock;
    lineStart = lineEnd + 1;
    if (lineStart > end) break;
  }
  if (!spans.length) return;
  const remove = spans.every((span) => span.marked);
  const added = spans.reduce((count, span) => count + (span.marked ? 0 : span.open.length + span.close.length), 0);
  if (text.length + added > MESSAGE_LIMIT) return;
  let next = draft;
  let shift = 0;
  let first = start,
    last = end;
  for (const [index, span] of spans.entries()) {
    let from = span.from + shift,
      to = span.to + shift;
    if (remove) {
      next = replaceText(replaceText(next, to, to + span.close.length, ""), from - span.open.length, from, "");
      from -= span.open.length;
      to -= span.open.length;
      shift -= span.open.length + span.close.length;
    } else if (!span.marked) {
      next = replaceText(replaceText(next, to, to, span.close, "format"), from, from, span.open, "format");
      from += span.open.length;
      to += span.open.length;
      shift += span.open.length + span.close.length;
    }
    if (index === 0) first = from;
    last = to;
  }
  return { draft: next, start: first, end: last };
}
