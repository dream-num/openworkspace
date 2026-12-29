import { useLocale, useT } from "@open-workspace/client-core/i18n";
import { displayNumber } from "@open-workspace/client-core/localization";
import { displayDate } from "@open-workspace/client-core/model";
import { PersonChip } from "@open-workspace/client-core/people/PersonCard";
import { composing } from "@open-workspace/client-core/text";
import { Checkbox } from "@open-workspace/client-core/ui/Checkbox";
import {
  AtSign,
  Block,
  CalendarDays,
  ChartColumn,
  Check,
  Contact,
  GitBranch,
  ChevronDown,
  CircleCheck,
  CircleChevronDown,
  Clock3,
  DollarSign,
  ExternalLink,
  Flag,
  Hash,
  Link,
  ListChecks,
  ListTree,
  Paperclip,
  Pencil,
  Percent,
  Repeat,
  Search,
  Sigma,
  SquareCheck,
  Tag,
  Type,
  Users,
  WrapText,
} from "@open-workspace/client-core/ui/icons";
import { focusOnMount } from "@open-workspace/client-core/ui/lifecycle";
import { Popover } from "@open-workspace/client-core/ui/Popover";
import { SelectControl } from "@open-workspace/client-core/ui/Select";
import { LocalDateField } from "@open-workspace/client-core/ui/TextField";
import { conversationRoute } from "@open-workspace/core/navigation";
import { computedField } from "@open-workspace/core/projects";
import type { WorkField, WorkOption } from "@open-workspace/core/projects";
import { createElement, memo, useRef, useState } from "react";
import type { CSSProperties, ReactNode } from "react";
import { available } from "./project-groups";
import type { ProjectItem } from "./project-sources";
import { useApprovalRows } from "./ProjectApprovals";
import { useDay } from "./use-day";
import type { Work } from "./use-work";
import { validInput } from "./work-grid";

export function ValueInput({
  field,
  value,
  change,
  options,
  name,
}: {
  field?: WorkField;
  value: string[];
  change(value: string[]): void;
  options?: WorkOption[];
  name: string;
}) {
  const t = useT();
  const [first = "", last = ""] = value;
  const single = (raw: string) => change(raw ? [raw] : []);
  if (field?.kind === "checkbox")
    return (
      <SelectControl className="ow-ui-select" value={first} aria-label={name} onChange={(e) => single(e.target.value)}>
        <option value="" disabled={field.required}>
          {t("projects.work.notSet")}
        </option>
        <option value="1">{t("projects.work.checked")}</option>
        <option value="0">{t("projects.work.unchecked")}</option>
      </SelectControl>
    );
  const kind = field?.kind;
  if (options) {
    if (kind === "people" || kind === "multiple" || kind === "file" || kind === "relation") {
      return (
        <div className="pw-multi">
          {!options.length && (
            <small>{t(kind === "file" ? "projects.work.noOptions" : "projects.plan.noResults")}</small>
          )}
          {options.map((option) => (
            <label key={option.id} className="pw-inline">
              <Checkbox
                checked={value.includes(option.id)}
                onChange={(e) =>
                  change(e.target.checked ? [...value, option.id] : value.filter((id) => id !== option.id))
                }
              />
              <span className="pw-dot" data-tone={option.color} />
              {option.name}
            </label>
          ))}
        </div>
      );
    }
    return (
      <SelectControl className="ow-ui-select" value={first} aria-label={name} onChange={(e) => single(e.target.value)}>
        <option value="">{t("projects.work.none")}</option>
        {options.map((option) => (
          <option key={option.id} value={option.id}>
            {option.name}
          </option>
        ))}
      </SelectControl>
    );
  }
  if (kind === "range")
    return (
      <div className="pw-dates">
        <label>
          {t("projects.plan.startDate")}
          <LocalDateField
            type="date"
            value={first}
            max={last || undefined}
            onChange={(e) => change(e.target.value || last ? [e.target.value, last] : [])}
          />
        </label>
        <label>
          {t("projects.work.end")}
          <LocalDateField
            type="date"
            min={first || undefined}
            value={last}
            onChange={(e) => change(first || e.target.value ? [first, e.target.value] : [])}
          />
        </label>
      </div>
    );
  if (kind === "date")
    return <LocalDateField type="date" aria-label={name} value={first} onChange={(e) => single(e.target.value)} />;
  if (kind === "longText")
    return (
      <textarea aria-label={name} rows={4} maxLength={4000} value={first} onChange={(e) => single(e.target.value)} />
    );
  const numeric = kind === "number" || kind === "percent" || kind === "currency";
  return (
    <input
      type={kind === "url" ? "url" : "text"}
      aria-label={name}
      value={first}
      inputMode={numeric ? "decimal" : undefined}
      placeholder={kind === "percent" ? "0–100" : kind === "url" ? "https://" : undefined}
      maxLength={4000}
      onChange={(e) => single(e.target.value)}
    />
  );
}

function percentage(value: number) {
  return displayNumber(value / 100, { style: "percent", maximumFractionDigits: 2 });
}

// Keep the preview local. A drag writes one project revision, just like a typed value.
function ProgressInput({
  name,
  raw,
  disabled,
  begin,
  save,
  editor,
}: {
  name: string;
  raw?: string;
  disabled: boolean;
  begin(): void;
  save(values: string[]): Promise<void>;
  editor(content: ReactNode): ReactNode;
}) {
  const t = useT();
  const [preview, setPreview] = useState<number>();
  const active = useRef<number | "keyboard" | "cancelled" | null>(null);
  const value = preview ?? (raw === undefined ? undefined : Number(raw));
  function cancel() {
    active.current = null;
    setPreview(undefined);
  }
  async function commit(next = preview) {
    active.current = null;
    if (!disabled && next !== undefined && next !== Number(raw)) {
      setPreview(next);
      await save([String(next)]);
    }
    setPreview(undefined);
  }
  return (
    <div className="pw-inline pw-direct">
      <input
        type="range"
        min={0}
        max={100}
        step={1}
        value={value ?? 0}
        style={{ "--pw-fill": (value ?? 0) + "%" } as CSSProperties}
        aria-label={name}
        aria-valuetext={value === undefined ? t("projects.work.notSet") : percentage(value)}
        aria-disabled={disabled}
        data-empty={value === undefined}
        onPointerDown={(event) => {
          if (disabled || !event.isPrimary || event.button !== 0) return;
          begin();
          active.current = event.pointerId;
          event.currentTarget.setPointerCapture(event.pointerId);
        }}
        onChange={(event) => {
          if (disabled || active.current === "cancelled") return;
          const next = event.currentTarget.valueAsNumber;
          if (active.current === null) {
            begin();
            void commit(next);
          } else setPreview(next);
        }}
        onPointerUp={(event) => {
          if (active.current === event.pointerId) {
            // Clicking the initial thumb of an unset field selects zero without an input event.
            void commit(preview ?? (raw === undefined ? 0 : undefined));
          } else if (active.current === "cancelled") cancel();
        }}
        onPointerCancel={cancel}
        onLostPointerCapture={() => {
          if (active.current !== null) cancel();
        }}
        onKeyDown={(event) => {
          if (event.key === "Escape" && active.current !== null) {
            event.stopPropagation();
            // Ignore further native input from the same gesture until release.
            active.current = "cancelled";
            setPreview(undefined);
          } else if (!disabled && active.current === null && /^(Arrow|Home|End|Page)/.test(event.key)) {
            begin();
            active.current = "keyboard";
          }
        }}
        onKeyUp={(event) => {
          if (active.current === "keyboard") void commit();
          else if (active.current === "cancelled" && event.key !== "Escape") cancel();
        }}
        onBlur={cancel}
      />
      {editor(value === undefined ? <span className="pw-blank">—</span> : percentage(value))}
    </div>
  );
}

export function Value({ w, item, id }: { w: Work; item: ProjectItem; id: string }) {
  const { values, fields, options } = w.model;
  const raw = values(item, id);
  if (!raw.length) return <span className="pw-blank">—</span>;
  const column = fields.get(id);
  const field = column?.kind === "lookup" ? fields.get(column.sourceField!) : column;
  const choices = options.get(id);
  if (choices)
    return (
      <span className="pw-tags">
        {raw.map((value) => {
          const option = choices.find((option) => option.id === value);
          const current = field?.kind === "cycle" && w.model.relative.get(field.id)?.get("@current") === value;
          return (
            <span className="pw-tag" data-tone={option?.color} key={value} title={option?.name}>
              <span className="pw-dot" />
              <bdi>{current ? w.label("current") : (option?.name ?? w.label("none"))}</bdi>
            </span>
          );
        })}
      </span>
    );
  if (field?.kind === "currency")
    return <bdi>{displayNumber(Number(raw[0]), { style: "currency", currency: field.currency ?? "USD" })}</bdi>;
  if (field?.kind === "percent")
    return (
      <span className="pw-inline pw-progress-value">
        <progress value={Number(raw[0])} max={100} />
        {percentage(Number(raw[0]))}
      </span>
    );
  if (field?.kind === "number" || field?.kind === "formula" || field?.kind === "rollup")
    return <bdi>{displayNumber(Number(raw[0]), { maximumFractionDigits: 10 })}</bdi>;
  return <bdi>{raw.join(" – ")}</bdi>;
}

function ToggleCell({
  w,
  item,
  id,
  name,
  raw,
}: {
  w: Work;
  item: ProjectItem;
  id: string;
  name: string;
  raw?: string;
}) {
  const status = id === "state";
  const [preview, show] = useState<boolean>();
  const checked = preview ?? (status ? item.status === "done" : raw === "1");
  const empty = !status && raw === undefined && preview === undefined;
  async function change(next: boolean) {
    // Provide immediate feedback, but always return to the authoritative value after the write.
    show(next);
    try {
      if (status) await w.complete(item);
      else await w.change([item.id], id, [next ? "1" : "0"]);
    } finally {
      show(undefined);
    }
  }
  return (
    <label className="pw-inline pw-toggle" title={status ? w.label(checked ? "reopen" : "complete") : undefined}>
      <Checkbox
        aria-label={name}
        checked={checked}
        indeterminate={empty}
        disabled={w.busy}
        onChange={(event) => void change(event.target.checked)}
      />
      {status ? (
        <Value w={w} item={preview === undefined ? item : { ...item, status: checked ? "done" : "open" }} id={id} />
      ) : empty ? (
        <span className="pw-blank">—</span>
      ) : (
        w.label(checked ? "yes" : "no")
      )}
    </label>
  );
}

function canRespond(w: Work, item: ProjectItem) {
  return w.canEdit && item.status === "pending" && item.assigneeId === w.me;
}

function TaskResponse({ w, item }: { w: Work; item: ProjectItem }) {
  const t = useT();
  return (
    <>
      <button type="button" disabled={w.busy} onClick={() => void w.respond(item, true)}>
        {t("workspace.attention.defaultText.confirm")}
      </button>
      <button type="button" disabled={w.busy} onClick={() => void w.respond(item, false)}>
        {t("workspace.decline")}
      </button>
    </>
  );
}

export const Cell = memo(function Cell({
  w,
  item,
  id,
  card = false,
}: {
  w: Work;
  item: ProjectItem;
  id: string;
  card?: boolean;
}) {
  const [open, setOpen] = useState(false);
  const [draft, setDraft] = useState<string[]>([]);
  const original = useRef<string[]>([]);
  const t = useT();
  const [search, find] = useState("");
  const { model, label, goal } = w;
  const field = model.fields.get(id);
  const name = model.names.get(id)!;
  const title = name + " · " + item.title;
  const raw = model.values(item, id);
  const canAssign =
    id === "owner" &&
    goal.scheduleId &&
    item.projectList === goal.scheduleId &&
    item.editable &&
    item.status === "open";
  const editable =
    item.kind === "task" &&
    w.canEdit &&
    ((!!field && !computedField(field.kind)) ||
      id === "parentTask" ||
      id === "stage" ||
      id === "priority" ||
      canAssign);
  const trigger =
    id === "owner" && (item.assigneeId || item.assignee) ? (
      <PersonChip id={item.assigneeId} name={item.assignee} size={22} />
    ) : (
      <Value w={w} item={item} id={id} />
    );
  // Status belongs to Tasks. Overdue is derived from an open task, not a separate writable state.
  if (id === "state" && item.kind === "task" && w.canEdit) {
    if (canRespond(w, item))
      return (
        <Popover
          className="pw-value-surface"
          triggerClassName="pw-cell"
          triggerLabel={title}
          trigger={
            <>
              {trigger}
              <ChevronDown size={14} />
            </>
          }
        >
          <div className="pw-popup pw-values psect-dialog">
            <TaskResponse w={w} item={item} />
          </div>
        </Popover>
      );
    if (item.editable && (item.status === "open" || item.status === "done"))
      return <ToggleCell w={w} item={item} id={id} name={title} />;
  }
  if (canAssign && w.canEdit)
    return (
      <div className="pw-inline pw-owner">
        {trigger}
        <Popover
          className="pw-value-surface"
          open={open}
          onOpenChange={setOpen}
          triggerLabel={title}
          trigger={<ChevronDown size={16} />}
        >
          <div className="pw-popup pw-values psect-dialog">
            {[...model.people].map(([person, personName]) => (
              <button
                type="button"
                key={person}
                disabled={w.busy}
                onClick={async () => {
                  if (await w.edit(item, { projectAssignee: person })) setOpen(false);
                }}
              >
                {personName}
                {item.assigneeId === person && <Check size={16} />}
              </button>
            ))}
          </div>
        </Popover>
      </div>
    );
  if (!editable) return trigger;
  const options = open
    ? model.options.get(id)?.filter((option) => {
        if (id === "parentTask" && !model.canParent(item.id, option.id)) return false;
        if (field?.kind === "relation" && item.id === option.id) return false;
        return !search || option.name.toLowerCase().includes(search.toLowerCase());
      })
    : undefined;
  const quick = options && !(field && ["multiple", "file", "people", "relation"].includes(field.kind));
  const invalid = !!field && !quick && !validInput(field, draft);
  const Icon = fieldIcon(field?.kind ?? id);
  const edited = open && !quick && (draft.length !== raw.length || draft.some((value, i) => value !== raw[i]));
  function begin() {
    original.current = raw;
  }
  async function save(values: string[]) {
    // A live refresh during a gesture must not silently replace its precondition.
    if (raw.length !== original.current.length || raw.some((value, i) => value !== original.current[i])) {
      w.setError(label("unsaved"));
      return;
    }
    if (await w.change([item.id], id, values)) setOpen(false);
  }
  const editor = (content: ReactNode) => (
    <Popover
      className="pw-value-surface"
      open={open}
      hasUnsavedChanges={edited}
      onOpenChange={(show) => {
        if (show) begin();
        setOpen(show);
        setDraft(raw);
        find("");
      }}
      align="start"
      triggerClassName="pw-cell"
      triggerLabel={title}
      trigger={
        <>
          {card && !model.options.has(id) && <span className="pw-caption">{name}</span>}
          {content}
          {!card && <ChevronDown size={14} />}
        </>
      }
    >
      <div
        className="pw-popup psect-dialog"
        role="presentation"
        data-kind={field?.kind}
        onKeyDown={(event) => {
          if (composing(event)) return;
          const target = event.target as HTMLElement;
          if (
            event.key === "Enter" &&
            target.matches("input:not([type=search], [type=checkbox])") &&
            !invalid &&
            !w.busy
          ) {
            event.preventDefault();
            void save(draft);
          }
          if (!quick || !["ArrowUp", "ArrowDown"].includes(event.key)) return;
          event.preventDefault();
          const items = [...event.currentTarget.querySelectorAll<HTMLElement>("input, button:enabled")];
          const index = items.indexOf(target);
          items[(index + (event.key === "ArrowDown" ? 1 : -1) + items.length) % items.length]?.focus();
        }}
      >
        <strong>
          {createElement(Icon, { size: 16 })}
          {name}
        </strong>
        {(model.options.get(id)?.length ?? 0) > 10 && (
          <input
            type="search"
            aria-label={t("projects.panel.search")}
            placeholder={t("projects.panel.search")}
            value={search}
            onChange={(e) => find(e.target.value)}
          />
        )}
        {quick ? (
          <div className="pw-values">
            {!field?.required && id !== "owner" && (
              <button type="button" disabled={w.busy} onClick={() => void save([])}>
                {label("none")}
              </button>
            )}
            {!options.length && <output>{t("projects.plan.noResults")}</output>}
            {options.map((option) => (
              <button type="button" key={option.id} disabled={w.busy} onClick={() => void save([option.id])}>
                <span className="pw-dot" data-tone={option.color} />
                {option.name}
                {raw.includes(option.id) && <Check size={16} />}
              </button>
            ))}
          </div>
        ) : (
          <>
            <ValueInput field={field} value={draft} change={setDraft} options={options} name={name} />
            {invalid && draft.length > 0 && <small role="alert">{label("invalidValue")}</small>}
            <div className="pw-inline">
              {field?.kind === "url" && raw[0] && (
                <a href={raw[0]} target="_blank" rel="noopener noreferrer">
                  <ExternalLink size={16} />
                  {label("visit")}
                </a>
              )}
              {!field?.required && (
                <button type="button" onClick={() => void save([])} disabled={w.busy}>
                  {label("clear")}
                </button>
              )}
              <button
                type="button"
                className="psect-primary"
                disabled={w.busy || invalid}
                onClick={() => void save(draft)}
              >
                {label("save")}
              </button>
            </div>
          </>
        )}
        {w.error && <small role="alert">{w.error}</small>}
      </div>
    </Popover>
  );
  if (!card && field?.kind === "percent")
    return <ProgressInput name={title} raw={raw[0]} disabled={w.busy} begin={begin} save={save} editor={editor} />;
  if (!card && field?.kind === "checkbox")
    return (
      <div className="pw-inline pw-direct pw-boolean">
        <ToggleCell w={w} item={item} id={id} name={title} raw={raw[0]} />
        {editor(null)}
      </div>
    );
  return editor(trigger);
});

export function fieldIcon(kind: string) {
  switch (kind) {
    case "owner":
    case "people":
      return Users;
    case "person":
      return Contact;
    case "author":
      return AtSign;
    case "due":
    case "date":
    case "range":
      return CalendarDays;
    case "cycle":
      return Repeat;
    case "createdAt":
    case "updated":
    case "completedAt":
      return Clock3;
    case "stage":
    case "state":
      return CircleCheck;
    case "single":
      return CircleChevronDown;
    case "multiple":
      return ListChecks;
    case "checkbox":
      return SquareCheck;
    case "text":
      return Type;
    case "longText":
      return WrapText;
    case "priority":
    case "milestone":
      return Flag;
    case "blocked":
      return Block;
    case "parentTask":
    case "children":
      return ListTree;
    case "file":
      return Paperclip;
    case "url":
      return Link;
    case "relation":
      return GitBranch;
    case "lookup":
      return Search;
    case "id":
    case "number":
      return Hash;
    case "currency":
      return DollarSign;
    case "percent":
      return Percent;
    case "formula":
      return Sigma;
    case "rollup":
      return ChartColumn;
    default:
      return Tag;
  }
}

export function TaskProperties({
  w,
  item,
  editing,
  setEditing,
}: {
  w: Work;
  item: ProjectItem;
  editing: boolean;
  setEditing(editing: boolean): void;
}) {
  const t = useT();
  const locale = useLocale();
  const day = useDay();
  const { label, model } = w;
  const [title, setTitle] = useState(item.title);
  const [date, setDate] = useState(item.dueDate ?? "");
  const writable = item.editable && w.canEdit && item.status === "open";
  function property(id: string) {
    const Icon = fieldIcon(model.fields.get(id)?.kind ?? id);
    return (
      <div key={id} className="pw-prop">
        <span>
          {createElement(Icon, { size: 16, "aria-hidden": true })}
          <bdi>{model.names.get(id)}</bdi>
        </span>
        {id === "due" && item.start !== undefined ? (
          <span>
            {item.end !== undefined &&
              displayDate(item.start, locale, { month: "short", day: "numeric", hour: "numeric", minute: "2-digit" })}
            {item.end !== undefined && item.dueDate && " · "}
            {item.dueDate && t("projects.plan.due", { date: day(item.dueDate) })}
          </span>
        ) : (
          <Cell w={w} item={item} id={id} />
        )}
      </div>
    );
  }
  async function commit() {
    if (!title.trim() || w.busy || !writable) return;
    if (await w.edit(item, { title, ...(date !== (item.dueDate ?? "") && { due: date || null }) })) setEditing(false);
  }
  return (
    <div className="pw-details">
      <form
        className="pw-task-head"
        onSubmit={(event) => {
          event.preventDefault();
          if (editing) void commit();
        }}
      >
        {editing ? (
          <>
            <input
              value={title}
              ref={focusOnMount}
              aria-label={label("title")}
              onChange={(event) => setTitle(event.target.value)}
            />
            <label className="pw-inline">
              {label("due")}
              <LocalDateField type="date" value={date} onChange={(event) => setDate(event.target.value)} />
            </label>
            <div className="pw-inline">
              <button type="button" disabled={w.busy} onClick={() => setEditing(false)}>
                {label("cancel")}
              </button>
              <button type="submit" className="psect-primary" disabled={!title.trim() || w.busy}>
                {label("save")}
              </button>
            </div>
          </>
        ) : (
          <>
            <strong className="pt-task-name" dir="auto">
              {item.title}
            </strong>
            <div className="pw-inline pw-wrap">
              {canRespond(w, item) && <TaskResponse w={w} item={item} />}
              {item.editable && w.canEdit && ["open", "done"].includes(item.status ?? "") && (
                <button type="button" disabled={w.busy} onClick={() => void w.complete(item)}>
                  <CircleCheck size={16} />
                  {label(item.status === "done" ? "reopen" : "complete")}
                </button>
              )}
              {writable && (
                <button
                  type="button"
                  onClick={() => {
                    setTitle(item.title);
                    setDate(item.dueDate ?? "");
                    setEditing(true);
                  }}
                >
                  <Pencil size={16} />
                  {label("edit")}
                </button>
              )}
            </div>
          </>
        )}
      </form>
      <TaskRoom w={w} item={item} />
      {["owner", "due", "priority", "stage", "parentTask"].map(property)}
      {model.progress.has(item.id) && property("children")}
      {model.blocked.has(item.id) && property("blocked")}
      {!!model.fields.size && (
        <details className="pw-task-fields" open>
          <summary>
            <ChevronDown size={16} />
            {label("fields")}
            <span className="pw-count">{displayNumber(model.fields.size)}</span>
          </summary>
          {[...model.fields.keys()].map(property)}
        </details>
      )}
      {w.error && <small role="alert">{w.error}</small>}
    </div>
  );
}

function TaskRoom({ w, item }: { w: Work; item: ProjectItem }) {
  const { goal } = w;
  const t = useT();
  const schedule = goal.bindings.find(
    (b) => b.resource.type === "todos.item" && b.resource.id === item.id,
  )?.taskSchedule;
  const source = schedule?.source?.type === "chat.conversation" ? schedule.source : undefined;
  const room = source?.id ?? schedule?.space;
  if (!room || !available("chat")) return null;
  const message = source?.anchor?.kind === "message" ? source.anchor : undefined;
  return (
    <div className="pw-prop">
      <span>
        <Link size={16} aria-hidden />
        {t("projects.workspace.openSourceLink")}
      </span>
      <a className="pw-origin" href={"#" + conversationRoute(room, message?.thread, message?.id)}>
        {t("projects.panel.kind.conversation")}
        <ExternalLink size={14} aria-hidden />
      </a>
    </div>
  );
}

export function TaskContext({ w, item }: { w: Work; item: ProjectItem }) {
  const { goal } = w;
  const t = useT();
  const [approvals] = useApprovalRows(goal);
  const attachments = new Set(
    w.work.fields.flatMap((field) => (field.kind === "file" ? w.model.values(item, field.id) : [])),
  );
  const pinned = goal.bindings.filter(
    (b) => b.resource.type === "drive.file" && (b.pinnedRevision || attachments.has(b.resource.id)) && b.title,
  );
  const requests =
    approvals?.flatMap((row) =>
      row.request && ["pending", "returned"].includes(row.request.status) ? [row.request] : [],
    ) ?? [];
  return (
    <>
      {!!pinned.length && (
        <details className="pw-related">
          <summary>
            {t("projects.files")} · {displayNumber(pinned.length)}
          </summary>
          {pinned.map((b) => (
            <a
              key={b.id}
              href={"#/projects/p/" + encodeURIComponent(goal.id) + "?material=" + encodeURIComponent(b.id)}
            >
              <bdi>{b.title}</bdi> ·{" "}
              {b.pinnedRevision
                ? t("projects.version") + " " + (b.pinnedNativeRevision ?? b.pinnedRevision)
                : t("projects.latest")}
            </a>
          ))}
        </details>
      )}
      {!!requests.length && (
        <details className="pw-related">
          <summary>
            {t("projects.summary.approvals")} · {displayNumber(requests.length)}
          </summary>
          {requests.map((request) => {
            const step = request.status === "pending" && request.steps.find((row) => row.status === "active");
            return (
              <div key={request.id}>
                <a href={"#/approvals/" + encodeURIComponent(request.id)}>
                  <bdi>{request.title}</bdi> · {t(`projects.approval.state.${request.status}`)}
                </a>
                <div className="pw-inline pw-wrap">
                  {step ? (
                    step.assignedUsers.map((user) => (
                      <PersonChip key={user.userId} id={user.userId} name={user.name} size={20} />
                    ))
                  ) : (
                    <PersonChip id={request.requesterId} name={request.requesterName} size={20} />
                  )}
                </div>
              </div>
            );
          })}
        </details>
      )}
    </>
  );
}
