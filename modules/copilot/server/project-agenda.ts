import type { ProjectSlot } from "@open-workspace/copilot-contracts";
import type { ExecutionContext } from "@open-workspace/core/context";
import { isWorkspaceError } from "@open-workspace/core/errors";
import { scheduleProjectId } from "@open-workspace/core/projects";
import type { ProjectRecord } from "@open-workspace/core/projects";
import { addDays, epochMilliseconds, icalendarDstPolicy, instant } from "@open-workspace/intl/time";
import type { ITimeService } from "@open-workspace/intl/time";
import type { BusyTime } from "@open-workspace/server-core/busy";
import type { CapabilityRegistry } from "@open-workspace/server-core/capabilities";
import { dayOf } from "./hours.ts";

// Use the same first work block as the weekly task rule. A block reserves time, it does not predict completion.
const duration = 30 * 60_000;
export const reviewDays = 3;
type PlannedTask = {
  id: string;
  list: string;
  title: string;
  owner: { id: string };
  state: string;
  planned?: { startAt: string; endAt: string };
};

export type Overlaps = Map<string, { id: string; title: string }>;

/** At most one personal Tasks range read per check, even when the projects span several private cards. */
export function plannedOverlaps(
  registry: Pick<CapabilityRegistry, "definitions" | "execute">,
  actor: ExecutionContext,
  now: number,
  time: ITimeService,
) {
  const zone = actor.localization?.timeZone ?? "UTC";
  const until = time.dayBounds(addDays(dayOf(now, zone), reviewDays), zone).end;
  let loaded: Promise<Overlaps> | undefined;
  async function conflicts() {
    const found: Overlaps = new Map();
    if (!registry.definitions().some((row) => row.id === "todos.item.list")) return found;
    try {
      const { items } = (await registry.execute(
        "todos.item.list",
        { view: "open", from: instant(now), to: until, timeZone: zone },
        actor,
      )) as { items: PlannedTask[] };
      const blocks = items
        .flatMap((task) => {
          if (
            task.state !== "open" ||
            task.owner.id !== actor.actor.id ||
            !task.planned ||
            !scheduleProjectId(task.list)
          )
            return [];
          const start = Date.parse(task.planned.startAt),
            end = Date.parse(task.planned.endAt);
          if (end <= now || start >= Date.parse(until)) return [];
          return [{ task, start, end }];
        })
        .sort((a, b) => a.start - b.start || a.task.id.localeCompare(b.task.id));
      // Keep the two furthest-reaching projects on each side so a crowded day never needs all pairs.
      function scan(rows: typeof blocks, forward: boolean) {
        let candidates: typeof blocks = [];
        for (const row of rows) {
          const other = candidates.find((candidate) => candidate.task.list !== row.task.list);
          if (other && other.end > row.start && other.start < row.end && !found.has(row.task.id)) {
            found.set(row.task.id, { id: other.task.id, title: other.task.title });
          }
          candidates.push(row);
          candidates.sort((a, b) => (forward ? b.end - a.end : a.start - b.start));
          candidates = candidates
            .filter((candidate, index) => !index || candidate.task.list !== candidates[0].task.list)
            .slice(0, 2);
        }
      }
      scan(blocks, true);
      scan(blocks.reverse(), false);
    } catch (error) {
      if (
        !isWorkspaceError(error) ||
        !["not_found", "forbidden", "not_enabled", "not_configured", "unavailable"].includes(error.code)
      )
        throw error;
    }
    return found;
  }
  return async (project: ProjectRecord) => {
    if (
      !project.bindings.some(
        ({ taskSchedule: task }) =>
          task?.state === "open" &&
          task.assignee?.id === actor.actor.id &&
          task.projectList &&
          task.planned &&
          Date.parse(task.planned.endAt) > now &&
          Date.parse(task.planned.startAt) < Date.parse(until),
      )
    )
      return;
    return (loaded ??= conflicts());
  };
}

type CompletedTask = PlannedTask & {
  title?: string;
  completedAt?: string;
  completedBy?: string;
  ruleChanges?: { rule: string }[];
};

/** Derive local start times only from the employee's own completed work in currently visible projects.
 * A single busy day is not a habit. Count one observation per date and keep no task history in Copilot.
 */
export async function projectHours(
  registry: Pick<CapabilityRegistry, "definitions" | "execute">,
  actor: ExecutionContext,
  projects: ProjectRecord[],
  now: number,
  time: ITimeService,
  cleared?: number,
) {
  const hours = new Map<string, string>();
  const repeated = new Set<string>();
  const history = { hours, repeated };
  const zone = actor.localization?.timeZone;
  if (!zone || !registry.definitions().some((row) => row.id === "todos.item.list")) return history;
  const visible = new Set(projects.map((row) => row.id));
  const today = dayOf(now, zone);
  const since = Math.max(cleared ?? 0, epochMilliseconds(time.dayBounds(addDays(today, -30), zone).start));
  if (since >= now) return history;
  let items: CompletedTask[];
  try {
    ({ items } = (await registry.execute(
      "todos.item.list",
      { view: "done", from: instant(since), to: instant(now), timeZone: zone },
      actor,
    )) as { items: CompletedTask[] });
  } catch (error) {
    if (!isWorkspaceError(error)) throw error;
    return history;
  }
  const workDates = new Map<string, Set<string>>();
  const days = new Map<string, Map<string, string>>();
  for (const task of items) {
    if (
      task.state !== "done" ||
      !task.completedAt ||
      !task.planned ||
      task.owner.id !== actor.actor.id ||
      task.completedBy !== actor.actor.id ||
      task.ruleChanges?.some((change) => change.rule === "weeklyPlan")
    )
      continue;
    const project = scheduleProjectId(task.list);
    if (!project || !visible.has(project)) continue;
    const start = Date.parse(task.planned.startAt),
      done = Date.parse(task.completedAt);
    if (start < since || done < start || done > now || done > Date.parse(task.planned.endAt)) continue;
    const local = time.toLocal(task.planned.startAt, zone);
    const date = local.slice(0, 10),
      hour = local.slice(11, 16);
    if (task.title?.trim()) {
      // A repeated notification for the same unfinished item is not a workflow.
      const key = JSON.stringify([project, task.title]);
      const dates = workDates.get(key) ?? new Set<string>();
      dates.add(date);
      workDates.set(key, dates);
      if (dates.size >= reviewDays) repeated.add(key);
    }
    const samples = days.get(project) ?? new Map<string, string>();
    if (!samples.has(date) || hour < samples.get(date)!) samples.set(date, hour);
    days.set(project, samples);
  }
  for (const [project, samples] of days) {
    const recent = [...samples.keys()]
      .sort()
      .slice(-3)
      .map((date) => samples.get(date)!);
    const repeated = recent.find((hour, index) => recent.indexOf(hour) !== index);
    if (repeated) hours.set(project, repeated);
  }
  return history;
}

type Candidate = { slot: ProjectSlot; deadline: number; limit: number; preferred: number };

/** Only plan the person's own unscheduled work. An unknown prerequisite is not evidence of completion. */
function candidates(
  projects: ProjectRecord[],
  person: string,
  now: number,
  time: ITimeService,
  zone: string,
  preferred: Map<string, number>,
) {
  const today = dayOf(now, zone),
    horizon = addDays(today, reviewDays);
  const end = (date: string) => epochMilliseconds(time.dayBounds(date, zone).end);
  const tasks = new Map<string, Candidate>();
  const blocked = new Set<string>();
  for (const project of projects) {
    const states = new Map(
      project.bindings.flatMap(({ resource, taskSchedule }) =>
        taskSchedule ? [[resource.id, taskSchedule.state] as const] : [],
      ),
    );
    for (const { before, after } of project.plan?.dependencies ?? []) {
      if (states.get(before) !== "done") blocked.add(after);
    }
    const targets = new Map<string, number[]>();
    function target(id: string, date: number) {
      const dates = targets.get(id) ?? [];
      dates.push(date);
      targets.set(id, dates);
    }
    for (const row of project.plan?.baselines ?? []) target(row.taskId, end(row.end));
    for (const mark of project.plan?.milestones ?? []) {
      if (mark.done) continue;
      for (const id of mark.taskIds ?? []) target(id, end(mark.date));
    }
    // If a milestone names a dependent, reserve time for its open prerequisite first.
    for (const { before, after } of project.plan?.dependencies ?? []) {
      if (before === after || states.get(after) !== "open") continue;
      const dates = targets.get(after);
      if (dates?.length) target(before, Math.min(...dates));
    }
    const deadline = project.deadlineAt ? Date.parse(project.deadlineAt) : Infinity;
    for (const {
      taskSchedule: task,
      resource: { id },
      title,
    } of project.bindings) {
      if (
        !title ||
        task?.state !== "open" ||
        task.planned ||
        !task.editable ||
        task.version === undefined ||
        task.assignee?.id !== person
      )
        continue;
      const due = task.due?.at ? Date.parse(task.due.at) : task.due ? end(task.due.date) : Infinity;
      const dates = [deadline, due, ...(targets.get(id) ?? [])];
      const first = Math.min(...dates);
      if (first > end(horizon)) continue;
      // A missed date increases urgency. Still respect the next live commitment, including in another project.
      const limit = Math.min(...dates.filter((date) => date > now));
      const prior = tasks.get(id);
      if (prior && prior.deadline <= first) {
        prior.limit = Math.min(prior.limit, limit);
        continue;
      }
      tasks.set(id, {
        deadline: first,
        limit: Math.min(prior?.limit ?? Infinity, limit),
        preferred: preferred.get(project.id) ?? 0,
        slot: { projectId: project.id, taskId: id, title, version: task.version },
      });
    }
  }
  // Protect a deadline still achievable today before catch-up work. Feedback only breaks equal urgency.
  const tonight = end(today);
  const priority = (row: Candidate) => (row.limit <= tonight ? row.limit : Infinity);
  const ordered = [...tasks.values()].sort(
    (a, b) =>
      priority(a) - priority(b) ||
      a.deadline - b.deadline ||
      a.limit - b.limit ||
      b.preferred - a.preferred ||
      a.slot.taskId.localeCompare(b.slot.taskId),
  );
  for (const { slot } of ordered) if (blocked.has(slot.taskId)) slot.blocked = true;
  return ordered;
}

/** One set of calendar openings shared across projects and private notices. No titles go to Calendar or a model. */
export async function projectAgenda(
  projects: ProjectRecord[],
  context: ExecutionContext,
  now: number,
  time: ITimeService,
  busy: BusyTime,
  preferred: Map<string, number>,
  history?: () => Promise<Map<string, string>>,
): Promise<ProjectSlot[]> {
  const zone = context.localization?.timeZone;
  if (!zone || !busy.taskOpenings) return [];
  const ordered = candidates(projects, context.actor.id, now, time, zone, preferred);
  const ready = ordered.filter((row) => !row.slot.blocked);
  const today = dayOf(now, zone);
  const tonight = epochMilliseconds(time.dayBounds(today, zone).end);
  const habits = history && ready.some((row) => row.deadline > tonight) ? await history() : undefined;
  // Leave a whole minute for review. Only emit wall times that round-trip under Tasks' DST policy.
  const earliest = (Math.floor(now / 60_000) + 2) * 60_000;
  for (let day = 0; day <= reviewDays && ready.length; day++) {
    const bounds = time.dayBounds(addDays(today, day), zone);
    const from = Math.max(earliest, epochMilliseconds(bounds.start)),
      to = epochMilliseconds(bounds.end);
    if (to - from < duration || ready.every((row) => row.limit < from + duration)) continue;
    const spans = await busy.taskOpenings(context, { from, to, zone, item: ready[0].slot.taskId, duration });
    if (!spans) return [];
    const allocated: Candidate[] = [];
    for (const [a, b] of spans) {
      // Keep the offer stable while someone reads it. Never round away the last opening before a deadline.
      const aligned = Math.ceil(a / duration) * duration;
      const cutoff = Math.min(b, ...ready.map((row) => row.limit).filter((limit) => limit >= a + duration));
      let cursor =
        a === earliest &&
        Math.floor((cutoff - aligned) / duration) >= Math.min(ready.length, Math.floor((cutoff - a) / duration))
          ? aligned
          : a;
      while (cursor + duration <= b && ready.length) {
        const index = ready.findIndex((row) => row.limit >= cursor + duration);
        if (index < 0) break;
        const startAt = instant(cursor),
          endAt = instant(cursor + duration);
        const start = time.toLocal(startAt, zone),
          end = time.toLocal(endAt, zone);
        if (
          start >= end ||
          time.toInstant(start, zone, icalendarDstPolicy).instant !== startAt ||
          time.toInstant(end, zone, icalendarDstPolicy).instant !== endAt
        ) {
          cursor += 60_000;
          continue;
        }
        const [candidate] = ready.splice(index, 1);
        candidate.slot.block = { start, end, timeZone: zone, startAt, endAt };
        allocated.push(candidate);
        cursor += duration;
      }
      if (!ready.length) break;
    }
    // First secure capacity. Moving from the end preserves order and cannot push another task out of the day.
    if (!habits?.size) continue;
    for (let i = allocated.length - 1; i >= 0; i--) {
      const row = allocated[i],
        hour = habits.get(row.slot.projectId);
      if (!hour || row.deadline <= to) continue;
      const start = addDays(today, day) + "T" + hour + ":00";
      const startAt = time.toInstant(start, zone, icalendarDstPolicy).instant;
      if (!startAt || time.toLocal(startAt, zone) !== start) continue;
      const a = epochMilliseconds(startAt),
        b = a + duration;
      if (i && a < Date.parse(allocated[i - 1].slot.block!.endAt)) continue;
      if (i + 1 < allocated.length && b > Date.parse(allocated[i + 1].slot.block!.startAt)) continue;
      if (b > row.limit || !spans.some(([left, right]) => left <= a && right >= b)) continue;
      const endAt = instant(b),
        end = time.toLocal(endAt, zone);
      if (start >= end || time.toInstant(end, zone, icalendarDstPolicy).instant !== endAt) continue;
      row.slot.block = { start, end, timeZone: zone, startAt, endAt };
    }
  }
  const slots = ordered.map((row) => row.slot);
  return [...slots.filter((slot) => slot.block), ...slots.filter((slot) => !slot.block)];
}
