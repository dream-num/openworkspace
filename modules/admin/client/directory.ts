import { CONTEXT_MAX_BYTES } from "@open-workspace/core/surface";

export interface Destination {
  path: string[];
  href: string;
  modules?: string[];
  keys?: readonly string[];
  aliases?: string;
}

const encoder = new TextEncoder();
const size = (value: unknown) => encoder.encode(JSON.stringify(value)).length;
const budget = CONTEXT_MAX_BYTES / 2;

const isTab = (row: Destination) => row.href.split("/").length > 4;

function priority(row: Destination) {
  // A page that manages a setting from another module or section is as
  // important as a tab. Without its mapping, the generic module form wins.
  if (row.aliases) return isTab(row) ? 3 : 2;
  return isTab(row) ? 1 : 0;
}

export function directoryForSecretary(rows: Destination[]) {
  if (size(rows) <= budget) return rows;

  // Keep the menu before adding setting-to-tab links. A large page must not
  // discard the more precise routes of unrelated modules.
  let compact: Destination[] = rows.map(({ path, href, modules, aliases }) => ({ path, href, modules, aliases }));
  let remaining = budget - size(compact);
  if (remaining < 0) {
    compact = compact.filter((row) => row.aliases || row.modules || !isTab(row));
    remaining = budget - size(compact);
    if (remaining < 0) return undefined;
  }

  const keysByHref = new Map(rows.map((row) => [row.href, row.keys]));
  for (const row of [...compact].sort((a, b) => priority(b) - priority(a))) {
    const keys = keysByHref.get(row.href);
    if (!keys?.length) continue;
    // The appended property starts with a comma in place of the opening brace.
    const cost = size({ keys }) - 1;
    if (cost > remaining) continue;
    row.keys = keys;
    remaining -= cost;
  }
  return compact;
}
