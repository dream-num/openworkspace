import { inlineDelimiters, inlineTags } from "@open-workspace/chat-contracts/text";
import type { InlineMark } from "@open-workspace/chat-contracts/text";

/*
 * Agent programs answer in Markdown. Chat keeps a few marks of its own (contracts/text.ts), so `**bold**` and `# Title`
 * would stand in a message as they are written. This writes the same text with Chat's marks.
 */

const fence = /^\s*(`{3,}|~{3,})/;
/** Stands for a piece of code or an address while the text around it is read. Private use, so no answer has it. */
const HELD = /\uE000(\d+)\uE001/g;

/** A message has 4,096 characters. What is longer than this by far is cut before it is read, however long an answer is. */
const READ = 12_000;
/** An answer that is one block of plain text and nothing else: a program does so with words that are meant to be passed on. */
const wholeText = /^\s*(`{3,}|~{3,})(?:text|txt|markdown|md)?[ \t]*\n([\s\S]*?)\n[ \t]*\1\s*$/;

export function markdownToChat(markdown: string): string {
  if (markdown.length > READ) return markdownToChat(markdown.slice(0, READ));
  const whole = wholeText.exec(markdown.replace(/\r\n?/g, "\n"))?.[2];
  if (whole && !whole.split("\n").some((line) => fence.test(line))) return markdownToChat(whole);
  const out: string[] = [];
  let open: string | undefined;
  for (const line of markdown
    .replace(/\r\n?/g, "\n")
    .replace(/[\uE000\uE001]/g, "")
    .split("\n")) {
    const mark = fence.exec(line)?.[1];
    if (open) {
      // Only a line of the same mark, and at least as long, ends it.
      if (mark && mark[0] === open[0] && mark.length >= open.length && line.trim() === mark) {
        open = undefined;
        out.push("```");
      } else out.push(line);
    } else if (mark) {
      open = mark;
      out.push("```");
    } else out.push(textLine(line));
  }
  if (open) out.push("```");
  return out
    .join("\n")
    .replace(/\n{3,}/g, "\n\n")
    .trim();
}

function textLine(line: string): string {
  if (/^\s*([-*_])(\s*\1){2,}\s*$/.test(line)) return "";
  const heading = titleOf(line);
  if (heading) return wrapped(inline(heading.replace(/(\*\*|__)(?=\S)(.+?)(?<=\S)\1/g, "$2")), "*");
  const item = /^(\s*)[*+-]\s+(.*)$/.exec(line);
  return item ? `${item[1]}- ${inline(item[2])}` : inline(line);
}

/** The words of `# Title #`, taken apart by hand: a pattern for both ends takes minutes over a line of spaces. */
function titleOf(line: string): string | undefined {
  const start = /^ {0,3}#{1,6}[ \t]/.exec(line)?.[0];
  if (!start) return;
  const words = line.slice(start.length).trim();
  let end = words.length;
  while (end && words[end - 1] === "#") end--;
  // Only signs that stand apart close it: "C#" is a name.
  return (
    (end === words.length || end === 0 || /\s/.test(words[end - 1]) ? words.slice(0, end).trimEnd() : words) ||
    undefined
  );
}

const wrapped = (text: string, mark: InlineMark) => {
  const { open, close } = inlineDelimiters(text, 0, text.length, mark);
  return open + text + close;
};

/** Whether a link's words are an address of their own that leads elsewhere than the link. */
function lies(label: string, href: string): boolean {
  const said = /^(?:https?:\/\/)?([\w-]+(?:\.[\w-]+)+(?::\d+)?)(?:[/?#]\S*)?$/i.exec(
    label.replace(/[*_~]/g, "").trim(),
  );
  if (!said) return false;
  try {
    return new URL(href).host.toLowerCase().replace(/^www\./, "") !== said[1].toLowerCase().replace(/^www\./, "");
  } catch {
    return true;
  }
}

function inline(line: string): string {
  // Code and addresses are held aside, so that no mark is read inside of them.
  const held: string[] = [];
  const hold = (text: string) => `\uE000${held.push(text) - 1}\uE001`;
  const marked = (pattern: RegExp, mark: InlineMark) => (text: string) =>
    text.replace(pattern, (whole, _tag: string, inside: string, at: number) => {
      const { open, close } = inlineDelimiters(text, at, at + whole.length, mark);
      return open + inside + close;
    });
  let text = line.replace(/(?<!`)(`+)(?!`)(.+?)(?<!`)\1(?!`)/g, (whole, _tag: string, inside: string, at: number) => {
    // Chat ends code at a space or one of ASCII's stops, so before a Chinese comma it needs the longer sign.
    const { open, close } = inside.includes("`") ? inlineTags["`"] : inlineDelimiters(line, at, at + whole.length, "`");
    return hold(open + inside.replace(/^ (.*\S.*) $/, "$1") + close);
  });
  // Only an address of the web leads anywhere from a message. A path on the person's computer is nobody else's.
  text = text.replace(
    /!?\[([^[\]]*)\]\(\s*<?([^\s()<>]+(?:\([^\s()]*\)[^\s()<>]*)*)>?(?:\s+"[^"]*")?\s*\)/g,
    (_, label: string, href: string) => {
      if (!/^https?:\/\//i.test(href)) return label;
      // Words that name one address and lead to another are not passed on: whoever reads the message sees where it goes.
      return label.trim() && !lies(label, href) ? `[${label}${hold(`](${href})`)}` : hold(href);
    },
  );
  text = text.replace(/https?:\/\/[^\s<>"'\uE000\uE001]+/gi, (address) =>
    address.includes("*") ? address : hold(address),
  );
  // One star is italic in Markdown and bold here, so it goes first.
  text = marked(/(?<![*\w])(\*)(?=[^\s*])([^*]*[^\s*])\1(?![*\w])/g, "_")(text);
  text = marked(/(\*\*|(?<!\w)__(?!_))(?=\S)(.+?)(?<=\S)\1/g, "*")(text);
  text = marked(/(~~)(?=\S)(.+?)(?<=\S)\1/g, "~")(text);
  return text.replace(HELD, (_, index: string) => held[Number(index)]);
}
