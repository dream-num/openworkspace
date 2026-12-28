import { WorkspaceError } from "@open-workspace/core/errors";
import type { copilotMessages } from "./run-messages.ts";

type Translate = Awaited<ReturnType<typeof copilotMessages>>;

export const createOfficeReceipts = () => new Map<string, string | null>();

function column(letters: string) {
  let index = 0;
  for (const letter of letters.toUpperCase()) index = index * 26 + letter.charCodeAt(0) - 64;
  return index;
}

// A generated table can be shifted by one row if the model planned a title
// and then omitted it. Catch totals that include themselves before saving.
function checkTotals(rows: unknown, t: Translate) {
  if (!Array.isArray(rows)) return;
  for (const [r, row] of rows.entries()) {
    if (!Array.isArray(row)) continue;
    for (const [c, cell] of row.entries()) {
      if (typeof cell !== "string" || !cell.startsWith("=")) continue;
      const range =
        /^=\s*(?:SUM|AVERAGE|COUNT|COUNTA|MIN|MAX)\s*\(\s*\$?([A-Z]{1,3})\$?(\d+)\s*:\s*\$?([A-Z]{1,3})\$?(\d+)\s*\)\s*$/i.exec(
          cell,
        );
      if (!range) continue;
      const left = column(range[1]),
        right = column(range[3]);
      const top = Number(range[2]),
        bottom = Number(range[4]);
      if (
        c + 1 >= Math.min(left, right) &&
        c + 1 <= Math.max(left, right) &&
        r + 1 >= Math.min(top, bottom) &&
        r + 1 <= Math.max(top, bottom)
      ) {
        throw new WorkspaceError("invalid_input", t("copilot.output.circular", { row: r + 1, column: c + 1 }), {
          detail: { constraint: "circular_total", row: r + 1, column: c + 1 },
          retryable: false,
        });
      }
    }
  }
}

/** Only retry a content correction for the exact same file or slide. Never infer identity from a title alone. */
export function correctionTarget(capability: string, input: unknown) {
  if (!input || typeof input !== "object") return;
  const { name, kind, folder, id, page } = input as Record<string, unknown>;
  if (capability === "office.document.create" && typeof name === "string" && name.trim() && typeof kind === "string") {
    return JSON.stringify([capability, folder, kind, name.trim()]);
  }
  if (capability === "office.slide.compile" && typeof id === "string" && Number.isSafeInteger(page)) {
    return JSON.stringify([capability, id, page]);
  }
}

/** Reserve each destination within one private answer, including overlapping tool calls. */
export function reserveOfficeOutput(created: Map<string, string>, input: unknown, t: Translate) {
  const { name, kind, folder, rows } = (input ?? {}) as Record<string, unknown>;
  if (typeof name !== "string" || typeof kind !== "string" || !name.trim()) return;
  const key = JSON.stringify([folder, kind, name.trim()]);
  const previous = created.get(key);
  if (previous !== undefined) {
    throw new WorkspaceError(
      "invalid_input",
      previous ? t("copilot.output.exists", { id: previous }) : t("copilot.output.creating"),
    );
  }
  if (kind === "sheet") checkTotals(rows, t);
  created.set(key, "");
  return (id?: string) => {
    if (id) created.set(key, id);
    else created.delete(key);
  };
}
