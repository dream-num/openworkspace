import { createHash } from "node:crypto";
import type { CapabilityDefinition } from "@open-workspace/core/capability";
import type { ExecutionContext } from "@open-workspace/core/context";
import type { LearningCapture } from "@open-workspace/core/learning";
import type { LearningProposalRecord } from "@open-workspace/core/process-ops";
import { PROJECT_CAPABILITIES, PROJECT_RESOURCE_TYPE } from "@open-workspace/core/projects";
import type { GoalShareGrantView, ProjectRecord } from "@open-workspace/core/projects";
import type { CapabilityRegistry } from "@open-workspace/server-core/capabilities";
import type { MethodStatus } from "@open-workspace/server-core/learning";
import type { Memberships } from "@open-workspace/server-core/memberships";
import type { OrganizationRolesPort } from "@open-workspace/server-core/org-roles";
import { rehearseRoute } from "./approval-learning.ts";
import type { Route } from "./approval-learning.ts";
import { isRestrictedLabel } from "./learning-policy.ts";
import type { LearningRepository } from "./learning-repository.ts";
import type { ProcessOpsRepository } from "./process-ops-repository.ts";

// A read repeated in one turn counts once. Changing either revision splits
// the observation window. Ordering independent reads differently does not.
export function documentReads(capture: LearningCapture) {
  const reads = capture.approvals.flatMap(({ read }) => (read ? [{ id: read.id, revision: read.revision }] : []));
  return [...new Map(reads.map((read) => [JSON.stringify([read.id, read.revision]), read])).values()].sort((a, b) =>
    a.id < b.id ? -1 : a.id > b.id ? 1 : a.revision - b.revision,
  );
}

export function workPattern(capture: LearningCapture) {
  const project = capture.sourceResourceType === PROJECT_RESOURCE_TYPE ? capture.sourceResourceId : undefined;
  const reads = documentReads(capture);
  const purpose = capture.approvals[0]?.read?.purpose;
  const pattern = JSON.stringify([
    capture.app,
    capture.capabilityIds,
    capture.objectTypes,
    project,
    ...(reads.length ? [reads] : []),
    ...(purpose ? [purpose.action] : []),
    ...(purpose?.relation ? [purpose.relation] : []),
  ]);
  return createHash("sha256").update(pattern).digest("hex");
}

export function changedDepartment(proposal: LearningProposalRecord, department?: string) {
  const observed = proposal.draftPayload.observedDepartment;
  // An explicit null means unassigned. Older methods did not record a department.
  return observed !== undefined && observed !== (department ?? null);
}

// Legacy assets have no reliable department stamp. Never assign today's
// department to work merely because its owner still has the file.
export function methodEvidence(
  proposal: LearningProposalRecord,
  captures: LearningCapture[],
  through = proposal.createdAt,
) {
  const pattern = proposal.patternKey.split(":").at(-1);
  return captures.filter(
    (c) =>
      c.workspace === proposal.workspace &&
      c.userId === proposal.targetUserId &&
      c.kind === "trajectory" &&
      c.sourceResourceType !== "copilot.skill" &&
      !c.approvals.some((step) => step.reuse && step.reuse.kind !== "knowledge") &&
      c.createdAt <= through &&
      (typeof proposal.draftPayload.evidenceAfter !== "number" || c.createdAt > proposal.draftPayload.evidenceAfter) &&
      !c.deletedSinceCapture &&
      !c.sensitivityLabels.some(isRestrictedLabel) &&
      ["accepted", "edited", "approved"].includes(c.outcome) &&
      !c.approvals.some((a) => a.decision === "declined") &&
      workPattern(c) === pattern,
  );
}

// Repeated calls to the same tool can be retries or pagination. Binding a verified
// original can still make a source-specific method worth suggesting.
export function methodEffort(ids: string[], sources: number) {
  const tools = new Set(ids);
  const distinctActions = tools.size === 1 && tools.has("office.doc.read") && sources > 1 ? sources : tools.size;
  return { distinctActions, sources, requestsPerUse: 1, potentialReduction: Math.max(0, distinctActions - 1) };
}

export function needsCorrection(records: LearningCapture[]) {
  const last = [...records].sort((a, b) => b.createdAt - a.createdAt).slice(0, 3);
  return last.length === 3 && last.filter((c) => c.outcome === "edited").length >= 2;
}

export function recoverScope(proposal: LearningProposalRecord, captures: LearningCapture[]) {
  const evidence = methodEvidence(proposal, captures);
  if (evidence.length < Math.max(1, proposal.evidenceCount)) return;
  if (new Set(evidence.map((c) => c.departmentId)).size !== 1) return;
  const first = evidence[0];
  if (first.sourceResourceType === PROJECT_RESOURCE_TYPE && !first.sourceResourceId) return;
  return {
    observedDepartment: first.departmentId ?? null,
    observedProject: first.sourceResourceType === PROJECT_RESOURCE_TYPE ? first.sourceResourceId : null,
  };
}

export async function projectAssigned(
  registry: CapabilityRegistry | undefined,
  context: ExecutionContext,
  projectId: string,
) {
  const input = { projectId };
  async function read<T>(id: string) {
    const def = registry?.definitions().find((d) => d.id === id);
    if (!registry || !def || def.kind !== "query" || def.effect !== "none") return;
    if (context.actor.agent && (await registry.agentDecision(context, def)).decision !== "allowed") return;
    if ((await registry.check(id, input, context)).refusal) return;
    return (await registry.execute(id, input, context)) as T;
  }
  const project = await read<ProjectRecord>(PROJECT_CAPABILITIES.goalGet);
  if (!project || project.id !== projectId || project.workspaceId !== context.workspace || project.state !== "active")
    return false;
  // A general reader or administrator may retain access after personal cover ends.
  if (project.ownerId === context.actor.id || project.participants.some((p) => p.userId === context.actor.id))
    return true;
  const shares = await read<{ grants: GoalShareGrantView[] }>(PROJECT_CAPABILITIES.goalShareList);
  return !!shares?.grants.some((grant) => grant.subject.kind === "user" && grant.subject.id === context.actor.id);
}

export type RoleLookup = () => OrganizationRolesPort | undefined;

// Keep the directory out of proposal previews. Recheck the contributor's
// functional assignments even when a transfer did not change the department.
export async function dutyStamp(lookup: RoleLookup | undefined, workspace: string, user: string) {
  const roles = lookup?.();
  if (!roles) return;
  const ids = await roles.rolesHeldBy(workspace, user);
  return createHash("sha256")
    .update(JSON.stringify([workspace, user, [...ids].sort()]))
    .digest("hex");
}

export function scopeReader(
  context: ExecutionContext,
  department: string | undefined,
  registry: CapabilityRegistry | undefined,
  learning: LearningRepository,
  prior?: LearningCapture[],
  orgRoles?: RoleLookup,
) {
  let duties: ReturnType<typeof dutyStamp> | undefined;
  const projects = new Map<string, boolean>();
  return async (method: LearningProposalRecord): Promise<MethodStatus> => {
    const data = method.draftPayload;
    const status: MethodStatus = {
      observedAt: method.createdAt,
      acceptedAt: method.decidedAt,
      evidenceCount: method.evidenceCount,
      origin: "recorded",
    };
    if (data.observedRole !== undefined && data.observedRole !== context.role)
      return { ...status, issue: "unverified" };
    if (data.observedDuties !== undefined) {
      duties ??= dutyStamp(orgRoles, context.workspace, context.actor.id).catch(() => undefined);
      if (data.observedDuties !== (await duties)) return { ...status, issue: "unverified" };
    }
    let scope = data;
    if (data.observedDepartment === undefined || (!data.approvalRoute && data.observedProject === undefined)) {
      prior ??= await learning.listCaptures(context.workspace, { userId: context.actor.id, limit: 2000 });
      const recovered = recoverScope(method, prior);
      if (
        !recovered ||
        (data.observedDepartment !== undefined && data.observedDepartment !== recovered.observedDepartment)
      )
        return { ...status, origin: "unknown", issue: "unverified" };
      scope = recovered;
      status.origin = "recovered";
    }
    if (scope.observedDepartment !== (department ?? null)) return { ...status, issue: "department" };
    const project = scope.observedProject;
    if (typeof project === "string") {
      if (!projects.has(project))
        projects.set(project, await projectAssigned(registry, context, project).catch(() => false));
      if (!projects.get(project)) return { ...status, issue: "project" };
    }
    return status;
  };
}

export function safeSequence(proposal: LearningProposalRecord, defs: CapabilityDefinition[]) {
  const ids = proposal.draftPayload.capabilityIds;
  return (
    Array.isArray(ids) &&
    ids.length > 0 &&
    ids.every((id) =>
      defs.some(
        (def) =>
          def.id === id &&
          def.kind === "query" &&
          def.effect === "none" &&
          (proposal.kind !== "flow" || def.channels.includes("automation")),
      ),
    )
  );
}

export function methodScope(
  repository: ProcessOpsRepository,
  learning: LearningRepository,
  registry: () => CapabilityRegistry | undefined,
  memberships?: Memberships,
  orgRoles?: RoleLookup,
) {
  return async (context: ExecutionContext, assets: string[], reviewRoutes = false) => {
    const {
      workspace,
      actor: { id: person },
    } = context;
    const statuses = new Map<string, MethodStatus>();
    if (!assets.length) return statuses;
    const methods = await repository.listProposals(workspace, {
      targetScope: "personal",
      targetUserId: person,
      assets,
      limit: assets.length,
    });
    if (!methods.length) return statuses;
    const department = (await memberships?.departmentChain?.(workspace, { user: person }))?.at(-1);
    const prior =
      reviewRoutes && methods.some((m) => m.kind === "skill")
        ? await learning.listCaptures(workspace, { userId: person, limit: 2000 })
        : undefined;
    const capabilities = registry();
    const read = scopeReader(context, department, capabilities, learning, prior, orgRoles);
    const definitions = capabilities?.definitions() ?? [];
    for (const method of methods) {
      const id = method.draftPayload.assetId;
      if (typeof id !== "string") continue;
      // A created file can outlive the transaction that records its
      // acceptance. Keep the method on hold until the receipt is settled.
      if (method.status !== "accepted") {
        if (method.status === "proposed" && method.decidedBy)
          statuses.set(id, {
            origin: "unknown",
            observedAt: method.createdAt,
            evidenceCount: method.evidenceCount,
            issue: "unverified",
          });
        continue;
      }
      const status = await read(method);
      if (method.kind === "skill" && prior && !status.issue) {
        const history = methodEvidence(method, prior).filter((c) => c.departmentId === department);
        // A truncated baseline would exaggerate an apparent improvement.
        if (history.length >= Math.max(3, method.evidenceCount)) {
          status.priorEdits = { tasks: history.length, edited: history.filter((c) => c.outcome === "edited").length };
        }
      }
      const route = method.draftPayload.approvalRoute as Route | undefined;
      if (reviewRoutes && route) status.approvalRoute = true;
      const weeklyRevision = method.draftPayload.weeklyDraftRevision;
      if (
        reviewRoutes &&
        !route &&
        !status.issue &&
        method.kind === "flow" &&
        typeof weeklyRevision === "number" &&
        safeSequence(method, definitions)
      )
        status.weeklyDraftRevision = weeklyRevision;
      if (
        !status.issue &&
        method.kind === "skill" &&
        method.draftPayload.observedProject === null &&
        safeSequence(method, definitions)
      ) {
        if (reviewRoutes) status.promotionCandidate = true;
        const revision = method.draftPayload.learnedSkillRevision;
        if (
          method.decidedBy === person &&
          !method.draftPayload.documentStamp &&
          typeof revision === "number" &&
          Number.isSafeInteger(revision) &&
          revision >= 0
        ) {
          const types = method.draftPayload.objectTypes;
          const subject =
            Array.isArray(types) && types.length === 1 && typeof types[0] === "string" ? types[0] : undefined;
          status.learnedSkill = {
            revision,
            checks: method.draftPayload.capabilityIds as string[],
            ...(subject && { subject }),
          };
        }
      }
      // A downstream skill or memory will not execute the flow's own guard.
      // Rehearse the policy before relying on the flow as a source.
      if (reviewRoutes && route && !status.issue) {
        if (!capabilities || !(await rehearseRoute(capabilities, context, route).catch(() => undefined)))
          status.issue = "policy";
      }
      statuses.set(id, status);
    }
    return statuses;
  };
}

interface Schedule {
  id?: string;
  definition: {
    document: { metadata?: { schedule?: { timeZone?: string } } };
    schedule?: { cron?: string };
    do: Record<string, { call?: string; with?: object }>[];
  };
}

// Only identical straight-line calls, with no private arguments, can be
// inferred from trajectory evidence. A shared draft is not the caller's job.
export function scheduleKey(weekday: number, zone: string, ids: string[]) {
  return JSON.stringify([weekday, zone, ids]);
}

export function recurringCalls(flows: Schedule[]) {
  const keys = new Map<string, string[]>();
  for (const { id, definition } of flows) {
    const day = /^\d+ \d+ \* \* ([0-7])$/.exec(definition.schedule?.cron ?? "");
    const zone = definition.document.metadata?.schedule?.timeZone;
    if (!day || !zone) continue;
    const ids: string[] = [];
    for (const node of definition.do) {
      const steps = Object.values(node);
      const step = steps[0];
      if (
        steps.length !== 1 ||
        !step?.call ||
        Object.keys(step.with ?? {}).length ||
        Object.keys(step).some((k) => k !== "call" && k !== "with")
      )
        break;
      ids.push(step.call.split(":")[0]);
    }
    if (ids.length && ids.length === definition.do.length) {
      const key = scheduleKey(Number(day[1]) % 7, zone, ids);
      const matches = keys.get(key) ?? [];
      matches.push(id ?? "");
      keys.set(key, matches);
    }
  }
  return keys;
}

export async function activeSchedules(registry: CapabilityRegistry | undefined, context: ExecutionContext) {
  const id = "automation.flow.list";
  const def = registry?.definitions().find((d) => d.id === id);
  const input = { format: "document", starter: "schedule", activeAsCaller: true };
  if (!registry || !def || def.kind !== "query" || def.effect !== "none") return recurringCalls([]);
  if (context.actor.agent && (await registry.agentDecision(context, def)).decision !== "allowed") return;
  if ((await registry.check(id, input, context)).refusal) return;
  return recurringCalls((await registry.execute(id, input, context)) as Schedule[]);
}
