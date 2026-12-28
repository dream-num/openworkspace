import { Dialog } from "@open-workspace/client-core/home/dialogs";
import { displayNumber } from "@open-workspace/client-core/localization";
import { Checkbox } from "@open-workspace/client-core/ui/Checkbox";
import { ArrowDown, ArrowUp, Copy, Pencil, Pin, Plus, Trash2, X } from "@open-workspace/client-core/ui/icons";
import { focusOnMount } from "@open-workspace/client-core/ui/lifecycle";
import { SelectControl } from "@open-workspace/client-core/ui/Select";
import { fieldKinds, workColors } from "@open-workspace/core/projects";
import type { WorkField, WorkOption, WorkView } from "@open-workspace/core/projects";
import { useState } from "react";
import type { Work } from "./use-work";
import { withoutField } from "./work-model";
import { ValueInput } from "./WorkCells";

export function shifted<T>(items: T[], i: number, delta: number) {
  const next = items.slice();
  next.splice(i + delta, 0, ...next.splice(i, 1));
  return next;
}
function ArrowButtons({
  w,
  index,
  count,
  shift,
}: {
  w: Work;
  index: number;
  count: number;
  shift(delta: number): void;
}) {
  return (
    <>
      <button type="button" aria-label={w.label("up")} disabled={!index} onClick={() => shift(-1)}>
        <ArrowUp size={16} />
      </button>
      <button type="button" aria-label={w.label("down")} disabled={index + 1 === count} onClick={() => shift(1)}>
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
export function columnWidth(column: WorkView["columns"][number]) {
  if (column.width !== undefined) return column.width;
  if (column.field === "due") return 200;
  if (column.field === "owner") return 184;
  if (column.field === "state") return 128;
  if (column.field === "priority") return 112;
  if (column.field === "stage") return 144;
  return 152;
}
export function columnsOf(view: WorkView, fields: WorkField[]) {
  return view.columns.length
    ? view.columns
    : ["owner", "due", "state", "priority", "stage", ...fields.map((field) => field.id)].map(
        (field) => ({ field }) as WorkView["columns"][number],
      );
}

function FieldForm({ w, initial, close }: { w: Work; initial: WorkField; close(): void }) {
  const { work, label, model, view } = w;
  const [field, set] = useState(initial);
  const [confirm, setConfirm] = useState(false);
  const stages = field.id === "stage";
  const existing = stages || model.fields.has(field.id);
  const choice = field.kind === "multiple" || field.kind === "single";
  const options = field.options;
  const change = (patch: Partial<WorkField>) => set({ ...field, ...patch });
  const invalid =
    !field.name.trim() ||
    (!stages &&
      work.fields.some(
        (other) => other.id !== field.id && other.name.toLowerCase() === field.name.trim().toLowerCase(),
      )) ||
    (choice &&
      (!options.length ||
        options.some((o) => !o.name.trim()) ||
        new Set(options.map((o) => o.name.trim().toLowerCase())).size !== options.length)) ||
    (field.required && !field.defaults?.length);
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
      w.setView(withoutField(view, field.id));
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
          <label>
            {label("kind")}
            <SelectControl
              className="ow-ui-select"
              disabled={existing}
              value={field.kind}
              onChange={(e) => {
                const kind = e.target.value as WorkField["kind"];
                set({
                  id: field.id,
                  name: field.name,
                  kind,
                  options: ["single", "multiple"].includes(kind) ? [newOption()] : [],
                });
              }}
            >
              {fieldKinds.map((kind) => (
                <option value={kind} key={kind}>
                  {label(kind)}
                </option>
              ))}
            </SelectControl>
          </label>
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
              <button
                type="button"
                title={label("color")}
                aria-label={label("color")}
                onClick={() =>
                  change({
                    options: options.map((o) =>
                      o === entry
                        ? { ...o, color: workColors[(workColors.indexOf(o.color) + 1) % workColors.length] }
                        : o,
                    ),
                  })
                }
              >
                <span className="pw-dot" data-tone={entry.color} />
              </button>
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
      {!stages && field.kind !== "file" && (
        <>
          <div>{label("defaultValue")}</div>
          <ValueInput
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
      {requiredAt && (
        <small>
          {label("stage")} · {work.stages.find((stage) => stage.id === requiredAt.stage)?.name}
        </small>
      )}
      {confirm && (
        <p role="alert">
          {label("impact")} · {displayNumber(count)}
        </p>
      )}
      <div className="pw-inline pw-foot">
        {existing && !stages && (
          <button type="button" className="pw-danger" disabled={w.busy || !!requiredAt} onClick={() => void remove()}>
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

export function FieldsDialog({ w, stages, close }: { w: Work; stages: boolean; close(): void }) {
  const { model, work, view, label } = w;
  const [entry, edit] = useState<WorkField | undefined>(() =>
    stages ? { id: "stage", name: label("stage"), options: work.stages, kind: "single" } : undefined,
  );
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
      title={label(stages ? "stages" : entry ? "field" : "fields")}
      onClose={close}
    >
      {entry ? (
        <FieldForm w={w} initial={entry} close={close} />
      ) : (
        <div className="pw-stack">
          <div>
            {all.map(({ field: id }, index) => {
              const column = visible[index],
                field = model.fields.get(id);
              return (
                <div className="pw-inline pw-column" key={id}>
                  <label className="pw-inline">
                    <Checkbox
                      checked={!!column}
                      disabled={!!column && visible.length === 1}
                      onChange={() =>
                        update(column ? visible.filter((c) => c !== column) : [...visible, { field: id }])
                      }
                    />
                    <bdi>{model.names.get(id)}</bdi>
                  </label>
                  {column && view.layout === "list" && (
                    <>
                      <input
                        type="number"
                        aria-label={label("width")}
                        min={96}
                        max={480}
                        step={1}
                        defaultValue={columnWidth(column)}
                        onBlur={(e) =>
                          update(
                            visible.map((c) =>
                              c === column
                                ? { ...c, width: Math.max(96, Math.min(480, Math.round(Number(e.target.value)))) }
                                : c,
                            ),
                          )
                        }
                      />
                      <button
                        type="button"
                        aria-label={label("pin")}
                        aria-pressed={!!column.pinned}
                        onClick={() => update(visible.map((c) => (c === column ? { ...c, pinned: !c.pinned } : c)))}
                      >
                        <Pin size={16} />
                      </button>
                    </>
                  )}
                  {column && (
                    <ArrowButtons
                      w={w}
                      count={visible.length}
                      index={index}
                      shift={(delta) => update(shifted(visible, index, delta))}
                    />
                  )}
                  {w.canEdit && field && (
                    <>
                      <button type="button" aria-label={label("edit") + " · " + field.name} onClick={() => edit(field)}>
                        <Pencil size={16} />
                      </button>
                      <button
                        type="button"
                        aria-label={label("copy")}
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
