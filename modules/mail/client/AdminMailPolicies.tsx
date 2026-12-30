import { useT } from "@open-workspace/client-core/i18n";
import { errorText } from "@open-workspace/client-core/shell";
import { Button } from "@open-workspace/client-core/ui/Button";
import { scheduleLoad } from "@open-workspace/client-core/ui/lifecycle";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { Radio } from "@open-workspace/client-core/ui/Radio";
import { SelectControl } from "@open-workspace/client-core/ui/Select";
import { inIntegerRange, IntegerField, TextField } from "@open-workspace/client-core/ui/TextField";
import type {
  MailAccessPolicy,
  MailAlias,
  MailGatewayConfig,
  MailOrgRule,
  MailOverview,
  MailRuleActionType,
  MailRuleDirection,
  MailSecurityPolicy,
  MailSpamAction,
} from "@open-workspace/mail-contracts";
import { useCallback, useEffect, useState } from "react";
import type { ReactNode } from "react";
import { mailApi } from "./api";
import { detectMailBrand, mailBrandLabelKey } from "./provider-brands";
import { MailProviderMark } from "./ProviderMark";
import "./setup.css";

/** Admin › Apps › Mail: Mailbox aliases (BP22). */
export function AliasesAdmin({ overview }: { overview: MailOverview }) {
  const t = useT();
  const [aliases, setAliases] = useState<MailAlias[]>();
  const [alias, setAlias] = useState("");
  const [mailbox, setMailbox] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");

  const load = useCallback(() => {
    setError("");
    void mailApi.aliases().then(setAliases, (failure) => setError(errorText(failure)));
  }, []);
  useEffect(() => scheduleLoad(load), [load]);

  const mailboxes = [
    ...new Set([
      ...(overview.bindings ?? []).map((row) => row.address),
      ...overview.testMailboxes.map((row) => row.address),
    ]),
  ];

  async function add() {
    if (!alias.trim() || !mailbox.trim() || busy) return;
    setBusy(true);
    setError("");
    setNotice("");
    try {
      await mailApi.addAlias(alias.trim(), mailbox.trim());
      setAlias("");
      setNotice(t("mail.admin.aliases.added"));
      load();
    } catch (failure) {
      setError(errorText(failure));
    } finally {
      setBusy(false);
    }
  }

  async function remove(address: string) {
    if (busy) return;
    setBusy(true);
    setError("");
    setNotice("");
    try {
      await mailApi.removeAlias(address);
      setNotice(t("mail.admin.aliases.removed"));
      load();
    } catch (failure) {
      setError(errorText(failure));
    } finally {
      setBusy(false);
    }
  }

  const domain = overview.domains[0];
  return (
    <>
      {aliases && aliases.length > 0 ? (
        <table className="ad-table" aria-label={t("mail.admin.aliases.title")}>
          <thead>
            <tr>
              <th>{t("mail.admin.aliases.alias")}</th>
              <th>{t("mail.admin.aliases.target")}</th>
              <th aria-label={t("mail.admin.rules.action")} />
            </tr>
          </thead>
          <tbody>
            {aliases.map((row) => (
              <tr key={row.alias}>
                <td>{row.alias}</td>
                <td>{row.mailbox}</td>
                <td>
                  <button type="button" className="ad-link" disabled={busy} onClick={() => void remove(row.alias)}>
                    {t("mail.admin.aliases.remove")}
                  </button>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      ) : (
        <div className="ad-value">{t("mail.admin.none")}</div>
      )}
      <form
        className="ad-filters ad-audit-filters"
        onSubmit={(event) => {
          event.preventDefault();
          void add();
        }}
      >
        <label className="ad-field">
          {t("mail.admin.aliases.alias")}
          <input
            className="ad-input"
            type="email"
            required
            value={alias}
            placeholder={domain ? `sales@${domain}` : undefined}
            onChange={(event) => setAlias(event.target.value)}
          />
        </label>
        <label className="ad-field">
          {t("mail.admin.aliases.target")}
          <input
            className="ad-input"
            type="email"
            required
            value={mailbox}
            list="mail-alias-targets"
            onChange={(event) => setMailbox(event.target.value)}
          />
        </label>
        <datalist id="mail-alias-targets">
          {mailboxes.map((item) => (
            <option key={item} value={item}>
              {item}
            </option>
          ))}
        </datalist>
        <button type="submit" className="ad-button" disabled={busy || !alias.trim() || !mailbox.trim()}>
          {t("mail.admin.aliases.add")}
        </button>
      </form>
      {notice && (
        <p>
          <output>{notice}</output>
        </p>
      )}
      {error && (
        <p className="ad-error" role="alert">
          {error}
        </p>
      )}
    </>
  );
}

/** Admin › Apps › Mail: External POP and IMAP client access controls (BP22). */
export function AccessPolicyAdmin() {
  const t = useT();
  const [policy, setPolicy] = useState<MailAccessPolicy>();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");

  const load = useCallback(() => {
    setError("");
    void mailApi.accessPolicy().then(setPolicy, (failure) => setError(errorText(failure)));
  }, []);
  useEffect(() => scheduleLoad(load), [load]);

  async function toggle(patch: { imapEnabled?: boolean; popEnabled?: boolean }) {
    if (busy || !policy) return;
    const previous = policy;
    setPolicy({ ...policy, ...patch });
    setBusy(true);
    setError("");
    setNotice("");
    try {
      const updated = await mailApi.setAccessPolicy(patch);
      setPolicy(updated);
      setNotice(t("mail.admin.saved"));
    } catch (failure) {
      setPolicy(previous);
      setError(errorText(failure));
    } finally {
      setBusy(false);
    }
  }

  if (!policy)
    return error ? (
      <p className="ad-error" role="alert">
        {error}
      </p>
    ) : (
      <LoadingBar label={t("mail.admin.loading")} />
    );
  return (
    <>
      <div className="ad-filters">
        <label className="ad-switch">
          <input
            type="checkbox"
            role="switch"
            checked={policy.imapEnabled}
            aria-checked={policy.imapEnabled}
            disabled={busy}
            onChange={(event) => void toggle({ imapEnabled: event.target.checked })}
          />
          <span>{t("mail.admin.access.allowImap")}</span>
        </label>
        <label className="ad-switch">
          <input
            type="checkbox"
            role="switch"
            checked={policy.popEnabled}
            aria-checked={policy.popEnabled}
            disabled={busy}
            onChange={(event) => void toggle({ popEnabled: event.target.checked })}
          />
          <span>{t("mail.admin.access.allowPop")}</span>
        </label>
      </div>
      <p className="ad-hint">
        {t("mail.admin.access.ports", {
          imapPort: policy.imap.port,
          popPort: policy.pop.port,
          smtpPort: policy.smtp.port,
        })}
      </p>
      {notice && (
        <p>
          <output>{notice}</output>
        </p>
      )}
      {error && (
        <p className="ad-error" role="alert">
          {error}
        </p>
      )}
    </>
  );
}

function validLimit(value: number, max: number) {
  return inIntegerRange(value, 1, max);
}

function PolicyNumber({
  label,
  value,
  max,
  disabled,
  onChange,
}: {
  label: string;
  value: string | number;
  max: number;
  disabled: boolean;
  onChange: (value: string) => void;
}) {
  return (
    <label className="ad-field">
      {label}
      <IntegerField
        className="ad-input"
        min={1}
        max={max}
        required
        value={value}
        disabled={disabled}
        onChange={(event) => onChange(event.target.value)}
      />
    </label>
  );
}

/** Admin › Apps › Mail: Spam filter, malware blocking, attachment limits, and mandatory legal signature (BP22). */
export function SecurityPolicyAdmin() {
  const t = useT();
  const [policy, setPolicy] = useState<MailSecurityPolicy>();
  const [threshold, setThreshold] = useState<string>();
  const [outbound, setOutbound] = useState<string>();
  const [inbound, setInbound] = useState<string>();
  const invalid =
    (threshold !== undefined && !validLimit(Number(threshold), 20)) ||
    (outbound !== undefined && !validLimit(Number(outbound), 50)) ||
    (inbound !== undefined && !validLimit(Number(inbound), 100));
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");

  useEffect(() => {
    void mailApi.securityPolicy().then(setPolicy, (failure) => setError(errorText(failure)));
  }, []);

  async function save() {
    if (!policy || busy || invalid) return;
    setBusy(true);
    setError("");
    setNotice("");
    try {
      const saved = await mailApi.setSecurityPolicy({
        ...policy,
        ...(threshold !== undefined && { spamThreshold: Number(threshold) }),
        ...(outbound !== undefined && { maxOutboundAttachmentBytes: Number(outbound) * 1024 * 1024 }),
        ...(inbound !== undefined && { maxInboundAttachmentBytes: Number(inbound) * 1024 * 1024 }),
      });
      setPolicy(saved);
      setThreshold(undefined);
      setOutbound(undefined);
      setInbound(undefined);
      setNotice(t("mail.admin.saved"));
    } catch (failure) {
      setError(errorText(failure));
    } finally {
      setBusy(false);
    }
  }

  if (!policy)
    return error ? (
      <p className="ad-error" role="alert">
        {error}
      </p>
    ) : (
      <LoadingBar label={t("mail.admin.loading")} />
    );
  const mb = (bytes: number) => Math.round(bytes / (1024 * 1024));
  return (
    <form
      className="ad-edit"
      onSubmit={(event) => {
        event.preventDefault();
        void save();
      }}
    >
      <div className="ad-filters">
        <label className="ad-switch">
          <input
            type="checkbox"
            role="switch"
            checked={policy.spamFilterEnabled}
            aria-checked={policy.spamFilterEnabled}
            disabled={busy}
            onChange={(event) => setPolicy({ ...policy, spamFilterEnabled: event.target.checked })}
          />
          <span>{t("mail.admin.security.spamFilter")}</span>
        </label>
        <label className="ad-switch">
          <input
            type="checkbox"
            role="switch"
            checked={policy.virusScanEnabled}
            aria-checked={policy.virusScanEnabled}
            disabled={busy}
            onChange={(event) => setPolicy({ ...policy, virusScanEnabled: event.target.checked })}
          />
          <span>{t("mail.admin.security.virusScan")}</span>
        </label>
        <label className="ad-switch">
          <input
            type="checkbox"
            role="switch"
            checked={policy.blockExecutableAttachments}
            aria-checked={policy.blockExecutableAttachments}
            disabled={busy}
            onChange={(event) => setPolicy({ ...policy, blockExecutableAttachments: event.target.checked })}
          />
          <span>{t("mail.admin.security.blockExecutables")}</span>
        </label>
      </div>
      <div className="ad-filters ad-audit-filters ml-policy-limits">
        <PolicyNumber
          label={t("mail.admin.security.spamThreshold")}
          value={threshold ?? policy.spamThreshold}
          max={20}
          disabled={busy}
          onChange={setThreshold}
        />
        <label className="ad-field">
          {t("mail.admin.security.spamAction")}
          <SelectControl
            className="ad-input"
            value={policy.spamAction}
            disabled={busy}
            onChange={(event) => setPolicy({ ...policy, spamAction: event.target.value as MailSpamAction })}
          >
            <option value="spam">{t("mail.admin.security.action.spam")}</option>
            <option value="quarantine">{t("mail.admin.security.action.quarantine")}</option>
            <option value="reject">{t("mail.admin.security.action.reject")}</option>
          </SelectControl>
        </label>
        <PolicyNumber
          label={t("mail.admin.security.maxOutboundMb")}
          value={outbound ?? mb(policy.maxOutboundAttachmentBytes)}
          max={50}
          disabled={busy}
          onChange={setOutbound}
        />
        <PolicyNumber
          label={t("mail.admin.security.maxInboundMb")}
          value={inbound ?? mb(policy.maxInboundAttachmentBytes)}
          max={100}
          disabled={busy}
          onChange={setInbound}
        />
      </div>
      <label className="ad-field">
        {t("mail.admin.security.legalSignature")}
        <textarea
          className="ad-input"
          rows={3}
          maxLength={4000}
          value={policy.legalSignature}
          disabled={busy}
          placeholder={t("mail.admin.security.legalPlaceholder")}
          onChange={(event) => setPolicy({ ...policy, legalSignature: event.target.value })}
        />
      </label>
      <p className="ad-hint">{t("mail.admin.security.legalHint")}</p>
      <div className="ad-actions">
        <button type="submit" className="ad-button" disabled={busy || invalid}>
          {t("mail.admin.security.save")}
        </button>
      </div>
      {notice && (
        <p>
          <output>{notice}</output>
        </p>
      )}
      {error && (
        <p className="ad-error" role="alert">
          {error}
        </p>
      )}
    </form>
  );
}

/** Admin › Apps › Mail: Organization mail filtering rules (BP22). */
export function OrgRulesAdmin() {
  const t = useT();
  const [rules, setRules] = useState<MailOrgRule[]>();
  const [name, setName] = useState("");
  const [direction, setDirection] = useState<MailRuleDirection>("both");
  const [senderDomain, setSenderDomain] = useState("");
  const [subjectContains, setSubjectContains] = useState("");
  const [attachmentNameContains, setAttachmentNameContains] = useState("");
  const [actionType, setActionType] = useState<MailRuleActionType>("quarantine");
  const [actionValue, setActionValue] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");

  const load = useCallback(() => {
    setError("");
    void mailApi.orgRules().then(setRules, (failure) => setError(errorText(failure)));
  }, []);
  useEffect(() => scheduleLoad(load), [load]);

  async function create() {
    if (!name.trim() || busy) return;
    setBusy(true);
    setError("");
    setNotice("");
    try {
      const conditions = {
        ...(senderDomain.trim() ? { senderDomain: senderDomain.trim() } : {}),
        ...(subjectContains.trim() ? { subjectContains: subjectContains.trim() } : {}),
        ...(attachmentNameContains.trim() ? { attachmentNameContains: attachmentNameContains.trim() } : {}),
      };
      const action = {
        type: actionType,
        ...(actionType === "reject" && actionValue.trim() ? { reason: actionValue.trim() } : {}),
        ...(actionType === "route" && actionValue.trim() ? { routeTo: actionValue.trim() } : {}),
        ...(actionType === "tag" && actionValue.trim() ? { tag: actionValue.trim() } : {}),
      };
      await mailApi.createOrgRule({ name: name.trim(), direction, conditions, action });
      setName("");
      setSenderDomain("");
      setSubjectContains("");
      setAttachmentNameContains("");
      setActionValue("");
      setNotice(t("mail.admin.rules.created"));
      load();
    } catch (failure) {
      setError(errorText(failure));
    } finally {
      setBusy(false);
    }
  }

  async function toggleEnabled(rule: MailOrgRule) {
    if (busy) return;
    setBusy(true);
    setError("");
    try {
      await mailApi.updateOrgRule({ id: rule.id, enabled: !rule.enabled });
      load();
    } catch (failure) {
      setError(errorText(failure));
    } finally {
      setBusy(false);
    }
  }

  async function remove(id: string) {
    if (busy) return;
    setBusy(true);
    setError("");
    setNotice("");
    try {
      await mailApi.deleteOrgRule(id);
      setNotice(t("mail.admin.rules.deleted"));
      load();
    } catch (failure) {
      setError(errorText(failure));
    } finally {
      setBusy(false);
    }
  }

  const summarize = (rule: MailOrgRule) => {
    const parts: string[] = [];
    if (rule.conditions.sender) parts.push(`from:${rule.conditions.sender}`);
    if (rule.conditions.senderDomain) parts.push(`domain:${rule.conditions.senderDomain}`);
    if (rule.conditions.subjectContains) parts.push(`subject:${rule.conditions.subjectContains}`);
    if (rule.conditions.attachmentNameContains) parts.push(`file:${rule.conditions.attachmentNameContains}`);
    if (rule.conditions.headerName) parts.push(`header:${rule.conditions.headerName}`);
    return parts.join(", ");
  };

  return (
    <>
      {rules && rules.length > 0 ? (
        <table className="ad-table" aria-label={t("mail.admin.rules.title")}>
          <thead>
            <tr>
              <th>{t("mail.admin.rules.name")}</th>
              <th>{t("mail.admin.rules.direction")}</th>
              <th>{t("mail.admin.rules.match")}</th>
              <th>{t("mail.admin.rules.action")}</th>
              <th>{t("mail.admin.state")}</th>
              <th aria-label={t("mail.admin.rules.action")} />
            </tr>
          </thead>
          <tbody>
            {rules.map((rule) => (
              <tr key={rule.id}>
                <td>{rule.name}</td>
                <td>{t(`mail.admin.rules.dir.${rule.direction}`)}</td>
                <td>{summarize(rule)}</td>
                <td>
                  {t(`mail.admin.rules.act.${rule.action.type}`)}
                  {rule.action.tag ? ` (${rule.action.tag})` : rule.action.routeTo ? ` (${rule.action.routeTo})` : ""}
                </td>
                <td>
                  <input
                    type="checkbox"
                    role="switch"
                    checked={rule.enabled}
                    aria-checked={rule.enabled}
                    disabled={busy}
                    aria-label={t("mail.admin.rules.toggle", { name: rule.name })}
                    onChange={() => void toggleEnabled(rule)}
                  />
                </td>
                <td>
                  <button type="button" className="ad-link" disabled={busy} onClick={() => void remove(rule.id)}>
                    {t("mail.admin.rules.delete")}
                  </button>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      ) : (
        <div className="ad-value">{t("mail.admin.none")}</div>
      )}
      <form
        className="ad-filters ad-audit-filters"
        onSubmit={(event) => {
          event.preventDefault();
          void create();
        }}
      >
        <label className="ad-field">
          {t("mail.admin.rules.name")}
          <input className="ad-input" required value={name} onChange={(event) => setName(event.target.value)} />
        </label>
        <label className="ad-field">
          {t("mail.admin.rules.direction")}
          <SelectControl
            className="ad-input"
            value={direction}
            onChange={(event) => setDirection(event.target.value as MailRuleDirection)}
          >
            <option value="both">{t("mail.admin.rules.dir.both")}</option>
            <option value="inbound">{t("mail.admin.rules.dir.inbound")}</option>
            <option value="outbound">{t("mail.admin.rules.dir.outbound")}</option>
          </SelectControl>
        </label>
        <label className="ad-field">
          {t("mail.admin.rules.senderDomain")}
          <input
            className="ad-input"
            value={senderDomain}
            placeholder={t("mail.admin.rules.domainPlaceholder")}
            onChange={(event) => setSenderDomain(event.target.value)}
          />
        </label>
        <label className="ad-field">
          {t("mail.admin.rules.subjectContains")}
          <input
            className="ad-input"
            value={subjectContains}
            onChange={(event) => setSubjectContains(event.target.value)}
          />
        </label>
        <label className="ad-field">
          {t("mail.admin.rules.attachmentContains")}
          <input
            className="ad-input"
            value={attachmentNameContains}
            onChange={(event) => setAttachmentNameContains(event.target.value)}
          />
        </label>
        <label className="ad-field">
          {t("mail.admin.rules.action")}
          <SelectControl
            className="ad-input"
            value={actionType}
            onChange={(event) => setActionType(event.target.value as MailRuleActionType)}
          >
            <option value="quarantine">{t("mail.admin.rules.act.quarantine")}</option>
            <option value="reject">{t("mail.admin.rules.act.reject")}</option>
            <option value="tag">{t("mail.admin.rules.act.tag")}</option>
            <option value="route">{t("mail.admin.rules.act.route")}</option>
          </SelectControl>
        </label>
        {actionType !== "quarantine" && (
          <label className="ad-field">
            {t(`mail.admin.rules.value.${actionType}`)}
            <input
              className="ad-input"
              required={actionType === "tag" || actionType === "route"}
              value={actionValue}
              onChange={(event) => setActionValue(event.target.value)}
            />
          </label>
        )}
        <button type="submit" className="ad-button" disabled={busy || !name.trim()}>
          {t("mail.admin.rules.create")}
        </button>
      </form>
      {notice && (
        <p>
          <output>{notice}</output>
        </p>
      )}
      {error && (
        <p className="ad-error" role="alert">
          {error}
        </p>
      )}
    </>
  );
}

/** Admin › Apps › Mail: Organization-wide outgoing SMTP mail gateway (BP22). */
export function GatewayAdmin({
  domains,
  guide,
}: {
  domains: string[];
  guide?: {
    onDirty: (dirty: boolean) => void;
    onSaved: () => void;
    onTesting: (testing: boolean) => void;
    flow: (relay: boolean) => ReactNode;
  };
}) {
  const t = useT();
  const [config, setConfig] = useState<MailGatewayConfig>();
  const [portDraft, setPortDraft] = useState<string>();
  const port = portDraft === undefined ? config?.port : Number(portDraft);
  const invalidPort = (!guide || config?.enabled) && !validLimit(Number(port), 65535);
  const [dirty, setDirty] = useState(false);
  const [saved, setSaved] = useState<MailGatewayConfig>();
  const [selectedDomain, setSelectedDomain] = useState("");
  const [sesRegion, setSesRegion] = useState("");
  function update(value: MailGatewayConfig, edited = true) {
    if (!edited || value.port !== config?.port) setPortDraft(undefined);
    setConfig(value);
    if (!edited) setSaved(value);
    setDirty(edited);
    guide?.onDirty(edited);
    setTestResult(undefined);
    setNotice("");
  }
  const [secret, setSecret] = useState("");
  const [busy, setBusy] = useState(false);
  const [testing, setTesting] = useState(false);
  const [testResult, setTestResult] = useState<{ ok: boolean; detail: string }>();
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");

  useEffect(() => {
    void mailApi.gateway().then(
      (value) => {
        setConfig(value);
        setSaved(value);
      },
      (failure) => setError(errorText(failure)),
    );
  }, []);

  async function save() {
    if (!config || busy || testing || invalidPort) return;
    setBusy(true);
    setError("");
    setNotice("");
    setTestResult(undefined);
    try {
      const updated = await mailApi.setGateway(
        guide && !config.enabled
          ? { enabled: false }
          : {
              enabled: config.enabled,
              ...(config.relayDomains !== saved?.relayDomains && { relayDomains: config.relayDomains }),
              host: config.host ?? "",
              port: port ?? config.port,
              security: config.security,
              user: config.user ?? "",
              from: config.from ?? "",
              fromName: config.fromName ?? "",
              ...(secret ? { secret } : {}),
            },
      );
      update(updated, false);
      guide?.onSaved();
      setSecret("");
      setNotice(t("mail.admin.saved"));
      if (guide && updated.enabled) await runTest();
    } catch (failure) {
      setError(errorText(failure));
    } finally {
      setBusy(false);
    }
  }

  async function runTest() {
    if (testing) return;
    guide?.onTesting(true);
    setTesting(true);
    setError("");
    setTestResult(undefined);
    try {
      const outcome = await mailApi.testGateway();
      setTestResult({ ok: outcome.ok, detail: outcome.detail });
    } catch (failure) {
      setError(errorText(failure));
    } finally {
      setTesting(false);
      guide?.onTesting(false);
    }
  }

  if (!config)
    return error ? (
      <p className="ad-error" role="alert">
        {error}
      </p>
    ) : (
      <LoadingBar label={t("mail.admin.loading")} />
    );
  const locked = busy || testing;
  const domain = domains.includes(selectedDomain) ? selectedDomain : domains[0];
  const relayDomains = config.relayDomains ?? [];
  const relayed = relayDomains.includes(domain);
  const endpointChanged =
    saved?.host !== config.host ||
    saved?.port !== port ||
    saved?.security !== config.security ||
    saved?.user !== config.user;
  const gatewayBrand = detectMailBrand({ host: config.host, address: config.from });
  const ses = gatewayBrand === "aws-ses" && config.enabled;
  const needsPassword =
    (ses || !!config.user?.trim()) &&
    ((endpointChanged && config.hasSecret) || ((!!guide || ses) && !config.hasSecret));
  const sender = (
    <>
      <label className="ad-field">
        {t("mail.admin.gateway.from")}
        <TextField
          className="ad-input"
          type="email"
          value={config.from ?? ""}
          placeholder={t("mail.admin.gateway.fromPlaceholder")}
          disabled={locked}
          onChange={(event) => update({ ...config, from: event.target.value })}
        />
      </label>
      <label className="ad-field">
        {t("mail.admin.gateway.fromName")}
        <TextField
          className="ad-input"
          value={config.fromName ?? ""}
          placeholder={t("mail.admin.gateway.fromNamePlaceholder")}
          disabled={locked}
          onChange={(event) => update({ ...config, fromName: event.target.value })}
        />
      </label>
    </>
  );
  return (
    <form
      className="ad-edit"
      onSubmit={(event) => {
        event.preventDefault();
        void save();
      }}
    >
      {!guide && (
        <div className="ad-value">
          {gatewayBrand && (
            <>
              <MailProviderMark brand={gatewayBrand} size={18} />{" "}
            </>
          )}
          <span className={`ad-status${config.ready ? "" : config.enabled ? " refused" : " not_loaded"}`}>
            {t(
              config.ready
                ? "mail.admin.gateway.ready"
                : config.enabled
                  ? "mail.admin.gateway.incomplete"
                  : "mail.admin.gateway.off",
            )}
          </span>
          {gatewayBrand && <span className="ad-hint"> · {t(mailBrandLabelKey(gatewayBrand))}</span>}
          {!dirty && config.reason && <span className="ad-hint"> · {config.reason}</span>}
        </div>
      )}
      {guide ? (
        <fieldset className="ml-setup-options" aria-label={t("mail.setup.outgoing")}>
          <Radio
            name="ml-route"
            checked={!config.enabled}
            disabled={locked}
            onChange={() => update({ ...config, enabled: false })}
            label={t("mail.setup.directSend")}
          />
          <Radio
            name="ml-route"
            checked={config.enabled}
            disabled={locked}
            onChange={() => update({ ...config, enabled: true })}
            label={t("mail.setup.relay")}
          />
          {!config.enabled && <p>{t("mail.setup.directSendHint")}</p>}
        </fieldset>
      ) : (
        <label className="ad-switch">
          <input
            type="checkbox"
            role="switch"
            checked={config.enabled}
            aria-checked={config.enabled}
            disabled={locked}
            onChange={(event) => update({ ...config, enabled: event.target.checked })}
          />
          <span>{t("mail.admin.gateway.enable")}</span>
        </label>
      )}
      {guide?.flow(config.enabled)}
      {(!guide || config.enabled) && (
        <>
          {guide && (
            <h4 className="ml-setup-form-title">
              <span data-place="ows">{t("mail.setup.at.ows")}</span>
              {t("mail.setup.smtp")}
            </h4>
          )}
          <details className="ml-service">
            <summary>{t("mail.brand.awsSes")}</summary>
            <p>{t("mail.services.sesHint")}</p>
            <div className="ad-actions">
              <label className="ad-field">
                {t("mail.services.sesRegion")}
                <TextField
                  className="ad-input"
                  dir="ltr"
                  value={sesRegion}
                  disabled={locked}
                  onChange={(event) => setSesRegion(event.target.value.trim().toLowerCase())}
                />
              </label>
              <Button
                disabled={locked || !/^(us|ca|eu|ap|sa|me|af|il|mx)-(?:gov-)?[a-z]+-\d+$/.test(sesRegion)}
                onClick={() => {
                  setSecret("");
                  setPortDraft(undefined);
                  update({
                    ...config,
                    enabled: true,
                    host: `email-smtp.${sesRegion}.amazonaws.com`,
                    port: 587,
                    security: "starttls",
                    user: "",
                  });
                }}
              >
                {t("mail.services.sesApply")}
              </Button>
            </div>
          </details>
          <div className={guide ? "ml-setup-credentials" : "ad-filters ad-audit-filters"}>
            <label className="ad-field">
              {t(guide ? "mail.setup.smtpHost" : "mail.admin.gateway.host")}
              <TextField
                className="ad-input"
                value={config.host ?? ""}
                required={config.enabled}
                placeholder={t("mail.admin.gateway.hostPlaceholder")}
                disabled={locked}
                onChange={(event) => update({ ...config, host: event.target.value })}
              />
            </label>
            <label className="ad-field">
              {t(guide ? "mail.setup.smtpUser" : "mail.admin.gateway.user")}
              <TextField
                className="ad-input"
                value={config.user ?? ""}
                disabled={locked}
                required={ses || (!!guide && !!secret)}
                onChange={(event) => update({ ...config, user: event.target.value })}
              />
            </label>
            <label className="ad-field">
              {t(guide ? "mail.setup.smtpPassword" : "mail.admin.gateway.secret")}
              <TextField
                className="ad-input"
                type="password"
                value={secret}
                autoComplete="new-password"
                required={needsPassword}
                disabled={locked}
                placeholder={config.hasSecret && !needsPassword ? t("mail.admin.gateway.secretSet") : ""}
                onChange={(event) => {
                  setSecret(event.target.value);
                  update(config);
                }}
              />
            </label>
          </div>
          {guide && (
            <>
              <div className="ml-setup-pair">{sender}</div>
              <p className="ad-hint">{t("mail.setup.fromHint")}</p>
            </>
          )}
          {config.enabled && domain && (
            <fieldset className="ml-domain-route" disabled={locked}>
              <legend>{t("mail.setup.domainRoute")}</legend>
              {domains.length > 1 ? (
                <SelectControl
                  className="ad-input"
                  aria-label={t("mail.admin.deliverability.domainSelect")}
                  value={domain}
                  onChange={(event) => setSelectedDomain(event.target.value)}
                >
                  {domains.map((item) => (
                    <option value={item} key={item}>
                      {item}
                    </option>
                  ))}
                </SelectControl>
              ) : (
                <strong dir="ltr">@{domain}</strong>
              )}
              <Radio
                name="ml-domain-route"
                label={t("mail.setup.localDelivery")}
                checked={!relayed}
                onChange={() => update({ ...config, relayDomains: relayDomains.filter((item) => item !== domain) })}
              />
              <Radio
                name="ml-domain-route"
                label={t("mail.setup.relayDelivery")}
                checked={relayed}
                onChange={() => update({ ...config, relayDomains: [...relayDomains, domain] })}
              />
              <p className="ad-hint">{t(relayed ? "mail.setup.relayDeliveryHint" : "mail.setup.localDeliveryHint")}</p>
            </fieldset>
          )}
          <details
            open={guide ? undefined : true}
            onInvalidCapture={(event) => {
              event.currentTarget.open = true;
            }}
          >
            <summary>
              {t("mail.setup.advanced")} · {invalidPort ? "—" : port} · {t(`mail.add.${config.security}`)}
            </summary>
            <div className={guide ? "ml-setup-pair ml-policy-limits" : "ad-filters ad-audit-filters ml-policy-limits"}>
              <PolicyNumber
                label={t("mail.admin.gateway.port")}
                value={portDraft ?? config.port}
                max={65535}
                disabled={locked}
                onChange={(value) => {
                  setPortDraft(value);
                  update(config);
                }}
              />
              <label className="ad-field">
                {t("mail.admin.gateway.security")}
                <SelectControl
                  className="ad-input"
                  value={config.security}
                  disabled={locked}
                  onChange={(event) =>
                    update({ ...config, security: event.target.value as MailGatewayConfig["security"] })
                  }
                >
                  <option value="starttls">{t("mail.add.starttls")}</option>
                  <option value="tls">{t("mail.add.tls")}</option>
                  <option value="none">{t("mail.add.none")}</option>
                </SelectControl>
              </label>
              {!guide && sender}
            </div>
          </details>
        </>
      )}
      <div className="ad-actions">
        {(!guide || dirty) && (
          <Button variant={guide ? "filled" : "outlined"} type="submit" disabled={locked || invalidPort}>
            {t(!guide ? "mail.admin.gateway.save" : config.enabled ? "mail.setup.saveTest" : "mail.routing.save")}
          </Button>
        )}
        {guide && dirty && saved && (
          <Button
            disabled={locked}
            onClick={() => {
              update(saved, false);
              setSecret("");
            }}
          >
            {t("mail.setup.discard")}
          </Button>
        )}
        {(!guide || (config.enabled && !dirty)) && (
          <Button
            variant={guide ? "outlined" : "text"}
            disabled={locked || dirty || !config.host}
            onClick={() => void runTest()}
          >
            {t(testing ? "mail.admin.testing" : guide ? "mail.setup.testConnection" : "mail.admin.gateway.test")}
          </Button>
        )}
      </div>
      {testResult && (
        <p>
          <output>
            <span className={`ad-status${testResult.ok ? "" : " refused"}`}>
              {t(testResult.ok ? "mail.admin.passed" : "mail.admin.failed")}
            </span>{" "}
            {testResult.detail}
          </output>
        </p>
      )}
      {notice && !testResult?.ok && (
        <p>
          <output>{notice}</output>
        </p>
      )}
      {error && (
        <p className="ad-error" role="alert">
          {error}
        </p>
      )}
    </form>
  );
}
