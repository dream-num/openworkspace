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
