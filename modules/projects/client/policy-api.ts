import { callCapability } from "@open-workspace/client-core/capabilities";

/*
 * Client capability wrappers for BP84-Lite Policies in Force
 * (DEC-BP-080 to 083, DEC-BP-AT-26 to 29).
 */

export type PolicyStatus = "draft" | "approved_locked" | "superseded" | "retired";

export interface PolicyView {
  id: string;
  workspaceId: string;
  slug: string;
  title: string;
  category: string;
  driveFileId?: string;
  pinnedFileVersion?: string;
  versionNumber: number;
  summary: string;
  rulesText: string;
  policyLimits: Record<string, unknown>;
  status: PolicyStatus;
  effectiveFrom?: string;
  effectiveUntil?: string;
  supersedesPolicyId?: string;
  ownerUserId: string;
  departmentIds: string[];
  approvedBy?: string;
  approvedAt?: string;
  approvalRequestId?: string;
  inForceAsOf?: boolean;
  updatedSinceLastOpened?: boolean;
  lastSeenVersion?: number;
  createdAt: string;
  updatedAt: string;
}

export interface PolicyAnswerCitation {
  policyId: string;
  slug: string;
  title: string;
  versionNumber: number;
  effectiveFrom: string;
  effectiveUntil?: string;
  driveFileId?: string;
  pinnedFileVersion?: string;
  matchedClause?: string;
  matchedLimits?: Record<string, unknown>;
}

export interface PolicyAnswerResult {
  asOf: string;
  answered: boolean;
  answer: string;
  policy?: PolicyView;
  citations: PolicyAnswerCitation[];
  bitemporalFactIds: string[];
}

export const policiesApi = {
  mine(input: { asOf?: string; query?: string } = {}): Promise<{ asOf: string; policies: PolicyView[] }> {
    return callCapability<{ asOf: string; policies: PolicyView[] }>("projects.policy.mine", input);
  },

  inForce(
    input: {
      asOf?: string;
      slug?: string;
      departmentId?: string;
      query?: string;
    } = {},
  ): Promise<{ asOf: string; policies: PolicyView[] }> {
    return callCapability<{ asOf: string; policies: PolicyView[] }>("projects.policy.inForce", input);
  },

  markOpened(policyId: string): Promise<{ policy: PolicyView; lastSeenVersion: number }> {
    return callCapability<{ policy: PolicyView; lastSeenVersion: number }>("projects.policy.markOpened", { policyId });
  },

  answerForDate(input: { question: string; asOf?: string; slug?: string }): Promise<PolicyAnswerResult> {
    return callCapability<PolicyAnswerResult>("projects.policy.answerForDate", input);
  },
};
