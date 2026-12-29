import { displayNumber } from "@open-workspace/client-core/localization";
import { useGridColumnDrag } from "@open-workspace/client-core/ui/DataGrid";
import type { GridDragPreview as Preview } from "@open-workspace/client-core/ui/DataGrid";
import type { WorkView } from "@open-workspace/core/projects";
import { useImperativeHandle, useState } from "react";
import type { RefObject } from "react";
import { createPortal } from "react-dom";
import type { Work } from "./use-work";
import type { useColumnLayout } from "./WorkColumns";
import { moveColumn } from "./WorkFields";

type Layout = ReturnType<typeof useColumnLayout>;
type Paint = (preview?: Preview) => void;
export function useColumnDrag(
  w: Work,
  columns: WorkView["columns"],
  grid: Layout,
  table: RefObject<HTMLDivElement | null>,
) {
  const drag = useGridColumnDrag(
    grid,
    table,
    JSON.stringify([w.view.id, columns]),
    (from, to) => w.update({ columns: moveColumn(columns, from, to) }),
    { exclude: ".pw-column-menu, .pw-resize", touch: ".pw-column-grip" },
  );
  return { ...drag, overlay: <ColumnPreview ref={drag.paint} w={w} grid={grid} /> };
}
// Only this layer updates during a gesture, even in a view with a hundred headings.
function ColumnPreview({ ref, w, grid }: { ref: RefObject<Paint | null>; w: Work; grid: Layout }) {
  const [preview, show] = useState<Preview>();
  useImperativeHandle(ref, () => show, []);
  const cell = preview && grid.cells[preview.from];
  if (!preview || !cell) return null;
  return createPortal(
    <div className="pw-column-drag" aria-hidden>
      <div className="pw-column-source" style={{ insetInlineStart: preview.start, width: preview.width }} />
      {preview.from !== preview.to && <div className="pw-column-line" style={{ insetInlineStart: preview.line }} />}
      <div
        className="pw-column-float"
        style={{
          left: `clamp(min(108px, 50%), ${preview.x}px, max(50%, 100% - 108px))`,
          top: `min(${preview.y + 16}px, 100% - 40px)`,
        }}
      >
        <cell.Icon size={16} />
        <bdi>{w.model.names.get(cell.field)}</bdi>
        <span>
          {displayNumber(preview.to + 1)} / {displayNumber(grid.cells.length)}
        </span>
      </div>
    </div>,
    preview.host.parentElement!,
  );
}
