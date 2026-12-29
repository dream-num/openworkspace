import { cycleOf, numericField, workRelations, workColumns } from "@open-workspace/core/projects";
import type {
  ProjectRecord,
  ProjectWork,
  WorkLayout,
  WorkOption,
  WorkRow,
  WorkView,
} from "@open-workspace/core/projects";
import { addDays } from "@open-workspace/intl/time";
import { projectPeople } from "./project-groups";
import type { ProjectItem } from "./project-sources";

export function emptyView(layout: WorkLayout): WorkView {
  return {
    id: "",
    name: "",
    layout,
    group: "",
    query: "",
    scope: "",
    any: false,
    filters: [],
    sorts: [],
    columns: [],
    hidden: [],
  };
}

export function groupFields(view: WorkView) {
  return view.group ? [view.group, ...(view.subgroups ?? [])] : [];
}

export function grouping(view: WorkView, fields: string[]) {
  const [group = "", ...rest] = fields;
  return {
    group,
    subgroups: rest.length ? rest : undefined,
    hidden: group === view.group ? view.hidden : [],
    swimlane: view.swimlane === (group || "stage") ? undefined : view.swimlane,
  };
}

export function withoutField(view: WorkView, id: string): WorkView {
  const keep = (entry: { field: string }) => entry.field !== id;
  const levels = groupFields(view);
  return {
    ...view,
    ...(levels.includes(id) &&
      grouping(
        view,
        levels.filter((field) => field !== id),
      )),
    ...(view.colorBy === id && { colorBy: undefined }),
    ...(view.sliceBy === id && { sliceBy: undefined }),
    ...(view.swimlane === id && { swimlane: undefined }),
    ...(view.measure === id && { measure: undefined, aggregate: undefined }),
    columns: view.columns.filter(keep),
    ...(view.columnNames && { columnNames: view.columnNames.filter(keep) }),
    sorts: view.sorts.filter(keep),
    filters: view.filters.filter(keep),
  };
}

export function workModel(
  goal: ProjectRecord,
  work: ProjectWork,
  tasks: ProjectItem[],
  label: (id: string) => string,
  locale: string,
  me?: string,
  today?: string,
  columnNames?: WorkView["columnNames"],
) {
  const relations = workRelations(work);
  const { rows, fields, children } = relations;
  const completed = new Map(
    goal.bindings.flatMap((b) =>
      b.taskSchedule?.completedAt ? [[b.resource.id, b.taskSchedule.completedAt.slice(0, 10)] as const] : [],
    ),
  );
  const done = new Set(tasks.filter((item) => item.status === "done").map((item) => item.id));
  const progress = new Map(
    [...children].map(([id, ids]) => [id, { total: ids.length, done: ids.filter((child) => done.has(child)).length }]),
  );
  const fieldNames = new Map<string, string>(workColumns.map((id) => [id, label(id)]));
  for (const field of work.fields) fieldNames.set(field.id, field.name);
  const names = new Map(fieldNames);
  for (const { field, name } of columnNames ?? []) {
    if (fieldNames.has(field)) names.set(field, name);
  }
  const people = new Map(projectPeople(goal).map((p) => [p.userId, p.name || p.email || p.userId]));
  if (!people.has(goal.ownerId)) people.set(goal.ownerId, goal.ownerId);
  const owners = new Map(people);
  for (const task of tasks) if (task.assigneeId && task.assignee) owners.set(task.assigneeId, task.assignee);
  const options = new Map<string, WorkOption[]>();
  const option = (id: string, name: string, color: WorkOption["color"] = "slate") => ({ id, name, color });
  const named = (id: string, color: WorkOption["color"]) => option(id, label(id), color);
  const parents = tasks.map((task) => option(task.id, task.title, "blue"));
  options.set("parentTask", parents);
  const relative = new Map<string, Map<string, string>>();
  options.set("stage", work.stages);
  options.set("priority", [named("high", "red"), named("medium", "orange"), named("low", "blue")]);
  options.set("state", [
    named("open", "blue"),
    named("late", "red"),
    named("done", "green"),
    named("pending", "yellow"),
    named("event", "purple"),
  ]);
  options.set(
    "owner",
    [...owners].map(([id, name]) => option(id, name)),
  );
  options.set("milestone", goal.plan?.milestones.map((m) => option(m.id, m.title, "purple")) ?? []);
  options.set("blocked", [named("yes", "orange"), named("no", "slate")]);
  for (const field of work.fields) {
    switch (field.kind) {
      case "relation":
        options.set(field.id, parents);
        break;
      case "cycle": {
        if (!today) break;
        const current = cycleOf(field, today);
        relative.set(
          field.id,
          new Map([
            ["@previous", cycleOf(field, today, -1)],
            ["@current", current],
            ["@next", cycleOf(field, today, 1)],
          ]),
        );
        const starts = new Set(Array.from({ length: 13 }, (_, index) => cycleOf(field, today, index - 4)));
        for (const row of rows.values()) {
          const start = relations.values(row.taskId, field.id)[0];
          if (start) starts.add(start);
        }
        const format = new Intl.DateTimeFormat(locale, {
          month: "short",
          day: "numeric",
          year: "numeric",
          timeZone: "UTC",
        });
        options.set(
          field.id,
          [...starts].sort().map((start) => {
            const end = addDays(cycleOf(field, start, 1), -1);
            const range = format.formatRange(Date.parse(start), Date.parse(end));
            return option(
              start,
              start === current ? label("current") + " · " + range : range,
              start === current ? "blue" : "slate",
            );
          }),
        );
        break;
      }
      case "single":
      case "multiple":
        options.set(field.id, field.options);
        break;
      case "person":
      case "people":
        options.set(
          field.id,
          [...people].map(([id, name]) => option(id, name)),
        );
        break;
      case "file":
        options.set(
          field.id,
          goal.bindings.flatMap((b) =>
            b.resource.type === "drive.file" && b.title ? [option(b.resource.id, b.title)] : [],
          ),
        );
        break;
      case "checkbox":
        options.set(field.id, [option("1", label("yes"), "green"), option("0", label("no"))]);
        break;
    }
  }
  for (const field of work.fields) {
    if (field.kind !== "lookup" || !field.sourceField) continue;
    const source = options.get(field.sourceField);
    if (source) options.set(field.id, source);
  }
  const open = new Set(tasks.filter((task) => task.status !== "done").map((task) => task.id));
  const blocked = new Set(goal.plan?.dependencies.filter((link) => open.has(link.before)).map((link) => link.after));
  const milestones = new Map<string, string[]>();
  for (const mark of goal.plan?.milestones ?? []) {
    for (const id of mark.taskIds) milestones.set(id, [...(milestones.get(id) ?? []), mark.id]);
  }
  function values(item: ProjectItem, key: string): string[] {
    const row = rows.get(item.id);
    switch (key) {
      case "title":
        return [item.title];
      case "id":
        return [item.id];
      case "state":
        return [
          item.kind === "event" ? "event" : item.status === "open" && item.overdue ? "late" : item.status || "open",
        ];
      case "owner":
        return item.assigneeId ? [item.assigneeId] : [];
      case "author":
        return item.createdBy ? [item.createdBy.name ?? item.createdBy.id] : [];
      case "createdAt":
        return item.createdAt ? [item.createdAt.slice(0, 10)] : [];
      case "updated":
        return item.updatedAt ? [item.updatedAt.slice(0, 10)] : [];
      case "due":
        return item.dueDate ? [item.dueDate] : [];
      case "milestone":
        return milestones.get(item.id) ?? [];
      case "blocked":
        return item.kind === "task" ? [blocked.has(item.id) ? "yes" : "no"] : [];
      case "stage":
        return row?.stage
          ? [row.stage]
          : item.kind === "task" && work.stages.some((stage) => stage.id === "planned")
            ? ["planned"]
            : [];
      case "parentTask":
        return row?.parentTask ? [row.parentTask] : [];
      case "children": {
        const counts = progress.get(item.id);
        return counts ? [counts.done + "/" + counts.total] : [];
      }
      case "completedAt":
        return completed.has(item.id) ? [completed.get(item.id)!] : [];
      case "priority":
        return row?.priority ? [row.priority] : [];
      default:
        return item.kind === "task" ? relations.values(item.id, key) : [];
    }
  }
  const collate = new Intl.Collator(locale, { numeric: true, sensitivity: "base" });
  function compare(key: string, a: string, b: string) {
    const field = fields.get(key);
    const kind = field?.kind === "lookup" ? fields.get(field.sourceField!)?.kind : field?.kind;
    if (numericField(kind) || kind === "rollup" || kind === "formula") return Number(a) - Number(b);
    const entries = options.get(key);
    if (entries && key !== "owner") return entries.findIndex((o) => o.id === a) - entries.findIndex((o) => o.id === b);
    return collate.compare(entries?.find((o) => o.id === a)?.name ?? a, entries?.find((o) => o.id === b)?.name ?? b);
  }
  function matches(item: ProjectItem, view: WorkView) {
    const term = view.query.trim().toLocaleLowerCase(locale);
    if (
      term &&
      !item.title.toLocaleLowerCase(locale).includes(term) &&
      !item.id.toLocaleLowerCase(locale).includes(term)
    )
      return false;
    if (view.scope === "open" ? item.kind !== "task" || item.status === "done" : view.scope && view.scope !== item.kind)
      return false;
    const test = ({ field, op, value: criterion }: WorkView["filters"][number]) => {
      const value =
        field === "owner" && criterion === "@me" ? (me ?? "") : (relative.get(field)?.get(criterion) ?? criterion);
      const raw = values(item, field);
      if (op === "empty") return !raw.length;
      if (op === "filled") return !!raw.length;
      if (op === "today") return raw.some((id) => id === today);
      if (op === "inWeek") return !!today && raw.some((id) => id >= today && id < addDays(today, 7));
      if (op === "not") return !raw.includes(value);
      if (op === "contains")
        return raw.some((id) => id.toLocaleLowerCase(locale).includes(value.toLocaleLowerCase(locale)));
      if (op === "before" || op === "after")
        return raw.some((id) => (op === "before" ? compare(field, id, value) < 0 : compare(field, id, value) > 0));
      return raw.includes(value);
    };
    return !view.filters.length || (view.any ? view.filters.some(test) : view.filters.every(test));
  }
  const order = new Map(work.rows.map((row, i) => [row.taskId, i]));
  function sorted(items: ProjectItem[], view: WorkView) {
    return items
      .filter((item) => matches(item, view))
      .sort((a, b) => {
        for (const { field, desc } of view.sorts) {
          const [av] = values(a, field),
            [bv] = values(b, field);
          if (!av && !bv) continue;
          if (!av || !bv) return av ? -1 : 1;
          const result = compare(field, av, bv);
          if (result) return desc ? -result : result;
        }
        return (
          (order.get(a.id) ?? Infinity) - (order.get(b.id) ?? Infinity) ||
          Number(a.status === "done") - Number(b.status === "done")
        );
      });
  }
  function color(item: ProjectItem, view: WorkView) {
    if (!view.colorBy) return;
    const [value] = values(item, view.colorBy);
    return options.get(view.colorBy)?.find((option) => option.id === value)?.color;
  }
  function canParent(id: string, parent: string) {
    let next: string | undefined = parent;
    while (next) {
      if (next === id) return false;
      next = rows.get(next)?.parentTask;
    }
    return true;
  }
  const grouped = [
    "stage",
    "priority",
    "owner",
    "state",
    "parentTask",
    ...work.fields.filter((f) => ["single", "cycle", "person", "checkbox"].includes(f.kind)).map((f) => f.id),
  ];
  const filterable = [...names].filter(
    ([key]) => key !== "parentTask" && !["file", "relation"].includes(fields.get(key)?.kind ?? ""),
  );
  return {
    rows,
    fields,
    names,
    fieldNames,
    grouped,
    filterable,
    options,
    values,
    matches,
    sorted,
    people,
    blocked,
    progress,
    canParent,
    relative,
    color,
  };
}

export function changeRows(
  work: ProjectWork,
  items: string[],
  ids: string[],
  field: string,
  values: string[],
  before?: string | null,
) {
  const rows = new Map(work.rows.map((row) => [row.taskId, row]));
  const moving = new Set(ids);
  const updates = ids.map((taskId) => {
    const row: WorkRow = rows.get(taskId) ?? { taskId, values: [] };
    if (field === "priority" || field === "stage" || field === "parentTask") return { ...row, [field]: values[0] };
    if (field === "owner" || !field) return row;
    const other = row.values.filter((cell) => cell.fieldId !== field);
    return { ...row, values: [...other, { fieldId: field, values }] };
  });
  for (const row of updates) rows.set(row.taskId, row);
  // Capture manual order only on an explicit move. Editing a cell must not promote its task.
  const present = new Set(items);
  const extra = work.rows.filter((row) => !present.has(row.taskId)).map((row) => row.taskId);
  const ordered = [...items, ...extra].map((taskId) => rows.get(taskId) ?? { taskId, values: [] });
  if (before === undefined) return { ...work, rows: ordered };
  const rest = ordered.filter((row) => !moving.has(row.taskId));
  const index = before ? rest.findIndex((row) => row.taskId === before) : -1;
  rest.splice(index < 0 ? rest.length : index, 0, ...updates);
  return { ...work, rows: rest };
}
