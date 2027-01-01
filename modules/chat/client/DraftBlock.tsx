import { useT } from "@open-workspace/client-core/i18n";
import { FileCode, Table, Trash2 } from "@open-workspace/client-core/ui/icons";
import { useState } from "react";
import type { ReactNode } from "react";
import type { DraftBlockRange } from "./markdown-edit";

export interface BlockControls {
  disabled: boolean;
  widths: (number[] | undefined)[];
  resize(table: number, widths: number[] | undefined): void;
  remove(block: DraftBlockRange): void;
}

// The visible endpoints omit Markdown fences, pipes and any inline marks.
// Selecting just the contents of one cell must not delete the table.
export function selectedDraftBlock(
  root: HTMLElement,
  range: { start: number; end: number },
): DraftBlockRange | undefined {
  if (range.start === range.end) return;
  for (const block of root.querySelectorAll<HTMLElement>(".ch-draft-block")) {
    const leaves = block.querySelectorAll<HTMLElement>("[data-at]");
    if (!leaves.length) continue;
    const first = leaves[0];
    const last = leaves[leaves.length - 1];
    if (range.start !== Number(first.dataset.at) || range.end !== Number(last.dataset.end)) continue;
    if (first.closest("th,td")?.contains(last)) continue;
    const { blockStart, blockEnd, tableIndex } = block.dataset;
    return {
      start: Number(blockStart),
      end: Number(blockEnd),
      table: tableIndex === undefined ? undefined : Number(tableIndex),
    };
  }
}

export function DraftBlock({
  inline,
  block,
  controls,
  children,
}: {
  inline?: boolean;
  block: DraftBlockRange;
  controls: BlockControls;
  children: ReactNode;
}) {
  const t = useT();
  const [selected, setSelected] = useState(false);
  const table = block.table !== undefined;
  const select = table ? t("chat.selectTable") : t("chat.selectCodeBlock");
  const remove = table ? t("chat.deleteTable") : t("chat.deleteCodeBlock");
  const Wrapper = inline ? "span" : "div";
  return (
    <Wrapper
      className="ch-draft-block"
      data-selected={selected || undefined}
      data-block-start={block.start}
      data-block-end={block.end}
      data-table-index={block.table}
    >
      <span className="ch-block-controls" contentEditable={false}>
        <button
          type="button"
          disabled={controls.disabled}
          title={select}
          aria-label={select}
          aria-pressed={selected}
          onClick={(event) => event.currentTarget.focus()}
          onFocus={() => setSelected(true)}
          onBlur={() => setSelected(false)}
          onKeyDown={(event) => {
            event.stopPropagation();
            if (event.nativeEvent.isComposing) return;
            if (event.key === "Backspace" || event.key === "Delete") {
              event.preventDefault();
              if (!event.repeat) controls.remove(block);
            } else if (event.key === "Escape") {
              event.preventDefault();
              event.currentTarget.closest<HTMLElement>(".ch-rich")?.focus();
            }
          }}
        >
          {table ? <Table size={16} /> : <FileCode size={16} />}
        </button>
        <button
          type="button"
          disabled={controls.disabled}
          title={remove}
          aria-label={remove}
          onKeyDown={(event) => event.stopPropagation()}
          onClick={() => controls.remove(block)}
        >
          <Trash2 size={16} />
        </button>
      </span>
      {children}
    </Wrapper>
  );
}
