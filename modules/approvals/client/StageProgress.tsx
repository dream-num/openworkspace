import { useT } from "@open-workspace/client-core/i18n";
import type { ApprovalHubItem } from "@open-workspace/core/approvals";

export function StageProgress({
  current,
  total,
  approved,
  required,
  showVotes,
}: NonNullable<ApprovalHubItem["progressOnly"]> & {
  showVotes?: boolean;
}) {
  const t = useT();
  const label = t("approvals.progress.stage", { current, total });
  const votes = t("approvals.progress.votes", { approved, required });
  const completed = current - 1 + approved / Math.max(1, required);
  return (
    <div className="ap-progress">
      <span>{label}</span>
      <progress aria-label={label} aria-valuetext={votes} max={total} value={completed} />
      {showVotes && <span>{votes}</span>}
    </div>
  );
}
