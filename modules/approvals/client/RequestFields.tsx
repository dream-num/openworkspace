import { FormattedText } from "@open-workspace/client-core/ui/FormattedText";
import { Suspense } from "react";
import { appById } from "@open-workspace/client-core/apps";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { useLocale, useT } from "@open-workspace/client-core/i18n";
import { displayMoney } from "@open-workspace/client-core/localization";
import { starterChoice } from "@open-workspace/core/approval-starters";
import type { ApprovalFormField, ApprovalRequestDetail } from "@open-workspace/core/approvals";

/** Only templates that declare an amount field get a monetary summary. */
export function requestAmount(detail: ApprovalRequestDetail) {
  const schema = detail.formSchema;
  if (!schema?.amountFieldId) return;
  const value = detail.formValues[schema.amountFieldId];
  const currency = schema.currencyFieldId ? detail.formValues[schema.currencyFieldId] : schema.defaultCurrency;
  if (typeof value === "number") return typeof currency === "string" && currency ? displayMoney(value, currency) : String(value);
  if (!value || typeof value !== "object") return;
  const total = "amount" in value ? value.amount : "total" in value ? value.total : undefined;
  const unit = "currency" in value ? value.currency : currency;
  if (typeof total === "number") return typeof unit === "string" && unit ? displayMoney(total, unit) : String(total);
}

export function RequestFields({ detail }: { detail: ApprovalRequestDetail }) {
  const t = useT();
  const locale = useLocale();
  function renderFormValue(field: ApprovalFormField, val: unknown) {
    // An internal request link carries no title or copied content. Opening it checks the reader again.
    if (typeof val === "string" && /^#\/approvals\/[a-f0-9-]{36}$/i.test(val)
      && ["short_answer", "short_text", "paragraph"].includes(field.type)) {
      return <a href={val} target="_blank" rel="noopener noreferrer">{t("approvals.detail.openReference")}</a>;
    }
    if (field.type === "paragraph" && typeof val === "string" && val) return <FormattedText value={val}/>;
    if (typeof val === "string" && detail?.templateSlug && field.type === "single_select") {
      return starterChoice(detail.templateSlug, field, val, locale);
    }
    if (field.type === "file_upload" || field.type === "file") {
      const Materials = appById("approvals")?.approvalMaterials;
      const reference = (fileId: string) => ({ fileId, versionNumber: detail.fieldFileVersions?.[fileId] });
      const files = typeof val === "string" && val ? [reference(val)] : Array.isArray(val)
        ? val.flatMap(item => item?.driveFileId ? [reference(item.driveFileId)] : []) : [];
      if (!files.length || !Materials) return "—";
      return <Suspense fallback={<LoadingBar label={t("approvals.loading")}/>}><Materials files={files} requestIds={[]}/></Suspense>;
    }
    if (field.type === "line_items") {
      const rows = Array.isArray(val)
        ? (val as Record<string, unknown>[])
        : val && typeof val === "object" && "rows" in val && Array.isArray((val as { rows: unknown }).rows)
          ? ((val as { rows: Record<string, unknown>[] }).rows)
          : [];
      const cols = field.lineItemColumns ?? field.columns ?? [];
      if (rows.length > 0 && cols.length > 0) {
        return (
          <div className="ap-table-scroll"><table className="ap-table">
            <thead>
              <tr>
                {cols.map((col) => (
                  <th key={col.id}>{col.label}</th>
                ))}
              </tr>
            </thead>
            <tbody>
              {rows.map((row, idx) => (
                <tr key={idx}>
                  {cols.map((col) => (
                    <td key={col.id}>{row[col.id] === undefined || row[col.id] === null ? "" : String(row[col.id])}</td>
                  ))}
                </tr>
              ))}
            </tbody>
          </table></div>
        );
      }
    }
    if (val && typeof val === "object" && !Array.isArray(val)) {
      if ("amount" in val && "currency" in val) {
        const c = val as { amount: number; currency: string };
        return displayMoney(Number(c.amount), c.currency);
      }
      const entries = Object.entries(val as Record<string, unknown>);
      if (entries.length) {
        return entries.map(([k, v]) => `${k}: ${Array.isArray(v) ? v.join(", ") : String(v)}`).join("; ");
      }
    }
    if (Array.isArray(val)) {
      return val.map((item) => (item && typeof item === "object" && "fileName" in item ? String((item as { fileName: string }).fileName) : String(item))).join(", ");
    }
    if (typeof val === "boolean") return val ? t("approvals.yes") : t("approvals.no");
    return val === undefined || val === null || val === "" ? "—" : String(val);
  }

  return detail.formSchema ? (
    <div className="ap-form">
      {detail.formSchema.fields
        .filter((f) => f.type === "line_items")
        .map((f) => (
          <div key={f.id}>
            <strong>{f.label}</strong>
            {renderFormValue(f, detail.formValues[f.id])}
          </div>
        ))}
      <dl className="ap-dl">
        {detail.formSchema.fields
          .filter((f) => f.type !== "line_items")
          .map((f) => (
            <div key={f.id} style={f.type === "paragraph" ? { gridColumn: "1 / -1" } : undefined}>
              <dt>{f.label}</dt>
              <dd>{renderFormValue(f, detail.formValues[f.id])}</dd>
            </div>
          ))}
      </dl>
    </div>
  ) : (
    <dl className="ap-dl">
      {Object.entries(detail.formValues).map(([k, v]) => (
        <div key={k}>
          <dt>{k}</dt>
          <dd>{typeof v === "object" ? JSON.stringify(v) : String(v)}</dd>
        </div>
      ))}
    </dl>
  );
}
