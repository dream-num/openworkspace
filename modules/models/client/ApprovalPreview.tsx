import { callCapability } from "@open-workspace/client-core/capabilities";
import { useLocale, useT } from "@open-workspace/client-core/i18n";
import { PersonChip } from "@open-workspace/client-core/people/PersonCard";
import { ArrowRight, ChevronRight, ExternalLink, ShieldCheck } from "@open-workspace/client-core/ui/icons";
import type { ApprovalTemplateVersionView } from "@open-workspace/core/approvals";
import { useEffect, useState } from "react";

interface Reviewer {
  userId: string;
  name: string;
}
interface Preview {
  templateVersion: number;
  policyCheck?: { beforeEverySubmission: boolean };
  cases: {
    formValues: Record<string, unknown>;
    steps: { mode: string; reviewers: Reviewer[] }[];
    copies: Reviewer[];
    warnings: string[];
  }[];
}

interface Route {
  templateId: string;
  field: string;
  bands: { upper: number; when?: Record<string, string> }[];
}

export function ApprovalPreview({ payload }: { payload: Record<string, unknown> }) {
  const t = useT();
  const locale = useLocale();
  const preview = payload.preview as Preview | undefined;
  const route = payload.approvalRoute as Route;
  const id = route.templateId;
  const version = preview?.templateVersion;
  const [schema, setSchema] = useState<ApprovalTemplateVersionView>();
  // Resolve labels only while this proposal is open. A newer draft can give a field a different meaning.
  useEffect(() => {
    if (!id || !version) return;
    let live = true;
    void callCapability<{ versions: ApprovalTemplateVersionView[] }>("approvals.template.get", { id })
      .then((result) => {
        if (live) setSchema(result.versions.find((v) => v.versionNumber === version && v.templateId === id));
      })
      .catch(() => {
        /* Submitters without template access see the original field identifiers. */
      });
    return () => {
      live = false;
    };
  }, [id, version]);

  if (!preview?.cases?.length) return <p className="md-caution">{t("models.assets.review")}</p>;
  const fields = schema?.templateId === id && schema.versionNumber === version ? schema.formSchema.fields : [];
  const label = (name: string) => fields.find((field) => field.id === name)?.label || name;
  const number = new Intl.NumberFormat(locale, { maximumSignificantDigits: 17 });
  function conditions(index: number) {
    const band = route.bands[index];
    const rows = Object.entries(band.when ?? {}).map(([name, value]) => label(name) + " = " + value);
    const lower = route.bands[index - 1]?.upper;
    if (lower !== undefined && lower !== Number.MAX_SAFE_INTEGER)
      rows.push(label(route.field) + " > " + number.format(lower));
    if (band.upper !== Number.MAX_SAFE_INTEGER) rows.push(label(route.field) + " ≤ " + number.format(band.upper));
    return rows;
  }
  return (
    <>
      <div className="md-preview-heading">
        <strong>{t("models.assets.preview")}</strong>
        <span className="md-caption">v{preview.templateVersion}</span>
      </div>
      <div className="md-routes">
        <div className="md-route md-route-head">
          <span>{t("models.assets.conditions")}</span>
          <span>{t("models.assets.reviewers")}</span>
        </div>
        {preview.cases.map((row, i) => (
          <div className="md-route" key={i}>
            <details>
              <summary>
                <ChevronRight size={18} aria-hidden />
                <span>
                  {conditions(i).map((text, n) => (
                    <bdi key={n}>{text}</bdi>
                  ))}
                </span>
              </summary>
              <span className="md-caption">{t("models.assets.example")}</span>
              {Object.entries(row.formValues).map(([key, value]) => (
                <bdi key={key}>
                  {label(key)} = {String(value)}
                </bdi>
              ))}
            </details>
            <div className="md-path">
              {row.steps.map((step, j) => (
                <span className="md-stage" key={j}>
                  {j > 0 && <ArrowRight size={18} aria-hidden />}
                  <span className="md-people">
                    {step.reviewers.map((person) => (
                      <PersonChip key={person.userId} id={person.userId} name={person.name} />
                    ))}
                    {step.reviewers.length > 1 && (
                      <span className="md-caption">
                        {step.mode === "all" ? t("models.assets.all") : t("models.assets.any")}
                      </span>
                    )}
                  </span>
                </span>
              ))}
              {!!row.copies.length && (
                <span className="md-people">
                  {t("models.assets.cc")}
                  {row.copies.map((person) => (
                    <PersonChip key={person.userId} id={person.userId} name={person.name} />
                  ))}
                </span>
              )}
              {row.warnings.map((message, n) => (
                <p key={n} className="md-caution">
                  {message}
                </p>
              ))}
            </div>
          </div>
        ))}
      </div>
      <div className="md-guard">
        <ShieldCheck size={20} aria-hidden />
        <div>
          {t("models.assets.effects")}
          {preview.policyCheck?.beforeEverySubmission && <p>{t("models.assets.guard")}</p>}
        </div>
      </div>
      {Array.isArray(payload.evidence) && !!payload.evidence.length && (
        <details className="md-evidence">
          <summary>
            <ChevronRight size={18} aria-hidden />
            {t("models.assets.evidence", { count: payload.evidence.length })}
          </summary>
          <div className="md-buttons">
            {payload.evidence.map((request, i) => (
              <a
                key={request}
                href={"#/approvals/" + encodeURIComponent(request)}
                target="_blank"
                rel="noopener noreferrer"
              >
                {t("models.assets.request", { number: i + 1 })}
                <ExternalLink size={16} aria-hidden />
              </a>
            ))}
          </div>
        </details>
      )}
    </>
  );
}
