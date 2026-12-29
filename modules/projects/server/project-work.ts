import { WorkspaceError } from "@open-workspace/core/errors";
import {
  computedField,
  cycleOf,
  maxWorkGroupLevels,
  numericField,
  workAggregates,
  workArithmetic,
  isWorkNumber,
  workColumns,
} from "@open-workspace/core/projects";
import type { ProjectWork, WorkField, WorkRow, WorkView } from "@open-workspace/core/projects";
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
  if (!["multiple", "people", "range", "file", "relation"].includes(field.kind)) check(values.length === 1);
  if (field.kind === "range") check(values.length === 2 && values[0] <= values[1]);
  if (field.kind === "date" || field.kind === "range") check(values.every(isPlainDate));
  if (field.kind === "cycle") check(isPlainDate(value) && cycleOf(field, value) === value);
  if (field.kind === "checkbox") check(value === "1" || value === "0");
  if (field.kind === "url") check(URL.canParse(value) && ["https:", "http:"].includes(new URL(value).protocol));
  if (["number", "currency", "percent"].includes(field.kind)) {
    check(isWorkNumber(value, field.kind));
  }
  if (["multiple", "single", "people", "person", "file", "relation"].includes(field.kind)) distinct(values);
  if (field.kind === "multiple" || field.kind === "single")
    check(values.every((id) => field.options.some((option) => option.id === id)));
}

// Before the hierarchy columns existed, callers could use these IDs for custom fields.
// Derive aliases from the full field list so every reader sees the same IDs.
export type StoredWork = ProjectWork & { fieldAliases?: [string, string][] };

function fieldAliases(fields: WorkField[]) {
  const used = new Set(fields.map((f) => f.id));
  const aliases = new Map<string, string>();
  for (const reserved of ["parentTask", "children", "completedAt"]) {
    if (!used.has(reserved)) continue;
    let id = "custom:" + reserved;
    for (let n = 2; used.has(id); n++) id = "custom:" + reserved + ":" + n;
    aliases.set(reserved, id);
  }
  return aliases;
}

export function resolveViewFields(views: WorkView[], work: StoredWork) {
  const aliases = work.fieldAliases ? new Map(work.fieldAliases) : fieldAliases(work.fields);
  if (!aliases.size) return views;
  const key = (id: string) => aliases.get(id) ?? id;
  const rename = <T extends { field: string }>(item: T) => ({ ...item, field: key(item.field) });
  return views.map((view) => ({
    ...view,
    group: key(view.group),
    ...(view.subgroups && { subgroups: view.subgroups.map(key) }),
    columns: view.columns.map(rename),
    ...(view.columnNames && { columnNames: view.columnNames.map(rename) }),
    sorts: view.sorts.map(rename),
    filters: view.filters.map(rename),
  }));
}

export function resolveWorkFields(work: StoredWork): StoredWork {
  const aliases = fieldAliases(work.fields);
  if (!aliases.size) return work;
  const key = (id: string) => aliases.get(id) ?? id;
  return {
    ...work,
    fieldAliases: [...aliases],
    fields: work.fields.map((field) => ({ ...field, id: key(field.id) })),
    rows: work.rows.map((row) => ({
      ...row,
      values: row.values.map((cell) => ({ ...cell, fieldId: key(cell.fieldId) })),
    })),
    views: resolveViewFields(work.views, work),
    ...(work.gates && {
      gates: work.gates.map((gate) => ({
        ...gate,
        ...(gate.required && { required: gate.required.map(key) }),
        ...(gate.field && { field: key(gate.field) }),
      })),
    }),
  };
}

export function visibleWork(stored: ProjectWork, keep: (id: string) => boolean, file: (id: string) => boolean) {
  const work = resolveWorkFields(stored);
  const access = new Map(
    work.fields.map((field) => [field.id, field.kind === "file" ? file : field.kind === "relation" ? keep : undefined]),
  );
  return {
    ...work,
    ...(work.gates && { gates: work.gates.filter((gate) => !gate.taskId || keep(gate.taskId)) }),
    views: work.views.map((view) =>
      view.group === "parentTask" ? { ...view, hidden: view.hidden.filter((id) => !id || keep(id)) } : view,
    ),
    rows: work.rows
      .filter((row) => keep(row.taskId))
      .map(({ parentTask, ...row }) => ({
        ...row,
        ...(parentTask && keep(parentTask) && { parentTask }),
        values: row.values.flatMap((cell) => {
          const allowed = access.get(cell.fieldId);
          if (!allowed) return [cell];
          const values = cell.values.filter(allowed);
          return values.length ? [{ ...cell, values }] : [];
        }),
      })),
  };
}

function checkParents(rows: WorkRow[]) {
  const parents = new Map(rows.map((row) => [row.taskId, row.parentTask]));
  const visited = new Set<string>();
  for (const row of rows) {
    const path = new Set<string>();
    let current: string | undefined = row.taskId;
    while (current && !visited.has(current)) {
      check(!path.has(current));
      path.add(current);
      current = parents.get(current);
    }
    for (const id of path) visited.add(id);
  }
}

// Project editors can replace the slice they can read. A stale client cannot erase someone else's private cells.
export function prepareWork(
  work: ProjectWork,
  tasks: Set<string>,
  files: Set<string>,
  previous?: StoredWork,
  members?: Set<string>,
) {
  if (previous) {
    const normalized = resolveWorkFields(previous);
    if (normalized !== previous) work = resolveWorkFields(work);
    previous = normalized;
  }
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
    if (["file", "cycle", "relation"].includes(field.kind) || computedField(field.kind))
      check(!field.defaults?.length && !field.required);
    if (field.kind === "cycle") {
      check(field.cycleDays !== undefined && (!field.cycleDays || isPlainDate(field.cycleStart)));
    } else check(field.cycleDays === undefined && !field.cycleStart);
    if (computedField(field.kind)) {
      const source = fields.get(field.sourceField ?? "");
      const operand = fields.get(field.operand ?? "");
      check(source && !computedField(source.kind) && !["file", "relation"].includes(source.kind));
      if (field.kind === "lookup") {
        check(!field.operation && (field.operand === "parentTask" || operand?.kind === "relation"));
      } else if (field.kind === "rollup") {
        check(
          numericField(source.kind) &&
            (field.operand === "children" || operand?.kind === "relation") &&
            workAggregates.some((op) => op === field.operation),
        );
      } else {
        check(
          numericField(source.kind) &&
            numericField(operand?.kind) &&
            workArithmetic.some((op) => op === field.operation),
        );
      }
    } else check(!field.sourceField && !field.operand && !field.operation);
    if (field.currency) check(field.kind === "currency" && /^[A-Z]{3}$/.test(field.currency));
    if (field.defaults?.length || field.required) validate(field, field.defaults ?? []);
    if (members && (field.kind === "person" || field.kind === "people")) {
      check(field.defaults?.every((id) => members.has(id) || prior.get(field.id)?.defaults?.includes(id)) ?? true);
    }
  }
  const groupable = (key: string) =>
    ["stage", "priority", "owner", "state", "parentTask"].includes(key) ||
    ["person", "single", "cycle", "checkbox"].includes(fields.get(key)?.kind ?? "");
  for (const view of work.views) {
    check(!view.group || groupable(view.group));
    if (view.subgroups?.length) {
      check(view.group && view.subgroups.length < maxWorkGroupLevels && view.subgroups.every(groupable));
      distinct([view.group, ...view.subgroups]);
    }
    check(
      !view.swimlane ||
        (groupable(view.swimlane) && view.swimlane !== "parentTask" && view.swimlane !== (view.group || "stage")),
    );
    check(!view.colorBy || groupable(view.colorBy));
    check(!view.sliceBy || groupable(view.sliceBy));
    if (view.aggregate && view.aggregate !== "completion") {
      const kind = fields.get(view.measure ?? "")?.kind;
      check(numericField(kind) || kind === "rollup" || kind === "formula");
    }
    if (view.group === "parentTask") check(view.hidden.every((id) => !id || tasks.has(id)));
    check([...view.filters, ...view.sorts, ...view.columns].every((item) => columns.has(item.field)));
    check(
      view.filters.every(
        (item) =>
          (item.field !== "parentTask" && !["file", "relation"].includes(fields.get(item.field)?.kind ?? "")) ||
          ["empty", "filled"].includes(item.op),
      ),
    );
    distinct(view.columns.map((column) => column.field));
    if (view.columnNames) {
      check(view.columnNames.every(({ field }) => columns.has(field) && field !== "title"));
      distinct(view.columnNames.map(({ field }) => field));
      distinct(view.columnNames.map(({ name }) => name.trim().toLowerCase()));
    }
    distinct(view.sorts.map((sort) => sort.field));
  }
  check(!work.defaultView || work.views.some((view) => view.id === work.defaultView));
  const rows: WorkRow[] = [];
  const old = new Map(previous?.rows.map((row) => [row.taskId, row]));
  for (const row of work.rows) {
    check(tasks.has(row.taskId));
    if (row.parentTask) check(tasks.has(row.parentTask));
    distinct(row.values.map((cell) => cell.fieldId));
    for (const cell of row.values) {
      const field = fields.get(cell.fieldId);
      check(field && !computedField(field.kind));
      if (field.kind === "relation") check(cell.values.every((id) => id !== row.taskId && tasks.has(id)));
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
    if (row.parentTask && !tasks.has(row.parentTask)) {
      const target = next.get(row.taskId);
      check(target && !target.parentTask);
      target.parentTask = row.parentTask;
    }
    for (const cell of row.values) {
      const kind = prior.get(cell.fieldId)?.kind;
      if (kind !== "file" && kind !== "relation") continue;
      const hidden = cell.values.filter((id) => !(kind === "file" ? files : tasks).has(id));
      if (!hidden.length) continue;
      const target = next.get(row.taskId);
      check(target);
      const shown = target.values.find((value) => value.fieldId === cell.fieldId);
      // A lookup uses the first relation. Keep the positions of unavailable values
      // when a reader saves an unrelated change.
      const remaining = [...(shown?.values ?? [])];
      const retained = new Set(hidden);
      const merged = cell.values.flatMap((id) => (retained.has(id) ? [id] : remaining.splice(0, 1)));
      target.values = [
        ...target.values.filter((value) => value !== shown),
        { fieldId: cell.fieldId, values: [...merged, ...remaining] },
      ];
    }
  }
  check(rows.length <= 20000);
  checkParents(rows);
  const stages = new Set(work.stages.map((stage) => stage.id));
  for (const row of rows) {
    check(row.stage === undefined || stages.has(row.stage));
    check(row.priority === undefined || ["high", "medium", "low"].includes(row.priority));
    for (const cell of row.values) {
      const field = fields.get(cell.fieldId);
      check(field);
      check(cell.values.length <= 100);
      validate(field, cell.values);
    }
  }
  const storedViews = new Map(previous?.views.map((view) => [view.id, view]));
  const views = work.views.map((view) => {
    const stored = storedViews.get(view.id);
    if (view.group !== "parentTask" || stored?.group !== "parentTask") return view;
    const unavailable = stored.hidden.filter((id) => id && !tasks.has(id));
    if (!unavailable.length) return view;
    const hidden = [...view.hidden, ...unavailable];
    check(hidden.length <= 100);
    return { ...view, hidden };
  });
  // Some personal views may not be opened until after another editor saves the plan.
  const aliases = previous?.fieldAliases?.filter(([, id]) => fields.has(id));
  return { ...work, views, rows, ...(aliases?.length && { fieldAliases: aliases }) };
}
