import { adminPrivilegeIds } from "@open-workspace/core/admin-privileges";
import { approvalsEvents } from "@open-workspace/core/approvals";
import type { ApprovalLimitChange, TemplateApprovalLimit } from "@open-workspace/core/approvals";
import type { ExecutionContext } from "@open-workspace/core/context";
import { WorkspaceError } from "@open-workspace/core/errors";
import { CURRENCY_CODE_PATTERN } from "@open-workspace/core/org-roles";
import type { AdminPrivilegeService } from "@open-workspace/server-core/admin-roles";
import { grantedAdminPrivilege, isUnrestrictedOrgAdmin } from "@open-workspace/server-core/admin-roles";
import type { ApprovalLimitsPort, ResolvedApprovalLimit } from "@open-workspace/server-core/approvals";
import type { Events } from "@open-workspace/server-core/events";
import type { OrganizationRolesPort } from "@open-workspace/server-core/org-roles";
import { privilegeRefusal } from "@open-workspace/server-core/refusals";
import type { DecisionRightsRepository } from "./decision-rights-repository.ts";

const decisionTypeId = "approval.template";
const ruleId = (templateId: string, roleId: string) => decisionTypeId + JSON.stringify([templateId, roleId]);

export function approvalLimits(deps: {
  repository: DecisionRightsRepository;
  reads?: <T>(work: () => Promise<T>) => Promise<T>;
  roles: () => OrganizationRolesPort | undefined;
  adminPrivileges: () => AdminPrivilegeService | undefined;
  events?: Events;
  now: () => number;
}): ApprovalLimitsPort {
  const { repository } = deps;

  async function canManage(context: ExecutionContext) {
    const grant = grantedAdminPrivilege(context);
    if (
      isUnrestrictedOrgAdmin(context) ||
      (grant?.mode === "organization" && grant.privilegeId === adminPrivilegeIds.organizationRolesManage)
    )
      return true;
    return (
      (await deps.adminPrivileges()?.scopeForPrivileges(context, [adminPrivilegeIds.organizationRolesManage]))?.mode ===
      "organization"
    );
  }

  async function validate(context: ExecutionContext, changes: ApprovalLimitChange[]) {
    if (!(await canManage(context))) throw await privilegeRefusal(context, [adminPrivilegeIds.organizationRolesManage]);
    const seen = new Set<string>();
    for (const input of changes) {
      const { roleId, expectedRoleVersion } = input;
      if (seen.has(roleId)) throw new WorkspaceError("invalid_input", "Duplicate role limit.");
      seen.add(roleId);
      const role = await deps.roles()?.getRole(context.workspace, roleId);
      if (!role) throw new WorkspaceError("not_found", "Organization role not found.");
      if (role.version !== expectedRoleVersion)
        throw new WorkspaceError("conflict", "The role changed. Reload its general limit.");
    }
  }

  async function current(store: DecisionRightsRepository, workspace: string, input: ApprovalLimitChange) {
    const before = await store.getRule(workspace, ruleId(input.templateId, input.roleId));
    const active = before?.deciders.length ? before.version : 0;
    if (active !== input.expectedVersion || (!active && !input.approvalLimit)) {
      throw new WorkspaceError("conflict", "The approval limit changed. Reload the current limit.");
    }
    return before;
  }

  async function write(store: DecisionRightsRepository, context: ExecutionContext, input: ApprovalLimitChange) {
    const { templateId, roleId, approvalLimit: limit } = input;
    const id = ruleId(templateId, roleId);
    const before = await current(store, context.workspace, input);
    const at = deps.now();
    const version = (before?.version ?? 0) + 1;
    // Keep the revision on removal so a stale editor cannot overwrite a re-created exception.
    await store.putRule({
      id,
      workspaceId: context.workspace,
      decisionTypeId,
      version,
      priority: 100,
      departmentId: null,
      includeDescendants: false,
      condition: {
        field: "templateId",
        operator: "eq",
        value: templateId,
        ...(limit && { maxAmount: limit.amount, currency: limit.currency }),
      },
      deciders: limit ? [{ kind: "organization_role", id: roleId }] : [],
      consulted: [],
      informed: [],
      agentDecision: "not_allowed",
      createdBy: before?.createdBy ?? context.actor.id,
      createdAt: before?.createdAt ?? at,
      updatedBy: context.actor.id,
      updatedAt: at,
    });
    await deps.events?.publish(
      context,
      approvalsEvents.limitChanged.type,
      { templateId, roleId, version, removed: !limit },
      { subject: templateId },
    );
    return { version };
  }

  return {
    canManage,
    async prepare(context, changes) {
      await validate(context, changes);
      for (const change of changes) await current(repository, context.workspace, change);
      // Recheck the live revision under the shared transaction before writing each rule and its event.
      return async () => {
        if (deps.reads) await deps.reads(() => validate(context, changes));
        for (const change of changes) await write(repository, context, change);
      };
    },
    async read(workspace) {
      const rules = await repository.listRules(workspace, { decisionTypeId });
      const overrides: TemplateApprovalLimit[] = [];
      const byTemplate = new Map<string, Map<string, TemplateApprovalLimit>>();
      for (const rule of rules) {
        // A wildcard decision right never conveys monetary authority. Revoked rules have no deciders.
        if (rule.decisionTypeId !== decisionTypeId || !rule.deciders.length) continue;
        const { field, operator, value: templateId, maxAmount, currency } = rule.condition;
        const [subject] = rule.deciders;
        if (
          field !== "templateId" ||
          operator !== "eq" ||
          typeof templateId !== "string" ||
          rule.deciders.length !== 1 ||
          subject.kind !== "organization_role" ||
          rule.id !== ruleId(templateId, subject.id) ||
          typeof maxAmount !== "number" ||
          !Number.isFinite(maxAmount) ||
          maxAmount < 0 ||
          !currency ||
          !CURRENCY_CODE_PATTERN.test(currency)
        ) {
          throw new WorkspaceError(
            "precondition_failed",
            "Invalid approval decision right. Review the template limit before submitting.",
          );
        }
        const entry = {
          templateId,
          roleId: subject.id,
          approvalLimit: { amount: maxAmount, currency },
          version: rule.version,
        };
        overrides.push(entry);
        const roles = byTemplate.get(templateId) ?? new Map<string, TemplateApprovalLimit>();
        roles.set(entry.roleId, entry);
        byTemplate.set(templateId, roles);
      }
      return {
        overrides,
        resolve(templateId, roles, proposals) {
          const exact = new Map(byTemplate.get(templateId));
          for (const { roleId, approvalLimit, expectedVersion } of proposals ?? []) {
            if (approvalLimit) exact.set(roleId, { roleId, approvalLimit, templateId, version: expectedVersion });
            else exact.delete(roleId);
          }
          const limits: ResolvedApprovalLimit[] = [];
          for (const role of roles) {
            const override = exact.get(role.id);
            if (override) limits.push(override);
            else if (role.approvalLimit)
              limits.push({ roleId: role.id, approvalLimit: role.approvalLimit, version: role.version });
          }
          return limits;
        },
      };
    },

    async change(context, input) {
      await validate(context, [input]);
      return repository.atomically((store) => write(store, context, input));
    },
  };
}
