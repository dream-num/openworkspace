import { isColorMark, namedLinks, textColors } from "@open-workspace/chat-contracts/text";
import { Fragment, useLayoutEffect, useRef, useState } from "react";
import type { ClipboardEvent, KeyboardEvent, RefObject } from "react";
import { EmojiGlyph } from "./AnimatedEmoji";
import { DraftBlock, selectedDraftBlock } from "./DraftBlock";
import type { BlockControls } from "./DraftBlock";
import type { emojiDraft } from "./emoji-draft";
import type { visualDraft } from "./markdown-edit";
import { MarkdownEditor } from "./MarkdownEditor";
import type { RichDraft } from "./rich-draft";

export interface EditorRange {
  start: number;
  end: number;
  direction: HTMLTextAreaElement["selectionDirection"];
}

function position(root: HTMLElement, node: Node, offset: number) {
  if (node.nodeType === Node.TEXT_NODE) return Number(node.parentElement!.dataset.at) + offset;
  const child = node.childNodes[offset];
  if (child instanceof HTMLElement) {
    const next = child.closest<HTMLElement>("[data-at]") ?? child.querySelector<HTMLElement>("[data-at]");
    if (next) return Number(next.dataset.at);
  }
  const leaf = node instanceof HTMLElement && node.closest<HTMLElement>("[data-at]");
  if (leaf) return Number(offset ? leaf.dataset.end : leaf.dataset.at);
  const previous = node.childNodes[offset - 1];
  if (previous instanceof HTMLElement) {
    const last = previous.matches("[data-end]") ? previous : Array.from(previous.querySelectorAll("[data-end]")).at(-1);
    if (last) return Number(last.getAttribute("data-end"));
  }
  return offset ? Number(root.dataset.length) : 0;
}

export function readRange(root: HTMLElement, replacing = false): EditorRange | undefined {
  const selection = window.getSelection();
  if (!selection?.rangeCount || !root.contains(selection.anchorNode) || !root.contains(selection.focusNode)) return;
  const anchor = position(root, selection.anchorNode!, selection.anchorOffset);
  const focus = position(root, selection.focusNode!, selection.focusOffset);
  if (!Number.isFinite(anchor + focus)) return;
  let start = Math.min(anchor, focus);
  let end = Math.max(anchor, focus);
  // Select All starts inside the first visible run. Replacing every visible
  // word must also replace the hidden Markdown delimiters at either end.
  if (replacing && start !== end && root.querySelector(".ch-markdown")) {
    const leaves = root.querySelectorAll<HTMLElement>("[data-at]");
    if (start === Number(leaves[0]?.dataset.at) && end === Number(leaves[leaves.length - 1]?.dataset.end)) {
      start = 0;
      end = Number(root.dataset.length);
    }
  }
  return { start, end, direction: anchor > focus ? "backward" : "forward" };
}

export function placeRange(root: HTMLElement, range: EditorRange) {
  const leaves = root.querySelectorAll<HTMLElement>("[data-at]");
  function point(at: number): [Node, number] {
    for (const leaf of leaves) {
      const start = Number(leaf.dataset.at);
      if (at > Number(leaf.dataset.end)) continue;
      if (leaf.contentEditable === "false") {
        const parent = leaf.parentNode!;
        return [parent, Array.prototype.indexOf.call(parent.childNodes, leaf) + Number(at > start)];
      }
      if (leaf.firstChild?.nodeType !== Node.TEXT_NODE) return [leaf, 0];
      return [leaf.firstChild, Math.max(0, at - start)];
    }
    return [root, root.childNodes.length];
  }
  root.focus();
  const first = point(range.start),
    last = point(range.end);
  const [anchor, focus] = range.direction === "backward" ? [last, first] : [first, last];
  window.getSelection()?.setBaseAndExtent(...anchor, ...focus);
  if (range.start === range.end) {
    const rect = window.getSelection()?.getRangeAt(0).getBoundingClientRect();
    const box = root.getBoundingClientRect();
    if (rect?.height && rect.bottom > box.bottom) root.scrollTop += rect.bottom - box.bottom + 6;
    else if (rect?.height && rect.top < box.top) root.scrollTop -= box.top - rect.top + 6;
  }
}

function contents(draft: RichDraft, slots: ReturnType<typeof emojiDraft>["slots"], blocks?: BlockControls) {
  const { text, styles, picked } = draft;
  const breaks = new Set([0, text.length]);
  const images = new Map(slots.map((slot) => [slot.start, slot.token]));
  for (const { start, token } of slots) {
    breaks.add(start);
    breaks.add(start + token.length);
  }
  for (const { start, length } of picked) {
    breaks.add(start);
    breaks.add(start + length);
  }
  for (let i = 1; i < text.length; i++) if (styles[i] !== styles[i - 1]) breaks.add(i);
  for (const match of text.matchAll(/^>/gm)) {
    if (styles[match.index] !== "pre") {
      breaks.add(match.index);
      breaks.add(match.index + 1);
    }
  }
  const links = new Map<number, { label: string; href: string }>();
  for (const match of namedLinks(text)) {
    const start = match.index;
    const end = start + match[0].length;
    if (!URL.canParse(match[2]) || styles[start] === "pre" || styles[start]?.includes("`")) continue;
    links.set(start, { label: match[1], href: match[2] });
    breaks.add(start);
    breaks.add(end);
    for (let at = start + 1; at < end; at++) breaks.delete(at);
  }
  // An emoji or mention inside literal code must not split its controls.
  if (blocks) {
    for (const at of breaks) if (styles[at] === "pre" && styles[at - 1] === "pre") breaks.delete(at);
  }
  const positions = [...breaks].sort((a, b) => a - b);
  return positions.slice(1).map((end, i) => {
    const start = positions[i];
    const style = styles[start] ?? "";
    const code = style.includes("`") || style === "pre";
    const link = links.get(start);
    const image = !code && images.get(start);
    const mention = !code && picked.some((entry) => entry.start === start);
    const color = [...style].find(isColorMark);
    const quote = !code && text[start] === ">" && (!start || text[start - 1] === "\n");
    const value = text
      .slice(start, end)
      .replace(/^[*-] /gm, (marker, at) => (start + at === 0 || text[start + at - 1] === "\n" ? "• " : marker));
    let node = (
      <span
        data-at={start}
        data-end={end}
        className={mention ? "ch-mention" : quote ? "ch-quote-mark" : link ? "ch-draft-link" : undefined}
        title={link?.href}
        contentEditable={image || link ? false : undefined}
      >
        {link ? link.label : image ? <EmojiGlyph value={image} /> : code ? text.slice(start, end) : value}
      </span>
    );
    if (code) node = <code className={style === "pre" ? "ch-code-block" : undefined}>{node}</code>;
    if (style === "pre" && blocks) {
      return (
        <DraftBlock inline key={start} block={{ start, end }} controls={blocks}>
          {node}
        </DraftBlock>
      );
    }
    if (color) node = <span data-chat-color={textColors[color]}>{node}</span>;
    if (style.includes("U")) node = <u>{node}</u>;
    if (style.includes("~")) node = <s>{node}</s>;
    if (style.includes("_")) node = <em>{node}</em>;
    if (style.includes("*")) node = <strong>{node}</strong>;
    return <Fragment key={start}>{node}</Fragment>;
  });
}

// Docs treats a line feed inside an inline run as a space. Clone each line as a
// paragraph, including any marks that cross the break, without changing the draft.
function copyLines(block: HTMLElement) {
  if (!block.textContent?.includes("\n") || block.querySelector("pre, .ch-code-block, table")) return;
  const range = document.createRange();
  range.selectNodeContents(block);
  const lines = document.createDocumentFragment();
  function append() {
    const paragraph = document.createElement("div");
    paragraph.append(range.cloneContents());
    if (!paragraph.textContent) paragraph.replaceChildren(document.createElement("br"));
    lines.append(paragraph);
  }
  const walker = document.createTreeWalker(block, NodeFilter.SHOW_TEXT);
  while (walker.nextNode()) {
    const node = walker.currentNode;
    for (const match of node.nodeValue!.matchAll(/\n/g)) {
      range.setEnd(node, match.index);
      append();
      range.setStart(node, match.index + 1);
    }
  }
  range.setEnd(block, block.childNodes.length);
  append();
  block.replaceChildren(lines);
}

export function RichEditor({
  editor,
  blocks,
  draft,
  markdown,
  slots,
  label,
  disabled,
  controls,
  selected,
  onPaste,
  onKeyDown,
  onEdit,
  onBreak,
  onSelect,
  onBlur,
  composing,
  onComposing,
}: {
  editor: RefObject<HTMLDivElement | null>;
  blocks?: BlockControls;
  draft: RichDraft;
  markdown?: ReturnType<typeof visualDraft>;
  slots: ReturnType<typeof emojiDraft>["slots"];
  label: string;
  disabled: boolean;
  controls?: string;
  selected?: string;
  composing: RefObject<boolean>;
  onComposing(active: boolean): void;
  onPaste(event: ClipboardEvent<HTMLElement>): void;
  onKeyDown(event: KeyboardEvent<HTMLElement>): void;
  onEdit(start: number, end: number, value: string): void;
  onBreak(start: number, end: number, soft: boolean): void;
  onSelect(range: EditorRange): void;
  onBlur(): void;
}) {
  const ime = useRef<EditorRange | undefined>(undefined);
  const [revision, reset] = useState(0);
  useLayoutEffect(() => {
    const root = editor.current!;
    function before(event: InputEvent) {
      if (event.isComposing || composing.current || !event.cancelable) return;
      const target = event.getTargetRanges()[0];
      const selected = readRange(root, true);
      const range =
        selected && selected.start !== selected.end
          ? selected
          : target
            ? {
                start: position(root, target.startContainer, target.startOffset),
                end: position(root, target.endContainer, target.endOffset),
              }
            : selected;
      event.preventDefault();
      if (!range) return;
      if (event.inputType.startsWith("delete")) onEdit(range.start, range.end, "");
      else if (event.inputType === "insertLineBreak" || event.inputType === "insertParagraph")
        onBreak(range.start, range.end, event.inputType === "insertLineBreak");
      else if (event.data !== null) onEdit(range.start, range.end, event.data);
    }
    root.addEventListener("beforeinput", before);
    return () => root.removeEventListener("beforeinput", before);
  }, [editor, composing, onEdit, onBreak]);

  function copy(event: ClipboardEvent<HTMLDivElement>) {
    const range = readRange(event.currentTarget, true);
    if (!range || range.start === range.end) return;
    const selection = window.getSelection()!.getRangeAt(0);
    const box = document.createElement("div");
    box.append(selection.cloneContents());
    // The editor draws both "-" and "*" as a bullet. Copy the actual marker
    // so the HTML and plain selection agree when pasted back into Chat.
    if (!markdown) {
      const walker = document.createTreeWalker(box, NodeFilter.SHOW_TEXT);
      while (walker.nextNode()) {
        const node = walker.currentNode;
        if (!node.nodeValue?.includes("•")) continue;
        const start = Math.max(range.start, Number(node.parentElement?.dataset.at ?? range.start));
        node.nodeValue = node.nodeValue.replace(/•/g, (bullet, index) => {
          const marker = draft.text[start + index];
          return marker === "-" || marker === "*" ? marker : bullet;
        });
      }
    }
    // cloneContents omits any formatting ancestor shared by the two ends of the selection.
    let ancestor: Node | null = selection.commonAncestorContainer;
    while (ancestor && ancestor !== event.currentTarget) {
      if (
        ancestor instanceof HTMLElement &&
        (["STRONG", "EM", "U", "S", "CODE"].includes(ancestor.tagName) || ancestor.dataset.chatColor)
      ) {
        const wrapper = document.createElement(ancestor.localName);
        if (ancestor.dataset.chatColor) wrapper.dataset.chatColor = ancestor.dataset.chatColor;
        wrapper.append(...box.childNodes);
        box.append(wrapper);
      }
      ancestor = ancestor.parentNode;
    }
    for (const grip of box.querySelectorAll(".ch-column-grip, .ch-block-controls")) grip.remove();
    for (const link of box.querySelectorAll<HTMLElement>(".ch-draft-link[title]")) {
      if (!/^https?:\/\/[^\s<>]+$/i.test(link.title)) continue;
      const anchor = document.createElement("a");
      anchor.href = link.title;
      anchor.append(...link.childNodes);
      link.replaceWith(anchor);
    }
    for (const image of box.querySelectorAll("[contenteditable=false]")) {
      image.replaceWith(
        draft.text.slice(Number(image.getAttribute("data-at")), Number(image.getAttribute("data-end"))),
      );
    }
    // The editor's empty-cell caret is a real line break to a spreadsheet.
    for (const cell of box.querySelectorAll("td, th")) {
      if (!cell.textContent) cell.replaceChildren();
    }
    // Univer imports em as bold, but i and its CSS equivalent as italic.
    for (const emphasis of box.querySelectorAll("em")) {
      const italic = document.createElement("i");
      italic.append(...emphasis.childNodes);
      emphasis.replaceWith(italic);
    }
    if (markdown && box.querySelector("div")) {
      for (const block of box.querySelectorAll("div")) {
        if (!block.querySelector("div")) copyLines(block);
      }
    } else copyLines(box);
    let plain = draft.text.slice(range.start, range.end);
    if (markdown) {
      // Range.toString() omits the separators between table cells and paragraphs.
      const table = box.querySelector("table");
      if (range.start === 0 && range.end === draft.text.length) plain = markdown.plain.text;
      else if (table && table.textContent === box.textContent) {
        plain = Array.from(table.rows, (row) => Array.from(row.cells, (cell) => cell.textContent).join("\t")).join(
          "\n",
        );
      } else plain = selection.toString();
    }
    event.preventDefault();
    event.clipboardData.setData("text/plain", plain);
    box.style.whiteSpace = "pre-wrap";
    event.clipboardData.setData("text/html", box.outerHTML);
    if (event.type === "cut") onEdit(range.start, range.end, "");
  }

  return (
    <div
      tabIndex={disabled ? -1 : 0}
      ref={editor}
      className="ch-rich"
      // oxlint-disable-next-line jsx-a11y/prefer-tag-over-role -- Inline formatting and selection ranges need a contenteditable host with textbox semantics.
      role="textbox"
      aria-label={label}
      aria-multiline="true"
      aria-disabled={disabled}
      contentEditable={!disabled}
      suppressContentEditableWarning
      aria-autocomplete="list"
      aria-controls={controls}
      aria-activedescendant={selected}
      data-length={draft.text.length}
      onKeyDown={(event) => {
        // Inspect the user's selection before the browser expands a collapsed
        // Backspace into a deletion range across hidden Markdown separators.
        if (
          blocks &&
          !disabled &&
          !composing.current &&
          !event.nativeEvent.isComposing &&
          (event.key === "Backspace" || event.key === "Delete")
        ) {
          const range = readRange(event.currentTarget);
          const block = range && selectedDraftBlock(event.currentTarget, range);
          if (block) {
            event.preventDefault();
            blocks.remove(block);
            return;
          }
        }
        onKeyDown(event);
      }}
      onPaste={onPaste}
      onBlur={onBlur}
      onCopy={copy}
      onCut={copy}
      onSelect={(event) => {
        if (composing.current) return;
        const range = readRange(event.currentTarget);
        if (range) onSelect(range);
      }}
      onCompositionStart={(event) => {
        onComposing(true);
        ime.current = readRange(event.currentTarget);
        onBlur();
      }}
      onCompositionEnd={(event) => {
        onComposing(false);
        const range = ime.current;
        ime.current = undefined;
        reset((value) => value + 1);
        if (range) onEdit(range.start, range.end, event.data);
      }}
    >
      {markdown ? (
        <MarkdownEditor
          controls={blocks}
          revision={revision}
          root={markdown.root}
          tableOrder={markdown.tableOrder}
          text={draft.text}
        />
      ) : (
        <Fragment key={revision}>
          {/* Keep the trailing break in the same line box as the last text run. */}
          <span>{contents(draft, slots, blocks)}</span>
          {draft.text.endsWith("\n") && <br />}
        </Fragment>
      )}
    </div>
  );
}
