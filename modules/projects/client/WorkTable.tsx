import { Menu } from "@base-ui/react/menu";
import { useT } from "@open-workspace/client-core/i18n";
import { errorText } from "@open-workspace/client-core/shell";
import {
  ArrowDown,
  ArrowUp,
  Check,
  ChevronLeft,
  ChevronRight,
  Columns3,
  Copy,
  ExternalLink,
  EyeOff,
  Link,
  ListFilter,
  ListTree,
  Pencil,
  Plus,
  SlidersHorizontal,
  SquareSplitHorizontal,
  Table,
} from "@open-workspace/client-core/ui/icons";
import type { WorkView } from "@open-workspace/core/projects";
import { useRef, useState } from "react";
import type { KeyboardEvent, MouseEvent as ReactMouseEvent, ReactNode } from "react";
import type { ProjectItem } from "./project-sources";
import { taskUrl } from "./TaskHandoff";
import type { Work } from "./use-work";
import { ColumnSettings, FieldsDialog, freezeThrough, moveColumn } from "./WorkFields";
import type { useRange } from "./WorkRange";

// Keep the sorted order of siblings. A visible child whose parent was filtered out
// is a root here. Never fetch or insert a parent just to render a filtered view.
export function outline(w: Work, items: ProjectItem[], folded: Set<string>) {
  const present = new Set(items.filter((item) => item.kind === "task").map((item) => item.id));
  const children = new Map<string, ProjectItem[]>();
  const roots: ProjectItem[] = [];
  for (const item of items) {
    const parent = item.kind === "task" && !w.levels.includes("parentTask") && w.model.rows.get(item.id)?.parentTask;
    if (parent && present.has(parent)) {
      const branch = children.get(parent) ?? [];
      branch.push(item);
      children.set(parent, branch);
    } else roots.push(item);
  }
  const rows: { item: ProjectItem; depth: number; branch: boolean }[] = [];
  const stack = roots.reverse().map((item) => ({ item, depth: 0 }));
  while (stack.length) {
    const { item, depth } = stack.pop()!;
    const branch = item.kind === "task" && children.get(item.id);
    rows.push({ item, depth, branch: !!branch });
    if (branch && !folded.has(item.id)) {
      for (let i = branch.length - 1; i >= 0; i--) stack.push({ item: branch[i], depth: depth + 1 });
    }
  }
  return rows;
}

type Target = { field: string } | { item: ProjectItem; row: number; col?: number };
type Anchor = { target: Target; origin: HTMLElement; getBoundingClientRect(): DOMRect };

// As in Drive, a pointer menu follows the click. Keyboard and overflow actions
// anchor to the control, so they also work without a pointer or on a phone.
export function useTableMenu() {
  const [anchor, set] = useState<Anchor>();
  function launch(event: ReactMouseEvent | KeyboardEvent, target: Target) {
    const node = event.target as HTMLElement;
    if (node.closest("input, textarea, [contenteditable]") || !event.currentTarget.contains(node)) return;
    if ("key" in event && event.key !== "ContextMenu" && !(event.shiftKey && event.key === "F10")) return;
    event.preventDefault();
    const origin =
      node.closest<HTMLElement>(".pw-data, button, a") ?? event.currentTarget.querySelector<HTMLElement>("a, button");
    if (!origin) return;
    const point =
      "clientX" in event && event.type === "contextmenu" && (event.clientX || event.clientY)
        ? new DOMRect(event.clientX, event.clientY, 0, 0)
        : undefined;
    set({
      target,
      origin,
      getBoundingClientRect: () => {
        if (point) return point;
        const rect = origin.getBoundingClientRect();
        return new DOMRect(rect.left, rect.bottom + 4, 0, 0);
      },
    });
  }
  function handlers(target: Target) {
    const open = (e: ReactMouseEvent | KeyboardEvent) => {
      const position = (e.target as Element).closest<HTMLElement>(".pw-data")?.dataset.position;
      launch(e, "item" in target && position ? { ...target, col: Number(position.split("-")[1]) } : target);
    };
    return { onContextMenu: open, onKeyDown: open };
  }
  return { anchor, close: () => set(undefined), launch, handlers };
}

function Action({
  icon,
  children,
  checked,
  shortcut,
  run,
  disabled,
}: {
  icon: ReactNode;
  children: ReactNode;
  checked?: boolean;
  shortcut?: string;
  run(): void;
  disabled?: boolean;
}) {
  return (
    <Menu.Item className="ow-ui-menu-item" disabled={disabled} onClick={run}>
      {icon}
      <span>{children}</span>
      {checked && <Check size={16} />}
      {shortcut && <kbd aria-hidden>{shortcut}</kbd>}
    </Menu.Item>
  );
}

function ColumnCommands({
  w,
  field,
  columns,
  limit,
  select,
  configure,
  edit,
}: {
  w: Work;
  field: string;
  columns: WorkView["columns"];
  limit: number;
  select?: (field: string) => void;
  configure(): void;
  edit(): void;
}) {
  const index = columns.findIndex((c) => c.field === field);
  if (index < 0) return null;

  const frozen = columns.filter((c) => c.pinned).length;
  const grouped = w.model.grouped.includes(field);
  const moves = [
    ["moveToStart", 0, ChevronLeft],
    ["moveEarlier", index - 1, ChevronLeft],
    ["moveLater", index + 1, ChevronRight],
    ["moveToEnd", columns.length - 1, ChevronRight],
  ] as const;
  const { label, update } = w;
  const sort = w.view.sorts.find((s) => s.field === field);
  const rest = w.view.sorts.filter((s) => s.field !== field);
  return (
    <>
      <Action icon={<Table size={18} />} disabled={!select} run={() => select?.(field)}>
        {label("selectColumn")}
      </Action>
      <Menu.Separator className="ow-ui-menu-sep" />
      {[false, true].map((desc) => (
        <Action
          key={String(desc)}
          icon={desc ? <ArrowDown size={18} /> : <ArrowUp size={18} />}
          checked={sort?.desc === desc}
          run={() => update({ sorts: sort?.desc === desc ? rest : [{ field, desc }, ...rest] })}
        >
          {label(desc ? "desc" : "asc")}
        </Action>
      ))}
      {w.model.filterable.some(([id]) => id === field) && (
        <Action icon={<ListFilter size={18} />} run={() => w.showFilters(field)}>
          {label("filterTool")}
        </Action>
      )}
      {grouped && (
        <>
          <Action
            icon={<ListTree size={18} />}
            checked={w.levels.includes(field)}
            disabled={!!w.groupLimit && !w.levels.includes(field)}
            run={() =>
              w.setGroups(w.levels.includes(field) ? w.levels.filter((id) => id !== field) : [...w.levels, field])
            }
          >
            {w.group && !w.levels.includes(field) ? (w.groupLimit ?? label("addSubgroup")) : label("group")}
          </Action>
          <Action
            icon={<Columns3 size={18} />}
            checked={w.view.sliceBy === field}
            run={() => update({ sliceBy: w.view.sliceBy === field ? undefined : field })}
          >
            {label("sliceBy")}
          </Action>
        </>
      )}
      <Menu.Separator className="ow-ui-menu-sep" />
      <Action icon={<SlidersHorizontal size={18} />} run={configure}>
        {label("columnSettings")}
      </Action>
      {w.canEdit && (field === "stage" || w.model.fields.has(field)) && (
        <Action icon={<Pencil size={18} />} run={edit}>
          {label(field === "stage" ? "stages" : "edit")}
        </Action>
      )}
      {index + 1 !== frozen && (
        <Action
          icon={<SquareSplitHorizontal size={18} />}
          run={() => update({ columns: freezeThrough(columns, index + 1) })}
        >
          {label("pin")}
        </Action>
      )}
      {index >= limit && <div className="pw-menu-note">{label("freezeLimited")}</div>}
      {frozen > 0 && (
        <Action icon={<SquareSplitHorizontal size={18} />} run={() => update({ columns: freezeThrough(columns, 0) })}>
          {label("unpinColumn")}
        </Action>
      )}
      <Action
        icon={<EyeOff size={18} />}
        disabled={columns.length < 2}
        run={() => update({ columns: columns.filter((c) => c.field !== field) })}
      >
        {label("hideColumn")}
      </Action>
      <Menu.Separator className="ow-ui-menu-sep" />
      <div className="pw-move-column">
        {moves.map(([key, to, Icon]) => (
          <Menu.Item
            className="ow-ui-menu-item"
            key={key}
            title={label(key)}
            aria-label={label(key)}
            disabled={index === to || to < 0 || to >= columns.length}
            onClick={() => update({ columns: moveColumn(columns, index, to) })}
          >
            <Icon size={18} />
          </Menu.Item>
        ))}
      </div>
    </>
  );
}

export function TableMenu({
  menu,
  w,
  columns,
  limit,
  range,
  open,
  add,
  rename,
}: {
  menu: ReturnType<typeof useTableMenu>;
  w: Work;
  columns: WorkView["columns"];
  limit: number;
  range: ReturnType<typeof useRange>;
  open(item: ProjectItem): void;
  add(id: string): void;
  rename(item: ProjectItem): void;
}) {
  const { anchor, close } = menu;
  const inspecting = useRef(false);
  const [editing, edit] = useState<{ field: string; column: boolean }>();
  const t = useT();
  const { model, label } = w;
  if (editing?.column) return <ColumnSettings field={editing.field} w={w} close={() => edit(undefined)} />;
  if (editing)
    return (
      <FieldsDialog initial={editing.field} w={w} stages={editing.field === "stage"} close={() => edit(undefined)} />
    );
  if (!anchor) return null;
  const target = anchor.target;
  const title = "item" in target ? target.item.title : model.names.get(target.field);
  const copy = (value: string) =>
    void navigator.clipboard.writeText(value).catch((reason) => w.setError(errorText(reason)));
  function commands({ item, row, col }: Extract<Target, { item: ProjectItem }>) {
    const field = col !== undefined && columns[col]?.field;
    const values = field ? model.values(item, field) : [];
    const filterable = field && values.length === 1 && model.filterable.some(([id]) => id === field);
    const active = w.view.filters.find((f) => f.field === field && f.op === "is" && f.value === values[0]);
    return (
      <>
        <Action
          icon={<ExternalLink size={18} />}
          run={() => {
            inspecting.current = true;
            open(item);
          }}
          shortcut="↵"
        >
          {t("projects.summary.openTask")}
        </Action>
        {w.canEdit && item.editable && item.status === "open" && (
          <Action icon={<Pencil size={18} />} run={() => rename(item)} shortcut="F2">
            {label("edit")}
          </Action>
        )}
        {w.canEdit && w.goal.scheduleId && (
          <Action icon={<Plus size={18} />} run={() => add(item.id)}>
            {label("addChild")}
          </Action>
        )}
        <Menu.Separator className="ow-ui-menu-sep" />
        {col !== undefined && (
          <Action icon={<Copy size={18} />} run={() => copy(range.copyText(row, col))}>
            {label("copy")}
          </Action>
        )}
        <Action icon={<Link size={18} />} run={() => copy(taskUrl(w.goal.id, item.id))}>
          {label("link")}
        </Action>
        {filterable && field && (
          <>
            <Menu.Separator className="ow-ui-menu-sep" />
            <Action
              icon={<ListFilter size={18} />}
              checked={!!active}
              run={() =>
                w.update({
                  filters: active
                    ? w.view.filters.filter((f) => f !== active)
                    : [...w.view.filters, { field, op: "is", value: values[0] }],
                })
              }
            >
              {label(active ? "clear" : "addFilter")} ·{" "}
              <bdi>
                {model.names.get(field)} · {range.text(item, field)}
              </bdi>
            </Action>
          </>
        )}
      </>
    );
  }
  return (
    <Menu.Root
      open
      onOpenChange={(value) => {
        if (!value) close();
      }}
    >
      <Menu.Portal>
        <Menu.Positioner
          className="ow-ui-menu-positioner"
          positionMethod="fixed"
          anchor={anchor}
          side="bottom"
          align="start"
          collisionPadding={8}
          collisionAvoidance={{ side: "shift", align: "shift", fallbackAxisSide: "none" }}
        >
          <Menu.Popup
            className="ow-ui-menu pw-menu"
            aria-label={title}
            finalFocus={() => {
              if (!inspecting.current) return anchor.origin;
              inspecting.current = false;
              // A modeless inspector takes focus after the row menu closes.
              return anchor.origin.closest(".pt-schedule")?.querySelector<HTMLElement>(".pw-inspector") ?? false;
            }}
            onContextMenu={(e) => e.preventDefault()}
          >
            <div className="pw-menu-title">
              <bdi>{title}</bdi>
            </div>
            {"item" in target ? (
              commands(target)
            ) : (
              <ColumnCommands
                w={w}
                field={target.field}
                columns={columns}
                limit={limit}
                select={range.selectColumn}
                configure={() => edit({ field: target.field, column: true })}
                edit={() => edit({ field: target.field, column: false })}
              />
            )}
          </Menu.Popup>
        </Menu.Positioner>
      </Menu.Portal>
    </Menu.Root>
  );
}
