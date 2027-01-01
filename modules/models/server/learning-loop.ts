import { createHash, randomUUID } from "node:crypto";
import { LEARNING_ATTENTION_KINDS } from "@open-workspace/core/attention";
import { administrationLeftOut } from "@open-workspace/core/capability";
import type { CapabilityDefinition } from "@open-workspace/core/capability";
import { SYSTEM_ACTOR } from "@open-workspace/core/context";
import type { ExecutionContext } from "@open-workspace/core/context";
import { WorkspaceError } from "@open-workspace/core/errors";
import { proposalLocalTime } from "@open-workspace/core/learning";
import type { DocumentPurpose, LearningCapture } from "@open-workspace/core/learning";
import {
  LEARNING_PROPOSAL_KINDS,
  LEARNING_PROPOSAL_SCOPES,
  LEARNING_PROPOSAL_STATUSES,
  TRAINED_ASSET_STATUSES,
  validateBaseModelLicense,
} from "@open-workspace/core/process-ops";
import type {
  LearningProposalKind,
  LearningProposalRecord,
  LearningProposalScope,
  LearningProposalStatus,
  TaskReadinessCard,
  TrainedAssetRecord,
  TrainedAssetStatus,
  TrainedAssetSummary,
} from "@open-workspace/core/process-ops";
import { PROJECT_RESOURCE_TYPE } from "@open-workspace/core/projects";
import { SKILL_LIMITS } from "@open-workspace/core/skills";
import { addDays, calendarDays, intlZoneRules, weekDayOf } from "@open-workspace/intl/time";
import { isUnrestrictedOrgAdmin } from "@open-workspace/server-core/admin-roles";
import type { AdminPrivilegeService } from "@open-workspace/server-core/admin-roles";
import type { EmergencyStopPort } from "@open-workspace/server-core/aiops";
import { recordedFirst, Unrecorded } from "@open-workspace/server-core/audit";
import type { AuditRepository } from "@open-workspace/server-core/audit";
import type { Capability, CapabilityRegistry } from "@open-workspace/server-core/capabilities";
import type { Events } from "@open-workspace/server-core/events";
import type { LearningCapturePort, LearningGovernancePort } from "@open-workspace/server-core/learning";
import type { LocalizationService } from "@open-workspace/server-core/localization";
import type { Memberships } from "@open-workspace/server-core/memberships";
import { modelSetupReason } from "@open-workspace/server-core/models";
import type { Notifications } from "@open-workspace/server-core/notifications";
import { getMinimumGroupSize, smallGroupMessage } from "@open-workspace/server-core/privacy";
import type { MinimumGroupSizeService } from "@open-workspace/server-core/privacy";
import { privilegeRefusal } from "@open-workspace/server-core/refusals";
import { observedOperation } from "@open-workspace/server-core/server-skills";
import type { Skills } from "@open-workspace/server-core/skills";
import type { Tasks } from "@open-workspace/server-core/tasks";
import { approvalDefinition, approvalOutcome, approvalSuggestions, rehearseRoute } from "./approval-learning.ts";
import type { Route } from "./approval-learning.ts";
import { hasConfiguredModel } from "./calls.ts";
import {
  isRestrictedLabel,
  resolveEffectiveMemberCaptureSwitches,
  resolveLayeredCapturePolicy,
} from "./learning-policy.ts";
import type { LearningRepository } from "./learning-repository.ts";
import {
  activeSchedules,
  changedDepartment,
  documentReads,
  dutyStamp,
  methodEffort,
  methodEvidence,
  needsCorrection,
  projectAssigned,
  recoverScope,
  safeSequence,
  scheduleKey,
  scopeReader,
  workPattern,
} from "./method-scope.ts";
import type { RoleLookup } from "./method-scope.ts";
import type { ProcessOpsRepository } from "./process-ops-repository.ts";
import {
  deferWeeklyPurpose,
  equivalentMethodKey,
  feedbackWeight,
  preferenceGroup,
  rankOffers,
  routineSignal,
  subjectSignal,
  suggestedSkills,
  weeklyJob,
  workEvidence,
} from "./recommendation.ts";
import type { WorkEvidence } from "./recommendation.ts";
import { refusalMessages } from "./refusals.ts";
import type { ModelsRepository } from "./repository.ts";
import { weeklyTime } from "./weekly-time.ts";

/*
 * BP59 Part L — The Learning Loop & Specialist Models:
 * - L.2 Fast Loop: detects repeated confirmed trajectories -> skill proposals (`copilot.skill.draft`),
 *       and repeated rhythmic sequences (e.g. same weekly report 4 Mondays running) -> P2 flow proposals
 *       (`automation.flow.draft`), tracking declines so repeatedly declined proposal kinds are offered less.
 * - L.4 Readiness Cards: per-task confirmed samples, preference pairs, monthly model cost, estimated
 *       specialist saving & quality, and recommendation (`keep_fast_loop` vs `ready_to_train`).
 * - L.6 Personal View (`models.learning.mine`): "What of my work was used for learning" in the account
 *       menu beside My agents, showing applicable dept switches, own opt-out, own summary & proposals;
 *       plus `models.learning.consent.list` for regional duty acknowledgments (EU works council + Japan APPI).
 * - L.7 Base Model License Check (ADR 0019) & Trained Specialist Model Assets (encrypted, sensitivity-labeled,
 *       privilege-gated export, audited lifecycle).
 */

const WEEKDAY_NAMES = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"] as const;
const WEEKDAY_RRULE = ["SU", "MO", "TU", "WE", "TH", "FR", "SA"] as const;

/** Count back from the latest local date. Gaps break a weekly routine even across a clock change. */
function consecutiveWeeks(dates: Set<string>): number {
  let latest = "";
  for (const date of dates) if (date > latest) latest = date;
  let count = 0;
  for (let day = latest; dates.has(day); day = addDays(day, -7)) count++;
  return count;
}

function cronDayFromProposal(draftPayload: Record<string, unknown>): number {
  const weekday = typeof draftPayload.weekday === "string" ? draftPayload.weekday : "";
  const byName = WEEKDAY_NAMES.findIndex((name) => name.toLowerCase() === weekday.toLowerCase());
  if (byName >= 0) return byName;
  const schedule = typeof draftPayload.schedule === "string" ? draftPayload.schedule : "";
  const match = /BYDAY=(SU|MO|TU|WE|TH|FR|SA)/i.exec(schedule);
  if (match) {
    const idx = WEEKDAY_RRULE.findIndex((code) => code === match[1]!.toUpperCase());
    if (idx >= 0) return idx;
  }
  return 1; // Monday default
}

const decisionCapability = "models.learning.proposals.decide";

const offerLifetime = 14 * 86_400_000;
function expiredFlow(p: LearningProposalRecord, at: number) {
  return (
    p.kind === "flow" && p.targetScope === "personal" && p.status === "proposed" && at >= p.createdAt + offerLifetime
  );
}

function flowReview(proposal: LearningProposalRecord, enable: boolean) {
  const choices =
    enable && !proposal.draftPayload.timeUndetermined ? ["accept", "enable", "decline"] : ["accept", "decline"];
  return {
    kind: LEARNING_ATTENTION_KINDS.flow,
    level: "P2" as const,
    decision: true,
    inboxOnly: true,
    actions: choices.map((id) => ({
      id,
      label: {
        id:
          !proposal.draftPayload.approvalRoute && proposal.draftPayload.preserveSteps && id !== "decline"
            ? id === "accept"
              ? "models.learning.proposal.saveDraft"
              : "models.learning.proposal.enableWeekly"
            : "models.learning.proposal." + id,
      },
      capability: decisionCapability,
      input: { id: proposal.id, decision: id },
      fingerprint: decisionCapability + ":" + proposal.id + ":" + id,
      primary: id === "accept",
      style: id === "accept" ? ("primary" as const) : ("outlined" as const),
    })),
  };
}

const adminBase = {
  version: 1,
  module: "models",
  execution: "inline",
  channels: ["http", "cli"],
  leftOut: administrationLeftOut,
  openWorld: false,
  administrative: true,
} as const;

const memberBase = {
  version: 1,
  module: "models",
  execution: "inline",
  channels: ["http", "mcp", "cli"],
  leftOut: {
    automation:
      "Personal learning privacy views and fast-loop proposal reviews are decided directly by each employee or administrator rather than inside automated flows.",
  },
  openWorld: false,
} as const;

const forbidden = (msg: string) => new WorkspaceError("forbidden", msg);
const invalid = (msg: string) => new WorkspaceError("invalid_input", msg);
const notFound = (msg: string) => new WorkspaceError("not_found", msg);
const precondition = (msg: string) => new WorkspaceError("precondition_failed", msg);
const conflict = (msg: string) => new WorkspaceError("conflict", msg);

const memberAvailability = (context: ExecutionContext) =>
  context.actor.kind !== "person" || context.role === "guest"
    ? {
        state: "not_enabled" as const,
        reason:
          "Personal learning privacy views and proposal controls are available only to active non-guest organization members.",
      }
    : { state: "ready" as const };

const proposalAvailability = (context: ExecutionContext) =>
  (context.actor.kind === "person" && context.role !== "guest") || isUnrestrictedOrgAdmin(context)
    ? { state: "ready" as const }
    : {
        state: "not_enabled" as const,
        reason: "Learning proposals are available only to active non-guest organization members or administrators.",
      };

function redactAsset(asset: TrainedAssetRecord): TrainedAssetSummary {
  const { encryptedRef, ...rest } = asset;
  return { ...rest, hasEncryptedRef: Boolean(encryptedRef) };
}

interface AssetReceipt {
  proposalId: string;
  assetId: string;
  decidedAt: number;
  pendingDecision: "enabled" | "enable" | "accept";
  weeklyDraftRevision?: number;
  learnedSkillRevision?: number;
  selectedLocalTime?: string;
}

export interface LearningLoopOptions {
  tasks?: Tasks;
  skills?: () => Skills | undefined;
  processOpsRepository: ProcessOpsRepository;
  learningRepository: LearningRepository;
  modelsRepository: ModelsRepository;
  audit: AuditRepository;
  events?: Events;
  notifications?: Notifications;
  adminPrivileges?: AdminPrivilegeService;
  minimumGroupSize?: () => MinimumGroupSizeService | undefined;
  memberships?: Memberships;
  orgRoles?: RoleLookup;
  capabilitiesRegistry?: () => CapabilityRegistry | undefined;
  capturePort?: LearningCapturePort;
  governance?: LearningGovernancePort;
  emergencyStop?: () => EmergencyStopPort | undefined;
  localization?: LocalizationService;
  now?: () => number;
}

export interface LearningLoopService {
  suggestedSkillIds(context: ExecutionContext, ids: readonly string[]): Promise<string[]>;
  reconcileDecisions(): Promise<void>;
  capabilities: Capability[];
}

export function createLearningLoopService(options: LearningLoopOptions): LearningLoopService {
  const {
    processOpsRepository,
    learningRepository,
    modelsRepository,
    audit,
    events,
    notifications,
    adminPrivileges,
    minimumGroupSize,
    memberships,
    capabilitiesRegistry,
    capturePort,
    governance,
    emergencyStop,
    localization,
  } = options;
  const now = options.now ?? Date.now;

  const modelConfigured = (workspace: string) => hasConfiguredModel(modelsRepository, workspace);

  const chainOf = async (workspace: string, user: string) =>
    (await memberships?.departmentChain?.(workspace, { user })) ?? [];

  // Compare only confirmed personal methods in this caller's current
  // scope. A stored decision alone says nothing about today's usable file.
  function coverage(context: ExecutionContext, previous: LearningProposalRecord[]) {
    const pending = new Set<string>();
    const assets = new Map<string, LearningProposalRecord[]>();
    for (const p of previous) {
      if (p.workspace !== context.workspace || p.targetUserId !== context.actor.id) continue;
      const key = equivalentMethodKey(p);
      if (!key) continue;
      if (p.status === "proposed" && !p.decidedBy) pending.add(key);
      if (p.kind === "skill" && p.status === "accepted" && p.decidedBy === context.actor.id) {
        const group = assets.get(key) ?? [];
        group.push(p);
        assets.set(key, group);
      }
    }
    return async (candidate: LearningProposalRecord) => {
      const key = equivalentMethodKey(candidate);
      if (!key) return false;
      if (pending.has(key)) return true;
      pending.add(key);
      const matches = assets.get(key);
      if (!matches?.length) return false;
      const registry = capabilitiesRegistry?.();
      const capability = "copilot.skill.get";
      const def = registry?.definitions().find((d) => d.id === capability);
      if (!registry || def?.kind !== "query" || def.effect !== "none") return false;
      if (context.actor.agent && (await registry.agentDecision(context, def)).decision !== "allowed") return false;
      const skills = options.skills?.();
      const holds = await skills?.contributionHolds?.(context.workspace, context.actor.id);
      if (!holds) return false;
      for (const p of matches) {
        const { assetId: id, learnedSkillRevision: revision } = p.draftPayload;
        if (typeof id !== "string" || typeof revision !== "number" || holds.has(id)) continue;
        if ((await registry.check(capability, { id }, context)).refusal) continue;
        const file = (await registry.execute(capability, { id }, context).catch(() => undefined)) as
          | { mine: boolean; active: boolean; revision?: number; scope: string }
          | undefined;
        if (!file?.mine || !file.active || file.scope !== "personal" || typeof file.revision !== "number") continue;
        if (file.revision === revision || (await skills?.repairedRevision?.(context, id, revision, file.revision)))
          return true;
      }
      return false;
    };
  }

  async function scheduleInventory(context: ExecutionContext) {
    const active = await activeSchedules(capabilitiesRegistry?.(), context);
    if (!active) return;
    const assets = [...new Set([...active.values()].flat().filter(Boolean))];
    const saved = assets.length
      ? await processOpsRepository.listProposals(context.workspace, {
          targetScope: "personal",
          targetUserId: context.actor.id,
          assets,
          limit: assets.length,
        })
      : [];
    const jobs = new Set<string>();
    for (const p of saved) {
      const d = p.draftPayload;
      if (
        p.kind !== "flow" ||
        p.status !== "accepted" ||
        p.decidedBy !== context.actor.id ||
        typeof d.assetId !== "string" ||
        typeof d.timeZone !== "string" ||
        !Array.isArray(d.capabilityIds)
      )
        continue;
      const job = weeklyJob(p);
      if (!job) continue;
      // The employee can change the weekday in Flows. Recheck the actual
      // operations and zone before relying on the accepted business purpose.
      for (let day = 0; day < 7; day++) {
        if (!active.get(scheduleKey(day, d.timeZone, d.capabilityIds))?.includes(d.assetId)) continue;
        jobs.add(job);
        break;
      }
    }
    return {
      size: active.size,
      // Identical argument-free calls on the same day are already
      // covered even if someone renamed the job or no receipt survives.
      has: (key: string) => active.has(key),
      covers: (p: LearningProposalRecord) => jobs.has(weeklyJob(p) ?? ""),
    };
  }

  function sameSchedule(proposal: LearningProposalRecord, active: Awaited<ReturnType<typeof scheduleInventory>>) {
    if (!active) return false;
    if (active.covers(proposal)) return true;
    const data = proposal.draftPayload;
    if (
      proposal.kind === "skill" &&
      typeof data.recurringDay === "number" &&
      typeof data.timeZone === "string" &&
      Array.isArray(data.capabilityIds)
    )
      return active.has(scheduleKey(data.recurringDay, data.timeZone, data.capabilityIds));
    return (
      proposal.kind === "flow" &&
      data.preserveSteps &&
      typeof data.timeZone === "string" &&
      Array.isArray(data.capabilityIds) &&
      active.has(scheduleKey(cronDayFromProposal(data), data.timeZone, data.capabilityIds))
    );
  }

  async function observedSource(context: ExecutionContext, evidence: LearningCapture[]) {
    const first = evidence[0];
    const id = first?.sourceResourceId;
    if (
      !id ||
      evidence.length < 3 ||
      (first.sourceResourceType !== "drive.file" && first.sourceResourceType !== "file")
    )
      return;
    if (
      evidence.some(
        (c) => c.sourceResourceId !== id || (c.sourceResourceType !== "drive.file" && c.sourceResourceType !== "file"),
      )
    )
      return null;
    const defs = capabilitiesRegistry?.()?.definitions() ?? [];
    if (
      !first.capabilityIds.every((capability) =>
        defs.some((def) => def.id === capability && def.kind === "query" && def.effect === "none"),
      )
    )
      return;
    const reads = documentReads(first);
    const ids = reads.length ? reads.map((read) => read.id) : [id];
    if (!governance || new Set(ids).size !== ids.length) return null;
    for (const file of ids) {
      if (
        (await governance.isSourceDeleted(context.workspace, "drive.file", file)) ||
        (await governance.fileSensitivityLabels(context.workspace, file)).some(isRestrictedLabel)
      )
        return null;
    }
    const purpose = first.approvals[0]?.read?.purpose;
    // A mixed history on the same documents must not teach a generic skill.
    // Only retain business terms supported by all qualifying outcomes.
    const topics = purpose?.topics.filter((topic) =>
      evidence.every((c) => {
        const other = c.approvals[0]?.read?.purpose;
        return other?.action === purpose.action && other.relation === purpose.relation && other.topics.includes(topic);
      }),
    );
    if (ids.length > 1 && (!topics || topics.length < 2)) return null;
    const source = await options.skills?.()?.methodSource?.(context, ids);
    if (
      !source ||
      reads.some(
        (read, i) => source.previews[i]?.id !== read.id || source.previews[i].revision !== String(read.revision),
      )
    )
      return null;
    return { ...source, purpose: purpose && topics ? { ...purpose, topics } : undefined };
  }

  async function proposalSource(
    context: ExecutionContext,
    proposal: LearningProposalRecord,
    history: LearningCapture[],
  ) {
    const evidence = methodEvidence(proposal, history).filter(
      (c) => (c.departmentId ?? null) === proposal.draftPayload.observedDepartment,
    );
    if (evidence.length < proposal.evidenceCount) return;
    const source = await observedSource(context, evidence);
    return source?.stamp === proposal.draftPayload.documentStamp ? source : undefined;
  }

  // The list, notification actions and the employee's own view share the same
  // current scope. A decision can come from a card opened before a transfer.
  async function currentOffers(
    proposals: LearningProposalRecord[],
    context: ExecutionContext,
    showPreview = false,
    history?: LearningCapture[],
    previous?: LearningProposalRecord[],
  ) {
    const checkedAt = now();
    proposals = proposals.filter((p) => !expiredFlow(p, checkedAt) && !(p.status === "proposed" && p.decidedBy));
    const pending = proposals.filter((p) => p.status === "proposed" && p.targetScope === "personal");
    if (!pending.length) return proposals;
    const { workspace, actor } = context;
    const chain = await chainOf(workspace, actor.id);
    const policies = await learningRepository.listPolicies(workspace);
    const optOut = await learningRepository.getOptOut(workspace, actor.id);
    if (optOut?.structureOptOut || (await learningRepository.isUserErased(workspace, actor.id)))
      return proposals.filter((p) => p.status !== "proposed");
    const registry = capabilitiesRegistry?.();
    const skills = pending.filter((p) => p.kind === "skill");
    const schedules =
      skills.length || pending.some((p) => p.draftPayload.preserveSteps) ? await scheduleInventory(context) : undefined;
    // Recover a weekly cadence on older pending skills from their own evidence.
    // A job may still run after week one leaves the observation window.
    const observed = new Map<string, string[]>();
    const recentWork = new Map<string, LearningCapture[]>();
    const priorWork = new Map<string, LearningCapture[]>();
    const evidenceById = new Map<string, WorkEvidence>();
    const outcomes = new Map<string, { accepted: number; approved: number; edited: number }>();
    const zone = context.localization?.timeZone ?? "UTC";
    const invalid = new Set<string>();
    const methods = showPreview ? pending.filter((p) => p.kind === "skill" || p.draftPayload.preserveSteps) : skills;
    if (methods.length && (showPreview || schedules?.size || skills.some((s) => s.draftPayload.discovered))) {
      history ??= await learningRepository.listCaptures(workspace, { userId: actor.id, limit: 2000 });
      const at = checkedAt;
      const calendar = calendarDays(zone, at);
      const firstDay = addDays(calendar.today, -29);
      const priorDay = addDays(firstDay, -30);
      // A busy inbox can hold several pending skills against the same 2,000
      // records. Partition once before checking each proposal's evidence.
      const patterns = new Map<string, LearningCapture[]>();
      for (const capture of history) {
        if (capture.kind !== "trajectory" || capture.departmentId !== chain.at(-1)) continue;
        const pattern = workPattern(capture);
        const group = patterns.get(pattern) ?? [];
        group.push(capture);
        patterns.set(pattern, group);
      }
      for (const p of methods) {
        const group = patterns.get(p.patternKey.split(":").at(-1)!) ?? [];
        const current = methodEvidence(p, group, at);
        const evidence = current.filter((c) => c.createdAt <= p.createdAt);
        const recent = current.filter((c) => calendar.day(c.createdAt) >= firstDay);
        if (p.kind === "flow") {
          const weekday = cronDayFromProposal(p.draftPayload);
          recentWork.set(
            p.id,
            recent.filter((c) => weekDayOf(calendar.day(c.createdAt)) % 7 === weekday % 7),
          );
          continue;
        }
        recentWork.set(p.id, recent);
        // methodEvidence already requires this exact purpose and excludes
        // the prior role. Do not let an old transfer flag suppress a job
        // independently confirmed across two observation periods.
        if (p.draftPayload.afterTransfer && typeof p.draftPayload.evidenceAfter === "number")
          priorWork.set(
            p.id,
            current.filter((c) => {
              const date = calendar.day(c.createdAt);
              return date >= priorDay && date < firstDay;
            }),
          );
        if (p.draftPayload.discovered) {
          if (
            !recent.some((c) => c.createdAt >= at - offerLifetime) ||
            needsCorrection(recent) ||
            new Set(recent.map((c) => calendar.day(c.createdAt))).size < 3
          )
            invalid.add(p.id);
        }
        observed.set(p.id, [...new Set(evidence.map((c) => calendar.day(c.createdAt)))].sort());
        const counts = { accepted: 0, approved: 0, edited: 0 };
        for (const { outcome } of evidence) {
          if (outcome === "accepted" || outcome === "approved" || outcome === "edited") counts[outcome]++;
        }
        outcomes.set(p.id, counts);
      }
    }
    const read = scopeReader(context, chain.at(-1), registry, learningRepository, history, options.orgRoles);
    const documents = new Map<string, { id: string; name: string; revision: string }[]>();
    const purposes = new Map<string, DocumentPurpose>();
    for (const p of pending) {
      if ((await read(p)).issue) invalid.add(p.id);
      else if (p.draftPayload.documentStamp) {
        history ??= await learningRepository.listCaptures(workspace, { userId: actor.id, limit: 2000 });
        const source = await proposalSource(context, p, history);
        if (!source) invalid.add(p.id);
        else if (showPreview && !context.actor.agent && !context.delegation) {
          documents.set(p.id, source.previews);
          if (source.purpose) purposes.set(p.id, source.purpose);
        }
      }
    }
    const current = proposals.filter((p) => {
      if (p.status !== "proposed" || p.targetScope !== "personal") return true;
      if (invalid.has(p.id)) return false;
      const data = p.draftPayload;
      const policy = resolveLayeredCapturePolicy(policies, chain, String(data.app));
      if (!policy.structureCapture || (data.approvalRoute && (!policy.contentCapture || optOut?.contentOptOut)))
        return false;
      const dates = observed.get(p.id);
      if (
        dates &&
        dates.length >= 3 &&
        data.recurringDay === undefined &&
        Array.isArray(data.capabilityIds) &&
        consecutiveWeeks(new Set(dates)) === dates.length &&
        (schedules?.has(scheduleKey(weekDayOf(dates[0]) % 7, zone, data.capabilityIds)) ||
          schedules?.covers({ ...p, draftPayload: { ...data, timeZone: zone } }))
      )
        return false;
      return (!data.preserveSteps && data.recurringDay === undefined) || (!!schedules && !sameSchedule(p, schedules));
    });
    if (!showPreview) return current;
    // Never return unchecked routes beyond the preview budget or treat a
    // missing template permission as consent to use the old proposed path.
    const definitions = registry?.definitions() ?? [];
    const visible: LearningProposalRecord[] = [];
    const calendar = calendarDays(zone, now());
    let checked = 0;
    for (const item of current) {
      const previews = documents.get(item.id);
      const proposal = previews
        ? {
            ...item,
            draftPayload: {
              ...item.draftPayload,
              ...(previews.length === 1 ? { sourcePreview: previews[0] } : { sourcePreviews: previews }),
            },
          }
        : item;
      const route = proposal.draftPayload.approvalRoute as Route | undefined;
      const days = observed.get(proposal.id);
      const owner = !context.actor.agent && !context.delegation;
      const data = proposal.draftPayload;
      if (
        owner &&
        proposal.status === "proposed" &&
        proposal.kind === "flow" &&
        data.preserveSteps === true &&
        !route &&
        safeSequence(proposal, definitions)
      ) {
        // Preview only the exact read-only sequence used to build the draft.
        // A weekday is observed. The hour is a suggestion, never consent.
        const ids = data.capabilityIds as string[];
        const actions = methodEffort(ids, previews?.length ?? 0).distinctActions;
        evidenceById.set(
          item.id,
          workEvidence(
            recentWork.get(item.id) ?? [],
            (time) => calendar.day(time),
            Math.max(0, actions - 1),
            previews?.length ?? 0,
          ),
        );
        const schedulePreview = {
          scope: "personal",
          readOnly: true,
          writes: 0,
          enabledOnSave: false,
          editable: true,
          observedWeeks: proposal.evidenceCount,
          weekday: WEEKDAY_NAMES[cronDayFromProposal(data)],
          ...(data.timeUndetermined ? { timeUndetermined: true } : { suggestedLocalTime: proposalLocalTime(data) }),
          timeZone: data.timeZone,
          actionsPerRun: actions,
          triggerWhenEnabled: "weekly",
          checksPermissionsOnRun: true,
          localTime: { format: "HH:mm", editableBeforeAcceptance: true, requiresExplicitEnable: true },
        };
        visible.push({ ...proposal, draftPayload: { ...data, schedulePreview } });
        continue;
      }
      if (days?.length && owner && safeSequence(proposal, definitions)) {
        const purpose = purposes.get(item.id);
        // Explain only the verified path. No document content, prompts, or
        // fingerprints leave the private receipts, even for the owner.
        const steps = (item.draftPayload.capabilityIds as string[]).map((id) => {
          const summary = definitions.find((def) => def.id === id)!.description.split(/(?<=\.)\s/)[0];
          return summary.length <= 180 ? summary : summary.slice(0, 179).replace(/\s+\S*$/, "") + "…";
        });
        const observedOutcomes = outcomes.get(item.id)!;
        const effort = methodEffort(item.draftPayload.capabilityIds as string[], previews?.length ?? 0);
        evidenceById.set(
          item.id,
          workEvidence(
            recentWork.get(item.id) ?? [],
            (time) => calendar.day(time),
            effort.potentialReduction,
            previews?.length ?? 0,
            priorWork.get(item.id),
          ),
        );
        const completed = observedOutcomes.accepted + observedOutcomes.approved;
        // Use only unedited completions as the comparison. This is a
        // counterfactual estimate, not a receipt for a saved request.
        const comparison = {
          repeatedTasks: completed,
          separateActions: completed * effort.distinctActions,
          combinedRequests: completed * effort.requestsPerUse,
          estimatedFewerRequests: completed * effort.potentialReduction,
        };
        const label =
          Array.isArray(data.objectTypes) && typeof data.objectTypes[0] === "string" ? data.objectTypes[0] : data.app;
        const preview = {
          application: {
            task: label,
            mode: "on_demand_skill",
            scope: "Only the listed checks on request. No background delivery or recurring commitment.",
            when: "Only on a matching request after you enable the skill. Saving it does not create a flow, schedule or notification.",
            result:
              "Return one review from the listed read-only checks using your current access. You decide what to do with it.",
          },
          days: days.slice(-5),
          readOnly: true,
          scope: "personal",
          enabledOnSave: false,
          effort,
          comparison,
          currentScope: {
            departmentChecked: true,
            projectChecked: typeof data.observedProject === "string",
            dutiesChecked: data.observedDuties !== undefined,
          },
          outcomes: observedOutcomes,
          evidence: {
            distinctDays: days.length,
            completedWithoutEdits: completed,
            humanEdits: observedOutcomes.edited,
            stepsPerUse: Math.max(steps.length, effort.distinctActions),
          },
          steps,
          trigger: "on_request",
          scheduled: false,
          writes: 0,
          ...(purpose && {
            selection: {
              action: purpose.action,
              matchingBusinessTerms: true,
              evidenceFromEverySource: true,
              sameFilesRequired: true,
              reviewWhenChanged: true,
              blockedWithoutAccess: true,
              ...(purpose.relation && { sameDirectionRequired: true }),
            },
          }),
        };
        visible.push({ ...proposal, draftPayload: { ...proposal.draftPayload, methodPreview: preview } });
        continue;
      }
      if (proposal.status !== "proposed" || !route) {
        visible.push(proposal);
        continue;
      }
      if (!registry || checked++ >= 10) continue;
      const preview = await rehearseRoute(registry, context, route).catch(() => undefined);
      if (preview)
        visible.push(
          context.actor.agent ? proposal : { ...proposal, draftPayload: { ...proposal.draftPayload, preview } },
        );
    }
    if (
      actor.kind !== "person" ||
      actor.agent ||
      context.delegation ||
      context.role === "guest" ||
      !visible.some((p) => p.status === "proposed")
    )
      return visible;
    const at = checkedAt;
    if (!resolveLayeredCapturePolicy(policies, chain, "models").structureCapture)
      return rankOffers(visible, evidenceById, actor.id, at, [], [], new Map());
    history ??= await learningRepository.listCaptures(workspace, { userId: actor.id, limit: 2000 });
    const groups = new Set(
      visible
        .filter((p) => p.status === "proposed")
        .map(preferenceGroup)
        .filter(Boolean),
    );
    const accepted =
      previous ??
      (await processOpsRepository.listProposals(workspace, {
        targetScope: "personal",
        targetUserId: actor.id,
        status: "accepted",
        limit: 20,
      }));
    const ids: string[] = [];
    for (const p of accepted) {
      const id = p.draftPayload.assetId;
      if (typeof id !== "string" || p.decidedBy !== actor.id || !groups.has(preferenceGroup(p))) continue;
      if (!(await read(p)).issue) ids.push(id);
    }
    // A missing or unavailable results provider is neutral. It never
    // relaxes the source, authorization or current-duty checks above.
    const cutoff = Math.max(
      optOut?.updatedAt ?? 0,
      ...policies
        .filter((p) => ["*", "models"].includes(p.app) && (p.scopeType === "organization" || chain.includes(p.scopeId)))
        .map((p) => p.updatedAt),
    );
    const results = ids.length
      ? await options
          .skills?.()
          ?.methodResults?.(context, ids, cutoff)
          .catch(() => undefined)
      : undefined;
    return rankOffers(
      visible,
      evidenceById,
      actor.id,
      at,
      history.filter((c) => c.createdAt >= cutoff),
      accepted,
      results ?? new Map(),
    );
  }

  async function routes(context: ExecutionContext, only?: string, evidenceAfter = 0) {
    const registry = capabilitiesRegistry?.();
    const { workspace, actor } = context;
    if (
      !registry ||
      context.actor.kind !== "person" ||
      context.role === "guest" ||
      (await emergencyStop?.()?.isActive(workspace))
    )
      return [];
    const policies = await learningRepository.listPolicies(workspace);
    if (!policies.some((p) => p.contentCapture && ["*", "approvals"].includes(p.app))) return [];
    const chain = await chainOf(workspace, actor.id);
    const policy = resolveLayeredCapturePolicy(policies, chain, "approvals");
    if (
      !policy.structureCapture ||
      !policy.contentCapture ||
      !(await capturePort?.canStoreContent?.(workspace, actor.id, "approvals"))
    )
      return [];
    const opt = await learningRepository.getOptOut(workspace, actor.id);
    const since = Math.max(
      evidenceAfter,
      opt?.updatedAt ?? 0,
      ...policies
        .filter(
          (p) => ["*", "approvals"].includes(p.app) && (p.scopeType === "organization" || chain.includes(p.scopeId)),
        )
        .map((p) => p.updatedAt),
    );
    const at = now();
    const days = calendarDays(context.localization?.timeZone ?? "UTC", at);
    return approvalSuggestions(registry, context, at, since, (time) => days.day(time), only, chain.at(-1));
  }

  // The accepted proposal is the provenance record. Check both live resources
  // before projecting the dependency into the employee's directory.
  async function governedFlows(proposals: LearningProposalRecord[], context: ExecutionContext) {
    const registry = capabilitiesRegistry?.();
    const found = [];
    if (!registry || context.actor.agent || context.delegation) return [];
    for (const proposal of proposals) {
      const id = proposal.draftPayload.assetId;
      const route = proposal.draftPayload.approvalRoute as Route | undefined;
      if (!route || typeof id !== "string" || proposal.kind !== "flow") continue;
      if (!(await registry.execute("automation.flow.get", { id }, context).catch(() => undefined))) continue;
      const source = (await registry
        .execute("approvals.template.get", { id: route.templateId }, context)
        .catch(() => undefined)) as { template: { name: string; status: string; activeVersion: number } } | undefined;
      const live = source?.template;
      const matches =
        live?.status === "published" &&
        live.activeVersion === route.version &&
        !!(await rehearseRoute(registry, context, route).catch(() => undefined));
      found.push({
        id,
        expected: route.version,
        needsReview: !matches,
        ...(live && { template: live.name, current: live.activeVersion }),
      });
    }
    return found;
  }

  const cap = <Input>(
    definition: CapabilityDefinition,
    run: (input: Input, context: ExecutionContext) => unknown,
    availability?: Capability["availability"],
  ): Capability => ({
    definition,
    availability: async (context) => {
      if (!(await modelConfigured(context.workspace))) {
        return { state: "not_configured", reason: await modelSetupReason(context) };
      }
      return availability ? availability(context) : { state: "ready" };
    },
    run: (async (input: Input, context: ExecutionContext) => {
      if (!(await modelConfigured(context.workspace))) {
        throw new WorkspaceError("not_configured", await modelSetupReason(context));
      }
      return run(input, context);
    }) as Capability["run"],
  });

  const hasPrivilege = async (context: ExecutionContext, privilegeIds: string[]): Promise<boolean> => {
    if (context.delegation && !context.delegation.administer) return false;
    if (context.actor.kind === "service" && !context.scopes.includes("admin")) return false;
    if (isUnrestrictedOrgAdmin(context)) return true;
    if (adminPrivileges) {
      if (await adminPrivileges.isUnrestrictedAdmin(context)) return true;
      const scope = await adminPrivileges.scopeForPrivileges(context, privilegeIds);
      if (scope?.mode === "organization") return true;
    }
    return false;
  };

  const requirePrivilege = async (context: ExecutionContext, privilegeIds: string[]) => {
    if (!(await hasPrivilege(context, privilegeIds))) {
      throw await privilegeRefusal(context, privilegeIds);
    }
  };

  const requirePerson = (context: ExecutionContext) => {
    if (context.actor.kind !== "person" || context.role === "guest") {
      throw forbidden(
        "Personal learning data views and proposal decisions are available only to active non-guest organization members.",
      );
    }
  };

  const writeAudit = async (
    context: ExecutionContext,
    capabilityId: string,
    operation: Record<string, unknown>,
    enforceRecordedFirst = false,
  ) => {
    const writing = audit.add({
      id: randomUUID(),
      workspace: context.workspace,
      at: now(),
      actor: context.actor,
      channel: context.channel,
      capability: capabilityId,
      outcome: "done",
      requestId: context.requestId,
      ...(context.correlationId ? { correlationId: context.correlationId } : {}),
      operation: { service: "models", ...operation },
    });
    if (enforceRecordedFirst || recordedFirst(context)) {
      try {
        await writing;
      } catch {
        throw new Unrecorded(false);
      }
    } else {
      await writing.catch(() => undefined);
    }
  };

  // Only the reviewed sequence of read operations may leave the personal scope.
  // Rebuild from the source proposal on both decisions. Private prompts, arguments,
  // times of observations and model-generated instructions never enter the review.
  async function contribution(source: LearningProposalRecord, groupId?: string): Promise<LearningProposalRecord> {
    const { workspace, targetUserId: author, draftPayload: data, kind } = source;
    if (
      source.status !== "accepted" ||
      source.targetScope !== "personal" ||
      !author ||
      typeof data.assetId !== "string" ||
      !safeSequence(source, capabilitiesRegistry?.()?.definitions() ?? []) ||
      (kind === "flow" && !data.preserveSteps) ||
      (await emergencyStop?.()?.isActive(workspace))
    )
      throw forbidden("Only saved read-only methods can be proposed for publication.");
    const member = await memberships?.membership?.(workspace, author);
    const chain = (await memberships?.departmentChain?.(workspace, { user: author })) ?? [];
    const policy = resolveLayeredCapturePolicy(
      await learningRepository.listPolicies(workspace),
      chain,
      String(data.app),
    );
    // A project assignment never authorizes publication beyond its audience.
    const scope =
      data.observedDepartment === undefined || data.observedProject === undefined
        ? recoverScope(source, await learningRepository.listCaptures(workspace, { userId: author, limit: 2000 }))
        : data;
    const holds = await options.skills?.()?.contributionHolds?.(workspace, author);
    if (
      member?.state !== "active" ||
      member.role === "guest" ||
      scope?.observedProject !== null ||
      scope.observedDepartment !== (chain.at(-1) ?? null) ||
      changedDepartment(source, chain.at(-1)) ||
      !policy.structureCapture ||
      (data.observedRole !== undefined && data.observedRole !== member.role) ||
      (data.observedDuties !== undefined &&
        data.observedDuties !== (await dutyStamp(options.orgRoles, workspace, author))) ||
      !holds ||
      holds.has(data.assetId) ||
      !governance ||
      (await governance.isSourceDeleted(workspace, "drive.file", data.assetId)) ||
      (await governance.fileOwner?.(workspace, data.assetId)) !== author ||
      (await governance.fileSensitivityLabels(workspace, data.assetId)).some(isRestrictedLabel) ||
      (await learningRepository.isUserErased(workspace, author)) ||
      (await learningRepository.getOptOut(workspace, author))?.structureOptOut
    ) {
      throw forbidden("The contributor or learning policy no longer permits publication.");
    }
    let audience = "organization";
    if (groupId) {
      const group = await memberships?.groupInfo?.(workspace, groupId);
      if (
        group?.kind !== "department" ||
        group.policyOnly ||
        !group.departmentId ||
        group.departmentId !== chain.at(-1) ||
        !(await memberships?.departmentExists?.(workspace, group.departmentId))
      )
        throw forbidden("Choose your current primary department.");
      const department = (await memberships?.listDepartments?.(workspace))?.find((d) => d.id === group.departmentId);
      if (!department) throw forbidden("This department is no longer available.");
      audience = department.displayPath + (group.includeDescendants ? " and subdepartments" : "");
    }
    const ids = data.capabilityIds as string[];
    const digest = createHash("sha256")
      .update(JSON.stringify([workspace, source.id, groupId]))
      .digest("hex");
    const description =
      "Publish a read-only " +
      kind +
      " for " +
      audience +
      ". Review these steps: " +
      ids.join(" → ") +
      (kind === "flow"
        ? data.timeUndetermined && !data.selectedLocalTime
          ? ". Inactive, no time selected."
          : ". Inactive, " + data.weekday + " " + proposalLocalTime(data) + " (" + data.timeZone + ")."
        : ".");
    return {
      id: digest,
      workspace,
      kind,
      targetScope: "organization",
      patternKey: "contribution:" + digest,
      title: ("Shared " + kind + " for " + audience + " · " + ids[0]).slice(0, 120),
      description,
      draftPayload: {
        sourceProposal: source.id,
        capabilityIds: ids,
        description,
        ...(groupId && { departmentGroupId: groupId }),
        ...(kind === "flow" && {
          preserveSteps: true,
          weekday: data.weekday,
          timeZone: data.timeZone,
          schedule: data.schedule,
          ...(data.timeUndetermined && !data.selectedLocalTime
            ? { timeUndetermined: true }
            : { suggestedLocalTime: proposalLocalTime(data) }),
        }),
      },
      status: "proposed",
      evidenceCount: source.evidenceCount,
      createdAt: now(),
    };
  }

  async function reportDecision(
    context: ExecutionContext,
    updated: LearningProposalRecord,
    action: string,
    active: boolean,
  ) {
    const flowId = updated.draftPayload.assetId;
    if (updated.kind === "flow" && updated.targetUserId) {
      await notifications?.resolveDecision?.(
        context,
        updated.targetUserId,
        LEARNING_ATTENTION_KINDS.flow,
        { type: "models.learning", id: updated.id },
        action,
      );
      if (typeof flowId === "string")
        await notifications
          ?.notify(context, {
            recipients: [updated.targetUserId],
            app: "models",
            category: "proposal",
            key: "models.learning.saved:" + updated.id,
            attention: { kind: "notifications.notice", level: "P3", inboxOnly: true },
            title: {
              id: active ? "models.learning.proposal.active" : "models.learning.proposal.inactive",
            },
            body: { id: "models.learning.proposal.saved" },
            link: "/#/flows/f/" + encodeURIComponent(flowId),
            actor: updated.targetUserId,
            includeActor: true,
            resource: { type: "models.learning", id: updated.id },
            urgency: "normal",
          })
          .catch(() => undefined);
    }

    await writeAudit(context, "models.learning.proposals.decide", {
      resource: { workspace: context.workspace, type: "models.learning", id: updated.id },
    });
    await events?.publish(
      context,
      "models.learning.proposal.changed",
      {
        proposalId: updated.id,
        kind: updated.kind,
        targetScope: updated.targetScope,
        status: updated.status,
      },
      { subject: updated.id },
    );
  }

  // Only a completed asset write can issue a receipt. A worker never repeats the
  // creation, publication, grant or activation, even if two workers see the same receipt.
  async function finishDecision(context: ExecutionContext, receipt: LearningProposalRecord) {
    const { pendingDecision, ...draftPayload } = receipt.draftPayload;
    if (
      !receipt.decidedBy ||
      receipt.decidedAt === undefined ||
      typeof draftPayload.assetId !== "string" ||
      (pendingDecision !== "accept" && pendingDecision !== "enable" && pendingDecision !== "enabled")
    )
      return;
    const accepted: LearningProposalRecord = { ...receipt, draftPayload, status: "accepted" };
    // A failed close leaves the receipt intact for the periodic worker.
    if (await processOpsRepository.updateClaim(accepted, receipt.decidedAt).catch(() => false)) {
      await reportDecision(
        context,
        accepted,
        pendingDecision === "accept" ? "accept" : "enable",
        pendingDecision === "enabled",
      );
    }
  }

  const recoveryTask = "models.learning.reconcile";
  // A separate, durable handoff is needed only when the proposal store could
  // not persist the receipt itself. Never put method contents or source data in a task.
  options.tasks?.defineQueue({
    name: recoveryTask,
    concurrency: 1,
    timeoutMs: 30_000,
    maxWaiting: 1000,
    maxWaitingPerOrganization: 200,
    organizationShare: 1,
  });
  options.tasks?.define({
    kind: recoveryTask,
    queue: recoveryTask,
    description: "Link an already created asset to its original review after a storage failure.",
    maxAttempts: 10,
    async run({ proposalId, decidedAt, ...metadata }: AssetReceipt, { context }) {
      const row = await processOpsRepository.getProposal(context.workspace, proposalId);
      if (!row || row.status !== "proposed" || row.decidedBy !== context.actor.id || row.decidedAt !== undefined)
        return;
      const receipt = { ...row, decidedAt, draftPayload: { ...row.draftPayload, ...metadata } };
      if (await processOpsRepository.updateClaim(receipt)) await finishDecision(context, receipt);
    },
  });

  const deliveryTask = "models.learning.deliver";
  async function deliverFlow(context: ExecutionContext, proposal: LearningProposalRecord) {
    const { id, draftPayload: data } = proposal;
    const manual = !!data.approvalRoute;
    const weekday = String(data.weekday);
    await notifications?.notify(context, {
      recipients: [context.actor.id],
      actor: context.actor.id,
      includeActor: true,
      app: "models",
      category: "proposal",
      key: "models.learning.proposal:" + id,
      title: manual
        ? { id: "models.learning.proposal.route", params: { count: proposal.evidenceCount } }
        : { id: "models.learning.proposal.flow.title", params: { label: String(data.label), weekday } },
      body: manual
        ? { id: "models.learning.proposal.manual", params: { paths: (data.paths as string[]).join("\n") } }
        : {
            id: "models.learning.proposal.weeklyTime",
            params: { weekday, zone: String(data.timeZone), time: String(data.suggestedLocalTime ?? "09:00") },
          },
      link: "/#/notifications?source=models",
      expiresAt: proposal.createdAt + offerLifetime,
      resource: { type: "models.learning", id },
      urgency: "normal",
      attention: flowReview(
        proposal,
        manual ||
          (data.preserveSteps === true && safeSequence(proposal, capabilitiesRegistry?.()?.definitions() ?? [])),
      ),
    });
  }

  async function offerFlow(context: ExecutionContext, proposal: LearningProposalRecord) {
    try {
      await deliverFlow(context, proposal);
    } catch (error) {
      if (!options.tasks) throw error;
      await options.tasks.enqueue(deliveryTask, { id: proposal.id }, context, {
        priority: "batch",
        idempotencyKey: proposal.id,
      });
    }
  }
  options.tasks?.define({
    kind: deliveryTask,
    queue: recoveryTask,
    description: "Retry a missed flow suggestion while its evidence and permissions still apply.",
    async run({ id }: { id: string }, { context }) {
      const proposal = await processOpsRepository.getProposal(context.workspace, id);
      if (
        !proposal ||
        proposal.status !== "proposed" ||
        proposal.kind !== "flow" ||
        proposal.targetUserId !== context.actor.id ||
        context.role === "guest" ||
        (await emergencyStop?.()?.isActive(context.workspace))
      )
        return;
      if (!(await currentOffers([proposal], context, true)).length) return;
      await deliverFlow(context, proposal);
    },
  });

  async function saveDecision(context: ExecutionContext, updated: LearningProposalRecord, record: AssetReceipt) {
    const receipt: LearningProposalRecord = {
      ...updated,
      status: "proposed",
      draftPayload: { ...updated.draftPayload, pendingDecision: record.pendingDecision },
    };
    // An unacknowledged write can already have been settled by a different worker.
    const persist = async () => {
      try {
        return await processOpsRepository.updateClaim(receipt);
      } catch {
        const row = await processOpsRepository.getProposal(context.workspace, record.proposalId);
        if (
          row?.decidedAt === record.decidedAt &&
          row.decidedBy === context.actor.id &&
          row.draftPayload.assetId === record.assetId
        )
          return true;
        return processOpsRepository.updateClaim(receipt);
      }
    };
    let saved: boolean;
    try {
      saved = await persist();
    } catch (error) {
      if (!options.tasks) throw error;
      await options.tasks.enqueue(recoveryTask, record, context, {
        priority: "batch",
        idempotencyKey: record.proposalId,
      });
      return;
    }
    if (!saved) throw conflict("The proposal claim changed during creation.");
    await finishDecision(context, receipt);
  }

  let cursor: { workspace: string; id: string } | undefined;
  async function reconcileDecisions() {
    // Bound a worker tick. An unavailable tenant must not starve later rows.
    const page = await processOpsRepository.pendingClaims(100, cursor);
    for (const receipt of page) {
      const context: ExecutionContext = {
        workspace: receipt.workspace,
        actor: SYSTEM_ACTOR,
        scopes: [],
        channel: "automation",
        requestId: randomUUID(),
      };
      await finishDecision(context, receipt).catch(() => undefined);
    }
    cursor = page.length === 100 ? { workspace: page[99].workspace, id: page[99].id } : undefined;
  }

  async function suggestedSkillIds(context: ExecutionContext, ids: readonly string[]) {
    const { actor, workspace } = context;
    if (actor.kind !== "person" || actor.agent || context.delegation || context.role === "guest" || !ids.length)
      return [];
    const pending = await processOpsRepository.listProposals(workspace, {
      targetScope: "personal",
      targetUserId: actor.id,
      status: "proposed",
    });
    // Consider the whole inbox when comparing variants, not just today's
    // additions. Never rehearse an unrelated approval to qualify a skill.
    const ranked = await currentOffers(
      pending.filter((p) => !p.draftPayload.approvalRoute),
      context,
      true,
    );
    const requested = new Set(ids);
    return suggestedSkills(ranked, now())
      .filter((p) => p.kind === "skill" && requested.has(p.id))
      .map((p) => p.id);
  }

  const capabilities: Capability[] = [
    // ==================== L.6: Personal View ("What of my work was used for learning") ====================
    cap<{ proposalId?: string; includeOffers?: boolean }>(
      {
        ...memberBase,
        id: "models.learning.mine",
        kind: "query",
        effect: "none",
        idempotent: true,
        requires: { scopes: ["read"] },
        acts: [{ act: "read", resource: "models.learning" }],
        description:
          "Reads the signed-in employee's personal learning summary ('What of my work was used for learning'): applicable organization/department capture switches, own opt-out settings, erasure status, own capture counts by app and mode, and pending personal skill/flow proposals.",
        input: {
          type: "object",
          additionalProperties: false,
          properties: {
            proposalId: { type: "string", minLength: 1, description: "Review just this personal suggestion." },
            includeOffers: {
              type: "boolean",
              description: "Set false for a privacy view without recommendation previews.",
            },
          },
        },
        output: {
          type: "object",
          required: [
            "notice",
            "structureCaptureEnabled",
            "contentCaptureEnabled",
            "contentEnabledApps",
            "applicablePolicies",
            "optOut",
            "erased",
            "ownSummary",
            "pendingProposals",
          ],
          properties: {
            notice: { type: "string" },
            departmentId: { type: "string" },
            departmentName: { type: "string" },
            structureCaptureEnabled: { type: "boolean" },
            contentCaptureEnabled: { type: "boolean" },
            contentEnabledApps: { type: "array", items: { type: "string" } },
            applicablePolicies: { type: "array", items: { type: "object" } },
            optOut: { type: "object" },
            erased: { type: "boolean" },
            ownSummary: {
              type: "object",
              required: ["totalCaptures", "structureOnlyCaptures", "contentCaptures", "byApp", "byOutcome"],
              properties: {
                totalCaptures: { type: "integer" },
                structureOnlyCaptures: { type: "integer" },
                contentCaptures: { type: "integer" },
                byApp: { type: "object", additionalProperties: { type: "integer" } },
                byOutcome: { type: "object", additionalProperties: { type: "integer" } },
              },
            },
            pendingProposals: { type: "array", items: { type: "object" } },
            savedMethods: { type: "array", items: { type: "object" } },
            governedFlows: { type: "array", items: { type: "object" } },
          },
        },
      },
      async (_input, context) => {
        requirePerson(context);
        const userId = context.actor.id;
        const [policies, optOut, erased, myCaptures, myProposals, deptChain, allDepts, accepted] = await Promise.all([
          learningRepository.listPolicies(context.workspace),
          learningRepository.getOptOut(context.workspace, userId),
          learningRepository.isUserErased(context.workspace, userId),
          learningRepository.listCaptures(context.workspace, { userId, limit: 2000 }),
          processOpsRepository.listProposals(context.workspace, {
            targetScope: "personal",
            targetUserId: userId,
            status: "proposed",
          }),
          memberships?.departmentChain
            ? memberships.departmentChain(context.workspace, { user: userId }).catch(() => [] as string[])
            : Promise.resolve([] as string[]),
          memberships?.listDepartments
            ? memberships.listDepartments(context.workspace).catch(() => [])
            : Promise.resolve([]),
          processOpsRepository.listProposals(context.workspace, {
            targetScope: "personal",
            targetUserId: userId,
            status: "accepted",
            limit: 20,
          }),
        ]);
        const defs = capabilitiesRegistry?.()?.definitions() ?? [];

        const offers = _input.proposalId ? myProposals.filter((p) => p.id === _input.proposalId) : myProposals;
        const current =
          _input.includeOffers === false ? [] : await currentOffers(offers, context, true, myCaptures, accepted);
        const chainSet = new Set(deptChain);
        // departmentChain is root..leaf, so the employee's primary (leaf) department is deptChain.at(-1) (Finding #4).
        const primaryDeptId = deptChain.length > 0 ? deptChain[deptChain.length - 1] : undefined;
        const status = scopeReader(
          context,
          primaryDeptId,
          capabilitiesRegistry?.(),
          learningRepository,
          myCaptures,
          options.orgRoles,
        );
        const eligible = new Set<string>();
        const holds = accepted.length
          ? await options.skills?.()?.contributionHolds?.(context.workspace, userId)
          : undefined;
        if (holds)
          for (const p of accepted) {
            const { assetId, observedProject } = p.draftPayload;
            if (typeof assetId !== "string" || holds.has(assetId) || (await status(p)).issue) continue;
            if (
              observedProject === null ||
              (observedProject === undefined && recoverScope(p, myCaptures)?.observedProject === null)
            )
              eligible.add(p.id);
          }
        const matchedDept = primaryDeptId ? allDepts.find((d) => d.id === primaryDeptId) : undefined;
        const primaryDeptName = primaryDeptId
          ? (matchedDept?.displayPath ?? matchedDept?.name ?? primaryDeptId)
          : undefined;

        const applicablePolicies = policies.filter(
          (p) => p.scopeType === "organization" || (p.scopeType === "department" && chainSet.has(p.scopeId)),
        );

        // Exact root-to-leaf layered resolution matching learning.ts (properly removes '*' when overridden to false).
        const resolved = resolveEffectiveMemberCaptureSwitches(policies, deptChain);

        const byApp: Record<string, number> = {};
        const byOutcome: Record<string, number> = {};
        let structureOnlyCaptures = 0;
        let contentCaptures = 0;
        for (const c of myCaptures) {
          if (c.captureMode === "content") contentCaptures += 1;
          else structureOnlyCaptures += 1;
          byApp[c.app] = (byApp[c.app] ?? 0) + 1;
          byOutcome[c.outcome] = (byOutcome[c.outcome] ?? 0) + 1;
        }

        return {
          notice: resolved.employeeNotice,
          ...(primaryDeptId ? { departmentId: primaryDeptId } : {}),
          ...(primaryDeptName ? { departmentName: primaryDeptName } : {}),
          structureCaptureEnabled: resolved.structureCapture && !erased && !optOut?.structureOptOut,
          contentCaptureEnabled: resolved.contentCapture && !erased && !optOut?.contentOptOut,
          contentEnabledApps: !erased && !optOut?.contentOptOut ? resolved.contentEnabledApps : [],
          applicablePolicies,
          optOut: {
            structureOptOut: optOut?.structureOptOut ?? false,
            contentOptOut: optOut?.contentOptOut ?? false,
            ...(optOut?.reason ? { reason: optOut.reason } : {}),
            ...(optOut?.updatedAt !== undefined ? { updatedAt: optOut.updatedAt } : {}),
          },
          erased,
          ownSummary: {
            totalCaptures: myCaptures.length,
            structureOnlyCaptures,
            contentCaptures,
            byApp,
            byOutcome,
          },
          pendingProposals: (_input.includeOffers && !_input.proposalId
            ? suggestedSkills(current, now())
            : current
          ).map((p) =>
            p.kind === "flow"
              ? {
                  ...p,
                  draftPayload: {
                    ...p.draftPayload,
                    canEnable: p.patternKey.startsWith("approval:")
                      ? !!p.draftPayload.preview
                      : p.draftPayload.preserveSteps === true && safeSequence(p, defs),
                  },
                }
              : p,
          ),
          governedFlows: erased || optOut?.structureOptOut ? [] : await governedFlows(accepted, context),
          savedMethods:
            erased || optOut?.structureOptOut
              ? []
              : accepted
                  .filter(
                    (p) =>
                      eligible.has(p.id) &&
                      p.draftPayload.assetId &&
                      safeSequence(p, defs) &&
                      (p.kind === "skill" || p.draftPayload.preserveSteps),
                  )
                  .map((p) => ({
                    id: p.id,
                    assetId: p.draftPayload.assetId,
                    title: p.title,
                    capabilityIds: p.draftPayload.capabilityIds,
                  })),
        };
      },
      memberAvailability,
    ),

    // ==================== L.2: Fast Loop Skill & Flow Proposals ====================
    cap<{ targetScope?: LearningProposalScope; skipSchedules?: boolean; idleSchedules?: string[] }>(
      {
        ...memberBase,
        id: "models.learning.proposals.scan",
        kind: "command",
        effect: "write",
        idempotent: false,
        requires: { scopes: ["write"] },
        acts: [{ act: "create", resource: "models.learning" }],
        description:
          "Scans confirmed trajectories and repeated weekly rhythms to propose new skills (from >=3 repeated trajectories) and P2 flow proposals (e.g. same weekly report assembled 4 Mondays running), backing off on proposal kinds the person keeps declining.",
        input: {
          type: "object",
          additionalProperties: false,
          properties: {
            targetScope: {
              enum: [...LEARNING_PROPOSAL_SCOPES],
              description: "Scan scope: 'personal' for the signed-in person (default) or 'organization' (admin only).",
            },
            skipSchedules: { type: "boolean", description: "Skip recurring flow suggestions for this review." },
            idleSchedules: {
              type: "array",
              items: { type: "string", minLength: 1 },
              maxItems: 200,
              description:
                "The scheduled review may withhold similar weekly suggestions for these idle personal drafts.",
            },
          },
        },
        output: {
          type: "object",
          required: ["created", "proposals"],
          properties: {
            created: { type: "array", items: { type: "object" } },
            proposals: { type: "array", items: { type: "object" } },
            reviewKeys: { type: "array", items: { type: "string" } },
          },
        },
      },
      async (input, context) => {
        const scope: LearningProposalScope = input.targetScope ?? "personal";
        if (scope === "organization") {
          await requirePrivilege(context, ["models.learning.manage"]);
        } else {
          requirePerson(context);
        }

        // Part O.6: Emergency Stop pauses automated learning proposal scans cleanly without creating new proposals.
        if (await emergencyStop?.()?.isActive(context.workspace)) {
          return { created: [], proposals: [] };
        }

        const targetUserId = scope === "personal" ? context.actor.id : undefined;
        const automatic = scope === "personal" && context.actor.agent?.onItsOwn;
        const policies = automatic ? await learningRepository.listPolicies(context.workspace) : [];
        const chain = targetUserId ? await chainOf(context.workspace, targetUserId) : [];
        const department = chain.at(-1);
        const duties = targetUserId && (await dutyStamp(options.orgRoles, context.workspace, targetUserId));
        const scopeStamp = targetUserId
          ? {
              observedDepartment: department ?? null,
              observedRole: context.role,
              ...(duties && { observedDuties: duties }),
            }
          : {};
        const [captures, existingProposals, erasedIds, optOuts] = await Promise.all([
          learningRepository.listCaptures(context.workspace, {
            ...(targetUserId ? { userId: targetUserId } : {}),
            limit: 2000,
          }),
          processOpsRepository.listProposals(context.workspace, {
            targetScope: scope,
            ...(targetUserId ? { targetUserId } : {}),
            limit: 500,
          }),
          targetUserId
            ? learningRepository
                .isUserErased(context.workspace, targetUserId)
                .then((erased) => (erased ? [targetUserId] : []))
            : learningRepository.erasedUserIds(context.workspace),
          targetUserId
            ? learningRepository.getOptOut(context.workspace, targetUserId).then((optOut) => (optOut ? [optOut] : []))
            : learningRepository.listOptOuts(context.workspace),
        ]);
        const erasedSet = new Set(erasedIds);
        const optOutMap = new Map(optOuts.map((o) => [o.userId, o]));

        // Preserve the explicit scan's kind-level backoff. A busy employee's
        // older refusals must not permanently starve unrelated daily work.
        const refusalStrength = new Map<string, number>();
        const declinesByKind: Record<LearningProposalKind, number> = { skill: 0, flow: 0 };
        const activePatternKeys = new Set<string>();
        const declinedAt = new Map<string, number>();
        let schedules: ReturnType<typeof scheduleInventory> | undefined;
        const recurring = () => (schedules ??= scheduleInventory(context));
        const readScope = scopeReader(
          context,
          department,
          capabilitiesRegistry?.(),
          learningRepository,
          captures,
          options.orgRoles,
        );
        // Even an unrelated pattern collected in a previous assignment
        // cannot seed a new role. A proposal timestamp is a lower bound
        // on the transfer, never a guessed employment date.
        const checkedAt = now();
        let evidenceAfter = 0;
        // An intervening assignment also splits the history when someone
        // returns to a department before any proposal was created there.
        if (targetUserId) {
          for (const capture of captures) {
            if (
              capture.kind === "trajectory" &&
              capture.departmentId !== department &&
              capture.createdAt <= checkedAt &&
              !capture.deletedSinceCapture &&
              !capture.sensitivityLabels.some(isRestrictedLabel)
            )
              evidenceAfter = Math.max(evidenceAfter, capture.createdAt);
          }
        }
        const staleMethods = new Set<string>();
        const relevant: LearningProposalRecord[] = [];
        for (const p of existingProposals) {
          const changedRole =
            targetUserId &&
            ((p.draftPayload.observedRole !== undefined && p.draftPayload.observedRole !== context.role) ||
              (p.draftPayload.observedDuties !== undefined && p.draftPayload.observedDuties !== duties));
          if (targetUserId && (changedRole || changedDepartment(p, department))) {
            evidenceAfter = Math.max(evidenceAfter, p.createdAt);
          }
          if (expiredFlow(p, checkedAt)) {
            // Silence is not a negative preference. Hold the pattern until its
            // original evidence leaves the observation window.
            activePatternKeys.add(p.patternKey);
            if (automatic && targetUserId) {
              await notifications?.resolveDecision?.(
                context,
                targetUserId,
                LEARNING_ATTENTION_KINDS.flow,
                { type: "models.learning", id: p.id },
                "superseded",
              );
            }
            continue;
          }
          const outdated =
            targetUserId &&
            p.status === "proposed" &&
            p.draftPayload.documentStamp &&
            !(await proposalSource(context, p, captures));
          if (outdated || changedRole)
            declinedAt.set(p.patternKey, Math.max(declinedAt.get(p.patternKey) ?? -1, p.createdAt));
          if (outdated || (targetUserId && p.status !== "declined" && (await readScope(p)).issue)) {
            staleMethods.add(p.id);
            if (automatic && p.status === "proposed" && p.kind === "flow")
              await notifications?.resolveDecision?.(
                context,
                targetUserId,
                LEARNING_ATTENTION_KINDS.flow,
                { type: "models.learning", id: p.id },
                "superseded",
              );
            continue;
          }
          if (automatic && p.status === "proposed" && p.kind === "flow") {
            const route = p.draftPayload.approvalRoute as Route | undefined;
            const registry = capabilitiesRegistry?.();
            const stale = route
              ? registry && !(await rehearseRoute(registry, context, route).catch(() => undefined))
              : input.skipSchedules || (p.draftPayload.preserveSteps && sameSchedule(p, await recurring()));
            if (stale)
              await notifications?.resolveDecision?.(
                context,
                context.actor.id,
                LEARNING_ATTENTION_KINDS.flow,
                { type: "models.learning", id: p.id },
                "superseded",
              );
          }
          if (p.status === "declined") {
            const decision = p.decidedAt ?? p.createdAt;
            if (!automatic) declinesByKind[p.kind] += 1;
            else if (!changedRole && !changedDepartment(p, department))
              refusalStrength.set(
                p.patternKey,
                Math.max(refusalStrength.get(p.patternKey) ?? 0, feedbackWeight(decision, checkedAt)),
              );
            declinedAt.set(p.patternKey, Math.max(declinedAt.get(p.patternKey) ?? 0, p.decidedAt ?? p.createdAt));
          }
          if (p.status === "proposed" || p.status === "accepted") activePatternKeys.add(p.patternKey);
          if (automatic && !changedRole) relevant.push(p);
        }
        // The feedback window is not an inventory. An older, enabled
        // method can cover today's work even after its votes age out.
        // Keep this evidence out of ranking and negative feedback.
        if (automatic && targetUserId && scope === "personal") {
          const known = new Set(existingProposals.map((p) => p.id));
          const accepted = await processOpsRepository.listProposals(context.workspace, {
            targetScope: "personal",
            targetUserId,
            kind: "skill",
            status: "accepted",
            limit: 500,
          });
          for (const p of accepted) {
            if (known.has(p.id) || !equivalentMethodKey(p) || changedDepartment(p, department)) continue;
            const { observedRole, observedDuties } = p.draftPayload;
            if (observedRole !== undefined && observedRole !== context.role) continue;
            if (observedDuties !== undefined && observedDuties !== duties) continue;
            if (!(await readScope(p)).issue) relevant.push(p);
          }
        }
        const covered = coverage(context, relevant);

        // Never collect a saved draft or an enabled flow, even if accepted concurrently.
        if (automatic && targetUserId) {
          const before = checkedAt - 30 * 86_400_000;
          await processOpsRepository.purgePendingFlows(context.workspace, targetUserId, before);
          // An unreviewed suggestion is disposable only when no current
          // evidence remains. A truncated history cannot establish absence.
          if (captures.length < 2000) {
            const recent = new Set(
              captures.filter((c) => c.kind === "trajectory" && c.createdAt >= before).map(workPattern),
            );
            const retired = existingProposals.filter(
              (p) =>
                p.kind === "skill" &&
                p.draftPayload.discovered === true &&
                p.createdAt < before &&
                p.status === "proposed" &&
                !p.decidedBy &&
                !recent.has(p.patternKey.split(":").at(-1)!),
            );
            if (retired.length)
              await processOpsRepository.purgePendingSkills(
                context.workspace,
                targetUserId,
                before,
                retired.map((p) => p.id),
              );
          }
        }

        // Older proposals grouped only by tool names (and the first label for flows). Honor those decisions too.
        function canSuggest(key: string, previousKey: string, at: number) {
          if (activePatternKeys.has(key) || activePatternKeys.has(previousKey)) return false;
          return at > Math.max(declinedAt.get(key) ?? -1, declinedAt.get(previousKey) ?? -1);
        }

        if (evidenceAfter) {
          Object.assign(scopeStamp, { evidenceAfter });
          // A role change can occur without a department change.
          if (checkedAt - evidenceAfter < 30 * 86_400_000) Object.assign(scopeStamp, { afterTransfer: true });
        }
        const skillThreshold = 3 + declinesByKind.skill * 2;
        const flowThreshold = 4 + declinesByKind.flow * 2;
        const minimum = scope === "organization" ? skillThreshold : Math.min(skillThreshold, flowThreshold);
        const confirmedOutcomes = new Set(["accepted", "approved", "edited"]);
        const candidates = new Map<string, LearningCapture[]>();
        for (const c of captures) {
          // Feedback about an answer (including this scan's own decisions) is not a sequence of work.
          if (
            c.kind !== "trajectory" ||
            !c.capabilityIds.length ||
            c.sourceResourceType === "copilot.skill" ||
            c.approvals.some((s) => s.reuse && s.reuse.kind !== "knowledge")
          )
            continue;
          if (targetUserId && (c.departmentId !== department || c.createdAt <= evidenceAfter)) continue;
          if (automatic && !resolveLayeredCapturePolicy(policies, chain, c.app).structureCapture) continue;
          if (
            automatic &&
            c.capabilityIds.some(
              (id) => /^(?:models\.learning|copilot\.(?:memory|skill))\./.test(id) || id === "approvals.request.decide",
            )
          )
            continue;
          if (!confirmedOutcomes.has(c.outcome) || c.deletedSinceCapture) continue;
          if (c.approvals.some((step) => step.decision === "declined") || c.sensitivityLabels.some(isRestrictedLabel))
            continue;
          if (c.sourceResourceType === PROJECT_RESOURCE_TYPE && !c.sourceResourceId) continue;
          if (scope === "organization" && (c.audience !== "org_wide" || c.sourceResourceType === PROJECT_RESOURCE_TYPE))
            continue;
          if (erasedSet.has(c.userId) || optOutMap.get(c.userId)?.structureOptOut) continue;
          const pattern = workPattern(c);
          const group = candidates.get(pattern) ?? [];
          group.push(c);
          candidates.set(pattern, group);
        }

        // A formerly shared file may now be private, restricted or trashed. Check each source once per
        // scan and only for patterns frequent enough to yield a proposal.
        const allowedFiles = new Map<string, boolean>();
        const allowedProjects = new Map<string, boolean>();
        const confirmed = new Map<string, LearningCapture[]>();
        for (const [pattern, group] of candidates) {
          if (group.length < minimum) continue;
          const eligible: LearningCapture[] = [];
          for (const capture of group) {
            const { sourceResourceType: type, sourceResourceId: id } = capture;
            if (type === PROJECT_RESOURCE_TYPE) {
              if (!id) continue;
              if (!allowedProjects.has(id))
                allowedProjects.set(
                  id,
                  await projectAssigned(capabilitiesRegistry?.(), context, id).catch(() => false),
                );
              if (!allowedProjects.get(id)) continue;
            }
            if (type === "drive.file" || type === "file") {
              if (!id || !governance) continue;
              if (!allowedFiles.has(id)) {
                const available =
                  scope === "organization"
                    ? await governance.isFileOrgWide?.(context.workspace, id)
                    : !(await governance.isSourceDeleted(context.workspace, type, id));
                allowedFiles.set(
                  id,
                  !!available &&
                    !(await governance.fileSensitivityLabels(context.workspace, id)).some(isRestrictedLabel),
                );
              }
              if (!allowedFiles.get(id)) continue;
            }
            eligible.push(capture);
          }
          if (eligible.length >= minimum) confirmed.set(pattern, eligible);
        }

        const created: LearningProposalRecord[] = [];
        if (automatic && policies.some((p) => p.contentCapture && ["*", "approvals"].includes(p.app))) {
          // Approval history is optional. A missing permission must not block unrelated personal suggestions.
          for (const route of await routes(context, undefined, evidenceAfter).catch(() => [])) {
            if (activePatternKeys.has(route.patternKey) || declinedAt.has(route.patternKey)) continue;
            route.draftPayload = { ...route.draftPayload, ...scopeStamp };
            await processOpsRepository.putProposal(route);
            created.push(route);
            await events?.publish(
              context,
              "models.learning.proposal.changed",
              {
                proposalId: route.id,
                kind: route.kind,
                targetScope: route.targetScope,
                status: route.status,
              },
              { subject: route.id },
            );
            await offerFlow(context, route);
          }
        }
        if (
          automatic &&
          !confirmed.size &&
          !created.length &&
          !existingProposals.some((p) => p.status === "accepted" && p.draftPayload.assetId)
        )
          return { created, proposals: [] };
        const ts = now();
        const resolvedLoc =
          targetUserId && localization
            ? await localization.resolve({ workspace: context.workspace, user: targetUserId }).catch(() => undefined)
            : undefined;
        const zone = resolvedLoc?.timeZone ?? context.localization?.timeZone ?? "UTC";
        const userTimeZone = intlZoneRules.offsetSeconds(zone, ts) === undefined ? "UTC" : zone;
        const calendar = calendarDays(userTimeZone, ts);
        const firstDay = addDays(calendar.today, -29);

        // 1. Detect repeated confirmed trajectories -> Skill proposal
        for (const [pattern, captures] of confirmed) {
          const { app, capabilityIds, objectTypes } = captures[0];
          const patternKey = "skill:" + pattern;
          const previousKey = `skill:${app}:${capabilityIds.join("->")}`;
          const matching = captures.filter(
            (c) =>
              canSuggest(patternKey, previousKey, c.createdAt) &&
              (!automatic || (c.createdAt <= ts && calendar.day(c.createdAt) >= firstDay)),
          );
          const reluctance = Math.max(refusalStrength.get(patternKey) ?? 0, refusalStrength.get(previousKey) ?? 0);
          if (matching.length < skillThreshold + Math.round(2 * reluctance) || (automatic && needsCorrection(matching)))
            continue;
          let recurringDay: number | undefined;
          // A refresh burst is weak evidence for an unsolicited recommendation.
          if (automatic) {
            const effort = methodEffort(capabilityIds, documentReads(matching[0]).length);
            // A frequent standalone lookup saves no action. Keep scheduled work
            // and explicit scans independent of this unsolicited skill filter.
            if (
              !effort.potentialReduction &&
              !effort.sources &&
              !matching.some((c) => c.outcome === "approved" || c.approvals.some((a) => a.decision === "approved"))
            )
              continue;
            const dates = new Set(matching.map((c) => calendar.day(c.createdAt)));
            if (dates.size < 3) continue;
            // Wait one week for a likely scheduled companion, then release the skill even if the fourth run never comes.
            const weekly = consecutiveWeeks(dates) === dates.size;
            if (weekly && dates.size === 3 && [...dates].some((date) => date >= addDays(calendar.today, -7))) continue;
            if (weekly) {
              recurringDay = weekDayOf(calendar.day(matching[0].createdAt)) % 7;
              const active = await recurring();
              if (active?.has(scheduleKey(recurringDay, userTimeZone, capabilityIds))) continue;
            }
          }
          if (scope === "organization" && new Set(matching.map((c) => c.userId)).size < 2) continue;
          const source = targetUserId && (await observedSource(context, matching));
          if (source === null) continue;
          const label = objectTypes[0] ?? app;
          const proposal: LearningProposalRecord = {
            id: randomUUID(),
            workspace: context.workspace,
            kind: "skill",
            targetScope: scope,
            ...(targetUserId ? { targetUserId } : {}),
            patternKey,
            title: `Skill for ${label} workflow (${app})`,
            description: `Observed ${matching.length} confirmed trajectories calling ${capabilityIds.join(" → ")}. Draft as a reusable ${scope} skill.`,
            draftPayload: {
              ...scopeStamp,
              ...(automatic && { discovered: true }),
              ...(source && { documentStamp: source.stamp }),
              observedProject:
                matching[0].sourceResourceType === PROJECT_RESOURCE_TYPE ? matching[0].sourceResourceId : null,
              ...(recurringDay !== undefined && { recurringDay, timeZone: userTimeZone }),
              app,
              capabilityIds,
              objectTypes,
              description: `On request, help with ${label} in ${app} using ${capabilityIds.join(", ")}. Do not schedule this skill.`,
            },
            evidenceCount: matching.length,
            status: "proposed",
            createdAt: ts,
          };
          if (automatic && recurringDay !== undefined && (await recurring())?.covers(proposal)) continue;
          if (automatic && (await covered(proposal))) continue;
          await processOpsRepository.putProposal(proposal);
          created.push(proposal);
          await events?.publish(
            context,
            "models.learning.proposal.changed",
            {
              proposalId: proposal.id,
              kind: proposal.kind,
              targetScope: proposal.targetScope,
              status: proposal.status,
            },
            { subject: proposal.id },
          );
        }

        // 2. Detect repeated rhythmic weekly sequences (e.g. same report assembled 4 Mondays running!) -> P2 Flow proposal
        //    Uses the person's configured IANA time zone (fallback UTC) rather than hardcoded UTC day boundaries (Part L.2).
        if (scope === "personal" && targetUserId && !input.skipSchedules) {
          const supported =
            automatic &&
            new Set(
              capabilitiesRegistry?.()
                ?.definitions()
                .filter((def) => def.channels.includes("automation"))
                .map((def) => def.id),
            );
          const rhythmGroups = new Map<
            string,
            {
              weekday: number;
              app: string;
              label: string;
              capabilityIds: string[];
              dates: Set<string>;
              project?: string;
              evidence: LearningCapture[];
            }
          >();
          for (const [pattern, captures] of confirmed) {
            if (captures.length < flowThreshold) continue;
            const { app, objectTypes, capabilityIds } = captures[0];
            // Dropping a non-automatable step would change the work the person was asked to approve.
            if (supported && !capabilityIds.every((id) => supported.has(id))) continue;
            // A sequence of tool names cannot reconstruct a human gate. An
            // attended method can still be proposed as a skill for review.
            if (
              automatic &&
              captures.some((c) => c.outcome === "approved" || c.approvals.some((step) => step.decision === "approved"))
            )
              continue;
            const label = objectTypes[0] ?? `${app} report`;
            for (const capture of captures) {
              const date = calendar.day(capture.createdAt);
              const weekday = weekDayOf(date) % 7;
              const prefix = `flow:wd${weekday}:`;
              const key = prefix + pattern;
              if (!canSuggest(key, `${prefix}${app}:${capabilityIds.join("->")}:${label}`, capture.createdAt)) continue;
              const group = rhythmGroups.get(key) ?? {
                weekday,
                app,
                label,
                capabilityIds,
                evidence: captures,
                dates: new Set<string>(),
                project: capture.sourceResourceType === PROJECT_RESOURCE_TYPE ? capture.sourceResourceId : undefined,
              };
              group.dates.add(date);
              rhythmGroups.set(key, group);
            }
          }

          const idleIds = new Set(automatic ? input.idleSchedules : []);
          const idle = idleIds.size
            ? existingProposals.filter(
                (p) =>
                  !staleMethods.has(p.id) &&
                  typeof p.draftPayload.weeklyDraftRevision === "number" &&
                  typeof p.draftPayload.assetId === "string" &&
                  idleIds.has(p.draftPayload.assetId),
              )
            : [];
          for (const [patternKey, group] of rhythmGroups) {
            const weeks = consecutiveWeeks(group.dates);
            const requiredWeeks = flowThreshold + Math.round(refusalStrength.get(patternKey) ?? 0);
            if (weeks < requiredWeeks || (automatic && needsCorrection(group.evidence))) continue;
            if (
              automatic &&
              ![...group.dates].some((date) => date >= addDays(calendar.today, -7) && date <= calendar.today)
            )
              continue;
            const active = await recurring();
            if (!active || active.has(scheduleKey(group.weekday, userTimeZone, group.capabilityIds))) continue;
            const suggestedLocalTime = automatic ? weeklyTime(group.evidence, group.dates, userTimeZone) : undefined;
            // Without a reliable hour the only immediate choice would be a
            // draft. Leave the manual skill available. Do not reserve the
            // pattern or record a decline, so a later stable week can qualify.
            if (automatic && !suggestedLocalTime) continue;
            const source = await observedSource(context, group.evidence);
            if (source === null) continue;
            // A new revision invalidates source checks but does not change
            // the purpose. A different decision on the same files can.
            const weeklyPurpose =
              source &&
              createHash("sha256")
                .update(
                  JSON.stringify([
                    context.workspace,
                    targetUserId,
                    source.previews.map((item) => item.id).toSorted(),
                    source.purpose?.action,
                    source.purpose?.relation,
                  ]),
                )
                .digest("hex");
            const weekdayName = WEEKDAY_NAMES[group.weekday] ?? "Monday";
            const rruleDay = WEEKDAY_RRULE[group.weekday] ?? "MO";
            const companion =
              automatic &&
              [...created, ...existingProposals].find(
                (item) =>
                  item.status === "proposed" &&
                  item.patternKey === "skill:" + patternKey.slice(patternKey.lastIndexOf(":") + 1),
              );
            const proposal: LearningProposalRecord = {
              id: randomUUID(),
              workspace: context.workspace,
              kind: "flow",
              targetScope: "personal",
              targetUserId,
              patternKey,
              title: `Make "${group.label}" a weekly ${weekdayName} flow`,
              description: `You assemble ${group.label} every ${weekdayName} (${weeks} ${weekdayName}s running). Make it a flow?`,
              draftPayload: {
                ...scopeStamp,
                observedProject: group.project ?? null,
                ...(source && { documentStamp: source.stamp, weeklyPurpose }),
                priority: "P2",
                weekday: weekdayName,
                timeZone: userTimeZone,
                ...(suggestedLocalTime && { suggestedLocalTime }),
                schedule: `FREQ=WEEKLY;BYDAY=${rruleDay}`,
                ...(automatic && { preserveSteps: true }),
                ...(companion && { companionSkillId: companion.id }),
                app: group.app,
                label: group.label,
                capabilityIds: group.capabilityIds,
                description: `Every ${weekdayName}, run ${group.label} using ${group.capabilityIds.join(" -> ")}`,
              },
              evidenceCount: weeks,
              status: "proposed",
              createdAt: ts,
            };
            if (
              deferWeeklyPurpose(
                proposal,
                idle,
                (at) => weeks >= 4 && [...group.dates].toSorted().at(-4)! > calendar.day(at),
              ) ||
              (automatic && (active.covers(proposal) || (await covered(proposal))))
            )
              continue;
            await processOpsRepository.putProposal(proposal);
            created.push(proposal);

            await offerFlow(context, proposal);

            await events?.publish(
              context,
              "models.learning.proposal.changed",
              {
                proposalId: proposal.id,
                kind: proposal.kind,
                targetScope: proposal.targetScope,
                status: proposal.status,
              },
              { subject: proposal.id },
            );
          }
        }

        const proposals = await processOpsRepository.listProposals(context.workspace, {
          targetScope: scope,
          ...(targetUserId ? { targetUserId } : {}),
        });
        const reviewKeys: string[] = [];
        const registry = capabilitiesRegistry?.();
        if (
          automatic &&
          registry &&
          targetUserId &&
          !erasedSet.has(targetUserId) &&
          !optOutMap.get(targetUserId)?.structureOptOut
        ) {
          for (const item of proposals) {
            if (item.status === "accepted" && item.draftPayload.assetId && staleMethods.has(item.id))
              reviewKeys.push(item.id);
          }
          const routes = proposals.filter(
            (p) =>
              p.status === "accepted" &&
              !changedDepartment(p, department) &&
              p.draftPayload.approvalRoute &&
              p.draftPayload.assetId,
          );
          for (const item of routes.slice(0, 20)) {
            const route = item.draftPayload.approvalRoute as Route;
            if (!(await rehearseRoute(registry, context, route).catch(() => undefined))) reviewKeys.push(item.id);
          }
        }
        return {
          created,
          proposals: await currentOffers(proposals, context),
          ...(reviewKeys.length && { reviewKeys }),
        };
      },
      proposalAvailability,
    ),

    cap<{ kind?: LearningProposalKind; targetScope?: LearningProposalScope; status?: LearningProposalStatus }>(
      {
        ...memberBase,
        id: "models.learning.proposals.list",
        kind: "query",
        effect: "none",
        idempotent: true,
        requires: { scopes: ["read"] },
        acts: [{ act: "read", resource: "models.learning" }],
        description:
          "Lists fast-loop skill and flow proposals. Employees see only their own personal proposals; administrators may list organization-scope proposals (never another employee's personal proposals per L.6).",
        input: {
          type: "object",
          additionalProperties: false,
          properties: {
            kind: { enum: [...LEARNING_PROPOSAL_KINDS] },
            targetScope: { enum: [...LEARNING_PROPOSAL_SCOPES] },
            status: { enum: [...LEARNING_PROPOSAL_STATUSES] },
          },
        },
        output: {
          type: "object",
          required: ["proposals"],
          properties: { proposals: { type: "array", items: { type: "object" } } },
        },
      },
      async (input, context) => {
        const scope: LearningProposalScope = input.targetScope ?? "personal";
        if (scope === "organization") {
          await requirePrivilege(context, ["models.learning.manage"]);
          const proposals = await processOpsRepository.listProposals(context.workspace, {
            targetScope: "organization",
            ...(input.kind ? { kind: input.kind } : {}),
            ...(input.status ? { status: input.status } : {}),
          });
          return { proposals: proposals.filter((p) => p.status !== "proposed" || !p.decidedBy) };
        }
        requirePerson(context);
        const proposals = await currentOffers(
          await processOpsRepository.listProposals(context.workspace, {
            targetScope: "personal",
            targetUserId: context.actor.id,
            ...(input.kind ? { kind: input.kind } : {}),
            ...(input.status ? { status: input.status } : {}),
          }),
          context,
          true,
        );
        // Derive bounded usage from retained observations. A sensitive run or a
        // revoked asset never yields record contents, and a test is not a live use.
        const registry = capabilitiesRegistry?.();
        if (registry && !context.actor.agent) {
          const linked = proposals
            .filter((p) => p.status === "accepted" && typeof p.draftPayload.assetId === "string")
            .slice(0, 20);
          const captures = linked.some((p) => p.kind === "skill")
            ? await learningRepository.listCaptures(context.workspace, { userId: context.actor.id, limit: 2000 })
            : [];
          for (const proposal of linked) {
            const id = proposal.draftPayload.assetId;
            const metric = async () => {
              if (proposal.kind === "skill") {
                const skill = (await registry.execute("copilot.skill.get", { id }, context)) as { state: string };
                const operations = proposal.draftPayload.capabilityIds as string[];
                const calls = captures.filter(
                  (c) =>
                    c.sourceResourceType === "copilot.skill" &&
                    c.sourceResourceId === id &&
                    !c.deletedSinceCapture &&
                    !c.sensitivityLabels.some(isRestrictedLabel) &&
                    c.createdAt >= (proposal.decidedAt ?? 0) &&
                    operations.every((op) => c.capabilityIds.includes(op)),
                );
                return {
                  state: skill.state,
                  completed: calls.length,
                  lastUsedAt: Math.max(0, ...calls.map((c) => c.createdAt)) || undefined,
                };
              }
              const flow = (await registry.execute("automation.flow.get", { id }, context)) as { enabled: boolean };
              const runs = (await registry.execute(
                "automation.run.list",
                { format: "document", flow: id, limit: 10 },
                context,
              )) as { id: string; mode: string; state: string; at: number }[];
              const live = runs.filter((r) => r.mode === "live");
              let review = 0,
                unverified = 0;
              const completed = live.filter((r) => r.state === "done");
              const route = proposal.draftPayload.approvalRoute as Route | undefined;
              if (route) {
                for (const run of completed) {
                  const detail = (await registry.execute("automation.run.get", { id: run.id }, context)) as {
                    steps: { name: string; state: string }[];
                  };
                  const outcome = approvalOutcome(detail.steps, route);
                  if (outcome === "review") review++;
                  if (outcome === "unverified") unverified++;
                }
              }
              return {
                state: flow.enabled ? "on" : "off",
                tests: runs.filter((r) => r.mode === "test").length,
                completed: completed.length - review - unverified,
                failed: live.filter((r) => r.state === "failed").length,
                review,
                unverified,
                lastUsedAt: Math.max(0, ...live.map((r) => r.at)) || undefined,
              };
            };
            const usage = await metric().catch(() => ({ state: "unavailable" }));
            proposals[proposals.indexOf(proposal)] = { ...proposal, draftPayload: { ...proposal.draftPayload, usage } };
          }
        }
        // A rejected schedule is only suppression feedback. An explicit status query can audit it.
        return {
          proposals: input.status ? proposals : proposals.filter((p) => p.kind !== "flow" || p.status !== "declined"),
        };
      },
      proposalAvailability,
    ),

    cap<{
      id: string;
      decision: "accept" | "enable" | "decline" | "nominate";
      localTime?: string;
      departmentGroupId?: string;
      reason?: string;
    }>(
      {
        ...memberBase,
        id: "models.learning.proposals.decide",
        kind: "command",
        effect: "write",
        idempotent: true,
        requires: { scopes: ["write"] },
        acts: [
          { act: "approve", resource: "models.learning", target: "id" },
          { act: "decline", resource: "models.learning", target: "id" },
        ],
        description:
          "Decline without creating an asset, accept a skill or inactive flow, or enable a verified personal flow. Nominate a saved read-only method for independent review by an administrator. A department group limits publication to its members.",
        input: {
          type: "object",
          additionalProperties: false,
          required: ["id", "decision"],
          properties: {
            id: { type: "string", minLength: 1 },
            decision: { enum: ["accept", "enable", "decline", "nominate"] },
            localTime: {
              type: "string",
              pattern: "^([01][0-9]|2[0-3]):[0-5][0-9]$",
              description:
                "Optional local time for a personal read-only weekly schedule. Keeps the reviewed day and time zone. Accept saves it off.",
            },
            departmentGroupId: { type: "string", minLength: 1, maxLength: 160 },
            reason: { type: "string", maxLength: 500 },
          },
        },
        output: {
          type: "object",
          required: ["proposal"],
          properties: {
            proposal: { type: "object" },
            createdSkillId: { type: "string" },
            publishedSkillId: { type: "string" },
            draftedSkill: { type: "object" },
            flowId: { type: "string" },
            flowUrl: { type: "string" },
            draftedFlow: { type: "object" },
          },
        },
      },
      async (input, context) => {
        if (context.actor.agent?.onItsOwn) throw forbidden("A learning proposal needs a decision from its reviewer.");
        const existing = await processOpsRepository.getProposal(context.workspace, input.id);
        if (!existing) throw notFound(`Learning proposal "${input.id}" was not found.`);

        if (existing.targetScope === "personal") {
          requirePerson(context);
          if (existing.targetUserId !== context.actor.id) {
            throw forbidden(
              "Personal learning proposals can only be decided by the employee they belong to (Part L.6).",
            );
          }
        } else {
          await requirePrivilege(context, ["models.learning.manage"]);
        }

        if (
          input.localTime !== undefined &&
          (!/^(?:[01][0-9]|2[0-3]):[0-5][0-9]$/.test(input.localTime) ||
            !["accept", "enable"].includes(input.decision) ||
            existing.kind !== "flow" ||
            existing.targetScope !== "personal" ||
            existing.draftPayload.preserveSteps !== true ||
            existing.draftPayload.approvalRoute ||
            existing.patternKey.startsWith("approval:") ||
            !safeSequence(existing, capabilitiesRegistry?.()?.definitions() ?? []) ||
            context.actor.agent ||
            context.delegation)
        )
          throw invalid("Only the owner may select a local time for a personal read-only weekly schedule.");

        if (input.decision === "nominate") {
          if (context.actor.agent || existing.targetUserId !== context.actor.id)
            throw forbidden("Only the contributor may nominate a method.");
          const proposal = await contribution(existing, input.departmentGroupId);
          if (await processOpsRepository.getProposal(context.workspace, proposal.id))
            throw conflict("This method was already submitted for review.");
          const registry = capabilitiesRegistry?.();
          if (!registry) throw conflict("The original asset cannot be verified.");
          await registry.execute(
            existing.kind === "skill" ? "copilot.skill.get" : "automation.flow.get",
            { id: existing.draftPayload.assetId },
            context,
          );
          await processOpsRepository.putProposal(proposal);
          await writeAudit(context, decisionCapability, {
            resource: { workspace: context.workspace, type: "models.learning", id: proposal.id },
          });
          await events?.publish(
            context,
            "models.learning.proposal.changed",
            {
              proposalId: proposal.id,
              kind: proposal.kind,
              targetScope: proposal.targetScope,
              status: proposal.status,
            },
            { subject: proposal.id },
          );
          return { proposal };
        }
        if (input.departmentGroupId) throw forbidden("A reviewer cannot change the publication audience.");
        const sourceId = existing.draftPayload.sourceProposal;
        const department = existing.draftPayload.departmentGroupId;
        if (typeof sourceId === "string" && input.decision !== "decline") {
          const source = await processOpsRepository.getProposal(context.workspace, sourceId);
          if (
            !source ||
            context.actor.kind !== "person" ||
            context.actor.agent ||
            source.targetUserId === context.actor.id
          ) {
            throw forbidden("Publication needs a separate administrator acting in person.");
          }
          const fresh = await contribution(source, typeof department === "string" ? department : undefined);
          if (
            fresh.id !== existing.id ||
            JSON.stringify(fresh.draftPayload) !== JSON.stringify(existing.draftPayload)
          ) {
            throw conflict("The method or its audience changed. Review it again.");
          }
        }

        if (expiredFlow(existing, now())) throw conflict("This flow suggestion has expired.");
        // Enforce one-time decision state machine (Finding #10).
        if (existing.status !== "proposed" || existing.decidedBy) {
          throw conflict(`Learning proposal "${existing.id}" was already ${existing.status}.`);
        }

        const enable = input.decision === "enable";
        if (enable && existing.draftPayload.timeUndetermined && !input.localTime)
          throw invalid("Choose a local time before enabling a routine with varying hours.");
        if (
          enable &&
          (context.actor.agent ||
            context.delegation ||
            existing.targetScope !== "personal" ||
            existing.kind !== "flow" ||
            (!existing.patternKey.startsWith("approval:") &&
              (!existing.draftPayload.preserveSteps ||
                !safeSequence(existing, capabilitiesRegistry?.()?.definitions() ?? []))))
        ) {
          throw forbidden("Only a person may enable their reviewed submission or read-only schedule.");
        }
        const nextStatus: LearningProposalStatus = input.decision === "decline" ? "declined" : "accepted";
        let createdSkillId: string | undefined;
        let publishedSkillId: string | undefined;
        let draftedSkill: Record<string, unknown> | undefined;
        let flowId: string | undefined;
        let weeklyDraftRevision: number | undefined;
        let learnedSkillRevision: number | undefined;
        let flowUrl: string | undefined;
        let draftedFlow: Record<string, unknown> | undefined;

        // Strip the outer HTTP Idempotency-Key before nested `registry.execute` calls so inner capability writes never self-conflict.
        const { idempotencyKey: _outerIdempotencyKey, ...nestedContext } = context;

        // HTTP, MCP and attention actions may carry unrelated idempotency keys.
        // Claim the shared row before any nested capability can create an asset.
        if (!(await processOpsRepository.claimProposal(context.workspace, existing.id, context.actor.id))) {
          throw conflict("Another decision already claimed this proposal.");
        }
        let updated: LearningProposalRecord;
        try {
          if (nextStatus === "accepted") {
            const history = existing.draftPayload.documentStamp
              ? await learningRepository.listCaptures(context.workspace, { userId: context.actor.id, limit: 2000 })
              : undefined;
            if (!(await currentOffers([existing], context, false, history)).length)
              throw conflict("The proposal no longer applies to your current work.");
            const source = history && (await proposalSource(context, existing, history));
            if (history && (!source || context.actor.agent || context.delegation))
              throw conflict("Review the current source before accepting.");
            const registry = capabilitiesRegistry?.();
            const defs = registry?.definitions() ?? [];
            const hasCap = (id: string) => defs.some((d) => d.id === id);
            const promptDesc = String(existing.draftPayload.description ?? existing.description ?? existing.title);
            const caps = Array.isArray(existing.draftPayload.capabilityIds)
              ? (existing.draftPayload.capabilityIds as string[])
              : [];

            if (existing.kind === "skill") {
              let skillName =
                existing.title
                  .replace(/^Turn repeated "/i, "")
                  .replace(/" workflow into a skill$/i, "")
                  .trim()
                  .slice(0, 80) || "Learned skill";
              let skillDesc = promptDesc.slice(0, 200);
              let skillInstructions = `# ${existing.title}\n\nFollow the confirmed steps:\n${caps.map((c, i) => `${i + 1}. Call \`${c}\`.`).join("\n") || "1. Complete the workflow consistently."}\n`;

              if (!sourceId && hasCap("copilot.skill.draft")) {
                const viaDraft = await registry!
                  .execute("copilot.skill.draft", { description: promptDesc }, nestedContext)
                  .catch(() => undefined);
                if (viaDraft && typeof viaDraft === "object") {
                  const d = viaDraft as Record<string, unknown>;
                  if (typeof d.name === "string" && d.name.trim()) skillName = d.name.trim().slice(0, 80);
                  if (typeof d.description === "string" && d.description.trim())
                    skillDesc = d.description.trim().slice(0, 200);
                  if (typeof d.instructions === "string" && d.instructions.trim())
                    skillInstructions = d.instructions.trim();
                }
              }

              // Keep the observed operation discoverable even when the generated
              // title paraphrases it. No arguments or records go into the marker.
              if (
                caps.length &&
                caps.every((id) => defs.some((d) => d.id === id && d.kind === "query" && d.effect === "none"))
              ) {
                const marker = "\n\n" + observedOperation(caps);
                if (skillInstructions.length + marker.length <= SKILL_LIMITS.instructions) skillInstructions += marker;
              }
              if (hasCap("copilot.skill.create")) {
                const created = (await registry!.execute(
                  "copilot.skill.create",
                  { name: skillName, description: skillDesc, instructions: skillInstructions },
                  nestedContext,
                )) as Record<string, unknown> | undefined;
                if (created && typeof created.id === "string") {
                  createdSkillId = created.id;
                  await source?.pin({ kind: "skill", id: created.id }, source.purpose);
                  // Never let a later automated repair overwrite an author's
                  // version, a manual import or a shared contribution.
                  if (
                    existing.targetScope === "personal" &&
                    !sourceId &&
                    !source &&
                    existing.draftPayload.discovered &&
                    typeof created.revision === "number" &&
                    safeSequence(existing, defs)
                  )
                    learnedSkillRevision = created.revision;
                  let finalSkill: Record<string, unknown> = created;
                  if (existing.targetScope === "organization" && !department) {
                    if (!hasCap("copilot.skill.publish")) {
                      throw new WorkspaceError(
                        "unavailable",
                        "Organization skill publishing is not enabled; cannot accept organization-scoped skill proposal.",
                      );
                    }
                    // Do not swallow publish failures or misreport a personal-only skill as organization scope.
                    const published = (await registry!.execute(
                      "copilot.skill.publish",
                      { id: created.id },
                      nestedContext,
                    )) as Record<string, unknown> | undefined;
                    if (!published || typeof published.id !== "string") {
                      throw new WorkspaceError(
                        "internal",
                        "Publishing organization skill did not return a published skill ID.",
                      );
                    }
                    publishedSkillId = published.id;
                    createdSkillId = published.id;
                    finalSkill = published;
                  }
                  draftedSkill = {
                    ...finalSkill,
                    id: createdSkillId,
                    scope: publishedSkillId ? "organization" : "personal",
                    source: publishedSkillId ? "copilot.skill.publish" : "copilot.skill.create",
                    ...(publishedSkillId ? { published: true } : {}),
                  };
                }
              }

              if (!draftedSkill) {
                const slug =
                  existing.patternKey
                    .replace(/[^a-z0-9-]+/gi, "-")
                    .replace(/^-|-$/g, "")
                    .toLowerCase()
                    .slice(0, 48) || "learned-skill";
                draftedSkill = {
                  source: "copilot.skill.draft",
                  name: slug,
                  title: skillName,
                  description: skillDesc,
                  instructions: skillInstructions,
                  scope: existing.targetScope,
                };
              }
            } else {
              const cronDay = cronDayFromProposal(existing.draftPayload);
              const [hour, minute] = (input.localTime ?? proposalLocalTime(existing.draftPayload))
                .split(":")
                .map(Number);
              const flowSlug =
                existing.patternKey
                  .replace(/[^a-z0-9-]+/gi, "-")
                  .replace(/^-|-$/g, "")
                  .toLowerCase()
                  .slice(0, 48) || "learned-flow";
              const flowTitle = existing.title.slice(0, 120);
              const bindings =
                source && caps.length === 1 && caps[0] === "office.doc.read" ? source.previews : undefined;
              const validSteps = (bindings ? bindings.map(() => caps[0]) : caps)
                .map((capId) => defs.find((d) => d.id === capId && d.channels.includes("automation")))
                .filter((d): d is CapabilityDefinition => Boolean(d))
                .map((def, idx) => ({
                  [`step_${idx + 1}`]: {
                    call: `${def.id}:${def.version}@default`,
                    with: bindings ? { id: bindings[idx].id } : {},
                  },
                }));

              const preserveSteps = existing.draftPayload.preserveSteps === true;
              if (preserveSteps && (!validSteps.length || validSteps.length !== (bindings?.length ?? caps.length))) {
                throw conflict("A proposed operation is no longer available to flows. Review the sequence again.");
              }
              let definition: Record<string, unknown> = {
                document: {
                  dsl: "1.0.0",
                  namespace: context.workspace,
                  name: flowSlug,
                  version: "1.0.0",
                  title: flowTitle,
                  summary: promptDesc.slice(0, 500),
                  ...(preserveSteps && { metadata: { schedule: { timeZone: existing.draftPayload.timeZone } } }),
                },
                ...((!existing.draftPayload.timeUndetermined || input.localTime) && {
                  schedule: { cron: `${minute} ${hour} * * ${cronDay}` },
                }),
                do: validSteps,
              };

              // A scheduled suggestion has an observed order and weekday. Keep
              // both, leaving private inputs for the owner of the disabled draft.
              if (existing.patternKey.startsWith("approval:")) {
                const route = existing.draftPayload.approvalRoute as Route;
                const fresh = (await routes(nestedContext, route.templateId)).find(
                  (p) => p.patternKey === existing.patternKey,
                );
                if (!fresh || !hasCap("automation.flow.create"))
                  throw conflict("This approval route changed or its evidence is no longer available.");
                definition = approvalDefinition(
                  fresh.draftPayload.approvalRoute as Route,
                  definition.document as Record<string, unknown>,
                );
              } else if (!preserveSteps && hasCap("automation.flow.draft")) {
                const viaDraft = await registry!
                  .execute("automation.flow.draft", { description: promptDesc }, nestedContext)
                  .catch(() => undefined);
                if (viaDraft && typeof viaDraft === "object") {
                  const maybeDef = (viaDraft as Record<string, unknown>).definition;
                  if (maybeDef && typeof maybeDef === "object" && "document" in maybeDef && "do" in maybeDef) {
                    definition = maybeDef as Record<string, unknown>;
                  }
                }
              }

              if (
                enable &&
                (!hasCap("automation.flow.create") ||
                  !hasCap("automation.flow.verify") ||
                  !hasCap("automation.flow.turnon"))
              ) {
                throw conflict("Flow activation is unavailable.");
              }
              if (hasCap("automation.flow.create")) {
                const created = (await registry!.execute(
                  "automation.flow.create",
                  { name: flowTitle, definition },
                  nestedContext,
                )) as Record<string, unknown> | undefined;
                if (created && typeof created.id === "string") {
                  flowId = created.id;
                  if (
                    !enable &&
                    preserveSteps &&
                    !existing.draftPayload.approvalRoute &&
                    typeof created.draftRevision === "number" &&
                    safeSequence(existing, defs)
                  )
                    weeklyDraftRevision = created.draftRevision;
                  await source?.pin({ kind: "flow", id: created.id });
                  flowUrl = `#/flows/f/${encodeURIComponent(flowId)}`;
                  let enabled = false;
                  if (enable) {
                    // An invalid draft is recoverable in the editor. Do not retry creation on an activation failure.
                    const target = { id: flowId, revision: created.draftRevision };
                    try {
                      const checked = (await registry!.execute("automation.flow.verify", target, nestedContext)) as {
                        findings: { severity: string }[];
                      };
                      if (!checked.findings.some((f) => f.severity === "error")) {
                        await registry!.execute("automation.flow.turnon", target, nestedContext);
                        enabled = true;
                      }
                    } catch {
                      // Verification, current grants and the activation policy are authoritative.
                    }
                  }
                  draftedFlow = {
                    id: flowId,
                    flowUrl,
                    name: typeof created.name === "string" ? created.name : flowTitle,
                    enabled,
                    source: "automation.flow.create",
                    definition: created.definition ?? definition,
                  };
                }
              }

              if (!draftedFlow) {
                draftedFlow = {
                  source: "automation.flow.draft",
                  enabled: false,
                  definition,
                };
              }
            }
          }

          if (sourceId && nextStatus === "accepted" && !publishedSkillId) {
            const asset = flowId ?? createdSkillId;
            const registry = capabilitiesRegistry?.();
            if (!asset || !registry) throw conflict("The shared asset could not be created.");
            const subject = department ? { kind: "group", id: department } : { kind: "members" };
            await registry.execute("drive.access.grant", { id: asset, subject, role: "viewer" }, nestedContext);
          }
          const decidedAt = now();
          const assetId = flowId ?? createdSkillId;
          updated = { ...existing, status: nextStatus, decidedBy: context.actor.id, decidedAt };
          if (assetId) {
            const asset = {
              assetId,
              ...(weeklyDraftRevision !== undefined && { weeklyDraftRevision }),
              ...(learnedSkillRevision !== undefined && { learnedSkillRevision }),
              ...(flowId && input.localTime && { selectedLocalTime: input.localTime }),
            };
            updated.draftPayload = { ...existing.draftPayload, ...asset };
            await saveDecision(nestedContext, updated, {
              ...asset,
              proposalId: existing.id,
              decidedAt,
              pendingDecision: draftedFlow?.enabled ? "enabled" : enable ? "enable" : "accept",
            });
          } else {
            if (existing.kind === "flow" && nextStatus === "declined") {
              updated.title = "Declined flow";
              updated.description = "";
              updated.draftPayload = {};
            }
            await processOpsRepository.putProposal(updated);
          }
        } catch (error) {
          // Restore a retryable suggestion only when no asset has been created.
          // A partial write must never become a second live automation.
          if (!createdSkillId && !flowId) await processOpsRepository.putProposal(existing);
          throw error;
        }

        if (!flowId && !createdSkillId) await reportDecision(context, updated, input.decision, false);
        // Only an owner's own decision teaches a preference. An organization
        // review is not a vote on the employee's personal work.
        if (capturePort && context.actor.kind === "person" && !context.actor.agent && !context.delegation) {
          const personal = existing.targetScope === "personal";
          const signal = personal && existing.targetUserId === context.actor.id && preferenceGroup(existing);
          const routine = signal && routineSignal(existing);
          const extension = routine && routineSignal(existing, "extension");
          const subject = routine && subjectSignal(existing);
          await capturePort
            .recordAiOutcome(context, {
              app: "models",
              outcome: nextStatus === "accepted" ? "accepted" : "rejected",
              capabilityIds: ["models.learning.proposals.decide"],
              objectTypes: [
                `proposal:${existing.kind}`,
                ...(signal ? [signal] : []),
                ...(routine ? [routine] : []),
                ...(extension ? [extension] : []),
                ...(subject ? [subject] : []),
              ],
              audience: personal ? "private" : "org_wide",
            })
            .catch(() => undefined);
        }

        return {
          proposal: updated,
          ...(createdSkillId ? { createdSkillId } : {}),
          ...(publishedSkillId ? { publishedSkillId } : {}),
          ...(draftedSkill ? { draftedSkill } : {}),
          ...(flowId ? { flowId } : {}),
          ...(flowUrl ? { flowUrl } : {}),
          ...(draftedFlow ? { draftedFlow } : {}),
        };
      },
      proposalAvailability,
    ),

    // ==================== L.4: Per-Task Specialist Readiness Cards ====================
    cap(
      {
        ...adminBase,
        id: "models.learning.readiness.list",
        kind: "query",
        effect: "none",
        idempotent: true,
        requires: { scopes: ["read"] },
        acts: [{ act: "read", resource: "models.learning" }],
        description:
          "Computes per-task specialist training readiness cards (L.4): confirmed samples, preference pairs, monthly model cost, estimated specialist savings and quality, and recommendation ('keep_fast_loop' vs 'ready_to_train').",
        input: { type: "object", additionalProperties: false, properties: {} },
        output: {
          type: "object",
          required: ["cards"],
          properties: {
            cards: { type: "array", items: { type: "object" } },
            suppressed: { type: "boolean" },
            minimumGroupSize: { type: "integer" },
            message: { type: "string" },
          },
        },
      },
      async (_input, context) => {
        await requirePrivilege(context, ["models.learning.manage", "models.process.manage"]);
        const since30d = now() - 30 * 86_400_000;
        const [tasks, captures, traces, replays, usage30d, minSize] = await Promise.all([
          processOpsRepository.listTasks(context.workspace),
          learningRepository.listCaptures(context.workspace, { limit: 5000 }),
          processOpsRepository.listCallTraces(context.workspace, { from: since30d, limit: 5000 }),
          processOpsRepository.listReplays(context.workspace),
          modelsRepository.usageSummaryByUse(context.workspace, since30d),
          getMinimumGroupSize(minimumGroupSize?.(), context.workspace),
        ]);

        // Part S.1 minimum group size gate (Finding #10): fail closed if memberships absent or org headcount < minSize.
        let orgHeadcount = 0;
        if (memberships) {
          const allMembers = memberships.listMembersForReview
            ? await memberships.listMembersForReview(context.workspace)
            : [];
          const activeMembers = allMembers.filter((m) => m.state === "active" && m.role !== "guest");
          orgHeadcount =
            activeMembers.length > 0
              ? activeMembers.length
              : ((await memberships.memberIds?.(context.workspace)) ?? []).length;
        }
        const suppressedBySmallGroup = orgHeadcount < minSize;

        const confirmedOutcomes = new Set(["accepted", "approved", "edited"]);
        const effectiveTasks =
          tasks.length > 0
            ? tasks
            : [
                {
                  id: "default-expense-pre-review",
                  workspace: context.workspace,
                  useId: "copilot.chat",
                  name: "Expense Pre-Review & Routing",
                  description: "Default discovered task card",
                  inputSchema: {},
                  outputSchema: {},
                  metricName: "routing_accuracy",
                  constraints: {},
                  createdAt: now(),
                  updatedAt: now(),
                },
              ];

        const latestReplay = replays[0];
        const cards: TaskReadinessCard[] = effectiveTasks.map((task) => {
          const taskCaptures = captures.filter(
            (c) =>
              !c.deletedSinceCapture &&
              (c.objectTypes.includes(task.id) ||
                c.capabilityIds.includes(task.useId) ||
                (tasks.length === 0 && c.app === "copilot")),
          );
          const confirmedSamples = taskCaptures.filter((c) => confirmedOutcomes.has(c.outcome)).length;
          const preferencePairs = taskCaptures.filter((c) => c.outcome === "edited").length;

          const taskTraces = traces.filter((t) => t.taskId === task.id || (!t.taskId && t.useId === task.useId));
          const traceCostUsd = taskTraces.reduce((sum, t) => sum + t.costUsd, 0);
          const useCostUsd = (usage30d[task.useId]?.costMicros ?? 0) / 1_000_000;
          const monthlyModelCostUsd = Math.round(Math.max(traceCostUsd, useCostUsd) * 100) / 100;
          const estimatedSpecialistMonthlyCostUsd = Math.round(monthlyModelCostUsd * 0.25 * 100) / 100;
          const estimatedMonthlySavingUsd =
            Math.round((monthlyModelCostUsd - estimatedSpecialistMonthlyCostUsd) * 100) / 100;

          const currentQuality = latestReplay?.scores.overallBaselineAccuracy ?? 0.91;
          const estimatedSpecialistQuality = Math.min(
            0.99,
            Math.round((currentQuality + (!suppressedBySmallGroup && confirmedSamples >= 200 ? 0.03 : -0.02)) * 1000) /
              1000,
          );
          const readyToTrain =
            !suppressedBySmallGroup && confirmedSamples >= 200 && preferencePairs >= 50 && monthlyModelCostUsd >= 50;

          if (suppressedBySmallGroup) {
            return {
              taskId: task.id,
              taskName: task.name,
              useId: task.useId,
              suppressed: true,
              minimumGroupSize: minSize,
              message: smallGroupMessage(minSize),
              monthlyModelCostUsd,
              estimatedSpecialistMonthlyCostUsd,
              estimatedMonthlySavingUsd,
              estimatedSpecialistQuality,
              currentQuality,
              recommendation: "keep_fast_loop",
              rationale: `Keep using the fast loop (skills, prompts, and flows): sample counts are suppressed (${smallGroupMessage(minSize)}), and small organizations get better returns from fast-loop iterations before training specialists.`,
            };
          }

          return {
            taskId: task.id,
            taskName: task.name,
            useId: task.useId,
            confirmedSamples,
            preferencePairs,
            monthlyModelCostUsd,
            estimatedSpecialistMonthlyCostUsd,
            estimatedMonthlySavingUsd,
            estimatedSpecialistQuality,
            currentQuality,
            recommendation: readyToTrain ? "ready_to_train" : "keep_fast_loop",
            rationale: readyToTrain
              ? `Task has ${confirmedSamples} confirmed samples (${preferencePairs} preference pairs) and $${monthlyModelCostUsd.toFixed(2)}/month spend; training a private specialist is projected to save ~$${estimatedMonthlySavingUsd.toFixed(2)}/month.`
              : `Keep using the fast loop (skills, prompts, and flows): needs at least 200 confirmed samples (currently ${confirmedSamples}), 50 preference pairs (currently ${preferencePairs}), and $50/month spend (currently $${monthlyModelCostUsd.toFixed(2)}) before training a specialist pays off.`,
          };
        });

        return {
          cards,
          suppressed: suppressedBySmallGroup,
          minimumGroupSize: minSize,
          ...(suppressedBySmallGroup ? { message: smallGroupMessage(minSize) } : {}),
        };
      },
    ),

    // ==================== L.6: Regional Duty Acknowledgments List ====================
    cap(
      {
        ...adminBase,
        id: "models.learning.consent.list",
        kind: "query",
        effect: "none",
        idempotent: true,
        requires: { scopes: ["read"] },
        acts: [{ act: "read", resource: "models.learning" }],
        description:
          "Lists recorded regional duty acknowledgments (EU employee-representative consultation and Japan APPI notice confirmations) captured before enabling learning content capture (Part L.6).",
        input: { type: "object", additionalProperties: false, properties: {} },
        output: {
          type: "object",
          required: ["acknowledgments"],
          properties: { acknowledgments: { type: "array", items: { type: "object" } } },
        },
      },
      async (_input, context) => {
        await requirePrivilege(context, ["models.learning.manage"]);
        return { acknowledgments: await processOpsRepository.listConsentAcks(context.workspace) };
      },
    ),

    // ==================== L.7: Trained Specialist Model Assets & License Compliance ====================
    cap<{ status?: TrainedAssetStatus }>(
      {
        ...adminBase,
        id: "models.asset.list",
        kind: "query",
        effect: "none",
        idempotent: true,
        requires: { scopes: ["read"] },
        acts: [{ act: "read", resource: "models.asset" }],
        description:
          "Lists organization-owned trained specialist model and adapter assets, including their verified base model license, sensitivity label, encryption reference, and lifecycle audit state (Part L.7).",
        input: {
          type: "object",
          additionalProperties: false,
          properties: { status: { enum: [...TRAINED_ASSET_STATUSES] } },
        },
        output: {
          type: "object",
          required: ["assets"],
          properties: { assets: { type: "array", items: { type: "object" } } },
        },
      },
      async (input, context) => {
        await requirePrivilege(context, ["models.assets.manage", "models.learning.manage"]);
        const assets = await processOpsRepository.listTrainedAssets(context.workspace, input.status);
        // Redact encryptedRef on list — disclosed only via audited models.asset.export (Finding #11).
        return { assets: assets.map(redactAsset) };
      },
    ),

    cap<{
      name: string;
      baseModel: string;
      baseLicense: string;
      sensitivityLabelId: string;
      encryptedRef: string;
    }>(
      {
        ...adminBase,
        id: "models.asset.register",
        kind: "command",
        effect: "write",
        idempotent: false,
        audited: true,
        requires: { scopes: ["write"] },
        acts: [{ act: "create", resource: "models.asset" }],
        description:
          "Registers an organization-owned trained specialist model or adapter asset (Part L.7). Enforces ADR 0019 base-model license rules (Apache-2.0/MIT/permissive commercial fine-tuning only), attaches a sensitivity label and encrypted reference, and writes an audit record.",
        input: {
          type: "object",
          additionalProperties: false,
          required: ["name", "baseModel", "baseLicense", "sensitivityLabelId", "encryptedRef"],
          properties: {
            name: { type: "string", minLength: 1, maxLength: 160 },
            baseModel: { type: "string", minLength: 1, maxLength: 160 },
            baseLicense: { type: "string", minLength: 1, maxLength: 80 },
            sensitivityLabelId: { type: "string", minLength: 1, maxLength: 128 },
            encryptedRef: { type: "string", minLength: 1, maxLength: 400 },
          },
        },
        output: {
          type: "object",
          required: ["asset", "licenseCheck"],
          properties: {
            asset: { type: "object" },
            licenseCheck: { type: "object" },
          },
        },
      },
      async (input, context) => {
        await requirePrivilege(context, ["models.assets.manage"]);
        const name = input.name.trim();
        const baseModel = input.baseModel.trim();
        const baseLicense = input.baseLicense.trim();
        const sensitivityLabelId = input.sensitivityLabelId.trim();
        const encryptedRef = input.encryptedRef.trim();
        if (!name || !baseModel || !baseLicense || !sensitivityLabelId || !encryptedRef) {
          throw invalid("Asset name, baseModel, baseLicense, sensitivityLabelId, and encryptedRef must be non-empty.");
        }
        const licenseCheck = validateBaseModelLicense(baseLicense);
        if (!licenseCheck.allowed) {
          throw invalid(
            licenseCheck.reason ?? `Base model license "${baseLicense}" is not allowed under ADR 0019 / Part L.7.`,
          );
        }
        const asset: TrainedAssetRecord = {
          id: randomUUID(),
          workspace: context.workspace,
          name,
          baseModel,
          baseLicense,
          sensitivityLabelId,
          encryptedRef,
          status: "registered",
          registeredBy: context.actor.id,
          createdAt: now(),
        };
        await writeAudit(
          context,
          "models.asset.register",
          { resource: { workspace: context.workspace, type: "models.asset", id: asset.id } },
          true,
        );
        await processOpsRepository.putTrainedAsset(asset);
        await events?.publish(
          context,
          "models.asset.changed",
          { assetId: asset.id, action: "registered", status: asset.status },
          { subject: asset.id },
        );
        return { asset: redactAsset(asset), licenseCheck };
      },
    ),

    cap<{ id: string; passed: boolean; evaluationRef?: string; replayId?: string }>(
      {
        ...adminBase,
        id: "models.asset.evaluate",
        kind: "command",
        effect: "write",
        idempotent: true,
        audited: true,
        requires: { scopes: ["write"] },
        acts: [{ act: "edit", resource: "models.asset", target: "id" }],
        description:
          "Records an audited evaluation gate result for a registered trained specialist model asset (Part L.7), transitioning passing assets to 'evaluated' before they may be promoted.",
        input: {
          type: "object",
          additionalProperties: false,
          required: ["id", "passed"],
          properties: {
            id: { type: "string", minLength: 1 },
            passed: { type: "boolean", description: "Whether the specialist asset passed evaluation benchmarks." },
            evaluationRef: {
              type: "string",
              minLength: 1,
              maxLength: 200,
              description: "Optional external or sandbox evaluation identifier.",
            },
            replayId: {
              type: "string",
              minLength: 1,
              maxLength: 128,
              description: "Optional sandbox replay ID confirming the evaluation.",
            },
          },
        },
        output: { type: "object", required: ["asset"], properties: { asset: { type: "object" } } },
      },
      async (input, context) => {
        await requirePrivilege(context, ["models.assets.manage"]);
        const existing = await processOpsRepository.getTrainedAsset(context.workspace, input.id);
        if (!existing) throw notFound(`Trained model asset "${input.id}" was not found.`);
        if (existing.status === "retired") throw precondition("Cannot evaluate a retired trained model asset.");
        let evalRef = input.evaluationRef?.trim();
        if (input.replayId) {
          const replay = await processOpsRepository.getReplay(context.workspace, input.replayId);
          if (!replay) throw notFound(`Sandbox replay "${input.replayId}" was not found.`);
          if (input.passed && !replay.passed) {
            throw precondition(`Sandbox replay "${input.replayId}" failed; cannot mark asset evaluated as passed.`);
          }
          evalRef = evalRef || replay.id;
        }
        const ts = now();
        const updated: TrainedAssetRecord = {
          ...existing,
          status: input.passed ? (existing.status === "promoted" ? "promoted" : "evaluated") : "registered",
          evaluatedBy: context.actor.id,
          evaluatedAt: ts,
          ...(evalRef ? { evaluationRef: evalRef } : {}),
        };
        await writeAudit(
          context,
          "models.asset.evaluate",
          { resource: { workspace: context.workspace, type: "models.asset", id: input.id } },
          true,
        );
        await processOpsRepository.putTrainedAsset(updated);
        await events?.publish(
          context,
          "models.asset.changed",
          {
            assetId: input.id,
            action: "evaluated",
            status: updated.status,
            passed: input.passed,
          },
          { subject: input.id },
        );
        return { asset: redactAsset(updated) };
      },
    ),

    cap<{ id: string }>(
      {
        ...adminBase,
        id: "models.asset.promote",
        kind: "command",
        effect: "write",
        idempotent: true,
        audited: true,
        requires: { scopes: ["write"] },
        acts: [{ act: "approve", resource: "models.asset", target: "id" }],
        description:
          "Promotes an evaluated trained specialist model asset for production release binding, recording who promoted it in the audit log (Part L.7).",
        input: {
          type: "object",
          additionalProperties: false,
          required: ["id"],
          properties: { id: { type: "string", minLength: 1 } },
        },
        output: { type: "object", required: ["asset"], properties: { asset: { type: "object" } } },
      },
      async ({ id }, context) => {
        await requirePrivilege(context, ["models.assets.manage"]);
        const existing = await processOpsRepository.getTrainedAsset(context.workspace, id);
        if (!existing) throw notFound(`Trained model asset "${id}" was not found.`);
        if (existing.status === "retired") throw precondition("Cannot promote a retired trained model asset.");
        if (existing.status === "registered") {
          throw new WorkspaceError(
            "precondition_failed",
            (await refusalMessages(context))("models.refusal.evaluateFirst"),
            { hint: "Evaluate it with `models.asset.evaluate`.", hintCapabilities: ["models.asset.evaluate"] },
          );
        }
        const updated: TrainedAssetRecord = { ...existing, status: "promoted", promotedBy: context.actor.id };
        await writeAudit(
          context,
          "models.asset.promote",
          { resource: { workspace: context.workspace, type: "models.asset", id } },
          true,
        );
        await processOpsRepository.putTrainedAsset(updated);
        await events?.publish(
          context,
          "models.asset.changed",
          { assetId: id, action: "promoted", status: updated.status },
          { subject: id },
        );
        return { asset: redactAsset(updated) };
      },
    ),

    cap<{ id: string }>(
      {
        ...adminBase,
        id: "models.asset.export",
        kind: "command",
        effect: "external",
        openWorld: true,
        idempotent: true,
        audited: true,
        requires: { scopes: ["write"] },
        acts: [{ act: "export", resource: "models.asset", target: "id" }],
        description:
          "Authorizes a privilege-gated, audited export manifest for an encrypted, sensitivity-labeled trained specialist model asset (Part L.7).",
        input: {
          type: "object",
          additionalProperties: false,
          required: ["id"],
          properties: { id: { type: "string", minLength: 1 } },
        },
        output: {
          type: "object",
          required: [
            "assetId",
            "encryptedRef",
            "sensitivityLabelId",
            "baseModel",
            "baseLicense",
            "exportedAt",
            "exportedBy",
          ],
          properties: {
            assetId: { type: "string" },
            encryptedRef: { type: "string" },
            sensitivityLabelId: { type: "string" },
            baseModel: { type: "string" },
            baseLicense: { type: "string" },
            exportedAt: { type: "integer" },
            exportedBy: { type: "string" },
          },
        },
      },
      async ({ id }, context) => {
        await requirePrivilege(context, ["models.assets.manage"]);
        const existing = await processOpsRepository.getTrainedAsset(context.workspace, id);
        if (!existing) throw notFound(`Trained model asset "${id}" was not found.`);
        if (existing.status === "retired") throw precondition("Cannot export a retired trained model asset.");
        await writeAudit(
          context,
          "models.asset.export",
          { resource: { workspace: context.workspace, type: "models.asset", id } },
          true,
        );
        await events?.publish(
          context,
          "models.asset.changed",
          { assetId: id, action: "exported", status: existing.status },
          { subject: id },
        );
        return {
          assetId: existing.id,
          encryptedRef: existing.encryptedRef,
          sensitivityLabelId: existing.sensitivityLabelId,
          baseModel: existing.baseModel,
          baseLicense: existing.baseLicense,
          exportedAt: now(),
          exportedBy: context.actor.id,
        };
      },
    ),

    cap<{ id: string }>(
      {
        ...adminBase,
        id: "models.asset.retire",
        kind: "command",
        effect: "destructive",
        idempotent: true,
        audited: true,
        requires: { scopes: ["write"] },
        acts: [{ act: "delete", resource: "models.asset", target: "id" }],
        description:
          "Retires a trained specialist model asset so it can no longer be exported or bound to new releases, recording the retirement in the audit log (Part L.7).",
        input: {
          type: "object",
          additionalProperties: false,
          required: ["id"],
          properties: { id: { type: "string", minLength: 1 } },
        },
        output: { type: "object", required: ["asset"], properties: { asset: { type: "object" } } },
      },
      async ({ id }, context) => {
        await requirePrivilege(context, ["models.assets.manage"]);
        const existing = await processOpsRepository.getTrainedAsset(context.workspace, id);
        if (!existing) throw notFound(`Trained model asset "${id}" was not found.`);
        const updated: TrainedAssetRecord = { ...existing, status: "retired", retiredBy: context.actor.id };
        await writeAudit(
          context,
          "models.asset.retire",
          { resource: { workspace: context.workspace, type: "models.asset", id } },
          true,
        );
        await processOpsRepository.putTrainedAsset(updated);
        await events?.publish(
          context,
          "models.asset.changed",
          { assetId: id, action: "retired", status: updated.status },
          { subject: id },
        );
        return { asset: redactAsset(updated) };
      },
    ),
  ];

  return { capabilities, reconcileDecisions, suggestedSkillIds };
}
