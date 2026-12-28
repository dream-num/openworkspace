import {
  approvalAmountRule,
  approvalFormFieldsOf,
  convertCurrencyAmount,
  limitCurrency,
  normalizeFieldOptions,
  normalizeSpecialCases,
  startCurrency,
} from "@open-workspace/core/approvals";
import type {
  ApprovalChainNode,
  ApprovalDesign,
  ApprovalDesignReview,
  ApprovalLimitProposal,
  ApprovalStepSpec,
} from "@open-workspace/core/approvals";
import type { ExecutionContext } from "@open-workspace/core/context";
import { defaultCurrencyOf } from "@open-workspace/core/localization";
import { resolveEffectiveTemplateConfig } from "./chain.ts";
import type { EffectiveTemplateRules } from "./chain.ts";
import type english from "./messages.ts";
import type { ApprovalsServiceOptions } from "./service.ts";

export function amountSteps(nodes: ApprovalChainNode[]): ApprovalStepSpec[] {
  return nodes.flatMap((node) =>
    node.kind === "branch"
      ? [...node.branches.flatMap((branch) => amountSteps(branch.steps)), ...amountSteps(node.defaultSteps ?? [])]
      : approvalAmountRule(node.target)
        ? [node]
        : [],
  );
}

export function managerChain(
  user: string,
  levels: number | undefined,
  managerOf: (id: string) => string | null | undefined,
) {
  const managers = new Set<string>();
  let next = managerOf(user);
  while (next && next !== user && !managers.has(next) && managers.size < Math.max(1, Math.min(levels ?? 10, 15))) {
    managers.add(next);
    next = managerOf(next);
  }
  return managers;
}

// Check every branch against the applicable directory. Only a simulation can tell which branch a form will take.
export async function checkLimitCoverage(
  context: ExecutionContext,
  options: ApprovalsServiceOptions,
  design: ApprovalDesign,
  id: string,
  scope: string | null | undefined,
  proposals: ApprovalLimitProposal[],
  issues: ApprovalDesignReview["issues"],
  resolve: (rules: EffectiveTemplateRules, proposals: ApprovalLimitProposal[]) => Promise<EffectiveTemplateRules>,
  t: (key: keyof typeof english, params?: Record<string, string | number>) => string,
) {
  const checks: NonNullable<ApprovalDesignReview["limitChecks"]> = [];
  const overrides = design.departmentOverrides ?? [];
  const routes = [design.chainSpec, ...overrides.flatMap((item) => item.chainSpec ?? [])];
  if (!routes.some((route) => amountSteps(route.nodes).length)) return checks;

  const { workspace } = context;
  const roles = options.orgRoles?.();
  const members = options.memberships;
  const profiles = await members?.memberProfiles?.(workspace);
  const activeRoles = profiles?.size ? await members?.roles?.(workspace, [...profiles.keys()]) : undefined;
  const departments = (await members?.listDepartments?.(workspace)) ?? [];
  const parents = new Map(departments.map((d) => [d.id, d.parentId]));
  const lookup = await roles?.holderLookup?.(workspace);
  const audience = design.submitterAudience;
  const ids = new Set(audience?.ids);
  const selected = new Set<string>();
  if (audience?.kind === "groups") {
    for (const group of ids)
      for (const user of (await members?.groupMemberUsers?.(workspace, group)) ?? []) selected.add(user);
  } else if (audience?.kind === "roles") {
    for (const assignment of (await roles?.listHoldersForReview?.(workspace)) ?? []) {
      if (ids.has(assignment.roleId)) selected.add(assignment.userId);
    }
  }

  const template = {
    ...design,
    id,
    activeVersion: 0,
    templateAdminIds: [],
    specialCases: normalizeSpecialCases(design.specialCases),
    departmentOverrides: overrides,
  };
  const byRoute = new Map<ApprovalChainNode[], Map<string | null, string[]>>();
  const paths = new Map<string | null, string[]>();
  for (const profile of profiles?.values() ?? []) {
    if (activeRoles && (!activeRoles.has(profile.userId) || activeRoles.get(profile.userId) === "guest")) continue;
    const dept = profile.primaryDepartmentId ?? null;
    const path = paths.get(dept) ?? [];
    if (!paths.has(dept)) {
      for (let next = dept; next && !path.includes(next); next = parents.get(next) ?? null) path.unshift(next);
      paths.set(dept, path);
    }
    if (scope && !path.includes(scope)) continue;
    if (audience?.kind === "users" && !ids.has(profile.userId)) continue;
    if ((audience?.kind === "groups" || audience?.kind === "roles") && !selected.has(profile.userId)) continue;
    if (
      audience?.kind === "departments" &&
      !(audience.includeDescendants === false ? dept && ids.has(dept) : path.some((d) => ids.has(d)))
    )
      continue;
    const route = resolveEffectiveTemplateConfig(template, undefined, path).chainSpec.nodes;
    const groups = byRoute.get(route) ?? new Map<string | null, string[]>();
    const users = groups.get(dept) ?? [];
    users.push(profile.userId);
    groups.set(dept, users);
    byRoute.set(route, groups);
  }

  for (const chainSpec of routes) {
    const steps = amountSteps(chainSpec.nodes);
    if (!steps.length) continue;
    const rules = await resolve(resolveEffectiveTemplateConfig({ ...template, chainSpec }, undefined, []), proposals);
    const limits = rules.limits ?? [];
    const schema = rules.formSchema;
    const currency = limitCurrency(
      schema,
      startCurrency(schema, defaultCurrencyOf(context.localization), {
        chainSpec,
        currencies: limits.map((l) => l.approvalLimit.currency),
      }),
    );
    const choices =
      normalizeFieldOptions(approvalFormFieldsOf(schema).find((f) => f.id === schema.currencyFieldId)?.options) ?? [];
    const groups = byRoute.get(chainSpec.nodes);
    const holders = new Map<string, Map<string | null, string[]>>();
    const limited = new Set(limits.map((limit) => limit.roleId));
    for (const role of rules.directory ?? []) {
      if (!limited.has(role.id)) continue;
      const active = new Map<string | null, string[]>();
      for (const dept of groups?.keys() ?? []) {
        const result = lookup ? lookup.resolve(role, dept) : await roles?.resolveHolders(workspace, role.id, dept);
        active.set(dept, result?.holders.map((holder) => holder.userId) ?? []);
      }
      holders.set(role.id, active);
    }
    for (const step of steps) {
      const stop = approvalAmountRule(step.target)!;
      const managers = step.target.kind === "manager_chain" && stop.source === "manager_chain";
      const eligible = limits.filter((l) => managers || !stop.roleIds?.length || stop.roleIds.includes(l.roleId));
      const unit = stop.currency ?? currency;
      const rates = stop.exchangeRates;
      const invalid = new Set<string>();
      const comparable = eligible.flatMap(({ roleId, approvalLimit }) => {
        const amount = convertCurrencyAmount(approvalLimit.amount, approvalLimit.currency, unit, rates);
        if (amount !== undefined && Number.isFinite(amount)) return [{ roleId, amount }];
        invalid.add(approvalLimit.currency);
        return [];
      });
      for (const choice of choices)
        if (convertCurrencyAmount(1, choice.label, unit, rates) === undefined) invalid.add(choice.label);
      const usable = convertCurrencyAmount(1, currency, unit, rates) !== undefined;
      if (!usable) invalid.add(currency);
      const blocking = !!stop.requireCoverage && (!!groups?.size || !eligible.length);
      function report(code: string, message: string, error = false) {
        issues.push({ code, nodeId: step.id, severity: error ? "error" : "warning", message });
      }
      for (const from of invalid)
        report(
          "exchange",
          t("approvals.route.exchange", { step: step.label, from, to: unit }),
          blocking && (!usable || !comparable.length),
        );
      let maximum = -1;
      let partial = false;
      // Department overrides may cover the entire audience. An unused route has no requester to resolve holders for.
      let fallbackAvailable =
        !groups?.size && usable && comparable.some((entry) => entry.roleId === stop.fallbackRoleId);
      for (const [dept, users] of groups ?? []) {
        for (const user of users) {
          const chain = managers
            ? managerChain(user, stop.maxLevels, lookup?.managerOf ?? ((id) => profiles?.get(id)?.managerId))
            : undefined;
          let covered = false;
          for (const { roleId, amount } of comparable) {
            const active = holders.get(roleId)?.get(dept) ?? [];
            if (
              !active.some(
                (person) => person !== user && (!chain || roleId === stop.fallbackRoleId || chain.has(person)),
              )
            )
              continue;
            if (roleId === stop.fallbackRoleId) fallbackAvailable = true;
            maximum = Math.max(maximum, amount);
            covered = true;
          }
          if (!covered) partial = true;
        }
      }
      if (stop.fallbackRoleId && !fallbackAvailable) {
        const role = rules.directory?.find((r) => r.id === stop.fallbackRoleId);
        report("fallback", t("approvals.design.fallback", { role: role?.name ?? step.label }), true);
      }
      if (maximum < 0 && (groups?.size || !eligible.length) && (!invalid.size || comparable.length)) {
        report("coverage", t("approvals.design.coverage"), blocking);
      } else if (partial && maximum >= 0 && stop.requireCoverage) {
        report("partial", t("approvals.design.partial"));
      }
      if (maximum >= 0 && usable && stop.requireCoverage)
        checks.push({ nodeId: step.id, label: step.label, maximum: { amount: maximum, currency: unit } });
    }
  }
  return checks;
}
