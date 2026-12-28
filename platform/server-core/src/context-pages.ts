import { textCost, textWindows } from "./model-context.ts";

export const pageBudget = 2400;
// Leave room for the source ticket, the next offset and directory guidance.
const contentBudget = pageBudget - 300;

export const READ_CONTEXT = "read_workspace_context";

export interface ContextPage {
  source: string;
  query?: string;
  offset?: number;
  limit?: number;
  from?: number;
  until?: number;
}

export interface ContextRecord {
  text: string;
  at?: number;
}

interface SkillSummary {
  name: string;
  description: string;
  source?: string;
  tool?: string;
}

/** Directory entries carry a summary, never the instruction body. */
export function* skillRecords(entries: Iterable<SkillSummary>): Generator<ContextRecord> {
  for (const entry of entries) {
    yield {
      text: JSON.stringify({
        ...entry,
        description: Array.from(entry.description.slice(0, 560)).slice(0, 280).join(""),
      }),
    };
  }
}

export type ContextSources = Record<string, (query?: string) => Promise<Iterable<ContextRecord>>>;

function record(row: unknown): ContextRecord {
  const fields = row as Record<string, unknown> | null;
  const at = fields?.at ?? fields?.createdAt ?? fields?.sentAt ?? fields?.startedAt ?? fields?.timestamp;
  const time = typeof at === "string" ? Date.parse(at) : at;
  return {
    text: JSON.stringify(row ?? null),
    ...(typeof time === "number" && Number.isFinite(time) ? { at: time } : {}),
  };
}

/** A replayable source. Serialize only rows actually visited on a page, including one lookahead. */
export function contextRecords(value: unknown): Iterable<ContextRecord> & { length: number } {
  if (typeof value === "string") return [{ text: value }];
  if (Array.isArray(value))
    return {
      length: value.length,
      *[Symbol.iterator]() {
        for (const row of value) yield record(row);
      },
    };
  if (value && typeof value === "object") {
    const fields = value as Record<string, unknown>;
    for (const name of [
      "messages",
      "notifications",
      "results",
      "rows",
      "sampleRows",
      "items",
      "events",
      "segments",
      "files",
      "templates",
      "parts",
      "elements",
      "slides",
      ...(typeof fields.range === "string" ? ["values"] : []),
    ]) {
      const rows = fields[name];
      if (!Array.isArray(rows)) continue;
      const start =
        name === "values" && typeof fields.range === "string" ? /^[A-Z]+([1-9]\d*)/i.exec(fields.range) : undefined;
      return {
        length: rows.length + 1,
        *[Symbol.iterator]() {
          yield record({ ...fields, [name]: { count: rows.length } });
          for (const [index, row] of rows.entries())
            yield record(start ? { row: Number(start[1]) + index, values: row } : row);
        },
      };
    }
  }
  return {
    length: 1,
    *[Symbol.iterator]() {
      yield record(value);
    },
  };
}

/** Escaping a page inside a JSON response can expand control characters and backslashes. */
function* chunks(text: string, limit = 2000): Generator<string> {
  for (const part of textWindows(text, limit)) {
    if (textCost(JSON.stringify(part)) <= contentBudget - 1) yield part;
    else yield* chunks(part, Math.floor(limit / 2));
  }
}

// Search literal text before splitting. A hit may be at the very end of
// a long HTML file, or straddle a page boundary.
function* passages(text: string, pattern?: RegExp) {
  if (!pattern) {
    yield* chunks(text);
    return;
  }
  pattern.lastIndex = 0;
  const first = pattern.exec(text);
  if (!first) return;
  if (text.length <= 2000 && textCost(JSON.stringify(text)) < contentBudget) {
    yield text;
    return;
  }
  let end = 0;
  for (let match: RegExpExecArray | null = first; match; match = pattern.exec(text)) {
    let start = Math.max(end, match.index - 120);
    if (/[\uDC00-\uDFFF]/.test(text[start])) start--;
    end = Math.min(text.length, pattern.lastIndex + 120);
    if (end < text.length && /[\uDC00-\uDFFF]/.test(text[end])) end++;
    yield* chunks(text.slice(start, end));
    pattern.lastIndex = end;
  }
}

/** Only explicitly provided sources. This never resolves arbitrary workspace IDs or executes a capability by name. */
export async function readPage(
  sources: ContextSources,
  input: ContextPage,
): Promise<{ items?: string[]; next?: number; error?: string }> {
  if (!Object.hasOwn(sources, input.source)) return { error: "Unknown context source." };
  // A selected skill is a single instruction document. Filtering its body could hide constraints.
  const query = input.source.startsWith("skill/") ? undefined : input.query?.trim();
  const pattern = query ? new RegExp(query.replace(/[.*+?^$(){}|[\]\\]/g, "\\$&"), "giu") : undefined;
  const records = await sources[input.source](query);
  const offset = input.offset ?? 0;
  const limit = Math.min(20, input.limit ?? 10);
  const items: string[] = [];
  let used = 0;
  let index = 0;
  for (const { text, at } of records) {
    if (input.from !== undefined && (at === undefined || at < input.from)) continue;
    if (input.until !== undefined && (at === undefined || at >= input.until)) continue;
    for (const part of passages(text, pattern)) {
      if (index++ < offset) continue;
      const size = textCost(JSON.stringify(part)) + 1;
      if (items.length >= limit || used + size > contentBudget) return { items, next: offset + items.length };
      items.push(part);
      used += size;
    }
  }
  return { items };
}
