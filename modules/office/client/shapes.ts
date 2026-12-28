import {
  AlignCenter,
  AlignLeft,
  AlignRight,
  AlignVerticalJustifyCenter,
  AlignVerticalJustifyEnd,
  AlignVerticalJustifyStart,
  Baseline,
  Bold,
  Italic,
  PaintBucket,
  Pencil,
  Strikethrough,
  Type,
  Underline,
} from "@open-workspace/client-core/ui/icons";
import type { MenuEntry } from "@open-workspace/client-core/ui/menu";
import type { ToolEntry } from "@open-workspace/client-core/ui/Toolbar";
import { ShapeDefaultConfig, ShapeLineDashEnum, ShapeTypeEnum } from "@univerjs-pro/engine-shape";
import type { FShape } from "@univerjs-pro/engine-shape/facade";
import { getTextModel, getTextStyle } from "@univerjs-pro/shape-editor-ui";
import {
  BooleanNumber,
  DrawingTypeEnum,
  FOCUSING_SHAPE_TEXT_EDITOR,
  HorizontalAlign,
  IContextService,
  VerticalAlign,
} from "@univerjs/core";
import type { Injector, Univer } from "@univerjs/core";
import {
  AlignCenterCommand,
  AlignLeftCommand,
  AlignRightCommand,
  SetInlineFormatBoldCommand,
  SetInlineFormatFontFamilyCommand,
  SetInlineFormatFontSizeCommand,
  SetInlineFormatItalicCommand,
  SetInlineFormatStrikethroughCommand,
  SetInlineFormatTextColorCommand,
  SetInlineFormatUnderlineCommand,
} from "@univerjs/docs-ui";
import { IDrawingManagerService } from "@univerjs/drawing";
import { IRenderManagerService } from "@univerjs/engine-render";
import { ICanvasPopupService } from "@univerjs/ui";
import { blocksText, formatTarget } from "./formatting";
import type { FormatKey, FormatTarget } from "./formatting";
import { lineTools } from "./line-tools";
import { colorEntry } from "./NativeMenu";
import type { EditorContext, EditorSession, SelectionFormat } from "./session";
import { fontOptions, sizeOptions } from "./shared";

export function focusedObject(injector: Injector, unitId: string): FormatTarget | undefined {
  const drawings = injector.get(IDrawingManagerService).getFocusDrawings();
  if (!drawings.length || drawings[0].unitId !== unitId) return;
  if (drawings.length !== 1) return "drawing";
  if (drawings[0].drawingType === DrawingTypeEnum.DRAWING_IMAGE) return "image";
  if (drawings[0].drawingType === DrawingTypeEnum.DRAWING_CHART) return "chart";
  return "drawing";
}

/** Docs and Sheets focus drawings independently of the paragraph or cell behind them. */
export function focusedShape(
  injector: Injector,
  unitId: string,
  resolve: (id: string, subUnitId: string) => FShape | null | undefined,
) {
  const selected = injector.get(IDrawingManagerService).getFocusDrawings();
  if (
    selected.length !== 1 ||
    selected[0].unitId !== unitId ||
    selected[0].drawingType !== DrawingTypeEnum.DRAWING_SHAPE
  )
    return;
  const editing = Boolean(injector.get(IContextService).getContextValue(FOCUSING_SHAPE_TEXT_EDITOR));
  const shape = resolve(selected[0].drawingId, selected[0].subUnitId);
  if (shape && !shape.isSmartArt()) return { shape, editing };
}

const alignments = {
  left: HorizontalAlign.LEFT,
  center: HorizontalAlign.CENTER,
  right: HorizontalAlign.RIGHT,
  justify: HorizontalAlign.JUSTIFIED,
};

function readShapeStyle(shape?: FShape, inline?: SelectionFormat) {
  const data = shape?.getShapeData() ?? {};
  const text = getTextStyle(data);
  const model = getTextModel(data);
  const format: SelectionFormat = inline ?? {
    font: text.ff ?? undefined,
    size: text.fs ?? undefined,
    textColor: text.cl?.rgb ?? undefined,
    bold: text.bl === BooleanNumber.TRUE,
    italic: text.it === BooleanNumber.TRUE,
    underline: text.ul?.s === BooleanNumber.TRUE,
    strikethrough: text.st?.s === BooleanNumber.TRUE,
  };
  const horizontal = inline?.align ? alignments[inline.align] : model?.ha;
  return { format, horizontal, vertical: model?.va, fill: data.fill?.color, stroke: data.stroke?.color };
}

/** Both the keyboard and the toolbar resolve the live range at the point of use. */
export function formatShapeText(session: EditorSession, key: FormatKey) {
  const target = session.selectedShape?.();
  if (!target) return;
  const { shape, editing } = target;
  if (editing) {
    const commands = {
      bold: SetInlineFormatBoldCommand,
      italic: SetInlineFormatItalicCommand,
      underline: SetInlineFormatUnderlineCommand,
      strikethrough: SetInlineFormatStrikethroughCommand,
      left: AlignLeftCommand,
      center: AlignCenterCommand,
      right: AlignRightCommand,
    };
    return session.commands.execute(commands[key].id);
  }
  const text = shape.getText();
  const { format } = readShapeStyle(shape);
  switch (key) {
    case "bold":
      return text.setBold(!format.bold);
    case "italic":
      return text.setItalic(!format.italic);
    case "underline":
      return text.setUnderline(!format.underline);
    case "strikethrough":
      return text.setStrikethrough(!format.strikethrough);
    case "left":
      return text.setHorizontalAlign(HorizontalAlign.LEFT);
    case "center":
      return text.setHorizontalAlign(HorizontalAlign.CENTER);
    case "right":
      return text.setHorizontalAlign(HorizontalAlign.RIGHT);
  }
}

/** Read one snapshot per toolbar render. Resolve the live target again when the user commits a change. */
function shapeControls<S extends EditorSession>(session: S) {
  if (!session.selectedShape?.()) return;
  const selected = () => session.selectedShape?.()?.shape;
  // Inline commands operate on the live text range. The Facade applies to the whole shape.
  function apply(command: { id: string }, change: (shape: FShape) => unknown, value: string | number) {
    const target = session.selectedShape?.();
    if (!target) return;
    if (target.editing) return session.commands.execute(command.id, { value });
    return change(target.shape);
  }
  const defaults = ShapeDefaultConfig.shapeText;
  const snapshots = new WeakMap<EditorContext<S>, ReturnType<typeof readShapeStyle>>();
  function style(context: EditorContext<S>) {
    let value = snapshots.get(context);
    if (!value) {
      const target = session.selectedShape?.();
      value = readShapeStyle(target?.shape, target?.editing ? context.format : undefined);
      snapshots.set(context, value);
    }
    return value;
  }
  return {
    font: {
      type: "select",
      id: "tool.font",
      label: "Font family",
      placeholder: "Font",
      options: fontOptions,
      width: 55,
      value: (context) => style(context).format.font ?? defaults.fontFamily,
      run: (_, font) => apply(SetInlineFormatFontFamilyCommand, (shape) => shape.getText().setFontFamily(font), font),
    },
    size: {
      type: "stepper",
      id: "tool.size",
      label: "Font size",
      decrease: "Decrease font size",
      increase: "Increase font size",
      min: 1,
      max: 400,
      value: (context) => style(context).format.size ?? defaults.fontSize,
      run: (_, size) => apply(SetInlineFormatFontSizeCommand, (shape) => shape.getText().setFontSize(size), size),
    },
    bold: {
      type: "button",
      id: "tool.bold",
      shortcut: "Mod+B",
      label: "Bold",
      icon: Bold,
      active: (context) => Boolean(style(context).format.bold),
      run: () => formatShapeText(session, "bold"),
    },
    italic: {
      type: "button",
      id: "tool.italic",
      shortcut: "Mod+I",
      label: "Italic",
      icon: Italic,
      active: (context) => Boolean(style(context).format.italic),
      run: () => formatShapeText(session, "italic"),
    },
    underline: {
      type: "button",
      id: "tool.underline",
      shortcut: "Mod+U",
      label: "Underline",
      icon: Underline,
      active: (context) => Boolean(style(context).format.underline),
      run: () => formatShapeText(session, "underline"),
    },
    strikethrough: {
      type: "button",
      id: "tool.strikethrough",
      shortcut: "Mod+Shift+X",
      label: "Strikethrough",
      icon: Strikethrough,
      active: (context) => Boolean(style(context).format.strikethrough),
      run: () => formatShapeText(session, "strikethrough"),
    },
    color: {
      type: "color",
      id: "tool.color",
      label: "Text color",
      icon: Baseline,
      value: (context) => style(context).format.textColor ?? defaults.color,
      run: (_, color) => apply(SetInlineFormatTextColorCommand, (shape) => shape.getText().setColor(color), color),
    },
    fill: {
      type: "color",
      id: "tool.fill",
      label: "Fill color",
      icon: PaintBucket,
      value: (context) => style(context).fill,
      run: (_, color) => selected()?.setSolidFill(color),
      reset: { label: "Reset", run: () => selected()?.setNoneFill() },
    },
    stroke: {
      type: "color",
      id: "tool.stroke",
      label: "Line color",
      icon: Pencil,
      value: (context) => style(context).stroke,
      run: (_, color) => selected()?.setStrokeColor(color),
    },
    align: {
      type: "menu",
      id: "tool.align",
      label: "Horizontal align",
      icon: AlignLeft,
      arrow: true,
      entries: [
        {
          id: "format.align.left",
          shortcut: "Mod+Shift+L",
          label: "Left",
          icon: AlignLeft,
          checked: (context) => style(context).horizontal === HorizontalAlign.LEFT,
          run: () => formatShapeText(session, "left"),
        },
        {
          id: "format.align.center",
          shortcut: "Mod+Shift+E",
          label: "Center",
          icon: AlignCenter,
          checked: (context) => style(context).horizontal === HorizontalAlign.CENTER,
          run: () => formatShapeText(session, "center"),
        },
        {
          id: "format.align.right",
          shortcut: "Mod+Shift+R",
          label: "Right",
          icon: AlignRight,
          checked: (context) => style(context).horizontal === HorizontalAlign.RIGHT,
          run: () => formatShapeText(session, "right"),
        },
      ],
    },
    valign: {
      type: "menu",
      id: "tool.valign",
      label: "Vertical align",
      icon: AlignVerticalJustifyEnd,
      arrow: true,
      entries: [
        {
          id: "format.align.top",
          label: "Top",
          icon: AlignVerticalJustifyStart,
          checked: (context) => style(context).vertical === VerticalAlign.TOP,
          run: () => selected()?.getText().setVerticalAlign(VerticalAlign.TOP),
        },
        {
          id: "format.align.middle",
          label: "Middle",
          icon: AlignVerticalJustifyCenter,
          checked: (context) => style(context).vertical === VerticalAlign.MIDDLE,
          run: () => selected()?.getText().setVerticalAlign(VerticalAlign.MIDDLE),
        },
        {
          id: "format.align.bottom",
          label: "Bottom",
          icon: AlignVerticalJustifyEnd,
          checked: (context) => style(context).vertical === VerticalAlign.BOTTOM,
          run: () => selected()?.getText().setVerticalAlign(VerticalAlign.BOTTOM),
        },
      ],
    },
  } satisfies Record<string, ToolEntry<EditorContext<S>>>;
}

/** Google Drawings and Slides keep the same groups while selecting a shape and editing its text. */
export function shapeTools<S extends EditorSession>(session: S) {
  const tools = shapeControls(session);
  if (!tools) return;
  const { fill, stroke, font, size, bold, italic, underline, strikethrough, color, align, valign } = tools;
  const dashes = { solid: ShapeLineDashEnum.Solid, dash: ShapeLineDashEnum.Dash, dot: ShapeLineDashEnum.RoundDot };
  const selected = () => session.selectedShape?.()?.shape;
  const lines = lineTools<EditorContext<S>>({
    width: () => selected()?.getShapeData()?.stroke?.width,
    dash: () => {
      const value = selected()?.getShapeData()?.stroke?.dashType ?? ShapeLineDashEnum.Solid;
      if (value === ShapeLineDashEnum.Solid) return "solid";
      if (value === ShapeLineDashEnum.Dash) return "dash";
      if (value === ShapeLineDashEnum.RoundDot || value === ShapeLineDashEnum.SquareDot) return "dot";
    },
    setWidth: (width) => selected()?.setStrokeWidth(width),
    setDash: (dash) => selected()?.setStrokeLineDashType(dashes[dash]),
  });
  return {
    formatting: [
      fill,
      stroke,
      ...lines,
      "separator",
      font,
      "separator",
      size,
      "separator",
      bold,
      italic,
      underline,
      strikethrough,
      color,
    ],
    alignment: [align, valign],
  } satisfies Record<string, ToolEntry<EditorContext<S>>[]>;
}

const needsTextOrCells = () => "selection" as const;

export function blocksRangeAction(session: EditorSession) {
  const target = formatTarget(session);
  return (target === "shape" || blocksText(target)) && ("selection" as const);
}

/** Keep the controls in place when an object covers the last text or cell selection. */
export function rangeTools<S extends EditorSession>(
  session: S,
  tools: ToolEntry<EditorContext<S>>[],
): ToolEntry<EditorContext<S>>[] {
  if (!blocksText(formatTarget(session))) return tools;
  return tools.map((tool) => {
    if (tool === "separator" || tool.id === "tool.comment" || tool.id === "tool.image") return tool;
    // The number field disables itself when the selection has no size.
    if (tool.type === "stepper") return { ...tool, value: () => undefined };
    return { ...tool, blocked: needsTextOrCells };
  });
}

/** Keep the product's SDK Shape submenu and any actions that already handle a shape selection. */
export function shapeFormatEntries<S extends EditorSession & { injector: Injector }>(
  session: S,
  entries: MenuEntry<EditorContext<S>>[],
  keep: string[] = [],
): MenuEntry<EditorContext<S>>[] {
  const controls = shapeControls(session);
  if (!controls) {
    if (!blocksText(formatTarget(session))) return entries;
    const objectActions = [
      "format.shape",
      "format.image",
      "format.chart",
      "format.smart-art",
      "format.slicer",
      "format.options",
    ];
    return entries.map((entry) =>
      entry === "separator" || objectActions.includes(entry.id) ? entry : { ...entry, blocked: needsTextOrCells },
    );
  }
  const { font, size, bold, italic, underline, strikethrough, color, fill, stroke, align, valign } = controls;
  const sizes = sizeOptions.map(({ value }) => ({
    id: `format.size.${value}`,
    label: value,
    literal: true,
    checked: (context: EditorContext<S>) => size.value(context) === Number(value),
    run: (context: EditorContext<S>) => size.run(context, Number(value)),
  }));
  const text = new Map(
    [bold, italic, underline, strikethrough].map((tool) => [tool.id.replace("tool.", "format.text."), tool]),
  );
  const items = entries.map((entry): MenuEntry<EditorContext<S>> => {
    if (entry === "separator" || entry.id === "format.shape" || keep.includes(entry.id)) return entry;
    if (entry.id === "format.text") {
      return {
        id: entry.id,
        label: entry.label,
        children: entry.children?.map((item) => {
          if (item === "separator") return item;
          if (item.id === "format.text.size") return { ...item, children: sizes };
          const tool = text.get(item.id);
          if (tool)
            return { id: item.id, label: tool.label, shortcut: tool.shortcut, checked: tool.active, run: tool.run };
          return { ...item, blocked: needsTextOrCells };
        }),
      };
    }
    if (entry.id === "format.size") return { ...entry, children: sizes };
    if (entry.id === "format.align" || entry.id === "format.alignment") {
      return {
        id: "format.alignment",
        label: "Alignment",
        children: [...align.entries, "separator", ...valign.entries],
      };
    }
    return { ...entry, blocked: needsTextOrCells };
  });
  // The shell applies edit permissions to each format.* command, including menu search results.
  return [
    ...items,
    "separator",
    {
      id: "format.shape.font",
      label: font.label,
      icon: Type,
      children: font.options.map(({ value, label }, index) => ({
        id: `format.shape.font.${index}`,
        label,
        literal: true,
        checked: (context) => font.value(context) === value,
        run: (context) => font.run(context, value),
      })),
    },
    colorEntry(session, "format.shape.color", color),
    colorEntry(session, "format.shape.fill", fill),
    colorEntry(session, "format.shape.stroke", stroke),
  ];
}

export function releaseShapeToolbarHover(univer: Univer, unitId: string) {
  const injector = univer.__getInjector();
  // Closing a color picker can skip pointerleave. Release the hover before Docs clears the
  // selection, or it keeps the old popup and reuses the original shape style on the next click.
  const canvas = injector.get(IRenderManagerService).getRenderUnitById(unitId)?.engine.getCanvasElement();
  const popups = injector.get(ICanvasPopupService);
  function releaseHover() {
    if (!popups.activePopupId) return;
    const active = popups.popups.find(([id]) => id === popups.activePopupId)?.[1];
    if (active?.componentKey === "doc.shape.floating-toolbar") active.onActiveChange?.(false);
  }
  canvas?.addEventListener("pointerdown", releaseHover, true);
  univer.onDispose(() => canvas?.removeEventListener("pointerdown", releaseHover, true));
}

/** The shapes offered in the Insert menus of Sheets, Docs and Slides. The SDK's own panels offer the full set. */
export const shapes = [
  { type: ShapeTypeEnum.Rect, label: "Rectangle" },
  { type: ShapeTypeEnum.RoundRect, label: "Rounded rectangle" },
  { type: ShapeTypeEnum.Ellipse, label: "Ellipse" },
  { type: ShapeTypeEnum.Triangle, label: "Triangle" },
  { type: ShapeTypeEnum.Diamond, label: "Diamond" },
  { type: ShapeTypeEnum.RightArrow, label: "Right arrow" },
  { type: ShapeTypeEnum.Star5, label: "Star" },
  { type: ShapeTypeEnum.Line, label: "Line" },
];
