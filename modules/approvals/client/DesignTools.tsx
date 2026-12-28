import { useT } from "@open-workspace/client-core/i18n";
import { displayMoney } from "@open-workspace/client-core/localization";
import { PersonChip } from "@open-workspace/client-core/people/PersonCard";
import { errorText } from "@open-workspace/client-core/shell";
import { Button } from "@open-workspace/client-core/ui/Button";
import { Dialog } from "@open-workspace/client-core/ui/Dialog";
import { Check, Play, Sparkles } from "@open-workspace/client-core/ui/icons";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { approvalAmountRule, approvalFormFieldsOf, normalizeSpecialCases } from "@open-workspace/core/approvals";
import type {
  ApprovalConditionExpr,
  ApprovalChainNode,
  ApprovalDesignInput,
  ApprovalDesignReview,
  ApprovalDesign,
} from "@open-workspace/core/approvals";
import { useEffect, useState } from "react";
import { approvalsApi } from "./api";
import type { DepartmentOption, OrgRoleOption } from "./api";
import { FormFieldsInput } from "./FormFieldsInput";
import { SampleRequester, SimulationRoute } from "./Simulation";

export type Tool = "assistant" | "simulation" | "review";
interface Props {
  tool: Tool;
  input: ApprovalDesignInput & { design: ApprovalDesign };
  slug: string;
  close: () => void;
  apply: (design: ApprovalDesign) => void;
  publish: (review: ApprovalDesignReview) => void;
  undoLimit?: (changes: NonNullable<ApprovalDesignReview["limitChanges"]>) => void;
  stored?: boolean;
  directory: Directory;
}

interface Directory {
  departments: DepartmentOption[];
  groups: { id: string; name: string }[];
  roles: OrgRoleOption[];
}

function Summary({ design, directory }: { design: ApprovalDesign; directory: Directory }) {
  const t = useT();
  const fields = approvalFormFieldsOf(design.formSchema);
  function condition(expr: ApprovalConditionExpr): string {
    if (expr.kind === "leaf")
      return t("approvals.author.match", {
        field: fields.find((f) => f.id === expr.field)?.label ?? expr.field,
        op: t(`approvals.routing.${expr.op}`),
        value: String(expr.value ?? ""),
      });
    return (
      t(`approvals.routing.${expr.kind}`) +
      " (" +
      (expr.kind === "not" ? condition(expr.condition) : expr.conditions.map(condition).join(" · ")) +
      ")"
    );
  }
  function department(id: string) {
    const item = directory.departments.find((d) => d.id === id);
    return item?.displayPath || item?.name || t("approvals.routing.fieldMissing");
  }
  function route(nodes: ApprovalChainNode[]) {
    return (
      <ol className="ap-route-summary">
        {nodes.map((node) => {
          if (node.kind === "branch")
            return (
              <li key={node.id}>
                <strong>{node.label || t("approvals.designer.branchTitle")}</strong>
                {node.branches.map((b) => (
                  <div key={b.id}>
                    <small>{condition(b.when)}</small>
                    {route(b.steps)}
                  </div>
                ))}
                <small>
                  {t("approvals.routing.otherwise")} · {!node.defaultSteps?.length && t("approvals.routing.skip")}
                </small>
                {!!node.defaultSteps?.length && route(node.defaultSteps)}
              </li>
            );
          const target = node.target;
          const stop = target.kind === "manager_chain" && target.stopRule;
          const amountRule = approvalAmountRule(target);
          return (
            <li key={node.id}>
              <strong>{node.label}</strong>
              <small>
                {t(amountRule ? "approvals.target.amount" : `approvals.target.${target.kind}`)} ·{" "}
                {t(`approvals.mode.${node.mode}`)}
              </small>
              {target.kind === "users" && (
                <div className="ap-row">
                  {target.userIds?.map((id) => (
                    <PersonChip key={id} id={id} />
                  ))}
                </div>
              )}
              {target.kind === "department_heads" && target.departmentIds?.map(department).join(" · ")}
              {target.kind === "department_head" &&
                (target.departmentId ? department(target.departmentId) : t("approvals.author.requesterDept"))}
              {target.kind === "role" && directory.roles.find((r) => r.id === target.roleId)?.name}
              {target.kind === "group" && directory.groups.find((g) => g.id === target.groupId)?.name}
              {target.kind === "manager" && t("approvals.author.level", { level: target.level || 1 })}
              {amountRule?.source === "manager_chain" && (
                <small>
                  {t("approvals.limits.fallback")} ·{" "}
                  {amountRule.fallbackRoleId
                    ? directory.roles.find((role) => role.id === amountRule.fallbackRoleId)?.name
                    : t(amountRule.requireCoverage ? "approvals.limits.stop" : "approvals.limits.legacy")}
                </small>
              )}
              {amountRule ? (
                <small>
                  {t(amountRule.source === "role_holders" ? "approvals.limits.byRole" : "approvals.target.manager")} ·{" "}
                  {fields.find((field) => field.id === design.formSchema.amountFieldId)?.label ??
                    design.formSchema.amountFieldId}
                </small>
              ) : (
                stop && (
                  <small>
                    {t(`approvals.author.${stop.kind}`)}{" "}
                    {stop.kind === "levels"
                      ? stop.maxLevels
                      : stop.kind === "until_department_level"
                        ? stop.targetDepth
                        : stop.kind === "until_title_or_role"
                          ? (stop.title ?? directory.roles.find((r) => r.id === stop.roleId)?.name)
                          : stop.currency}
                  </small>
                )
              )}
            </li>
          );
        })}
      </ol>
    );
  }
  const rules = normalizeSpecialCases(design.specialCases);
  return (
    <>
      {route(design.chainSpec.nodes)}
      <details className="ap-review-rules">
        <summary>{t("approvals.author.details")}</summary>
        <ul>
          {fields.map((field) => (
            <li key={field.id}>
              {field.label}
              {field.required && <span className="ap-pill">{t("approvals.designer.required")}</span>}
            </li>
          ))}
        </ul>
        <p>
          {t("approvals.author.schedule", {
            reminder: rules.timeouts.remindAfterHours,
            escalation: rules.timeouts.escalateAfterHours,
          })}
        </p>
        <p>{t(rules.awayDelegate.enabled ? "approvals.author.awayOn" : "approvals.author.awayOff")}</p>
        {design.departmentOverrides?.map((item) => (
          <div key={item.departmentId}>
            <strong>{department(item.departmentId)}</strong>
            {item.chainSpec && route(item.chainSpec.nodes)}
          </div>
        ))}
      </details>
    </>
  );
}

export function DesignTools({ tool, input, slug, close, apply, publish, stored, directory, undoLimit }: Props) {
  const t = useT();
  const [result, setResult] = useState<ApprovalDesignReview>();
  const [goal, setGoal] = useState("");
  const [values, setValues] = useState<Record<string, unknown>>({});
  const [requesterId, setRequester] = useState<string>();
  const [busy, setBusy] = useState(tool !== "assistant");
  const [error, setError] = useState("");
  const [tested, setTested] = useState(false);
  const simulate = tool === "simulation";
  const assistant = tool === "assistant";
  useEffect(() => {
    if (assistant) return;
    let live = true;
    void approvalsApi
      .reviewDesign(stored ? { id: input.id, expectedRevision: input.expectedRevision } : input)
      .then((data) => {
        if (live) setResult(data);
      })
      .catch((reason) => {
        if (live) setError(errorText(reason));
      })
      .finally(() => {
        if (live) setBusy(false);
      });
    return () => {
      live = false;
    };
  }, [input, assistant]);

  async function run() {
    if (busy) return;
    setBusy(true);
    setError("");
    setTested(false);
    if (assistant) setResult(undefined);
    try {
      const response = simulate
        ? await approvalsApi.simulateDesign({ ...input, requesterId, samples: [values] })
        : await approvalsApi.planDesign({ ...input, goal: goal.trim() });
      setResult(response);
      setTested(simulate);
    } catch (reason) {
      setError(errorText(reason));
    } finally {
      setBusy(false);
    }
  }
  const preview = tested ? result?.previews?.[0] : undefined;
  const blocked =
    !result ||
    result.issues.some((issue) => issue.severity === "error" && !(simulate && issue.code === "requester")) ||
    !!result.questions?.length;
  const accept = assistant && result && !blocked && result.changes.length > 0;
  function sample(next: Record<string, unknown>) {
    setValues(next);
    setTested(false);
  }

  return (
    <Dialog
      open
      className="ap-author-dialog"
      title={t(`approvals.author.${tool}`)}
      closeLabel={t("approvals.action.close")}
      onOpenChange={(open) => {
        if (!open) close();
      }}
      actions={
        <>
          <Button variant="text" onClick={close}>
            {t("approvals.action.cancel")}
          </Button>
          {tool === "review" ? (
            <Button variant="filled" icon={Check} disabled={busy || blocked} onClick={() => result && publish(result)}>
              {t("approvals.author.publish")}
            </Button>
          ) : accept ? (
            <Button variant="filled" icon={Check} onClick={() => apply(result.design)}>
              {t("approvals.author.apply")}
            </Button>
          ) : (
            <Button
              variant="filled"
              icon={simulate ? Play : Sparkles}
              disabled={busy || (assistant ? !goal.trim() : blocked)}
              onClick={run}
            >
              {t(assistant ? "approvals.author.generate" : tested ? "approvals.author.again" : "approvals.author.run")}
            </Button>
          )}
        </>
      }
    >
      {busy && <LoadingBar placement="dialog" label={t("approvals.author.busy")} />}
      {assistant && (
        <>
          <label className="ap-field">
            <span>{t("approvals.author.goal")}</span>
            <textarea
              rows={4}
              value={goal}
              disabled={busy}
              placeholder={t("approvals.author.prompt")}
              onChange={(e) => {
                setGoal(e.target.value);
                setResult(undefined);
                setError("");
              }}
            />
          </label>
          <p className="ap-muted">{t("approvals.author.notice")}</p>
        </>
      )}
      {error && (
        <p role="alert" className="ap-error">
          {error}
        </p>
      )}
      {result?.questions?.map((question, index) => (
        <p key={index} className="ap-help">
          {question}
        </p>
      ))}
      {!result?.questions?.length && !!result?.issues.length && (
        <section>
          <strong>{t("approvals.author.needs")}</strong>
          {result.issues.map((issue, i) => (
            <p key={i} className={issue.severity === "error" ? "ap-error" : "ap-help"}>
              {issue.nodeId && (
                <strong>
                  {input.design.chainSpec.nodes.find((n) => n.id === issue.nodeId)?.label ?? issue.nodeId} ·{" "}
                </strong>
              )}
              {issue.message}
            </p>
          ))}
        </section>
      )}
      {simulate && result && (
        <>
          <p className="ap-help">{t("approvals.author.testHelp")}</p>
          <SampleRequester
            id={requesterId}
            disabled={busy}
            onChange={(id) => {
              setRequester(id);
              setTested(false);
            }}
          />
          {result.samples.length > 0 && (
            <div className="ap-samples">
              <small>{t("approvals.author.examples")}</small>
              {result.samples.map((entry, i) => {
                const [id, value] = Object.entries(entry)[0];
                return (
                  <Button
                    key={i}
                    size="sm"
                    variant="outlined"
                    active={values[id] === value}
                    aria-pressed={values[id] === value}
                    disabled={busy}
                    onClick={() => sample({ ...values, ...entry })}
                  >
                    {approvalFormFieldsOf(input.design.formSchema).find((f) => f.id === id)?.label ?? id} ·{" "}
                    {String(value)}
                  </Button>
                );
              })}
            </div>
          )}
          <FormFieldsInput
            schema={input.design.formSchema}
            templateSlug={slug}
            values={values}
            onChange={sample}
            fieldErrors={preview?.fieldErrors}
            submitted={!!preview}
            disabled={busy}
          />
          {preview && result.previousPreviews?.[0] && (
            <>
              <strong>{t("approvals.limits.before")}</strong>
              <SimulationRoute preview={result.previousPreviews[0]} departments={directory.departments} />
              <strong>{t("approvals.limits.after")}</strong>
            </>
          )}
          {preview && <SimulationRoute preview={preview} departments={directory.departments} />}
        </>
      )}
      {!simulate && result && !result.questions?.length && (
        <>
          <h3>{result.design.name}</h3>
          {!!result.limitChanges?.length && (
            <section>
              <strong>{t("approvals.limits.after")}</strong>
              {result.limitChanges.map((item) => (
                <div key={item.roleId} className="ap-row">
                  {directory.roles.find((r) => r.id === item.roleId)?.name ?? item.roleId} ·{" "}
                  {item.approvalLimit
                    ? displayMoney(item.approvalLimit.amount, item.approvalLimit.currency)
                    : t("approvals.limits.generalLimit")}
                  {tool === "review" && undoLimit && (
                    <Button
                      variant="text"
                      size="sm"
                      onClick={() => {
                        undoLimit(result.limitChanges!.filter((other) => other !== item));
                        close();
                      }}
                    >
                      {t("approvals.author.undo")}
                    </Button>
                  )}
                </div>
              ))}
            </section>
          )}
          {result.limitChecks?.map(({ nodeId, label, maximum }) => (
            <p key={nodeId}>
              <strong>{label} · </strong>
              {t("approvals.limits.ceiling", { amount: displayMoney(maximum.amount, maximum.currency) })}
            </p>
          ))}
          {result.changes.length > 0 ? (
            <div className="ap-row">
              <strong>{t("approvals.author.changed")}</strong>
              {result.changes.map((key) => (
                <span className="ap-pill" key={key}>
                  {t(`approvals.author.section.${key}`)}
                </span>
              ))}
            </div>
          ) : (
            assistant && <p>{t("approvals.author.empty")}</p>
          )}
          <Summary design={result.design} directory={directory} />
          {tool === "review" && (
            <p className="ap-help">
              {result.activeVersion
                ? t("approvals.author.version", { version: result.activeVersion })
                : t("approvals.author.unpublished")}
            </p>
          )}
        </>
      )}
    </Dialog>
  );
}
