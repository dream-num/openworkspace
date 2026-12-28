import { readCard } from "@open-workspace/client-core/people/directory";
import { PersonCard } from "@open-workspace/client-core/people/PersonCard";
import type { RichPersonCard } from "@open-workspace/client-core/people/PersonCard";
import { officeMentionPerson } from "@open-workspace/core/office-mention";
import {
  CommandType,
  CustomRangeType,
  ICommandService,
  IUniverInstanceService,
  LifecycleService,
  LifecycleStages,
  LocaleService,
  UniverInstanceType,
} from "@univerjs/core";
import type { Workbook, ICustomRange, IDisposable, Injector } from "@univerjs/core";
import { DocCanvasPopManagerService, DocEventManagerService } from "@univerjs/docs-ui";
import { IRenderManagerService, Vector2 } from "@univerjs/engine-render";
import type { IRender } from "@univerjs/engine-render";
import { getCustomRangePosition, HoverManagerService, SheetCanvasPopManagerService } from "@univerjs/sheets-ui";
import type { IHoverRichTextPosition } from "@univerjs/sheets-ui";
import { ComponentManager, ICanvasPopupService } from "@univerjs/ui";
import { useEffect, useState } from "react";
import { of } from "rxjs";
import { shapeMentionAt } from "./mention-shape-hit";
import { isMentionField } from "./mention-text";

const CARD = "workspace.office.mention-card";
const HOVER_DELAY = 400;

export function watchMentionCards(
  injector: Injector,
  file: string,
  draftPerson?: (editorId: string, range: ICustomRange) => string | undefined,
) {
  const renders = injector.get(IRenderManagerService);
  const docPopups = injector.get(DocCanvasPopManagerService);
  const subscriptions = new Map<string, { unsubscribe(): void }>();
  let popup: IDisposable | undefined;
  let timer: ReturnType<typeof setTimeout> | undefined;
  let canvasTimer: ReturnType<typeof setTimeout> | undefined;
  let owner: string | undefined;
  let hitKey: string | undefined;

  function escape(event: KeyboardEvent) {
    if (event.key === "Escape" && popup) close();
  }
  function close() {
    clearTimeout(canvasTimer);
    dismiss();
  }
  // A delayed dismissal belongs to the old card. The pointer may already be waiting over another name.
  function dismiss() {
    document.removeEventListener("keydown", escape, true);
    clearTimeout(timer);
    owner = undefined;
    hitKey = undefined;
    popup?.dispose();
    popup = undefined;
  }
  function leave(unit: string) {
    if (owner === unit) {
      clearTimeout(timer);
      if (popup) timer = setTimeout(dismiss, 200);
      else dismiss();
    }
  }
  function hover(unit: string, key: string, show: () => IDisposable | null | void, delay = HOVER_DELAY) {
    if (owner === unit && hitKey === key) {
      if (popup) clearTimeout(timer);
      return;
    }
    close();
    owner = unit;
    hitKey = key;
    function open() {
      popup = show() ?? undefined;
      if (popup) document.addEventListener("keydown", escape, true);
      else close();
    }
    if (delay) timer = setTimeout(open, delay);
    else open();
  }

  function Card({ popup }: { popup: { extraProps: { person: string } } }) {
    const { person } = popup.extraProps;
    const [card, setCard] = useState<RichPersonCard>();
    useEffect(() => {
      let live = true;
      void readCard(person).then((found) => {
        if (live) setCard(found);
      });
      return () => {
        live = false;
      };
    }, [person]);
    return card ? (
      // oxlint-disable-next-line jsx-a11y/no-noninteractive-element-interactions -- Keep the SDK hover card open while the pointer or focus is inside it.
      <div
        // oxlint-disable-next-line jsx-a11y/prefer-tag-over-role -- The editor SDK owns the anchored person card popup and its lifetime.
        role="dialog"
        aria-label={card.name}
        className="office-mention-card"
        tabIndex={-1}
        onMouseEnter={() => clearTimeout(timer)}
        onMouseLeave={dismiss}
        onFocus={() => clearTimeout(timer)}
      >
        <PersonCard card={card} />
      </div>
    ) : null;
  }
  const registration = injector.get(ComponentManager).register(CARD, Card);
  const options = (person: string) => ({
    componentKey: CARD,
    direction: "vertical" as const,
    extraProps: { person },
    onClickOutside: close,
  });

  function fieldPerson(range: ICustomRange | null | void) {
    if (range && isMentionField(range)) return officeMentionPerson(range.properties?.instruction);
  }
  function listen(render: IRender) {
    if (render.type !== UniverInstanceType.UNIVER_DOC || render.isThumbNail) return;
    const unit = render.unitId;
    const subscription = render.with(DocEventManagerService).hoverCustomRanges$.subscribe((ranges) => {
      for (const { range, segmentId } of ranges) {
        const person = range.rangeType === CustomRangeType.MENTION ? draftPerson?.(unit, range) : fieldPerson(range);
        if (!person) continue;
        hover(unit, `${segmentId}:${range.rangeId}`, () =>
          docPopups.attachPopupToRange(
            { startOffset: range.startIndex, endOffset: range.endIndex + 1, collapsed: false, segmentId },
            options(person),
            unit,
          ),
        );
        return;
      }
      leave(unit);
    });
    subscriptions.get(unit)?.unsubscribe();
    subscriptions.set(unit, subscription);
  }
  // The SDK registers document hover events on the render units at the Rendered stage.
  let stopped = false;
  let created: { unsubscribe(): void } | undefined;
  void injector
    .get(LifecycleService)
    .onStage(LifecycleStages.Rendered)
    .then(() => {
      if (stopped) return;
      for (const render of renders.getRenderAll().values()) listen(render);
      created = renders.created$.subscribe(listen);
    });
  const disposed = renders.disposed$.subscribe((unit) => {
    subscriptions.get(unit)?.unsubscribe();
    subscriptions.delete(unit);
    if (unit === owner) close();
  });
  const render = renders.getRenderUnitById(file);
  const workbook = injector.get(IUniverInstanceService).getUnit<Workbook>(file, UniverInstanceType.UNIVER_SHEET);
  const canvas = render?.engine.getCanvasElement();
  const surface = `${file}:canvas`;
  // The hover service accounts for text overflowing into a neighboring cell. Geometry for a FIELD
  // is only needed when the pointer settles, especially in sheets with many overflowing cells.
  let cell: IHoverRichTextPosition | undefined;
  const sheet =
    workbook &&
    injector.get(HoverManagerService).currentRichTextNoDistinct$.subscribe((hit) => {
      cell = hit && hit.unitId === file ? hit : undefined;
    });
  function hoverCell(point: Vector2) {
    if (!cell || !render || !workbook) return false;
    const { row, col, subUnitId } = cell;
    const ranges = workbook.getSheetBySheetId(subUnitId)?.getCell(row, col)?.p?.body?.customRanges;
    if (!ranges?.length) return false;
    const viewport = render.scene.getActiveViewportByCoord(point);
    if (!viewport) return false;
    const scale = render.scene.getAncestorScale();
    const x = point.x / scale.scaleX + viewport.viewportScrollX;
    const y = point.y / scale.scaleY + viewport.viewportScrollY;
    for (const range of ranges) {
      const person = fieldPerson(range);
      if (!person) continue;
      const hit = getCustomRangePosition(injector, file, subUnitId, row, col, range.rangeId);
      if (hit?.rects?.some((r) => r.left <= x && x <= r.right && r.top <= y && y <= r.bottom)) {
        hover(
          surface,
          `${subUnitId}:${row}:${col}:${range.rangeId}`,
          () =>
            injector.get(SheetCanvasPopManagerService).attachPopupToCell(row, col, options(person), file, subUnitId),
          0,
        );
        return true;
      }
    }
    return false;
  }
  const pointer = (event: PointerEvent) => {
    clearTimeout(canvasTimer);
    if (!render || !canvas || event.buttons) {
      close();
      return;
    }
    const { offsetX, offsetY, clientX: left, clientY: top } = event;
    // A closed shape has no document render of its own. Inspect only the object under a resting pointer.
    canvasTimer = setTimeout(() => {
      const point = Vector2.FromArray([offsetX, offsetY]);
      const hit = shapeMentionAt(render.scene, point, injector.get(LocaleService));
      if (!hit) {
        if (!hoverCell(point)) leave(surface);
        return;
      }
      hover(
        surface,
        hit.key,
        () => {
          const popups = injector.get(ICanvasPopupService);
          const id = popups.addPopup({
            ...options(hit.person),
            unitId: file,
            subUnitId: file,
            canvasElement: canvas,
            anchorRect$: of({ left, top, right: left, bottom: top }),
            offset: [0, 10],
          });
          return { dispose: () => popups.removePopup(id) };
        },
        0,
      );
    }, HOVER_DELAY);
  };
  function leaveCanvas() {
    clearTimeout(canvasTimer);
    leave(surface);
    leave(file);
  }
  canvas?.addEventListener("pointermove", pointer, true);
  canvas?.addEventListener("pointerleave", leaveCanvas);
  canvas?.addEventListener("pointerdown", close, true);
  canvas?.addEventListener("wheel", close, { passive: true });
  const edits = injector.get(ICommandService).onCommandExecuted((command) => {
    if (command.type === CommandType.MUTATION) close();
  });
  return () => {
    stopped = true;
    created?.unsubscribe();
    disposed.unsubscribe();
    canvas?.removeEventListener("pointermove", pointer, true);
    canvas?.removeEventListener("pointerleave", leaveCanvas);
    canvas?.removeEventListener("pointerdown", close, true);
    canvas?.removeEventListener("wheel", close);
    edits.dispose();
    sheet?.unsubscribe();
    for (const subscription of subscriptions.values()) subscription.unsubscribe();
    close();
    registration.dispose();
  };
}
