import { createHash, randomUUID } from "node:crypto";
import type { ApprovalHubItem, ApprovalRequestDetail, ApprovalRoutePreview } from "@open-workspace/core/approvals";
import type { ExecutionContext } from "@open-workspace/core/context";
import type { LearningProposalRecord } from "@open-workspace/core/process-ops";
import type { CapabilityRegistry } from "@open-workspace/server-core/capabilities";

interface Stage {
  mode: string;
  target: string;
  unanimous?: number;
}
interface Band {
  upper: number;
  stages: Stage[];
  when?: Record<string, string>;
}
export interface Route {
  templateId: string;
  version: number;
  field: string;
  bands: Band[];
}
const preview = "approvals.request.preview";
const submit = "approvals.request.create";
const day = 86_400_000;

// Each combination of closed choices has its own numeric boundaries.
// Never borrow the previous combination's upper bound.
function lowerBound(route: Route, index: number) {
  const previous = route.bands[index - 1];
  if (!previous || previous.upper === Number.MAX_SAFE_INTEGER) return 0;
  return previous.upper + 1;
}

export function approvalBand(route: Route, values: Record<string, unknown>) {
  const value = values[route.field];
  if (typeof value !== "number" || !Number.isSafeInteger(value) || value < 0) return;
  return route.bands.find(
    (band, i) =>
      value >= lowerBound(route, i) &&
      value <= band.upper &&
      Object.entries(band.when ?? {}).every(([key, v]) => Object.hasOwn(values, key) && values[key] === v),
  );
}

// Only the requester can resolve names. Never put this read-time projection into
// the stored pattern, flow definition, audit event or notification history.
export async function rehearseRoute(registry: CapabilityRegistry, context: ExecutionContext, route: Route) {
  const cases = [];
  const definition = registry.definitions().find((d) => d.id === preview);
  if (!definition || definition.effect !== "none" || definition.kind !== "query") return;
  if (context.actor.agent && (await registry.agentDecision(context, definition)).decision !== "allowed") return;
  for (const [index, band] of route.bands.entries()) {
    const lower = lowerBound(route, index);
    const amount = band.upper < Number.MAX_SAFE_INTEGER ? band.upper : lower;
    const formValues = { [route.field]: amount, ...band.when };
    if (approvalBand(route, formValues) !== band) return;
    const input = { templateId: route.templateId, formValues };
    if ((await registry.check(preview, input, context)).refusal) return;
    const result = (await registry.execute(preview, input, context)) as ApprovalRoutePreview;
    if (!matchesBand(result, route.version, band)) return;
    // Check both edges of a middle band without doubling the visible
    // preview. A shifted threshold can keep the same route at its top.
    if (lower > 0 && lower < amount) {
      const start = { templateId: route.templateId, formValues: { [route.field]: lower, ...band.when } };
      if ((await registry.check(preview, start, context)).refusal) return;
      const first = (await registry.execute(preview, start, context)) as ApprovalRoutePreview;
      if (!matchesBand(first, route.version, band)) return;
    }
    if (!context.actor.agent)
      cases.push({
        formValues,
        steps: result.steps.map((step) => ({
          mode: step.mode,
          reviewers: step.approvers.map(({ userId, name }) => ({ userId, name })),
        })),
        copies: result.copyTo.map(({ userId, name }) => ({ userId, name })),
        warnings: result.warnings,
      });
  }
  return {
    templateVersion: route.version,
    trigger: "manual",
    previewWrites: 0,
    policyCheck: {
      beforeEverySubmission: true,
      expectedTemplateVersion: route.version,
      requireHumanReview: true,
      onRouteMismatch: "stopForReview",
    },
    writesPerRun: [{ capability: submit, count: 1 }],
    automaticDecisions: false,
    cases,
  };
}

function matchesBand(live: ApprovalRoutePreview, version: number, band: Band) {
  return (
    live.templateVersion === version &&
    !live.blockingErrors.length &&
    live.steps.length === band.stages.length &&
    live.steps.every((step, index) => {
      const expected = band.stages[index];
      return (
        !step.skippedReason &&
        !step.autoPassCandidate &&
        step.approvers.length > 0 &&
        new Set(step.approvers.map((p) => p.userId)).size === step.approvers.length &&
        step.mode === expected.mode &&
        step.target.kind === expected.target &&
        (step.mode !== "all" || step.approvers.length === expected.unanimous)
      );
    })
  );
}

/** Explain only observed conditions and approval gates. Identities are resolved anew at submission. */
function reviewConditions(route: Route) {
  return route.bands.map(({ when, upper }, i) => {
    const conditions = Object.entries(when ?? {}).map(([key, value]) => key + " = " + value);
    const lower = route.bands[i - 1]?.upper;
    if (lower !== undefined && lower !== Number.MAX_SAFE_INTEGER) conditions.push(route.field + " > " + lower);
    if (upper !== Number.MAX_SAFE_INTEGER) conditions.push(route.field + " ≤ " + upper);
    return conditions.join(" ∧ ");
  });
}

export function reviewPaths(route: Route) {
  const conditions = reviewConditions(route);
  return route.bands.map(({ stages }, i) => {
    const review = stages.map((s) => s.target + (s.unanimous ? " (" + s.unanimous + "/" + s.unanimous + ")" : ""));
    return [conditions[i], ...review].join(" → ");
  });
}

// Learn from what people decided. An approver name, a form, and a decision
// from a previous request must never become inputs to a subsequent decision.
export function observedRoute(records: ApprovalRequestDetail[], person: string, localDate: (at: number) => string) {
  const first = records[0];
  const field = first?.formSchema?.amountFieldId;
  if (!first?.templateId || !first.templateVersion || !field || !/^[a-zA-Z][a-zA-Z0-9_]{0,63}$/.test(field)) return;
  if (new Set(records.map((r) => r.id)).size !== records.length) return;
  // Enumerate closed choices, never free text. All cells need independent evidence.
  const selectors = first.formSchema!.fields.filter((f) => f.type === "single_select" || f.type === "dropdown");
  let cases: Record<string, string>[] = [{}];
  for (const selector of selectors) {
    const choices = selector.options ?? [];
    if (
      !selector.required ||
      selector.allowOther ||
      !/^[a-zA-Z][a-zA-Z0-9_]{0,63}$/.test(selector.id) ||
      selector.id === field ||
      Object.hasOwn(cases[0], selector.id) ||
      choices.length < 2 ||
      cases.length * choices.length > 8 ||
      new Set(choices).size !== choices.length ||
      !choices.every((value): value is string => typeof value === "string" && /^[\p{L}\p{N}_ -]{1,48}$/u.test(value))
    )
      return;
    cases = cases.flatMap((when) => choices.map((value) => ({ ...when, [selector.id]: value })));
  }
  const samples: { branch: number; value: number; stages: Stage[]; date: string; approved: boolean }[] = [];
  for (const r of records) {
    const value = r.formValues[field];
    const branch = cases.findIndex((when) => Object.entries(when).every(([key, v]) => r.formValues[key] === v));
    if (branch < 0 || JSON.stringify(r.formSchema?.fields) !== JSON.stringify(first.formSchema?.fields)) return;
    if (
      r.requesterId !== person ||
      r.templateId !== first.templateId ||
      r.templateVersion !== first.templateVersion ||
      r.formSchema?.amountFieldId !== field ||
      r.formSchema.currencyFieldId ||
      r.requesterDepartmentId !== first.requesterDepartmentId ||
      r.resubmissionCount ||
      !r.completedAt ||
      !["approved", "declined"].includes(r.status) ||
      typeof value !== "number" ||
      !Number.isSafeInteger(value) ||
      value < 0 ||
      !r.steps.length ||
      r.steps.length > 6
    )
      return;
    const stages: Stage[] = [];
    for (const [index, step] of r.steps.entries()) {
      const expected = index === r.steps.length - 1 ? r.status : "approved";
      if (step.status !== expected || step.escalatedAt || !step.decisions.some((d) => d.decision === expected)) return;
      if (
        step.decisions.some(
          (d) =>
            d.decidedByAgent ||
            d.onBehalfOfUserId ||
            d.userId === person ||
            d.decision === "returned" ||
            !step.assignedUsers.some((u) => u.userId === d.userId && !u.onBehalfOfUserId),
        )
      )
        return;
      const assigned = new Set(step.assignedUsers.map((u) => u.userId));
      const voters = new Set(step.decisions.map((d) => d.userId));
      if (
        voters.size !== step.decisions.length ||
        assigned.size !== step.assignedUsers.length ||
        step.assignedUsers.some((u) => u.onBehalfOfUserId || u.userId === person) ||
        (expected === "approved" && step.decisions.some((d) => d.decision !== "approved")) ||
        (step.mode === "all" && expected === "approved" && voters.size !== assigned.size)
      )
        return;
      stages.push({
        mode: step.mode,
        target: step.targetSpec.kind,
        ...(step.mode === "all" && { unanimous: assigned.size }),
      });
    }
    samples.push({ branch, value, stages, date: localDate(r.createdAt), approved: r.status === "approved" });
  }
  samples.sort((a, b) => a.value - b.value);
  const bands: Band[] = [];
  for (const [index, when] of cases.entries()) {
    const groups: (typeof samples)[] = [];
    for (const sample of samples.filter((s) => s.branch === index)) {
      const prior = groups.at(-1);
      if (prior && JSON.stringify(prior[0].stages) === JSON.stringify(sample.stages)) prior.push(sample);
      else {
        // Never extrapolate a missing threshold or replace an earlier human gate.
        if (
          prior &&
          (prior.at(-1)!.value + 1 !== sample.value ||
            prior[0].stages.length >= sample.stages.length ||
            JSON.stringify(prior[0].stages) !== JSON.stringify(sample.stages.slice(0, prior[0].stages.length)))
        )
          return;
        groups.push([sample]);
      }
    }
    if (
      groups.length < 2 ||
      groups.some((group) => new Set(group.map((s) => s.date)).size < 2 || !group.some((s) => s.approved))
    )
      return;
    // The largest observed amount is private, not a routing boundary.
    for (const [i, group] of groups.entries()) {
      bands.push({
        upper: i === groups.length - 1 ? Number.MAX_SAFE_INTEGER : group.at(-1)!.value,
        stages: group[0].stages,
        ...(selectors.length && { when }),
      });
    }
  }
  return { templateId: first.templateId, version: first.templateVersion, field, bands };
}

export async function approvalSuggestions(
  registry: CapabilityRegistry,
  context: ExecutionContext,
  at: number,
  since: number,
  localDate: (at: number) => string,
  only?: string,
  department?: string,
): Promise<LearningProposalRecord[]> {
  const defs = registry.definitions();
  if (![preview, submit].every((id) => defs.some((d) => d.id === id && d.channels.includes("automation")))) return [];
  const read = async <T>(id: string, input: Record<string, unknown>) => {
    const def = defs.find((d) => d.id === id);
    if (!def || def.kind !== "query" || def.effect !== "none") return;
    if (context.actor.agent && (await registry.agentDecision(context, def)).decision !== "allowed") return;
    if ((await registry.check(id, input, context)).refusal) return;
    return (await registry.execute(id, input, context)) as T;
  };
  const from = Math.max(since, at - 30 * day);
  const page = await read<{ items: ApprovalHubItem[]; hasMore?: boolean }>("approvals.request.list", {
    view: "sent",
    completedFrom: from,
    limit: 32,
    ...(only && { templateId: only }),
  });
  if (!page || page.hasMore) return [];
  const groups = new Map<string, string[]>();
  for (const item of page.items) {
    if (!item.templateId || item.requester.id !== context.actor.id || !["approved", "declined"].includes(item.status))
      continue;
    const ids = groups.get(item.templateId) ?? [];
    ids.push(item.id);
    groups.set(item.templateId, ids);
  }
  const proposals: LearningProposalRecord[] = [];
  for (const [templateId, ids] of groups) {
    if (ids.length < 4) continue;
    const rows: ApprovalRequestDetail[] = [];
    for (const id of ids) {
      const record = await read<ApprovalRequestDetail>("approvals.request.get", { id });
      if (!record || record.id !== id || record.templateId !== templateId || record.workspaceId !== context.workspace)
        return [];
      if (record.createdAt >= from && record.completedAt && record.completedAt <= at) rows.push(record);
    }
    const version = Math.max(...rows.map((r) => r.templateVersion ?? 0));
    const current = rows.filter((r) => r.templateVersion === version);
    if (current.some((r) => (r.requesterDepartmentId ?? undefined) !== department)) continue;
    const route = observedRoute(current, context.actor.id, localDate);
    if (!route) continue;
    // Validate observed paths against today's resolver, including department overrides.
    let matches = true;
    for (const row of current) {
      const value = row.formValues[route.field] as number;
      const expected = approvalBand(route, row.formValues);
      if (!expected) {
        matches = false;
        break;
      }
      const live = await read<ApprovalRoutePreview>(preview, {
        templateId,
        formValues: { [route.field]: value, ...expected.when },
      });
      if (!live || !matchesBand(live, version, expected)) {
        matches = false;
        break;
      }
    }
    if (!matches) continue;
    const patternKey = "approval:" + createHash("sha256").update(JSON.stringify(route)).digest("hex");
    const description =
      "Review " + route.bands.length + " observed paths. Every submission uses the current approval rules.";
    proposals.push({
      id: randomUUID(),
      workspace: context.workspace,
      kind: "flow",
      targetScope: "personal",
      targetUserId: context.actor.id,
      patternKey,
      title: "Review approval routing for " + (current[0].templateName ?? route.field).slice(0, 80),
      description,
      draftPayload: {
        app: "approvals",
        observedDepartment: department ?? null,
        capabilityIds: [preview, submit],
        approvalRoute: route,
        description,
        templateName: current[0].templateName,
        conditions: reviewConditions(route),
        paths: reviewPaths(route),
        evidence: current.map((r) => r.id),
        refusals: current.filter((r) => r.status === "declined").length,
      },
      evidenceCount: current.length,
      status: "proposed",
      createdAt: at,
    });
  }
  return proposals;
}

// Step values expire. Count only an unambiguous path through the learned
// definition. A finished flow can have stopped without filing a request.
export function approvalOutcome(steps: { name: string; state: string }[], route: Route) {
  const done = steps.filter((step) => step.state === "done").map((step) => step.name);
  if (done.length !== 3 || done[0] !== "route" || done[1] !== "choose") return "unverified";
  if (done[2] === "review") return "review";
  return route.bands.some((_, i) => done[2] === "submit_" + i) ? "submitted" : "unverified";
}

// A classifier may choose a submission path, never a disposition. The
// Approval Center owns the real assignment, human waits and final outcome.
export function approvalDefinition(route: Route, document: Record<string, unknown>) {
  const amount = "$workflow.input.values." + route.field;
  const args = { templateId: route.templateId, formValues: "${ $workflow.input.values }" };
  const selectors = Object.keys(route.bands[0].when ?? {});
  const properties = Object.fromEntries(
    selectors.map((key) => [key, { type: "string", enum: [...new Set(route.bands.map((b) => b.when![key]))] }]),
  );
  const cases = route.bands.map(({ upper, stages, when }, i) => {
    const conditions = [
      "$context.route.templateVersion == " + route.version,
      "($context.route.blockingErrors | length) == 0",
      amount + " >= " + lowerBound(route, i),
      amount + " <= " + upper,
      ...Object.entries(when ?? {}).map(
        ([key, value]) => "$workflow.input.values." + key + " == " + JSON.stringify(value),
      ),
      "($context.route.steps | length) == " + stages.length,
      ...stages.flatMap((s, j) => [
        "$context.route.steps[" + j + "].mode == " + JSON.stringify(s.mode),
        "$context.route.steps[" + j + "].target.kind == " + JSON.stringify(s.target),
        "$context.route.steps[" + j + "].autoPassCandidate != true",
        "($context.route.steps[" + j + "].approvers | length) > 0",
        ...(s.unanimous ? ["($context.route.steps[" + j + "].approvers | length) == " + s.unanimous] : []),
      ]),
    ];
    // oxlint-disable-next-line unicorn/no-thenable -- The workflow format requires then as the branch destination.
    return { ["route_" + i]: { when: "${ " + conditions.join(" and ") + " }", then: "submit_" + i } };
  });
  return {
    document,
    input: {
      schema: {
        format: "json",
        document: {
          type: "object",
          required: ["values"],
          properties: {
            values: {
              type: "object",
              required: [route.field, ...selectors],
              properties: { ...properties, [route.field]: { type: "integer", minimum: 0 } },
            },
          },
        },
      },
    },
    do: [
      { route: { call: preview + ":1@default", with: args, export: { as: "${ $context + { route: . } }" } } },
      // oxlint-disable-next-line unicorn/no-thenable -- The workflow format requires then as the branch destination.
      { choose: { switch: [...cases, { changed: { then: "review" } }] } },
      // oxlint-disable-next-line unicorn/no-thenable -- The workflow format requires then as the branch destination.
      { review: { set: { needsReview: true }, then: "exit" } },
      ...route.bands.map((_, i) => ({
        ["submit_" + i]: {
          call: submit + ":1@default",
          with: { ...args, expectedTemplateVersion: route.version, requireHumanReview: true },
          // oxlint-disable-next-line unicorn/no-thenable -- The workflow format requires then as the branch destination.
          then: "exit",
        },
      })),
    ],
  };
}
