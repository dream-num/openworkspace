import { callCapability } from "@open-workspace/client-core/capabilities";
import type { DepartmentChoice } from "@open-workspace/client-core/people/DepartmentPicker";
import type { ApprovalCover, ApprovalDesignInput, ApprovalDesignReview } from "@open-workspace/core/approvals";
import type {
  ApprovalCatalog,
  ApprovalCategoryEdit,
  ApprovalReport,
  ApprovalReportFilter,
  ApprovalReportPreset,
  ApprovalAgentDelegationView,
  ApprovalLimitCatalog,
  ApprovalLimitSample,
  ApprovalLimitChange,
  ApprovalAttachment,
  ApprovalChainSpec,
  ApprovalCommentView,
  ApprovalDelegateView,
  ApprovalFormSchema,
  ApprovalHubItem,
  ApprovalHubView,
  ApprovalRequestDetail,
  ApprovalRequestStatus,
  ApprovalRoutePreview,
  ApprovalSpecialCasesConfig,
  ApprovalStarterTemplate,
  ApprovalSubjectKind,
  ApprovalSubmitterAudience,
  ApprovalTemplateStatus,
  ApprovalTemplateVersionView,
  ApprovalTemplateView,
  ApprovalTimeoutConfig,
  DepartmentRouteOverride,
} from "@open-workspace/core/approvals";
import { orgRoleCapabilities, type ApprovalLimit, type OrganizationRole } from "@open-workspace/core/org-roles";

export interface ApprovalSummaryResult {
  requestId: string;
  title: string;
  status: ApprovalRequestStatus;
  summary: string;
  risks: string[];
  policyChecks: string[];
  suggestedComment?: string;
  decisionNotice: string;
}

export interface ReportingSyncResult {
  fileId: string;
  tableId: string;
  tableName: string;
  syncedCount: number;
  readOnlyLocked: boolean;
  lockedRecordIds: string[];
}

export type DepartmentOption = DepartmentChoice;

export type OrgRoleOption = Pick<OrganizationRole, "id" | "name" | "approvalLimit" | "version">;

export const approvalsApi = {
  catalog: () => callCapability<ApprovalCatalog>("approvals.category.list", {}),
  changeCategory: (input: ApprovalCategoryEdit) => callCapability<ApprovalCatalog>("approvals.category.change", input),
  report: (filter: ApprovalReportFilter) => callCapability<ApprovalReport>("approvals.report.get", filter),
  saveReport: (input: {
    revision: number;
    name?: string;
    remove?: string;
    filter?: ApprovalReportFilter;
    frequency?: ApprovalReportPreset["frequency"];
  }) => callCapability<{ id: string }>("approvals.report.save", input),
  listHub: (
    input: {
      records?: boolean;
      offset?: number;
      categoryId?: string;
      departmentId?: string;
      original?: boolean;
      view?: ApprovalHubView;
      kind?: ApprovalSubjectKind;
      state?: ApprovalRequestStatus;
      templateId?: string;
      dateFrom?: number;
      dateTo?: number;
      personId?: string;
      limit?: number;
      picker?: { query?: string; after?: { createdAt: number; id: string } };
    } = {},
  ) => callCapability<{ items: ApprovalHubItem[]; hasMore?: boolean }>("approvals.hub.list", input),

  getRequest: (id: string) => callCapability<ApprovalRequestDetail>("approvals.request.get", { id }),

  previewRoute: (input: { templateId: string; formValues: Record<string, unknown>; templateVersion?: number }) =>
    callCapability<ApprovalRoutePreview>("approvals.request.preview", input),

  createRequest: (input: {
    templateId: string;
    title?: string;
    formValues: Record<string, unknown>;
    leaveCover?: ApprovalCover;
    attachments?: ApprovalAttachment[];
    relatedRequestIds?: string[];
    copyToUserIds?: string[];
  }) => callCapability<ApprovalRequestDetail>("approvals.request.create", input),

  decideRequest: (input: { id: string; decision: "approved" | "declined"; comment?: string; stepId?: string }) =>
    callCapability<ApprovalRequestDetail>("approvals.request.decide", input),

  returnRequest: (input: { id: string; comment: string; stepId?: string }) =>
    callCapability<ApprovalRequestDetail>("approvals.request.return", input),

  resubmitRequest: (input: {
    id: string;
    title?: string;
    formValues: Record<string, unknown>;
    leaveCover?: ApprovalCover;
    attachments?: ApprovalAttachment[];
    relatedRequestIds?: string[];
    note?: string;
  }) => callCapability<ApprovalRequestDetail>("approvals.request.resubmit", input),

  withdrawRequest: (input: { id: string; reason?: string }) =>
    callCapability<ApprovalRequestDetail>("approvals.request.withdraw", input),

  addApprover: (input: {
    id: string;
    userId: string;
    position?: "current_step" | "after_current";
    label?: string;
    note?: string;
  }) => callCapability<ApprovalRequestDetail>("approvals.approver.add", input),

  commentRequest: (input: { id: string; body: string }) =>
    callCapability<ApprovalCommentView>("approvals.request.comment", input),

  summarizeRequest: (input: { id: string; draftComment?: boolean }) =>
    callCapability<ApprovalSummaryResult>("approvals.request.summarize", input),

  remindRequest: (input: { id: string; message?: string }) =>
    callCapability<{ requestId: string; remindedUserIds: string[]; stepId: string }>("approvals.request.remind", input),

  // External Hub Item Decisions (Drive file, Flow decision, AP3 access/agent)
  decideFileApproval: (input: {
    id: string;
    decision: "approved" | "declined";
    stepId: string;
    expectedVersion: number;
  }) => callCapability<unknown>("drive.approval.decide", input),

  decideFlowApproval: (input: { id: string; decision: "approved" | "declined"; note?: string }) =>
    callCapability<unknown>("automation.decision.answer", {
      id: input.id,
      approved: input.decision === "approved",
      ...(input.note ? { note: input.note } : {}),
    }),

  decideWorkspaceRequest: (input: { id: string; decision: "approved" | "declined"; note?: string }) =>
    callCapability<unknown>("workspace.request.decide", {
      id: input.id,
      decision: input.decision === "approved" ? "approve" : "decline",
      ...(input.note ? { reason: input.note } : {}),
    }),

  // Templates & Starters
  reviewDesign: (input: ApprovalDesignInput) =>
    callCapability<ApprovalDesignReview>("approvals.template.review", input),
  planDesign: (input: ApprovalDesignInput & { goal: string }) =>
    callCapability<ApprovalDesignReview>("approvals.template.generate", input),
  simulateDesign: (
    input: ApprovalDesignInput & { samples: Record<string, unknown>[]; requesterId?: string; limitNodeId?: string },
    signal?: AbortSignal,
  ) => callCapability<ApprovalDesignReview>("approvals.template.simulate", input, { signal }),
  listStarters: () => callCapability<{ starters: ApprovalStarterTemplate[] }>("approvals.template.starters", {}),

  listTemplates: (input: { status?: ApprovalTemplateStatus; category?: string; includeAll?: boolean } = {}) =>
    callCapability<{ templates: ApprovalTemplateView[]; canManageTemplates?: boolean }>(
      "approvals.template.list",
      input,
    ),

  getTemplate: (id: string) =>
    callCapability<{ template: ApprovalTemplateView; versions: ApprovalTemplateVersionView[] }>(
      "approvals.template.get",
      { id },
    ),

  createTemplate: (input: {
    limitChanges?: ApprovalDesignInput["limitChanges"];
    slug?: string;
    name: string;
    description?: string;
    category?: string;
    scopeDepartmentId?: string | null;
    departmentOverrides?: DepartmentRouteOverride[];
    submitterAudience?: ApprovalSubmitterAudience;
    formSchema: ApprovalFormSchema;
    chainSpec: ApprovalChainSpec;
    specialCases?: Partial<ApprovalSpecialCasesConfig>;
    timeoutConfig?: Partial<ApprovalTimeoutConfig>;
    reportingBaseFileId?: string | null;
    reportingBaseTableId?: string | null;
    templateAdminIds?: string[];
    publish?: boolean;
  }) => callCapability<ApprovalTemplateView>("approvals.template.create", input),

  updateTemplate: (input: {
    limitChanges?: ApprovalDesignInput["limitChanges"];
    expectedRevision?: number;
    id: string;
    name?: string;
    description?: string;
    category?: string;
    departmentOverrides?: DepartmentRouteOverride[];
    submitterAudience?: ApprovalSubmitterAudience;
    formSchema?: ApprovalFormSchema;
    chainSpec?: ApprovalChainSpec;
    specialCases?: Partial<ApprovalSpecialCasesConfig>;
    timeoutConfig?: Partial<ApprovalTimeoutConfig>;
    reportingBaseFileId?: string | null;
    reportingBaseTableId?: string | null;
    templateAdminIds?: string[];
    publish?: boolean;
  }) => callCapability<ApprovalTemplateView>("approvals.template.update", input),

  publishTemplate: (id: string, expectedRevision?: number, reviewKey?: string) =>
    callCapability<ApprovalTemplateView>("approvals.template.publish", { id, expectedRevision, reviewKey }),

  archiveTemplate: (id: string) => callCapability<ApprovalTemplateView>("approvals.template.archive", { id }),

  syncReporting: (input: { templateId: string; baseFileId?: string; tableId?: string; tableName?: string }) =>
    callCapability<ReportingSyncResult>("approvals.reporting.sync", input),

  // Delegations
  getAwayDelegate: () => callCapability<{ delegate: ApprovalDelegateView | null }>("approvals.delegate.get", {}),

  setAwayDelegate: (input: {
    delegateUserId?: string | null;
    templateIds?: string[];
    transferPending?: boolean;
    startsAt?: number;
    endsAt?: number;
    reason?: string;
    active?: boolean;
  }) => callCapability<{ delegate: ApprovalDelegateView | null }>("approvals.delegate.set", input),

  listAgentDelegations: () =>
    callCapability<{ delegations: ApprovalAgentDelegationView[] }>("approvals.agent.delegation.list", {}),

  setAgentDelegation: (input: {
    templateId: string;
    agentId?: string | null;
    allowApprove?: boolean;
    allowDecline?: boolean;
    maxAmount?: number | null;
    currency?: string | null;
    expiresAt?: number | null;
    active?: boolean;
  }) => callCapability<{ delegation: ApprovalAgentDelegationView }>("approvals.agent.delegation.set", input),

  // Directory helpers for designer dropdowns
  listGroups: () =>
    callCapability<{ id: string; name: string; policyOnly?: boolean }[]>("organization.group.list", {}).catch(() => []),

  listDepartments: () =>
    callCapability<{ departments: DepartmentOption[] }>("organization.department.list", {}).catch(() => ({
      departments: [],
    })),

  listOrgRoles: () => callCapability<{ roles: OrganizationRole[] }>(orgRoleCapabilities.list.id, {}),

  listLimits: () => callCapability<ApprovalLimitCatalog>("approvals.limit.list", {}),
  compareLimit: (sample: ApprovalLimitSample, signal: AbortSignal) =>
    callCapability<ApprovalLimitCatalog>("approvals.limit.list", { sample }, { signal }),

  changeTemplateLimit: (input: ApprovalLimitChange) =>
    callCapability<{ version: number }>("approvals.limit.change", input),

  updateLimit: (role: OrganizationRole, approvalLimit: ApprovalLimit | null) =>
    callCapability<OrganizationRole>(orgRoleCapabilities.update.id, {
      id: role.id,
      expectedVersion: role.version,
      approvalLimit,
    }),
};
