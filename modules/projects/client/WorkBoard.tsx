import { useLocale, useT } from "@open-workspace/client-core/i18n";
import { displayNumber, displayTimeZone } from "@open-workspace/client-core/localization";
import { displayDateFormatter } from "@open-workspace/client-core/model";
import { composing } from "@open-workspace/client-core/text";
import { Checkbox } from "@open-workspace/client-core/ui/Checkbox";
import {
  ArrowDown,
  ArrowUp,
  CalendarDays,
  Check,
  ChevronDown,
  ChevronRight,
  Ellipsis,
  EyeOff,
  Pencil,
  Plus,
  X,
} from "@open-workspace/client-core/ui/icons";
import { useInputsChanged, focusOnMount } from "@open-workspace/client-core/ui/lifecycle";
import { Popover } from "@open-workspace/client-core/ui/Popover";
import { LocalDateField } from "@open-workspace/client-core/ui/TextField";
import { workColors } from "@open-workspace/core/projects";
import type { WorkOption } from "@open-workspace/core/projects";
import { addDays, calendarDays } from "@open-workspace/intl/time";
import { useLayoutEffect, useEffect, useRef, useState } from "react";
import type { DragEvent, KeyboardEvent } from "react";
import type { ProjectItem } from "./project-sources";
import { stateOf } from "./ProjectMonth";
import { RulesDialog } from "./ProjectProgress";
import type { Work } from "./use-work";
import { Cell } from "./WorkCells";
import { columnsOf } from "./WorkFields";
import { Summary } from "./WorkOptions";

export function groups(w: Work, items: ProjectItem[], board = false, group = w.group) {
  const { model, label } = w;
  const entries = model.options.get(group) ?? [];
  const other: WorkOption = { id: "", name: label("ungrouped"), color: "slate" };
  const columns = new Map([other, ...entries].map((entry) => [entry.id, { ...entry, items: [] as ProjectItem[] }]));
  for (const item of items) {
    const [id] = model.values(item, group);
    (columns.get(id) ?? columns.get(""))!.items.push(item);
  }
  return [...columns.values()].filter(
    (c) =>
      (group !== w.group || !w.view.hidden.includes(c.id)) &&
      (c.items.length ||
        (board &&
          !!c.id &&
          group !== "parentTask" &&
          (!model.relative.has(group) || [...model.relative.get(group)!.values()].includes(c.id)) &&
          group !== "owner" &&
          (group !== "state" || ["open", "done"].includes(c.id))) ||
        (board && group === "owner" && model.people.has(c.id))),
  );
}

export function SelectItem({ w, item }: { w: Work; item: ProjectItem }) {
  if (item.kind !== "task" || !w.canEdit) return null;
  return (
    <Checkbox
      checked={w.selected.includes(item.id)}
      aria-label={w.label("select") + " · " + item.title}
      onChange={(event) =>
        w.select(event.target.checked ? [...w.selected, item.id] : w.selected.filter((id) => id !== item.id))
      }
    />
  );
}

export function Complete({ w, item }: { w: Work; item: ProjectItem }) {
  const done = item.status === "done";
  const children = w.model.progress.get(item.id);
  const description =
    children && w.label("children") + " · " + displayNumber(children.done) + "/" + displayNumber(children.total);
  // Completing the last child never changes the parent's own task state.
  const icon = done ? (
    <Check size={14} />
  ) : (
    children &&
    children.done > 0 &&
    item.status === "open" && (
      <svg aria-hidden="true" className="pw-subtask-arc" viewBox="0 0 12 12">
        <circle
          cx="6"
          cy="6"
          r="4.75"
          fill="none"
          stroke="currentColor"
          strokeWidth="2"
          pathLength={children.total}
          strokeDasharray={children.done + " " + children.total}
        />
      </svg>
    )
  );
  return item.editable && w.canEdit && (done || item.status === "open") ? (
    <button
      type="button"
      className="pw-ring"
      aria-label={w.label(done ? "reopen" : "complete") + " · " + item.title}
      title={description}
      disabled={w.busy}
      onClick={() => void w.complete(item)}
    >
      {icon}
    </button>
  ) : (
    <span className="pw-ring" title={description}>
      {icon}
    </span>
  );
}

export function QuickTask({
  w,
  destination,
  before,
  adding,
  set,
  parent,
  lane,
}: {
  w: Work;
  parent?: string;
  lane?: string;
  destination: string;
  before?: string;
  adding: boolean;
  set(value: boolean): void;
}) {
  const input = useRef<HTMLInputElement>(null);
  const [title, change] = useState("");
  const close = () => {
    set(false);
    change("");
  };
  async function submit(again: boolean) {
    if (!title.trim() || w.busy) return;
    if (!(await w.create(title.trim(), destination, before, parent, lane))) return;
    if (!again) return close();
    change("");
    requestAnimationFrame(() => {
      input.current?.focus({ preventScroll: true });
      input.current?.scrollIntoView({ block: "nearest", inline: "nearest" });
    });
  }
  useLayoutEffect(() => {
    if (adding) input.current?.focus();
  }, [adding]);
  return adding ? (
    <form
      className="pw-new"
      onSubmit={(e) => {
        e.preventDefault();
        void submit(false);
      }}
    >
      <input
        ref={input}
        value={title}
        placeholder={w.label("title")}
        aria-label={w.label("title")}
        readOnly={w.busy}
        onKeyDown={(e) => {
          if (composing(e)) return;
          if (e.key === "Escape") {
            e.preventDefault();
            close();
          }
          if (e.key === "Enter") {
            e.preventDefault();
            if (title.trim()) void submit(true);
            else close();
          }
        }}
        onChange={(e) => change(e.target.value)}
      />
      <div className="pw-inline">
        <button type="submit" className="psect-primary" disabled={w.busy || !title.trim()}>
          {w.label("addTask")}
        </button>
        <button type="button" aria-label={w.label("cancel")} onClick={close}>
          <X size={16} />
        </button>
      </div>
    </form>
  ) : (
    <button type="button" className="pw-add" onClick={() => set(true)}>
      <Plus size={16} />
      {w.label("addTask")}
    </button>
  );
}

function CardDate({ w, item, date }: { w: Work; item: ProjectItem; date(value: number): string }) {
  const t = useT();
  const [open, show] = useState(false);
  const [draft, set] = useState("");
  const due = item.due ?? item.start;
  const today = calendarDays(item.dueZone ?? displayTimeZone()).today;
  const name = t("projects.links.deadline");
  const trigger = (
    <>
      <CalendarDays size={14} />
      {due !== undefined && <span>{item.dueDate === today ? t("projects.month.today") : date(due)}</span>}
    </>
  );
  if (!w.canEdit || !item.editable || item.status !== "open") {
    return due === undefined ? null : <span className="pw-inline pw-date">{trigger}</span>;
  }
  async function save(value: string) {
    if (value === (item.dueDate ?? "") || (await w.edit(item, { due: value || null }))) show(false);
  }
  return (
    <Popover
      open={open}
      hasUnsavedChanges={draft !== (item.dueDate ?? "")}
      onOpenChange={(next) => {
        set(item.dueDate ?? "");
        show(next);
      }}
      triggerClassName="pw-date"
      triggerLabel={name + " · " + item.title + (item.dueDate ? " · " + item.dueDate : "")}
      trigger={trigger}
    >
      <div className="pw-popup psect-dialog pw-stack">
        <label>
          {name}
          <LocalDateField type="date" value={draft} onChange={(e) => set(e.target.value)} />
        </label>
        <div className="pw-inline pw-wrap">
          <button type="button" disabled={w.busy} onClick={() => void save(today)}>
            {t("projects.month.today")}
          </button>
          <button type="button" disabled={w.busy} onClick={() => void save(addDays(today, 1))}>
            {t("projects.plan.tomorrow")}
          </button>
          {item.dueDate && (
            <button type="button" disabled={w.busy} onClick={() => void save("")}>
              {w.label("clear")}
            </button>
          )}
        </div>
        <button type="button" className="psect-primary" disabled={w.busy || !draft} onClick={() => void save(draft)}>
          {w.label("save")}
        </button>
      </div>
    </Popover>
  );
}

export function Rename({
  w,
  initial,
  label,
  close,
  save,
}: {
  w: Work;
  initial: string;
  label: string;
  close(): void;
  save(value: string): Promise<boolean>;
}) {
  const [value, set] = useState(initial);
  return (
    <form
      className="pw-rename pw-inline"
      onSubmit={async (e) => {
        e.preventDefault();
        if (!value.trim() || w.busy) return;
        if (value.trim() === initial || (await save(value.trim()))) close();
      }}
    >
      <input
        ref={focusOnMount}
        aria-label={label}
        value={value}
        readOnly={w.busy}
        onChange={(e) => set(e.target.value)}
        onFocus={(e) => e.currentTarget.select()}
        onKeyDown={(e) => {
          if (e.key === "Escape" && !composing(e) && !w.busy) {
            e.stopPropagation();
            close();
          }
        }}
      />
      <button type="submit" disabled={!value.trim() || w.busy} aria-label={w.label("save")}>
        <Check size={16} />
      </button>
      <button type="button" aria-label={w.label("cancel")} onClick={close}>
        <X size={16} />
      </button>
    </form>
  );
}

interface BoardProps {
  reload(): void;
  w: Work;
  items: ProjectItem[];
  open(item: ProjectItem): void;
}

export function WorkBoard(props: BoardProps) {
  const { w, items } = props;
  const [drag, setDrag] = useState<string[]>([]);
  const [folded, fold] = useState<string[]>([]);
  const field = w.view.swimlane;
  const columns = groups(w, items, true);
  if (!field || !items.length) return <BoardRow {...props} columns={columns} drag={drag} setDrag={setDrag} />;
  const rows = groups(w, items, false, field);
  return (
    <div className="pw-swimlanes">
      {rows.map((row) => {
        const closed = folded.includes(row.id);
        const available = new Set(row.items.map((item) => item.id));
        const cells = columns.map((column) => ({
          ...column,
          items: column.items.filter((item) => available.has(item.id)),
        }));
        return (
          <div key={row.id}>
            <button
              type="button"
              className="pw-heading"
              aria-expanded={!closed}
              onClick={() => fold(closed ? folded.filter((id) => id !== row.id) : [...folded, row.id])}
            >
              <ChevronDown size={16} />
              <span className="pw-dot" data-tone={row.color} />
              {row.name}
              <span className="pw-count">{displayNumber(row.items.length)}</span>
              {w.view.aggregate && <Summary w={w} items={row.items} />}
            </button>
            {!closed && <BoardRow {...props} columns={cells} swimlane={row.id} drag={drag} setDrag={setDrag} />}
          </div>
        );
      })}
    </div>
  );
}

function BoardRow({
  w,
  items,
  open,
  reload,
  swimlane,
  columns,
  drag,
  setDrag,
}: BoardProps & {
  swimlane?: string;
  columns: ReturnType<typeof groups>;
  drag: string[];
  setDrag(ids: string[]): void;
}) {
  const t = useT(),
    locale = useLocale();
  const { group, view, model, label, selected, canEdit } = w;
  const host = useRef<HTMLDivElement>(null);
  const [target, aim] = useState<{ column: string; before: string | null }>();
  const [menu, show] = useState("");
  const [renaming, rename] = useState("");
  const [rules, setRules] = useState<string>();
  const [stage, setStage] = useState<string>();
  const [creating, create] = useState<string>();
  const [adding, add] = useState<string>();
  if (useInputsChanged(group, view.id)) {
    setStage(undefined);
    rename("");
    show("");
    add(undefined);
    create(undefined);
  }
  const edge = useRef<{ lane: HTMLElement; x: number; y: number }>(undefined);
  useEffect(() => {
    if (!drag.length) return;
    let frame: number;
    function scroll() {
      const zone = edge.current;
      if (zone && host.current) {
        if (zone.x) (host.current.closest(".pw-swimlanes") ?? host.current).scrollLeft += zone.x;
        if (zone.y) zone.lane.scrollTop += zone.y;
      }
      frame = requestAnimationFrame(scroll);
    }
    frame = requestAnimationFrame(scroll);
    return () => {
      cancelAnimationFrame(frame);
      edge.current = undefined;
    };
  }, [drag]);
  if (useInputsChanged(drag.length) && !drag.length) aim(undefined);
  const [limits, more] = useState(new Map<string, number>());
  const date = displayDateFormatter(locale, { month: "short", day: "numeric" });
  const visible = new Set(columnsOf(view, w.work.fields).map((c) => c.field));
  const badges = [...visible].filter((id) => id !== group && !["state", "due", "owner"].includes(id));
  const sourceLane = view.swimlane === "owner" || view.swimlane === "state";
  function sameLane(ids: string[]) {
    if (!sourceLane && group !== "owner") return true;
    return ids.every((id) => columns.some((column) => column.items.some((item) => item.id === id)));
  }
  const movable = (item: ProjectItem) =>
    canEdit &&
    group !== "state" &&
    (group !== "owner" ||
      (item.editable && item.status === "open" && w.goal.scheduleId && item.projectList === w.goal.scheduleId));
  const stop = () => {
    edge.current = undefined;
    setDrag([]);
    aim(undefined);
  };
  const stageEditable = canEdit && group === "stage";
  // Moving a card between lanes replaces its title button. Focus the one React just mounted.
  const [focusRequest, setFocusRequest] = useState<{ id: string }>();
  const focus = (id: string) => setFocusRequest({ id });
  useLayoutEffect(() => {
    if (!focusRequest) return;
    const card = host.current?.querySelector<HTMLButtonElement>(`[data-id="${CSS.escape(focusRequest.id)}"] .pw-title`);
    card?.focus({ preventScroll: true });
    card?.scrollIntoView({ block: "nearest", inline: "nearest" });
  }, [focusRequest]);
  async function saveStage(name: string, id?: string) {
    const stages = w.work.stages;
    if (stages.some((s) => s.id !== id && s.name.toLowerCase() === name.toLowerCase())) {
      w.setError(label("duplicate"));
      return false;
    }
    const added = { name, id: crypto.randomUUID(), color: workColors[stages.length % workColors.length] };
    const next = id ? stages.map((s) => (s.id === id ? { ...s, name } : s)) : [...stages, added];
    const ok = await w.write({ ...w.work, stages: next });
    if (ok && !id)
      requestAnimationFrame(() =>
        host.current?.querySelector(".pw-lane:last-of-type")?.scrollIntoView({ inline: "nearest", block: "nearest" }),
      );
    return ok;
  }
  function move(ids: string[], column: string, before: string | null) {
    show("");
    stop();
    if (!ids.length || (before && ids.includes(before)) || !sameLane(ids)) return;
    const keyboard = !!menu || !drag.length;
    const next = view.sorts.length ? undefined : before;
    if (group === "parentTask" && ids.some((id) => !model.canParent(id, column))) return;
    void w
      .change(ids, group, column ? [column] : [], next, sourceLane || group === "owner" ? undefined : swimlane)
      .then((ok) => {
        if (ok && keyboard) focus(ids[0]);
      });
  }
  function navigate(e: KeyboardEvent, item: ProjectItem, lane: (typeof columns)[number], index: number) {
    if (e.key === "F2" && canEdit && item.editable && item.status === "open") {
      e.preventDefault();
      rename(item.id);
      return;
    }
    if (e.key === "Home" || e.key === "End") {
      e.preventDefault();
      const edge = lane.items[e.key === "Home" ? 0 : Math.min(lane.items.length, limits.get(lane.id) ?? 50) - 1];
      if (edge) focus(edge.id);
      return;
    }
    if (!["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown"].includes(e.key)) return;
    e.preventDefault();
    const horizontal = e.key === "ArrowLeft" || e.key === "ArrowRight";
    let delta = e.key === "ArrowLeft" || e.key === "ArrowUp" ? -1 : 1;
    if (horizontal && host.current && getComputedStyle(host.current).direction === "rtl") delta *= -1;
    const visible = columns.filter((c) => !w.collapsed.includes(c.id) && (e.altKey || c.items.length));
    const neighbor = horizontal ? visible[visible.indexOf(lane) + delta] : lane;
    if (!neighbor) return;
    const row = horizontal ? Math.min(index, neighbor.items.length - 1) : index + delta;
    if (!e.altKey) {
      if (neighbor.items[row]) focus(neighbor.items[row].id);
      return;
    }
    if (!movable(item) || w.busy || (group === "owner" && !model.people.has(neighbor.id))) return;
    if (horizontal) move([item.id], neighbor.id, neighbor.items[index]?.id ?? null);
    else if (!view.sorts.length && neighbor.items[row])
      move([item.id], lane.id, lane.items[delta < 0 ? row : row + 1]?.id ?? null);
  }
  function dragOver(event: DragEvent, column: string) {
    if (!drag.length || !sameLane(drag) || (group === "owner" && !model.people.has(column))) return;
    event.preventDefault();
    const board = event.currentTarget.closest(".pw-swimlanes") ?? event.currentTarget.parentElement!;
    const bounds = board.getBoundingClientRect();
    const lane = event.currentTarget as HTMLElement;
    const box = lane.getBoundingClientRect();
    const speed = (at: number, start: number, end: number) => (at < start + 42 ? -7 : at > end - 42 ? 7 : 0);
    edge.current = {
      lane,
      x: speed(event.clientX, bounds.left, bounds.right),
      y: speed(event.clientY, box.top + 40, box.bottom),
    };
    const cards = Array.from(event.currentTarget.querySelectorAll<HTMLElement>(".pw-card"));
    const next = cards.find((card) => {
      const rect = card.getBoundingClientRect();
      return event.clientY < rect.top + rect.height / 2 && !drag.includes(card.dataset.id!);
    });
    const before = next?.dataset.id ?? null;
    if (target?.column !== column || target.before !== before) aim({ column, before });
  }
  return (
    <div
      ref={host}
      className="pw-board"
      data-dragging={!!drag.length}
      aria-label={label("board")}
      onDragLeave={(e) => {
        if (!(e.relatedTarget instanceof Node) || !e.currentTarget.contains(e.relatedTarget)) {
          edge.current = undefined;
          aim(undefined);
        }
      }}
    >
      {columns.map((column) => {
        const { id, name, color, items: lane } = column;
        const folded = w.collapsed.includes(id);
        const gate = group === "stage" && w.work.gates?.find((rule) => rule.stage === id && !rule.taskId);
        const requirements = gate
          ? [
              gate.owner && model.people.get(gate.owner),
              gate.field && model.fields.get(gate.field)?.name,
              gate.approval && t("projects.nav.approvals"),
              gate.dependencies && t("projects.updates.predecessors"),
            ].filter(Boolean)
          : [];
        const quick =
          !sourceLane &&
          !(gate && (gate.field || gate.approval)) &&
          canEdit &&
          w.goal.scheduleId &&
          group !== "state" &&
          (group !== "owner" || model.people.has(id));
        const composer = (top: boolean) => (
          <QuickTask
            w={w}
            destination={id}
            lane={swimlane}
            adding={adding === id}
            before={top && !view.sorts.length ? lane[0]?.id : undefined}
            set={(on) => {
              add(on ? id : undefined);
              create(on && top ? id : undefined);
            }}
          />
        );
        const limit = limits.get(id) ?? 50;
        const active = target?.column === id;
        const over = !!view.columnLimit && lane.length > view.columnLimit;
        return (
          // oxlint-disable-next-line jsx-a11y/no-noninteractive-element-interactions -- This lane accepts drop events. Card controls also support keyboard moves.
          <section
            className="pw-lane"
            key={id}
            aria-label={name}
            data-tone={color}
            data-drop={active}
            data-folded={folded}
            data-tail={active && !target.before && !view.sorts.length}
            onDragOver={(event) => dragOver(event, id)}
            onDrop={(e) => {
              if (active) {
                e.preventDefault();
                move(drag, id, target.before);
              }
            }}
          >
            <header className="pw-inline">
              {!!id && stage === id && stageEditable ? (
                <Rename
                  w={w}
                  initial={name}
                  label={label("stage")}
                  close={() => setStage(undefined)}
                  save={(value) => saveStage(value, id)}
                />
              ) : (
                <>
                  <button
                    type="button"
                    className="pw-fold"
                    aria-expanded={!folded}
                    onClick={() => w.collapse(folded ? w.collapsed.filter((key) => key !== id) : [...w.collapsed, id])}
                  >
                    {folded ? <ChevronRight size={16} /> : <ChevronDown size={16} />}
                    <span className="pw-dot" />
                    <bdi>{name}</bdi>
                    <span className="pw-count" data-over={over} title={over ? label("limited") : undefined}>
                      {displayNumber(lane.length)}
                      {view.columnLimit && " / " + displayNumber(view.columnLimit)}
                    </span>
                  </button>
                  {quick && !folded && (
                    <button
                      type="button"
                      className="pw-quick"
                      aria-label={label("title") + " · " + name}
                      onClick={(event) => {
                        add(id);
                        create(id);
                        event.currentTarget.closest(".pw-lane")?.scrollTo({ top: 0 });
                      }}
                    >
                      <Plus size={18} />
                    </button>
                  )}
                  <Popover
                    open={menu === "lane." + id}
                    onOpenChange={(value) => show(value ? "lane." + id : "")}
                    triggerLabel={label("group") + " · " + name}
                    trigger={<Ellipsis size={18} />}
                  >
                    <div className="pw-popup psect-dialog pw-values">
                      {stageEditable && !!id && (
                        <>
                          {w.goal.canManage && id !== "planned" && (
                            <button
                              type="button"
                              onClick={() => {
                                show("");
                                setRules(id);
                              }}
                            >
                              {t("projects.updates.rules")}
                            </button>
                          )}
                          <button
                            type="button"
                            onClick={() => {
                              show("");
                              setStage(id);
                            }}
                          >
                            <Pencil size={16} />
                            {label("edit")} · {name}
                          </button>
                          <div className="pw-palette pw-inline">
                            {workColors.map((tone, i) => (
                              <button
                                type="button"
                                aria-label={label("color") + " " + displayNumber(i + 1)}
                                key={tone}
                                className="pw-dot"
                                data-tone={tone}
                                aria-pressed={color === tone}
                                disabled={w.busy}
                                onClick={() => {
                                  show("");
                                  void w.write({
                                    ...w.work,
                                    stages: w.work.stages.map((s) => (s.id === id ? { ...s, color: tone } : s)),
                                  });
                                }}
                              >
                                {color === tone && <Check size={14} />}
                              </button>
                            ))}
                          </div>
                        </>
                      )}
                      <button
                        type="button"
                        onClick={() => {
                          show("");
                          w.update({ hidden: [...view.hidden, id] });
                        }}
                      >
                        <EyeOff size={16} />
                        {label("hide")}
                      </button>
                    </div>
                  </Popover>
                </>
              )}
            </header>
            {!folded && (
              <>
                {view.aggregate && <Summary w={w} items={lane} />}
                {rules === id && (
                  <RulesDialog goal={w.goal} initial={id} reload={reload} close={() => setRules(undefined)} />
                )}
                {!!requirements.length && (
                  <button
                    type="button"
                    className="pw-requirements"
                    disabled={!w.goal.canManage}
                    onClick={() => setRules(id)}
                  >
                    {requirements.join(" · ")}
                  </button>
                )}
                {quick && creating === id && composer(true)}
                {lane.slice(0, limit).map((item, index) => {
                  const editable = canEdit && item.editable && item.status === "open";
                  const close = () => {
                    rename("");
                    focus(item.id);
                  };
                  const editing = renaming === item.id && editable;
                  const toggle = () =>
                    w.select(
                      selected.includes(item.id) ? selected.filter((id) => id !== item.id) : [...selected, item.id],
                    );
                  const chosen = selected.includes(item.id);
                  return (
                    // oxlint-disable-next-line jsx-a11y/no-noninteractive-element-interactions, jsx-a11y/click-events-have-key-events -- The title button handles opening and selection by keyboard. The card adds drag and pointer shortcuts.
                    <article
                      key={item.id}
                      className="pw-card"
                      data-tone={model.color(item, view)}
                      data-id={item.id}
                      data-state={stateOf(item)}
                      data-selected={chosen}
                      data-before={active && target.before === item.id && !view.sorts.length}
                      data-moving={drag.includes(item.id)}
                      onClick={(e) => {
                        if (
                          editing ||
                          !(e.target instanceof Element) ||
                          !e.currentTarget.contains(e.target) ||
                          e.target.closest("input, button, a, label, form")
                        )
                          return;
                        if (canEdit && (e.shiftKey || e.metaKey || e.ctrlKey)) toggle();
                        else open(item);
                      }}
                      draggable={!!movable(item) && !w.busy && !editing}
                      onDragStart={(e) => {
                        e.dataTransfer.effectAllowed = "move";
                        e.dataTransfer.setData("text/plain", item.id);
                        setDrag(
                          chosen && group !== "owner" && !sourceLane
                            ? items.filter((i) => selected.includes(i.id)).map((i) => i.id)
                            : [item.id],
                        );
                      }}
                      onDragEnd={stop}
                    >
                      <div className="pw-inline pw-card-heading">
                        {editing ? (
                          <Rename
                            w={w}
                            initial={item.title}
                            label={label("title")}
                            close={close}
                            save={(title) => w.edit(item, { title })}
                          />
                        ) : (
                          <>
                            <Complete w={w} item={item} />
                            <button
                              type="button"
                              className="pw-title"
                              dir="auto"
                              aria-keyshortcuts="F2 Home End Alt+ArrowUp Alt+ArrowDown Alt+ArrowLeft Alt+ArrowRight"
                              onKeyDown={(e) => {
                                if (e.key === " ") {
                                  e.preventDefault();
                                  open(item);
                                } else navigate(e, item, column, index);
                              }}
                              onClick={(e) =>
                                canEdit && (e.shiftKey || e.metaKey || e.ctrlKey) ? toggle() : open(item)
                              }
                            >
                              {item.title}
                            </button>
                            {editable && (
                              <button
                                type="button"
                                className="pw-edit"
                                aria-label={label("edit") + " · " + item.title}
                                onClick={() => rename(item.id)}
                              >
                                <Pencil size={14} />
                              </button>
                            )}
                          </>
                        )}
                        {canEdit && !editing && (
                          <Popover
                            open={menu === item.id}
                            onOpenChange={(on) => show(on ? item.id : "")}
                            triggerLabel={label("move") + " · " + item.title}
                            trigger={<Ellipsis size={18} />}
                          >
                            <div className="psect-dialog pw-popup pw-values">
                              {editable && (
                                <button
                                  type="button"
                                  onClick={() => {
                                    show("");
                                    rename(item.id);
                                  }}
                                >
                                  <Pencil size={16} />
                                  {label("edit")}
                                </button>
                              )}
                              <label className="pw-inline">
                                <SelectItem w={w} item={item} />
                                {label("select")}
                              </label>
                              {movable(item) && (
                                <>
                                  {!view.sorts.length && (
                                    <>
                                      <button
                                        type="button"
                                        disabled={!index}
                                        onClick={() => move([item.id], id, lane[index - 1].id)}
                                      >
                                        <ArrowUp size={16} />
                                        {label("up")}
                                      </button>
                                      <button
                                        type="button"
                                        disabled={index + 1 === lane.length}
                                        onClick={() => move([item.id], id, lane[index + 2]?.id ?? null)}
                                      >
                                        <ArrowDown size={16} />
                                        {label("down")}
                                      </button>
                                    </>
                                  )}
                                  <small>{label("move")}</small>
                                  {columns
                                    .filter((c) => c.id !== id && (group !== "owner" || model.people.has(c.id)))
                                    .map((c) => (
                                      <button type="button" key={c.id} onClick={() => move([item.id], c.id, null)}>
                                        <span data-tone={c.color} className="pw-dot" />
                                        {c.name}
                                      </button>
                                    ))}
                                </>
                              )}
                            </div>
                          </Popover>
                        )}
                      </div>
                      <div className="pw-badges">
                        {badges
                          .filter((key) => model.values(item, key).length)
                          .map((key) => (
                            <span key={key} title={model.names.get(key)}>
                              <Cell w={w} item={item} id={key} card />
                            </span>
                          ))}
                        {model.progress.has(item.id) && !visible.has("children") && (
                          <span className="pw-tag" data-tone="teal" title={label("children")}>
                            {model.values(item, "children")[0]}
                          </span>
                        )}
                        {model.blocked.has(item.id) && !visible.has("blocked") && (
                          <span className="pw-tag" data-tone="orange">
                            {label("blocked")}
                          </span>
                        )}
                        {item.status === "pending" && (
                          <span className="pw-tag" data-tone="yellow">
                            {label("pending")}
                          </span>
                        )}
                      </div>
                      <footer className="pw-inline">
                        {visible.has("owner") && group !== "owner" && <Cell w={w} item={item} id="owner" />}
                        {visible.has("due") && <CardDate w={w} item={item} date={date} />}
                      </footer>
                    </article>
                  );
                })}
                {limit < lane.length && (
                  <button type="button" onClick={() => more(new Map(limits).set(id, limit + 50))}>
                    {label("more")}
                  </button>
                )}
                {!lane.length && (!!drag.length || !quick) && (
                  <div className="pw-drop">{group === "state" ? t("projects.plan.noResults") : label("drop")}</div>
                )}
                {quick && creating !== id && composer(false)}
              </>
            )}
          </section>
        );
      })}
      {stageEditable && (
        <div className="pw-extend">
          {stage === "" ? (
            <Rename
              w={w}
              initial=""
              label={label("stage")}
              close={() => setStage(undefined)}
              save={(name) => saveStage(name)}
            />
          ) : (
            <button type="button" onClick={() => setStage("")}>
              <Plus size={16} />
              {label("stage")}
            </button>
          )}
        </div>
      )}
      {!columns.length && <p className="pt-empty">{t("projects.plan.noResults")}</p>}
    </div>
  );
}
