import { Dialog } from "@open-workspace/client-core/home/dialogs";
import { useT } from "@open-workspace/client-core/i18n";
import { displayNumber } from "@open-workspace/client-core/localization";
import { composing } from "@open-workspace/client-core/text";
import { Checkbox } from "@open-workspace/client-core/ui/Checkbox";
import {
  ArrowDown,
  ArrowUp,
  Check,
  ChevronDown,
  Copy,
  Search,
  Pencil,
  Plus,
  SlidersHorizontal,
  SquareSplitHorizontal,
  Trash2,
  X,
} from "@open-workspace/client-core/ui/icons";
import { focusOnMount } from "@open-workspace/client-core/ui/lifecycle";
import { SelectControl } from "@open-workspace/client-core/ui/Select";
import { LocalDateField } from "@open-workspace/client-core/ui/TextField";
import {
  computedField,
  numericField,
  workArithmetic,
  workAggregates,
  fieldKinds,
  workColors,
} from "@open-workspace/core/projects";
import type { WorkField, WorkOption, WorkView } from "@open-workspace/core/projects";
import { addDays, weekDayOf } from "@open-workspace/intl/time";
import { createElement, useRef, useState } from "react";
import type { Work } from "./use-work";
import { validInput } from "./work-grid";
import { withoutField } from "./work-model";
import { fieldIcon, ValueInput } from "./WorkCells";

export function shifted<T>(items: T[], i: number, delta: number) {
  const next = items.slice();
  next.splice(i + delta, 0, ...next.splice(i, 1));
  return next;
}
export function ArrowButtons({
  w,
  name,
  index,
  count,
  shift,
}: {
  w: Work;
  name?: string;
  index: number;
  count: number;
  shift(delta: number): void;
}) {
  return (
    <>
      <button
        type="button"
        title={w.label("up")}
        aria-label={name ? w.label("up") + " · " + name : w.label("up")}
        disabled={!index}
        onClick={() => shift(-1)}
      >
        <ArrowUp size={16} />
      </button>
      <button
        type="button"
        title={w.label("down")}
        aria-label={name ? w.label("down") + " · " + name : w.label("down")}
        disabled={index + 1 === count}
        onClick={() => shift(1)}
      >
        <ArrowDown size={16} />
      </button>
    </>
  );
}
function newOption(name = "", index = 1): WorkOption {
  return { id: crypto.randomUUID(), name, color: workColors[index % workColors.length] };
}
function newField(): WorkField {
  return { id: crypto.randomUUID(), name: "", kind: "single", options: [newOption()] };
}
export function defaultColumnWidth(id: string, field?: WorkField) {
  if (field?.kind === "range") return 206;
  if (field?.kind === "percent") return 144;
  if (numericField(field?.kind) || field?.kind === "formula") return 112;
  if (field?.kind === "rollup" || field?.kind === "lookup") return 132;
  if (id === "due") return 200;
  if (id === "owner") return 184;
  if (id === "state" || id === "priority") return 128;
  if (id === "stage") return 144;
  return 152;
}
export function columnsOf(view: WorkView, fields: WorkField[]) {
  // Keep the displayed order of views that previously pinned individual fields.
  if (view.columns.length) return view.columns.slice().sort((a, b) => Number(!!b.pinned) - Number(!!a.pinned));
  return ["owner", "due", "state", "priority", "stage", ...fields.map((field) => field.id)].map(
    (field) => ({ field }) as WorkView["columns"][number],
  );
}

export function freezeThrough(columns: WorkView["columns"], count: number) {
  return columns.map((column, i) => ({ ...column, pinned: i < count || undefined }));
}

// The frozen boundary stays in place when a field crosses it.
export function moveColumn(columns: WorkView["columns"], from: number, to: number) {
  return freezeThrough(shifted(columns, from, to - from), columns.filter((c) => c.pinned).length);
}

function FieldType({
  w,
  kind,
  existing,
  change,
}: {
  w: Work;
  kind: WorkField["kind"];
  existing: boolean;
  change(kind: WorkField["kind"]): void;
}) {
  const t = useT();
  const [query, search] = useState<string>();
  const trigger = useRef<HTMLButtonElement>(null);
  const Icon = fieldIcon(kind);
  const matches = fieldKinds.filter((id) =>
    w
      .label(id)
      .toLowerCase()
      .includes(query?.trim().toLowerCase() ?? ""),
  );
  const expanded = query !== undefined;
  function close() {
    search(undefined);
    trigger.current?.focus();
  }
  return (
    <div className="pw-kind">
      <span>{w.label("kind")}</span>
      <button
        type="button"
        ref={trigger}
        disabled={existing}
        aria-expanded={expanded}
        aria-label={w.label("kind")}
        onClick={() => (expanded ? close() : search(""))}
      >
        {createElement(Icon, { size: 18 })}
        {w.label(kind)}
        {!existing && <ChevronDown size={18} />}
      </button>
      {existing && (
        <div className="pw-copy-kind pw-inline">
          <small>{w.label("copyAs")}</small>
          <button
            type="button"
            className="text-button"
            aria-expanded={expanded}
            disabled={w.busy}
            onClick={() => (expanded ? close() : search(""))}
          >
            <Copy size={16} />
            {w.label("copy")}
          </button>
        </div>
      )}
      {expanded && (
        <div
          className="pw-kind-picker"
          role="presentation"
          onKeyDown={(e) => {
            if (composing(e)) return;
            if (e.key === "Escape") {
              e.preventDefault();
              e.stopPropagation();
              close();
              return;
            }
            const items = [...e.currentTarget.querySelectorAll<HTMLElement>("input, button")];
            const index = items.indexOf(e.target as HTMLElement);
            if (index === 0 && e.key === "Enter") {
              e.preventDefault();
              items[1]?.click();
              return;
            }
            if (!e.key.startsWith("Arrow") || (index === 0 && e.key !== "ArrowDown")) return;
            e.preventDefault();
            const step = index === 0 ? 1 : items.filter((item) => item.offsetTop === items[1].offsetTop).length;
            const delta = e.key === "ArrowDown" ? step : e.key === "ArrowUp" ? -step : e.key === "ArrowRight" ? 1 : -1;
            items[Math.max(0, Math.min(index + delta, items.length - 1))]?.focus();
          }}
        >
          <label>
            <Search size={18} />
            <input
              type="search"
              ref={focusOnMount}
              value={query}
              aria-label={t("projects.panel.search")}
              placeholder={t("projects.panel.search")}
              onChange={(e) => search(e.target.value)}
            />
          </label>
          {!matches.length && <output>{t("projects.plan.noResults")}</output>}
          {[false, true].map((derived) => {
            const group = matches.filter((id) => computedField(id) === derived);
            return (
              group.length > 0 && (
                <div key={String(derived)}>
                  {group.map((id) => {
                    const Symbol = fieldIcon(id);
                    return (
                      <button
                        key={id}
                        type="button"
                        data-kind={id}
                        aria-pressed={kind === id}
                        onClick={() => {
                          if (kind !== id) change(id);
                          close();
                        }}
                      >
                        {createElement(Symbol, { size: 17 })}
                        <span>{w.label(id)}</span>
                        {kind === id && <Check size={16} />}
                      </button>
                    );
                  })}
                </div>
              )
            );
          })}
        </div>
      )}
    </div>
  );
}

function OptionColor({ w, entry, change }: { w: Work; entry: WorkOption; change(color: WorkOption["color"]): void }) {
  const [open, show] = useState(false);
  return (
    <div
      className="pw-swatch"
      role="presentation"
      onBlur={(e) => {
        if (!e.currentTarget.contains(e.relatedTarget)) show(false);
      }}
      onKeyDown={(e) => {
        if (e.key === "Escape" && open) {
          e.stopPropagation();
          show(false);
          e.currentTarget.querySelector("button")?.focus();
        }
      }}
    >
      <button type="button" aria-expanded={open} aria-label={w.label("color")} onClick={() => show(!open)}>
        <span className="pw-dot" data-tone={entry.color} />
      </button>
      {open && (
        <div className="pw-palette pw-inline">
          {workColors.map((tone, i) => (
            <button
              type="button"
              aria-label={w.label("color") + " " + displayNumber(i + 1)}
              key={tone}
              className="pw-dot"
              data-tone={tone}
              aria-pressed={entry.color === tone}
              onClick={() => {
                change(tone);
                show(false);
              }}
            />
          ))}
        </div>
      )}
    </div>
  );
}

function FieldForm({
  w,
  field,
  set,
  close,
}: {
  w: Work;
  field: WorkField;
  set(field: WorkField): void;
  close(): void;
}) {
  const { work, label, model, view } = w;
  const [confirm, setConfirm] = useState(false);
  const [version] = useState(w.current.version);
  const stale = version !== w.current.version;
  const stages = field.id === "stage";
  const existing = stages || model.fields.has(field.id);
  const choice = field.kind === "multiple" || field.kind === "single";
  const options = field.options;
  const derived = computedField(field.kind);
  const sources = work.fields.filter((f) =>
    field.kind === "lookup" ? !computedField(f.kind) && !["relation", "file"].includes(f.kind) : numericField(f.kind),
  );
  const relation = field.kind === "lookup" ? "parentTask" : "children";
  const operands =
    field.kind === "formula"
      ? sources
      : [{ id: relation, name: label(relation) }, ...work.fields.filter((f) => f.kind === "relation")];
  const usedBy = work.fields.find((f) => f.sourceField === field.id || f.operand === field.id);
  const change = (patch: Partial<WorkField>) => set({ ...field, ...patch });
  const invalid =
    stale ||
    !field.name.trim() ||
    (!stages &&
      work.fields.some(
        (other) => other.id !== field.id && other.name.toLowerCase() === field.name.trim().toLowerCase(),
      )) ||
    (choice &&
      (!options.length ||
        options.some((o) => !o.name.trim()) ||
        new Set(options.map((o) => o.name.trim().toLowerCase())).size !== options.length)) ||
    (derived && (!field.sourceField || !field.operand || (field.kind !== "lookup" && !field.operation))) ||
    (field.kind === "cycle" && (field.cycleDays === undefined || (field.cycleDays > 0 && !field.cycleStart))) ||
    (!derived && !validInput(field, field.defaults ?? []));
  const requiredAt = work.gates?.find((rule) => rule.field === field.id || rule.required?.includes(field.id));
  function used(id: string) {
    if (stages) {
      if (id === "planned" || work.gates?.some((rule) => rule.stage === id || rule.from === id)) return true;
      return work.rows.some((row) => row.stage === id);
    }
    return work.rows.some((row) => row.values.some((cell) => cell.fieldId === field.id && cell.values.includes(id)));
  }
  const count = work.rows.filter((row) =>
    row.values.some((cell) => cell.fieldId === field.id && cell.values.length),
  ).length;
  async function save() {
    const entry = { ...field, name: field.name.trim(), options: options.map((o) => ({ ...o, name: o.name.trim() })) };
    const fields = existing
      ? work.fields.map((other) => (other.id === field.id ? entry : other))
      : [...work.fields, entry];
    if (await w.write(stages ? { ...work, stages: entry.options } : { ...work, fields })) {
      if (!existing && view.columns.length) w.update({ columns: [...view.columns, { field: entry.id }] });
      close();
    }
  }
  async function remove() {
    if (!confirm) {
      setConfirm(true);
      return;
    }
    if (
      await w.write({
        ...work,
        fields: work.fields.filter((f) => f.id !== field.id),
        views: work.views.map((v) => withoutField(v, field.id)),
        rows: work.rows.map((row) => ({ ...row, values: row.values.filter((cell) => cell.fieldId !== field.id) })),
      })
    ) {
      w.update(withoutField(view, field.id));
      close();
    }
  }
  return (
    <form
      className="pw-stack"
      onSubmit={(e) => {
        e.preventDefault();
        if (!invalid && !confirm) void save();
      }}
    >
      {!stages && (
        <>
          <label>
            {label("fieldName")}
            <input
              value={field.name}
              maxLength={100}
              ref={focusOnMount}
              onChange={(e) => change({ name: e.target.value })}
            />
          </label>
          <FieldType
            w={w}
            kind={field.kind}
            existing={existing}
            change={(kind) => {
              const monday = addDays(w.today, -((weekDayOf(w.today) + 6) % 7));
              // Existing field IDs can be referenced by formulas, gates and saved views.
              // A different type always starts with its own ID and empty values.
              const suffix = " " + label("copy");
              setConfirm(false);
              set({
                id: existing ? crypto.randomUUID() : field.id,
                name: existing ? field.name.slice(0, 100 - suffix.length) + suffix : field.name,
                kind,
                ...(kind === "cycle" && { cycleDays: 7, cycleStart: monday }),
                ...(kind === "formula" && { operation: "add" }),
                ...(kind === "rollup" && { operand: "children", operation: "sum" }),
                ...(kind === "lookup" && { operand: "parentTask" }),
                options: ["single", "multiple"].includes(kind) ? [newOption()] : [],
              });
            }}
          />
          {field.kind === "cycle" && (
            <>
              <label>
                {label("interval")}
                <SelectControl
                  className="ow-ui-select"
                  value={[0, 7, 14].includes(field.cycleDays!) ? field.cycleDays : -1}
                  disabled={!!count}
                  onChange={(e) =>
                    change({
                      cycleDays: Number(e.target.value) === -1 ? 10 : Number(e.target.value),
                      cycleStart: field.cycleStart ?? w.today,
                    })
                  }
                >
                  {[7, 14, 0, -1].map((days, i) => (
                    <option value={days} key={days}>
                      {label(["weekly", "fortnight", "monthly", "customDays"][i])}
                    </option>
                  ))}
                </SelectControl>
              </label>
              {![0, 7, 14].includes(field.cycleDays!) && (
                <label>
                  {label("cycleDays")}
                  <input
                    type="number"
                    min="1"
                    max="365"
                    disabled={!!count}
                    value={field.cycleDays ?? ""}
                    onChange={(e) => change({ cycleDays: e.target.value ? Number(e.target.value) : undefined })}
                  />
                </label>
              )}
              {!!field.cycleDays && (
                <label>
                  {label("cycleStart")}
                  <LocalDateField
                    type="date"
                    disabled={!!count}
                    value={field.cycleStart ?? ""}
                    onChange={(e) => change({ cycleStart: e.target.value })}
                  />
                </label>
              )}
              {!!count && <small>{label("fixedCycle")}</small>}
            </>
          )}
          {derived && (
            <>
              {field.kind === "lookup" && <small>{label("firstRelation")}</small>}
              {field.kind !== "lookup" && (
                <label>
                  {label("operation")}
                  <SelectControl
                    className="ow-ui-select"
                    value={field.operation}
                    onChange={(e) => change({ operation: e.target.value as WorkField["operation"] })}
                  >
                    {(field.kind === "formula" ? workArithmetic : workAggregates).map((op) => (
                      <option value={op} key={op}>
                        {label(op)}
                      </option>
                    ))}
                  </SelectControl>
                </label>
              )}
              <label>
                {label("sourceField")}
                <SelectControl
                  className="ow-ui-select"
                  value={field.sourceField ?? ""}
                  onChange={(e) => change({ sourceField: e.target.value })}
                >
                  <option value="">{label("none")}</option>
                  {sources.map((f) => (
                    <option key={f.id} value={f.id}>
                      {f.name}
                    </option>
                  ))}
                </SelectControl>
              </label>
              {!sources.length && <small>{label(field.kind === "lookup" ? "needSource" : "needNumber")}</small>}
              <label>
                {label(field.kind === "formula" ? "operand" : "relation")}
                <SelectControl
                  className="ow-ui-select"
                  value={field.operand ?? ""}
                  onChange={(e) => change({ operand: e.target.value })}
                >
                  {field.kind === "formula" && <option value="">{label("none")}</option>}
                  {operands.map((f) => (
                    <option key={f.id} value={f.id}>
                      {f.name}
                    </option>
                  ))}
                </SelectControl>
              </label>
            </>
          )}
          {field.kind === "currency" && (
            <SelectControl
              className="ow-ui-select"
              aria-label={label("currency")}
              value={field.currency ?? "USD"}
              onChange={(e) => change({ currency: e.target.value })}
            >
              {["USD", "CNY", "EUR", "GBP", "JPY", "HKD", "SGD", "INR"].map((code) => (
                <option value={code} key={code}>
                  {code}
                </option>
              ))}
            </SelectControl>
          )}
        </>
      )}
      {choice && (
        <div>
          {options.map((entry, index) => (
            <div key={entry.id} className="pw-inline pw-option">
              <OptionColor
                w={w}
                entry={entry}
                change={(color) => change({ options: options.map((o) => (o === entry ? { ...o, color } : o)) })}
              />
              <input
                aria-label={label("option")}
                value={entry.name}
                maxLength={100}
                placeholder={label("option")}
                onChange={(e) =>
                  change({ options: options.map((o) => (o === entry ? { ...entry, name: e.target.value } : o)) })
                }
              />
              <ArrowButtons
                w={w}
                index={index}
                count={options.length}
                shift={(step) => change({ options: shifted(options, index, step) })}
              />
              <button
                type="button"
                title={used(entry.id) ? label("inUse") : label("delete")}
                disabled={used(entry.id)}
                aria-label={label("delete")}
                onClick={() =>
                  change({
                    options: options.filter((o) => o !== entry),
                    defaults: field.defaults?.filter((id) => id !== entry.id),
                  })
                }
              >
                <X size={16} />
              </button>
            </div>
          ))}
          <button type="button" onClick={() => change({ options: [...options, newOption("", options.length + 1)] })}>
            <Plus size={16} />
            {label("addOption")}
          </button>
        </div>
      )}
      {!stages && !derived && !["relation", "file", "cycle"].includes(field.kind) && (
        <>
          <div>{label("defaultValue")}</div>
          <ValueInput
            key={field.kind}
            name={label("defaultValue")}
            field={field}
            value={field.defaults ?? []}
            change={(defaults) => change({ defaults })}
            options={
              choice
                ? options
                : ["person", "people"].includes(field.kind)
                  ? model.options.get("owner")?.filter((p) => model.people.has(p.id))
                  : undefined
            }
          />
          <label className="pw-inline">
            <Checkbox checked={!!field.required} onChange={(e) => change({ required: e.target.checked })} />
            {label("required")}
          </label>
        </>
      )}
      {!!field.defaults?.length && !validInput(field, field.defaults) && (
        <small role="alert">{label("invalidValue")}</small>
      )}
      {usedBy && (
        <small>
          {label("inUse")} · {usedBy.name}
        </small>
      )}
      {requiredAt && (
        <small>
          {label("stage")} · {work.stages.find((stage) => stage.id === requiredAt.stage)?.name}
        </small>
      )}
      {stale && <small role="alert">{label("unsaved")}</small>}
      {confirm && (
        <p role="alert">
          {label("impact")} · {displayNumber(count)}
        </p>
      )}
      <div className="pw-inline pw-foot">
        {existing && !stages && (
          <button
            type="button"
            className="pw-danger"
            disabled={stale || w.busy || !!requiredAt || !!usedBy}
            onClick={() => void remove()}
          >
            <Trash2 size={16} />
            {label(confirm ? "confirm" : "delete")}
          </button>
        )}
        <button type="button" onClick={() => (confirm ? setConfirm(false) : close())}>
          {label("cancel")}
        </button>
        <button type="submit" disabled={invalid || w.busy || confirm} className="psect-primary">
          {label("save")}
        </button>
      </div>
    </form>
  );
}

export function ColumnSettings({ w, field, close }: { w: Work; field: string; close(): void }) {
  const { label, view, model } = w;
  const columns = columnsOf(view, w.work.fields);
  const column = columns.find((entry) => entry.field === field);
  const original = model.fieldNames.get(field);
  const current = model.names.get(field);
  const initial = column?.width ?? defaultColumnWidth(field, model.fields.get(field));
  const [name, setName] = useState(current ?? "");
  const [width, setWidth] = useState(String(initial));
  if (!column || !original) return null;
  const next = name.trim() || original;
  const duplicate =
    next !== original &&
    [...model.names].some(([id, value]) => id !== field && value.toLowerCase() === next.toLowerCase());
  const changed = next !== current || Number(width) !== initial;
  const invalid = duplicate || !Number.isInteger(Number(width)) || Number(width) < 96 || Number(width) > 480;
  function apply() {
    if (changed) {
      const patch: Partial<WorkView> = {};
      if (next !== current) {
        const names = (view.columnNames ?? []).filter((entry) => entry.field !== field);
        if (next !== original) names.push({ field, name: next });
        patch.columnNames = names.length ? names : undefined;
      }
      if (Number(width) !== initial)
        patch.columns = columns.map((entry) => (entry.field === field ? { ...entry, width: Number(width) } : entry));
      w.update(patch);
    }
    close();
  }
  return (
    <Dialog
      className="psect-dialog pw-dialog"
      title={label("columnSettings")}
      onClose={close}
      hasUnsavedChanges={changed}
    >
      <form
        className="pw-stack"
        onSubmit={(event) => {
          event.preventDefault();
          if (!invalid) apply();
        }}
      >
        <strong className="pw-inline">
          {createElement(fieldIcon(model.fields.get(field)?.kind ?? field), { size: 16, "aria-hidden": true })}
          <bdi>{original}</bdi>
        </strong>
        <label>
          {label("columnName")}
          <input
            ref={focusOnMount}
            maxLength={100}
            value={name}
            placeholder={original}
            onChange={(event) => setName(event.target.value)}
            aria-invalid={duplicate}
          />
        </label>
        {duplicate && <small role="alert">{label("duplicate")}</small>}
        <label>
          {label("width")}
          <input
            className="pw-column-width"
            type="number"
            min={96}
            max={480}
            step={1}
            required
            value={width}
            onChange={(event) => setWidth(event.target.value)}
          />
        </label>
        <div className="pw-inline pw-foot">
          <button type="button" onClick={close}>
            {label("cancel")}
          </button>
          <button type="submit" className="psect-primary" disabled={invalid}>
            {label("apply")}
          </button>
        </div>
      </form>
    </Dialog>
  );
}

export function FieldsDialog({
  w,
  stages,
  close,
  initial,
}: {
  w: Work;
  stages: boolean;
  close(): void;
  initial?: string;
}) {
  const { model, work, view, label } = w;
  const stage: WorkField = { id: "stage", name: label("stage"), options: work.stages, kind: "single" };
  const [entry, edit] = useState<WorkField | undefined>(() =>
    stages ? stage : initial === "" ? newField() : initial ? model.fields.get(initial) : undefined,
  );
  const [draft, setDraft] = useState<WorkField>();
  const [settings, configure] = useState<string>();
  if (settings) return <ColumnSettings w={w} field={settings} close={() => configure(undefined)} />;
  const visible = columnsOf(view, work.fields);
  const all = [
    ...visible,
    ...[...model.names.keys()]
      .filter((id) => id !== "title" && !visible.some((c) => c.field === id))
      .map((field) => ({ field })),
  ];
  const update = (columns: WorkView["columns"]) => w.update({ columns });
  return (
    <Dialog
      className="psect-dialog pw-dialog"
      title={label(entry?.id === "stage" ? "stages" : entry ? "field" : "fields")}
      onClose={close}
      hasUnsavedChanges={!!draft}
    >
      {entry ? (
        <FieldForm w={w} field={draft ?? entry} set={setDraft} close={close} />
      ) : (
        <div className="pw-stack">
          <div>
            {all.map(({ field: id }, index) => {
              const column = visible[index],
                field = model.fields.get(id);
              const Icon = fieldIcon(field?.kind ?? id);
              const edge = column?.pinned && !visible[index + 1]?.pinned;
              const freeze = label(edge ? "unpinColumn" : "pin");
              return (
                <div className="pw-inline pw-column" data-edge={!!edge} key={id}>
                  <label className="pw-inline">
                    <Checkbox
                      checked={!!column}
                      disabled={!!column && visible.length === 1}
                      onChange={() =>
                        update(column ? visible.filter((c) => c !== column) : [...visible, { field: id }])
                      }
                    />
                    {createElement(Icon, { size: 16, "aria-hidden": true })}
                    <bdi>{model.names.get(id)}</bdi>
                  </label>
                  {column && view.layout === "list" && (
                    <>
                      <input
                        type="number"
                        aria-label={label("width") + " · " + model.names.get(id)}
                        min={96}
                        max={480}
                        step={1}
                        defaultValue={column.width ?? defaultColumnWidth(id, field)}
                        onBlur={(e) => {
                          const previous = column.width ?? defaultColumnWidth(id, field);
                          const input = e.currentTarget;
                          const width = input.value
                            ? Math.max(96, Math.min(480, Math.round(input.valueAsNumber)))
                            : previous;
                          input.value = String(width);
                          if (width !== previous) update(visible.map((c) => (c === column ? { ...c, width } : c)));
                        }}
                      />
                      <button
                        type="button"
                        aria-label={freeze + " · " + model.names.get(id)}
                        title={freeze}
                        aria-pressed={!!column.pinned}
                        onClick={() => update(freezeThrough(visible, edge ? 0 : index + 1))}
                      >
                        <SquareSplitHorizontal size={16} />
                      </button>
                    </>
                  )}
                  {column && (
                    <ArrowButtons
                      w={w}
                      count={visible.length}
                      index={index}
                      shift={(delta) => update(moveColumn(visible, index, index + delta))}
                    />
                  )}
                  {column && !field && view.layout === "list" && (
                    <button
                      type="button"
                      title={label("columnSettings")}
                      aria-label={label("columnSettings") + " · " + model.names.get(id)}
                      onClick={() => configure(id)}
                    >
                      <SlidersHorizontal size={16} />
                    </button>
                  )}
                  {w.canEdit && id === "stage" && (
                    <button
                      type="button"
                      title={label("stages")}
                      aria-label={label("stages")}
                      onClick={() => edit(stage)}
                    >
                      <Pencil size={16} />
                    </button>
                  )}
                  {w.canEdit && field && (
                    <>
                      <button
                        type="button"
                        title={label("edit")}
                        aria-label={label("edit") + " · " + field.name}
                        onClick={() => edit(field)}
                      >
                        <Pencil size={16} />
                      </button>
                      <button
                        type="button"
                        title={label("copy")}
                        aria-label={label("copy") + " · " + field.name}
                        onClick={() =>
                          edit({ ...field, id: crypto.randomUUID(), name: field.name + " " + label("copy") })
                        }
                      >
                        <Copy size={16} />
                      </button>
                    </>
                  )}
                </div>
              );
            })}
          </div>
          <div className="pw-inline pw-foot">
            {w.canEdit && (
              <button type="button" onClick={() => edit(newField())}>
                <Plus size={16} />
                {label("addField")}
              </button>
            )}
            <button type="button" className="psect-primary" onClick={close}>
              {label("apply")}
            </button>
          </div>
        </div>
      )}
      {w.error && <p role="alert">{w.error}</p>}
    </Dialog>
  );
}
