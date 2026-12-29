import type { JsonSchema } from "./capability.ts";

export const fieldKinds = [
  "single",
  "multiple",
  "text",
  "longText",
  "number",
  "percent",
  "currency",
  "person",
  "people",
  "date",
  "range",
  "checkbox",
  "url",
  "file",
  "cycle",
  "relation",
  "lookup",
  "rollup",
  "formula",
] as const;
export const workColors = ["slate", "blue", "teal", "green", "yellow", "orange", "red", "pink", "purple"] as const;
export const maxWorkGroupLevels = 5;
export const workColumns = [
  "title",
  "stage",
  "priority",
  "owner",
  "due",
  "state",
  "milestone",
  "blocked",
  "id",
  "author",
  "createdAt",
  "updated",
  "completedAt",
  "parentTask",
  "children",
] as const;
export const workOperators = [
  "is",
  "not",
  "contains",
  "empty",
  "filled",
  "before",
  "after",
  "today",
  "inWeek",
] as const;
export type WorkLayout = "list" | "board" | "calendar" | "gantt";
export interface WorkOption {
  id: string;
  name: string;
  color: (typeof workColors)[number];
}
export const workAggregates = ["sum", "average", "minimum", "maximum"] as const;
export const workArithmetic = ["add", "subtract", "multiply", "divide"] as const;
export interface WorkField {
  id: string;
  name: string;
  kind: (typeof fieldKinds)[number];
  options: WorkOption[];
  required?: boolean;
  defaults?: string[];
  currency?: string;
  cycleStart?: string;
  cycleDays?: number;
  sourceField?: string;
  operand?: string;
  operation?: (typeof workArithmetic)[number] | (typeof workAggregates)[number];
}
export interface WorkRow {
  taskId: string;
  stage?: string;
  priority?: string;
  parentTask?: string;
  values: { fieldId: string; values: string[] }[];
}

// Compare stored cells, even when a default stage or field value is displayed.
export function storedWorkValues(row: WorkRow | undefined, field: string) {
  if (field === "stage" || field === "priority" || field === "parentTask") return row?.[field] ? [row[field]] : [];
  return row?.values.find((cell) => cell.fieldId === field)?.values ?? [];
}

export interface WorkView {
  id: string;
  name: string;
  layout: WorkLayout;
  group: string;
  /** Additional list grouping fields, ordered from outermost to innermost. */
  subgroups?: string[];
  query: string;
  scope: string;
  any: boolean;
  filters: { field: string; op: (typeof workOperators)[number]; value: string }[];
  sorts: { field: string; desc: boolean }[];
  columns: { field: string; width?: number; pinned?: boolean }[];
  /** View-local headings survive hiding a column and never change its field identity. */
  columnNames?: { field: string; name: string }[];
  hidden: string[];
  colorBy?: string;
  swimlane?: string;
  columnLimit?: number;
  compact?: boolean;
  sliceBy?: string;
  measure?: string;
  aggregate?: (typeof workAggregates)[number] | "completion";
}
export interface ProjectActionSource {
  type: string;
  id: string;
  anchor?: { kind: string; id: string; at?: number; thread?: string };
}
export type ProjectHealth = "onTrack" | "atRisk" | "offTrack";
export interface ProjectUpdate {
  id: string;
  author: string;
  at: string;
  text: string;
  health: ProjectHealth;
  help?: string;
  next?: string;
}
export interface ProjectSubmission {
  taskId: string;
  author: string;
  at: string;
  message?: string;
}
export interface TaskThread {
  taskId: string;
  conversation: string;
  root: string;
}
export interface ProjectProgress {
  version: number;
  updates: ProjectUpdate[];
  pending: ProjectSubmission[];
  roomId?: string;
  teamId?: string;
  history?: (ProjectSubmission & { id: string; text: string; replyTo?: string })[];
}
export type ProgressChange = { projectId: string; version: number } & (
  | { action: "submit" | "withdraw"; taskId: string; message?: string }
  | {
      action: "publish";
      text: string;
      health: ProjectHealth;
      help?: string;
      next?: string;
      tasks: string[];
      confirm: true;
    }
  | { action: "team"; roomId?: string; teamId?: string }
);
export const projectOptionalTabs = [
  "people",
  "approvals",
  "graph",
  "related",
  "reference",
  "review",
  "automation",
] as const;
export type ProjectOptionalTab = (typeof projectOptionalTabs)[number];

export interface ProjectPreferences {
  pinnedTabs?: ProjectOptionalTab[];
  intake?: { form: string; response: string; status: "later" | "declined" | "clarify"; until?: string }[];
  views?: WorkView[];
  defaultView?: string;
  follows?: { projectId: string; kind: "project" | "task" | "approval"; id: string }[];
  portfolios?: { id: string; name: string; projects: string[] }[];
}
export type ProjectGate = {
  stage: string;
  taskId?: string;
  from?: string;
  required?: string[];
  owner?: string;
  field?: string;
  dependencies?: boolean;
  approval?: string;
};
export interface ProjectWork {
  gates?: ProjectGate[];
  stages: WorkOption[];
  fields: WorkField[];
  rows: WorkRow[];
  views: WorkView[];
  defaultView?: string;
}

const id = { type: "string", minLength: 1, maxLength: 256 };
const name = { type: "string", minLength: 1, maxLength: 100 };
const flag = { type: "boolean" };
const string = { type: "string", maxLength: 4000 };
const list = (items: JsonSchema, maxItems = 100) => ({ type: "array", maxItems, items });
const record = (required: string[], properties: Record<string, JsonSchema>) => ({
  type: "object" as const,
  additionalProperties: false,
  required,
  properties,
});
const options = list(record(["id", "name", "color"], { id, name, color: { type: "string", enum: [...workColors] } }));
const views = list(
  record(["id", "name", "layout", "group", "query", "scope", "any", "filters", "sorts", "columns", "hidden"], {
    id,
    name,
    layout: { type: "string", enum: ["list", "board", "calendar", "gantt"] },
    group: string,
    subgroups: list(id, maxWorkGroupLevels - 1),
    query: string,
    scope: { type: "string", enum: ["", "task", "event", "open"] },
    any: flag,
    filters: list(
      record(["field", "op", "value"], { field: id, op: { type: "string", enum: [...workOperators] }, value: string }),
    ),
    sorts: list(record(["field", "desc"], { field: id, desc: flag })),
    columns: list(
      record(["field"], { field: id, width: { type: "integer", minimum: 96, maximum: 480 }, pinned: flag }),
      120,
    ),
    columnNames: list(record(["field", "name"], { field: id, name }), 120),
    hidden: list(string),
    colorBy: id,
    swimlane: id,
    columnLimit: { type: "integer", minimum: 1, maximum: 9999 },
    compact: flag,
    sliceBy: id,
    measure: id,
    aggregate: { type: "string", enum: [...workAggregates, "completion"] },
  }),
);
export const projectPreferencesSchema = record([], {
  pinnedTabs: list({ type: "string", enum: [...projectOptionalTabs] }, projectOptionalTabs.length),
  intake: list(
    record(["form", "response", "status"], {
      form: id,
      response: id,
      status: { type: "string", enum: ["later", "declined", "clarify"] },
      until: id,
    }),
    2000,
  ),
  views,
  defaultView: id,
  portfolios: list(record(["id", "name", "projects"], { id, name, projects: list(id, 500) })),
  follows: list(
    record(["projectId", "kind", "id"], {
      projectId: id,
      kind: { type: "string", enum: ["project", "task", "approval"] },
      id,
    }),
    2000,
  ),
});
const health = { type: "string", enum: ["onTrack", "atRisk", "offTrack"] };
const updateFields = { text: { ...string, minLength: 1 }, health, help: string, next: string };
const signal = { taskId: id, author: id, at: id, message: id };
export const taskThreadSchema = record(["taskId", "conversation", "root"], { taskId: id, conversation: id, root: id });
export const progressSchema = record(["version", "updates", "pending"], {
  version: { type: "integer" },
  teamId: id,
  roomId: id,
  updates: list(record(["id", "at", "author", "text", "health"], { ...updateFields, id, author: id, at: id }), 10000),
  pending: list(record(["taskId", "author", "at"], signal), 10000),
  history: list(record(["taskId", "author", "at", "id", "text"], { ...signal, id, text: string, replyTo: id }), 10000),
});
export const progressChangeSchema = record(["projectId", "version", "action"], {
  projectId: id,
  version: { type: "integer", minimum: 0 },
  action: { type: "string", enum: ["submit", "withdraw", "publish", "team"] },
  taskId: id,
  message: id,
  teamId: id,
  roomId: id,
  ...updateFields,
  tasks: list(id, 10000),
  confirm: flag,
});

export const projectWorkSchema: JsonSchema = record(["stages", "fields", "rows", "views"], {
  stages: options,
  defaultView: id,
  fields: list(
    record(["id", "name", "kind", "options"], {
      id,
      name,
      kind: { type: "string", enum: [...fieldKinds] },
      options,
      required: flag,
      defaults: list(string),
      cycleStart: id,
      cycleDays: { type: "integer", minimum: 0, maximum: 365 },
      sourceField: id,
      operand: id,
      operation: { type: "string", enum: [...workArithmetic, ...workAggregates] },
      currency: { type: "string", pattern: "^[A-Z]{3}$" },
    }),
  ),
  rows: list(
    record(["taskId", "values"], {
      taskId: id,
      stage: id,
      priority: id,
      parentTask: id,
      values: list(record(["fieldId", "values"], { fieldId: id, values: list(string) })),
    }),
    20000,
  ),
  views,
  gates: list(
    record(["stage"], {
      stage: id,
      taskId: id,
      from: id,
      required: list(id),
      owner: id,
      field: id,
      dependencies: flag,
      approval: id,
    }),
    500,
  ),
});

export interface ProjectCellChange {
  taskId: string;
  field: string;
  values: string[];
  previous?: string[];
}
export interface ProjectWorkChange {
  projectId: string;
  expectedVersion: number;
  changes: ProjectCellChange[];
}
// Cycle IDs are calendar dates, independent of the viewer's locale or DST transitions.
// A zero length selects calendar months. Callers validate the dates before use.
export function cycleOf(field: WorkField, day: string, offset = 0) {
  const days = field.cycleDays;
  if (!days) {
    const start = new Date(day.slice(0, 7) + "-01T00:00:00Z");
    start.setUTCMonth(start.getUTCMonth() + offset);
    return start.toISOString().slice(0, 10);
  }
  const anchor = Date.parse(field.cycleStart!);
  const span = days * 86400000;
  const index = Math.floor((Date.parse(day) - anchor) / span);
  return new Date(anchor + (index + offset) * span).toISOString().slice(0, 10);
}

export function resolveCycle(field: WorkField | undefined, value: string, today: string) {
  if (field?.kind !== "cycle" || !["@current", "@previous", "@next"].includes(value)) return value;
  return cycleOf(field, today, value === "@current" ? 0 : value === "@next" ? 1 : -1);
}

export function computedField(kind?: string) {
  return kind === "formula" || kind === "lookup" || kind === "rollup";
}

export function numericField(kind?: string) {
  return kind === "number" || kind === "currency" || kind === "percent";
}

export function aggregateValues(op: string, values: number[]) {
  if (!values.length) return undefined;
  if (op === "minimum") return Math.min(...values);
  if (op === "maximum") return Math.max(...values);
  const sum = values.reduce((total, n) => total + n, 0);
  return op === "average" ? sum / values.length : sum;
}

// Project relationships are evaluated only after filtering unreadable rows. Calculations
// read source cells directly and cannot trigger another calculation or run user code.
export function workRelations(work: ProjectWork) {
  const rows = new Map(work.rows.map((row) => [row.taskId, row]));
  const fields = new Map(work.fields.map((field) => [field.id, field]));
  const children = new Map<string, string[]>();
  for (const { taskId, parentTask } of work.rows) {
    if (!parentTask) continue;
    const ids = children.get(parentTask) ?? [];
    ids.push(taskId);
    children.set(parentTask, ids);
  }
  function raw(id: string, key: string) {
    return rows.get(id)?.values.find((cell) => cell.fieldId === key)?.values ?? fields.get(key)?.defaults ?? [];
  }
  function values(id: string, key: string): string[] {
    const field = fields.get(key);
    if (!field?.sourceField || !computedField(field.kind)) return raw(id, key);
    const { sourceField, operand, operation } = field;
    let result: number | undefined;
    if (field.kind === "formula") {
      const a = Number(raw(id, sourceField)[0]),
        b = Number(raw(id, operand!)[0]);
      if (operation === "add") result = a + b;
      if (operation === "subtract") result = a - b;
      if (operation === "multiply") result = a * b;
      if (operation === "divide" && b) result = a / b;
    } else if (field.kind === "lookup") {
      const target = operand === "parentTask" ? rows.get(id)?.parentTask : raw(id, operand!)[0];
      return target ? raw(target, sourceField) : [];
    } else {
      const targets = operand === "children" ? (children.get(id) ?? []) : raw(id, operand!);
      result = aggregateValues(
        operation!,
        targets.flatMap((task) => raw(task, sourceField).map(Number)),
      );
    }
    return result !== undefined && Number.isFinite(result) ? [String(result)] : [];
  }
  return { fields, rows, children, values };
}

export function isWorkNumber(value: string, kind: string) {
  if (!/^-?(?:\d+\.?\d*|\.\d+)$/.test(value) || !Number.isFinite(Number(value))) return false;
  return kind !== "percent" || (Number(value) >= 0 && Number(value) <= 100);
}

export function defaultProjectWork(
  names = { planned: "To do", active: "In progress", review: "In review", ready: "Ready" },
): ProjectWork {
  return {
    fields: [],
    views: [],
    rows: [],
    stages: [
      { id: "planned", name: names.planned, color: "slate" },
      { id: "active", name: names.active, color: "blue" },
      { id: "review", name: names.review, color: "purple" },
      { id: "ready", name: names.ready, color: "teal" },
    ],
  };
}

export interface ProjectWorkQuery {
  projectIds: string[];
  query?: string;
  fields?: string[];
  filters?: { field: string; value: string }[];
  downstreamOf?: string;
  finishAt?: string;
  owner?: string;
  stage?: string;
  dueBefore?: string;
  filter?: "open" | "all" | "blocked" | "late" | "unscheduled" | "waiting";
  offset?: number;
  limit?: number;
}
export interface ProjectWorkItem {
  taskId: string;
  projectId: string;
  projectVersion: number;
  title: string;
  ownerId?: string;
  owner?: string;
  stage: string;
  due?: string;
  state: string;
  overdue: boolean;
  blockedBy: string[];
  downstream: number;
  parentTask?: string;
  childCount?: number;
  childDone?: number;
  fieldValues?: WorkRow["values"];
  plannedStart?: string;
  projectedEnd?: string;
  milestones?: string[];
  plannedMinutes?: number;
}
export interface Workload {
  ownerId?: string;
  owner?: string;
  count: number;
  plannedMinutes: number;
  unscheduled: number;
  overlaps: number;
}
export interface ProjectWorkResult {
  items: ProjectWorkItem[];
  total: number;
  workload: Workload[];
  blocked: number;
  late: number;
  partial: boolean;
}
export const handoffReasons = ["path", "fields", "file", "approval", "dependencies", "version", "restricted"] as const;
export interface HandoffCheck {
  reasons: (typeof handoffReasons)[number][];
  owner?: string;
  fields: string[];
  blocking: string[];
}
export const workChangeSchema = record(["projectId", "expectedVersion", "changes"], {
  projectId: id,
  expectedVersion: { type: "integer", minimum: 1 },
  changes: {
    ...list(
      record(["taskId", "field", "values"], { taskId: id, field: id, values: list(string), previous: list(string) }),
      500,
    ),
    minItems: 1,
  },
});
const count = { type: "integer", minimum: 0 };
export const workQuerySchema = record(["projectIds"], {
  query: string,
  fields: list(id),
  filters: list(record(["field", "value"], { field: id, value: string })),
  projectIds: { ...list(id, 50), minItems: 1 },
  downstreamOf: id,
  finishAt: id,
  owner: id,
  stage: id,
  dueBefore: id,
  filter: { type: "string", enum: ["open", "all", "blocked", "late", "unscheduled", "waiting"] },
  offset: count,
  limit: { type: "integer", minimum: 1, maximum: 200 },
});
const ownerFields = { owner: string, ownerId: id };
export const workResultSchema = record(["total", "partial", "workload", "blocked", "late", "items"], {
  total: count,
  partial: flag,
  blocked: count,
  late: count,
  items: list(
    record(["taskId", "projectId", "projectVersion", "title", "stage", "state", "overdue", "blockedBy", "downstream"], {
      taskId: id,
      projectId: id,
      projectVersion: { type: "integer", minimum: 1 },
      title: string,
      ...ownerFields,
      stage: id,
      due: id,
      state: id,
      overdue: flag,
      blockedBy: list(id, 10000),
      downstream: count,
      parentTask: id,
      childCount: count,
      childDone: count,
      fieldValues: list(record(["fieldId", "values"], { fieldId: id, values: list(string) })),
      plannedStart: string,
      projectedEnd: string,
      milestones: list(id, 10000),
      plannedMinutes: count,
    }),
    200,
  ),
  workload: {
    type: "array",
    items: record(["count", "plannedMinutes", "unscheduled", "overlaps"], {
      ...ownerFields,
      count,
      plannedMinutes: count,
      unscheduled: count,
      overlaps: count,
    }),
  },
});
export const handoffSchema = record(["reasons", "fields", "blocking"], {
  reasons: list({ type: "string", enum: [...handoffReasons] }),
  fields: list(id),
  owner: id,
  blocking: list(id, 10000),
});
