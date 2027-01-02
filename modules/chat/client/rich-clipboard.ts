import { MESSAGE_LIMIT, textColors } from "@open-workspace/chat-contracts/text";
import { isSingleEmoji } from "./emoji-draft.ts";
import { sheetTable } from "./markdown-edit.ts";
import { changeRich, styled, writeRich } from "./rich-draft.ts";
import type { RichDraft } from "./rich-draft.ts";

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

// Chrome can copy image descriptions and control text that are absent from
// the fragment. Keep the complete selection and recover only unambiguous
// inline runs. Never transfer a destination or block across a gap.
function recoverStyles(draft: RichDraft, plain: string): RichDraft | undefined {
  if (!plain || plain.length > MESSAGE_LIMIT) return;
  const styles = Array<string>(plain.length).fill("");
  const ends: number[] = [];
  for (let start = 0; start < draft.text.length;) {
    const style = draft.styles[start];
    let end = start + 1;
    while (end < draft.text.length && draft.styles[end] === style && draft.text[end] !== "\n") end++;
    const words = draft.text.slice(start, end).trim();
    start = end;
    if (!style || style === "pre" || !words) continue;
    const at = plain.indexOf(words);
    if (
      at < (ends.at(-1) ?? 0) ||
      at !== plain.lastIndexOf(words) ||
      draft.text.indexOf(words) !== draft.text.lastIndexOf(words)
    )
      continue;
    const after = at + words.length;
    if (/[\p{L}\p{N}]$/u.test(plain.slice(0, at)) || /^[\p{L}\p{N}]/u.test(plain.slice(after))) continue;
    styles.fill(style, at, after);
    ends.push(after);
  }
  const recovered = { text: plain, styles, picked: [] };
  // Drop whole runs in batches when delimiters alone would exceed the limit.
  while (ends.length) {
    if (writeRich(recovered).text.length <= MESSAGE_LIMIT) return recovered;
    ends.length = Math.floor(ends.length / 2);
    styles.fill("", ends.at(-1));
  }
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
  const links: { at: number; label: string; url: string }[] = [];
  let incomplete = false;
  let markers = 0;
  const emoji = new Set<string>();
  let hasLabels = false;
  let literal = "";
  function append(value: string, style = "") {
    // Allow the final block break, but never trim a truncated prefix into a valid paste.
    if (draft.text.length + value.length > MESSAGE_LIMIT + 1 + Math.min(markers, MESSAGE_LIMIT)) {
      incomplete = true;
      return;
    }
    draft.text += value;
    for (let i = 0; i < value.length; i++) draft.styles.push(style);
  }
  function line() {
    if (draft.text && !draft.text.endsWith("\n")) append("\n");
  }
  function visit(node: Node, style = "", depth = 0, preserveLines = false, firstInItem = false) {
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
    // Form markup can contain unselected options and a field's initial value.
    // Only the browser's plain selection can supply those words.
    if (["select", "option", "optgroup", "datalist"].includes(tag) || (tag === "textarea" && node.textContent)) return;
    if (tag === "input" || tag === "textarea") {
      // The browser may include the visible hint. Never read a field's value.
      if (node instanceof HTMLInputElement && (node.type === "hidden" || node.type === "password")) return;
      const hint = node.getAttribute("placeholder") ?? "";
      if (includeLabels) append(hint);
      else if (hint.trim()) {
        literal += hint;
        hasLabels = true;
      }
      return;
    }
    if (tag === "img") {
      const alt = node.getAttribute("alt") ?? "";
      if (!includeLabels) literal += alt;
      if (isSingleEmoji(alt)) {
        emoji.add(alt);
        append(alt, style);
      } else if (includeLabels) append(alt, style);
      else if (alt.trim()) hasLabels = true;
      return;
    }
    // Chrome can copy a heading or link as inline tags laid out on separate lines.
    const block = /^(p|div|pre|blockquote|li|ul|ol|h[1-6]|tr)$/.test(tag) || css.display === "block";
    // The first paragraph or block link belongs beside its list marker.
    const firstItemBlock = firstInItem && (tag === "p" || css.display === "block");
    if (block && !firstItemBlock) line();
    if (tag === "blockquote" && node.firstElementChild?.localName !== "p") append("> ");
    if (tag === "p" && node.parentElement?.localName === "blockquote") append("> ");
    if (tag === "li") {
      const list = node.parentElement;
      let marker = "- ";
      if (list?.localName === "ol") {
        const number = (counters.get(list) ?? 0) + 1;
        counters.set(list, number);
        marker = number + ". ";
      }
      markers += marker.length;
      append(marker);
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
    for (const child of node.childNodes) {
      const besideMarker = tag === "li" && !draft.text.slice(start).trim();
      visit(child, style, depth + 1, keepLines, besideMarker);
    }
    if (rectangular && (tag === "td" || tag === "th")) {
      if (node instanceof HTMLTableCellElement && node.colSpan === 1 && node.rowSpan === 1) {
        rows.at(-1)?.push(draft.text.slice(start).trim().replace(/\s+/g, " "));
      } else rectangular = false;
    }
    if (tag === "a") {
      const url = node.getAttribute("href") ?? "";
      const label = draft.text.slice(start).trim();
      if (label && label !== url && /^https?:\/\/[^\s<>]+$/i.test(url) && URL.canParse(url)) {
        const address = new URL(url);
        if (!address.username && !address.password) links.push({ at: draft.text.trimEnd().length, label, url });
      }
    }
    if (block) line();
  }
  for (const node of fragment.childNodes) visit(node);
  if (incomplete) return;
  // Browsers can copy image descriptions and input hints. Include them only if
  // every word, including those labels, matches the visible selection.
  if (hasLabels && plain && literal.replace(/\s/g, "") === plain.replace(/\s/g, "")) {
    return pastedRich(fragment, plain, allowTable, true);
  }
  const gridText = allowTable && draft.text.includes("\t") && fragment.querySelector("table");
  // A final tab can be the last empty cell.
  draft.text = gridText ? draft.text.replace(/\n+$/, "") : draft.text.trimEnd();
  draft.styles.length = draft.text.length;
  if (!draft.text || draft.text.length > MESSAGE_LIMIT + markers) return;
  // A long list can exceed the limit just from the generated bullets.
  if (draft.text.length > MESSAGE_LIMIT || !retainsText(draft.text, plain))
    return fragment.querySelector("td,th") ? undefined : recoverStyles(draft, plain);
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
  // Use named links for navigation. Only show a destination beside a
  // complex label when it will not crowd out the selection or its styles.
  let available = links.length || markers ? MESSAGE_LIMIT - writeRich(draft).text.length : 0;
  if (available < 0 && markers && !fragment.querySelector("td,th")) return recoverStyles(draft, plain);
  const extra = links.reduce((sum, link) => sum + link.url.length + 1, 0);
  const showAddresses = links.length === 1 || extra <= draft.text.length;
  for (let i = links.length - 1; i >= 0; i--) {
    const { at, label, url } = links[i];
    const start = at - label.length;
    if (draft.text.slice(start, at) !== label) continue;
    // A named link is one unbreakable chip in Desktop. Leave prose editable
    // and wrappable, allowing about 40 full-width characters in a 560px field.
    const named =
      links.length > 1 &&
      label.length <= 40 &&
      !/[\r\n[\]]|https?:\/\//i.test(label) &&
      !/[()"`]/.test(url) &&
      !draft.styles.slice(start, at).some(Boolean);
    // Adjacent buttons can lose their break in HTML. Never let the next
    // word become part of the preceding destination.
    const joined = at < draft.text.length && !/\s/.test(draft.text[at]);
    const gap = !joined ? "" : plain.includes(label + "\n") ? "\n" : " ";
    const cost = url.length + (named ? 4 : 1) + gap.length;
    if (cost > available || (!named && !showAddresses)) continue;
    const value = (named ? "[" + label + "](" + url + ")" : " " + url) + gap;
    const from = named ? start : at;
    draft.text = draft.text.slice(0, from) + value + draft.text.slice(at);
    draft.styles.splice(from, at - from, ...Array<string>(value.length).fill(""));
    available -= cost;
  }
  if (!plain || styled(draft) || /https?:\/\//i.test(draft.text)) return draft;
  // Count literal text too. A matching emoji in the text can hide an omitted image.
  if (plain.length <= MESSAGE_LIMIT) {
    for (const alt of emoji) {
      if (draft.text.split(alt).length > plain.split(alt).length) return draft;
    }
  }
}
