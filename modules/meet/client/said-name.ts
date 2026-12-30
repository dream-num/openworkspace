import type { useT } from "@open-workspace/client-core/i18n";

const SUFFIX = "'s agent";
const BETWEEN = " \u00b7 ";

/**
 * A name as it is said to the reader. The server calls an agent by its name and by whose it is, in English, and that
 * part is said in the reader's language. Every other name stays as it is.
 */
export function saidName(name: string, t: ReturnType<typeof useT>): string {
  if (!name.endsWith(SUFFIX)) return name;
  const whole = name.slice(0, -SUFFIX.length);
  const at = whole.lastIndexOf(BETWEEN);
  if (at <= 0) return name;
  return t("meet.hosting.owner", { name: whole.slice(0, at), owner: whole.slice(at + BETWEEN.length) });
}
