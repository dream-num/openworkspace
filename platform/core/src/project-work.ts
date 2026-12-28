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
] as const;
export const workColors = ["slate", "blue", "teal", "green", "yellow", "orange", "red", "pink", "purple"] as const;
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
export interface WorkField {
  id: string;
  name: string;
  kind: (typeof fieldKinds)[number];
  options: WorkOption[];
  required?: boolean;
  defaults?: string[];
  currency?: string;
}
export interface WorkRow {
  taskId: string;
  stage?: string;
  priority?: string;
  values: { fieldId: string; values: string[] }[];
}
export interface WorkView {
  id: string;
  name: string;
  layout: WorkLayout;
  group: string;
  query: string;
  scope: string;
  any: boolean;
  filters: { field: string; op: (typeof workOperators)[number]; value: string }[];
  sorts: { field: string; desc: boolean }[];
  columns: { field: string; width?: number; pinned?: boolean }[];
  hidden: string[];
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
    hidden: list(string),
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
      currency: { type: "string", pattern: "^[A-Z]{3}$" },
    }),
  ),
  rows: list(
    record(["taskId", "values"], {
      taskId: id,
      stage: id,
      priority: id,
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
  title: string;
  ownerId?: string;
  owner?: string;
  stage: string;
  due?: string;
  state: string;
  overdue: boolean;
  blockedBy: string[];
  downstream: number;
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
    record(["taskId", "projectId", "title", "stage", "state", "overdue", "blockedBy", "downstream"], {
      taskId: id,
      projectId: id,
      title: string,
      ...ownerFields,
      stage: id,
      due: id,
      state: id,
      overdue: flag,
      blockedBy: list(id, 10000),
      downstream: count,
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
