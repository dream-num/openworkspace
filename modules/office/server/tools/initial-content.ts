import type { CanvasRowLayout } from "../generate/sheets-ai.ts";
import { BaseError, openBase, populateBase, previewOf as basePreview, reshapeBase } from "./bases.ts";
import type { InitialBase } from "./bases.ts";
import { formatBriefDocument, formatBriefSheet, formatBriefSlides } from "./brief.ts";
import { initializeChecklist } from "./checklist-sheet.ts";
import { kinds } from "./define.ts";
import type { OfficeKind } from "./define.ts";
import { documentFromMarkdown, previewOf as docPreview } from "./docs.ts";
import { withUniver } from "./headless.ts";
import type { HeadlessLicense } from "./headless.ts";
import { styleCanvasSheet } from "./sheet-canvas.ts";
import { openWorkbook, previewOf as sheetPreview, readSheet, writeRows } from "./sheets.ts";
import { addSlides, openPresentation, previewOf as slidePreview } from "./slides.ts";
import type { NewSlide } from "./slides.ts";

/** Build native content on the headless worker before opening Drive's publication transaction. */
export function initialContent(
  license: HeadlessLicense,
  file: { id: string; name: string; kind: OfficeKind },
  input:
    | {
        rows?: unknown[][];
        canvas?: { sheetName: string; layout: CanvasRowLayout; accent: string };
        decimalPlaces?: number;
        text?: string;
        slides?: NewSlide[];
        base?: InitialBase;
        brief?: boolean;
        firstDayChecklist?: false;
      }
    | { firstDayChecklist: true; rows: string[][]; text?: never },
) {
  return withUniver(license, { id: file.id, type: kinds[file.kind] }, async (api) => {
    if (file.kind === "base" && !input.firstDayChecklist && input.base) {
      const base = openBase(api, file.id, file.name, undefined);
      populateBase(base, input.base);
      if (input.brief && file.name !== base.getTables()[0].getName()) {
        // File names may contain characters that are not valid in a table name.
        try {
          reshapeBase(base, "rename_table", { name: file.name });
        } catch (error) {
          if (!(error instanceof BaseError)) throw error;
        }
      }
      return { snapshot: base.save(), preview: basePreview(base) };
    }
    if (file.kind === "sheet") {
      const workbook = openWorkbook(api, file.id, file.name, undefined);
      if (!input.firstDayChecklist && input.canvas) {
        const { sheetName, layout, accent } = input.canvas;
        const first = workbook.getSheets()[0];
        if (first.getSheetName() !== sheetName) first.setName(sheetName);
        await writeRows(api, workbook, sheetName, "A1", layout.rows);
        styleCanvasSheet(workbook, sheetName, layout, accent);
        return { snapshot: workbook.save(), preview: sheetPreview(workbook), view: readSheet(workbook) };
      }
      if (input.firstDayChecklist) await initializeChecklist(api, workbook, input.rows);
      else await writeRows(api, workbook, undefined, "A1", input.rows);
      const snapshot = workbook.save();
      if (!input.firstDayChecklist && input.brief) formatBriefSheet(snapshot);
      if (!input.firstDayChecklist && input.decimalPlaces !== undefined) {
        const pattern = "#,##0" + (input.decimalPlaces ? "." + "0".repeat(input.decimalPlaces) : "");
        const sheet = snapshot.sheets[snapshot.sheetOrder[0]];
        const cells = sheet?.cellData;
        if (cells)
          for (const row of Object.keys(cells)) {
            const values = cells[Number(row)];
            for (const column of Object.keys(values)) {
              const cell = values[Number(column)];
              if (!cell || (!cell.f && typeof cell.v !== "number")) continue;
              const style = typeof cell.s === "string" ? snapshot.styles[cell.s] : cell.s;
              cell.s = { ...style, n: { pattern } };
            }
          }
      }
      return { snapshot, preview: sheetPreview(workbook) };
    }
    if (file.kind === "slide" && !input.firstDayChecklist && input.slides) {
      const presentation = openPresentation(api, file.id, file.name, undefined);
      await addSlides(api, presentation, input.slides);
      const snapshot = presentation.save();
      if (input.brief) formatBriefSlides(snapshot, input.slides);
      return { snapshot, preview: slidePreview(presentation) };
    }
    const text = String(input.text);
    // A brief may begin with its exact title as plain text. Use the same
    // native heading as a marked title without changing ordinary prose.
    const titled =
      !input.firstDayChecklist && input.brief && file.kind === "doc" && text.split(/\r?\n/, 1)[0] === file.name;
    const snapshot = (
      await documentFromMarkdown(api, file.id, file.name, titled ? "# " + text : text, file.kind === "smartdoc")
    ).save();
    if (!input.firstDayChecklist && input.brief) formatBriefDocument(snapshot);
    return { snapshot, preview: docPreview(snapshot) };
  });
}
