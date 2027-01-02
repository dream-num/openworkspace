import { imageEmojiUrl } from "@open-workspace/chat-contracts";
import { MESSAGE_LIMIT, textColors } from "@open-workspace/chat-contracts/text";
import { sheetTable } from "./markdown-edit.ts";
import { changeRich, styled } from "./rich-draft.ts";
import type { RichDraft } from "./rich-draft.ts";

export function emojiAlt(alt: string) {
  return (
    !!imageEmojiUrl(alt) || /(?:\p{Extended_Pictographic}|\p{Regional_Indicator}{2}|[0-9#*]\ufe0f?\u20e3)/u.test(alt)
  );
}

// A page can keep visible words in controls or SVG that the HTML reader skips.
// Links and list markers may add characters. Require every copied word in order.
function retainsText(text: string, plain: string) {
  let at = 0;
  for (const char of plain) {
    if (/\s/.test(char)) continue;
    const found = text.indexOf(char, at);
    if (found < 0) return false;
    at = found + char.length;
  }
  return true;
}

// Template contents stay inert. Only text, safe link destinations and Chat's own marks leave the template.
export function pastedRich(
  fragment: DocumentFragment,
  plain: string,
  allowTable: boolean,
  includeLabels = false,
): RichDraft | { sheet: string } | undefined {
  const table = allowTable && fragment.querySelector("table");
  if (table && plain.includes("\t")) {
    const sheet = sheetTable(plain);
    if (sheet) return { sheet };
  }
  const rows: string[][] = [];
  let rectangular = !!table;
  const draft: RichDraft = { text: "", styles: [], picked: [] };
  const counters = new WeakMap<HTMLElement, number>();
  const links: { at: number; url: string }[] = [];
  let incomplete = false;
  const emoji = new Set<string>();
  let hasLabels = false;
  let literal = "";
  function append(value: string, style = "") {
    // Allow the final block break, but never trim a truncated prefix into a valid paste.
    if (draft.text.length + value.length > MESSAGE_LIMIT + 1) {
      incomplete = true;
      return;
    }
    draft.text += value;
    for (let i = 0; i < value.length; i++) draft.styles.push(style);
  }
  function line() {
    if (draft.text && !draft.text.endsWith("\n")) append("\n");
  }
  function visit(node: Node, style = "", depth = 0, preserveLines = false) {
    if (incomplete) return;
    if (depth > 64) {
      incomplete = true;
      return;
    }
    if (node.nodeType === Node.TEXT_NODE) {
      const text = (node.textContent ?? "").replaceAll("\u00a0", " ");
      if (!includeLabels) literal += text;
      if (style === "pre" || preserveLines) append(text, style);
      else if (!text.includes("\n")) append(text, style);
      else if (text.trim())
        append(
          text
            .split("\n")
            .map((line, index, lines) => {
              if (index) line = line.trimStart();
              return index === lines.length - 1 ? line : line.trimEnd();
            })
            .join(" "),
          style,
        );
      return;
    }
    if (!(node instanceof HTMLElement)) return;
    const tag = node.localName;
    const css = node.style;
    if (
      ["style", "script", "noscript", "iframe", "object", "template", "head", "title", "xml"].includes(tag) ||
      node.hidden ||
      css.display === "none" ||
      css.visibility === "hidden"
    )
      return;
    if (tag === "br") {
      append("\n");
      return;
    }
    if (tag === "img") {
      const alt = node.getAttribute("alt") ?? "";
      if (!includeLabels) literal += alt;
      if (emojiAlt(alt)) {
        emoji.add(alt);
        append(alt, style);
      } else if (includeLabels) append(alt, style);
      else if (alt.trim()) hasLabels = true;
      return;
    }
    const block = /^(p|div|pre|blockquote|li|ul|ol|h[1-6]|tr)$/.test(tag);
    // A list item from Docs can wrap its first words in a paragraph.
    const firstItemParagraph = tag === "p" && node.parentElement?.localName === "li" && !node.previousSibling;
    if (block && !firstItemParagraph) line();
    if (tag === "blockquote" && node.firstElementChild?.localName !== "p") append("> ");
    if (tag === "p" && node.parentElement?.localName === "blockquote") append("> ");
    if (tag === "li") {
      const list = node.parentElement;
      if (list?.localName === "ol") {
        const number = (counters.get(list) ?? 0) + 1;
        counters.set(list, number);
        append(number + ". ");
      } else append("- ");
    }
    if ((tag === "td" || tag === "th") && node.previousElementSibling) append("\t");
    if (tag === "pre" || (tag === "code" && node.classList.contains("ch-code-block"))) style = "pre";
    if (style !== "pre") {
      if (/^(b|strong|th|h[1-6])$/.test(tag) || css.fontWeight === "bold" || Number(css.fontWeight) >= 600)
        style += "*";
      const color = Object.entries(textColors).find(([, name]) => name === node.dataset.chatColor);
      if (color) style += color[0];
      if (tag === "u" || css.textDecoration.includes("underline") || css.textDecorationLine.includes("underline"))
        style += "U";
      if (tag === "em" || tag === "i" || css.fontStyle === "italic") style += "_";
      if (
        /^(s|strike|del)$/.test(tag) ||
        css.textDecoration.includes("line-through") ||
        css.textDecorationLine.includes("line-through")
      )
        style += "~";
      if (tag === "code" || style.includes("`")) style = "`";
      style = [...new Set(style)].join("");
    }
    if (table && tag === "table" && node !== table) rectangular = false;
    if (rectangular && tag === "tr") rows.push([]);
    const start = draft.text.length;
    const keepLines = preserveLines || css.whiteSpace.startsWith("pre") || css.whiteSpace === "break-spaces";
    for (const child of node.childNodes) visit(child, style, depth + 1, keepLines);
    if (rectangular && (tag === "td" || tag === "th")) {
      if (node instanceof HTMLTableCellElement && node.colSpan === 1 && node.rowSpan === 1) {
        rows.at(-1)?.push(draft.text.slice(start).trim().replace(/\s+/g, " "));
      } else rectangular = false;
    }
    if (tag === "a") {
      const url = node.getAttribute("href") ?? "";
      const label = draft.text.slice(start).trim();
      if (label && label !== url && /^https?:\/\/[^\s<>]+$/i.test(url)) links.push({ at: draft.text.length, url });
    }
    if (block) line();
  }
  for (const node of fragment.childNodes) visit(node);
  if (incomplete) return;
  // Browsers can copy the labels of unloaded images. Include them only if
  // every word, including those labels, matches the visible selection.
  if (hasLabels && plain && literal.replace(/\s/g, "") === plain.replace(/\s/g, "")) {
    return pastedRich(fragment, plain, allowTable, true);
  }
  const gridText = allowTable && draft.text.includes("\t") && fragment.querySelector("table");
  // A final tab can be the last empty cell.
  draft.text = gridText ? draft.text.replace(/\n+$/, "") : draft.text.trimEnd();
  draft.styles.length = draft.text.length;
  if (!draft.text || draft.text.length > MESSAGE_LIMIT || !retainsText(draft.text, plain)) return;
  // Blocks inside a cell can replace tabs with line breaks in Chrome's plain
  // selection. Trust the HTML boundaries only for the whole, matching grid.
  if (rectangular && rows.length && plain) {
    // Chrome can include the first empty cell of the next row in the fragment.
    const last = rows.at(-1);
    if (last?.length === 1 && !last[0]) rows.pop();
    // Some sites add an unlabeled icon column to every body row.
    const width = rows[0]?.length;
    const body = rows.slice(1);
    if (width > 1 && body.every((row) => row.length === width + 1 && !row[0])) {
      for (const row of body) row.shift();
    }
    const cells = rows.map((row) => row.join("\t")).join("\n");
    const words = cells.replace(/\s/g, "");
    if (words && words === plain.replace(/\s/g, "") && words === draft.text.replace(/\s/g, "")) {
      const sheet = sheetTable(cells);
      if (sheet) return { sheet };
    }
  }
  // A copied email may have paragraphs on either side of a grid. Only replace
  // the matching tab-separated lines, keeping marks in the surrounding prose.
  if (gridText && draft.text === plain.replace(/\r\n?/g, "\n").replace(/\n+$/, "")) {
    const start = draft.text.lastIndexOf("\n", draft.text.indexOf("\t")) + 1;
    const next = draft.text.indexOf("\n", draft.text.lastIndexOf("\t"));
    const end = next < 0 ? draft.text.length : next;
    const grid = sheetTable(draft.text.slice(start, end));
    if (grid && (start || next >= 0)) {
      const value = (start ? "\n" : "") + grid + (next >= 0 ? "\n" : "");
      return changeRich(draft, start, end, value, Array<string>(value.length).fill(""));
    }
  }
  // Keep a single link useful. On navigation-heavy pages, do not turn a small
  // selection into a message mostly made up of destinations the user never saw.
  const extra = links.reduce((sum, link) => sum + link.url.length + 1, 0);
  if (extra + draft.text.length <= MESSAGE_LIMIT && (links.length === 1 || extra <= draft.text.length)) {
    for (const { at, url } of links.reverse()) {
      const end = Math.min(at, draft.text.length);
      draft.text = draft.text.slice(0, end) + " " + url + draft.text.slice(end);
      draft.styles.splice(end, 0, ...Array<string>(url.length + 1).fill(""));
    }
  }
  if (!plain || styled(draft) || /https?:\/\//i.test(draft.text)) return draft;
  // Count literal text too. A matching emoji in the text can hide an omitted image.
  if (plain.length <= MESSAGE_LIMIT) {
    for (const alt of emoji) {
      if (draft.text.split(alt).length > plain.split(alt).length) return draft;
    }
  }
}
