import type { ExecutionContext } from "@open-workspace/core/context";
import { WorkspaceError } from "@open-workspace/core/errors";
import { defaultProjectWork } from "@open-workspace/core/projects";
import type {
  ProjectRecord,
  ProjectWorkChange,
  ProjectWorkItem,
  ProjectWorkQuery,
  ProjectWorkResult,
  Workload,
  WorkRow,
} from "@open-workspace/core/projects";
import { isPlainDate } from "@open-workspace/intl/time";
import type { ProjectsService } from "./project-service.ts";

type WorkService = Pick<ProjectsService, "getGoal" | "updateGoal">;
type Entry = ProjectWorkItem & { start?: number; end?: number };

// Aggregate after authorization and filtering. A task linked into two projects consumes time only once.
function workload(entries: Entry[]) {
  const groups = new Map<string, Workload>();
  const ends = new Map<string, { end: number; conflict: boolean }>();
  for (const task of entries
    .filter((row) => row.state !== "done")
    .sort((a, b) => (a.start ?? Infinity) - (b.start ?? Infinity))) {
    const key = task.ownerId ?? "";
    const group = groups.get(key) ?? {
      ownerId: task.ownerId,
      owner: task.owner,
      count: 0,
      plannedMinutes: 0,
      unscheduled: 0,
      overlaps: 0,
    };
    group.count++;
    if (task.start === undefined || task.end === undefined) group.unscheduled++;
    else {
      const prior = ends.get(key);
      const conflict = !!(key && prior && task.start < prior.end);
      // Count every affected task once, including the first in an overlapping group.
      if (conflict) group.overlaps += prior?.conflict ? 1 : 2;
      group.plannedMinutes += task.plannedMinutes ?? 0;
      ends.set(key, { end: Math.max(task.end, prior?.end ?? -Infinity), conflict });
    }
    groups.set(key, group);
  }
  return [...groups.values()].sort((a, b) => b.overlaps - a.overlaps || b.count - a.count);
}

// Walk only readable, unfinished branches. Preserve each task's elapsed duration and consume any slack first.
// A missing scheduled interval stops date propagation, but its downstream links still belong in the preview.
function downstream(goal: ProjectRecord, open: Set<string>, root: string, finish?: string) {
  const schedule = new Map(
    goal.bindings.flatMap((b) => (b.taskSchedule?.planned ? [[b.resource.id, b.taskSchedule.planned] as const] : [])),
  );
  const edges = new Map<string, string[]>();
  for (const { before, after } of goal.plan?.dependencies ?? []) {
    if (!open.has(before) || !open.has(after)) continue;
    const targets = edges.get(before) ?? [];
    targets.push(after);
    edges.set(before, targets);
  }
  const incoming = new Map<string, number>();
  if (!open.has(root)) return new Map<string, number | undefined>();
  const reachable = new Set([root]);
  for (const id of reachable) {
    for (const next of edges.get(id) ?? []) {
      reachable.add(next);
      incoming.set(next, (incoming.get(next) ?? 0) + 1);
    }
  }
  const result = new Map<string, number | undefined>();
  const ends = new Map<string, number>();
  const start = finish ?? schedule.get(root)?.endAt;
  if (start) ends.set(root, Date.parse(start));
  const queue = [root];
  const earliest = new Map<string, number>();
  for (const id of queue) {
    for (const next of edges.get(id) ?? []) {
      const end = ends.get(id);
      if (end !== undefined) earliest.set(next, Math.max(end, earliest.get(next) ?? -Infinity));
      const remaining = incoming.get(next)! - 1;
      incoming.set(next, remaining);
      if (remaining) continue;
      const interval = schedule.get(next);
      const after = earliest.get(next);
      if (interval && after !== undefined) {
        const delay = Math.max(0, after - Date.parse(interval.startAt));
        ends.set(next, Date.parse(interval.endAt) + delay);
      }
      result.set(next, ends.get(next));
      queue.push(next);
    }
  }
  return result;
}

function collect(goal: ProjectRecord, input: ProjectWorkQuery, me: string, entries: Map<string, Entry>) {
  const stages = new Map(goal.plan?.work?.rows.map((row) => [row.taskId, row.stage]));
  const open = new Set(
    goal.bindings
      .filter((b) => b.taskSchedule && !["done", "dismissed"].includes(b.taskSchedule.state))
      .map((b) => b.resource.id),
  );
  const projection = input.downstreamOf ? downstream(goal, open, input.downstreamOf, input.finishAt) : undefined;
  const marks = new Map<string, string[]>();
  if (projection)
    for (const mark of goal.plan?.milestones ?? []) {
      if (mark.done) continue;
      for (const id of mark.taskIds) {
        const ids = marks.get(id) ?? [];
        ids.push(mark.id);
        marks.set(id, ids);
      }
    }
  const blocked = new Map<string, string[]>();
  const next = new Map<string, number>();
  for (const { before, after } of goal.plan?.dependencies ?? []) {
    if (!open.has(before) || !open.has(after)) continue;
    const links = blocked.get(after) ?? [];
    links.push(before);
    blocked.set(after, links);
    next.set(before, (next.get(before) ?? 0) + 1);
  }
  for (const b of goal.bindings) {
    const task = b.taskSchedule;
    if (!task || task.state === "dismissed" || (task.state === "done" && input.filter !== "all")) continue;
    const taskId = b.resource.id;
    if (projection && !projection.has(taskId)) continue;
    const stage = stages.get(taskId) ?? "planned";
    const ownerId = task.assignee?.id;
    if (input.owner && ownerId !== (input.owner === "@me" ? me : input.owner)) continue;
    if (input.stage && stage !== input.stage) continue;
    if (input.dueBefore && (!task.due || task.due.date >= input.dueBefore)) continue;
    const blockedBy = blocked.get(taskId) ?? [];
    if (
      (input.filter === "late" && !task.overdue) ||
      (input.filter === "blocked" && !blockedBy.length) ||
      (input.filter === "unscheduled" && task.planned) ||
      (input.filter === "waiting" && (task.createdBy?.id !== me || !ownerId || ownerId === me))
    )
      continue;
    const existing = entries.get(taskId);
    // Keep a link to the most actionable readable occurrence of a shared task.
    if (existing && (existing.blockedBy.length || !blockedBy.length)) continue;
    const row: Entry = {
      projectId: goal.id,
      taskId,
      title: b.title ?? taskId,
      ownerId,
      owner: task.assignee?.name,
      stage,
      state: task.state,
      due: task.due?.date,
      overdue: task.overdue,
      blockedBy,
      downstream: next.get(taskId) ?? 0,
    };
    if (projection) {
      const end = projection.get(taskId);
      if (end !== undefined && Number.isFinite(new Date(end).getTime())) row.projectedEnd = new Date(end).toISOString();
      row.milestones = marks.get(taskId) ?? [];
    }
    if (task.planned) {
      row.plannedStart = task.planned.startAt;
      row.start = Date.parse(task.planned.startAt);
      row.end = Date.parse(task.planned.endAt);
      row.plannedMinutes = Math.max(0, Math.round((row.end - row.start) / 60000));
    }
    entries.set(taskId, row);
  }
}

export async function queryWork(
  service: WorkService,
  context: ExecutionContext,
  input: ProjectWorkQuery,
): Promise<ProjectWorkResult> {
  if (input.dueBefore && !isPlainDate(input.dueBefore))
    throw new WorkspaceError("invalid_input", "Choose a calendar date.");
  if (
    (input.downstreamOf && input.projectIds.length !== 1) ||
    (input.finishAt &&
      (!input.downstreamOf ||
        !/^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(?:\.\d+)?Z$/.test(input.finishAt) ||
        !Number.isFinite(Date.parse(input.finishAt))))
  ) {
    throw new WorkspaceError(
      "invalid_input",
      "Choose a single project, a starting task and an optional UTC finish time.",
    );
  }
  const entries = new Map<string, Entry>();
  let partial = false;
  const ids = [...new Set(input.projectIds)];
  for (let i = 0; i < ids.length; i += 3) {
    const projects = await Promise.all(
      ids.slice(i, i + 3).map(async (id) => {
        try {
          return await service.getGoal(context, id, context.localization?.timeZone ?? "UTC", true);
        } catch (error) {
          if (!(error instanceof WorkspaceError) || !["not_found", "forbidden"].includes(error.code)) throw error;
          partial = true;
        }
      }),
    );
    for (const goal of projects) if (goal) collect(goal, input, context.actor.id, entries);
  }
  const rows = [...entries.values()].sort(
    (a, b) =>
      Number(b.overdue) - Number(a.overdue) ||
      (a.due ?? "~").localeCompare(b.due ?? "~") ||
      a.taskId.localeCompare(b.taskId),
  );
  const offset = input.offset ?? 0;
  return {
    total: rows.length,
    partial,
    workload: workload(rows),
    late: rows.filter((row) => row.overdue).length,
    blocked: rows.filter((row) => row.blockedBy.length).length,
    items: rows.slice(offset, offset + (input.limit ?? 50)).map(({ start: _start, end: _end, ...item }) => item),
  };
}

export async function changeWork(service: WorkService, context: ExecutionContext, input: ProjectWorkChange) {
  const goal = await service.getGoal(context, input.projectId);
  const work = goal.plan?.work ?? defaultProjectWork();
  const rows = new Map<string, WorkRow>(work.rows.map((row) => [row.taskId, row]));
  const ids = new Set(goal.bindings.filter((b) => b.resource.type === "todos.item").map((b) => b.resource.id));
  const taken = new Set<string>();
  for (const { taskId, field, values, previous } of input.changes) {
    const key = JSON.stringify([taskId, field]);
    if (!ids.has(taskId) || taken.has(key))
      throw new WorkspaceError("invalid_input", "Select each readable task cell once.");
    taken.add(key);
    const row: WorkRow = rows.get(taskId) ?? { taskId, values: [] };
    const special = field === "stage" || field === "priority";
    const before = special
      ? row[field]
        ? [row[field]]
        : []
      : (row.values.find((cell) => cell.fieldId === field)?.values ?? []);
    // A precise before image permits an unrelated edit to land between read and write.
    if (
      (input.expectedVersion !== goal.version && (!previous || input.expectedVersion > goal.version)) ||
      (previous && JSON.stringify(previous) !== JSON.stringify(before))
    ) {
      throw new WorkspaceError("precondition_failed", "This cell changed. Read the current values before retrying.");
    }
    if (special) {
      if (values.length > 1) throw new WorkspaceError("invalid_input", "Select a single stage or priority.");
      rows.set(taskId, { ...row, [field]: values[0] });
    } else {
      rows.set(taskId, {
        ...row,
        values: [...row.values.filter((cell) => cell.fieldId !== field), { fieldId: field, values }],
      });
    }
  }
  const result = await service.updateGoal(context, {
    projectId: goal.id,
    expectedVersion: goal.version,
    work: { ...work, rows: [...rows.values()] },
  });
  return { version: result.version, changed: taken.size };
}
