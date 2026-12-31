import { roles as accessRoles } from "@open-workspace/core/access";
import type { Role, Subject } from "@open-workspace/core/access";
import type { CapabilityDefinition, JsonSchema } from "@open-workspace/core/capability";
import type { ExecutionContext } from "@open-workspace/core/context";
import { WorkspaceError } from "@open-workspace/core/errors";
import type { EventDefinition } from "@open-workspace/core/event";
import { attachmentRangeFields } from "@open-workspace/core/files";
import { passageAnchorSchema } from "@open-workspace/core/knowledge";
import {
  PROJECT_CAPABILITIES,
  PROJECT_EVENTS,
  PROJECT_RESOURCE_TYPE,
  PROGRESS_RESOURCE_TYPE,
  PROJECT_ROLES,
  PROJECT_STATES,
  GOAL_ADVISOR_FINDING_KINDS,
  GOAL_ADVISOR_SEVERITIES,
  GOAL_ADVISOR_STATUSES,
  GOAL_BINDING_ROLES,
  GOAL_REPORT_FORMATS,
  GOAL_REPORT_GENERATOR_KINDS,
  GOAL_WATCH_KINDS,
  GOAL_WATCH_STATUSES,
  projectRecordSchema,
  projectPlanSchema,
  projectWorkSchema,
  handoffSchema,
  workChangeSchema,
  workQuerySchema,
  workResultSchema,
  projectPreferencesSchema,
  progressChangeSchema,
  projectIdentitySnapshotSchema,
  goalAdvisorFindingSchema,
  goalBindingSchema,
  goalReportArtifactSchema,
  goalWatchSchema,
} from "@open-workspace/core/projects";
import type {
  ProjectWorkQuery,
  ProjectWorkChange,
  ProgressChange,
  TaskThread,
  ProjectPreferences,
  GoalAdvisorStatus,
  GoalBindingRole,
  GoalWatchStatus,
} from "@open-workspace/core/projects";
import type { ResourceRef } from "@open-workspace/core/resource";
import type { Capability } from "@open-workspace/server-core/capabilities";
import type { projectMaterials } from "./materials.ts";
import type { GoalAdvisorService } from "./project-advisor-service.ts";
import type {
  CreateProjectInput,
  CreateGoalBindingInput,
  CreateGoalParticipantInput,
  ProjectsService,
  ListProjectsInput,
  StartGoalApprovalInput,
  UpdateProjectInput,
} from "./project-service.ts";
import type { CreateGoalWatchInput, GoalWatchService } from "./project-watch-service.ts";
import type { GenerateGoalReportInput, GoalReportService } from "./report-service.ts";
import { changeWork, queryWork } from "./work-operations.ts";

/*
 * Capability & CloudEvent declarations for Projects, Shared Project access,
 * Asynchronous Advisor, and Project Reminders (ADR 0122).
 * Served identically over HTTP, MCP, CLI, and Flows.
 */

const base = { version: 1, module: "projects", execution: "inline", openWorld: false } as const;
const allChannels = ["http", "mcp", "cli", "automation"] as const;
const idProp: JsonSchema = { type: "string", minLength: 1, maxLength: 200 };
const isoProp: JsonSchema = { type: "string", minLength: 4, maxLength: 64 };
const anyObject: JsonSchema = { type: "object", additionalProperties: true };

const eventObj = (properties: Record<string, JsonSchema>, required: string[]): JsonSchema & { type: "object" } => ({
  type: "object",
  additionalProperties: false,
  required,
  properties,
});

export const projectEvents: EventDefinition[] = [
  {
    type: PROJECT_EVENTS.preferencesSaved,
    version: 1,
    resource: PROJECT_RESOURCE_TYPE,
    description: "A member saved private Projects preferences. No selections are included.",
    data: eventObj({ version: { type: "integer", minimum: 1 } }, ["version"]),
  },
  {
    type: PROJECT_EVENTS.goalRemoved,
    version: 1,
    resource: PROJECT_RESOURCE_TYPE,
    description: "The owner permanently removed an archived project.",
    data: eventObj({ id: idProp }, ["id"]),
  },
  {
    type: PROJECT_EVENTS.goalCreated,
    version: 1,
    resource: PROJECT_RESOURCE_TYPE,
    description: "A Project was created, establishing project access for its participants across workspace apps.",
    data: eventObj(
      {
        id: { type: "string" },
        title: { type: "string" },
        ownerId: { type: "string" },
        participantIds: { type: "array", items: { type: "string" } },
      },
      ["id", "title", "ownerId", "participantIds"],
    ),
  },
  {
    type: PROJECT_EVENTS.goalUpdated,
    version: 1,
    resource: PROJECT_RESOURCE_TYPE,
    description: "A Project's metadata, participants, or bound workspace resources were updated.",
    data: eventObj(
      {
        id: { type: "string" },
        state: { type: "string", enum: [...PROJECT_STATES] },
        version: { type: "integer", minimum: 1 },
        fields: { type: "array", items: { type: "string" } },
      },
      ["id", "state", "version", "fields"],
    ),
  },
  {
    type: PROJECT_EVENTS.goalArchived,
    version: 1,
    resource: PROJECT_RESOURCE_TYPE,
    description: "A Project was archived with an immutable snapshot of its linked resources.",
    data: eventObj(
      {
        id: { type: "string" },
        archivedBy: { type: "string" },
        archivedAt: { type: "string" },
        bindingCount: { type: "integer", minimum: 0 },
      },
      ["id", "archivedBy", "archivedAt", "bindingCount"],
    ),
  },
  {
    type: PROJECT_EVENTS.goalReopened,
    version: 1,
    resource: PROJECT_RESOURCE_TYPE,
    description: "An archived or cancelled Project was reopened to active state.",
    data: eventObj(
      {
        id: { type: "string" },
        reopenedBy: { type: "string" },
        reason: { type: "string" },
      },
      ["id", "reopenedBy"],
    ),
  },
  {
    type: PROJECT_EVENTS.taskDiscussed,
    version: 1,
    resource: PROJECT_RESOURCE_TYPE,
    description: "A project task was linked to a scheduled discussion or a live room.",
    data: eventObj(
      {
        projectId: { type: "string" },
        taskId: { type: "string" },
        resourceType: { type: "string", enum: ["calendar.event", "meet.meeting"] },
        resourceId: { type: "string" },
      },
      ["projectId", "taskId", "resourceType", "resourceId"],
    ),
  },
  {
    type: PROJECT_EVENTS.resourceBound,
    version: 1,
    resource: PROJECT_RESOURCE_TYPE,
    description:
      "A workspace resource (task, event, Drive file, meeting, chat conversation or OA approval request) was bound to a Project, projecting an ontology edge.",
    data: eventObj(
      {
        projectId: { type: "string" },
        resourceType: { type: "string" },
        resourceId: { type: "string" },
        bindingRole: { type: "string", enum: [...GOAL_BINDING_ROLES] },
        title: { type: "string" },
      },
      ["projectId", "resourceType", "resourceId", "bindingRole"],
    ),
  },
  {
    type: PROJECT_EVENTS.approvalLinked,
    version: 1,
    resource: PROJECT_RESOURCE_TYPE,
    description: "An OA approval workflow request was started from or linked to a Project.",
    data: eventObj(
      {
        projectId: { type: "string" },
        approvalRequestId: { type: "string" },
        title: { type: "string" },
        status: { type: "string" },
      },
      ["projectId", "approvalRequestId", "status"],
    ),
  },
  {
    type: PROJECT_EVENTS.advisorFindingCreated,
    version: 1,
    resource: PROJECT_RESOURCE_TYPE,
    description:
      "The asynchronous Project Advisor recorded a consistency mismatch, policy breach, readiness gap, attending-agent recap, or watch trigger on a Project.",
    data: eventObj(
      {
        projectId: { type: "string" },
        findingId: { type: "string" },
        kind: { type: "string", enum: [...GOAL_ADVISOR_FINDING_KINDS] },
        severity: { type: "string", enum: [...GOAL_ADVISOR_SEVERITIES] },
        title: { type: "string" },
      },
      ["projectId", "findingId", "kind", "severity", "title"],
    ),
  },
  {
    type: PROJECT_EVENTS.watchTriggered,
    version: 1,
    resource: PROJECT_RESOURCE_TYPE,
    description: "A project reminder became due or a linked file changed.",
    data: eventObj(
      {
        projectId: { type: "string" },
        watchId: { type: "string" },
        kind: { type: "string", enum: [...GOAL_WATCH_KINDS] },
        reason: { type: "string" },
        linkedReviewId: { type: "string" },
      },
      ["projectId", "watchId", "kind", "reason"],
    ),
  },
  {
    type: PROJECT_EVENTS.reportGenerated,
    version: 1,
    resource: PROJECT_RESOURCE_TYPE,
    description:
      "An executive Briefing Site, Smart Doc, Document, or Slide deck was generated from a Project with a verified evidence chain.",
    data: eventObj(
      {
        projectId: { type: "string" },
        reportId: { type: "string" },
        format: { type: "string", enum: [...GOAL_REPORT_FORMATS] },
        resourceType: { type: "string" },
        resourceId: { type: "string" },
        title: { type: "string" },
        evidenceCount: { type: "integer", minimum: 0 },
        generatedByKind: { type: "string", enum: [...GOAL_REPORT_GENERATOR_KINDS] },
      },
      ["projectId", "reportId", "format", "resourceType", "resourceId", "title", "evidenceCount", "generatedByKind"],
    ),
  },
];

const resourceInputSchema: JsonSchema = {
  type: "object",
  additionalProperties: false,
  required: ["type", "id"],
  properties: {
    workspace: { type: "string", maxLength: 200 },
    type: { type: "string", pattern: "^[a-z][a-z0-9]*\\.[a-z][a-zA-Z0-9]*$" },
    id: { type: "string", minLength: 1, maxLength: 200 },
  },
};

const shareSubjectSchema: JsonSchema = {
  type: "object",
  additionalProperties: false,
  required: ["kind"],
  properties: {
    kind: { type: "string", minLength: 1, maxLength: 80 },
    id: { type: "string", minLength: 1, maxLength: 200 },
  },
};

const shareGrantViewSchema: JsonSchema = {
  type: "object",
  additionalProperties: false,
  required: ["subject", "role", "grantedBy", "grantedAt"],
  properties: {
    subject: shareSubjectSchema,
    progressOnly: { type: "boolean" },
    role: { type: "string", enum: [...accessRoles] },
    label: { type: "string" },
    detail: { type: "string" },
    grantedBy: { type: "string" },
    grantedAt: { type: "string" },
  },
};

const participantInputSchema: JsonSchema = {
  type: "object",
  additionalProperties: false,
  required: ["userId", "role"],
  properties: {
    userId: idProp,
    responsibility: { type: "string", maxLength: 500 },
    role: { type: "string", enum: [...PROJECT_ROLES] },
  },
};

const bindingInputSchema: JsonSchema = {
  type: "object",
  additionalProperties: false,
  required: ["resource", "bindingRole"],
  properties: {
    resource: resourceInputSchema,
    bindingRole: { type: "string", enum: [...GOAL_BINDING_ROLES] },
    title: { type: "string", maxLength: 300 },
    pinnedRevision: { type: "string", maxLength: 120 },
    pinnedNativeRevision: { type: "integer", minimum: 0 },
  },
};

export function createProjectCapabilities(options: {
  materials: ReturnType<typeof projectMaterials>;
  goalsService: ProjectsService;
  advisorService: GoalAdvisorService;
  watchService: GoalWatchService;
  reportService?: GoalReportService;
  memberAvailability: NonNullable<Capability["availability"]>;
}): Capability[] {
  const { goalsService, advisorService, watchService, reportService, memberAvailability } = options;

  const define = <Input>(
    definition: CapabilityDefinition,
    run: (input: Input, context: ExecutionContext) => Promise<unknown>,
    availability: NonNullable<Capability["availability"]> = memberAvailability,
  ): Capability => ({
    definition,
    availability,
    run: run as Capability["run"],
  });

  return [
    define<{ projectId: string; version: number }>(
      {
        ...base,
        id: PROJECT_CAPABILITIES.progressDraft,
        kind: "query",
        effect: "none",
        idempotent: true,
        channels: [...allChannels],
        requires: { scopes: ["read"] },
        acts: [{ act: "read", resource: PROJECT_RESOURCE_TYPE, target: "projectId" }],
        description:
          "Prepare a private manager draft from current task counts and the submitted work count at this progress version. Does not publish.",
        input: eventObj({ projectId: idProp, version: { type: "integer", minimum: 0 } }, ["projectId", "version"]),
        output: eventObj({ text: { type: "string" } }, ["text"]),
      },
      ({ projectId, version }, context) => advisorService.progressDraft(context, projectId, version),
    ),

    define<{ projectId: string }>(
      {
        ...base,
        id: PROJECT_CAPABILITIES.progressGet,
        kind: "query",
        effect: "none",
        idempotent: true,
        channels: [...allChannels],
        requires: { scopes: ["read"] },
        acts: [{ act: "read", resource: PROGRESS_RESOURCE_TYPE, target: "projectId" }],
        description:
          "Read published updates with a publication-only grant. Excludes tasks, people, sources and drafts.",
        input: eventObj({ projectId: idProp }, ["projectId"]),
        output: eventObj(
          {
            title: { type: "string" },
            updates: {
              type: "array",
              items: eventObj(
                {
                  id: idProp,
                  at: isoProp,
                  text: { type: "string" },
                  health: idProp,
                  help: { type: "string" },
                  next: { type: "string" },
                },
                ["id", "at", "text", "health"],
              ),
            },
          },
          ["title", "updates"],
        ),
      },
      ({ projectId }, context) => goalsService.publishedProgress(context, projectId),
    ),

    define<ProgressChange>(
      {
        ...base,
        id: PROJECT_CAPABILITIES.progressChange,
        kind: "command",
        effect: "write",
        idempotent: true,
        audited: true,
        channels: [...allChannels],
        requires: { scopes: ["write"] },
        acts: [{ act: "edit", resource: PROJECT_RESOURCE_TYPE, target: "projectId" }],
        description:
          "Use the progress version from projects.project.get. Submit or withdraw your own task reference. Managers can select the designated team and space, or publish reviewed text with health, task IDs to accept and confirm=true. Only a person via HTTP or CLI may publish. Agents and flows can prepare drafts. Publication also reaches update-only readers.",
        input: progressChangeSchema,
        output: projectRecordSchema,
      },
      (input, context) => goalsService.changeProgress(context, input),
    ),

    define<TaskThread & { projectId: string }>(
      {
        ...base,
        id: PROJECT_CAPABILITIES.attachThread,
        kind: "command",
        effect: "write",
        idempotent: true,
        audited: true,
        channels: [...allChannels],
        requires: { scopes: ["write"] },
        acts: [{ act: "edit", resource: PROJECT_RESOURCE_TYPE, target: "projectId" }],
        description:
          "Attach one readable Chat root in a linked project space to a visible task. Reply with chat.message.send using that thread.",
        input: eventObj({ projectId: idProp, taskId: idProp, conversation: idProp, root: idProp }, [
          "projectId",
          "taskId",
          "conversation",
          "root",
        ]),
        output: projectRecordSchema,
      },
      (input, context) => goalsService.attachThread(context, input),
    ),

    define<ProjectWorkQuery>(
      {
        ...base,
        id: PROJECT_CAPABILITIES.workQuery,
        kind: "query",
        effect: "none",
        idempotent: true,
        channels: [...allChannels],
        requires: { scopes: ["read"] },
        acts: [{ act: "read", resource: PROJECT_RESOURCE_TYPE }],
        description:
          "Find open, waiting, blocked, late or unscheduled work across up to 50 projects. Search titles and task IDs with query. Use owner @me for your tasks. Combine exact filters on stage, priority, parentTask, id, title, state, due, blocked, owner or custom fields. Cycles accept @previous, @current or @next. Request stage, priority, parentTask or custom IDs in fields for stored values ([] if unset) or read-only calculations. Child counts include readable children only. Totals and planned minutes count each readable task once across all pages. Overlaps count all tasks in conflicting intervals. For one project, use downstreamOf (task ID) and optional finishAt (UTC instant) to preview dependent tasks, their projected finish and milestone IDs without rescheduling.",
        input: workQuerySchema,
        output: workResultSchema,
      },
      (input, context) => queryWork(goalsService, context, input),
    ),

    define<ProjectWorkChange>(
      {
        ...base,
        id: PROJECT_CAPABILITIES.workChange,
        kind: "command",
        effect: "write",
        idempotent: true,
        audited: true,
        channels: [...allChannels],
        requires: { scopes: ["write"] },
        acts: [{ act: "edit", resource: PROJECT_RESOURCE_TYPE, target: "projectId" }],
        description:
          "Edit project task cells atomically. Use stage, priority, parentTask or an editable custom field ID. Cycle fields accept @previous, @current or @next. Read the current cycle first, then pass previous and explicit task IDs to carry selected work forward. From projects.work.query use projectVersion as expectedVersion and each fieldValues entry’s values as previous, including [] if unset. Re-read conflicts before retrying. Check handoffs first with projects.work.check.",
        input: workChangeSchema,
        output: eventObj({ version: { type: "integer" }, changed: { type: "integer" } }, ["version", "changed"]),
      },
      (input, context) => changeWork(goalsService, context, input),
    ),

    define<{ projectId: string; taskId: string; stage: string }>(
      {
        ...base,
        id: PROJECT_CAPABILITIES.workCheck,
        kind: "query",
        effect: "none",
        idempotent: true,
        channels: [...allChannels],
        requires: { scopes: ["read"] },
        acts: [{ act: "read", resource: PROJECT_RESOURCE_TYPE, target: "projectId" }],
        description:
          "Preview stage entry without moving a task. Returns outstanding requirements, the contact and visible blockers. Moving rechecks all requirements.",
        input: eventObj({ projectId: idProp, taskId: idProp, stage: idProp }, ["projectId", "taskId", "stage"]),
        output: handoffSchema,
      },
      ({ projectId, taskId, stage }, context) => goalsService.checkStage(context, projectId, taskId, stage),
    ),

    define<{ scope: string }>(
      {
        ...base,
        id: PROJECT_CAPABILITIES.preferences,
        kind: "query",
        effect: "none",
        idempotent: true,
        channels: [...allChannels],
        requires: { scopes: ["read"] },
        acts: [{ act: "read", resource: PROJECT_RESOURCE_TYPE }],
        description:
          "Read your own private views and pinned tabs by project ID or your collections and follows under home.",
        input: eventObj({ scope: idProp }, ["scope"]),
        output: eventObj({ value: projectPreferencesSchema, version: { type: "integer", minimum: 0 } }, [
          "version",
          "value",
        ]),
      },
      ({ scope }, context) => goalsService.preferences(context, scope),
    ),

    define<{ scope: string; value: ProjectPreferences; version: number }>(
      {
        ...base,
        id: PROJECT_CAPABILITIES.savePreferences,
        kind: "command",
        effect: "write",
        idempotent: true,
        audited: true,
        channels: [...allChannels],
        requires: { scopes: ["write"] },
        acts: [{ act: "edit", resource: PROJECT_RESOURCE_TYPE }],
        description:
          "Save private views and pinned tabs for one project or home collections and follows with the last read version. Does not grant access.",
        input: eventObj({ scope: idProp, value: projectPreferencesSchema, version: { type: "integer", minimum: 0 } }, [
          "scope",
          "value",
          "version",
        ]),
        output: eventObj({ value: projectPreferencesSchema, version: { type: "integer", minimum: 1 } }, [
          "version",
          "value",
        ]),
      },
      ({ scope, value, version }, context) => goalsService.preferences(context, scope, { version, value }),
    ),

    define<{ projectId: string; summary?: string }>(
      {
        ...base,
        id: PROJECT_CAPABILITIES.actions,
        kind: "query",
        effect: "none",
        idempotent: true,
        channels: [...allChannels],
        requires: { scopes: ["read"] },
        acts: [{ act: "read", resource: PROJECT_RESOURCE_TYPE, target: "projectId" }],
        description:
          "Suggest actions privately from linked discussion, pinned email and an optional meeting summary. Review before creating tasks.",
        input: eventObj({ projectId: idProp, summary: idProp }, ["projectId"]),
        output: eventObj(
          {
            actions: {
              type: "array",
              items: eventObj(
                {
                  title: idProp,
                  href: { type: "string" },
                  quote: { type: "string" },
                  source: eventObj(
                    {
                      type: idProp,
                      id: idProp,
                      anchor: eventObj({ kind: idProp, id: idProp, thread: idProp }, ["kind", "id"]),
                    },
                    ["type", "id"],
                  ),
                },
                ["title", "href", "quote"],
              ),
            },
          },
          ["actions"],
        ),
      },
      ({ projectId, summary }, context) => advisorService.actions(context, projectId, summary),
    ),

    define<{ bindingTargets?: { type: string; id: string }[] }>(
      {
        ...base,
        id: PROJECT_CAPABILITIES.identityMe,
        kind: "query",
        effect: "none",
        idempotent: true,
        channels: [...allChannels],
        requires: { scopes: ["read"] },
        acts: [{ act: "read", resource: PROJECT_RESOURCE_TYPE }],
        description:
          "Returns the caller's live Project access snapshot: whether they may initiate Projects under the admin policy, their active projects and roles, and whether project collection controls should appear across workspace apps (ADR 0122).",
        input: {
          type: "object",
          additionalProperties: false,
          properties: {
            bindingTargets: {
              type: "array",
              maxItems: 100,
              items: eventObj({ type: idProp, id: idProp }, ["type", "id"]),
              description:
                "Limit boundResources to these readable references. An empty array asks for roles alone. Omit for all readable references.",
            },
          },
        },
        output: projectIdentitySnapshotSchema,
      },
      (input, context) => goalsService.identityFor(context, input.bindingTargets),
      () => ({ state: "ready" }),
    ),

    define<{ projectId: string; bindingId: string; offset?: number; length?: number }>(
      {
        ...base,
        id: PROJECT_CAPABILITIES.materialRead,
        kind: "query",
        effect: "none",
        idempotent: true,
        audited: true,
        channels: [...allChannels],
        requires: { scopes: ["read"] },
        acts: [{ act: "read", resource: PROJECT_RESOURCE_TYPE, target: "projectId" }],
        description:
          "Open the exact saved file version from a project binding. The caller needs current access to both the project and original file. For uploads, offset and length request a byte range with the total size. Native snapshots are unchanged.",
        input: eventObj({ projectId: idProp, bindingId: idProp, ...attachmentRangeFields }, ["projectId", "bindingId"]),
        output: {
          type: "object",
          additionalProperties: true,
          required: ["fileId", "kind", "revision"],
          properties: {
            fileId: idProp,
            kind: idProp,
            revision: idProp,
            name: { type: "string" },
            mediaType: { type: "string" },
            size: { type: "integer" },
            offset: { type: "integer" },
            dataBase64: { type: "string" },
          },
        },
      },
      async ({ projectId, bindingId, offset, length }, context) => {
        const record = await goalsService.getGoal(context, projectId);
        const binding = record.bindings.find((b) => b.id === bindingId);
        if (!binding) throw new WorkspaceError("not_found", "The linked material is unavailable.");
        return options.materials.read(context, binding, { offset, length });
      },
    ),

    define<{ projectId: string; newOwnerId: string; expectedVersion: number }>(
      {
        ...base,
        id: PROJECT_CAPABILITIES.goalTransfer,
        kind: "command",
        effect: "destructive",
        idempotent: false,
        audited: true,
        channels: [...allChannels],
        requires: { scopes: ["write"] },
        acts: [{ act: "manage_access", resource: PROJECT_RESOURCE_TYPE, target: "projectId" }],
        description:
          "Transfer the project to an existing participant. Only its current owner can transfer ownership at the expected version.",
        input: eventObj({ projectId: idProp, newOwnerId: idProp, expectedVersion: { type: "integer", minimum: 1 } }, [
          "projectId",
          "newOwnerId",
          "expectedVersion",
        ]),
        output: projectRecordSchema,
      },
      ({ projectId, newOwnerId, expectedVersion }, context) =>
        goalsService.transferGoal(context, projectId, newOwnerId, expectedVersion),
    ),

    define<{ projectId: string; expectedVersion: number }>(
      {
        ...base,
        id: PROJECT_CAPABILITIES.goalRemove,
        kind: "command",
        effect: "destructive",
        idempotent: false,
        audited: true,
        channels: [...allChannels],
        requires: { scopes: ["write"] },
        acts: [{ act: "delete", resource: PROJECT_RESOURCE_TYPE, target: "projectId" }],
        description:
          "Remove an archived project as its owner at the expected version. Retention rules, holds and saved material protected by reports or approvals prevent removal.",
        input: eventObj({ projectId: idProp, expectedVersion: { type: "integer", minimum: 1 } }, [
          "projectId",
          "expectedVersion",
        ]),
        output: eventObj({ id: idProp }, ["id"]),
      },
      ({ projectId, expectedVersion }, context) => goalsService.removeGoal(context, projectId, expectedVersion),
    ),

    define<CreateProjectInput>(
      {
        ...base,
        id: PROJECT_CAPABILITIES.goalCreate,
        kind: "command",
        effect: "write",
        idempotent: false,
        audited: true,
        channels: [...allChannels],
        requires: { scopes: ["write"] },
        acts: [{ act: "create", resource: PROJECT_RESOURCE_TYPE }],
        description:
          "Creates a new Project (subject to the organization's project creation policy), assigns participant roles, and binds initial resources.",
        input: {
          type: "object",
          additionalProperties: false,
          required: ["title"],
          properties: {
            title: { type: "string", minLength: 1, maxLength: 240 },
            summary: { type: "string", maxLength: 4000 },
            plan: projectPlanSchema,
            deadlineAt: isoProp,
            participants: { type: "array", items: participantInputSchema },
            bindings: { type: "array", items: bindingInputSchema },
          },
        },
        output: projectRecordSchema,
      },
      (input, context) => goalsService.createGoal(context, input),
    ),

    define<{ projectId: string; scheduleZone?: string; taskBindingsOnly?: boolean }>(
      {
        ...base,
        id: PROJECT_CAPABILITIES.goalGet,
        kind: "query",
        effect: "none",
        idempotent: true,
        channels: [...allChannels],
        requires: { scopes: ["read"] },
        acts: [{ act: "read", resource: PROJECT_RESOURCE_TYPE, target: "projectId" }],
        description:
          "Reads a Project including its participants, bound resources, who does each readable task and when it is due, open advisor findings count, active watches count, and archive snapshot.",
        input: {
          type: "object",
          additionalProperties: false,
          required: ["projectId"],
          properties: {
            projectId: idProp,
            taskBindingsOnly: {
              type: "boolean",
              description:
                "Limit bindings and plan references to readable tasks. Skip linked files, messages and events during progress checks.",
            },
            scheduleZone: {
              type: "string",
              minLength: 1,
              maxLength: 128,
              description:
                "Give task times in this IANA time zone instead of the caller's own, and include readable event schedules and group conversation participants without message previews.",
            },
          },
        },
        output: projectRecordSchema,
      },
      ({ projectId, scheduleZone, taskBindingsOnly }, context) =>
        goalsService.getGoal(context, projectId, scheduleZone, taskBindingsOnly ? "tasks" : undefined),
    ),

    define<{ projectId: string; summarize?: boolean }>(
      {
        ...base,
        id: PROJECT_CAPABILITIES.digest,
        kind: "query",
        effect: "none",
        idempotent: true,
        channels: [...allChannels],
        requires: { scopes: ["read"] },
        acts: [{ act: "read", resource: PROJECT_RESOURCE_TYPE, target: "projectId" }],
        description:
          "Return recent readable discussion excerpts grouped by progress, open questions and risks. Optional summaries follow the reader's project model policy. No project record or notification is created.",
        input: eventObj({ projectId: idProp, summarize: { type: "boolean" } }, ["projectId"]),
        output: eventObj(
          {
            partial: { type: "boolean" },
            signals: {
              type: "array",
              items: eventObj(
                {
                  kind: { type: "string", enum: ["progress", "difference", "risk"] },
                  text: { type: "string" },
                  href: { type: "string" },
                  at: { type: "number" },
                  author: { type: "string" },
                  authorId: { type: "string" },
                  authorPicture: { type: "string" },
                  summary: { type: "string" },
                  evidence: eventObj(
                    {
                      relation: { type: "string", enum: ["resolves", "reopens"] },
                      href: { type: "string" },
                      at: { type: "number" },
                      text: { type: "string" },
                    },
                    ["relation", "href", "at", "text"],
                  ),
                },
                ["kind", "text", "href", "at"],
              ),
            },
          },
          ["partial", "signals"],
        ),
      },
      ({ projectId, summarize }, context) => advisorService.digest(context, projectId, summarize),
    ),

    define<ListProjectsInput>(
      {
        ...base,
        id: PROJECT_CAPABILITIES.goalList,
        kind: "query",
        effect: "none",
        idempotent: true,
        channels: [...allChannels],
        requires: { scopes: ["read"] },
        acts: [{ act: "read", resource: PROJECT_RESOURCE_TYPE }],
        description:
          "Lists Projects visible to the caller (their own, explicitly shared with them, or owned by direct/indirect reports in the org chart), optionally filtered by state, role, scope, or memberId.",
        input: {
          type: "object",
          additionalProperties: false,
          properties: {
            state: { type: "string", enum: [...PROJECT_STATES] },
            role: { type: "string", enum: [...PROJECT_ROLES] },
            cards: {
              type: "boolean",
              description:
                "Return list cards with title, summary and date, without opening linked sources. Suggestions take precedence.",
            },
            suggest: { type: "boolean", description: "Return lightweight suggestions instead of records." },
            suggestionCursor: {
              type: "object",
              additionalProperties: false,
              required: ["updatedAt", "id"],
              properties: { updatedAt: { type: "integer", minimum: 0, maximum: Number.MAX_SAFE_INTEGER }, id: idProp },
              description:
                "Continue cards or ordinary suggestions using the last page's nextCursor and the same filters.",
            },
            recentIds: {
              type: "array",
              items: idProp,
              maxItems: 6,
              description: "Prefer these recent projects in order, subject to the same access checks.",
            },
            suggestionOffset: {
              type: "integer",
              minimum: 0,
              description: "Skip this many authorized matching suggestions.",
            },
            relatedTo: {
              ...idProp,
              description:
                "Only suggest projects with a visible direct link, common resource or another participant in common.",
            },
            query: {
              type: "string",
              maxLength: 240,
              description:
                "Match a project title, a card summary or, for ordinary suggestions, the owner's display name.",
            },
            scope: { type: "string", enum: ["all", "mine", "shared", "team"] },
            memberId: idProp,
            limit: { type: "integer", minimum: 1, maximum: 200 },
          },
        },
        output: {
          type: "object",
          additionalProperties: false,
          required: ["goals"],
          properties: {
            goals: { type: "array", items: projectRecordSchema },
            cards: {
              type: "array",
              items: {
                type: "object",
                additionalProperties: false,
                required: ["id", "title", "updatedAt"],
                properties: {
                  id: idProp,
                  title: { type: "string" },
                  summary: { type: "string" },
                  updatedAt: { type: "string" },
                },
              },
            },
            nextCursor: {
              type: "object",
              additionalProperties: false,
              required: ["updatedAt", "id"],
              properties: { updatedAt: { type: "integer" }, id: idProp },
            },
            suggestions: {
              type: "array",
              items: {
                type: "object",
                additionalProperties: false,
                required: ["id", "title", "state", "scope"],
                properties: {
                  id: idProp,
                  title: { type: "string" },
                  state: { type: "string", enum: [...PROJECT_STATES] },
                  ownerId: idProp,
                  owner: { type: "string" },
                  scope: { type: "string", enum: ["mine", "shared", "team"] },
                  reasons: { type: "array", items: { type: "string", enum: ["member", "resource", "linked"] } },
                },
              },
            },
            teamMembers: {
              type: "array",
              items: {
                type: "object",
                additionalProperties: false,
                required: ["id", "name"],
                properties: {
                  id: { type: "string" },
                  name: { type: "string" },
                  email: { type: "string" },
                  title: { type: "string" },
                },
              },
            },
          },
        },
      },
      async (input, context) => goalsService.listGoalsWithMeta(context, input),
    ),

    define<UpdateProjectInput>(
      {
        ...base,
        id: PROJECT_CAPABILITIES.goalUpdate,
        kind: "command",
        effect: "write",
        idempotent: true,
        audited: true,
        channels: [...allChannels],
        requires: { scopes: ["write"] },
        acts: [{ act: "edit", resource: PROJECT_RESOURCE_TYPE, target: "projectId" }],
        description:
          "Project editors can update schedules, milestones and dependencies. Pass work with expectedVersion to replace visible task fields, stages and shared views independently of dates. Only managers change project details, objectives or state. Supply expectedVersion to detect concurrent edits.",
        input: {
          type: "object",
          additionalProperties: false,
          required: ["projectId"],
          properties: {
            projectId: idProp,
            title: { type: "string", minLength: 1, maxLength: 240 },
            summary: { type: ["string", "null"], maxLength: 4000 },
            plan: projectPlanSchema,
            work: projectWorkSchema,
            deadlineAt: { type: ["string", "null"], maxLength: 64 },
            state: { type: "string", enum: ["active", "cancelled"] },
            expectedVersion: { type: "integer", minimum: 1 },
          },
        },
        output: projectRecordSchema,
      },
      (input, context) => goalsService.updateGoal(context, input),
    ),

    define<{ projectId: string; participants: CreateGoalParticipantInput[] }>(
      {
        ...base,
        id: PROJECT_CAPABILITIES.goalParticipantsSet,
        kind: "command",
        effect: "write",
        idempotent: true,
        audited: true,
        channels: [...allChannels],
        requires: { scopes: ["write"] },
        acts: [{ act: "edit", resource: PROJECT_RESOURCE_TYPE, target: "projectId" }],
        description: "Replaces the participant list and roles (owner, decider, contributor, observer) on a Project.",
        input: {
          type: "object",
          additionalProperties: false,
          required: ["projectId", "participants"],
          properties: {
            projectId: idProp,
            participants: { type: "array", items: participantInputSchema },
          },
        },
        output: projectRecordSchema,
      },
      ({ projectId, participants }, context) => goalsService.setParticipants(context, projectId, participants),
    ),

    define<{
      projectId: string;
      resource: ResourceRef;
      bindingRole: GoalBindingRole;
      communication?: CreateGoalBindingInput["communication"];
      title?: string;
      pinnedRevision?: string;
      pinnedNativeRevision?: number;
    }>(
      {
        ...base,
        id: PROJECT_CAPABILITIES.goalBind,
        kind: "command",
        effect: "write",
        idempotent: true,
        audited: true,
        channels: [...allChannels],
        requires: { scopes: ["write"] },
        acts: [{ act: "edit", resource: PROJECT_RESOURCE_TYPE, target: "projectId" }],
        description:
          "Link a readable resource or a single quoted chat message, email passage or Office comment. A communication requires its source resource, supporting role and communication anchor.",
        input: {
          type: "object",
          additionalProperties: false,
          required: ["projectId", "resource", "bindingRole"],
          properties: {
            projectId: idProp,
            resource: resourceInputSchema,
            communication: passageAnchorSchema,
            bindingRole: { type: "string", enum: [...GOAL_BINDING_ROLES] },
            title: { type: "string", maxLength: 300 },
            pinnedRevision: { type: "string", maxLength: 120 },
            pinnedNativeRevision: { type: "integer", minimum: 0 },
          },
        },
        output: goalBindingSchema,
      },
      ({ projectId, ...binding }: { projectId: string } & CreateGoalBindingInput, context) =>
        goalsService.bindResource(context, projectId, binding),
    ),

    define<{ projectId: string; resource: ResourceRef; bindingId?: string }>(
      {
        ...base,
        id: PROJECT_CAPABILITIES.goalUnbind,
        kind: "command",
        effect: "write",
        idempotent: true,
        audited: true,
        channels: [...allChannels],
        requires: { scopes: ["write"] },
        acts: [{ act: "edit", resource: PROJECT_RESOURCE_TYPE, target: "projectId" }],
        description:
          "Unlink a readable project reference subject to retention rules and legal holds. Projects with reports or approvals keep their saved materials and associated approvals.",
        input: {
          type: "object",
          additionalProperties: false,
          required: ["projectId", "resource"],
          properties: {
            bindingId: idProp,
            projectId: idProp,
            resource: resourceInputSchema,
          },
        },
        output: {
          type: "object",
          additionalProperties: false,
          required: ["removed"],
          properties: { removed: { type: "boolean" } },
        },
      },
      ({ projectId, resource, bindingId }, context) =>
        goalsService.unbindResource(context, projectId, resource, bindingId),
    ),

    define<{ projectId: string; note?: string }>(
      {
        ...base,
        id: PROJECT_CAPABILITIES.goalArchive,
        kind: "command",
        effect: "write",
        idempotent: true,
        audited: true,
        channels: [...allChannels],
        requires: { scopes: ["write"] },
        acts: [{ act: "approve", resource: PROJECT_RESOURCE_TYPE, target: "projectId" }],
        description: "Archives a completed Project with an immutable snapshot of its pinned resources.",
        input: {
          type: "object",
          additionalProperties: false,
          required: ["projectId"],
          properties: {
            projectId: idProp,
            note: { type: "string", maxLength: 2000 },
          },
        },
        output: projectRecordSchema,
      },
      ({ projectId, note }, context) => goalsService.archiveGoal(context, projectId, note),
    ),

    define<{ projectId: string; reason?: string }>(
      {
        ...base,
        id: PROJECT_CAPABILITIES.goalReopen,
        kind: "command",
        effect: "write",
        idempotent: true,
        audited: true,
        channels: [...allChannels],
        requires: { scopes: ["write"] },
        acts: [{ act: "edit", resource: PROJECT_RESOURCE_TYPE, target: "projectId" }],
        description:
          "Reopens an archived or cancelled Project back to active state so participants regain active project access, returning the updated project record.",
        input: {
          type: "object",
          additionalProperties: false,
          required: ["projectId"],
          properties: {
            projectId: idProp,
            reason: { type: "string", maxLength: 2000 },
          },
        },
        output: projectRecordSchema,
      },
      ({ projectId, reason }, context) => goalsService.reopenGoal(context, projectId, reason),
    ),

    define<{ projectId: string }>(
      {
        ...base,
        id: PROJECT_CAPABILITIES.advisorRun,
        kind: "command",
        effect: "write",
        idempotent: true,
        channels: [...allChannels],
        requires: { scopes: ["write"] },
        acts: [{ act: "edit", resource: PROJECT_RESOURCE_TYPE, target: "projectId" }],
        description:
          "Runs the asynchronous Project Advisor on a Project to check cross-source consistency, policy thresholds, and missing inputs (works deterministically with or without an AI model).",
        input: {
          type: "object",
          additionalProperties: false,
          required: ["projectId"],
          properties: { projectId: idProp },
        },
        output: {
          type: "object",
          additionalProperties: false,
          required: ["created", "findings"],
          properties: {
            created: { type: "array", items: goalAdvisorFindingSchema },
            findings: { type: "array", items: goalAdvisorFindingSchema },
            usedModel: { type: "boolean" },
          },
        },
      },
      ({ projectId }, context) => advisorService.runAdvisor(context, projectId),
    ),

    define<{ projectId: string; status?: GoalAdvisorStatus }>(
      {
        ...base,
        id: PROJECT_CAPABILITIES.advisorFindingsList,
        kind: "query",
        effect: "none",
        idempotent: true,
        channels: [...allChannels],
        requires: { scopes: ["read"] },
        acts: [{ act: "read", resource: PROJECT_RESOURCE_TYPE, target: "projectId" }],
        description:
          "Lists asynchronous Project Advisor findings (consistency mismatches, policy breaches, readiness gaps, attending-agent recaps, and watch triggers) recorded on a Project.",
        input: {
          type: "object",
          additionalProperties: false,
          required: ["projectId"],
          properties: {
            projectId: idProp,
            status: { type: "string", enum: [...GOAL_ADVISOR_STATUSES] },
          },
        },
        output: {
          type: "object",
          additionalProperties: false,
          required: ["findings"],
          properties: { findings: { type: "array", items: goalAdvisorFindingSchema } },
        },
      },
      async ({ projectId, status }, context) => ({
        findings: await advisorService.listFindings(context, projectId, status),
      }),
    ),

    define<{ projectId: string; findingId: string; status: GoalAdvisorStatus }>(
      {
        ...base,
        id: PROJECT_CAPABILITIES.advisorFindingUpdate,
        kind: "command",
        effect: "write",
        idempotent: true,
        channels: [...allChannels],
        requires: { scopes: ["write"] },
        acts: [{ act: "edit", resource: PROJECT_RESOURCE_TYPE, target: "projectId" }],
        description:
          "Updates the status of a Project Advisor finding on a Project to open, acknowledged, or resolved and returns the updated finding record.",
        input: {
          type: "object",
          additionalProperties: false,
          required: ["projectId", "findingId", "status"],
          properties: {
            projectId: idProp,
            findingId: idProp,
            status: { type: "string", enum: [...GOAL_ADVISOR_STATUSES] },
          },
        },
        output: goalAdvisorFindingSchema,
      },
      ({ projectId, findingId, status }, context) =>
        advisorService.updateFindingStatus(context, projectId, findingId, status),
    ),

    define<CreateGoalWatchInput>(
      {
        ...base,
        id: PROJECT_CAPABILITIES.watchCreate,
        kind: "command",
        effect: "write",
        idempotent: false,
        audited: true,
        channels: [...allChannels],
        requires: { scopes: ["write"] },
        acts: [{ act: "edit", resource: PROJECT_RESOURCE_TYPE, target: "projectId" }],
        description:
          "Creates and returns a project reminder for a date or a change to a linked file the caller can read.",
        input: {
          type: "object",
          additionalProperties: false,
          required: ["projectId", "kind", "target", "conditionSummary"],
          properties: {
            projectId: idProp,
            kind: { type: "string", enum: [...GOAL_WATCH_KINDS] },
            target: anyObject,
            conditionSummary: { type: "string", minLength: 1, maxLength: 500 },
          },
        },
        output: goalWatchSchema,
      },
      (input, context) => watchService.createWatch(context, input),
    ),

    define<{ projectId: string; status?: GoalWatchStatus }>(
      {
        ...base,
        id: PROJECT_CAPABILITIES.watchList,
        kind: "query",
        effect: "none",
        idempotent: true,
        channels: [...allChannels],
        requires: { scopes: ["read"] },
        acts: [{ act: "read", resource: PROJECT_RESOURCE_TYPE, target: "projectId" }],
        description:
          "Lists reminders visible to the caller on the selected project, optionally filtered by status. Includes linked files only while the caller can read them.",
        input: {
          type: "object",
          additionalProperties: false,
          required: ["projectId"],
          properties: {
            projectId: idProp,
            status: { type: "string", enum: [...GOAL_WATCH_STATUSES] },
          },
        },
        output: {
          type: "object",
          additionalProperties: false,
          required: ["watches"],
          properties: { watches: { type: "array", items: goalWatchSchema } },
        },
      },
      async ({ projectId, status }, context) => ({
        watches: await watchService.listWatches(context, projectId, status),
      }),
    ),

    define<{ projectId: string }>(
      {
        ...base,
        id: PROJECT_CAPABILITIES.watchEvaluate,
        kind: "command",
        effect: "write",
        idempotent: true,
        channels: [...allChannels],
        requires: { scopes: ["write"] },
        acts: [{ act: "edit", resource: PROJECT_RESOURCE_TYPE, target: "projectId" }],
        description: "Evaluates due reminders on one active project and returns the reminders triggered by this check.",
        input: {
          type: "object",
          additionalProperties: false,
          required: ["projectId"],
          properties: { projectId: idProp },
        },
        output: {
          type: "object",
          additionalProperties: false,
          required: ["evaluated", "triggered"],
          properties: {
            evaluated: { type: "integer", minimum: 0 },
            triggered: { type: "array", items: goalWatchSchema },
          },
        },
      },
      ({ projectId }, context) => watchService.evaluateWatches(context, projectId),
    ),

    define<{ projectId: string; watchId: string }>(
      {
        ...base,
        id: PROJECT_CAPABILITIES.watchDismiss,
        kind: "command",
        effect: "write",
        idempotent: true,
        channels: [...allChannels],
        requires: { scopes: ["write"] },
        acts: [{ act: "edit", resource: PROJECT_RESOURCE_TYPE, target: "projectId" }],
        description:
          "Dismisses one reminder by project ID and reminder ID. Requires permission to contribute to the project and returns the updated reminder.",
        input: {
          type: "object",
          additionalProperties: false,
          required: ["projectId", "watchId"],
          properties: {
            projectId: idProp,
            watchId: idProp,
          },
        },
        output: goalWatchSchema,
      },
      ({ projectId, watchId }, context) => watchService.dismissWatch(context, projectId, watchId),
    ),

    define<{ projectId: string }>(
      {
        ...base,
        id: PROJECT_CAPABILITIES.goalShareList,
        kind: "query",
        effect: "none",
        idempotent: true,
        channels: [...allChannels],
        requires: { scopes: ["read"] },
        acts: [{ act: "read", resource: PROJECT_RESOURCE_TYPE, target: "projectId" }],
        description:
          "Lists unified authorization share grants (individuals, groups, departments, or organization members) on a Project (ADR 0076 / ADR 0122).",
        input: {
          type: "object",
          additionalProperties: false,
          required: ["projectId"],
          properties: { projectId: idProp },
        },
        output: {
          type: "object",
          additionalProperties: false,
          required: ["ownerId", "grants"],
          properties: {
            ownerId: { type: "string" },
            grants: { type: "array", items: shareGrantViewSchema },
          },
        },
      },
      ({ projectId }, context) => goalsService.listGoalShares(context, projectId),
    ),

    define<{ projectId: string; subject: Subject; role: Role; progressOnly?: boolean }>(
      {
        ...base,
        id: PROJECT_CAPABILITIES.goalShareGrant,
        kind: "command",
        effect: "write",
        idempotent: true,
        audited: true,
        channels: [...allChannels],
        requires: { scopes: ["write"] },
        acts: [{ act: "share", resource: PROJECT_RESOURCE_TYPE, target: "projectId" }],
        description:
          "Grant access to a user, group, organization.department or all members. The members subject only accepts viewer. Project access does not grant access to private files, conversations or approvals.",
        input: {
          type: "object",
          additionalProperties: false,
          required: ["projectId", "subject", "role"],
          properties: {
            projectId: idProp,
            subject: shareSubjectSchema,
            progressOnly: {
              type: "boolean",
              description: "Target only published updates. Only viewer grants are supported.",
            },
            role: { type: "string", enum: [...accessRoles] },
          },
        },
        output: {
          type: "object",
          additionalProperties: false,
          required: ["goal", "grants"],
          properties: {
            goal: projectRecordSchema,
            grants: { type: "array", items: shareGrantViewSchema },
          },
        },
      },
      ({ projectId, subject, role, progressOnly }, context) =>
        goalsService.grantGoalShare(context, projectId, subject, role, progressOnly),
    ),

    define<{ projectId: string; subject: Subject; progressOnly?: boolean }>(
      {
        ...base,
        id: PROJECT_CAPABILITIES.goalShareRevoke,
        kind: "command",
        effect: "write",
        idempotent: true,
        audited: true,
        channels: [...allChannels],
        requires: { scopes: ["write"] },
        acts: [{ act: "share", resource: PROJECT_RESOURCE_TYPE, target: "projectId" }],
        description:
          "Revokes a user, group, department, or members share grant from a Project through the unified authorization service.",
        input: {
          type: "object",
          additionalProperties: false,
          required: ["projectId", "subject"],
          properties: {
            projectId: idProp,
            subject: shareSubjectSchema,
            progressOnly: {
              type: "boolean",
              description: "Target only published updates. Only viewer grants are supported.",
            },
          },
        },
        output: {
          type: "object",
          additionalProperties: false,
          required: ["goal", "grants"],
          properties: {
            goal: projectRecordSchema,
            grants: { type: "array", items: shareGrantViewSchema },
          },
        },
      },
      ({ projectId, subject, progressOnly }, context) =>
        goalsService.revokeGoalShare(context, projectId, subject, progressOnly),
    ),

    define<StartGoalApprovalInput>(
      {
        ...base,
        id: PROJECT_CAPABILITIES.goalApprovalStart,
        kind: "command",
        effect: "write",
        idempotent: false,
        audited: true,
        channels: [...allChannels],
        requires: { scopes: ["write"] },
        acts: [{ act: "create", resource: PROJECT_RESOURCE_TYPE, target: "projectId" }],
        description:
          "Starts a template approval and links it to the project. Only explicitly selected Drive versions matching readable project materials are attached. Omit attachments to send none.",
        input: {
          type: "object",
          additionalProperties: false,
          required: ["projectId", "templateId", "formValues"],
          properties: {
            projectId: idProp,
            templateId: idProp,
            title: { type: "string", maxLength: 300 },
            formValues: anyObject,
            attachments: {
              type: "array",
              items: {
                type: "object",
                additionalProperties: false,
                required: ["fileId", "versionNumber"],
                properties: {
                  fileId: idProp,
                  versionNumber: {
                    type: "integer",
                    minimum: 1,
                    description: "Drive save number from drive.file.versions.",
                  },
                  name: { type: "string", description: "Optional display hint. Drive supplies the submitted name." },
                },
              },
            },
            copyToUserIds: { type: "array", items: idProp },
          },
        },
        output: {
          type: "object",
          additionalProperties: false,
          required: ["approval", "binding"],
          properties: {
            approval: anyObject,
            binding: goalBindingSchema,
          },
        },
      },
      (input, context) => goalsService.startGoalApproval(context, input),
    ),

    ...(reportService
      ? [
          define<GenerateGoalReportInput>(
            {
              ...base,
              id: PROJECT_CAPABILITIES.reportGenerate,
              kind: "command",
              effect: "write",
              idempotent: false,
              audited: true,
              channels: [...allChannels],
              requires: { scopes: ["write"] },
              acts: [{ act: "create", resource: PROJECT_RESOURCE_TYPE, target: "projectId" }],
              description:
                "Create a private draft. Progress covers current status, blockers and upcoming work. Retrospective compares results against goals and records lessons for next time (doc only). Omit purpose and reviewNotes for a briefing. If modelFallback is true, tell the user a template was saved. Retry only on request as each call creates a new file. Nothing is shared automatically.",
              input: {
                type: "object",
                additionalProperties: false,
                required: ["projectId", "format"],
                properties: {
                  projectId: idProp,
                  format: { type: "string", enum: [...GOAL_REPORT_FORMATS] },
                  title: { type: "string", minLength: 1, maxLength: 200 },
                  audience: { type: "string", maxLength: 200 },
                  prompt: { type: "string", maxLength: 2000 },
                  weekly: {
                    type: "boolean",
                    description:
                      "Use a rolling seven-day window for completed work and include open carryover and pending approvals.",
                  },
                  purpose: {
                    type: "string",
                    enum: ["progress", "retrospective"],
                    description: "Progress summarizes current tasks and approvals. Retrospective requires doc.",
                  },
                  useModel: {
                    type: "boolean",
                    description:
                      "Set false to use only project records. A template is available when no model is configured.",
                  },
                  reviewNotes: {
                    type: "string",
                    maxLength: 1500,
                    description:
                      "For doc, include these notes in a project retrospective. Use an empty string for a retrospective without notes.",
                  },
                  companionReportIds: { type: "array", items: idProp, maxItems: 12 },
                },
              },
              output: {
                ...goalReportArtifactSchema,
                properties: {
                  ...(goalReportArtifactSchema.properties as Record<string, JsonSchema>),
                  modelFallback: {
                    type: "boolean",
                    description:
                      "AI was requested but unavailable or returned unusable content. The saved file uses a template.",
                  },
                },
              },
            },
            (input, context) => reportService.generateReport(context, input),
          ),

          define<{ projectId: string }>(
            {
              ...base,
              id: PROJECT_CAPABILITIES.reportList,
              kind: "query",
              effect: "none",
              idempotent: true,
              channels: [...allChannels],
              requires: { scopes: ["read"] },
              acts: [{ act: "read", resource: PROJECT_RESOURCE_TYPE, target: "projectId" }],
              description:
                "Lists generated Briefing Sites, Smart Docs, Documents, and Slide decks linked to a Project along with their verified [E#] evidence chains.",
              input: {
                type: "object",
                additionalProperties: false,
                required: ["projectId"],
                properties: { projectId: idProp },
              },
              output: {
                type: "object",
                additionalProperties: false,
                required: ["reports"],
                properties: { reports: { type: "array", items: goalReportArtifactSchema } },
              },
            },
            async ({ projectId }, context) => ({
              reports: await reportService.listReports(context, projectId),
            }),
          ),

          define<{ resource: { workspace?: string; type: string; id: string } }>(
            {
              ...base,
              id: PROJECT_CAPABILITIES.reportForResource,
              kind: "query",
              effect: "none",
              idempotent: true,
              channels: [...allChannels],
              requires: { scopes: ["read"] },
              acts: [{ act: "read", resource: PROJECT_RESOURCE_TYPE }],
              description:
                "Looks up whether an opened Drive document, presentation, or Site is a generated Project report and returns its verified [E#] evidence chain for a reader of both the project and the report. Only readable citations are included.",
              input: {
                type: "object",
                additionalProperties: false,
                required: ["resource"],
                properties: { resource: resourceInputSchema },
              },
              output: {
                type: "object",
                additionalProperties: false,
                properties: { report: goalReportArtifactSchema },
              },
            },
            ({ resource }, context) => reportService.reportForResource(context, resource),
          ),
        ]
      : []),
  ];
}
