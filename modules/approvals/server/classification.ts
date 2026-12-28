import type { ApprovalCategory, ApprovalClassification, ApprovalReportFilter } from "@open-workspace/core/approvals";
import type { StoredApprovalRequest } from "./repository.ts";

export const classificationOf = (request: StoredApprovalRequest) =>
  request.resolvedChain.classification as ApprovalClassification | undefined;

export function categoryMatches(
  categories: ApprovalCategory[],
  filter: ApprovalReportFilter,
  classification?: ApprovalClassification,
) {
  if (filter.categoryId === undefined) return true;
  if (!classification) return !filter.categoryId;
  if (filter.original) return classification.id === filter.categoryId;
  const effective = (id: string) => categories.find((c) => c.id === id)?.mergedInto ?? id;
  return effective(filter.categoryId) === effective(classification.id);
}
