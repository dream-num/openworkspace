import { useT } from "@open-workspace/client-core/i18n";
import { SelectControl } from "@open-workspace/client-core/ui/Select";
import { approvalAmountRule, flattenChainNodes, normalizeFieldOptions } from "@open-workspace/core/approvals";
import type {
  ApprovalChainNode,
  ApprovalConditionExpr,
  ApprovalConditionOp,
  ApprovalFormField,
  ApprovalTemplateVersionView,
} from "@open-workspace/core/approvals";
import { useState } from "react";

const operators: ApprovalConditionOp[] = ["eq", "neq", "gt", "gte", "lt", "lte", "contains", "in"];

type RecordValue = Extract<ApprovalConditionExpr, { kind: "leaf" }>;

export function conditionFields(nodes: ApprovalChainNode[]): string[] {
  const fields = new Set<string>();
  function collect(expr: ApprovalConditionExpr) {
    if (expr.kind === "leaf") fields.add(expr.field);
    else if (expr.kind === "not") collect(expr.condition);
    else expr.conditions.forEach(collect);
  }
  function visit(path: ApprovalChainNode[]) {
    for (const node of path) {
      if (node.kind !== "branch") continue;
      for (const branch of node.branches) {
        collect(branch.when);
        visit(branch.steps);
      }
      visit(node.defaultSteps);
    }
  }
  visit(nodes);
  return [...fields];
}

export function incompleteRoute(nodes: ApprovalChainNode[], fields: ApprovalFormField[], hasAmount: boolean): boolean {
  function incomplete(expr: ApprovalConditionExpr): boolean {
    if (expr.kind === "not") return incomplete(expr.condition);
    if (expr.kind !== "leaf") return !expr.conditions.length || expr.conditions.some(incomplete);
    return (
      (!expr.field.startsWith("$") && !fields.some((field) => field.id === expr.field)) ||
      expr.value === undefined ||
      String(expr.value).trim() === ""
    );
  }
  return nodes.some((node) => {
    if (node.kind === "branch")
      return (
        !node.branches.length ||
        node.branches.some(
          (branch) =>
            incomplete(branch.when) || !branch.steps.length || incompleteRoute(branch.steps, fields, hasAmount),
        ) ||
        incompleteRoute(node.defaultSteps, fields, hasAmount)
      );
    const target = node.target;
    if (approvalAmountRule(target)?.requireCoverage && !hasAmount) return true;
    return (
      !node.label.trim() ||
      (target.kind === "users" && !target.userIds.length) ||
      (target.kind === "group" && !target.groupId) ||
      (target.kind === "department_heads" && target.departmentIds.length < 2)
    );
  });
}

function numeric(field?: ApprovalFormField) {
  return field && ["currency", "number", "rating", "linear_scale"].includes(field.type);
}

export function Condition({
  expr,
  fields,
  change,
}: {
  expr: ApprovalConditionExpr;
  fields: ApprovalFormField[];
  change: (expr: ApprovalConditionExpr) => void;
}) {
  const t = useT();
  function blank(): RecordValue {
    return { kind: "leaf", field: fields[0]?.id ?? "", op: "eq", value: "" };
  }
  if (expr.kind === "not")
    return (
      <fieldset>
        <legend>{t("approvals.routing.not")}</legend>
        <Condition expr={expr.condition} fields={fields} change={(condition) => change({ ...expr, condition })} />
        <button type="button" onClick={() => change(expr.condition)}>
          {t("approvals.author.include")}
        </button>
      </fieldset>
    );
  if (expr.kind !== "leaf")
    return (
      <fieldset className="ap-predicates">
        <legend>{t("approvals.author.group")}</legend>
        <SelectControl
          aria-label={t("approvals.author.group")}
          value={expr.kind}
          onChange={(event) => change({ ...expr, kind: event.target.value === "and" ? "and" : "or" })}
        >
          {["and", "or"].map((kind) => (
            <option key={kind} value={kind}>
              {t(`approvals.routing.${kind}`)}
            </option>
          ))}
        </SelectControl>
        {expr.conditions.map((child, index) => (
          <div key={index}>
            <Condition
              expr={child}
              fields={fields}
              change={(next) =>
                change({ ...expr, conditions: expr.conditions.map((item, i) => (index === i ? next : item)) })
              }
            />
            <button
              type="button"
              onClick={() => {
                const rest = expr.conditions.filter((_, i) => i !== index);
                change(rest.length > 1 ? { ...expr, conditions: rest } : (rest[0] ?? blank()));
              }}
            >
              {t("approvals.action.remove")}
            </button>
          </div>
        ))}
        <button type="button" onClick={() => change({ ...expr, conditions: [...expr.conditions, blank()] })}>
          {t("approvals.author.addCondition")}
        </button>
      </fieldset>
    );

  const selected = fields.find((item) => item.id === expr.field);
  const choices = normalizeFieldOptions(selected?.options);
  const options = operators.filter(
    (op) =>
      op === expr.op ||
      !selected ||
      (["gt", "gte", "lt", "lte"].includes(op) ? numeric(selected) : op !== "contains" || !numeric(selected)),
  );
  function update(raw: string, condition: RecordValue) {
    const value =
      condition.op === "in"
        ? raw.split(",").map((text) => text.trim())
        : numeric(selected) && raw !== "" && Number.isFinite(Number(raw))
          ? Number(raw)
          : raw;
    change({ ...condition, value });
  }
  return (
    <>
      <div className="ap-condition">
        <strong>{t("approvals.routing.if")}</strong>
        <SelectControl
          aria-label={t("approvals.designer.condField")}
          value={expr.field}
          onChange={(event) => change({ ...expr, field: event.target.value, op: "eq", value: "" })}
        >
          {!selected && (
            <option value={expr.field}>
              {expr.field.startsWith("$") ? expr.field : t("approvals.routing.fieldMissing")}
            </option>
          )}
          {fields.map((field) => (
            <option key={field.id} value={field.id}>
              {field.label}
            </option>
          ))}
        </SelectControl>
        <SelectControl
          aria-label={t("approvals.designer.condOp")}
          value={expr.op}
          onChange={(event) =>
            update(String(expr.value ?? ""), { ...expr, op: event.target.value as ApprovalConditionOp })
          }
        >
          {options.map((op) => (
            <option key={op} value={op}>
              {t(`approvals.routing.${op}`)}
            </option>
          ))}
        </SelectControl>
        {choices?.length && (expr.op === "eq" || expr.op === "neq") ? (
          <SelectControl
            aria-label={t("approvals.designer.condValue")}
            value={String(expr.value ?? "")}
            onChange={(event) => update(event.target.value, expr)}
          >
            <option value="">{t("approvals.designer.condValue")}</option>
            {expr.value && !choices.some((item) => item.label === expr.value) ? (
              <option>{String(expr.value)}</option>
            ) : null}
            {choices.map((item) => (
              <option key={item.id} value={item.label}>
                {item.label}
              </option>
            ))}
          </SelectControl>
        ) : (
          <input
            aria-label={t("approvals.designer.condValue")}
            type={numeric(selected) && expr.op !== "in" ? "number" : "text"}
            value={String(expr.value ?? "")}
            onChange={(event) => update(event.target.value, expr)}
          />
        )}
      </div>
      <div className="ap-row">
        <button type="button" onClick={() => change({ kind: "and", conditions: [expr, blank()] })}>
          {t("approvals.author.addCondition")}
        </button>
        <button type="button" onClick={() => change({ kind: "not", condition: expr })}>
          {t("approvals.routing.not")}
        </button>
      </div>
    </>
  );
}

export function RouteTest({ nodes, fields }: { nodes: ApprovalChainNode[]; fields: ApprovalFormField[] }) {
  const t = useT();
  const [values, setValues] = useState<Record<string, string>>({});
  const ids = conditionFields(nodes);
  const route = flattenChainNodes(nodes, values, values);
  return (
    <details className="ap-simulation">
      <summary>{t("approvals.routing.test")}</summary>
      <p className="ap-muted">{t("approvals.routing.sample")}</p>
      <div className="ap-row">
        {ids.map((id) => {
          const field = fields.find((item) => item.id === id);
          return (
            <label key={id} className="ap-field">
              <span>{field?.label ?? id}</span>
              <input
                type={numeric(field) ? "number" : "text"}
                value={values[id] ?? ""}
                onChange={(event) => setValues({ ...values, [id]: event.target.value })}
              />
            </label>
          );
        })}
      </div>
      <ol aria-live="polite">
        {route.map((step) => (
          <li key={step.id}>
            <strong>{step.label}</strong> ·{" "}
            {t(approvalAmountRule(step.target) ? "approvals.target.amount" : `approvals.target.${step.target.kind}`)}
          </li>
        ))}
      </ol>
      {!route.length && (
        <p>
          <output>{t("approvals.routing.empty")}</output>
        </p>
      )}
    </details>
  );
}

type Comparison = Pick<
  ApprovalTemplateVersionView,
  "name" | "description" | "formSchema" | "chainSpec" | "specialCases" | "submitterAudience" | "departmentOverrides"
>;
export function VersionCompare({ versions, draft }: { versions: ApprovalTemplateVersionView[]; draft: Comparison }) {
  const t = useT();
  const [id, select] = useState("");
  const base = versions.find((item) => item.id === id) ?? versions[0];
  const changes: string[] = [];
  // PostgreSQL can return object keys in a different order. Only array order is meaningful here.
  function comparable(_key: string, value: unknown) {
    if (!value || typeof value !== "object" || Array.isArray(value)) return value;
    return Object.fromEntries(Object.entries(value).sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0)));
  }
  const different = (a: unknown, b: unknown) => JSON.stringify(a, comparable) !== JSON.stringify(b, comparable);
  function compare(
    previous: { id: string; label?: string }[],
    current: { id: string; label?: string }[],
    title: string,
  ) {
    for (const row of previous) {
      if (!current.some((next) => next.id === row.id))
        changes.push(
          title + " · " + (row.label || t("approvals.designer.branchTitle")) + " · " + t("approvals.routing.deleted"),
        );
    }
    current.forEach((row, i) => {
      const index = previous.findIndex((prior) => prior.id === row.id);
      if (index !== i || different(row, previous[index])) {
        changes.push(
          title +
            " · " +
            (row.label || t("approvals.designer.branchTitle")) +
            " · " +
            t(index < 0 ? "approvals.routing.added" : "approvals.routing.modified"),
        );
      }
    });
  }
  compare(base.formSchema.fields, draft.formSchema.fields, t("approvals.designer.formFields"));
  compare(base.chainSpec.nodes, draft.chainSpec.nodes, t("approvals.designer.nav.chain"));
  const sections = {
    name: "approvals.designer.name",
    description: "approvals.designer.description",
    specialCases: "approvals.designer.specialCasesHeading",
    submitterAudience: "approvals.routing.who",
    departmentOverrides: "approvals.designer.nav.chain",
  };
  for (const key of Object.keys(sections) as (keyof typeof sections)[]) {
    if (different(base[key], draft[key])) changes.push(t(sections[key]));
  }
  if (different({ ...base.formSchema, fields: [] }, { ...draft.formSchema, fields: [] }))
    changes.push(t("approvals.designer.formFields"));
  if (different({ ...base.chainSpec, nodes: [] }, { ...draft.chainSpec, nodes: [] }))
    changes.push(t("approvals.designer.nav.chain"));
  return (
    <>
      <label className="ap-field">
        <span>{t("approvals.routing.compare")}</span>
        <SelectControl value={base.id} onChange={(event) => select(event.target.value)}>
          {versions.map((item) => (
            <option key={item.id} value={item.id}>
              {t("approvals.versionBadge", { version: item.versionNumber })} · {item.name}
            </option>
          ))}
        </SelectControl>
      </label>
      {changes.length ? (
        <ul>
          {changes.map((change, i) => (
            <li key={i}>{change}</li>
          ))}
        </ul>
      ) : (
        <p className="ap-muted">{t("approvals.routing.same")}</p>
      )}
    </>
  );
}
