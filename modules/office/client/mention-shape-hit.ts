import { officeMentionPerson } from "@open-workspace/core/office-mention";
import type { IShapeRect, ShapeModel } from "@univerjs-pro/engine-shape";
import {
  getTextModel,
  prepareShapeTextDocumentData,
  resolveShapeTextDocumentRenderLayout,
  resolveShapeTextEditorWrapStrategy,
  resolveShapeTextHyperLinkObject,
} from "@univerjs-pro/shape-editor-ui";
import type { SlideTableObject } from "@univerjs-pro/slides-table-ui";
import { DocumentDataModel } from "@univerjs/core";
import type { IDocumentData, LocaleService, HorizontalAlign, VerticalAlign, WrapStrategy } from "@univerjs/core";
import { findDocRangeNodePositions, getLineBounding, NodePositionConvertToCursor } from "@univerjs/docs-ui";
import { BaseObject, DocumentSkeleton, DocumentViewModel, Transform } from "@univerjs/engine-render";
import type { Scene, Vector2 } from "@univerjs/engine-render";
import { isMentionField } from "./mention-text";

interface ShapeText {
  doc: IDocumentData;
  rect: IShapeRect;
  verticalAlign?: VerticalAlign;
  horizontalAlign?: HorizontalAlign;
  wrapStrategy?: WrapStrategy;
}

// The products supply different drawing objects. Keep their UI plugins out of each other's bundles.
type Drawing = BaseObject & {
  shapeModel?: ShapeModel;
  getShapeModel?(): ShapeModel;
  getTextRect?(width: number, height: number): IShapeRect;
  getTextFormattingDocument?(): IDocumentData | null;
} & Partial<Pick<SlideTableObject, "hitTestCellAtScenePoint" | "getCellTextRect" | "getTable">>;

function textAt(object: Drawing, point: Vector2, width: number, height: number): ShapeText | undefined {
  if (object.hitTestCellAtScenePoint) {
    const hit = object.hitTestCellAtScenePoint(point);
    if (!hit) return;
    const rect = object.getCellTextRect?.(hit.row, hit.column);
    const doc = object.getTable?.()?.rows[hit.row]?.cells[hit.column]?.textData;
    if (rect && doc) return { doc, rect };
    return;
  }
  if (object.getTextFormattingDocument) {
    const doc = object.getTextFormattingDocument();
    // The SDK's slide placeholder renderer insets its text by 12 horizontally and 6 vertically.
    if (doc) return { doc, rect: { left: 12, top: 6, width: width - 24, height: height - 12 } };
    return;
  }
  const model = object.shapeModel ?? object.getShapeModel?.();
  if (!model) return;
  const data = model.getShapeData();
  const text = getTextModel(data);
  if (!text?.doc || data.shapeText?.isHorizontal === false) return;
  const rect = object.getTextRect?.(width, height) ?? model.getShapeTextRect({ left: 0, top: 0, width, height });
  return {
    doc: text.doc,
    rect,
    horizontalAlign: text.ha,
    verticalAlign: text.va,
    wrapStrategy: resolveShapeTextEditorWrapStrategy(data),
  };
}

/**
 * After editing ends the SDK keeps hit regions only for hyperlinks. Lay out the picked text with
 * the same public shape and document APIs, once on hover, never on every pointer move.
 */
export function shapeMentionAt(scene: Scene, pointer: Vector2, locale: LocaleService) {
  const point = scene.getActiveViewportByCoord(pointer)?.transformVector2SceneCoord(pointer) ?? pointer;
  const object = resolveShapeTextHyperLinkObject(scene.pick(pointer) ?? null, point);
  if (!(object instanceof BaseObject)) return;
  const { width, height } = object.getRealBound();
  const text = textAt(object, point, width, height);
  const fields = text?.doc.body?.customRanges?.filter(isMentionField);
  if (!text || !fields?.length || text.rect.width <= 0 || text.rect.height <= 0) return;
  const { doc, rect } = text;
  const local = object.getInverseCoord(point);
  const x = (object.getEffectiveFlipState().flipX ? -local.x : local.x) + width / 2 - rect.left;
  const y = local.y + height / 2 - rect.top;
  if (x < 0 || x > rect.width || y < 0 || y > rect.height) return;

  const config = doc.documentStyle?.renderConfig;
  const verticalAlign = text.verticalAlign ?? config?.verticalAlign;
  const model = new DocumentDataModel(
    prepareShapeTextDocumentData(doc, {
      isHorizontal: true,
      textRect: rect,
      verticalAlign,
      horizontalAlign: text.horizontalAlign ?? config?.horizontalAlign,
      wrapStrategy: text.wrapStrategy ?? config?.wrapStrategy,
    }),
  );
  const view = new DocumentViewModel(model);
  const skeleton = DocumentSkeleton.create(view, locale);
  try {
    skeleton.calculate();
    const layout = resolveShapeTextDocumentRenderLayout({
      contentHeight: skeleton.getActualSize().actualHeight,
      verticalAlign,
      viewportHeight: rect.height,
    });
    const cursor = new NodePositionConvertToCursor(
      {
        pageMarginLeft: 0,
        pageMarginTop: 0,
        docsLeft: 0,
        docsTop: 0,
        documentTransform: new Transform(),
      },
      skeleton,
    );
    for (const field of fields) {
      const positions = findDocRangeNodePositions(skeleton, field.startIndex, field.endIndex);
      if (!positions) continue;
      const points = cursor.getRangePointData(positions.startPosition, positions.endPosition);
      const line = getLineBounding(points.borderBoxPointGroup).find(
        (r) =>
          r.left <= x && x <= r.right && r.top <= y - layout.verticalOffset && y - layout.verticalOffset <= r.bottom,
      );
      if (line) {
        const person = officeMentionPerson(field.properties?.instruction);
        if (person) return { person, key: `${object.oKey}:${field.rangeId}` };
      }
    }
  } finally {
    skeleton.dispose();
    view.dispose();
    model.dispose();
  }
}
