import { useMinute } from "@open-workspace/client-core/desk";
import { useT } from "@open-workspace/client-core/i18n";
import { displayMoney } from "@open-workspace/client-core/localization";
import { ConfirmAction } from "@open-workspace/client-core/shell";
import type { ApprovalHubItem } from "@open-workspace/core/approvals";
import { useState } from "react";
import { approvalsApi } from "./api";

export function canSelect(item: ApprovalHubItem) {
  return (
    item.canDecide &&
    !!item.actionableStepId &&
    (item.kind === "template" || (item.kind === "file" && item.fileVersionNumber !== undefined))
  );
}

/** Each operation keeps the step and file version the reviewer saw. Never retry a changed assignment. */
export async function decideItem(item: ApprovalHubItem, decision: "approved" | "declined") {
  if (item.kind === "template") {
    if (!item.actionableStepId) throw new Error("Missing step");
    await approvalsApi.decideRequest({ id: item.id, decision, stepId: item.actionableStepId });
  } else if (item.kind === "file") {
    if (!item.actionableStepId || item.fileVersionNumber === undefined) throw new Error("Missing review coordinates");
    await approvalsApi.decideFileApproval({
      id: item.subjectRefId,
      decision,
      stepId: item.actionableStepId,
      expectedVersion: item.fileVersionNumber,
    });
  } else if (item.kind === "flow") {
    await approvalsApi.decideFlowApproval({ id: item.subjectRefId, decision });
  } else {
    await approvalsApi.decideWorkspaceRequest({ id: item.ap3RequestId ?? item.subjectRefId, decision });
  }
}

export function InboxTools({
  items,
  selected,
  select,
  busy,
  approve,
}: {
  items: ApprovalHubItem[];
  selected: ApprovalHubItem[] | null;
  select: (rows: ApprovalHubItem[] | null) => void;
  busy: boolean;
  approve: (rows: ApprovalHubItem[]) => void;
}) {
  const clock = useMinute();
  const t = useT();
  const [confirm, setConfirm] = useState(false);
  const resolved = items.filter((row) => row.completedAt && row.completedAt >= row.createdAt);
  const minutes =
    resolved.reduce((sum, row) => sum + (row.completedAt! - row.createdAt), 0) / (resolved.length || 1) / 60_000;
  const pending = items.filter((row) => row.status === "pending");
  const overdue = pending.filter((row) => row.dueAt && row.dueAt < clock).length;
  return (
    <div className="ap-bulk">
      {selected ? (
        <>
          <button type="button" disabled={busy} onClick={() => select(null)}>
            {t("approvals.action.cancel")}
          </button>
          <button
            type="button"
            className="ap-primary"
            disabled={busy || !selected.length}
            onClick={() => setConfirm(true)}
          >
            {t("approvals.batch.approve", { count: selected.length })}
          </button>
        </>
      ) : (
        <>
          <details>
            <summary>{t("approvals.batch.stats")}</summary>
            <p className="ap-muted">
              {t("approvals.batch.counts", {
                count: items.length,
                pending: pending.length,
                overdue,
                resolved: resolved.length,
              })}
            </p>
            {resolved.length > 0 && <p>{t("approvals.batch.time", { minutes: Math.round(minutes) })}</p>}
          </details>
          {items.filter(canSelect).length > 1 && (
            <button type="button" className="ap-secondary" onClick={() => select([])}>
              {t("approvals.batch.choose")}
            </button>
          )}
        </>
      )}
      {confirm && selected && (
        <ConfirmAction
          title={t("approvals.batch.title", { count: selected.length })}
          action={t("approvals.decision.confirmApprove")}
          onClose={() => setConfirm(false)}
          onConfirm={() => {
            setConfirm(false);
            approve(selected);
          }}
        >
          <ul className="ap-batch-list">
            {selected.map((item) => (
              <li key={item.id}>
                <strong>{item.title}</strong> · {item.requester.name}
                {item.fileVersionNumber !== undefined && (
                  <> · {t("approvals.fileVersion", { version: item.fileVersionNumber })}</>
                )}
                {item.amount !== undefined && (
                  <> · {item.currency ? displayMoney(item.amount, item.currency) : item.amount}</>
                )}
                {item.currentStepLabel && <small> · {item.currentStepLabel}</small>}
              </li>
            ))}
          </ul>
        </ConfirmAction>
      )}
    </div>
  );
}
