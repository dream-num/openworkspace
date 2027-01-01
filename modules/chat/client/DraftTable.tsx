import { useT } from "@open-workspace/client-core/i18n";
import { useRef } from "react";
import type { ReactNode } from "react";

const least = 64;
const most = 960;
const direction = (edge: HTMLElement) => (getComputedStyle(edge).direction === "rtl" ? -1 : 1);
function measure(handle: HTMLElement) {
  return Array.from(handle.closest("tr")!.cells, (cell) => cell.getBoundingClientRect().width);
}

// Freeze the measured grid on first drag so only the chosen column moves.
// Markdown has no column widths. These measurements live with the draft.
export function DraftTable({
  headers,
  chosen,
  setChosen,
  children,
}: {
  headers: { start: number; content: ReactNode }[];
  chosen?: number[];
  setChosen(widths: number[] | undefined): void;
  children: ReactNode;
}) {
  const t = useT();
  const widths = chosen?.length === headers.length ? chosen : undefined;
  const drag = useRef<{ pointer: number; start: number; grid: number[]; direction: number } | undefined>(undefined);
  function resize(grid: number[], column: number, delta: number) {
    const next = grid.slice();
    next[column] = Math.max(least, Math.min(most, grid[column] + delta));
    setChosen(next);
  }
  return (
    <div className="ch-table">
      <table
        style={{
          width: widths ? widths.reduce((a, b) => a + b, 0) + 1 : "100%",
          minWidth: widths ? undefined : 84 * headers.length,
        }}
      >
        <thead>
          <tr>
            {headers.map(({ start, content }, column) => (
              <th key={start} style={{ width: widths?.[column] }}>
                {content}
                <span
                  className="ch-column-grip"
                  contentEditable={false}
                  // oxlint-disable-next-line jsx-a11y/prefer-tag-over-role -- The divider is an adjustable column separator.
                  role="separator"
                  aria-orientation="vertical"
                  aria-label={t("chat.resizeColumn") + " " + (column + 1)}
                  aria-valuemin={least}
                  aria-valuemax={most}
                  aria-valuenow={widths && Math.round(widths[column])}
                  // oxlint-disable-next-line jsx-a11y/no-noninteractive-tabindex -- Arrow keys resize the focused column.
                  tabIndex={0}
                  onPointerDown={(event) => {
                    if (event.button !== 0 || drag.current) return;
                    event.preventDefault();
                    const edge = event.currentTarget;
                    edge.setPointerCapture(event.pointerId);
                    drag.current = {
                      pointer: event.pointerId,
                      start: event.clientX,
                      grid: measure(edge),
                      direction: direction(edge),
                    };
                  }}
                  onPointerMove={(event) => {
                    const current = drag.current;
                    if (current?.pointer === event.pointerId)
                      resize(current.grid, column, (event.clientX - current.start) * current.direction);
                  }}
                  onLostPointerCapture={() => {
                    drag.current = undefined;
                  }}
                  onDoubleClick={() => setChosen(undefined)}
                  onKeyDown={(event) => {
                    event.stopPropagation();
                    const edge = event.currentTarget;
                    const step = direction(edge) * 16;
                    if (event.key === "Enter") setChosen(undefined);
                    else if (event.key === "ArrowLeft" || event.key === "ArrowRight")
                      resize(measure(edge), column, event.key === "ArrowRight" ? step : -step);
                    else return;
                    event.preventDefault();
                  }}
                />
              </th>
            ))}
          </tr>
        </thead>
        <tbody>{children}</tbody>
      </table>
    </div>
  );
}
