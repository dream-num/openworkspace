import { useSession } from "@open-workspace/client-core/account";
import { callCapability, CapabilityRefusal } from "@open-workspace/client-core/capabilities";
import { useT } from "@open-workspace/client-core/i18n";
import { errorText } from "@open-workspace/client-core/shell";
import { Button } from "@open-workspace/client-core/ui/Button";
import { SelectControl } from "@open-workspace/client-core/ui/Select";
import { TextField } from "@open-workspace/client-core/ui/TextField";
import { hostAllowed, mailImapServersKey } from "@open-workspace/mail-contracts";
import type { MailConnectOption, MailServerPreset } from "@open-workspace/mail-contracts";
import { useEffect, useState } from "react";
import type { ReactNode } from "react";
import { mailApi } from "./api";
import { PortField, validPort } from "./PortField";
import { workMailProvider } from "./provider-brands";
import type { workMailProviders } from "./provider-brands";

/** The same public defaults go to everyone. Permission to use the servers remains a separate decision. */
export function SetupServers({
  option,
  template,
  allowed,
  reload,
  onDirty,
  busy,
  onBusy,
  children,
  service,
}: {
  service?: {
    preset?: MailServerPreset;
    save(pair: MailServerPreset): Promise<void>;
    onDraft?(pair?: MailServerPreset): void;
  };
  allowed: string[];
  template?: (typeof workMailProviders)[number];
  children: ReactNode;
  busy: boolean;
  onBusy: (busy: boolean) => void;
  option?: MailConnectOption;
  reload: () => void;
  onDirty: (dirty: boolean) => void;
}) {
  const t = useT();
  const workspace = useSession()?.principal?.workspace?.id;
  const [draft, setDraft] = useState<MailServerPreset>();
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");
  // A policy change in another tab can remove this form before the administrator discards a draft.
  useEffect(() => () => onDirty(false), [onDirty]);
  const current = service ? service.preset : option?.preset;
  const selected = service || workMailProvider(current) === template ? current : undefined;
  const pair = draft ??
    selected ??
    template?.servers ?? {
      imap: { host: "", port: 993, security: "tls" },
      smtp: { host: "", port: 587, security: "starttls" },
    };
  const changed = !!draft || (!!template && !selected);
  const portsValid = validPort(pair.imap.port) && validPort(pair.smtp.port);
  const missing = [...new Set([pair.imap.host, pair.smtp.host].filter((host) => host && !hostAllowed(host, allowed)))];
  function change(next?: MailServerPreset) {
    setDraft(next);
    service?.onDraft?.(next);
    onDirty(Boolean(next));
    setNotice("");
    setError("");
  }
  // This is a separate, explicit permission change. Read the current version so another admin's edits survive.
  async function allowServers() {
    if (busy || !workspace) return;
    onBusy(true);
    setError("");
    setNotice("");
    try {
      const settings = await callCapability<
        { key: string; own?: { version: number }; effective: { value?: string[] } }[]
      >("admin.setting.list", { scope: "organization" });
      const setting = settings.find((entry) => entry.key === mailImapServersKey);
      if (!setting) {
        setError(t("mail.setup.noPermission"));
        return;
      }
      const current = setting.effective.value ?? [];
      const extra = missing.filter((host) => !hostAllowed(host, current));
      if (extra.length)
        await callCapability("admin.setting.change", {
          key: mailImapServersKey,
          value: [...current, ...extra],
          expectedVersion: setting.own?.version ?? 0,
          expectedWorkspace: workspace,
        });
      reload();
      setNotice(t("mail.setup.nowAllowed"));
    } catch (failure) {
      setError(errorText(failure));
    } finally {
      onBusy(false);
    }
  }
  async function save(clear = false) {
    if (busy) return;
    onBusy(true);
    setError("");
    setNotice("");
    try {
      if (service) return await service.save(pair);
      await mailApi.setExternalPolicy(clear ? { clearPreset: true } : { preset: pair });
      change();
      setNotice(t(clear ? "mail.setup.removed" : "mail.admin.saved"));
      reload();
    } catch (failure) {
      setError(
        failure instanceof CapabilityRefusal && (failure.detail as { field?: string })?.field === "preset"
          ? t("mail.setup.invalidPreset")
          : errorText(failure),
      );
    } finally {
      onBusy(false);
    }
  }
  const protocols = ["imap", "smtp"] as const;
  return (
    <form
      className="ml-setup-stack"
      onSubmit={(event) => {
        event.preventDefault();
        if (!portsValid) return;
        void (missing.length ? allowServers() : save());
      }}
    >
      {current && !selected && <p>{t("mail.setup.replace", { name: current.displayName || current.imap.host })}</p>}
      {template ? (
        <p>
          {pair.displayName || t(template.labelKey)} ·{" "}
          <bdi>
            {pair.imap.host} / {pair.smtp.host}
          </bdi>
        </p>
      ) : (
        <div className="ml-setup-pair">
          {protocols.map((key) => (
            <label key={key} className="ad-field">
              {t(key === "imap" ? "mail.add.imapServer" : "mail.add.smtpServer")}
              <TextField
                className="ad-input"
                value={pair[key].host}
                required
                maxLength={253}
                disabled={busy}
                autoComplete="off"
                pattern="[a-zA-Z0-9.\-]+"
                placeholder={t(`mail.setup.${key}Example`)}
                onChange={(event) => change({ ...pair, [key]: { ...pair[key], host: event.target.value.trim() } })}
              />
            </label>
          ))}
        </div>
      )}
      <details
        onInvalidCapture={(event) => {
          event.currentTarget.open = true;
        }}
      >
        <summary>{t("mail.setup.advanced")}</summary>
        {!service && (
          <label className="ad-field">
            {t("mail.setup.displayName")}
            <TextField
              className="ad-input"
              maxLength={200}
              value={pair.displayName ?? ""}
              disabled={busy}
              placeholder={t(template?.labelKey ?? "mail.setup.work")}
              onChange={(event) => change({ ...pair, displayName: event.target.value || undefined })}
            />
          </label>
        )}
        {protocols.map((key) => {
          const value = pair[key];
          const label = t(key === "imap" ? "mail.add.imapServer" : "mail.add.smtpServer");
          if (template)
            return (
              <p key={key}>
                {label} · {value.port} · {t("mail.add.tls")}
              </p>
            );
          return (
            <fieldset className="ml-setup-pair ow-group" key={key} aria-label={label}>
              <label className="ad-field">
                {label} · {t("mail.add.port")}
                <PortField
                  className="ad-input"
                  value={value.port}
                  disabled={busy}
                  onChange={(event) => change({ ...pair, [key]: { ...value, port: event.target.valueAsNumber } })}
                />
              </label>
              <label className="ad-field">
                {t("mail.add.security")}
                <SelectControl
                  className="ad-input"
                  value={value.security}
                  disabled={busy}
                  onChange={(event) => {
                    const security = event.target.value === "tls" ? "tls" : "starttls";
                    const port = key === "imap" ? (security === "tls" ? 993 : 143) : security === "tls" ? 465 : 587;
                    change({ ...pair, [key]: { ...value, security, port } });
                  }}
                >
                  <option value="tls">{t("mail.add.tls")}</option>
                  <option value="starttls">{t("mail.add.starttls")}</option>
                </SelectControl>
              </label>
            </fieldset>
          );
        })}
        {children}
      </details>
      {missing.length > 0 && (
        <p>
          {template && missing.length === 2
            ? t("mail.setup.allowBoth")
            : t("mail.setup.allowHint", { hosts: missing.join(", ") })}
        </p>
      )}
      <div className="ad-actions">
        {(service || !selected || draft) && (
          <Button
            variant="filled"
            type="submit"
            disabled={
              busy || !portsValid || (!service && !changed) || (missing.length ? !workspace : !option?.available)
            }
          >
            {t(missing.length ? "mail.setup.allowServers" : service ? "mail.services.save" : "mail.setup.publish")}
          </Button>
        )}
        {draft && (
          <Button disabled={busy} onClick={() => change()}>
            {t("mail.setup.discard")}
          </Button>
        )}
        {!service && !draft && selected && (
          <Button disabled={busy} onClick={() => void save(true)}>
            {t("mail.setup.remove")}
          </Button>
        )}
      </div>
      {error && (
        <p className="ad-error" role="alert">
          {error}
        </p>
      )}
      {notice && (
        <p>
          <output>{notice}</output>
        </p>
      )}
    </form>
  );
}
