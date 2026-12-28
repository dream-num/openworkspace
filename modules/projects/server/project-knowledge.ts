import type { ExecutionContext } from "@open-workspace/core/context";
import type { EventEnvelope } from "@open-workspace/core/event";
import { PROJECT_EVENTS, PROJECT_RESOURCE_TYPE } from "@open-workspace/core/projects";
import type { ResourceRef } from "@open-workspace/core/resource";
import type { IndexedSource } from "@open-workspace/server-core/knowledge";
import type { ProjectsRepository, SuggestionCursor } from "./project-repository.ts";
import type { ProjectsService } from "./project-service.ts";

/*
 * Knowledge & Ontology IndexedSource for Projects (ADR 0122).
 *
 * Indexes project titles, summaries and aggregate record counts into
 * workspace Knowledge search and authorizes every Ontology fact derived from `projects.project`
 * events strictly under the caller's live `requireGoalAccess(..., "read")` permission.
 */

// The old overview included a linked-decision count even at the same project version.
const projectionVersion = "overview-v2";
const overviewRevision = (version: number) => `${projectionVersion}:${version}`;
const retainedOverviews = { has: (revision: string) => revision.startsWith(projectionVersion + ":") };

export function createGoalPassageSource(options: {
  goalsRepository: ProjectsRepository;
  goalsService: ProjectsService;
}): IndexedSource {
  const { goalsRepository, goalsService } = options;

  return {
    module: "projects",
    projectionVersion,
    events: [
      PROJECT_EVENTS.goalCreated,
      PROJECT_EVENTS.goalUpdated,
      PROJECT_EVENTS.goalArchived,
      PROJECT_EVENTS.goalReopened,
      PROJECT_EVENTS.resourceBound,
      PROJECT_EVENTS.approvalLinked,
      PROJECT_EVENTS.reportGenerated,
    ],

    async readableRevisions(context: ExecutionContext, resources: readonly ResourceRef[]) {
      if (context.role === "guest" || context.actor.kind === "service") {
        return resources.map(() => undefined);
      }
      const out: (string | undefined)[] = [];
      for (const res of resources) {
        if (res.workspace !== context.workspace || res.type !== PROJECT_RESOURCE_TYPE || res.source) {
          out.push(undefined);
          continue;
        }
        try {
          const { goal } = await goalsService.requireGoalAccess(context, res.id, "read");
          out.push(overviewRevision(goal.version));
        } catch {
          out.push(undefined);
        }
      }
      return out;
    },

    async retainedVersions(_context, resources) {
      return new Map(resources.map((resource) => [resource.id, retainedOverviews]));
    },

    async editableResources(context: ExecutionContext, resources: readonly ResourceRef[]) {
      const out = new Set<string>();
      if (context.role === "guest" || context.actor.kind === "service") return out;
      for (const res of resources) {
        if (res.workspace !== context.workspace || res.type !== PROJECT_RESOURCE_TYPE || res.source) continue;
        try {
          await goalsService.requireGoalAccess(context, res.id, "collect");
          out.add(res.id);
        } catch {
          // Not editable by caller.
        }
      }
      return out;
    },

    async read(resource: ResourceRef) {
      if (resource.type !== PROJECT_RESOURCE_TYPE) return undefined;
      const goal = await goalsRepository.getGoal(resource.workspace, resource.id);
      if (!goal) return undefined;
      const reports = await goalsRepository.listReports(resource.workspace, goal.id);
      const lines: string[] = [
        `Project: ${goal.title} (${goal.state})`,
        ...(goal.summary ? [goal.summary] : []),
        ...(goal.plan?.objective ? ["Objective: " + goal.plan.objective] : []),
        ...(goal.plan?.criteria ? ["Acceptance: " + goal.plan.criteria] : []),
        // Task-level facts require their own access check on each read.
        ...(goal.plan?.milestones.map((mark) =>
          [mark.done ? "Completed" : "Milestone", mark.date, mark.title].join(" · "),
        ) ?? []),
        ...(reports.length ? [`Generated reports: ${reports.length}`] : []),
      ];
      return {
        resource,
        revision: overviewRevision(goal.version),
        updatedAt: goal.updatedAt,
        places: [],
        passages: [
          {
            key: `goal:${goal.id}:overview`,
            language: "en",
            text: lines.join("\n"),
            anchor: { kind: "source", href: `#/projects/p/${encodeURIComponent(goal.id)}` },
          },
        ],
      };
    },

    async affected(event: EventEnvelope) {
      const data = (event.data ?? {}) as Record<string, unknown>;
      const id =
        typeof data.projectId === "string" ? data.projectId : typeof data.id === "string" ? data.id : undefined;
      return id ? [{ workspace: event.workspace, type: PROJECT_RESOURCE_TYPE, id }] : [];
    },

    async existing(workspace: string, after: string | undefined, limit: number) {
      // Old jobs used a bare project ID. Restart those scans so a deleted cursor cannot skip a page.
      const cursor = after?.startsWith("{") ? (JSON.parse(after) as SuggestionCursor) : undefined;
      const size = Math.max(1, limit);
      const rows = await goalsRepository.suggestionPage(workspace, {
        recentIds: [],
        sharedIds: [],
        teamIds: [],
        after: cursor,
        limit: size + 1,
      });
      const page = rows.slice(0, size);
      const last = page.at(-1);
      return {
        resources: page.map((g) => ({ workspace, type: PROJECT_RESOURCE_TYPE, id: g.id })),
        ...(rows.length > size && last
          ? { nextCursor: JSON.stringify({ updatedAt: last.updatedAt, id: last.id }) }
          : {}),
      };
    },
  };
}
