import { adminPrivilegeIds } from "@open-workspace/core/admin-privileges";
import { APPROVAL_TEMPLATE_RESOURCE, approvalAmountRule } from "@open-workspace/core/approvals";
import type {
  ApprovalChainNode,
  ApprovalDesignReview,
  ApprovalLimitCatalog,
  ApprovalLimitChange,
  ApprovalLimitProposal,
} from "@open-workspace/core/approvals";
import type { ExecutionContext } from "@open-workspace/core/context";
import { WorkspaceError } from "@open-workspace/core/errors";
import { ORGANIZATION_ROLE_RESOURCE } from "@open-workspace/core/org-roles";
import { grantedAdminPrivilege, isUnrestrictedOrgAdmin } from "@open-workspace/server-core/admin-roles";
import { noteAudit } from "@open-workspace/server-core/audit";
import { privilegeRefusal } from "@open-workspace/server-core/refusals";
import type { EffectiveTemplateRules } from "./chain.ts";
import { amountSteps, managerChain } from "./limit-review.ts";
import type { ApprovalsRepository, StoredApprovalTemplate, StoredApprovalTemplateVersion } from "./repository.ts";
import type { ApprovalsServiceOptions } from "./service.ts";

// An unrestricted walk may use any role. An empty set means that no step uses amount-based escalation.
function collectRoles(nodes: ApprovalChainNode[], roles: Set<string>): boolean {
  for (const node of nodes) {
    if (node.kind === "branch") {
      if (
        node.branches.some((branch) => collectRoles(branch.steps, roles)) ||
        collectRoles(node.defaultSteps ?? [], roles)
      )
        return true;
      continue;
    }
    const { target } = node;
    const stop = approvalAmountRule(target);
    if (!stop) continue;
    if ((target.kind === "manager_chain" && stop.source === "manager_chain") || !stop.roleIds?.length) return true;
    for (const id of stop.roleIds) roles.add(id);
  }
  return false;
}

function applicableRoles(
  template: Pick<StoredApprovalTemplateVersion, "formSchema" | "chainSpec"> &
    Partial<Pick<StoredApprovalTemplateVersion, "departmentOverrides">>,
) {
  if (!template.formSchema.amountFieldId) return [];
  const roles = new Set<string>();
  if (collectRoles(template.chainSpec.nodes, roles)) return undefined;
  for (const override of template.departmentOverrides ?? []) {
    if (override.chainSpec && collectRoles(override.chainSpec.nodes, roles)) return undefined;
  }
  return [...roles];
}

export function approvalLimitService(
  options: ApprovalsServiceOptions,
  visible: (
    context: ExecutionContext,
    template: StoredApprovalTemplate,
    version: Pick<StoredApprovalTemplateVersion, "submitterAudience">,
  ) => Promise<boolean>,
) {
  const { repository, approvalLimits } = options;
  async function requireManager(context: ExecutionContext) {
    const grant = grantedAdminPrivilege(context);
    if (
      !isUnrestrictedOrgAdmin(context) &&
      !(grant?.mode === "organization" && grant.privilegeId === adminPrivilegeIds.organizationRolesManage)
    ) {
      throw await privilegeRefusal(context, [adminPrivilegeIds.organizationRolesManage]);
    }
  }

  async function published(context: ExecutionContext, template?: StoredApprovalTemplate) {
    if (!template || template.status !== "published" || !template.activeVersion) return;
    const version =
      template.updatedAt === template.publishedAt
        ? template
        : await repository.getTemplateVersion(context.workspace, template.id, template.activeVersion);
    if (!version || !(await visible(context, template, version))) return;
    const roleIds = applicableRoles(version);
    return { id: template.id, name: version.name, ...(roleIds && { roleIds }) };
  }

  async function catalog(context: ExecutionContext): Promise<ApprovalLimitCatalog> {
    await requireManager(context);
    const policy = await approvalLimits?.read(context.workspace);
    const overridden = new Set(policy?.overrides.map((item) => item.templateId));
    const templates: ApprovalLimitCatalog["templates"] = [];
    for (const template of await repository.listTemplates(context.workspace, { status: "published" })) {
      const item = await published(context, template);
      // An exception must remain removable after an author changes the chain.
      if (item && (item.roleIds?.length !== 0 || overridden.has(item.id))) templates.push(item);
    }
    const ids = new Set(templates.map((template) => template.id));
    return { templates, overrides: policy?.overrides.filter((item) => ids.has(item.templateId)) ?? [] };
  }

  async function change(context: ExecutionContext, input: ApprovalLimitChange) {
    await requireManager(context);
    const template = await published(context, await repository.getTemplate(context.workspace, input.templateId));
    if (!template) throw new WorkspaceError("not_found", "Published template not found.");
    if (!approvalLimits || (input.approvalLimit && template.roleIds && !template.roleIds.includes(input.roleId))) {
      throw new WorkspaceError(
        "precondition_failed",
        "This template does not use this role for amount-based approval.",
      );
    }
    const result = await approvalLimits.change(context, input);
    noteAudit(context, {
      resource: { workspace: context.workspace, type: ORGANIZATION_ROLE_RESOURCE, id: input.roleId },
      parent: { workspace: context.workspace, type: APPROVAL_TEMPLATE_RESOURCE, id: input.templateId },
      resourceRevision: result.version,
    });
    return result;
  }

  async function draft(context: ExecutionContext, id: string | undefined, supplied?: ApprovalLimitProposal[]) {
    const saved = id ? await repository.settings(context.workspace, "template-limits/" + id) : undefined;
    const proposals = supplied ?? saved?.limitChanges ?? [];
    if (supplied && !(await approvalLimits?.canManage(context)))
      throw await privilegeRefusal(context, [adminPrivilegeIds.organizationRolesManage]);

    async function validate(template: Parameters<typeof applicableRoles>[0], templateId: string, publish: boolean) {
      if (!approvalLimits) throw new WorkspaceError("precondition_failed", "Approval limits are unavailable.");
      const ids = applicableRoles(template);
      if (publish && ids && proposals.some((p) => p.approvalLimit && !ids.includes(p.roleId))) {
        throw new WorkspaceError(
          "precondition_failed",
          "Remove draft limits for roles no longer used by this workflow.",
        );
      }
      return approvalLimits.prepare(
        context,
        proposals.map((p) => ({ ...p, templateId })),
      );
    }

    async function prepare(template: StoredApprovalTemplate, publish: boolean) {
      let activate: (() => Promise<void>) | undefined;
      if (proposals.length && (publish || supplied)) {
        activate = await validate(template, template.id, publish);
      }
      return async (store: ApprovalsRepository) => {
        if (publish) await activate?.();
        if (publish ? !saved?.limitChanges?.length : !supplied) return;
        const ok = await store.saveSettings({
          workspaceId: context.workspace,
          ownerId: "template-limits/" + template.id,
          revision: (saved?.revision ?? 0) + 1,
          limitChanges: publish ? [] : proposals,
        });
        if (!ok) throw new WorkspaceError("conflict", "Draft limits changed. Reload this template.");
      };
    }
    return { proposals, prepare, validate };
  }

  async function load(workspace: string) {
    const roles = (await options.orgRoles?.()?.listRoles(workspace)) ?? [];
    const policy = await approvalLimits?.read(workspace);
    return { roles, policy };
  }

  // One snapshot per listing or simulation. Fixed chains need neither policy reads nor a stored snapshot.
  function resolver(workspace: string) {
    let snapshot: ReturnType<typeof load> | undefined;
    return async (
      rules: EffectiveTemplateRules,
      proposals?: ApprovalLimitProposal[],
      general?: Pick<ApprovalLimitChange, "roleId" | "approvalLimit">,
    ) => {
      if (!rules.formSchema.amountFieldId) return rules;
      const ids = new Set<string>();
      const all = collectRoles(rules.chainSpec.nodes, ids);
      if (!all && !ids.size) return rules;
      snapshot ??= load(workspace);
      const { roles: current, policy } = await snapshot;
      const roles = general
        ? current.map((role) =>
            role.id === general.roleId ? { ...role, approvalLimit: general.approvalLimit ?? undefined } : role,
          )
        : current;
      const eligible = all ? roles : roles.filter((role) => ids.has(role.id));
      rules.directory = roles;
      rules.limits = policy
        ? policy.resolve(rules.templateId, eligible, proposals)
        : eligible.flatMap((role) =>
            role.approvalLimit ? [{ roleId: role.id, approvalLimit: role.approvalLimit, version: role.version }] : [],
          );
      return rules;
    };
  }

  async function simulation(
    context: ExecutionContext,
    rules: EffectiveTemplateRules,
    department: string | null,
    requester: string,
    nodeId?: string,
  ): Promise<Pick<ApprovalDesignReview, "effectiveLimits" | "canManageLimits">> {
    if (!rules.limits) return {};
    const directory = new Map(rules.directory?.map((role) => [role.id, role]));
    // Template editing and organization role administration are independent grants.
    const canManageLimits = (await approvalLimits?.canManage(context)) ?? false;
    const holders = new Map<string, string[]>();
    const roles = options.orgRoles?.();
    const lookup = rules.limits.length ? await roles?.holderLookup?.(context.workspace) : undefined;
    const steps = amountSteps(rules.chainSpec.nodes);
    const step = nodeId ? steps.find((item) => item.id === nodeId) : steps.length === 1 ? steps[0] : undefined;
    const stop = step && approvalAmountRule(step.target);
    const managers =
      lookup && stop?.requireCoverage && stop.source === "manager_chain" && step?.target.kind === "manager_chain"
        ? managerChain(requester, stop.maxLevels, lookup.managerOf)
        : undefined;
    const selected = rules.limits.filter(
      (entry) => stop?.source !== "role_holders" || !stop.roleIds?.length || stop.roleIds.includes(entry.roleId),
    );
    for (const { roleId } of selected) {
      const role = directory.get(roleId);
      const resolved =
        lookup && role
          ? lookup.resolve(role, department)
          : await roles?.resolveHolders(context.workspace, roleId, department);
      holders.set(
        roleId,
        resolved?.holders
          .filter(
            (h) => h.userId !== requester && (!managers || roleId === stop?.fallbackRoleId || managers.has(h.userId)),
          )
          .map((h) => h.name) ?? [],
      );
    }
    return {
      canManageLimits,
      effectiveLimits: selected
        .filter(
          (entry) => canManageLimits || holders.get(entry.roleId)?.length || stop?.fallbackRoleId === entry.roleId,
        )
        .sort(
          (a, b) =>
            a.approvalLimit.currency.localeCompare(b.approvalLimit.currency) ||
            a.approvalLimit.amount - b.approvalLimit.amount,
        )
        .map(({ roleId, approvalLimit, templateId, version }) => ({
          roleId,
          roleName: directory.get(roleId)?.name ?? roleId,
          approvalLimit,
          source: templateId ? "template" : "general",
          holders: holders.get(roleId) ?? [],
          ...(canManageLimits && { version: templateId ? version : 0 }),
        })),
    };
  }

  return { catalog, change, draft, resolver, simulation };
}
