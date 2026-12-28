import { CapabilityRefusal } from "@open-workspace/client-core/capabilities";
import { useT } from "@open-workspace/client-core/i18n";
import { PersonChip } from "@open-workspace/client-core/people/PersonCard";
import { errorText } from "@open-workspace/client-core/shell";
import { Button } from "@open-workspace/client-core/ui/Button";
import { SelectControl } from "@open-workspace/client-core/ui/Select";
import { TextField } from "@open-workspace/client-core/ui/TextField";
import { hostAllowed } from "@open-workspace/mail-contracts";
import type { MailOverview, MailServerPreset, MailService, MailServiceDirectory } from "@open-workspace/mail-contracts";
import { useEffect, useState } from "react";
import type { ReactNode } from "react";
import { mailApi } from "./api";
import { MailMember } from "./MailMember";
import { SetupServers } from "./SetupServers";

type Props = { overview: MailOverview; reload(): void };
type Directory = MailServiceDirectory;

function useDirectorySave(reload: () => void) {
  const t = useT();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  async function save(directory: Directory) {
    if (busy) return false;
    setBusy(true);
    setError("");
    try {
      await mailApi.setExternalPolicy({ directory });
      reload();
      return true;
    } catch (failure) {
      const field = failure instanceof CapabilityRefusal && (failure.detail as { field?: string })?.field;
      setError(
        field === "bindings"
          ? t("mail.services.bound")
          : field === "directory"
            ? t("mail.services.invalid")
            : errorText(failure),
      );
      return false;
    } finally {
      setBusy(false);
    }
  }
  return { busy, save, error };
}

export function PrimaryMailbox({ overview, reload, user, address }: Props & { user: string; address: string }) {
  const t = useT();
  const { busy, save, error } = useDirectorySave(reload);
  const directory = overview.directory;
  if (!directory) return null;
  const primary = directory.primary.find((row) => row.user === user)?.address === address;
  return (
    <div>
      {primary ? (
        <strong>{t("mail.services.primary")}</strong>
      ) : (
        <Button
          size="sm"
          disabled={busy}
          onClick={() =>
            void save({
              ...directory,
              primary: [...directory.primary.filter((row) => row.user !== user), { user, address }],
            })
          }
        >
          {t("mail.services.setPrimary")}
        </Button>
      )}
      {error && (
        <p className="ad-error" role="alert">
          {error}
        </p>
      )}
    </div>
  );
}

export function ServiceForm({
  overview,
  reload,
  initial,
  editing,
  onSaved,
  onDraft,
}: Props & {
  initial: MailService;
  editing?: boolean;
  onSaved(service: MailService): void;
  onDraft?(service: MailService): void;
}) {
  const t = useT();
  const [item, setItem] = useState(initial);
  const [original] = useState(initial);
  const [version] = useState(overview.directory?.version);
  const [working, setWorking] = useState(false);
  const [error, setError] = useState("");
  const { busy, save, error: failure } = useDirectorySave(reload);
  const directory = overview.directory;
  const connected = overview.connected;
  if (!directory || !connected) return null;
  const locked = busy || working;
  const option = connected.providers.find((entry) => entry.provider === item.provider);
  function change(patch: Partial<MailService>) {
    const next = { ...item, ...patch };
    setItem(next);
    setError("");
    onDraft?.(next);
  }
  async function submit(preset?: MailServerPreset) {
    if (!directory || busy) return;
    const domain = item.domain.trim().toLowerCase();
    const name = item.name.trim();
    const rest = directory.services.filter((entry) => !editing || entry.domain !== initial.domain);
    if (!domain || !name || rest.some((entry) => entry.domain === domain)) {
      setError(t("mail.services.invalid"));
      return;
    }
    const service = { ...item, domain, name, preset };
    if (await save({ ...directory, version: version ?? directory.version, services: [...rest, service] }))
      onSaved(service);
  }
  return (
    <div className="ml-setup-stack ml-service-editor">
      <div className="ml-setup-pair">
        <label className="ad-field">
          {t("mail.services.name")}
          <TextField
            className="ad-input"
            maxLength={100}
            value={item.name}
            disabled={locked}
            onChange={(event) => change({ name: event.target.value })}
          />
        </label>
        <label className="ad-field">
          {t("mail.services.domain")}
          <TextField
            className="ad-input"
            dir="ltr"
            value={item.domain}
            maxLength={253}
            disabled={locked || editing}
            onChange={(event) => change({ domain: event.target.value })}
          />
        </label>
      </div>
      <details open={item.departments.length + item.members.length > 0 || undefined}>
        <summary>{t("mail.services.scope")}</summary>
        <p className="ad-hint">{t("mail.services.scopeHint")}</p>
        <div className="ad-actions">
          {item.departments
            .filter((id) => !overview.departments?.some((department) => department.id === id))
            .map((id) => (
              <div className="ad-actions" key={id}>
                <span>{t("mail.services.missingDepartment", { id })}</span>
                <Button
                  size="sm"
                  disabled={locked}
                  onClick={() => change({ departments: item.departments.filter((entry) => entry !== id) })}
                >
                  {t("mail.services.remove")}
                </Button>
              </div>
            ))}
          {overview.departments?.map((department) => (
            <label key={department.id}>
              <input
                type="checkbox"
                checked={item.departments.includes(department.id)}
                disabled={locked}
                onChange={(event) =>
                  change({
                    departments: event.target.checked
                      ? [...item.departments, department.id]
                      : item.departments.filter((id) => id !== department.id),
                  })
                }
              />
              {department.displayPath}
            </label>
          ))}
        </div>
        <MailMember
          label={t("mail.admin.person")}
          value=""
          exclude={item.members}
          onChange={(id) => {
            if (id && !locked) change({ members: [...item.members, id] });
          }}
        />
        {item.members.map((id) => (
          <div className="ad-actions" key={id}>
            <PersonChip id={id} />
            <Button
              size="sm"
              disabled={locked}
              onClick={() => change({ members: item.members.filter((user) => user !== id) })}
            >
              {t("mail.services.remove")}
            </Button>
          </div>
        ))}
      </details>
      {!option?.available && <p className="ad-hint">{option?.reason}</p>}
      {item.provider === "imap" ? (
        <SetupServers
          option={option}
          allowed={connected.imapServers}
          reload={reload}
          onDirty={ignoreDirty}
          busy={locked}
          onBusy={setWorking}
          service={{
            preset: original.preset,
            save: submit,
            onDraft: (preset) => change({ preset: preset ?? original.preset }),
          }}
        >
          <Button href="#/admin/p/mail.settings/external?provider=imap" target="_blank" rel="noopener">
            {t("mail.setup.imapSettings")}
          </Button>
        </SetupServers>
      ) : (
        <Button variant="filled" disabled={locked || !option?.available} onClick={() => void submit()}>
          {t("mail.services.save")}
        </Button>
      )}
      {(error || failure) && (
        <p role="alert" className="ad-error">
          {error || failure}
        </p>
      )}
    </div>
  );
}
function ignoreDirty() {}

function ServiceIdentity({
  item,
  ready,
}: {
  item: Pick<MailService, "name" | "domain" | "provider" | "enabled">;
  ready: boolean;
}) {
  const t = useT();
  return (
    <>
      <div className="ml-service-identity">
        <strong>{item.name}</strong>
        <p>
          {item.domain} · {t(`mail.provider.${item.provider}`)}
        </p>
      </div>
      <span className={`ad-status${!item.enabled || !ready ? " not_loaded" : ""}`}>
        {t(!item.enabled ? "mail.services.disabled" : ready ? "mail.services.enabled" : "mail.services.pending")}
      </span>
    </>
  );
}

export function MailServiceSummary({ overview }: { overview: MailOverview }) {
  const t = useT();
  const services = overview.serviceSummary ?? [];
  const totals = overview.totals;
  const [rules, setRules] = useState<{ inbound: string; outbound: boolean }>();
  const [failure, setFailure] = useState("");
  useEffect(() => {
    if (!overview.ready) return;
    let current = true;
    void mailApi.externalRules({ scope: "organization" }).then(
      (result) => {
        if (current) setRules(result.effective);
      },
      (cause) => {
        if (current) setFailure(errorText(cause));
      },
    );
    return () => {
      current = false;
    };
  }, [overview.ready]);
  return (
    <section className="ml-setup-stack ml-services" aria-label={t("mail.admin.tabs.external")}>
      {totals && (
        <p className="ad-hint">
          {t("mail.services.totals", {
            services: services.length + Number(overview.configured),
            connected: totals.connected,
            native: overview.accounts,
            shared: totals.shared,
            reconnect: totals.reconnect,
          })}
        </p>
      )}
      {services.map((item) => (
        <div key={item.domain} className="ml-service">
          <div className="ad-actions">
            <ServiceIdentity item={item} ready={item.ready} />
            <Button href={`#/admin/p/mail.settings/external?domain=${encodeURIComponent(item.domain)}`}>
              {t("mail.services.manage")}
            </Button>
          </div>
        </div>
      ))}
      {overview.configured && (
        <div className="ml-service ad-actions">
          <div className="ml-service-identity">
            <strong>{t("mail.setup.hosted")}</strong>
            <p>{overview.domains.join(", ")}</p>
            {rules && (
              <p>
                {t("mail.setup.step.send")} ·{" "}
                {t(
                  !rules.outbound
                    ? "mail.routing.deny"
                    : overview.gatewayEnabled
                      ? "mail.setup.relay"
                      : "mail.setup.directSend",
                )}
              </p>
            )}
            {rules && (
              <p>
                {t("mail.setup.step.receive")} ·{" "}
                {t(rules.inbound === "internal" ? "mail.setup.internal" : "mail.services.checkMx")}
              </p>
            )}
          </div>
          <Button href="#/admin/p/mail.settings/external?provider=native">{t("mail.admin.tabs.server")}</Button>
          <Button href="#/admin/p/mail.settings/rules">{t("mail.admin.tabs.rules")}</Button>
          <Button href="#/admin/p/mail.settings/delivery">{t("mail.admin.tabs.delivery")}</Button>
        </div>
      )}
      {failure && (
        <p role="alert" className="ad-error">
          {failure}
        </p>
      )}
    </section>
  );
}

export function MailServices({ overview, reload, add }: Props & { add?: ReactNode }) {
  const t = useT();
  const directory = overview.directory;
  const [editing, setEditing] = useState<MailService>();
  const [removing, setRemoving] = useState<string>();
  const [query, setQuery] = useState(() => new URLSearchParams(location.hash.split("?")[1]).get("domain") ?? "");
  const [state, setState] = useState("");
  const [provider, setProvider] = useState("");
  const { busy, save, error } = useDirectorySave(reload);
  if (!directory) return null;
  const term = query.trim().toLowerCase();
  const services = directory.services.filter(
    (item) =>
      (!state || item.enabled === (state === "enabled")) &&
      (!provider || provider === item.provider) &&
      [item.domain, item.name].some((value) => value.toLowerCase().includes(term)),
  );
  const locked = busy || !!editing;
  return (
    <section className="ml-setup-stack ml-services" aria-label={t("mail.admin.tabs.external")}>
      <div className="ad-actions">
        {add}
        <Button href="#/admin/p/mail.settings/setup?suggestion=1">{t("mail.setup.defaults")}</Button>
        <label className="ad-switch">
          <input
            type="checkbox"
            role="switch"
            checked={directory.additional}
            aria-checked={directory.additional}
            disabled={locked}
            onChange={(event) => void save({ ...directory, additional: event.target.checked })}
          />
          {t("mail.services.additional")}
        </label>
      </div>
      {directory.services.length > 0 && (
        <div className="ad-actions">
          <TextField
            className="ad-input"
            type="search"
            aria-label={t("mail.services.find")}
            placeholder={t("mail.services.find")}
            value={query}
            onChange={(event) => setQuery(event.target.value)}
          />
          <ProviderFilter value={provider} onChange={setProvider} />
          <SelectControl
            className="ad-input"
            aria-label={t("mail.admin.state")}
            value={state}
            onChange={(event) => setState(event.target.value)}
          >
            <option value="">{t("mail.services.allStates")}</option>
            <option value="enabled">{t("mail.services.enabled")}</option>
            <option value="disabled">{t("mail.services.disabled")}</option>
          </SelectControl>
        </div>
      )}
      {services.map((item) => {
        const option = overview.connected?.providers.find((row) => row.provider === item.provider);
        const ready =
          option?.available &&
          (!item.preset ||
            [item.preset.smtp, item.preset.imap].every((endpoint) =>
              hostAllowed(endpoint.host, overview.connected?.imapServers ?? []),
            ));
        return (
          <div key={item.domain} className="ml-service">
            <div className="ad-actions">
              <ServiceIdentity item={item} ready={!!ready} />
              <Button
                disabled={busy || (!!editing && editing.domain !== item.domain)}
                onClick={() => {
                  setRemoving(undefined);
                  setEditing(editing ? undefined : item);
                }}
              >
                {t(editing?.domain === item.domain ? "mail.services.cancel" : "mail.services.edit")}
              </Button>
              <Button
                disabled={locked}
                onClick={() =>
                  void save({
                    ...directory,
                    services: directory.services.map((row) =>
                      row.domain === item.domain ? { ...row, enabled: !row.enabled } : row,
                    ),
                  })
                }
              >
                {t(item.enabled ? "mail.services.disable" : "mail.services.enable")}
              </Button>
              <Button disabled={locked || removing === item.domain} onClick={() => setRemoving(item.domain)}>
                {t("mail.services.remove")}
              </Button>
            </div>
            {editing?.domain === item.domain && (
              <ServiceForm
                editing
                initial={editing}
                overview={overview}
                reload={reload}
                onSaved={() => setEditing(undefined)}
              />
            )}
            {removing === item.domain && (
              <div className="ad-actions">
                <span>{t("mail.services.confirm", { domain: item.domain })}</span>
                <Button
                  disabled={busy}
                  onClick={() =>
                    void save({
                      ...directory,
                      services: directory.services.filter((row) => row.domain !== item.domain),
                    }).then((ok) => {
                      if (ok) setRemoving(undefined);
                    })
                  }
                >
                  {t("mail.services.remove")}
                </Button>
                <Button disabled={busy} onClick={() => setRemoving(undefined)}>
                  {t("mail.services.cancel")}
                </Button>
              </div>
            )}
          </div>
        );
      })}
      {error && (
        <p role="alert" className="ad-error">
          {error}
        </p>
      )}
    </section>
  );
}

export function ProviderFilter({ value, onChange }: { value: string; onChange(value: string): void }) {
  const t = useT();
  return (
    <SelectControl
      className="ad-input"
      aria-label={t("mail.admin.provider")}
      value={value}
      onChange={(event) => onChange(event.target.value)}
    >
      <option value="">{t("mail.services.allProviders")}</option>
      {(["gmail", "microsoft", "imap"] as const).map((id) => (
        <option key={id} value={id}>
          {t(`mail.provider.${id}`)}
        </option>
      ))}
    </SelectControl>
  );
}
