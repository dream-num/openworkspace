import { useT } from "@open-workspace/client-core/i18n";
import { errorText } from "@open-workspace/client-core/shell";
import { Button } from "@open-workspace/client-core/ui/Button";
import { SelectControl } from "@open-workspace/client-core/ui/Select";
import { TextField } from "@open-workspace/client-core/ui/TextField";
import type { DeliverabilityReport } from "@open-workspace/mail-contracts";
import { useState } from "react";
import { mailApi } from "./api";
import { detectMailBrand } from "./provider-brands";

/** DNS is managed outside the workspace. A matching result still needs an inbox check. */
export function MailCutover({ domains }: { domains: string[] }) {
  const t = useT();
  const [selected, setSelected] = useState("");
  const domain = domains.includes(selected) ? selected : domains[0];
  const [host, setHost] = useState("");
  const [report, setReport] = useState<DeliverabilityReport>();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const mx = report?.domain === domain ? report?.checks.find((check) => check.id === "mx") : undefined;
  const ses =
    detectMailBrand({ host }) === "aws-ses" ||
    mx?.observed?.some((record) => detectMailBrand({ host: record.split(/\s+/).pop() }) === "aws-ses");
  async function check() {
    if (!domain || busy || !host.trim()) return;
    setBusy(true);
    setReport(undefined);
    setError("");
    try {
      setReport(await mailApi.deliverabilityCheck({ domain, mailHost: host.trim() }));
    } catch (failure) {
      setError(errorText(failure));
    } finally {
      setBusy(false);
    }
  }
  if (!domain) return null;
  return (
    <section className="ml-service ml-setup-stack" aria-label={t("mail.services.cutover")}>
      <strong>{t("mail.services.cutover")}</strong>
      <p>{t("mail.services.cutoverHint")}</p>
      <div className="ad-actions">
        <label className="ad-field">
          {t("mail.admin.deliverability.domainSelect")}
          <SelectControl
            className="ad-input"
            value={domain}
            disabled={busy}
            onChange={(event) => {
              setSelected(event.target.value);
              setHost("");
              setReport(undefined);
              setError("");
            }}
          >
            {domains.map((name) => (
              <option key={name} value={name}>
                {name}
              </option>
            ))}
          </SelectControl>
        </label>
        <label className="ad-field">
          {t("mail.services.target")}
          <TextField
            className="ad-input"
            dir="ltr"
            value={host}
            disabled={busy}
            onChange={(event) => {
              setHost(event.target.value);
              setReport(undefined);
              setError("");
            }}
          />
        </label>
        <Button variant="outlined" disabled={busy || !host.trim()} onClick={() => void check()}>
          {t(busy ? "mail.admin.deliverability.checking" : "mail.services.check")}
        </Button>
      </div>
      {ses && <p>{t("mail.services.sesReceive")}</p>}
      {error && (
        <p className="ad-error" role="alert">
          {error}
        </p>
      )}
      {mx && (
        // oxlint-disable-next-line jsx-a11y/prefer-tag-over-role -- The DNS result announces the observed records and guidance in separate paragraphs.
        <div role="status">
          <p>{t("mail.services.observed", { records: mx.observed?.join(", ") || t("mail.admin.none") })}</p>
          <p>
            {t(
              mx.status !== "pass"
                ? "mail.services.mismatch"
                : report?.domainVerified && report.onMailServer
                  ? "mail.services.match"
                  : "mail.setup.checkDomain",
            )}
          </p>
          <Button href="#/admin/p/mail.settings/delivery">{t("mail.admin.tabs.delivery")}</Button>
        </div>
      )}
    </section>
  );
}
