import type { CanvasRowLayout } from "../generate/sheets-ai.ts";
import type { Workbook } from "./sheets.ts";

export function styleCanvasSheet(workbook: Workbook, sheetName: string, layout: CanvasRowLayout, accent: string) {
  const ws = workbook.getSheetByName(sheetName);
  if (!ws) return;
  ws.getRange(layout.titleRow, 0, 1, layout.width).setFontWeight("bold").setFontSize(14).setBackground("#E8F0FE");
  if (layout.kpiLabelRow !== undefined && layout.kpiValueRow !== undefined && layout.kpiCount > 0) {
    ws.getRange(layout.kpiLabelRow, 0, 1, layout.kpiCount).setFontWeight("bold").setBackground("#F1F3F4");
    ws.getRange(layout.kpiValueRow, 0, 1, layout.kpiCount)
      .setFontWeight("bold")
      .setFontSize(13)
      .setBackground("#F8F9FA");
  }
  for (const row of layout.tableTitleRows) {
    ws.getRange(row, 0, 1, layout.width).setFontWeight("bold");
  }
  for (const header of layout.tableHeaderRows) {
    ws.getRange(header.row, 0, 1, header.columns).setBackground(accent).setFontColor("#FFFFFF").setFontWeight("bold");
  }
  for (let col = 0; col < layout.width; col++) {
    ws.setColumnWidth(col, 148);
  }
}
