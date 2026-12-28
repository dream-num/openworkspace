import { useT } from "@open-workspace/client-core/i18n";
import { displayMoney } from "@open-workspace/client-core/localization";
import { Button } from "@open-workspace/client-core/ui/Button";
import { SelectControl } from "@open-workspace/client-core/ui/Select";
import type { ApprovalDesignReview, ApprovalLimitProposal } from "@open-workspace/core/approvals";
import { CURRENCY_CODE_PATTERN } from "@open-workspace/core/org-roles";
import { useState } from "react";
import type { OrgRoleOption } from "./api";

export function DraftLimits({
  roles,
  limits,
  changes,
  setChanges,
  currency,
}: {
  roles: OrgRoleOption[];
  limits: NonNullable<ApprovalDesignReview["effectiveLimits"]>;
  changes: ApprovalLimitProposal[];
  setChanges: (next: ApprovalLimitProposal[]) => void;
  currency: string;
}) {
  const t = useT();
  const [roleId, setRole] = useState("");
  const [amount, setAmount] = useState("");
  const [unit, setUnit] = useState(currency);
  const role = roles.find((item) => item.id === roleId);
  const pending = changes.find((item) => item.roleId === roleId);
  const current = limits.find((item) => item.roleId === roleId);
  const expectedVersion = pending?.expectedVersion ?? current?.version ?? 0;
  const valid =
    amount !== "" && Number.isFinite(Number(amount)) && Number(amount) >= 0 && CURRENCY_CODE_PATTERN.test(unit);
  function select(id: string) {
    const limit = limits.find((item) => item.roleId === id)?.approvalLimit;
    setRole(id);
    setAmount(limit?.amount.toString() ?? "");
    setUnit(limit?.currency ?? currency);
  }
  function apply(approvalLimit: ApprovalLimitProposal["approvalLimit"]) {
    if (!role) return;
    setChanges([
      ...changes.filter((item) => item.roleId !== roleId),
      {
        roleId,
        expectedRoleVersion: role.version,
        expectedVersion,
        approvalLimit,
      },
    ]);
  }
  return (
    <>
      {changes.map((change) => (
        <div key={change.roleId} className="ap-row">
          <small>
            {roles.find((item) => item.id === change.roleId)?.name ?? change.roleId} ·{" "}
            {change.approvalLimit
              ? displayMoney(change.approvalLimit.amount, change.approvalLimit.currency)
              : t("approvals.limits.generalLimit")}
          </small>
          <Button size="sm" variant="text" onClick={() => setChanges(changes.filter((item) => item !== change))}>
            {t("approvals.author.undo")}
          </Button>
        </div>
      ))}
      <details className="ap-draft-limits">
        <summary>{t("approvals.limits.stage")}</summary>
        <div className="ap-form">
          <label className="ap-field">
            <span>{t("approvals.designer.orgRole")}</span>
            <SelectControl value={roleId} onChange={(event) => select(event.target.value)}>
              <option value="">{t("approvals.author.noRole")}</option>
              {roles.map((item) => (
                <option key={item.id} value={item.id}>
                  {item.name}
                </option>
              ))}
            </SelectControl>
          </label>
          {role && (
            <>
              <small>
                {role.approvalLimit
                  ? t("approvals.limits.generalLimit") +
                    " · " +
                    displayMoney(role.approvalLimit.amount, role.approvalLimit.currency)
                  : t("approvals.limits.noGeneral")}
              </small>
              <div className="ap-row">
                <label className="ap-field">
                  <span>{t("approvals.limits.maximum")}</span>
                  <input
                    type="number"
                    min={0}
                    step="any"
                    value={amount}
                    onChange={(event) => setAmount(event.target.value)}
                  />
                </label>
                <label className="ap-field">
                  <span>{t("approvals.delegation.currency")}</span>
                  <input maxLength={3} value={unit} onChange={(event) => setUnit(event.target.value.toUpperCase())} />
                </label>
              </div>
              <div className="ap-row">
                <Button
                  variant="tonal"
                  size="sm"
                  disabled={!valid}
                  onClick={() => apply({ amount: Number(amount), currency: unit })}
                >
                  {t("approvals.author.apply")}
                </Button>
                {expectedVersion > 0 && (
                  <Button size="sm" variant="text" onClick={() => apply(null)}>
                    {t("approvals.limits.remove")}
                  </Button>
                )}
              </div>
            </>
          )}
        </div>
      </details>
    </>
  );
}
