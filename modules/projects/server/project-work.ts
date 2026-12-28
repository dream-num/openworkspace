import { WorkspaceError } from "@open-workspace/core/errors";
import { isWorkNumber, workColumns } from "@open-workspace/core/projects";
import type { ProjectWork, WorkField, WorkRow } from "@open-workspace/core/projects";
import { isPlainDate } from "@open-workspace/intl/time";

function check(ok: unknown): asserts ok {
  if (!ok) throw new WorkspaceError("invalid_input", "Check the project fields, options, task values and saved views.");
}

function distinct(ids: string[]) {
  check(new Set(ids).size === ids.length && ids.every((id) => id.trim() === id && id.length));
}

function named(entries: { id: string; name: string }[]) {
  distinct(entries.map((entry) => entry.id));
  distinct(entries.map((entry) => entry.name.trim().toLowerCase()));
}

function validate(field: WorkField, values: string[]) {
  const [value] = values;
  if (!values.length) {
    check(!field.required);
    return;
  }
  check(values.every((item) => item.trim()));
  if (!["multiple", "people", "range", "file"].includes(field.kind)) check(values.length === 1);
  if (field.kind === "range") check(values.length === 2 && values[0] <= values[1]);
  if (field.kind === "date" || field.kind === "range") check(values.every(isPlainDate));
  if (field.kind === "checkbox") check(value === "1" || value === "0");
  if (field.kind === "url") check(URL.canParse(value) && ["https:", "http:"].includes(new URL(value).protocol));
  if (["number", "currency", "percent"].includes(field.kind)) {
    check(isWorkNumber(value, field.kind));
  }
  if (["multiple", "single", "people", "person", "file"].includes(field.kind)) distinct(values);
  if (field.kind === "multiple" || field.kind === "single")
    check(values.every((id) => field.options.some((option) => option.id === id)));
}

export function visibleWork(work: ProjectWork, keep: (id: string) => boolean, file: (id: string) => boolean) {
  const files = new Set(work.fields.filter((field) => field.kind === "file").map((field) => field.id));
  return {
    ...work,
    ...(work.gates && { gates: work.gates.filter((gate) => !gate.taskId || keep(gate.taskId)) }),
    rows: work.rows
      .filter((row) => keep(row.taskId))
      .map((row) => ({
        ...row,
        values: row.values
          .map((cell) => (files.has(cell.fieldId) ? { ...cell, values: cell.values.filter(file) } : cell))
          .filter((cell) => !files.has(cell.fieldId) || cell.values.length),
      })),
  };
}

// Project editors can replace the slice they can read. A stale client cannot erase someone else's private cells.
export function prepareWork(
  work: ProjectWork,
  tasks: Set<string>,
  files: Set<string>,
  previous?: ProjectWork,
  members?: Set<string>,
) {
  named(work.stages);
  named(work.fields);
  named(work.views);
  distinct(work.rows.map((row) => row.taskId));
  const fields = new Map(work.fields.map((field) => [field.id, field]));
  const prior = new Map(previous?.fields.map((field) => [field.id, field]));
  const columns = new Set<string>(workColumns);
  for (const field of work.fields) {
    check(!columns.has(field.id) && (!prior.has(field.id) || prior.get(field.id)?.kind === field.kind));
    columns.add(field.id);
    named(field.options);
    check((field.kind === "single" || field.kind === "multiple") === !!field.options.length);
    if (field.kind === "file") check(!field.defaults?.length && !field.required);
    if (field.currency) check(field.kind === "currency" && /^[A-Z]{3}$/.test(field.currency));
    if (field.defaults?.length || field.required) validate(field, field.defaults ?? []);
    if (members && (field.kind === "person" || field.kind === "people")) {
      check(field.defaults?.every((id) => members.has(id) || prior.get(field.id)?.defaults?.includes(id)) ?? true);
    }
  }
  for (const view of work.views) {
    check(
      !view.group ||
        ["stage", "priority", "owner", "state"].includes(view.group) ||
        fields.get(view.group)?.kind === "single",
    );
    check([...view.filters, ...view.sorts, ...view.columns].every((item) => columns.has(item.field)));
    check(
      view.filters.every((item) => fields.get(item.field)?.kind !== "file" || ["empty", "filled"].includes(item.op)),
    );
    distinct(view.columns.map((column) => column.field));
    distinct(view.sorts.map((sort) => sort.field));
  }
  check(!work.defaultView || work.views.some((view) => view.id === work.defaultView));
  const rows: WorkRow[] = [];
  const old = new Map(previous?.rows.map((row) => [row.taskId, row]));
  for (const row of work.rows) {
    check(tasks.has(row.taskId));
    distinct(row.values.map((cell) => cell.fieldId));
    for (const cell of row.values) {
      const field = fields.get(cell.fieldId);
      check(field);
      if (field.kind === "file") check(cell.values.every((id) => files.has(id)));
      if (members && (field.kind === "person" || field.kind === "people")) {
        const before = old.get(row.taskId)?.values.find((entry) => entry.fieldId === cell.fieldId);
        check(cell.values.every((id) => members.has(id) || before?.values.includes(id)));
      }
    }
    rows.push({ ...row, values: [...row.values] });
  }
  const next = new Map(rows.map((row) => [row.taskId, row]));
  for (const row of old.values()) {
    if (!tasks.has(row.taskId)) {
      rows.push(row);
      continue;
    }
    for (const cell of row.values) {
      if (prior.get(cell.fieldId)?.kind !== "file") continue;
      const hidden = cell.values.filter((id) => !files.has(id));
      if (!hidden.length) continue;
      const target = next.get(row.taskId);
      check(target);
      const shown = target.values.find((value) => value.fieldId === cell.fieldId);
      target.values = [
        ...target.values.filter((value) => value !== shown),
        { fieldId: cell.fieldId, values: [...hidden, ...(shown?.values ?? [])] },
      ];
    }
  }
  check(rows.length <= 20000);
  const stages = new Set(work.stages.map((stage) => stage.id));
  for (const row of rows) {
    check(row.stage === undefined || stages.has(row.stage));
    check(row.priority === undefined || ["high", "medium", "low"].includes(row.priority));
    for (const cell of row.values) {
      const field = fields.get(cell.fieldId);
      check(field);
      validate(field, cell.values);
    }
  }
  return { ...work, rows };
}
