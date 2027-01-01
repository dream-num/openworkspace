import { CONTEXT_MAX_BYTES } from "@open-workspace/core/surface";

export interface Destination {
  path: string[];
  href: string;
  modules?: string[];
  keys?: readonly string[];
  aliases?: string;
}

export function directoryForSecretary(rows: Destination[]) {
  const fits = (items: Destination[]) =>
    new TextEncoder().encode(JSON.stringify(items)).length <= CONTEXT_MAX_BYTES / 2;
  if (fits(rows)) return rows;
  const compact = rows.map(({ path, href, modules, aliases }) => ({ path, href, modules, aliases }));
  if (fits(compact)) return compact;
  const pages = compact.filter((row) => row.aliases || row.modules || row.href.split("/").length <= 4);
  return fits(pages) ? pages : undefined;
}
