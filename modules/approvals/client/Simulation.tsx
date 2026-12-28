import { useT } from "@open-workspace/client-core/i18n";
import { displayMoney } from "@open-workspace/client-core/localization";
import { PeoplePicker } from "@open-workspace/client-core/people/PeoplePicker";
import { PersonChip } from "@open-workspace/client-core/people/PersonCard";
import { Button } from "@open-workspace/client-core/ui/Button";
import type { ApprovalRoutePreview } from "@open-workspace/core/approvals";
import type { DepartmentOption } from "./api";

export function SampleRequester({
  id,
  disabled,
  onChange,
}: {
  id?: string;
  disabled?: boolean;
  onChange: (id?: string) => void;
}) {
  const t = useT();
  return (
    <div className="ap-field">
      <span>{t("approvals.author.as")}</span>
      {id ? (
        <div className="ap-row">
          <PersonChip id={id} />
          <Button disabled={disabled} variant="text" onClick={() => onChange()}>
            {t("approvals.author.me")}
          </Button>
        </div>
      ) : (
        <PeoplePicker
          disabled={disabled}
          kinds={["person"]}
          label={t("approvals.author.as")}
          placeholder={t("approvals.author.me")}
          onPick={(entry) => onChange(entry.id)}
        />
      )}
    </div>
  );
}

export function SimulationRoute({
  preview,
  departments,
  nodeId,
}: {
  preview: ApprovalRoutePreview;
  departments: DepartmentOption[];
  nodeId?: string;
}) {
  const t = useT();
  const { steps, blockingErrors, warnings, appliedOverrideDepartmentId, copyTo } = preview;
  return (
    <section
      className="ap-simulation"
      aria-live="polite"
      ref={(el) => {
        if (el && !nodeId) el.scrollIntoView({ block: "nearest" });
      }}
    >
      <strong>{t(blockingErrors.length ? "approvals.author.needs" : "approvals.author.route")}</strong>
      {appliedOverrideDepartmentId && (
        <small>
          {t("approvals.author.overrideApplied", {
            name:
              departments.find((d) => d.id === appliedOverrideDepartmentId)?.displayPath ??
              t("workspace.departments.unavailable"),
          })}
        </small>
      )}
      {blockingErrors.map((text, i) => (
        <p key={i} className="ap-error">
          {text}
        </p>
      ))}
      {warnings.map((text, i) => (
        <p key={i} className="ap-help">
          {text}
        </p>
      ))}
      {nodeId && !blockingErrors.length && !steps.some((step) => step.baseStepSpecId === nodeId) && (
        <p className="ap-help">{t("approvals.limits.notReached")}</p>
      )}
      <ol className="ap-route-summary">
        {steps.map((step, i) => {
          const role = step.approvers.find((person) => person.limitSource);
          const compact = nodeId && step.limitCovered !== undefined && !step.skippedReason && !step.fallback;
          return (
            <li key={i}>
              <div className="ap-row">
                <span className="ap-pill">{t("approvals.routing.count", { index: i + 1 })}</span>
                {compact ? (
                  <strong>{t(step.limitCovered ? "approvals.limits.covered" : "approvals.limits.below")}</strong>
                ) : (
                  <>
                    <strong>{step.label}</strong>
                    <small>
                      {t(step.skippedReason ? "approvals.stepStatus.skipped" : `approvals.mode.${step.mode}`)}
                    </small>
                  </>
                )}
              </div>
              {step.skippedReason && <small>{step.skippedReason}</small>}
              {step.autoPassCandidate && <small>{t("approvals.preview.autoPassHint")}</small>}
              <div className="ap-row">
                {step.approvers.map((person) => (
                  <span key={person.userId}>
                    <PersonChip id={person.userId} name={person.name} />
                    {person.delegatedFromName && <small>← {person.delegatedFromName}</small>}
                  </span>
                ))}
              </div>
              {compact && role?.approvalLimit && (
                <small>
                  {role.roleName} · {displayMoney(role.approvalLimit.amount, role.approvalLimit.currency)} ·{" "}
                  {t(role.limitSource === "template" ? "approvals.limits.template" : "approvals.limits.generalLimit")}
                </small>
              )}
              {(!compact || !role) && step.notes?.map((note, n) => <small key={n}>{note}</small>)}
            </li>
          );
        })}
      </ol>
      {!!copyTo.length && (
        <div className="ap-row">
          <strong>{t("approvals.preview.copyToList")}</strong>
          {copyTo.map((person) => (
            <PersonChip key={person.userId} id={person.userId} name={person.name} />
          ))}
        </div>
      )}
    </section>
  );
}
