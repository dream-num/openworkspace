import { computedField, isWorkNumber } from "@open-workspace/core/projects";
import type { WorkField, WorkOption } from "@open-workspace/core/projects";
import { isPlainDate } from "@open-workspace/intl/time";

export interface GridArea {
  top: number;
  bottom: number;
  left: number;
  right: number;
}

export function writableCell(key: string, field?: WorkField) {
  return field ? !computedField(field.kind) : ["stage", "priority", "parentTask"].includes(key);
}

export function validInput(field: WorkField, values: string[]) {
  if (!values.length) return !field.required;
  if (values.some((value) => !value.trim() || value.length > 4000)) return false;
  const [first, last] = values;
  switch (field.kind) {
    case "date":
      return isPlainDate(first);
    case "range":
      return isPlainDate(first) && !!last && isPlainDate(last) && first <= last;
    case "number":
    case "percent":
    case "currency":
      return isWorkNumber(first, field.kind);
    case "url":
      return URL.canParse(first) && ["https:", "http:"].includes(new URL(first).protocol);
    default:
      return true;
  }
}

export function formatCell(text: string) {
  return /[\t\r\n"]/.test(text) ? '"' + text.replaceAll('"', '""') + '"' : text;
}

// Spreadsheet clipboards quote multiline cells and escape quotes by doubling them.
export function parseGrid(text: string) {
  const rows: string[][] = [[]];
  let cell = "",
    quoted = false;
  const input = text.replace(/\r\n?/g, "\n").replace(/\n$/, "");
  let count = 1;
  for (let i = 0; i < input.length; i++) {
    const char = input[i];
    if (char === '"' && quoted) {
      if (input[i + 1] === '"') {
        cell += '"';
        i++;
      } else quoted = false;
    } else if (char === '"' && !cell && input.indexOf('"', i + 1) !== -1) quoted = true;
    else if (!quoted && (char === "\n" || char === "\t")) {
      if (++count > 500) return;
      rows[rows.length - 1].push(cell);
      cell = "";
      if (char === "\n") rows.push([]);
    } else cell += char;
  }
  if (quoted) return;
  rows[rows.length - 1].push(cell);
  return rows;
}

export function parseCell(raw: string, field?: WorkField, options?: WorkOption[]) {
  const kind = field?.kind;
  const multiple = kind === "people" || kind === "multiple" || kind === "file" || kind === "relation";
  const cells = !raw ? [] : kind === "range" ? raw.split(" – ") : multiple ? raw.split(", ") : [raw];
  if (kind === "range" && cells.length > 2) return;
  if (!options) return !field || validInput(field, cells) ? cells : undefined;
  if (field?.required && !cells.length) return;
  const values: string[] = [];
  for (const cell of cells) {
    const matches = options.filter((option) => option.name === cell || option.id === cell);
    if (matches.length !== 1 || values.includes(matches[0].id)) return;
    values.push(matches[0].id);
  }
  return values;
}
