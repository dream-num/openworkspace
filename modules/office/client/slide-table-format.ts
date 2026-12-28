import { SlideTableBorderDashEnum, SlideTableModelService, UpdateSlideTableCommand } from "@univerjs-pro/slides-table";
import {
  buildSlideTableBackgroundColorPatch,
  buildSlideTableBorderStylePatch,
  buildSlideTableFontFamilyPatch,
  buildSlideTableFontSizePatch,
  buildSlideTableTextAlignPatch,
  buildSlideTableTextColorPatch,
  buildSlideTableTextStylePatch,
  getSlideTableSelectionContext,
  resolveSlideTableSelectionValues,
  SlideTableSelectionService,
} from "@univerjs-pro/slides-table-ui";
import { HorizontalAlign, VerticalAlign } from "@univerjs/core";
import type { Injector } from "@univerjs/core";
import type { LineDash } from "./line-tools";
import type { SlideSession, TextFormat } from "./slide";

type TableStyle = TextFormat & { fill?: string; stroke?: string; width?: number; dash?: LineDash };

const dashStyles = {
  solid: SlideTableBorderDashEnum.Solid,
  dash: SlideTableBorderDashEnum.Dash,
  dot: SlideTableBorderDashEnum.Dot,
};

/** A selected table without a cell range owns the whole grid. Text editing still uses the live document range. */
export function selectedTable(injector: Injector, unitId: string, tableId: string) {
  const table = injector.get(SlideTableModelService).getTable(unitId, tableId);
  if (!table) return;
  const selection = injector.get(SlideTableSelectionService).getSelection();
  const current = getSlideTableSelectionContext(selection);
  const range =
    current?.unitId === unitId && current.tableId === tableId && selection?.kind !== "table"
      ? current.range
      : { startRow: 0, endRow: table.rows.length - 1, startColumn: 0, endColumn: table.columns.length - 1 };
  return {
    read() {
      const values = resolveSlideTableSelectionValues(table, range);
      return {
        font: values.fontFamily,
        size: values.fontSize,
        textColor: values.textColor,
        bold: values.bold,
        italic: values.italic,
        underline: values.underline,
        strikethrough: values.strike,
        fill: values.backgroundColor,
        stroke: values.borderColor,
        width: values.borderWidth,
        dash: values.borderDash,
      };
    },
    apply(session: SlideSession, style: TableStyle) {
      const patch = () => {
        if (style.fill) return buildSlideTableBackgroundColorPatch(table, range, style.fill);
        if (style.stroke) return buildSlideTableBorderStylePatch(table, range, { color: style.stroke });
        if (style.width) return buildSlideTableBorderStylePatch(table, range, { width: style.width });
        if (style.dash) return buildSlideTableBorderStylePatch(table, range, { dash: dashStyles[style.dash] });
        if (style.font) return buildSlideTableFontFamilyPatch(table, range, style.font);
        if (style.size) return buildSlideTableFontSizePatch(table, range, style.size);
        if (style.color) return buildSlideTableTextColorPatch(table, range, style.color);
        if (style.align) {
          const horizontal = {
            left: HorizontalAlign.LEFT,
            center: HorizontalAlign.CENTER,
            right: HorizontalAlign.RIGHT,
          };
          return buildSlideTableTextAlignPatch(table, range, { axis: "horizontal", value: horizontal[style.align] });
        }
        if (style.valign) {
          const vertical = { top: VerticalAlign.TOP, middle: VerticalAlign.MIDDLE, bottom: VerticalAlign.BOTTOM };
          return buildSlideTableTextAlignPatch(table, range, { axis: "vertical", value: vertical[style.valign] });
        }
        const text: Record<string, unknown> = {};
        if (style.bold !== undefined) text.bl = Number(style.bold);
        if (style.italic !== undefined) text.it = Number(style.italic);
        if (style.underline !== undefined) text.ul = { s: Number(style.underline) };
        if (style.strikethrough !== undefined) text.st = { s: Number(style.strikethrough) };
        return buildSlideTableTextStylePatch(table, range, text);
      };
      return session.commands.execute(UpdateSlideTableCommand.id, { unitId, tableId, patch: patch() });
    },
  };
}
