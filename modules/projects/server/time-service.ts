import { token } from "@open-workspace/server-core/module";

// Existing installations retain deadline metadata for historical records.
export interface StoredDecisionTimeMetadata {
  workspaceId: string;
  decisionId: string;
  deadlineAt: number | null;
  earliestOptionClosesAt: number | null;
  elevateToP0Hours: number;
  effectiveFrom: number | null;
  effectiveUntil: number | null;
  renewalLeadDays: number;
  supersedesDecisionId: string | null;
  supersededByDecisionId: string | null;
  deadlineAlertSentAt: number | null;
  renewalAlertSentAt: number | null;
  updatedAt: number;
  updatedBy: string;
}

export interface DecisionTimeRepository {
  atomically<T>(work: (repository: DecisionTimeRepository) => Promise<T>): Promise<T>;
  get(workspaceId: string, decisionId: string): Promise<StoredDecisionTimeMetadata | undefined>;
  listAll(workspaceId: string): Promise<StoredDecisionTimeMetadata[]>;
  upsert(record: StoredDecisionTimeMetadata): Promise<void>;
  ensureRow(record: StoredDecisionTimeMetadata): Promise<void>;
  claimDeadlineAlert(workspaceId: string, decisionId: string, sentAt: number): Promise<boolean>;
  claimRenewalAlert(workspaceId: string, decisionId: string, sentAt: number): Promise<boolean>;
  setSupersededBy(
    workspaceId: string,
    decisionId: string,
    supersededByDecisionId: string | null,
    updatedAt: number,
    updatedBy: string,
  ): Promise<void>;
  findBySupersedes(workspaceId: string, supersedesDecisionId: string): Promise<StoredDecisionTimeMetadata[]>;
}

export const DECISION_TIME_REPOSITORY = token<DecisionTimeRepository>(
  "workspace.projects.time.repository",
  "storage for decision deadlines, option closing windows, validity periods, supersession links, and atomic alert state (BP83-Lite, migration 815)",
);
