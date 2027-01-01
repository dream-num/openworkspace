import { createHash } from "node:crypto";
import { personInPerson } from "@open-workspace/core/agent-delegation";
import type { ExecutionContext } from "@open-workspace/core/context";
import { WorkspaceError } from "@open-workspace/core/errors";
import type { OntologyDescription } from "@open-workspace/core/knowledge";
import { isRestrictedLabel } from "@open-workspace/core/learning";
import type { DocumentPurpose } from "@open-workspace/core/learning";
import { administers } from "@open-workspace/core/organization";
import type { CapabilityRegistry } from "@open-workspace/server-core/capabilities";
import { callerOf } from "@open-workspace/server-core/documents";
import type { Documents, EditorSnapshots } from "@open-workspace/server-core/documents";
import type { BitemporalKnowledgePort } from "@open-workspace/server-core/knowledge";
import type { LearningCapturePort, LearningGovernancePort, MethodStatus } from "@open-workspace/server-core/learning";
import {
  appliedRequest,
  assetValue,
  evidenceWindow,
  flowActivation,
  flowActivity,
  flowHistories,
  idleWeeklyDraft,
  flowStarted,
  scheduleReview,
  withFeedback,
} from "./asset-value.ts";
import type { AssetValue, FlowRevision, Observation } from "./asset-value.ts";
import { approvedSynonyms, fitsPurpose, operation, purposeScope } from "./document-purpose.ts";
import type { AiFeedbackStore } from "./feedback-repository.ts";
import { replayStrategies, revisionHistory } from "./learning-cycle.ts";
import type { Strategy } from "./learning-cycle.ts";
import type { CopilotRepository, StoredWork } from "./repository.ts";

type Kind = "knowledge" | "memory" | "skill" | "flow";
export interface SkillSelection {
  prompt: string;
  given: readonly string[];
  attachments: ReadonlySet<string>;
  matches: Set<string>;
  recorded: Map<string, NonNullable<MethodStatus["learnedSkill"]>>;
  strategies?: Map<string, Strategy[]>;
}
export interface AssetRef {
  kind: Kind;
  id: string;
}
export interface AssetLink {
  target: AssetRef;
  source: AssetRef;
  revision: string;
  reviewedAt: number;
  reviewer?: string;
  observed?: boolean;
  purpose?: DocumentPurpose;
  resultConflict?: boolean;
}
export interface AssetTerm {
  target: AssetRef;
  reviewedAt: number;
  validUntil?: number;
  retired?: boolean;
}
export interface AssetReview {
  target: AssetRef;
  source?: AssetRef;
  version: string;
  reviewOnly?: boolean;
  remove?: boolean;
  organization?: boolean;
  action?: "retire" | "renew";
  validUntil?: number;
  unavailableLink?: string;
}

interface Asset extends AssetRef {
  observedRevision?: number;
  name: string;
  revision: string;
  mine: boolean;
  organization?: boolean;
  canManage?: boolean;
}
type Change = (
  workspace: string,
  person: string,
  change: (work: StoredWork) => StoredWork | undefined,
) => Promise<StoredWork | undefined>;
const key = (ref: AssetRef) => ref.kind + ":" + ref.id;
const digest = (value: unknown) =>
  createHash("sha256")
    .update(JSON.stringify(value ?? null))
    .digest("hex");
const refOf = ({ kind, id }: AssetRef): AssetRef => ({ kind, id });
const inaccessible = () => new WorkspaceError("forbidden", "Only your own available assets can be reviewed here.");

// A personal edge pins the version its owner reviewed. Never copy document text,
// memory, names or ACLs into the graph. Resolve both ends again in the caller's scope.
export function createAssets(options: {
  repository: CopilotRepository;
  documents?: Documents;
  snapshots?: () => EditorSnapshots | undefined;
  knowledge?: () => BitemporalKnowledgePort | undefined;
  registry: CapabilityRegistry;
  learning?: LearningCapturePort;
  departmentChain?(workspace: string, target: { user: string }): Promise<string[]>;
  feedback?: Pick<AiFeedbackStore, "listFeedback">;
  governance?: () => LearningGovernancePort | undefined;
  now?: () => number;
  memory(context: ExecutionContext): Promise<boolean>;
}) {
  const { repository, documents, registry } = options;
  async function description(context: ExecutionContext) {
    const definition = registry.definitions().find((d) => d.id === "knowledge.ontology.describe");
    if (
      !definition ||
      (context.actor.agent && (await registry.agentDecision(context, definition)).decision !== "allowed")
    )
      return;
    return (await registry.execute(definition.id, {}, context).catch(() => undefined)) as
      | OntologyDescription
      | undefined;
  }

  async function published(context: ExecutionContext) {
    const terms = new Map<string, Asset>();
    const ontology = await description(context);
    if (!ontology) return terms;
    for (const term of [...ontology.types, ...ontology.relations]) {
      if (term.module !== "organization" || ("resources" in term && !term.kindOf)) continue;
      const id = "ontology:" + ("resources" in term ? "type:" : "relation:") + term.id;
      const name = ("aliases" in term && term.aliases?.[0]) || term.id;
      terms.set(id, { kind: "knowledge", id, name, revision: digest(term), mine: false });
    }
    return terms;
  }

  async function resolve(context: ExecutionContext, refs: AssetRef[], includeTerms: boolean) {
    const result = new Map<string, Asset>();
    const terms =
      includeTerms || refs.some((r) => r.kind === "knowledge" && r.id.startsWith("ontology:"))
        ? await published(context)
        : undefined;
    if (includeTerms && terms) for (const term of terms.values()) result.set(key(term), term);
    const { workspace, actor } = context;
    const reader = callerOf(context);
    const notes =
      refs.some((r) => r.kind === "memory") && (await options.memory(context))
        ? await repository.notes(workspace, actor.id)
        : [];
    for (const [k, ref] of new Map(refs.map((r) => [key(r), r]))) {
      const { kind, id } = ref;
      if (kind === "knowledge" && id.startsWith("ontology:")) {
        const term = terms?.get(id);
        if (term) result.set(k, term);
        continue;
      }
      if (kind === "memory") {
        const note = notes.find((n) => n.id === id);
        if (note)
          result.set(k, {
            kind,
            id,
            name: note.text.slice(0, 110),
            revision: digest(note),
            observedRevision: note.updatedAt,
            mine: true,
          });
        continue;
      }
      if (kind === "skill") {
        const skill = await repository.skill(workspace, id);
        if (!skill) continue;
        if (skill.scope === "organization" && skill.text) {
          result.set(k, {
            kind,
            id,
            name: skill.text.name,
            revision: digest(skill),
            mine: false,
            organization: true,
            canManage: !skill.role && administers(context.role) && personInPerson(context),
          });
          continue;
        }
      }
      if (!documents?.metadata) continue;
      const file = await documents.metadata(reader, id).catch(() => undefined);
      if (!file || file.kind !== (kind === "knowledge" ? "doc" : kind)) continue;
      const editor = kind === "knowledge" ? options.snapshots?.() : undefined;
      const revision = editor?.revision
        ? await editor.revision(reader, id).catch(() => undefined)
        : await (editor ?? documents)
            .read(reader, id)
            .then((saved) => saved.revision)
            .catch(() => undefined);
      if (revision === undefined) continue;
      const knowledge = kind === "knowledge" && options.knowledge?.();
      let version = String(revision);
      if (knowledge && knowledge.sourceBasis) {
        const basis = await knowledge
          .sourceBasis(context, { workspace, type: "drive.file", id })
          .catch(() => undefined);
        if (basis === undefined) continue;
        if (basis) version = digest([version, basis]);
      }
      result.set(k, {
        kind,
        id,
        name: file.name,
        revision: version,
        mine: file.mine,
        ...(kind === "knowledge" && { observedRevision: revision }),
      });
    }
    return result;
  }

  const now = options.now ?? Date.now;
  const expired = (term: AssetTerm, at: number) =>
    term.retired || (term.validUntil !== undefined && at >= term.validUntil);
  async function inspect(
    context: ExecutionContext,
    links: AssetLink[],
    terms: AssetTerm[],
    extra?: AssetRef[],
    includeTerms = !!extra,
  ) {
    const assets = await resolve(
      context,
      [...links.flatMap((link) => [link.target, link.source]), ...terms.map((term) => term.target), ...(extra ?? [])],
      includeTerms,
    );
    // A later classification can prohibit reuse without changing the editor
    // revision or the person's permission to open the original in Drive.
    const governed = new Set(links.filter((link) => link.observed).map((link) => key(link.source)));
    const governance = options.governance?.();
    for (const id of governed) {
      const document = assets.get(id);
      if (!document) continue;
      const labels = await governance?.fileSensitivityLabels(context.workspace, document.id).catch(() => undefined);
      if (!labels || labels.some(isRestrictedLabel)) assets.delete(id);
    }
    const methods = [...assets.values()].filter((a) => a.kind === "skill" || a.kind === "flow");
    const statuses = await options.learning?.methodStatus?.(
      context,
      methods.map((m) => m.id),
      true,
    );
    const blocked = new Set(methods.filter((m) => statuses?.get(m.id)?.issue).map(key));
    const at = now();
    for (const term of terms) if (expired(term, at)) blocked.add(key(term.target));
    for (const { target, source, revision, reviewer, resultConflict } of links) {
      const asset = assets.get(key(target));
      const authorized = reviewer ? asset?.organization : asset?.mine;
      if (resultConflict || assets.get(key(source))?.revision !== revision || !authorized) blocked.add(key(target));
    }
    // Propagate a lost permission or a changed version through the entire chain.
    for (let prior = -1; prior !== blocked.size;) {
      prior = blocked.size;
      for (const link of links) if (blocked.has(key(link.source))) blocked.add(key(link.target));
    }
    const version = digest([
      links,
      terms,
      [...assets].map(([id, a]) => [id, a.revision, a.mine]).sort(),
      [...blocked].sort(),
    ]);
    return { assets, blocked, version, statuses, at };
  }

  async function sharedPolicies(workspace: string) {
    return (await repository.skills(workspace, "organization")).flatMap((skill) => skill.policies ?? []);
  }

  function dependenciesOf(refs: AssetRef[], links: AssetLink[], terms: AssetTerm[]) {
    const upstream = new Set(refs.map(key));
    for (let prior = -1; prior !== upstream.size;) {
      prior = upstream.size;
      for (const link of links) if (upstream.has(key(link.target))) upstream.add(key(link.source));
    }
    return {
      links: links.filter((l) => upstream.has(key(l.target))),
      terms: terms.filter((t) => upstream.has(key(t.target))),
    };
  }

  async function blocked(context: ExecutionContext, kind: Kind, ids: string[], selection?: SkillSelection) {
    if (!ids.length) return new Set<string>();
    const work = await repository.work(context.workspace, context.actor.id);
    const personal = work?.assetLinks ?? [];
    const terms = work?.assetTerms ?? [];
    const statuses =
      kind === "skill" || kind === "flow" ? await options.learning?.methodStatus?.(context, ids) : undefined;
    const stale = new Set(ids.filter((id) => statuses?.get(id)?.issue));
    if (selection && kind === "skill") {
      const repairs = new Map(work?.learning?.repairs?.map((r) => [r.id, r]));
      for (const [id, status] of statuses ?? []) {
        if (status.issue || status.origin !== "recorded" || !status.learnedSkill?.subject) continue;
        const repair = repairs.get(id);
        const method = status.learnedSkill;
        selection.recorded.set(
          id,
          repair?.original === method.revision ? { ...method, revision: repair.revision } : method,
        );
      }
      const groups = new Map<string, Set<string>>();
      for (const { target, source, observed } of personal) {
        if (!observed || target.kind !== kind || !ids.includes(target.id)) continue;
        const documents = groups.get(target.id) ?? new Set<string>();
        documents.add(source.id);
        groups.set(target.id, documents);
      }
      let synonyms: Set<string> | undefined;
      for (const [id, documents] of groups) {
        if (selection.given.includes(id)) continue;
        const purpose = personal.find(
          (link) => link.target.kind === kind && link.target.id === id && link.observed,
        )?.purpose;
        const sameFiles =
          documents.size === selection.attachments.size &&
          [...documents].every((file) => selection.attachments.has(file));
        // Older joint methods contain no evidence about the task. They
        // remain available by explicit ID, never by attachment identity.
        if (!sameFiles || (!purpose && documents.size > 1)) {
          stale.add(id);
          continue;
        }
        if (purpose) {
          const scope = purposeScope(context.workspace, context.actor.id, documents);
          if (!fitsPurpose(scope, selection.prompt, purpose)) {
            if (!synonyms && operation(selection.prompt) === purpose.action) {
              const ontology = await description(context);
              const groups =
                ontology?.types.filter((t) => t.kindOf && t.module === "organization").map((t) => t.aliases ?? []) ??
                [];
              synonyms = approvedSynonyms(selection.prompt, groups);
            }
            if (!synonyms?.size || !fitsPurpose(scope, selection.prompt, purpose, synonyms)) {
              stale.add(id);
              continue;
            }
          }
        }
        selection.matches.add(id);
      }
    }
    const at = now();
    for (const term of terms)
      if (term.target.kind === kind && ids.includes(term.target.id) && expired(term, at)) stale.add(term.target.id);
    if (!personal.length && kind !== "skill") return stale;
    const links = [...personal, ...(await sharedPolicies(context.workspace))];
    if (!links.some((link) => link.target.kind === kind && ids.includes(link.target.id))) return stale;
    const dependencies = dependenciesOf(
      ids.map((id) => ({ kind, id })),
      links,
      terms,
    );
    const checked = await inspect(context, dependencies.links, dependencies.terms);
    return new Set(ids.filter((id) => stale.has(id) || checked.blocked.has(key({ kind, id }))));
  }

  async function history(context: ExecutionContext) {
    const from = now() - evidenceWindow;
    const uses: Observation[] | undefined = await options.learning?.assetUses?.(context, from);
    if (!uses) return;
    if (uses.some((u) => u.kind === "skill" && u.result === "completed")) {
      const sent = await options.learning?.outputInteractions?.(context, from, "chat");
      for (const use of uses) {
        const delivery = sent?.get(use.output);
        if (
          use.kind !== "skill" ||
          use.result !== "completed" ||
          !delivery ||
          delivery.at < use.at ||
          delivery.at > now()
        )
          continue;
        use.delivery = delivery.edited ? (delivery.change ?? "edited") : "unchanged";
        if (use.delivery === "business") use.adverseAt = delivery.at;
      }
    }
    if (uses.length && options.feedback) {
      const ratings = await options.feedback.listFeedback(context.workspace, {
        userId: context.actor.id,
        from,
        limit: 2000,
        explicitOnly: true,
      });
      withFeedback(
        uses,
        ratings.filter(
          (r) => r.userId === context.actor.id && r.workspace === context.workspace && r.createdAt <= now(),
        ),
      );
    }
    return uses;
  }

  // The user can still choose a method explicitly to retry it. Resolve
  // its actual file revision before applying a hold to automatic selection.
  async function reconsider(
    context: ExecutionContext,
    candidates: { id: string; revision?: number }[],
    selection?: SkillSelection,
  ) {
    const held = new Set<string>();
    if (!candidates.some((c) => c.revision !== undefined)) return held;
    const uses = await history(context);
    if (!uses?.length) return held;
    const work = await repository.work(context.workspace, context.actor.id);
    const at = now();
    for (const { id, revision } of candidates) {
      if (revision === undefined) continue;
      const target = { kind: "skill" as const, id };
      const term = work?.assetTerms?.find((t) => key(t.target) === key(target));
      const applicable = uses.filter((u) => u.at > (term?.reviewedAt ?? 0));
      const value = assetValue(target, String(revision), applicable, at, false);
      if (value?.action === "update" || value?.action === "retire") held.add(id);
      else if (
        selection?.strategies &&
        selection.recorded.get(id)?.revision === revision &&
        applicable.some((u) => u.id === id && u.trial)
      ) {
        const qualified = replayStrategies(revisionHistory(target, String(revision), applicable, at)).filter(
          (s) => s.stage === "released",
        );
        if (qualified.length) selection.strategies.set(id, qualified);
      }
    }
    return held;
  }

  async function flowUses(
    context: ExecutionContext,
    checked: Awaited<ReturnType<typeof inspect>>,
    observations: Observation[],
    terms: AssetTerm[],
    values: Map<string, AssetValue>,
    reader: ExecutionContext = context,
  ) {
    const flows = [...checked.assets.values()].filter(
      (item) => item.kind === "flow" && item.mine && !checked.blocked.has(key(item)),
    );
    const activity = new Map<string, ReturnType<typeof flowActivity> & { idleDraft: boolean }>();
    if (!flows.length || reader.workspace !== context.workspace || reader.actor.id !== context.actor.id)
      return activity;
    // A scheduled wake is not itself a flow step. Use the prepared agent
    // for capability reads and keep private receipts on the owner context.
    async function query<T>(id: string, input: object) {
      const def = registry.definitions().find((entry) => entry.id === id);
      if (!def || def.kind !== "query" || def.effect !== "none") return;
      if (reader.actor.agent && (await registry.agentDecision(reader, def)).decision !== "allowed") return;
      if ((await registry.check(id, input, reader)).refusal) return;
      return (await registry.execute(id, input, reader).catch(() => undefined)) as T | undefined;
    }
    type Run = {
      id: string;
      flow: string;
      actor?: { id: string };
      revision: number;
      mode: string;
      state: string;
      at: number;
    };
    const { runs, incomplete } = await flowHistories(
      flows.filter((flow) => checked.statuses?.get(flow.id)?.acceptedAt !== undefined).map((flow) => flow.id),
      (limit, flow) =>
        query<Run[]>("automation.run.list", {
          format: "document",
          limit,
          ...(flow && { flow }),
          after: checked.at - evidenceWindow,
        }),
    );
    const current = new Map(flows.map((flow) => [flow.id, flow.revision]));
    const opened = runs.some(
      (r) =>
        current.has(r.flow) && r.mode === "live" && r.state === "done" && !checked.statuses?.get(r.flow)?.approvalRoute,
    )
      ? await options.learning?.outputInteractions?.(context, checked.at - evidenceWindow, "automation")
      : undefined;
    let followUps: Promise<{ items: Parameters<typeof appliedRequest>[0] } | undefined> | undefined;
    const tests = new Map<string, Run>();
    const launches = new Map<string, number[]>();
    for (const run of runs) {
      const acceptedAt = checked.statuses?.get(run.flow)?.acceptedAt ?? 0;
      if (
        run.actor?.id !== context.actor.id ||
        current.get(run.flow) !== String(run.revision) ||
        run.at < acceptedAt ||
        run.at > checked.at
      )
        continue;
      if (run.mode === "test" && run.at > (tests.get(run.flow)?.at ?? 0)) tests.set(run.flow, run);
      if (run.mode !== "live" || !flowStarted(run.state)) continue;
      const times = launches.get(run.flow) ?? [];
      times.push(run.at);
      launches.set(run.flow, times);
      if (run.state !== "done" && run.state !== "failed") continue;
      // Submitting a request is not the business outcome. A declined
      // request may be exactly the right decision. Neither earns credit.
      let outcome: Observation["outcome"];
      if (run.state === "done" && checked.statuses?.get(run.flow)?.approvalRoute) {
        const detail = await query<{ answer?: { id?: string; status?: string } }>("automation.run.get", { id: run.id });
        if (!detail) incomplete.add(run.flow);
        if (!detail?.answer?.id || detail.answer.status !== "pending") continue;
        const approval = await query<{ status: string; requesterId: string; completedAt: number | null }>(
          "approvals.request.get",
          { id: detail.answer.id },
        );
        if (!approval) incomplete.add(run.flow);
        if (approval?.status !== "approved") continue;
        if (approval.requesterId === context.actor.id && approval.completedAt && approval.completedAt >= run.at) {
          followUps ??= query("todos.item.list", { view: "done" });
          const tasks = await followUps;
          if (tasks)
            outcome = appliedRequest(tasks.items, detail.answer.id, context.actor.id, approval.completedAt, checked.at)
              ? "applied"
              : "unobserved";
        }
      } else if (run.state === "done" && opened) {
        const event = opened.get(run.id);
        outcome = event && event.at >= run.at && event.at <= checked.at ? "opened" : "unobserved";
      }
      observations.push({
        kind: "flow",
        id: run.flow,
        output: run.id,
        outcome,
        at: run.at,
        revision: run.revision,
        result: run.state === "done" ? "completed" : "failed",
      });
    }
    for (const flow of flows) {
      const acceptedAt = checked.statuses?.get(flow.id)?.acceptedAt;
      if (acceptedAt === undefined || acceptedAt > checked.at) continue;
      const completed = observations.filter((o) => o.kind === "flow" && o.id === flow.id && o.result === "completed");
      // Read only the caller's learned flows. A file's existence and the
      // presence of a schedule do not tell us which revision is enabled.
      const draft = await query<FlowRevision>("automation.flow.get", { id: flow.id });
      const activation = flowActivation(draft, flow.revision, context.actor.id);
      const history = flowActivity(
        acceptedAt,
        checked.at,
        launches.get(flow.id) ?? [],
        completed.map((o) => o.at),
        incomplete.has(flow.id),
        activation,
        // Opt-out or an inaccessible follow-up can hide business use
        // even when the execution history itself is complete.
        completed.some((o) => o.outcome === undefined)
          ? undefined
          : completed.filter((o) => o.outcome === "applied" || o.outcome === "opened").map((o) => o.at),
      );
      const test = tests.get(flow.id);
      const original = draft && checked.statuses?.get(flow.id)?.weeklyDraftRevision === draft.draftRevision;
      activity.set(flow.id, { ...history, idleDraft: !!original && idleWeeklyDraft(history, checked.at, test?.at) });
      if (
        history.partial ||
        history.started ||
        test?.state !== "done" ||
        !original ||
        draft.draftRevision !== test.revision
      )
        continue;
      const term = terms.find((t) => key(t.target) === key(flow));
      const advice = scheduleReview(acceptedAt, checked.at, test.at, term?.reviewedAt);
      if (!advice) continue;
      // A paused or edited flow is a separate decision. Never re-offer it
      // based on the rehearsal of a previous version.
      if (activation === "draft") values.set(key(flow), advice);
    }
    return activity;
  }

  async function assess(
    context: ExecutionContext,
    links: AssetLink[],
    terms: AssetTerm[],
    refs: AssetRef[],
    includeTerms: boolean,
    since?: number,
    reader?: ExecutionContext,
  ) {
    const uses = await history(context);
    // Resolve only observed assets or existing links during a scheduled review.
    const observed = since === undefined ? (uses?.filter((o) => o.kind !== "knowledge").map(refOf) ?? []) : [];
    const checked = await inspect(context, links, terms, [...refs, ...observed], includeTerms);
    const values = new Map<string, AssetValue>();
    const activity = uses ? await flowUses(context, checked, uses, terms, values, reader) : undefined;
    if (uses) {
      for (const [id, asset] of checked.assets) {
        if (checked.blocked.has(id) || (!asset.mine && asset.kind !== "knowledge")) continue;
        if (asset.kind === "knowledge") {
          if (!uses.some((o) => key(o) === id)) continue;
          const labels = await options
            .governance?.()
            ?.fileSensitivityLabels(context.workspace, asset.id)
            .catch(() => undefined);
          if (!labels || labels.some(isRestrictedLabel)) continue;
        }
        const term = terms.find((t) => key(t.target) === id);
        const promotable =
          !!checked.statuses?.get(asset.id)?.promotionCandidate && !links.some((l) => key(l.target) === id);
        const value = assetValue(
          asset,
          String(asset.observedRevision ?? asset.revision),
          uses.filter((u) => u.at > (term?.reviewedAt ?? 0) && u.at >= (since ?? 0)),
          checked.at,
          promotable,
          checked.statuses?.get(asset.id)?.priorEdits,
        );
        if (value) values.set(id, value);
      }
    }
    const actions = [...values].filter(([, item]) => item.action !== "keep").sort(([a], [b]) => a.localeCompare(b));
    const version = actions.length ? digest([checked.version, actions]) : checked.version;
    return { ...checked, version, actions, values, activity, links, terms };
  }

  async function catalog(context: ExecutionContext, reviewOnly = false) {
    if (context.actor.kind !== "person" || context.actor.agent || context.delegation || context.role === "guest")
      throw inaccessible();
    const work = await repository.work(context.workspace, context.actor.id);
    const personal = work?.assetLinks ?? [];
    const terms = work?.assetTerms ?? [];
    const published = await repository.skills(context.workspace, "organization");
    const links = [...personal, ...published.flatMap((skill) => skill.policies ?? [])];
    if (reviewOnly) {
      // The proposals page needs only affected work. Do not enumerate the
      // caller's Drive, notes or ontology to find learned methods by recency.
      const methods = (await options.learning?.methodRefs?.(context)) ?? [];
      return assess(context, links, terms, methods, false);
    }
    const files = (await registry.execute("drive.file.list", {}, context)) as {
      kind: string;
      id: string;
      modifiedAt: number;
    }[];
    const refs: AssetRef[] = [];
    for (const file of files
      .filter((f) => ["doc", "flow", "skill"].includes(f.kind))
      .sort((a, b) => b.modifiedAt - a.modifiedAt)
      .slice(0, 100)) {
      refs.push({ kind: file.kind === "doc" ? "knowledge" : (file.kind as Kind), id: file.id });
    }
    for (const skill of published.slice(0, 100)) refs.push({ kind: "skill", id: skill.id });
    if (await options.memory(context)) {
      for (const note of await repository.notes(context.workspace, context.actor.id))
        refs.push({ kind: "memory", id: note.id });
    }
    return assess(context, links, terms, refs, true);
  }

  // A missing source can still be detached by an authorized reviewer. Bind
  // the handle to this catalog and edge without disclosing the source ID.
  const handle = (version: string, link: AssetLink) => digest([version, link]);

  function usage({
    activity,
    values,
    statuses,
    at,
  }: Pick<Awaited<ReturnType<typeof assess>>, "activity" | "values" | "statuses" | "at">) {
    const usageFor = (approval: boolean) => {
      const cohort = [...(activity ?? [])].filter(([id]) => !!statuses?.get(id)?.approvalRoute === approval);
      const tracked = cohort.map(([, item]) => item);
      let used = 0,
        observed = 0;
      for (const [id, history] of cohort) {
        if (history.partial) continue;
        const value = values.get(key({ kind: "flow", id }));
        const count = approval ? value?.applied : value?.opened;
        if (count === undefined) continue;
        used += count;
        observed += count + (value?.unobserved ?? 0);
      }
      // Only complete cohorts contribute to a rate, even when a partial
      // observation would have improved its numerator.
      const measurable = tracked.filter((item) => !item.partial && item.acceptedAt >= at - evidenceWindow);
      const eligible = measurable.filter((item) => item.eligible && item.active !== undefined);
      const enabled = measurable.filter((item) => item.activation === "enabled");
      const mature = enabled.filter((item) => item.sustainedReuse !== undefined);
      return {
        // Keep the earlier technical counters for existing clients. This
        // breakdown separates point-in-time inventory from usable cohorts.
        lifecycle: {
          drafts: tracked.filter((item) => item.activation === "draft").length,
          ...(!approval && { idleDrafts: tracked.filter((item) => item.idleDraft).length }),
          enabled: tracked.filter((item) => item.activation === "enabled").length,
          paused: tracked.filter((item) => item.activation === "paused").length,
          changed: tracked.filter((item) => item.activation === "changed").length,
          unknown: tracked.filter((item) => item.activation === "unknown").length,
          measurable: enabled.length,
          started: enabled.filter((item) => item.started).length,
          ...(enabled.every((item) => item.outcomeDays !== undefined) && {
            reused: enabled.filter((item) => (item.outcomeDays ?? 0) >= 2).length,
          }),
          mature: mature.length,
          sustained: mature.filter((item) => item.sustainedReuse).length,
        },
        ...(observed && { used, observed }),
        tracked: tracked.length,
        measurable: measurable.length,
        started: measurable.filter((item) => item.started).length,
        eligible: eligible.length,
        active: eligible.filter((item) => item.active).length,
      };
    };
    const flowUsage = { weekly: usageFor(false), approval: usageFor(true) };
    const comparable = [...values.values()].filter((v) => v.editRateChange !== undefined);
    const editUsage = comparable.length
      ? {
          compared: comparable.length,
          reduced: comparable.filter((v) => v.editRateChange! < 0).length,
          increased: comparable.filter((v) => v.editRateChange! > 0).length,
        }
      : undefined;
    return { flowUsage, editUsage };
  }

  async function list(context: ExecutionContext, reviewOnly = false) {
    const { assets, links, blocked, version, terms, statuses, at, actions, values, activity } = await catalog(
      context,
      reviewOnly,
    );
    const visible = new Set([...blocked, ...actions.map(([id]) => id)]);
    if (reviewOnly)
      for (const link of links) {
        if (blocked.has(key(link.target))) visible.add(key(link.source));
      }
    const entries = reviewOnly ? [...assets].filter(([id]) => visible.has(id)) : [...assets];
    const { flowUsage, editUsage } = usage({ activity, values, statuses, at });
    return {
      version,
      ...(activity && { flowUsage }),
      ...(editUsage && { editUsage }),
      items: entries.map(([id, asset]) => {
        const dependencies = links
          .filter((l) => key(l.target) === id)
          .map((l) => {
            const source = assets.get(key(l.source));
            return source
              ? {
                  source: refOf(source),
                  reviewedAt: l.reviewedAt,
                  ...(l.reviewer && { reviewer: l.reviewer }),
                  revision: l.revision,
                  changed: l.revision !== source.revision,
                  ...(l.resultConflict && { resultConflict: true }),
                  blocked: blocked.has(key(source)),
                }
              : {
                  unavailable: true,
                  ...((asset.mine || asset.canManage) && { unavailableLink: handle(version, l) }),
                };
          });
        const affected = new Set([id]);
        for (let prior = -1; prior !== affected.size;) {
          prior = affected.size;
          for (const link of links) if (affected.has(key(link.source))) affected.add(key(link.target));
        }
        const term = terms.find((t) => key(t.target) === id);
        const status = asset.kind === "flow" || asset.kind === "skill" ? statuses?.get(asset.id) : undefined;
        const method = status && { ...status, priorEdits: undefined };
        const state = term?.retired
          ? "retired"
          : term && expired(term, at)
            ? "expired"
            : blocked.has(id)
              ? "review"
              : "current";
        const { observedRevision: _private, ...shown } = asset;
        const value = values.get(id);
        const usage = asset.kind === "flow" && activity?.get(asset.id);
        return {
          ...shown,
          ...(value && { value }),
          ...(usage && { activity: usage }),
          dependencies,
          blocked: blocked.has(id),
          state,
          term,
          method,
          checkedAt: at,
          affected: entries.filter(([k]) => k !== id && affected.has(k)).map(([, item]) => refOf(item)),
        };
      }),
    };
  }

  async function review(context: ExecutionContext, input: AssetReview, change: Change, at: number) {
    const { assets, links, blocked, version, terms, values } = await catalog(context, input.reviewOnly);
    if (version !== input.version)
      throw new WorkspaceError("conflict", "Assets changed. Read the current versions before reviewing.");
    const target = assets.get(key(input.target));
    if (input.reviewOnly) {
      const advice = values.get(key(input.target))?.action;
      const consider = advice && advice !== "keep";
      if (input.remove || (!blocked.has(key(input.target)) && (!consider || !input.action))) throw inaccessible();
      const source = input.source;
      if (input.action === "retire" && advice !== "retire") throw inaccessible();
      if (consider && input.validUntil !== undefined) throw inaccessible();
      if (
        !input.action &&
        (!source || !links.some((link) => key(link.target) === key(input.target) && key(link.source) === key(source)))
      )
        throw inaccessible();
    }
    if (input.action) {
      if (
        !target?.mine ||
        target.kind === "knowledge" ||
        input.organization ||
        input.source ||
        input.remove ||
        input.unavailableLink
      )
        throw inaccessible();
      if (
        input.validUntil !== undefined &&
        (input.action !== "renew" ||
          !Number.isSafeInteger(input.validUntil) ||
          input.validUntil <= at ||
          input.validUntil > 8_640_000_000_000_000)
      )
        throw new WorkspaceError("invalid_input", "Choose a future expiration time.");
      const next = terms.filter((t) => key(t.target) !== key(target));
      if (next.length >= 500) throw new WorkspaceError("invalid_input", "Too many reviewed assets.");
      const keep = input.reviewOnly && !blocked.has(key(target));
      const validUntil = keep ? terms.find((t) => key(t.target) === key(target))?.validUntil : input.validUntil;
      next.push({
        target: refOf(target),
        reviewedAt: at,
        ...(input.action === "retire" ? { retired: true } : { validUntil }),
      });
      await change(context.workspace, context.actor.id, (current) => {
        if (digest(current.assetTerms ?? []) !== digest(terms))
          throw new WorkspaceError("conflict", "Review the current expiration first.");
        return { ...current, assetTerms: next };
      });
      return;
    }
    if (!target || target.kind === "knowledge") throw inaccessible();
    if (input.validUntil !== undefined || !!input.source === !!input.unavailableLink)
      throw new WorkspaceError("invalid_input", "Choose one asset source.");
    const source = input.source && assets.get(key(input.source));
    const missing =
      input.remove &&
      input.unavailableLink &&
      links.find(
        (l) =>
          key(l.target) === key(target) &&
          !!l.reviewer === !!input.organization &&
          !assets.has(key(l.source)) &&
          handle(version, l) === input.unavailableLink,
      );
    if (!source && !missing) throw inaccessible();
    if (input.organization) {
      if (!target.canManage || (source && source.kind !== "knowledge")) throw inaccessible();
    } else if (!target.mine) throw inaccessible();
    const own = links.filter((l) => (input.organization ? !!l.reviewer && key(l.target) === key(target) : !l.reviewer));
    const next = own.filter(
      (l) => l !== missing && (!source || key(l.target) !== key(target) || key(l.source) !== key(source)),
    );
    if (!input.remove && source) {
      if (blocked.has(key(source))) throw new WorkspaceError("precondition_failed", "Review the source first.");
      const upstream = new Set([key(source)]);
      for (let prior = -1; prior !== upstream.size;) {
        prior = upstream.size;
        for (const link of next) if (upstream.has(key(link.target))) upstream.add(key(link.source));
      }
      if (upstream.has(key(target)) || next.length >= (input.organization ? 8 : 128))
        throw new WorkspaceError("invalid_input", "Circular dependency or too many links.");
      const previous = own.find(
        (link) => link.observed && key(link.target) === key(target) && key(link.source) === key(source),
      );
      next.push({
        target: refOf(target),
        source: refOf(source),
        revision: source.revision,
        reviewedAt: at,
        ...(previous && { observed: true, purpose: previous.purpose }),
        ...(input.organization && { reviewer: context.actor.id }),
      });
    }
    if (input.organization) {
      await repository.atomically(async (store) => {
        const skill = await store.skill(context.workspace, target.id);
        if (!skill || skill.scope !== "organization" || skill.role || digest(skill) !== target.revision)
          throw new WorkspaceError("conflict", "The published skill changed. Review it again.");
        await store.putSkill({ ...skill, updatedAt: at, policies: next });
      });
      return;
    }
    await change(context.workspace, context.actor.id, (current) => {
      if (digest(current.assetLinks ?? []) !== digest(own))
        throw new WorkspaceError("conflict", "Your dependencies changed.");
      return { ...current, assetLinks: next };
    });
  }

  // Authorize every document as the owner and save the entire set in one
  // versioned work update. A partial set cannot support a comparison.
  async function methodSource(context: ExecutionContext, ids: readonly string[], change: Change) {
    const { workspace, actor } = context;
    if (actor.kind !== "person" || context.delegation || context.role === "guest") return;
    if (!ids.length || ids.length > 8 || ids.some((id) => id.startsWith("ontology:"))) return;
    const sources: AssetRef[] = [...new Set(ids)].sort().map((id) => ({ kind: "knowledge", id }));
    const docs = await resolve(context, sources, false);
    if (docs.size !== sources.length) return;
    const previews = sources.map((source) => {
      const { id, name, observedRevision } = docs.get(key(source))!;
      return { id, name, revision: String(observedRevision) };
    });
    const revisions = sources.flatMap((source) => [source.id, docs.get(key(source))!.revision]);
    return {
      stamp: digest([workspace, actor.id, ...revisions]),
      previews,
      async pin(target: { kind: "skill" | "flow"; id: string }, purpose?: DocumentPurpose) {
        if (actor.agent || !(await resolve(context, [target], false)).get(key(target))?.mine) throw inaccessible();
        const reviewedAt = now();
        const links = sources.map((source) => ({
          target,
          source,
          revision: docs.get(key(source))!.revision,
          observed: true,
          ...(purpose && { purpose }),
          reviewedAt,
        }));
        await change(workspace, actor.id, (current) => {
          const prior = current.assetLinks ?? [];
          if (prior.some((link) => key(link.target) === key(target)))
            throw new WorkspaceError("conflict", "This method already has sources.");
          if (prior.length + links.length > 128) throw new WorkspaceError("invalid_input", "Too many links.");
          return { ...current, assetLinks: [...prior, ...links] };
        });
        // The file already exists. Persist the reviewed dependencies
        // before a failed recheck can leave a detached, runnable draft.
        const checked = await resolve(context, sources, false);
        if (sources.some((source) => checked.get(key(source))?.revision !== docs.get(key(source))!.revision))
          throw new WorkspaceError("conflict", "The evidence changed while the method was saved.");
      },
    };
  }

  async function revalidate(
    context: ExecutionContext,
    work: StoredWork,
    change: Change,
    acting: ExecutionContext,
    repair: (id: string, revision: number, checks: string[]) => Promise<boolean>,
  ) {
    const shared = await sharedPolicies(context.workspace);
    const personal = work.assetLinks ?? [];
    const terms = work.assetTerms ?? [];
    const methods = (await options.learning?.methodRefs?.(context)) ?? [];
    const assessment = await assess(context, [...personal, ...shared], terms, methods, false, undefined, acting);
    const { blocked, assets, activity, at } = assessment;
    // Update once, never loop over new revisions or relax a source hold.
    // A denied or conflicting edit leaves the normal review path intact.
    const actions: typeof assessment.actions = [];
    let budget = 3;
    for (const entry of assessment.actions) {
      const [key, value] = entry;
      const asset = assets.get(key);
      const original = asset && assessment.statuses?.get(asset.id)?.learnedSkill;
      if (
        asset?.kind === "skill" &&
        asset.mine &&
        original &&
        asset.revision === String(original.revision) &&
        !blocked.has(key) &&
        value.action === "update" &&
        (value.correctionDays ?? 0) >= 2 &&
        !value.failed &&
        !value.negativeFeedback &&
        !assessment.links.some((link) => link.target.id === asset.id) &&
        budget > 0
      ) {
        budget--;
        if (await repair(asset.id, original.revision, original.checks).catch(() => false)) continue;
      }
      actions.push(entry);
    }
    // Reuse the owner's authorized daily assessment. Never replay another
    // person's capabilities under an administrator or retain a run id here.
    let assetUsage: StoredWork["assetUsage"];
    if (activity && context.role && options.departmentChain) {
      const { flowUsage, editUsage } = usage(assessment);
      const counters = (group: typeof flowUsage.weekly) => {
        if (!group.tracked) return;
        const { lifecycle, used, observed } = group;
        return { ...lifecycle, used, observed };
      };
      if (flowUsage.weekly.tracked || flowUsage.approval.tracked || editUsage) {
        const chain = await options.departmentChain(context.workspace, { user: context.actor.id });
        assetUsage = {
          at,
          role: context.role,
          department: chain.at(-1) ?? null,
          totals: { weekly: counters(flowUsage.weekly), approval: counters(flowUsage.approval), edits: editUsage },
        };
      }
    }
    // The proposal owner can compare business purpose. No title, run
    // history, other person's identifiers or decision text crosses here.
    const idleSchedules = [...(activity ?? [])]
      .flatMap(([id, item]) => {
        const status = assessment.statuses?.get(id);
        return status &&
          !status.issue &&
          !status.approvalRoute &&
          item.idleDraft &&
          item.acceptedAt >= at - evidenceWindow
          ? [id]
          : [];
      })
      .slice(0, 200);
    if (!blocked.size && !actions.length && !work.assetValidation && !assetUsage && !work.assetUsage)
      return { idleSchedules };
    // Repeat only on a changed reason, not on every successful execution.
    const affected = [...personal, ...shared].filter((link) => blocked.has(key(link.target)));
    const status = digest([
      [...blocked].sort(),
      affected.map((link) => [link, assets.get(key(link.source))?.revision]),
      actions.map(([id, value]) => [id, assets.get(id)?.revision, value.action]),
    ]);
    const count = blocked.size + actions.length;
    const reasons = [
      ...[...blocked].map((id) => digest(["blocked", id])),
      ...affected.map((link) => digest([link, assets.get(key(link.source))?.revision])),
      ...actions.map(([id, value]) => digest([id, assets.get(id)?.revision, value.action])),
    ];
    if (status === work.assetValidation?.status && !assetUsage && !work.assetUsage)
      return { alert: count > 0 ? status : undefined, reasons, idleSchedules };
    let alert = false;
    await change(context.workspace, context.actor.id, (current) => {
      alert = false;
      if (
        (current.assetUsage?.at ?? 0) > at ||
        digest(current.assetLinks) !== digest(work.assetLinks) ||
        digest(current.assetTerms) !== digest(work.assetTerms)
      )
        return;
      alert = count > 0;
      return { ...current, assetUsage, assetValidation: { status, count } };
    });
    return { alert: alert ? status : undefined, reasons: alert ? reasons : [], idleSchedules };
  }

  // Reuse the review path. It resolves current revisions and permissions,
  // including source holds, without enumerating the owner's Drive.
  async function methodResults(context: ExecutionContext, ids: readonly string[], since: number) {
    const result = new Map<string, { verifiedDays: number; adverseDays: number }>();
    if (
      !ids.length ||
      context.actor.kind !== "person" ||
      context.actor.agent ||
      context.delegation ||
      context.role === "guest"
    )
      return result;
    const requested = new Set(ids);
    const methods = ((await options.learning?.methodRefs?.(context)) ?? []).filter((m) => requested.has(m.id));
    if (!methods.length) return result;
    const work = await repository.work(context.workspace, context.actor.id);
    const all = [...(work?.assetLinks ?? []), ...(await sharedPolicies(context.workspace))];
    const { links, terms } = dependenciesOf(methods, all, work?.assetTerms ?? []);
    const { assets, blocked, values } = await assess(context, links, terms, methods, false, since);
    for (const [id, asset] of assets) {
      if (
        !requested.has(asset.id) ||
        !asset.mine ||
        blocked.has(id) ||
        (asset.kind !== "skill" && asset.kind !== "flow")
      )
        continue;
      const value = values.get(id);
      if (value?.verifiedDays === undefined || value.adverseDays === undefined) continue;
      result.set(asset.id, { verifiedDays: value.verifiedDays, adverseDays: value.adverseDays });
    }
    return result;
  }

  async function contributionHolds(workspace: string, owner: string) {
    const work = await repository.work(workspace, owner);
    const at = now();
    // A shared copy cannot enforce the original owner's private dependency
    // graph. Never silently strip those conditions during promotion.
    const held = new Set((work?.assetLinks ?? []).map((link) => link.target.id));
    for (const term of work?.assetTerms ?? []) if (expired(term, at)) held.add(term.target.id);
    return held;
  }

  async function repairedRevision(context: ExecutionContext, id: string, original: number, current: number) {
    if (current <= original || context.delegation || context.actor.kind !== "person") return false;
    const work = await repository.work(context.workspace, context.actor.id);
    const receipt = work?.learning?.repairs?.find((repair) => repair.id === id);
    return receipt?.original === original && receipt.revision === current;
  }

  return {
    list,
    review,
    blocked,
    reconsider,
    revalidate,
    contributionHolds,
    repairedRevision,
    methodSource,
    methodResults,
    suggestedSkillIds: options.learning?.suggestedSkillIds,
  };
}

export type Assets = ReturnType<typeof createAssets>;
