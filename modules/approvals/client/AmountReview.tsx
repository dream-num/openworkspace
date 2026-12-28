import { useOrganizationAdminLink } from "@open-workspace/client-core/admin";
import { useT } from "@open-workspace/client-core/i18n";
import { displayMoney, displayNumber } from "@open-workspace/client-core/localization";
import { errorText } from "@open-workspace/client-core/shell";
import { Button } from "@open-workspace/client-core/ui/Button";
import { useInputsChanged, scheduleLoad } from "@open-workspace/client-core/ui/lifecycle";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { SelectControl } from "@open-workspace/client-core/ui/Select";
import {
  approvalAmountSample,
  approvalFormFieldsOf,
  convertCurrencyAmount,
  normalizeFieldOptions,
} from "@open-workspace/core/approvals";
import type {
  ApprovalChainStopRule,
  ApprovalLimitProposal,
  ApprovalDesign,
  ApprovalDesignInput,
  ApprovalDesignReview,
  ApprovalFormField,
} from "@open-workspace/core/approvals";
import { useEffect, useState } from "react";
import { approvalsApi } from "./api";
import type { DepartmentOption, OrgRoleOption } from "./api";
import { DraftLimits } from "./DraftLimits";
import { SampleRequester, SimulationRoute } from "./Simulation";

type Rule = Extract<ApprovalChainStopRule, { kind: "until_approval_limit" }>;
interface Props {
  input: ApprovalDesignInput & { design: ApprovalDesign };
  fields: ApprovalFormField[];
  departments: DepartmentOption[];
  nodeId: string;
  rule: Rule;
  setAmountField: (id: string) => void;
  roles: OrgRoleOption[];
  setChanges: (changes: ApprovalLimitProposal[]) => void;
  setRule: (rule: Rule) => void;
}

export function AmountReview({
  input,
  fields,
  departments,
  rule,
  nodeId,
  roles,
  setChanges,
  setRule,
  setAmountField,
}: Props) {
  const t = useT();
  const admin = useOrganizationAdminLink("#/admin/p/approvals.management");
  const schema = input.design.formSchema;
  const field = fields.find((f) => f.id === schema.amountFieldId);
  const [amount, setAmount] = useState("");
  const [unit, setUnit] = useState("");
  const [requesterId, setRequester] = useState<string>();
  const [refresh, setRefresh] = useState(0);
  const [result, setResult] = useState<ApprovalDesignReview>();
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const allFields = approvalFormFieldsOf(schema);
  const choices = normalizeFieldOptions(allFields.find((f) => f.id === schema.currencyFieldId)?.options) ?? [];
  const selected = choices.some((choice) => choice.label === unit) ? unit : "";
  const currency = selected || result?.previews?.[0]?.currency || schema.defaultCurrency || "USD";
  const ready = amount !== "" && Number.isFinite(Number(amount));
  const fieldId = field?.id;

  useEffect(() => {
    const reload = () => setRefresh((value) => value + 1);
    window.addEventListener("focus", reload);
    return () => window.removeEventListener("focus", reload);
  }, []);
  if (useInputsChanged(input, requesterId, refresh)) {
    setResult(undefined);
  }
  useEffect(
    () =>
      scheduleLoad(() => {
        if (!fieldId) return;
        const controller = new AbortController();
        const { signal } = controller;
        setBusy(true);
        setError("");
        const timer = window.setTimeout(async () => {
          try {
            const values = ready ? approvalAmountSample(schema, Number(amount), selected) : {};
            const review = await approvalsApi.simulateDesign(
              { ...input, requesterId, limitNodeId: nodeId, samples: [values] },
              signal,
            );
            if (!signal.aborted) setResult(review);
          } catch (reason) {
            if (!signal.aborted) {
              setResult(undefined);
              setError(errorText(reason));
            }
          } finally {
            if (!signal.aborted) setBusy(false);
          }
        }, 300);
        return () => {
          window.clearTimeout(timer);
          controller.abort();
        };
      }),
    [input, requesterId, nodeId, amount, ready, fieldId, schema, selected, refresh],
  );

  const limits = result?.effectiveLimits?.filter(
    (entry) => rule.source !== "role_holders" || !rule.roleIds?.length || rule.roleIds.includes(entry.roleId),
  );
  const applicable = limits?.filter(
    (entry) =>
      rule.source !== "manager_chain" ||
      !rule.requireCoverage ||
      entry.holders.length ||
      entry.roleId === rule.fallbackRoleId,
  );
  const preview = ready && !busy ? result?.previews?.[0] : undefined;
  const previous = preview && result?.previousPreviews?.[0];
  const thresholds = new Set<number>();
  for (const { approvalLimit: limit, holders } of limits ?? []) {
    if (!holders.length) continue;
    const unit = rule.currency ?? currency;
    const ceiling = convertCurrencyAmount(limit.amount, limit.currency, unit, rule.exchangeRates);
    if (ceiling === undefined) continue;
    const value = convertCurrencyAmount(ceiling, unit, currency, rule.exchangeRates);
    if (value === undefined || !Number.isFinite(value) || value > Number.MAX_SAFE_INTEGER - 1) continue;
    thresholds.add(value);
    thresholds.add(value + 1);
  }
  const examples = [...thresholds].sort((a, b) => a - b);
  const changes = input.limitChanges ?? result?.limitChanges ?? [];
  // The quick test leaves unrelated answers blank. Full simulation still shows every form issue.
  const omitted = new Set(
    preview?.fieldErrors
      ?.filter(
        (issue) =>
          issue.fieldId !== fieldId &&
          issue.fieldId !== schema.currencyFieldId &&
          !allFields.some((f) => f.id === issue.fieldId && f.totalFieldId === fieldId),
      )
      .map((issue) => issue.message),
  );
  return (
    <section className="ap-amount-review" aria-label={t("approvals.target.amount")}>
      <div className="ap-row">
        <label className="ap-field">
          <span>{t("approvals.limits.start")}</span>
          <SelectControl
            value={rule.source}
            onChange={(event) =>
              setRule({
                ...rule,
                source: event.target.value as Rule["source"],
                fallbackRoleId: undefined,
                requireCoverage: true,
              })
            }
          >
            <option value="manager_chain">{t("approvals.target.manager")}</option>
            <option value="role_holders">{t("approvals.limits.byRole")}</option>
          </SelectControl>
        </label>
        {rule.source === "manager_chain" && (
          <label className="ap-field">
            <span>{t("approvals.limits.fallback")}</span>
            <SelectControl
              value={rule.fallbackRoleId ?? (rule.requireCoverage ? "" : "legacy")}
              onChange={(event) =>
                setRule({ ...rule, requireCoverage: true, fallbackRoleId: event.target.value || undefined })
              }
            >
              {!rule.requireCoverage && (
                <option value="legacy" disabled>
                  {t("approvals.limits.legacy")}
                </option>
              )}
              <option value="">{t("approvals.limits.stop")}</option>
              {roles.map((role) => (
                <option key={role.id} value={role.id}>
                  {role.name}
                </option>
              ))}
            </SelectControl>
          </label>
        )}
        {(fields.length > 1 || !field) && (
          <label className="ap-field">
            <span>{t("approvals.designer.amountField")}</span>
            <SelectControl value={fieldId ?? ""} onChange={(event) => setAmountField(event.target.value)}>
              {!field && (
                <option value="" disabled>
                  {t("approvals.routing.fieldMissing")}
                </option>
              )}
              {fields.map((item) => (
                <option value={item.id} key={item.id}>
                  {item.label}
                </option>
              ))}
            </SelectControl>
          </label>
        )}
      </div>
      {!field ? (
        <p className="ap-help">{t("approvals.routing.fieldMissing")}</p>
      ) : (
        <>
          {fields.length === 1 && (
            <small className="ap-muted">{t("approvals.author.basis", { field: field.label, currency })}</small>
          )}
          {limits && (
            <div className="ap-effective">
              <div className="ap-step-head">
                <strong>
                  {t(
                    changes.length || result?.previousPreviews
                      ? "approvals.limits.after"
                      : "approvals.limits.effective",
                  )}
                </strong>
                {admin && result?.canManageLimits && (
                  <Button variant="text" size="sm" href={admin + "/limits"} target="_blank" rel="noopener">
                    {t("approvals.limits.manage")}
                  </Button>
                )}
              </div>
              {applicable?.length ? (
                <ul>
                  {applicable.map((item) => (
                    <li key={item.roleId}>
                      <span>
                        {item.roleName}
                        <small className="ap-holders">
                          {item.holders.join(" · ") || t("approvals.limits.noHolder")}
                        </small>
                      </span>
                      <strong>{displayMoney(item.approvalLimit.amount, item.approvalLimit.currency)}</strong>
                      <small>
                        {t(item.source === "template" ? "approvals.limits.template" : "approvals.limits.generalLimit")}
                      </small>
                    </li>
                  ))}
                </ul>
              ) : (
                <p className="ap-muted">{t(limits.length ? "approvals.limits.noHolder" : "approvals.limits.empty")}</p>
              )}
              {result?.canManageLimits && (
                <DraftLimits
                  changes={changes}
                  setChanges={setChanges}
                  limits={limits}
                  currency={currency}
                  roles={roles.filter(
                    (role) => rule.source !== "role_holders" || !rule.roleIds?.length || rule.roleIds.includes(role.id),
                  )}
                />
              )}
            </div>
          )}
          <div className="ap-row">
            <label className="ap-field">
              <span>{t("approvals.limits.sample")}</span>
              <input
                type="number"
                min={0}
                step="any"
                value={amount}
                onChange={(event) => setAmount(event.target.value)}
              />
            </label>
            {choices.length > 1 ? (
              <label className="ap-field">
                <span>{t("approvals.delegation.currency")}</span>
                <SelectControl value={currency} onChange={(event) => setUnit(event.target.value)}>
                  {choices.map((choice) => (
                    <option key={choice.id} value={choice.label}>
                      {choice.label}
                    </option>
                  ))}
                </SelectControl>
              </label>
            ) : (
              <span>{currency}</span>
            )}
          </div>
          {!!examples.length && (
            <div className="ap-samples">
              <small>{t("approvals.author.examples")}</small>
              {examples.map((value) => (
                <Button
                  key={value}
                  variant="outlined"
                  size="sm"
                  active={ready && Number(amount) === value}
                  aria-pressed={ready && Number(amount) === value}
                  onClick={() => setAmount(String(value))}
                >
                  {displayNumber(value, { maximumFractionDigits: 6 })}
                </Button>
              ))}
            </div>
          )}
          <SampleRequester id={requesterId} onChange={setRequester} />
          <small className="ap-muted">{t("approvals.limits.quickHelp")}</small>
          {busy && <LoadingBar label={t("approvals.author.busy")} />}
          {error && (
            <div role="alert" className="ap-error">
              {error}
              <Button variant="text" size="sm" onClick={() => setRefresh((value) => value + 1)}>
                {t("approvals.definition.retry")}
              </Button>
            </div>
          )}
          {!busy &&
            result?.issues.map((issue, index) => (
              <p key={index} className={issue.severity === "error" ? "ap-error" : "ap-help"}>
                {issue.message}
              </p>
            ))}
          {previous && (
            <details className="ap-before">
              <summary>{t("approvals.limits.before")}</summary>
              <SimulationRoute
                preview={{ ...previous, blockingErrors: previous.blockingErrors.filter((text) => !omitted.has(text)) }}
                departments={departments}
                nodeId={nodeId}
              />
            </details>
          )}
          {previous && <strong>{t("approvals.limits.after")}</strong>}
          {preview && (
            <SimulationRoute
              preview={{
                ...preview,
                blockingErrors: preview.blockingErrors.filter((text) => !omitted.has(text)),
                steps: preview.amount === Number(amount) && preview.amount >= 0 ? preview.steps : [],
              }}
              departments={departments}
              nodeId={nodeId}
            />
          )}
        </>
      )}
    </section>
  );
}
