import { randomUUID } from "node:crypto";
import { projectAlertKinds } from "@open-workspace/copilot-contracts";
import type { AgentNotice, ProjectAlert } from "@open-workspace/copilot-contracts";
import type { ExecutionContext } from "@open-workspace/core/context";
import { isWorkspaceError } from "@open-workspace/core/errors";
import { PROJECT_CAPABILITIES, roleCanCollectEvidence } from "@open-workspace/core/projects";
import type { ProjectRecord, ProjectSuggestion } from "@open-workspace/core/projects";
import { addDays } from "@open-workspace/intl/time";
import type { ITimeService } from "@open-workspace/intl/time";
import { fingerprintOf } from "@open-workspace/server-core/capabilities";
import type { CapabilityRegistry } from "@open-workspace/server-core/capabilities";
import type { AiFeedbackStore } from "./feedback-repository.ts";
import { dayOf, workingToday } from "./hours.ts";
import { plannedSteps, planningFacts, planningRequest } from "./notice-planning.ts";
import { plannedOverlaps, reviewDays } from "./project-agenda.ts";
import type { Overlaps } from "./project-agenda.ts";
import type { CopilotRepository, StoredWork } from "./repository.ts";
import type { Routine } from "./work.ts";

type Registry = Pick<CapabilityRegistry, "definitions" | "execute">;
type Review = NonNullable<StoredWork["projectReview"]>;
type Page = { suggestions: ProjectSuggestion[]; nextCursor?: Review["cursor"] };
const pageSize = 12;

function priority(a: ProjectAlert, b: ProjectAlert) {
  return projectAlertKinds.indexOf(a.kind) - projectAlertKinds.indexOf(b.kind) || a.date.localeCompare(b.date);
}

// Keep the earliest actionable item in each category. Renames and unrelated edits do not trigger another notice.
function signals(project: ProjectRecord, now: number, zone: string, person: string, overlaps?: Overlaps) {
  const today = dayOf(now, zone);
  const horizon = addDays(today, reviewDays);
  const selected = new Map<ProjectAlert["kind"], { id: string; item: ProjectAlert }>();
  function add(kind: ProjectAlert["kind"], id: string, title: string, date: string) {
    const previous = selected.get(kind);
    const count = (previous?.item.count ?? 0) + 1;
    if (previous && (previous.item.date < date || (previous.item.date === date && previous.id <= id))) {
      previous.item.count = count;
    } else {
      selected.set(kind, { id, item: { kind, title, date, count } });
    }
  }
  if (project.deadlineAt) {
    const deadline = Date.parse(project.deadlineAt);
    const date = dayOf(deadline, zone);
    if (deadline < now) add("deadline", project.id, project.title, date);
    else if (date <= horizon) add("approaching", project.id, project.title, date);
  }
  const baseline = new Map(project.plan?.baselines?.map((row) => [row.taskId, row.end]));
  const open = new Map(
    project.bindings.flatMap(({ resource, title, taskSchedule }) =>
      title && taskSchedule?.state === "open"
        ? [[resource.id, { id: resource.id, title, task: taskSchedule }] as const]
        : [],
    ),
  );
  const prerequisites = new Map<string, string>();
  const conflicts = new Set<string>();
  for (const { before, after } of project.plan?.dependencies ?? []) {
    const first = open.get(before),
      next = open.get(after);
    if (!first || !next) continue;
    const conflict =
      first.task.planned &&
      next.task.planned &&
      Date.parse(first.task.planned.endAt) > Date.parse(next.task.planned.startAt);
    if (!prerequisites.has(after) || conflict) prerequisites.set(after, before);
    if (conflict) conflicts.add(after);
  }
  for (const { taskSchedule: task, resource, title } of project.bindings) {
    if (!task || !title || task.state !== "open") continue;
    if (task.planned && overlaps?.has(resource.id))
      add("overlap", resource.id, title, dayOf(Date.parse(task.planned.startAt), zone));
    const due = task.due?.at ? dayOf(Date.parse(task.due.at), zone) : task.due?.date;
    if (task.overdue && due) {
      add("overdue", resource.id, title, due);
      continue;
    }
    const end = baseline.get(resource.id);
    if (end && end < today) {
      add("behind", resource.id, title, end);
      continue;
    }
    if (!task.planned) {
      if (due && due <= horizon && task.assignee?.id === person && task.editable)
        add("unplanned", resource.id, title, due);
      continue;
    }
    const planned = Date.parse(task.planned.endAt);
    // A work block ending at midnight still belongs to the preceding local day.
    const finish = dayOf(planned - 1, zone);
    if (end && finish > end) add("behind", resource.id, title, end);
    else if (due && (task.due?.at ? planned > Date.parse(task.due.at) : finish > due))
      add("behind", resource.id, title, due);
    else if (conflicts.has(resource.id))
      add("conflict", resource.id, title, dayOf(Date.parse(task.planned.startAt), zone));
  }
  for (const milestone of project.plan?.milestones ?? []) {
    if (milestone.done || milestone.date > horizon) continue;
    const kind = milestone.date < today ? "missed" : milestone.date === today ? "today" : "milestone";
    add(kind, milestone.id, milestone.title, milestone.date);
  }
  // Only attach a next step to a source the caller can still read. A dependency is evidence of order, not of blame.
  function link(id?: string) {
    const task = id && open.get(id);
    if (task) return { id: task.id, title: task.title };
  }
  return Array.from(selected.values(), ({ id, item }) => {
    if (item.kind === "overlap") {
      item.taskId = id;
      item.overlapWith = overlaps?.get(id);
    } else if (
      item.kind === "overdue" ||
      item.kind === "behind" ||
      item.kind === "conflict" ||
      item.kind === "unplanned"
    ) {
      item.taskId = id;
      item.prerequisite = link(prerequisites.get(id));
    } else if (item.kind === "milestone" || item.kind === "today" || item.kind === "missed") {
      const mark = project.plan?.milestones.find((row) => row.id === id);
      const named = new Set(
        [...selected.values()].filter((row) => ["unplanned", "overdue"].includes(row.item.kind)).map((row) => row.id),
      );
      item.openTask = link(mark?.taskIds?.find((task) => open.has(task) && !named.has(task)));
    }
    const native =
      item.kind === "overdue" && ![...open.values()].some(({ task }) => task.overdue && task.assignee?.id !== person);
    return {
      key: fingerprintOf("project-followup", [
        item.kind,
        id,
        item.date,
        ...(item.overlapWith ? [item.overlapWith.id] : []),
      ]),
      item,
      native,
    };
  }).sort((a, b) => priority(a.item, b.item));
}

async function progress(
  registry: Registry,
  acting: ExecutionContext,
  projectId: string,
  now: number,
  overlaps?: ReturnType<typeof plannedOverlaps>,
) {
  const zone = acting.localization?.timeZone ?? "UTC";
  try {
    const project = (await registry.execute(
      PROJECT_CAPABILITIES.goalGet,
      {
        projectId,
        scheduleZone: zone,
        taskBindingsOnly: true,
      },
      acting,
    )) as ProjectRecord;
    if (project.state !== "active" || project.workspaceId !== acting.workspace || project.id !== projectId) return;
    const person = acting.actor.id;
    if (
      project.ownerId !== person &&
      !project.participants.some((p) => p.userId === person && roleCanCollectEvidence(p.role))
    )
      return;
    return { project, signals: signals(project, now, zone, person, await overlaps?.(project)) };
  } catch (error) {
    if (!isWorkspaceError(error) || !["not_found", "forbidden", "not_enabled", "not_configured"].includes(error.code))
      throw error;
  }
}

export const projectSubject = (id: string) => fingerprintOf("project-review", id);

// Learn only from explicit ratings on the person's own recent deliveries. Deletion or clearing the thread takes
// effect on the next read. A group rating applies to that digest, never to the individual projects in it.
export async function projectPreferences(
  repository: CopilotRepository,
  feedback: Pick<AiFeedbackStore, "listFeedback"> | undefined,
  context: ExecutionContext,
  session: string,
  work: StoredWork,
) {
  const preferred = new Map<string, number>(),
    quieter = new Set<string>(),
    skipRepeat = new Set<string>();
  const result = { preferred, quieter, skipRepeat, remember: !!feedback };
  if (!feedback) return result;
  const { workspace, actor } = context;
  const recent = await repository.notices(workspace, session, 50);
  const deliveries = new Map(
    recent
      .filter((entry) => entry.projectReview && entry.at > (work.conversationClearedAt ?? 0))
      .map((entry) => [entry.id, entry.projectSubjects]),
  );
  if (!deliveries.size) return result;
  const ratings = await feedback.listFeedback(workspace, { userId: actor.id, explicitOnly: true, limit: 50 });
  const rated = new Set<string>();
  for (const row of ratings) {
    if (row.outputKind !== "proactive_message" || !row.verdict || rated.has(row.outputId)) continue;
    const subjects = deliveries.get(row.outputId);
    if (!subjects) continue;
    rated.add(row.outputId);
    if (row.verdict !== "good") skipRepeat.add(row.outputId);
    if (subjects.length !== 1 || preferred.has(subjects[0]) || quieter.has(subjects[0])) continue;
    if (row.verdict === "good") preferred.set(subjects[0], row.createdAt);
    else quieter.add(subjects[0]);
  }
  return result;
}

/** Resolve only the most recent delivery for each project, using the employee's current agent permissions. */
export async function currentProjects(
  registry: Registry,
  acting: ExecutionContext,
  review: Review,
  notice: string,
  now: number,
  records?: ProjectRecord[],
  overlaps?: ReturnType<typeof plannedOverlaps>,
) {
  const projects: NonNullable<AgentNotice["projects"]> = [];
  for (const row of review.alerts) {
    if (row.notice !== notice) continue;
    const current = await progress(
      registry,
      acting,
      row.id,
      now,
      row.reasons.some((reason) => reason.kind === "overlap") ? overlaps : undefined,
    ).catch((error) => {
      // A temporary outage in Projects must not prevent reading the rest of the private thread.
      if (!isWorkspaceError(error) || error.code !== "unavailable") throw error;
      return undefined;
    });
    if (!current) continue;
    const items = current.signals
      .filter((signal) => row.reasons.some((reason) => reason.key === signal.key))
      .map((signal) => signal.item);
    if (items.length) {
      records?.push(current.project);
      const facts = planningFacts(current.project, items, acting.actor.id);
      projects.push({
        id: row.id,
        title: current.project.title,
        items,
        ...(row.reminder && { reminder: row.reminder }),
        ...(row.followUp && { followUp: true }),
        ...(facts.delegated && { delegated: true }),
        ...(row.plan?.basis === facts.basis && { steps: row.plan.steps }),
      });
    }
  }
  return projects.sort((a, b) => priority(a.items[0], b.items[0]));
}

export function projectFollowups(options: {
  registry: Registry;
  repository: CopilotRepository;
  time: ITimeService;
  now(): number;
  active(context: ExecutionContext): Promise<boolean>;
  acting(context: ExecutionContext): Promise<ExecutionContext>;
  preferences(context: ExecutionContext, work: StoredWork): ReturnType<typeof projectPreferences>;
  plan?(context: ExecutionContext, request: ReturnType<typeof planningRequest>, signal: AbortSignal): Promise<unknown>;
  register?(context: ExecutionContext, id: string): Promise<void>;
  deliver(
    store: CopilotRepository,
    context: ExecutionContext,
    id: string,
    subjects: string[],
    quiet: boolean,
  ): Promise<void>;
}): Routine {
  const { registry, repository } = options;
  const available = () => {
    const ids = new Set(registry.definitions().map((item) => item.id));
    return ids.has(PROJECT_CAPABILITIES.goalList) && ids.has(PROJECT_CAPABILITIES.goalGet);
  };
  return {
    id: "projectFollowups",
    due: available,
    probe: async () => available(),
    async run(context, at, signal) {
      if (context.role === "guest" || !(await workingToday(registry, context, at))) return;
      const { workspace, actor } = context;
      const work = await repository.work(workspace, actor.id);
      if (!work) return;
      const previous = work.projectReview;
      const zone = context.localization?.timeZone ?? "UTC";
      const today = dayOf(at, zone);
      const acting = await options.acting(context);
      let page: Page;
      try {
        page = (await registry.execute(
          PROJECT_CAPABILITIES.goalList,
          {
            suggest: true,
            state: "active",
            scope: "mine",
            limit: pageSize,
            ...(previous?.cursor && { suggestionCursor: previous.cursor }),
          },
          acting,
        )) as Page;
      } catch (error) {
        if (isWorkspaceError(error) && ["forbidden", "not_enabled", "not_configured", "not_found"].includes(error.code))
          return;
        throw error;
      }
      const started = previous?.cursor ? previous.started : at;
      const revision = randomUUID();
      const alerts = new Map(previous?.alerts.map((row) => [row.id, row]));
      const preferences = page.suggestions.length ? await options.preferences(context, work) : undefined;
      const overlaps = plannedOverlaps(registry, acting, at, options.time);
      const prepare: { id: string; facts: ReturnType<typeof planningFacts> }[] = [];
      let interrupt = false;
      for (const { id } of page.suggestions) {
        signal.throwIfAborted();
        const current = await progress(registry, acting, id, at, overlaps);
        const reasons = current?.signals.map(({ key, item }) => ({ kind: item.kind, key, count: item.count })) ?? [];
        if (!reasons.length) {
          alerts.delete(id);
          continue;
        }
        const prior = alerts.get(id);
        // Clearing the earliest task changes the example, but fewer outstanding tasks need no new interruption.
        const covered =
          prior &&
          reasons.every((reason) =>
            prior.reasons.some(
              (old) =>
                old.kind === reason.kind &&
                (old.count > reason.count || (old.count === reason.count && old.key === reason.key)),
            ),
          );
        // Count only distinct working days actually observed. Give a persistent issue one second look.
        const persistent = reasons.some((reason) =>
          ["deadline", "missed", "overdue", "behind", "conflict", "overlap"].includes(reason.kind),
        );
        const unchanged =
          persistent &&
          covered &&
          reasons.length === prior.reasons.length &&
          reasons.every((reason) => prior.reasons.some((old) => old.key === reason.key && old.count === reason.count));
        const days = unchanged ? (prior.daysOpen ?? 0) : 0;
        const daysOpen = unchanged && today > dayOf(prior.checked, zone) ? Math.min(2, days + 1) : days;
        const cleared =
          work.conversationClearedAt !== undefined && (prior?.deliveredAt ?? 0) <= work.conversationClearedAt;
        const quiet = preferences?.quieter.has(projectSubject(id));
        // A person who has already reserved time gets a chance to use the block before another nudge.
        const planned = current?.signals.every(({ item }) => {
          if (!item.taskId || item.kind === "conflict" || item.kind === "overlap") return false;
          const task = current.project.bindings.find((row) => row.resource.id === item.taskId)?.taskSchedule;
          return task?.assignee?.id === actor.id && task.planned && Date.parse(task.planned.endAt) > at;
        });
        const repeat =
          prior !== undefined &&
          days < 2 &&
          daysOpen === 2 &&
          !planned &&
          !cleared &&
          !quiet &&
          !preferences?.skipRepeat.has(prior.notice);
        const deliver = !covered || repeat;
        // Tasks already notifies owners on the due day and when late. Keep the actionable plan in Chat.
        if (
          deliver &&
          current?.signals.some(({ native, item, key }) => {
            if (native) return false;
            // Refresh a running queue in private. A replacement task alone is no reason to interrupt again.
            if (
              item.kind === "unplanned" &&
              (item.date <= addDays(today, 1) || prior?.reasons.some((old) => old.kind === "unplanned"))
            )
              return false;
            if (!repeat && prior?.reasons.some((old) => old.key === key && old.count >= item.count)) return false;
            return !quiet || ["deadline", "missed", "today", "overdue", "conflict", "overlap"].includes(item.kind);
          })
        )
          interrupt = true;
        // Batch new briefs only. Ordinary reminders, re-reads and unchanged repeat nudges spend no model calls.
        if (deliver && !repeat && current?.project.summary?.trim() && !quiet) {
          prepare.push({
            id,
            facts: planningFacts(
              current.project,
              current.signals.map((signal) => signal.item),
              actor.id,
            ),
          });
        }
        // Quiet updates stay reachable through the original bell entry until a new interruption replaces it.
        const reminder = prior?.reminder ?? (deliver ? prior?.notice : undefined);
        alerts.set(id, {
          id,
          reasons,
          ...(reminder && { reminder }),
          ...(!deliver || repeat ? { plan: prior?.plan } : {}),
          notice: deliver ? revision : prior.notice,
          checked: at,
          daysOpen,
          followUp: deliver ? repeat : prior.followUp,
          deliveredAt: deliver ? at : prior.deliveredAt,
        });
      }
      // Drop revoked and archived projects after the last page, never just because they were on a different page.
      const rows = [...alerts.values()].filter((row) => page.nextCursor || row.checked >= started);
      if (!rows.length && !page.nextCursor && !previous) return;
      const notify = rows.some((row) => row.notice === revision);
      if (interrupt)
        for (const row of rows) {
          if (row.notice === revision) delete row.reminder;
        }
      if (notify && (!(await options.active(context)) || !(await workingToday(registry, context, options.now()))))
        return;
      signal.throwIfAborted();
      if (prepare.length && options.plan) {
        const inputs = prepare.map((row) => row.facts.data);
        const request = planningRequest(inputs);
        const output = await options.plan(context, request, signal).catch(() => undefined);
        signal.throwIfAborted();
        const decisions = plannedSteps(output, inputs);
        for (const [index, { id, facts }] of prepare.entries()) {
          const row = alerts.get(id);
          const steps = decisions[index];
          if (row && steps) row.plan = { basis: facts.basis, steps };
        }
        if (!(await options.active(context)) || !(await workingToday(registry, context, options.now()))) return;
      }
      const delivered = await repository.atomically(async (store) => {
        const work = await store.work(workspace, actor.id);
        if (!work || work.projectReview?.revision !== previous?.revision || work.stoppedAt !== undefined) return;
        const projectReview =
          rows.length || page.nextCursor ? { cursor: page.nextCursor, started, revision, alerts: rows } : undefined;
        if (!(await store.putWork({ ...work, projectReview, version: work.version + 1 }, work.version))) return;
        if (notify && (work.conversationClearedAt === undefined || work.conversationClearedAt < at)) {
          const subjects = rows.filter((row) => row.notice === revision).map((row) => projectSubject(row.id));
          await options.deliver(store, context, revision, subjects, !interrupt);
          return true;
        }
      });
      if (delivered) await options.register?.(context, revision);
    },
  };
}
