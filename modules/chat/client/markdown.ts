// Chat and Markdown have overlapping syntax. Keep old single-star bold, toolbar code and
// rectangular spreadsheet selections on the Chat path. Keep Markdown source intact for editing.
const block =
  /^ {0,3}(?:#{1,6}(?:\s|$)|\x60{3,}[^\x60]|\x60{4}|~{3}|[-*+] +\[[ xX]\]|\+ |>\s*>|\[.+?\]:|(?:[-*_] *){3,}$|=+ *$)/;
const table = /^ {0,3}(?:\|.*\||:?-+:? *\| *:?-+)/;
const inline = /(?:\*\*|~~|(?:^|[^\p{L}\p{N}])__)\S|!\[.*?\]\(|<https?:\/\/|\\[*_`~#]/u;

export function markdownSource(text: string) {
  if (text.includes("\t") && text.includes("\n")) {
    const rows = text.replace(/\n$/, "").split("\n");
    const columns = rows[0].split("\t").length;
    if (columns > 1 && rows.every((row) => row.split("\t").length === columns)) return false;
  }
  let code = false;
  for (const line of text.split("\n")) {
    if (line.trim() === "```") {
      code = !code;
      continue;
    }
    if (code) continue;
    if (block.test(line) || table.test(line) || inline.test(line) || /^(?: {4}\S| +(?:[-*+]|\d+\.) )/.test(line))
      return true;
  }
  // Keep an unfinished bare fence in source mode. Enter on "- item" inside
  // code must insert a newline without continuing the list.
  return code;
}

/** The first line of a table or fence needs Enter before it is a complete block. */
export function continuesMarkdown(text: string) {
  return /^ {0,3}``` *$|^\s*\|.*\S|\S *\| *\S/m.test(text);
}

/** A pipe separates cells unless escaped. Only a table with a delimiter row
 * gets cell-wise formatting, so a pipe in ordinary prose stays ordinary. */
export function selectedCells(text: string, start: number, end: number) {
  if (start === end || !text.includes("|")) return;
  while (start < end && /\s/.test(text[start])) start++;
  while (start < end && /\s/.test(text[end - 1])) end--;
  const delimiter = /^ {0,3}\|?[ \t]*:?-+:?[ \t]*(?:\|[ \t]*:?-+:?[ \t]*)*\|?[ \t]*$/gm;
  for (const match of text.matchAll(delimiter)) {
    if (!match.index || !match[0].includes("|")) continue;
    const header = text.lastIndexOf("\n", match.index - 2) + 1;
    if (header > start) break;
    if (!text.slice(header, match.index).includes("|")) continue;
    const cells: { from: number; to: number }[] = [];
    let row = header;
    while (row < end) {
      const next = text.indexOf("\n", row);
      const line = text.slice(row, next < 0 ? text.length : next);
      if (!line.includes("|")) break;
      if (row !== match.index && row + line.length > start) {
        let left = row;
        const add = (right: number) => {
          let from = Math.max(left, start);
          let to = Math.min(right, end);
          while (from < to && /\s/.test(text[from])) from++;
          while (from < to && /\s/.test(text[to - 1])) to--;
          if (from < to) cells.push({ from, to });
          left = right + 1;
        };
        for (const part of line.matchAll(/\\.|[|]/g)) {
          if (part[0] === "|") add(row + part.index);
        }
        add(row + line.length);
      }
      if (row + line.length >= end) return cells;
      row += line.length + 1;
    }
  }
}
