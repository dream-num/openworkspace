import { callCapability } from "@open-workspace/client-core/capabilities";
import { useT } from "@open-workspace/client-core/i18n";
import { errorText } from "@open-workspace/client-core/shell";
import { Button } from "@open-workspace/client-core/ui/Button";
import { scheduleLoad } from "@open-workspace/client-core/ui/lifecycle";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { SelectControl } from "@open-workspace/client-core/ui/Select";
import { TextField } from "@open-workspace/client-core/ui/TextField";
import type {
  DeliverabilityDnsRecord,
  DeliverabilityReport,
  DeliverabilityStatus,
  DeliverabilityTestSendOutcome,
  MailOverview,
} from "@open-workspace/mail-contracts";
import { useCallback, useEffect, useRef, useState } from "react";
import { mailApi } from "./api";
import "./deliverability.css";

interface OrgDomain {
  domain: string;
  verifiedAt?: number;
}

function statusClass(status: DeliverabilityStatus): string {
  if (status === "fail") return "ad-status refused";
  if (status === "warn") return "ad-status planned";
  return "ad-status";
}

/** Admin › Apps › Mail: Deliverability & DNS live verification, copy-paste DNS records, and outside test send (BP42). */
export function DeliverabilityAdmin({
  overview,
  initialDomain = "",
  initialHost = "",
  compact = false,
  allowSender = false,
}: {
  overview: MailOverview;
  initialDomain?: string;
  initialHost?: string;
  compact?: boolean;
  allowSender?: boolean;
}) {
  const t = useT();
  const relay = compact || overview.gatewayEnabled;
  const recordRequest = useRef(0);
  const [orgDomains, setOrgDomains] = useState<string[] | undefined>(compact ? [] : undefined);
  const [domain, setDomain] = useState(initialDomain);
  const [mailHost, setMailHost] = useState(initialHost);
  const [outboundIp, setOutboundIp] = useState("");
  const [records, setRecords] = useState<DeliverabilityDnsRecord[]>([]);
  const [report, setReport] = useState<DeliverabilityReport>();
  const [checking, setChecking] = useState(false);
  const [loadingRecords, setLoadingRecords] = useState(false);
  const [copiedKey, setCopiedKey] = useState("");
  const [error, setError] = useState("");

  useEffect(() => {
    if (compact) return;
    void callCapability<OrgDomain[]>("organization.domain.list")
      .then((list) => setOrgDomains(list.map((entry) => entry.domain.toLowerCase())))
      .catch(() => setOrgDomains([]));
  }, [compact]);

  const domainOptions = [
    ...new Set([...overview.domains.map((entry) => entry.toLowerCase()), ...(orgDomains ?? [])]),
  ].sort();

  if (!domain && domainOptions.length) {
    setDomain(domainOptions[0]);
  }

  const loadRecords = useCallback(async (targetDomain: string, host?: string, ip?: string) => {
    const clean = targetDomain.trim();
    if (!clean) return;
    const request = ++recordRequest.current;
    setLoadingRecords(true);
    setError("");
    try {
      const answer = await mailApi.deliverabilityRecords({
        domain: clean,
        ...(host?.trim() ? { mailHost: host.trim() } : {}),
        ...(ip?.trim() ? { outboundIp: ip.trim() } : {}),
      });
      if (recordRequest.current === request) setRecords(answer.records);
    } catch (failure) {
      if (recordRequest.current === request) setError(errorText(failure));
    } finally {
      if (recordRequest.current === request) setLoadingRecords(false);
    }
  }, []);

  useEffect(
    () =>
      scheduleLoad(() => {
        const clean = domain.trim().toLowerCase();
        recordRequest.current++;
        setRecords([]);
        setLoadingRecords(false);
        setReport(undefined);
        setError("");
        if (relay || !clean || !domainOptions.includes(clean)) return;
        const timer = setTimeout(() => {
          void loadRecords(clean, mailHost, outboundIp);
        }, 150);
        return () => clearTimeout(timer);
      }),
    [domain, mailHost, outboundIp, relay, domainOptions.join(","), loadRecords],
  ); // eslint-disable-line react-hooks/exhaustive-deps

  async function runCheck() {
    const clean = domain.trim();
    if (!clean || checking) return;
    recordRequest.current++;
    setLoadingRecords(false);
    setChecking(true);
    setError("");
    try {
      const result = await mailApi.deliverabilityCheck({
        domain: clean,
        ...(mailHost.trim() ? { mailHost: mailHost.trim() } : {}),
        ...(outboundIp.trim() ? { outboundIp: outboundIp.trim() } : {}),
      });
      setReport(result);
      setRecords(result.records);
    } catch (failure) {
      setError(errorText(failure));
    } finally {
      setChecking(false);
    }
  }

  async function copyRecord(key: string, value: string) {
    if (!navigator.clipboard?.writeText) return;
    try {
      await navigator.clipboard.writeText(value);
      setCopiedKey(key);
      setTimeout(() => setCopiedKey((prev) => (prev === key ? "" : prev)), 2500);
    } catch {
      // Do not mark as copied when clipboard write fails.
    }
  }

  const fields = (
    <>
      <label className="ad-field">
        {t(relay ? "mail.setup.expectedMx" : "mail.admin.deliverability.mailHost")}
        <TextField
          className="ad-input"
          value={mailHost}
          disabled={checking}
          placeholder={domain ? `mail.${domain}` : t("mail.admin.deliverability.mailHostPlaceholder")}
          onChange={(event) => setMailHost(event.target.value)}
        />
      </label>
      <label className="ad-field">
        {t("mail.admin.deliverability.outboundIp")}
        <TextField
          className="ad-input"
          value={outboundIp}
          disabled={checking}
          placeholder={t("mail.admin.deliverability.outboundIpPlaceholder")}
          onChange={(event) => setOutboundIp(event.target.value)}
        />
      </label>
    </>
  );
  const form = (
    <form
      className={compact ? undefined : "ad-filters ad-audit-filters"}
      onSubmit={(event) => {
        event.preventDefault();
        void runCheck();
      }}
    >
      {!compact && domainOptions.length > 0 && (
        <label className="ad-field">
          {t("mail.admin.deliverability.domainSelect")}
          <SelectControl
            className="ad-input"
            disabled={checking}
            value={domainOptions.includes(domain.trim().toLowerCase()) ? domain.trim().toLowerCase() : ""}
            onChange={(event) => {
              if (event.target.value) {
                setDomain(event.target.value);
                setReport(undefined);
              }
            }}
          >
            <option value="">{t("mail.admin.deliverability.customDomain")}</option>
            {domainOptions.map((item) => (
              <option key={item} value={item}>
                {item}
              </option>
            ))}
          </SelectControl>
        </label>
      )}
      {!compact && (
        <label className="ad-field">
          {t("mail.admin.deliverability.domain")}
          <input
            className="ad-input"
            type="text"
            required
            disabled={checking}
            value={domain}
            placeholder={t("mail.admin.deliverability.domainPlaceholder")}
            onChange={(event) => setDomain(event.target.value)}
          />
        </label>
      )}
      {!compact &&
        (relay ? (
          <details className="ml-dlv-advanced">
            <summary>{t("mail.setup.advanced")}</summary>
            <div className="ad-filters">{fields}</div>
          </details>
        ) : (
          fields
        ))}
      <div className="ad-actions">
        <button type="submit" className="ad-button primary" disabled={checking || !domain.trim()}>
          {checking ? t("mail.admin.deliverability.checking") : t("mail.admin.deliverability.runCheck")}
        </button>
        {!compact && (
          <button
            type="button"
            className="ad-button"
            disabled={checking || loadingRecords || !domain.trim()}
            onClick={() => void loadRecords(domain, mailHost, outboundIp)}
          >
            {t("mail.admin.deliverability.refreshRecords")}
          </button>
        )}
      </div>
    </form>
  );

  const diagnostics = (
    <>
      {report && (
        <>
          <output className="ml-dlv-summary">
            <span className={statusClass(report.status)}>{t(`mail.admin.deliverability.status.${report.status}`)}</span>
            <span className="ml-dlv-score">{t("mail.admin.deliverability.score", { score: report.score })}</span>
            <span className="ad-hint">
              {report.domain}
              {report.mailHost ? ` · ${report.mailHost}` : ""}
            </span>
            <span className={`ad-status${report.domainVerified ? "" : " not_loaded"}`}>
              {t(report.domainVerified ? "mail.admin.domainVerified" : "mail.admin.domainUnverified")}
            </span>
          </output>

          {report.warnings.length > 0 && (
            <section className="ml-dlv-warnings" aria-label={t("mail.admin.deliverability.warningsTitle")}>
              <h4>{t("mail.admin.deliverability.warningsTitle")}</h4>
              <ul>
                {report.warnings.map((warning, idx) => (
                  <li key={idx}>{warning}</li>
                ))}
              </ul>
            </section>
          )}

          <div className="ml-dlv-table-wrap">
            <table className="ad-table" aria-label={t("mail.admin.deliverability.resultsTable")}>
              <thead>
                <tr>
                  <th>{t("mail.admin.deliverability.col.check")}</th>
                  <th>{t("mail.admin.deliverability.col.status")}</th>
                  <th>{t("mail.admin.deliverability.col.details")}</th>
                </tr>
              </thead>
              <tbody>
                {report.checks.map((check) => (
                  <tr key={check.id}>
                    <td>
                      <strong>{check.label}</strong>
                      <div className="ad-hint">
                        {t(
                          check.required
                            ? "mail.admin.deliverability.required"
                            : "mail.admin.deliverability.recommended",
                        )}
                      </div>
                    </td>
                    <td>
                      <span className={statusClass(check.status)}>
                        {t(`mail.admin.deliverability.status.${check.status}`)}
                      </span>
                    </td>
                    <td>
                      <div>{check.summary}</div>
                      {check.detail && <p className="ml-dlv-detail">{check.detail}</p>}
                      {check.remediation && (
                        <p className="ml-dlv-remediation">
                          {t("mail.admin.deliverability.fix", { tip: check.remediation })}
                        </p>
                      )}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </>
      )}

      {records.length > 0 && (
        <>
          <h4 className="ml-dlv-heading">{t("mail.admin.deliverability.recordsTitle")}</h4>
          <p className="ad-hint">{t(relay ? "mail.setup.relayRecords" : "mail.admin.deliverability.recordsHint")}</p>
          <div className="ml-dlv-table-wrap">
            <table className="ad-table" aria-label={t("mail.admin.deliverability.recordsTable")}>
              <thead>
                <tr>
                  <th>{t("mail.admin.deliverability.col.record")}</th>
                  <th>{t("mail.admin.deliverability.col.type")}</th>
                  <th>{t("mail.admin.deliverability.col.host")}</th>
                  <th>{t("mail.admin.deliverability.col.value")}</th>
                  <th aria-label={t("mail.admin.deliverability.copy")} />
                </tr>
              </thead>
              <tbody>
                {records.map((record, index) => {
                  const key = `${record.purpose}-${record.host}-${index}`;
                  const displayValue =
                    record.priority !== undefined ? `${record.priority} ${record.value}` : record.value;
                  return (
                    <tr key={key}>
                      <td>
                        <strong>{record.purpose.toUpperCase().replace("_", "-")}</strong>
                        <div className="ad-hint">
                          {t(
                            record.required
                              ? "mail.admin.deliverability.required"
                              : "mail.admin.deliverability.recommended",
                          )}
                        </div>
                      </td>
                      <td>
                        <code className="ad-code">{record.type}</code>
                      </td>
                      <td>
                        <code className="ml-dlv-code">{record.host}</code>
                      </td>
                      <td>
                        <code className="ml-dlv-code">{displayValue}</code>
                        {record.note && <p className="ml-dlv-detail">{record.note}</p>}
                      </td>
                      <td>
                        <button type="button" className="ad-button" onClick={() => void copyRecord(key, displayValue)}>
                          {copiedKey === key
                            ? t("mail.admin.deliverability.copied")
                            : t("mail.admin.deliverability.copy")}
                        </button>
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        </>
      )}
    </>
  );
  return (
    <div className="ml-dlv">
      {relay && <p className="ad-hint">{t("mail.setup.relayDns")}</p>}
      {form}
      {(!orgDomains || loadingRecords || checking) && <LoadingBar label={t("mail.admin.loading")} />}
      {error && (
        <p className="ad-error" role="alert">
          {error}
        </p>
      )}
      {relay && report && (
        <output className="ml-dlv-relay">
          {report.checks
            .filter((check) => check.required)
            .map((check) => (
              <span key={check.id}>
                <strong>{check.label}</strong>
                <span className={statusClass(check.status)}>
                  {t(`mail.admin.deliverability.status.${check.status}`)}
                </span>
                {check.id === "mx" && check.observed?.length ? <bdi>{check.observed.join(" · ")}</bdi> : null}
              </span>
            ))}
        </output>
      )}
      {relay
        ? (report || records.length > 0) && (
            <details className="ml-dlv-advanced">
              <summary>
                {report
                  ? t("mail.setup.dnsDetails", { count: report.warnings.length })
                  : t("mail.admin.deliverability.recordsTable")}
              </summary>
              {diagnostics}
            </details>
          )
        : diagnostics}
      <DeliveryTest key={domain} domain={domain} compact={compact} allowSender={allowSender} relay={relay} />
    </div>
  );
}

export function DeliveryTest({
  domain,
  compact = false,
  allowSender = false,
  relay = false,
}: {
  domain: string;
  compact?: boolean;
  allowSender?: boolean;
  relay?: boolean;
}) {
  const t = useT();
  // Diagnostic test send form state.
  const [testTo, setTestTo] = useState("");
  const [testFrom, setTestFrom] = useState("");
  const [sending, setSending] = useState(false);
  const [testOutcome, setTestOutcome] = useState<DeliverabilityTestSendOutcome>();
  const [sendError, setSendError] = useState("");

  async function runTestSend() {
    if (!testTo.trim() || sending) return;
    setSending(true);
    setSendError("");
    setTestOutcome(undefined);
    try {
      const outcome = await mailApi.deliverabilityTestSend({
        to: testTo.trim(),
        ...(testFrom.trim() ? { from: testFrom.trim() } : {}),
        ...(domain.trim() ? { domain: domain.trim() } : {}),
      });
      setTestOutcome(outcome);
    } catch (failure) {
      setSendError(errorText(failure));
    } finally {
      setSending(false);
    }
  }

  return (
    <div className="ml-dlv-test-box">
      <h4 className="ml-dlv-heading">{t("mail.admin.deliverability.testSendTitle")}</h4>
      <p className="ad-hint">
        {t(relay ? "mail.setup.relayTest" : compact ? "mail.setup.testHint" : "mail.admin.deliverability.testSendHint")}
      </p>
      <form
        className="ad-filters"
        onSubmit={(event) => {
          event.preventDefault();
          void runTestSend();
        }}
      >
        <label className="ad-field">
          {t("mail.admin.deliverability.testTo")}
          <TextField
            className="ad-input"
            type="email"
            required
            value={testTo}
            disabled={sending}
            placeholder={t("mail.admin.deliverability.testToPlaceholder")}
            onChange={(event) => {
              setTestTo(event.target.value);
              setTestOutcome(undefined);
              setSendError("");
            }}
          />
        </label>
        {(!compact || allowSender) && (
          <label className="ad-field">
            {t("mail.admin.deliverability.testFrom")}
            <TextField
              className="ad-input"
              type="email"
              value={testFrom}
              disabled={sending}
              placeholder={domain ? `no-reply@${domain}` : t("mail.admin.deliverability.testFromPlaceholder")}
              onChange={(event) => {
                setTestFrom(event.target.value);
                setTestOutcome(undefined);
                setSendError("");
              }}
            />
          </label>
        )}
        <Button type="submit" variant="outlined" disabled={sending || !testTo.trim()}>
          {t(sending ? "mail.admin.deliverability.sending" : "mail.admin.deliverability.sendTest")}
        </Button>
      </form>
      {sendError && (
        <p className="ad-error" role="alert">
          {sendError}
        </p>
      )}
      {testOutcome && (
        // oxlint-disable-next-line jsx-a11y/prefer-tag-over-role -- Preflight warnings add a paragraph to this delivery result.
        <div role="status">
          <span className={`ad-status${testOutcome.ok ? "" : " refused"}`}>
            {t(testOutcome.ok ? "mail.admin.passed" : "mail.admin.failed")}
          </span>{" "}
          <span>
            {!compact
              ? testOutcome.detail
              : !testOutcome.ok
                ? t("mail.setup.testFailed")
                : t(testOutcome.route === "gateway" ? "mail.setup.accepted" : "mail.setup.submitted", {
                    to: testOutcome.to,
                  })}
          </span>
          {testOutcome.preflightWarnings.length > 0 && (
            <p className="ml-dlv-detail">
              {t("mail.admin.deliverability.preflightNote", { count: testOutcome.preflightWarnings.length })}
            </p>
          )}
        </div>
      )}
    </div>
  );
}
