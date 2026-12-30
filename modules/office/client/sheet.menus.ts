import { can } from "@open-workspace/client-core/model";
import { sharingHere } from "@open-workspace/client-core/storage";
import {
  AlignCenter,
  AlignHorizontalJustifyCenter,
  AlignLeft,
  AlignRight,
  AlignVerticalJustifyCenter,
  AlignVerticalJustifyEnd,
  AlignVerticalJustifyStart,
  Baseline,
  Bold,
  CalendarDays,
  ChartColumn,
  Clock3,
  DecimalsArrowLeft,
  DecimalsArrowRight,
  DollarSign,
  Grid2X2,
  Hash,
  Italic,
  Link,
  ListFilter,
  Merge,
  MessageSquarePlus,
  PaintBucket,
  PaintRoller,
  Percent,
  Pi,
  Printer,
  Rotate90Ccw,
  Rotate90Cw,
  TextRotationAngleUp,
  Sigma,
  Strikethrough,
  TextClip,
  TextOverflow,
  TextRotateUp,
  TextRotationDown,
  TextRotationNone,
  Type,
  WrapText,
} from "@open-workspace/client-core/ui/icons";
import type { MenuAction, MenuGroup } from "@open-workspace/client-core/ui/menu";
import type { ToolEntry } from "@open-workspace/client-core/ui/Toolbar";
import { WrapStrategy } from "@univerjs/core";
import {
  ClearSelectionContentCommand,
  ClearSelectionFormatCommand,
  CutCommand,
  DeleteRangeMoveLeftConfirmCommand,
  DeleteRangeMoveUpConfirmCommand,
  InsertColAfterCommand,
  InsertColBeforeCommand,
  InsertRangeMoveDownConfirmCommand,
  InsertRangeMoveRightConfirmCommand,
  InsertRowAfterCommand,
  InsertRowBeforeCommand,
  InsertSheetCommand,
  RemoveColConfirmCommand,
  RemoveRowConfirmCommand,
  ResetBackgroundColorCommand,
  ResetRangeTextColorCommand,
  SetRangeBoldCommand,
  SetRangeFontFamilyCommand,
  SetRangeFontSizeCommand,
  SetRangeItalicCommand,
  SetRangeStrickThroughCommand,
  SetRangeTextColorCommand,
  SetRangeUnderlineCommand,
  SetSelectionFrozenCommand,
  SheetPasteFormatCommand,
  SheetPasteValueCommand,
  ToggleGridlinesCommand,
} from "@univerjs/preset-sheets-core";
import { createElement } from "react";
import { ribbonActions, selectionMenu, shapeFormatTabs } from "./SelectionMenu";
import type { EditorContext } from "./session";
import { ShapeGallery } from "./ShapeGallery";
import { blocksRangeAction, rangeTools, shapeFormatEntries, shapeTools } from "./shapes";
import {
  accessibilityEntry,
  commandEntry,
  driveImageEntry,
  exportEntry,
  noExport,
  notificationSettingsEntry,
  commandRun,
  fileMenu,
  findReplace,
  fontOptions,
  fullScreen,
  helpMenu,
  historyTools,
  sizeOptions,
  unavailable,
  undoRedo,
  watermarkMenu,
  zoomMenu,
  zoomTool,
} from "./shared";
import type { CommandRef } from "./shared";
import type { SheetSession } from "./sheet";
import { checkboxValidationRule, defaultDropdownValidationRule } from "./sheet-validation";
import { sheetBorders } from "./SheetBorders";
import { SheetChartDialog } from "./SheetChartDialog";
import { translateEntry } from "./translation-entry";

// The menu structure, order and shortcuts follow Google Sheets as captured on 2026-11-19.
// docs/ui/menus/sheets.md records the decision for every entry.
// Commands of feature plugins are referenced by ID: several packages do not export them.

type Context = EditorContext<SheetSession>;
type Action = MenuAction<Context>;

const range = ({ session }: Context) => session.workbook.getActiveRange();
const sheet = ({ session }: Context) => session.workbook.getActiveSheet();

const numberFormats = [
  { id: "automatic", label: "Automatic", pattern: "General", icon: Hash },
  { id: "text", label: "Plain text", pattern: "@", icon: Type },
  { id: "number", label: "Number", pattern: "#,##0.00", icon: Hash },
  { id: "percent", label: "Percent", pattern: "0.00%", icon: Percent },
  { id: "scientific", label: "Scientific", pattern: "0.00E+00", icon: Pi },
  { id: "currency", label: "Currency", pattern: "$#,##0.00", icon: DollarSign },
  { id: "date", label: "Date", pattern: "yyyy-mm-dd", icon: CalendarDays },
  { id: "time", label: "Time", pattern: "hh:mm:ss", icon: Clock3 },
  { id: "datetime", label: "Date time", pattern: "yyyy-mm-dd hh:mm:ss", icon: CalendarDays },
];
const functions = ["SUM", "AVERAGE", "COUNT", "MAX", "MIN"];
const rotations = [
  { id: "none", label: "None", angle: 0, icon: TextRotationNone },
  { id: "up", label: "Tilt up", angle: 45, icon: TextRotateUp },
  { id: "down", label: "Tilt down", angle: -45, icon: TextRotationDown },
  { id: "rotate-up", label: "Rotate up", angle: 90, icon: Rotate90Ccw },
  { id: "rotate-down", label: "Rotate down", angle: -90, icon: Rotate90Cw },
];

// Commands of the feature plugins, by ID.
const commands = {
  print: "sheet.operation.print-open",
  paintFormat: "sheet.command.set-once-format-painter",
  currency: "sheet.command.numfmt.set.currency",
  percent: "sheet.command.numfmt.set.percent",
  addDecimal: "sheet.command.numfmt.add.decimal.command",
  subtractDecimal: "sheet.command.numfmt.subtract.decimal.command",
  customNumberFormat: "sheet.operation.open.numfmt.panel",
  link: "sheet.operation.insert-hyper-link-toolbar",
  comment: "sheet.operation.show-comment-modal",
  commentPanel: "sheet.operation.toggle-comment-panel",
  note: "sheet.operation.add-note-popup",
  deleteNote: "sheet.command.delete-note",
  chart: "sheet.command.menu-insert-chart",
  pivot: "sheet.operation.open-pivot-table-range-selector-panel",
  pivotChart: "sheet.command.menu-insert-pivot-chart",
  sparkline: "sheet.operation.open-sparkline-selector",
  shape: "sheet.command.menu-insert-shape",
  floatImage: "sheet.command.insert-float-image",
  cellImage: "sheet.command.insert-cell-image",
  table: "sheet.operation.open-table-selector",
  filter: "sheet.command.smart-toggle-filter",
  slicer: "sheet.operation.open-slicer-insert-dialog",
  sortAscending: "sheet.command.sort-range-asc",
  sortDescending: "sheet.command.sort-range-desc",
  sortSheetAscending: "sheet.command.sort-range-asc-ext",
  sortSheetDescending: "sheet.command.sort-range-desc-ext",
  sortCustom: "sheet.command.sort-range-custom",
  validation: "data-validation.operation.open-validation-panel",
  quickValidation: "data-validation.command.insert-quick-rule",
  addValidation: "data-validation.command.addRuleAndOpen",
  conditionalFormatting: "sheet.operation.open.conditional.formatting.panel",
  protection: "sheet-permission.operation.openPanel",
  namedRanges: "sidebar.operation.defined-name",
  groupRows: "sheet.command.outline-selected-rows",
  groupColumns: "sheet.command.outline-selected-columns",
  ungroupRows: "sheet.command.clear-selected-rows-outlines",
  ungroupColumns: "sheet.command.clear-selected-columns-outlines",
  crosshair: "sheet.operation.toggle-crosshair-highlight",
  moreFunctions: "formula-ui.operation.more-functions",
} as const;
// `OpenConditionalFormattingOperator` takes the action as a number: 2 lists the rules of the sheet.
const conditionalFormattingRules = { value: 2 };

const needsCellRange = ({ session }: Context) =>
  blocksRangeAction(session) || (session.workbook.isCellEditing() && ("selection" as const));

/** A selected range supplies the arguments. Never fill the source cells with the result. */
function functionTarget(context: Context) {
  if (needsCellRange(context)) return;
  const active = range(context);
  if (!active) return;
  if (active.getHeight() === 1 && active.getWidth() === 1) return { cell: active };
  const grid = sheet(context);
  const horizontal = active.getHeight() === 1;
  const row = horizontal ? active.getRow() : active.getLastRow() + 1;
  const column = horizontal ? active.getLastColumn() + 1 : active.getColumn();
  if (row >= grid.getMaxRows() || column >= grid.getMaxColumns()) return;
  const cell = grid.getRange(row, column);
  if (cell.isBlank() && !cell.isPartOfMerge()) return { cell, source: active };
}

const needsFunctionTarget = (context: Context) => !functionTarget(context) && ("selection" as const);

const insertFunction = (name: string) => (context: Context) => {
  const target = functionTarget(context);
  if (!target) return false;
  const { cell, source } = target;
  if (source) return cell.setValue(`=${name}(${source.getA1Notation()})`);
  const grid = sheet(context);
  const row = cell.getRow();
  const column = cell.getColumn();
  let start = row;
  // The raw value: `getValue` returns the formatted text for cells with a number format.
  while (start > 0 && typeof grid.getRange(start - 1, column).getRawValue() === "number") start--;
  const argument = start < row ? grid.getRange(start, column, row - start, 1).getA1Notation() : "";
  return cell.setValue(`=${name}(${argument})`);
};

/** Downloads the used range of the active sheet as delimited text, with the values as displayed. */
const delimited = (separator: "," | "\t", extension: string, type: string) => (context: Context) => {
  const rows = sheet(context).getDataRange().getDisplayValues();
  // Tab-separated text has no quoting, so line breaks and tabs inside a cell become spaces, as in Google Sheets.
  const cell = (value: string) =>
    separator === "\t"
      ? value.replace(/[\t\r\n]+/g, " ")
      : /[",\r\n]/.test(value)
        ? `"${value.replace(/"/g, '""')}"`
        : value;
  return context.app.saveAs(
    new Blob([rows.map((row) => row.map(cell).join(separator)).join("\r\n")], { type }),
    extension,
  );
};

// The SDK range commands target rich text while an editor is open and the cell selection otherwise.
const toggles = {
  bold: ({ session }: Context) => session.commands.execute(SetRangeBoldCommand.id),
  italic: ({ session }: Context) => session.commands.execute(SetRangeItalicCommand.id),
  underline: ({ session }: Context) => session.commands.execute(SetRangeUnderlineCommand.id),
  strikethrough: ({ session }: Context) => session.commands.execute(SetRangeStrickThroughCommand.id),
};
const setSize = ({ session }: Context, value: number) =>
  session.commands.execute(SetRangeFontSizeCommand.id, { value });
const align =
  (value: "left" | "center" | "right") =>
  ({ session }: Context) =>
    session.alignRange?.(value);
const valign = (value: "top" | "middle" | "bottom") => (context: Context) =>
  range(context)?.setVerticalAlignment(value) ?? false;
const wrap = (strategy: WrapStrategy) => (context: Context) => range(context)?.setWrapStrategy(strategy) ?? false;
const rotate = (angle: number) => (context: Context) => range(context)?.setTextRotation(angle) ?? false;
const freezeRows = (rows: number) => (context: Context) => sheet(context).setFrozenRows(rows);
const freezeColumns = (columns: number) => (context: Context) => sheet(context).setFrozenColumns(columns);
/**
 * Runs an SDK range-selector dialog command and treats user dismissal (`false`) as a benign cancel
 * instead of surfacing an "action unavailable for selection" error banner.
 */
const openSelector = (session: SheetSession, target: string) =>
  session.commands.has(target)
    ? async ({ session: current }: Context) => {
        await current.commands.execute(target);
      }
    : undefined;
/**
 * Splits the first column of the selection on the separator its text uses, like Google's automatic detection,
 * and writes the parts into the cells to the right. The SDK's own `splitTextToColumns` skips the last row of a
 * range that does not start at row 1, so the split is done here.
 */
const splitText = (context: Context) => {
  const active = range(context);
  if (!active) return false;
  const texts = active.getValues().map((row) => String(row[0] ?? ""));
  const separator = [",", ";", "\t", "|", " "].find((candidate) => texts.some((text) => text.includes(candidate)));
  if (!separator) return false;
  const parts = texts.map((text) => text.split(separator).map((part) => part.trim()));
  const width = Math.max(...parts.map((row) => row.length));
  return sheet(context)
    .getRange(active.getRow(), active.getColumn(), parts.length, width)
    .setValues(parts.map((row) => [...row, ...Array<string>(width - row.length).fill("")]));
};
function needsMergeRange(context: Context) {
  if (needsCellRange(context)) return "selection" as const;
  const cells = range(context);
  return (
    (!cells || (cells.getWidth() === 1 && cells.getHeight() === 1 && !cells.isPartOfMerge())) && ("selection" as const)
  );
}

const merges = [
  {
    id: "all",
    label: "Merge all",
    icon: Merge,
    blocked: (context: Context) => range(context)?.isMerged() && ("selection" as const),
    run: (context: Context) => range(context)?.merge() ?? false,
  },
  {
    id: "vertical",
    label: "Merge vertically",
    icon: AlignVerticalJustifyCenter,
    blocked: (context: Context) => (range(context)?.getHeight() ?? 0) < 2 && ("selection" as const),
    run: (context: Context) => range(context)?.mergeVertically() ?? false,
  },
  {
    id: "horizontal",
    label: "Merge horizontally",
    icon: AlignHorizontalJustifyCenter,
    blocked: (context: Context) => (range(context)?.getWidth() ?? 0) < 2 && ("selection" as const),
    run: (context: Context) => range(context)?.mergeAcross() ?? false,
  },
  {
    id: "none",
    label: "Unmerge",
    icon: Grid2X2,
    blocked: (context: Context) => !range(context)?.isPartOfMerge() && ("selection" as const),
    run: (context: Context) => range(context)?.breakApart() ?? false,
  },
];

export function menus(session: SheetSession): MenuGroup<Context>[] {
  const command = (
    id: string,
    label: string,
    target: CommandRef,
    extra?: Parameters<typeof commandEntry<SheetSession>>[4],
  ) => commandEntry(session, id, label, target, extra);

  const ribbon = ribbonActions(session);
  const edit: MenuGroup<Context> = {
    id: "edit",
    label: "Edit",
    entries: [
      ...undoRedo<SheetSession>(),
      "separator",
      command("edit.cut", "Cut", CutCommand, { shortcut: "Mod+X" }),
      { id: "edit.copy", label: "Copy", shortcut: "Mod+C", run: ({ session }) => session.api.copy() },
      { id: "edit.paste", label: "Paste", shortcut: "Mod+V", run: ({ session }) => session.api.paste() },
      {
        id: "edit.paste-special",
        label: "Paste special",
        blocked: needsCellRange,
        children: [
          command("edit.paste.values", "Values only", SheetPasteValueCommand, { shortcut: "Mod+Shift+V" }),
          command("edit.paste.format", "Format only", SheetPasteFormatCommand, { shortcut: "Mod+Alt+V" }),
          command("edit.paste.width", "Column widths only", "sheet.command.paste-col-width"),
          command("edit.paste.no-borders", "All except borders", "sheet.command.paste-besides-border"),
        ],
      },
      "separator",
      {
        id: "edit.delete",
        label: "Delete",
        blocked: needsCellRange,
        children: [
          command("edit.delete.values", "Values", ClearSelectionContentCommand),
          command("edit.delete.row", "Selected rows", RemoveRowConfirmCommand),
          command("edit.delete.column", "Selected columns", RemoveColConfirmCommand),
          command("edit.delete.shift-up", "Cells and shift up", DeleteRangeMoveUpConfirmCommand),
          command("edit.delete.shift-left", "Cells and shift left", DeleteRangeMoveLeftConfirmCommand),
          command("edit.delete.notes", "Notes", commands.deleteNote),
        ],
      },
      "separator",
      findReplace(session),
    ],
  };

  const view: MenuGroup<Context> = {
    id: "view",
    label: "View",
    entries: [
      ...ribbon("view.print-grid", "sheet.operation.open-print-grid-sidebar"),
      ...ribbon("view.background", "sheet.menu.worksheet-background-image"),
      command("view.shape-objects", "Object list", "sheet.operation.open-shape-object-list-panel"),
      {
        id: "view.show",
        label: "Show",
        children: [
          unavailable("view.show.formula-bar", "Formula bar", "unsupported"),
          command("view.show.gridlines", "Gridlines", ToggleGridlinesCommand, {
            checked: (context) => !sheet(context).hasHiddenGridLines(),
          }),
          unavailable("view.show.formulas", "Formulas", "unsupported", "Mod+`"),
          command("view.show.protected", "Protected ranges", commands.protection, { params: { showDetail: false } }),
          command("view.show.crosshair", "Crosshair highlight", commands.crosshair, {
            checked: ({ session }) => session.api.getCrosshairHighlightEnabled(),
          }),
          ...ribbon("view.show.crosshair-color", commands.crosshair, "Crosshair highlight color"),
        ],
      },
      {
        id: "view.freeze",
        label: "Freeze",
        children: [
          { id: "view.freeze.rows.0", label: "No rows", run: freezeRows(0) },
          { id: "view.freeze.rows.1", label: "1 row", run: freezeRows(1) },
          { id: "view.freeze.rows.2", label: "2 rows", run: freezeRows(2) },
          "separator",
          { id: "view.freeze.columns.0", label: "No columns", run: freezeColumns(0) },
          { id: "view.freeze.columns.1", label: "1 column", run: freezeColumns(1) },
          { id: "view.freeze.columns.2", label: "2 columns", run: freezeColumns(2) },
          "separator",
          command("view.freeze.selection", "Up to current cell", SetSelectionFrozenCommand),
        ],
      },
      {
        id: "view.group",
        label: "Group",
        children: [
          command("view.group.rows", "Group rows", commands.groupRows),
          command("view.group.columns", "Group columns", commands.groupColumns),
          "separator",
          command("view.group.ungroup-rows", "Ungroup rows", commands.ungroupRows),
          command("view.group.ungroup-columns", "Ungroup columns", commands.ungroupColumns),
        ],
      },
      command("view.comments", "Comments", commands.commentPanel),
      watermarkMenu(session),
      "separator",
      zoomMenu<SheetSession>(),
      fullScreen<SheetSession>(),
    ],
  };

  const insert: MenuGroup<Context> = {
    id: "insert",
    label: "Insert",
    entries: [
      {
        id: "insert.cells",
        label: "Cells",
        blocked: needsCellRange,
        children: [
          command("insert.cells.right", "Insert cells and shift right", InsertRangeMoveRightConfirmCommand),
          command("insert.cells.down", "Insert cells and shift down", InsertRangeMoveDownConfirmCommand),
        ],
      },
      {
        id: "insert.rows",
        label: "Rows",
        blocked: needsCellRange,
        children: [
          command("insert.rows.above", "Insert 1 row above", InsertRowBeforeCommand, { params: { value: 1 } }),
          command("insert.rows.below", "Insert 1 row below", InsertRowAfterCommand, { params: { value: 1 } }),
        ],
      },
      {
        id: "insert.columns",
        label: "Columns",
        blocked: needsCellRange,
        children: [
          command("insert.columns.left", "Insert 1 column left", InsertColBeforeCommand, { params: { value: 1 } }),
          command("insert.columns.right", "Insert 1 column right", InsertColAfterCommand, { params: { value: 1 } }),
        ],
      },
      command("insert.sheet", "Sheet", InsertSheetCommand, { shortcut: "Shift+F11" }),
      "separator",
      { id: "insert.table", label: "Tables", reason: "plugin", run: openSelector(session, commands.table) },
      "separator",
      {
        id: "insert.chart",
        label: "Chart",
        reason: "plugin",
        run: session.commands.has(commands.chart)
          ? ({ app, session: current }) =>
              app.openDialog((props) => createElement(SheetChartDialog, { ...props, session: current }))
          : undefined,
      },
      { id: "insert.pivot", label: "Pivot table", reason: "plugin", run: openSelector(session, commands.pivot) },
      {
        id: "insert.pivot-chart",
        label: "Pivot chart",
        children: [
          command("insert.pivot-chart.with-table", "With pivot table", commands.pivotChart, {
            params: { mode: "withPivotTable" },
          }),
          command("insert.pivot-chart.only", "Chart only", commands.pivotChart, { params: { mode: "chartOnly" } }),
        ],
      },
      { id: "insert.sparkline", label: "Sparkline", reason: "plugin", run: openSelector(session, commands.sparkline) },
      {
        id: "insert.image",
        label: "Image",
        children: [
          command("insert.image.cell", "Insert image in cell", commands.cellImage, { blocked: needsCellRange }),
          command("insert.image.float", "Insert image over cells", commands.floatImage),
          driveImageEntry<SheetSession>(async (session, part) => {
            const sheet = session.workbook.getActiveSheet();
            const cell = sheet.getActiveCell();
            const image = await sheet
              .newOverGridImage()
              .setSource(part, session.api.Enum.ImageSourceType.UUID)
              .setColumn(cell?.getColumn() ?? 0)
              .setRow(cell?.getRow() ?? 0)
              .buildAsync();
            return sheet.insertImages([image]);
          }),
        ],
      },
      // Univer's categorized shape gallery covers Google Sheets' drawing insertion.
      {
        id: "insert.drawing",
        label: "Drawing",
        reason: "plugin",
        panel: session.commands.has(commands.shape)
          ? ({ session: current }, close) =>
              createElement(ShapeGallery, {
                injector: current.injector,
                onClose: close,
                onSelect: (shape) =>
                  void current.commands.execute(commands.shape, {
                    value: shape.type,
                    enhanceParams: {
                      endArrow: shape.endArrow,
                      startArrow: shape.startArrow,
                      horizontal: shape.horizontal,
                      vertical: shape.vertical,
                    },
                  }),
              })
          : undefined,
      },
      "separator",
      {
        id: "insert.function",
        label: "Function",
        blocked: needsCellRange,
        children: [
          ...functions.map((name): Action => ({
            id: `insert.function.${name}`,
            label: name,
            literal: true,
            blocked: needsFunctionTarget,
            run: insertFunction(name),
          })),
          "separator" as const,
          // Registered only while the SDK's formula bar offers it.
          command("insert.function.more", "More functions", commands.moreFunctions, { reason: "unsupported" }),
        ],
      },
      command("insert.link", "Link", commands.link, { shortcut: "Mod+K", blocked: needsCellRange }),
      "separator",
      ...ribbon("insert.date", "sheet.menu.quick-date"),
      command("insert.checkbox", "Checkbox", commands.quickValidation, {
        blocked: needsCellRange,
        params: { rule: checkboxValidationRule() },
      }),
      {
        id: "insert.dropdown",
        label: "Dropdown",
        reason: "plugin",
        blocked: needsCellRange,
        run: session.commands.has(commands.addValidation)
          ? ({ session: current }) =>
              current.commands.execute(commands.addValidation, {
                rule: defaultDropdownValidationRule(current.injector),
              })
          : undefined,
      },
      "separator",
      command("insert.comment", "Comment", commands.comment, { shortcut: "Mod+Alt+M", blocked: needsCellRange }),
      command("insert.note", "Note", commands.note, { shortcut: "Shift+F2", blocked: needsCellRange }),
    ],
  };

  const text: Action[] = [
    {
      id: "format.text.bold",
      label: "Bold",
      shortcut: "Mod+B",
      checked: ({ format }) => Boolean(format.bold),
      run: toggles.bold,
    },
    {
      id: "format.text.italic",
      label: "Italic",
      shortcut: "Mod+I",
      checked: ({ format }) => Boolean(format.italic),
      run: toggles.italic,
    },
    {
      id: "format.text.underline",
      label: "Underline",
      shortcut: "Mod+U",
      checked: ({ format }) => Boolean(format.underline),
      run: toggles.underline,
    },
    {
      id: "format.text.strikethrough",
      label: "Strikethrough",
      shortcut: "Mod+Shift+X",
      checked: ({ format }) => Boolean(format.strikethrough),
      run: toggles.strikethrough,
    },
  ];
  const format: MenuGroup<Context> = {
    id: "format",
    label: "Format",
    entries: shapeFormatEntries(session, [
      selectionMenu("format.shape", "Shape", shapeFormatTabs.sheet),
      selectionMenu("format.slicer", "Slicer", "sheets-slicer-ui.ribbon.slicer-format"),
      unavailable("format.theme", "Theme", "unsupported"),
      "separator",
      {
        id: "format.number",
        label: "Number",
        children: [
          ...numberFormats.map(({ id, label, pattern }): Action => ({
            id: `format.number.${id}`,
            label,
            run: (context) => range(context)?.setNumberFormat(pattern) ?? false,
          })),
          "separator" as const,
          command("format.number.custom", "Custom number format", commands.customNumberFormat),
        ],
      },
      { id: "format.text", label: "Text", children: text },
      {
        id: "format.alignment",
        label: "Alignment",
        blocked: needsCellRange,
        children: [
          {
            id: "format.align.left",
            label: "Left",
            shortcut: "Mod+Shift+L",
            checked: ({ format }) => format.align === "left",
            run: align("left"),
          },
          {
            id: "format.align.center",
            label: "Center",
            shortcut: "Mod+Shift+E",
            checked: ({ format }) => format.align === "center",
            run: align("center"),
          },
          {
            id: "format.align.right",
            label: "Right",
            shortcut: "Mod+Shift+R",
            checked: ({ format }) => format.align === "right",
            run: align("right"),
          },
          "separator",
          {
            id: "format.align.top",
            label: "Top",
            checked: ({ format }) => format.valign === "top",
            run: valign("top"),
          },
          {
            id: "format.align.middle",
            label: "Middle",
            checked: ({ format }) => format.valign === "middle",
            run: valign("middle"),
          },
          {
            id: "format.align.bottom",
            label: "Bottom",
            checked: ({ format }) => format.valign === "bottom",
            run: valign("bottom"),
          },
        ],
      },
      {
        id: "format.wrapping",
        label: "Wrapping",
        children: [
          { id: "format.wrap.overflow", label: "Overflow", run: wrap(WrapStrategy.OVERFLOW) },
          {
            id: "format.wrap.wrap",
            label: "Wrap",
            checked: ({ format }) => Boolean(format.wrap),
            run: wrap(WrapStrategy.WRAP),
          },
          ...ribbon("format.wrap.shrink", "sheet.command.set-shrink-to-fit"),
          { id: "format.wrap.clip", label: "Clip", run: wrap(WrapStrategy.CLIP) },
        ],
      },
      {
        id: "format.rotation",
        label: "Rotation",
        children: rotations.map(({ id, label, angle }) => ({ id: `format.rotation.${id}`, label, run: rotate(angle) })),
      },
      "separator",
      {
        id: "format.size",
        label: "Font size",
        children: sizeOptions.map(({ value }) => ({
          id: `format.size.${value}`,
          label: value,
          literal: true,
          checked: ({ format }) => format.size === Number(value),
          run: (context) => setSize(context, Number(value)),
        })),
      },
      {
        id: "format.merge",
        label: "Merge cells",
        blocked: needsMergeRange,
        children: merges.map(({ id, ...item }) => ({ id: `format.merge.${id}`, ...item })),
      },
      "separator",
      {
        id: "format.convert-to-table",
        label: "Convert to table",
        shortcut: "Mod+Alt+T",
        reason: "plugin",
        blocked: ({ session: current }) => (!current.canConvertToTable() ? "selection" : false),
        run: openSelector(session, commands.table),
      },
      ...ribbon("format.data-bar", "sheet.command.add-data-bar-conditional-rule"),
      ...ribbon("format.icon-set", "sheet.command.add-icon-set-conditional-rule"),
      command("format.conditional", "Conditional formatting", commands.conditionalFormatting, {
        params: conditionalFormattingRules,
      }),
      {
        id: "format.alternating",
        label: "Alternating colors",
        reason: "unsupported",
        run: ({ session: current }) => {
          current.alternatingColors.open();
        },
      },
      "separator",
      command("format.clear", "Clear formatting", ClearSelectionFormatCommand, {
        shortcut: "Mod+\\",
        blocked: needsCellRange,
      }),
    ]),
  };

  const data: MenuGroup<Context> = {
    id: "data",
    label: "Data",
    entries: [
      {
        id: "data.sort-sheet",
        label: "Sort sheet",
        children: [
          command("data.sort-sheet.ascending", "Sort sheet A to Z", commands.sortSheetAscending),
          command("data.sort-sheet.descending", "Sort sheet Z to A", commands.sortSheetDescending),
        ],
      },
      {
        id: "data.sort-range",
        label: "Sort range",
        blocked: needsCellRange,
        children: [
          command("data.sort-range.ascending", "Sort range A to Z", commands.sortAscending),
          command("data.sort-range.descending", "Sort range Z to A", commands.sortDescending),
          "separator",
          command("data.sort-range.custom", "Advanced range sorting options", commands.sortCustom),
        ],
      },
      "separator",
      command("data.filter", "Create a filter", commands.filter, {
        labelFor: (context) =>
          sheet(context).getFilter()
            ? { key: "remove", label: "Remove filter" }
            : { key: "create", label: "Create a filter" },
      }),
      ...ribbon("data.filter.clear", "sheet.command.clear-filter-criteria"),
      ...ribbon("data.filter.reapply", "sheet.command.re-calc-filter"),
      unavailable("data.filter-view", "Create filter view", "unsupported"),
      ...ribbon("data.slicer", commands.slicer, "Add a slicer"),
      ...ribbon("data.timeline", "sheet.menu.insert-timeline"),
      "separator",
      command("data.protect", "Protect sheets and ranges", commands.protection, { params: { showDetail: false } }),
      command("data.named-ranges", "Named ranges", commands.namedRanges, { params: { value: "open" } }),
      "separator",
      command("data.validation", "Data validation", commands.validation, { params: {} }),
      { id: "data.split", label: "Split text to columns", blocked: needsCellRange, run: splitText },
    ],
  };

  const tools: MenuGroup<Context> = {
    id: "tools",
    label: "Tools",
    entries: [
      {
        id: "tools.spelling",
        label: "Spelling",
        phone: true,
        blocked: ({ file, server }) => (!server || !sharingHere() ? "offline" : !can(file, "canEdit") && "access"),
        run: ({ session: current }) => current.proofread.open(),
      },
      ...ribbon("tools.calculation", "sheets-formula-ui.operation.calculation-options"),
      notificationSettingsEntry<SheetSession>(),
      translateEntry("sheet", "Translate spreadsheet"),
      accessibilityEntry<SheetSession>(),
    ],
  };

  const downloads: Action[] = [
    // The list and its order are Google Sheets' File › Download.
    exportEntry("Microsoft Excel (.xlsx)", "xlsx"),
    noExport("OpenDocument (.ods)", "ods"),
    // The SDK writes a PDF through the print dialog, where the browser saves the pages as a file.
    { id: "file.download.pdf", label: "PDF (.pdf)", reason: "unsupported", run: commandRun(session, commands.print) },
    noExport("Web Page (.html)", "html"),
    { id: "file.download.csv", label: "Comma Separated Values (.csv)", run: delimited(",", "csv", "text/csv") },
    {
      id: "file.download.tsv",
      label: "Tab Separated Values (.tsv)",
      run: delimited("\t", "tsv", "text/tab-separated-values"),
    },
  ];
  return [
    fileMenu<SheetSession>({ kind: "sheet", downloads, print: commandRun(session, commands.print) }),
    edit,
    view,
    insert,
    format,
    data,
    tools,
    helpMenu(session),
  ];
}

// The order and the entries follow the Google Sheets toolbar. Underline is in the Format menu only, as there.
export function toolbar(session: SheetSession): ToolEntry<Context>[] {
  const borders = sheetBorders(session);
  const run = (target: CommandRef, params?: object) => commandRun(session, target, params);
  const common: ToolEntry<Context>[] = [
    ...historyTools<SheetSession>(),
    { type: "button", id: "tool.print", label: "Print", icon: Printer, run: run(commands.print) },
    {
      type: "button",
      id: "tool.paint-format",
      label: "Paint format",
      icon: PaintRoller,
      blocked: () => blocksRangeAction(session),
      run: run(commands.paintFormat),
    },
    zoomTool<SheetSession>(),
    "separator",
  ];
  const comment: ToolEntry<Context> = {
    type: "button",
    id: "tool.comment",
    label: "Insert comment",
    icon: MessageSquarePlus,
    blocked: needsCellRange,
    run: run(commands.comment),
  };
  const shape = shapeTools(session);
  if (shape) return [...common, ...shape.formatting, "separator", comment, "separator", ...shape.alignment];
  const tools = rangeTools<SheetSession>(session, [
    { type: "button", id: "tool.currency", label: "Format as currency", icon: DollarSign, run: run(commands.currency) },
    { type: "button", id: "tool.percent", label: "Format as percent", icon: Percent, run: run(commands.percent) },
    {
      type: "button",
      id: "tool.decimal.decrease",
      label: "Decrease decimal places",
      icon: DecimalsArrowLeft,
      run: run(commands.subtractDecimal),
    },
    {
      type: "button",
      id: "tool.decimal.increase",
      label: "Increase decimal places",
      icon: DecimalsArrowRight,
      run: run(commands.addDecimal),
    },
    {
      type: "menu",
      id: "tool.number",
      label: "More formats",
      text: "123",
      entries: numberFormats.map(({ label, pattern, icon }, index) => ({
        id: `tool.number.${index}`,
        label,
        icon,
        run: (context: Context) => range(context)?.setNumberFormat(pattern) ?? false,
      })),
    },
    "separator",
    // A cell that names no font shows "Default", as in Google Sheets.
    {
      type: "select",
      id: "tool.font",
      label: "Font family",
      placeholder: "Default",
      options: fontOptions,
      width: 55,
      value: ({ format }) => format.font,
      run: ({ session }, value) => session.commands.execute(SetRangeFontFamilyCommand.id, { value }),
    },
    "separator",
    {
      type: "stepper",
      id: "tool.size",
      label: "Font size",
      decrease: "Decrease font size",
      increase: "Increase font size",
      min: 1,
      max: 400,
      // A cell with no size of its own is drawn at the SDK's default, 11.
      value: ({ format }) => format.size ?? 11,
      run: setSize,
    },
    "separator",
    {
      type: "button",
      id: "tool.bold",
      label: "Bold",
      icon: Bold,
      shortcut: "Mod+B",
      active: ({ format }) => Boolean(format.bold),
      run: toggles.bold,
    },
    {
      type: "button",
      id: "tool.italic",
      label: "Italic",
      icon: Italic,
      shortcut: "Mod+I",
      active: ({ format }) => Boolean(format.italic),
      run: toggles.italic,
    },
    {
      type: "button",
      id: "tool.strikethrough",
      label: "Strikethrough",
      icon: Strikethrough,
      shortcut: "Mod+Shift+X",
      active: ({ format }) => Boolean(format.strikethrough),
      run: toggles.strikethrough,
    },
    {
      type: "color",
      id: "tool.color",
      label: "Text color",
      icon: Baseline,
      value: ({ format }) => format.textColor,
      run: ({ session }, value) => session.commands.execute(SetRangeTextColorCommand.id, { value }),
      reset: { label: "Reset", run: ({ session }) => session.commands.execute(ResetRangeTextColorCommand.id) },
    },
    "separator",
    {
      type: "color",
      id: "tool.fill",
      label: "Fill color",
      icon: PaintBucket,
      value: ({ format }) => format.fillColor,
      run: (context, color) => range(context)?.setBackground(color) ?? false,
      reset: { label: "Reset", run: ({ session }) => session.commands.execute(ResetBackgroundColorCommand.id) },
    },
    {
      type: "menu",
      id: "tool.borders",
      label: "Borders",
      icon: Grid2X2,
      blocked: ({ file }) => (!can(file, "canEdit") ? "access" : !borders && "plugin"),
      panel: (_, close) => borders?.(close),
    },
    {
      type: "menu",
      id: "tool.merge",
      label: "Merge cells",
      icon: Merge,
      blocked: needsMergeRange,
      active: (context) => Boolean(range(context)?.isMerged()),
      primary: (context) => (range(context)?.isMerged() ? range(context)?.breakApart() : range(context)?.merge()),
      entries: merges.map(({ id, ...item }) => ({ id: `tool.merge.${id}`, ...item })),
    },
    "separator",
    {
      type: "menu",
      id: "tool.align",
      label: "Horizontal align",
      icon: AlignLeft,
      arrow: true,
      blocked: needsCellRange,
      entries: [
        { id: "tool.align.left", label: "Left", icon: AlignLeft, run: align("left") },
        { id: "tool.align.center", label: "Center", icon: AlignCenter, run: align("center") },
        { id: "tool.align.right", label: "Right", icon: AlignRight, run: align("right") },
      ],
    },
    {
      type: "menu",
      id: "tool.valign",
      label: "Vertical align",
      icon: AlignVerticalJustifyEnd,
      arrow: true,
      blocked: needsCellRange,
      entries: [
        { id: "tool.valign.top", label: "Top", icon: AlignVerticalJustifyStart, run: valign("top") },
        { id: "tool.valign.middle", label: "Middle", icon: AlignVerticalJustifyCenter, run: valign("middle") },
        { id: "tool.valign.bottom", label: "Bottom", icon: AlignVerticalJustifyEnd, run: valign("bottom") },
      ],
    },
    {
      type: "menu",
      id: "tool.wrap",
      label: "Text wrapping",
      icon: WrapText,
      arrow: true,
      entries: [
        { id: "tool.wrap.overflow", label: "Overflow", icon: TextOverflow, run: wrap(WrapStrategy.OVERFLOW) },
        { id: "tool.wrap.wrap", label: "Wrap", icon: WrapText, run: wrap(WrapStrategy.WRAP) },
        { id: "tool.wrap.clip", label: "Clip", icon: TextClip, run: wrap(WrapStrategy.CLIP) },
      ],
    },
    {
      type: "menu",
      id: "tool.rotation",
      label: "Text rotation",
      icon: TextRotationAngleUp,
      arrow: true,
      entries: rotations.map(({ id, label, angle, icon }) => ({
        id: `tool.rotation.${id}`,
        label,
        icon,
        run: rotate(angle),
      })),
    },
    "separator",
    {
      type: "button",
      id: "tool.link",
      label: "Insert link",
      icon: Link,
      blocked: needsCellRange,
      run: run(commands.link),
    },
    comment,
    {
      type: "button",
      id: "tool.chart",
      label: "Insert chart",
      icon: ChartColumn,
      run: session.commands.has(commands.chart)
        ? ({ app, session: current }) =>
            app.openDialog((props) => createElement(SheetChartDialog, { ...props, session: current }))
        : undefined,
    },
    {
      type: "button",
      id: "tool.filter",
      label: "Create a filter",
      icon: ListFilter,
      active: (context) => Boolean(sheet(context).getFilter()),
      run: run(commands.filter),
    },
    {
      type: "menu",
      id: "tool.functions",
      label: "Functions",
      icon: Sigma,
      entries: functions.map((name) => ({
        id: `tool.functions.${name}`,
        label: name,
        literal: true,
        icon: Sigma,
        blocked: needsFunctionTarget,
        run: insertFunction(name),
      })),
    },
  ]);
  return [...common, ...tools];
}
