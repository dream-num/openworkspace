import { useSession } from "@open-workspace/client-core/account";
import { useOrganizationAdminLink } from "@open-workspace/client-core/admin";
import { callCapability } from "@open-workspace/client-core/capabilities";
import { useT } from "@open-workspace/client-core/i18n";
import { errorText } from "@open-workspace/client-core/shell";
import { Button } from "@open-workspace/client-core/ui/Button";
import { IconButton } from "@open-workspace/client-core/ui/IconButton";
import {
  Building,
  ChevronRight,
  CircleHelp,
  Copy,
  ExternalLink,
  Globe,
  Link,
  Mail,
  MailOpen,
  Send,
  ShieldCheck,
  Users,
} from "@open-workspace/client-core/ui/icons";
import { scheduleLoad } from "@open-workspace/client-core/ui/lifecycle";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { Radio } from "@open-workspace/client-core/ui/Radio";
import { SelectControl } from "@open-workspace/client-core/ui/Select";
import { TextField } from "@open-workspace/client-core/ui/TextField";
import { Tooltip } from "@open-workspace/client-core/ui/Tooltip";
import type { MailSenderView } from "@open-workspace/core/notification";
import type { MailGatewayConfig, MailOverview, MailPolicyView, MailService } from "@open-workspace/mail-contracts";
import { Fragment, useEffect, useId, useRef, useState } from "react";
import type { ReactNode } from "react";
import { DeliveryTest, DeliverabilityAdmin } from "./AdminDeliverability";
import { GatewayAdmin } from "./AdminMailPolicies";
import { mailApi } from "./api";
import { ServiceForm } from "./MailServices";
import { workMailProvider, workMailProviders } from "./provider-brands";
import { MailProviderMark } from "./ProviderMark";
import { SetupServers } from "./SetupServers";
import { SyncSettings } from "./SyncSettings";
import "./setup.css";

const services = [
  { brand: "gmail", labelKey: "mail.add.gmail" },
  { brand: "microsoft", labelKey: "mail.add.microsoft" },
  ...workMailProviders,
  { brand: "custom", labelKey: "mail.setup.other" },
] as const;
type Service = (typeof services)[number]["brand"];
const paths = { existing: Link, hosted: MailOpen };
type Path = keyof typeof paths;
type Inbound = "gateway" | "scan" | "direct" | "internal";
type Location = "ows" | "dns" | "provider" | "network" | "filter" | "relay";
const nodes = {
  outside: Globe,
  gateway: ShieldCheck,
  ingress: Building,
  scan: ShieldCheck,
  inbox: MailOpen,
  member: Users,
  recipient: Mail,
  relay: Send,
};
const routes: Record<Inbound, (keyof typeof nodes)[]> = {
  gateway: ["outside", "gateway", "inbox"],
  scan: ["outside", "ingress", "scan", "inbox"],
  direct: ["outside", "inbox"],
  internal: ["member", "inbox"],
};

function Task({ at, title, help, children }: { at: Location; title: string; help?: string; children?: ReactNode }) {
  const t = useT();
  const [expanded, setExpanded] = useState(false);
  return (
    <section className="ml-setup-task">
      <h4>
        <span data-place={at}>{t(`mail.setup.at.${at}`)}</span>
        {title}
        {help && <SetupHelp title={title} help={help} expanded={expanded} toggle={() => setExpanded(!expanded)} />}
      </h4>
      {help && expanded && (
        <p className="ml-setup-explanation">
          <output>{help}</output>
        </p>
      )}
      {children}
    </section>
  );
}

/** Leave the guide open when another admin page owns the settings. */
function OpenSettings({ href, children }: { href: string; children: ReactNode }) {
  const t = useT();
  return (
    <Button
      variant="outlined"
      size="sm"
      icon={ExternalLink}
      href={href}
      target="_blank"
      rel="noopener"
      title={t("mail.setup.newTab")}
    >
      {children}
    </Button>
  );
}

function CopyValue({ label, value }: { label: string; value: string }) {
  const t = useT();
  const [copied, setCopied] = useState("");
  const [failed, setFailed] = useState(false);
  async function copy() {
    try {
      await navigator.clipboard.writeText(value);
      setCopied(value);
      setFailed(false);
    } catch {
      setFailed(true);
    }
  }
  return (
    <div className="ml-setup-copy">
      <span>{label}</span>
      <code dir="ltr">{value}</code>
      <Button icon={Copy} size="sm" onClick={() => void copy()}>
        {t(copied === value ? "mail.admin.deliverability.copied" : "mail.admin.deliverability.copy")}
      </Button>
      {failed && <output>{t("mail.setup.copyFailed")}</output>}
    </div>
  );
}

function Flow({ steps }: { steps: (keyof typeof nodes)[] }) {
  const t = useT();
  return (
    <fieldset className="ml-setup-flow ow-group" aria-label={t("mail.setup.flow")}>
      {steps.map((key, index) => {
        const Icon = nodes[key];
        const node = (
          <span>
            <Icon size={22} aria-hidden="true" />
            {t(`mail.setup.node.${key}`)}
          </span>
        );
        return (
          <Fragment key={index}>
            {index > 0 && <ChevronRight size={18} aria-hidden="true" />}
            {key === "gateway" || key === "scan" || key === "relay" ? (
              <Tooltip content={t(`mail.setup.${key}Help`)} delay={150}>
                {node}
              </Tooltip>
            ) : (
              node
            )}
          </Fragment>
        );
      })}
    </fieldset>
  );
}

function SetupHelp({
  title,
  help,
  expanded,
  toggle,
}: {
  title: string;
  help: string;
  expanded: boolean;
  toggle: () => void;
}) {
  const t = useT();
  const id = useId();
  return (
    <Tooltip
      content={
        <span role="tooltip" id={id}>
          {help}
        </span>
      }
      delay={150}
    >
      <IconButton
        icon={CircleHelp}
        label={t("mail.setup.explain", { title })}
        title=""
        size="sm"
        aria-expanded={expanded}
        aria-describedby={id}
        onClick={toggle}
        onKeyDown={(event) => {
          if (expanded && event.key === "Escape") toggle();
        }}
      />
    </Tooltip>
  );
}

function Receiving({
  domain,
  route,
  select,
  host,
  setHost,
  busy,
  children,
}: {
  children: ReactNode;
  busy: boolean;
  domain: string;
  route: Inbound;
  select: (route: Inbound) => void;
  host: string;
  setHost: (host: string) => void;
}) {
  const t = useT();
  const [help, setHelp] = useState<Inbound>();
  return (
    <>
      <fieldset className="ml-setup-options" disabled={busy} aria-label={t("mail.setup.receiveQuestion")}>
        {(["gateway", "scan", "direct", "internal"] as const).map((key) => (
          <div className="ml-setup-choice" key={key}>
            <Radio
              name="ml-inbound"
              checked={key === route}
              onChange={() => {
                select(key);
                setHelp(undefined);
              }}
              label={t(`mail.setup.${key}`)}
            />
            <SetupHelp
              title={t(`mail.setup.${key}`)}
              help={t(`mail.setup.${key}Help`)}
              expanded={help === key}
              toggle={() => setHelp(help === key ? undefined : key)}
            />
          </div>
        ))}
      </fieldset>
      {help && (
        <p className="ml-setup-explanation">
          <output>
            <strong>{t(`mail.setup.${help}`)}</strong> · {t(`mail.setup.${help}Help`)}
          </output>
        </p>
      )}
      <Flow steps={routes[route]} />
      {children}
      {route !== "internal" && (
        <>
          {route === "gateway" && (
            <Task at="filter" title={t("mail.setup.forward")}>
              <p>{t("mail.setup.forwardHint")}</p>
              <details>
                <summary>{t("mail.brand.awsSes")}</summary>
                <p>{t("mail.services.sesReceive")}</p>
              </details>
              {domain && <CopyValue label={t("mail.admin.deliverability.domain")} value={domain} />}
            </Task>
          )}
          <Task at="network" title={t("mail.setup.ingress")}>
            <p>{t(route === "gateway" ? "mail.setup.allowGateway" : "mail.setup.allowPublic")}</p>
            {route === "direct" && <p className="ml-setup-warning">{t("mail.setup.directHelp")}</p>}
            {route === "scan" && (
              <>
                <p>{t("mail.setup.scanHint")}</p>
                <details>
                  <summary>{t("mail.setup.scannerConfig")}</summary>
                  <p>{t("mail.setup.example")}</p>
                  <CopyValue
                    label={t("mail.setup.spam")}
                    value={"WORKSPACE_MAIL_RSPAMD_URL=http://rspamd:11333\nWORKSPACE_MAIL_RSPAMD_FAIL_MODE=closed"}
                  />
                  <CopyValue label={t("mail.setup.virus")} value="WORKSPACE_MAIL_CLAMAV_ADDR=clamd:3310" />
                  <p>{t("mail.setup.failMode")}</p>
                </details>
              </>
            )}
          </Task>
          <Task at="ows" title={t(route === "gateway" ? "mail.setup.gatewayHost" : "mail.setup.mailHost")}>
            <TextField
              className="ad-input"
              value={host}
              dir="ltr"
              aria-label={t(route === "gateway" ? "mail.setup.gatewayHost" : "mail.setup.mailHost")}
              placeholder={t(route === "gateway" ? "mail.setup.mxExample" : "mail.setup.mailExample")}
              onChange={(event) => setHost(event.target.value.trim())}
            />
            <p>{t("mail.setup.mxHint")}</p>
          </Task>
        </>
      )}
    </>
  );
}

/** The incoming plan is local. Only the explicit organization action writes a rule. */
function useSetupRules(step?: string) {
  const t = useT();
  const [view, setView] = useState<MailPolicyView>();
  const [gateway, setGateway] = useState<MailGatewayConfig>();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [revision, refresh] = useState(0);
  useEffect(
    () =>
      scheduleLoad(() => {
        setView(undefined);
        setError("");
        if (!step) return;
        let current = true;
        void Promise.all([mailApi.externalRules({ scope: "organization" }), mailApi.gateway()]).then(
          ([result, saved]) => {
            if (current) {
              setView(result);
              setGateway(saved);
            }
          },
          (failure) => {
            if (current) setError(errorText(failure));
          },
        );
        return () => {
          current = false;
        };
      }),
    [step, revision],
  );

  async function updateRule(change: { inbound: "internal" } | { outbound: boolean }) {
    if (!view || busy) return;
    setBusy(true);
    setError("");
    try {
      // The capability replaces all overrides. Retain the outbound rule and any domain list verbatim.
      const written = await mailApi.updateExternalRules({
        scope: "organization",
        version: view.version,
        ...view.own,
        ...change,
      });
      const next = await mailApi.externalRules({ scope: "organization" }).catch(() => undefined);
      if (!next || next.version !== written.version) {
        setError(t(next ? "mail.routing.changedAgain" : "mail.routing.unverified"));
      } else setView(next);
    } catch (failure) {
      setError((failure as { code?: string }).code === "conflict" ? t("mail.routing.conflict") : errorText(failure));
    } finally {
      setBusy(false);
    }
  }
  return { view, gateway, error, busy, updateRule, refresh: () => refresh((value) => value + 1) };
}

type Domain = { domain: string; record: string; verifiedAt?: number };

function DomainSetup({
  overview,
  domainsLink,
  domain,
  select,
  reload,
}: {
  overview: MailOverview;
  domainsLink?: string;
  domain: string;
  select: (domain: string) => void;
  reload: () => void;
}) {
  const t = useT();
  const [list, setList] = useState<Domain[]>();
  const [name, setName] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const [revision, refresh] = useState(0);
  useEffect(() => {
    if (!domainsLink) return;
    const controller = new AbortController();
    const { signal } = controller;
    void callCapability<Domain[]>("organization.domain.list", {}, { signal }).then(
      (answer) => {
        if (!signal.aborted) setList(answer);
      },
      (failure) => {
        if (!signal.aborted) setError(errorText(failure));
      },
    );
    return () => controller.abort();
  }, [domainsLink, revision]);
  const domains = [...new Set([...overview.domains, ...(list ?? []).map((row) => row.domain)])];
  const selected = list?.find((row) => row.domain === domain);
  const verified =
    selected?.verifiedAt || overview.verifiedDomains?.some((row) => row.domain === domain && row.verified);
  async function updateDomain(action: "add" | "verify") {
    if (busy) return;
    setBusy(true);
    setError("");
    try {
      if (action === "add") {
        const entry = await callCapability<Domain>("organization.domain.add", { domain: name.trim() });
        select(entry.domain);
        setName("");
      } else {
        await callCapability("organization.domain.verify", { domain });
      }
      refresh((value) => value + 1);
      reload();
    } catch (failure) {
      setError(errorText(failure));
    } finally {
      setBusy(false);
    }
  }
  return (
    <>
      <Task at="ows" title={t("mail.setup.chooseDomain")}>
        {domains.length > 0 && (
          <label className="ad-field">
            {t("mail.admin.deliverability.domainSelect")}
            <SelectControl
              className="ad-input"
              value={domain}
              disabled={busy}
              onChange={(event) => select(event.target.value)}
            >
              <option value="">{t("mail.setup.chooseDomain")}</option>
              {domains.map((name) => (
                <option key={name} value={name}>
                  {name}
                </option>
              ))}
            </SelectControl>
          </label>
        )}
        {domainsLink ? (
          <div className="ad-actions">
            <OpenSettings href={domainsLink}>{t("mail.admin.manageDomains")}</OpenSettings>
            <Button
              size="sm"
              onClick={() => {
                setError("");
                refresh((value) => value + 1);
                reload();
              }}
            >
              {t("mail.admin.checkAgain")}
            </Button>
          </div>
        ) : (
          <p>{t("mail.admin.askForDomain")}</p>
        )}
        {domainsLink && !list && !error && <LoadingBar label={t("mail.admin.loading")} />}
        {domainsLink && list && !selected && (
          <form
            className="ad-filters"
            onSubmit={(event) => {
              event.preventDefault();
              void updateDomain("add");
            }}
          >
            <label className="ad-field">
              {t("mail.setup.newDomain")}
              <TextField
                className="ad-input"
                dir="ltr"
                required
                disabled={busy}
                value={name}
                placeholder={t("mail.admin.deliverability.domainPlaceholder")}
                onChange={(event) => setName(event.target.value)}
              />
            </label>
            <Button type="submit" variant="outlined" disabled={busy || !name.trim()}>
              {t("mail.setup.addDomain")}
            </Button>
          </form>
        )}
      </Task>
      {verified ? (
        <p className="ad-status">{t("mail.admin.domainVerified")}</p>
      ) : (
        <>
          <Task at="dns" title={t("mail.setup.verifyDomain")}>
            <p>{t("mail.setup.txt")}</p>
            {selected && <CopyValue value={selected.record} label={t("mail.setup.record")} />}
          </Task>
          {selected && (
            <Task at="ows" title={t("mail.setup.verify")}>
              <p>{t("mail.setup.verifyHint")}</p>
              <Button variant="outlined" disabled={busy} onClick={() => void updateDomain("verify")}>
                {t("mail.setup.verify")}
              </Button>
            </Task>
          )}
        </>
      )}
      {error && (
        <p className="ad-error" role="alert">
          {error}
        </p>
      )}
      <Task at="ows" title={t("mail.setup.assign")}>
        <p>{t("mail.setup.assignHint")}</p>
        {(!overview.ready || !overview.domains.includes(domain)) && <p>{t("mail.setup.connectServer")}</p>}
        {overview.mode === "test" && <p className="ml-setup-warning">{t("mail.admin.thisMachine")}</p>}
        <div className="ad-actions">
          <OpenSettings href="#/admin/p/mail.settings/server">{t("mail.admin.tabs.server")}</OpenSettings>
          <OpenSettings href="#/admin/p/mail.settings/mailboxes">{t("mail.admin.tabs.mailboxes")}</OpenSettings>
        </div>
      </Task>
    </>
  );
}

function Notifications() {
  const t = useT();
  const link = useOrganizationAdminLink("#/admin/p/outbound.settings");
  const [view, setView] = useState<MailSenderView>();
  const [error, setError] = useState("");
  const [revision, refresh] = useState(0);
  useEffect(() => {
    if (!link) return;
    const controller = new AbortController();
    const { signal } = controller;
    void callCapability<MailSenderView>("outbound.sender.get", {}, { signal }).then(
      (answer) => {
        if (!signal.aborted) {
          setView(answer);
          setError("");
        }
      },
      (failure) => {
        if (!signal.aborted) setError(errorText(failure));
      },
    );
    return () => controller.abort();
  }, [link, revision]);
  return (
    <div className="ad-actions">
      <strong>{t("mail.setup.system")}</strong>
      {link ? (
        <>
          {view && (
            <span>
              {t(`mail.setup.${view.state}`)} · {view.from?.address} {t(`mail.setup.route.${view.route}`)}
            </span>
          )}
          {error && (
            <span className="ad-error" role="alert">
              {error}
            </span>
          )}
          {!view && !error && <LoadingBar label={t("mail.admin.loading")} />}
          <OpenSettings href={link}>{t("mail.setup.openSender")}</OpenSettings>
          <Button size="sm" onClick={() => refresh((value) => value + 1)}>
            {t("mail.admin.checkAgain")}
          </Button>
        </>
      ) : (
        <span>{t("mail.setup.askOwner")}</span>
      )}
    </div>
  );
}

function ProviderSetup({
  service,
  connected,
  busy,
  onBusy,
  onDirty,
  reload,
}: {
  service: Service;
  connected: MailOverview["connected"];
  busy: boolean;
  onBusy: (busy: boolean) => void;
  onDirty: (dirty: boolean) => void;
  reload: () => void;
}) {
  const t = useT();
  const provider = service === "gmail" || service === "microsoft" ? service : "imap";
  const connection = connected?.providers.find((entry) => entry.provider === provider);
  const blocked = connected?.allowed === false || connected?.allowedProviders?.includes(provider) === false;
  const servers = connected?.imapServers ?? [];
  const settings = (
    <div className="ad-actions">
      <OpenSettings href={`#/admin/p/mail.settings/external?provider=${provider === "gmail" ? "google" : provider}`}>
        {t(provider !== "imap" ? "mail.setup.configure" : "mail.setup.imapSettings")}
      </OpenSettings>
      <Button size="sm" onClick={reload}>
        {t("mail.admin.checkAgain")}
      </Button>
    </div>
  );
  const registration = (
    <Task at="provider" title={t("mail.setup.oauth")}>
      <p>{t("mail.setup.register")}</p>
      {connected?.redirectUri && <CopyValue label={t("mail.admin.redirectUri")} value={connected.redirectUri} />}
    </Task>
  );
  if (blocked || (provider === "imap" && servers.length > 0 && !connection?.available)) {
    return (
      <Task at="ows" title={t("mail.setup.policy")}>
        <p>
          <output>{connection?.reason}</output>
        </p>
        {settings}
      </Task>
    );
  }
  if (provider !== "imap")
    return (
      <>
        {!connection?.application && registration}
        <Task at="ows" title={t(connection?.available ? "mail.setup.ready" : "mail.setup.configure")}>
          {!connection?.available && (
            <p>{connection?.application ? connection.reason : t("mail.setup.oauthSettings")}</p>
          )}
          {settings}
        </Task>
      </>
    );
  const template = workMailProviders.find((entry) => entry.brand === service);
  return (
    <>
      <Task at="provider" title={t("mail.setup.access")}>
        <p>{t("mail.setup.enable")}</p>
      </Task>
      <Task at="ows" title={t("mail.setup.defaults")}>
        <SetupServers
          template={template}
          option={connection}
          allowed={servers}
          reload={reload}
          onDirty={onDirty}
          busy={busy}
          onBusy={onBusy}
        >
          {servers.length > 0 && <p>{t("mail.setup.allowed", { hosts: servers.join(", ") })}</p>}
          {service === "custom" && !connection?.oauth && registration}
          {settings}
        </SetupServers>
      </Task>
    </>
  );
}

interface Progress {
  path: Path;
  step: string;
  domain: string;
  plan?: Inbound;
  chosen?: Service;
  mx: string;
  host: string;
  entry?: MailService;
}

function useProgressKey() {
  const session = useSession();
  if (session === undefined) return;
  const principal = session?.principal;
  return principal?.workspace?.id && principal.user.id
    ? JSON.stringify(["mail-setup", principal.workspace.id, principal.user.id])
    : "";
}

function progress(key?: string): Progress | undefined {
  if (!key) return;
  try {
    const draft = JSON.parse(sessionStorage.getItem(key) ?? "null");
    if (
      draft &&
      (draft.path === "existing" || draft.path === "hosted") &&
      ["domain", "send", "receive", "connect", "review"].includes(draft.step)
    )
      return draft;
  } catch {
    /* Storage may be disabled. */
  }
}

function discard(key: string) {
  try {
    if (key) sessionStorage.removeItem(key);
  } catch {
    /* No draft is available when storage is disabled. */
  }
}

export function SetupEntry({ overview, compact }: { overview: MailOverview; compact?: boolean }) {
  const t = useT();
  const key = useProgressKey();
  const [discarded, setDiscarded] = useState<string>();
  if (key === undefined) return null;
  const draft = key === discarded ? undefined : progress(key);
  const href = draft ? "#/admin/p/mail.settings/setup?resume=1" : "#/admin/p/mail.settings/setup?new=1";
  if (compact)
    return (
      <Button variant="filled" href={href}>
        {t(draft ? "mail.services.resume" : "mail.services.add")}
      </Button>
    );
  const configured =
    overview.configured ||
    overview.serviceSummary?.length ||
    overview.connect?.some((item) => item.preset || (item.available && item.provider !== "imap"));
  return (
    <>
      <div className="ml-setup-launch">
        <div>
          <strong>
            {t(draft ? "mail.services.unfinished" : configured ? "mail.admin.tabs.external" : "mail.setup.title")}
          </strong>
          {draft ? (
            <p>
              {t(`mail.setup.${draft.path}`)} · {t(`mail.setup.step.${draft.step}`)}
            </p>
          ) : (
            !configured && <p>{t("mail.setup.intro")}</p>
          )}
        </div>
        <div className="ad-actions">
          {draft && (
            <Button
              onClick={() => {
                discard(key);
                setDiscarded(key);
              }}
            >
              {t("mail.services.discard")}
            </Button>
          )}
          <Button variant="filled" href={href}>
            {t(draft ? "mail.services.resume" : configured ? "mail.services.add" : "mail.setup.start")}
          </Button>
        </div>
      </div>
      <Notifications />
    </>
  );
}

type SetupProps = { overview: MailOverview; reload(): void; domainsLink?: string };

export function MailSetup(props: SetupProps) {
  const key = useProgressKey();
  return key === undefined ? null : <SetupGuide key={key} {...props} storageKey={key} />;
}

function SetupGuide({ overview, reload, domainsLink, storageKey: key }: SetupProps & { storageKey: string }) {
  const t = useT();
  const heading = useRef<HTMLHeadingElement>(null);
  const [params] = useState(() => new URLSearchParams(location.hash.split("?")[1]));
  // The deployment-wide suggestion remains a separate editor for installations without managed domains.
  const managed = !params.has("suggestion");
  const [draft] = useState(() => (managed && params.has("resume") ? progress(key) : undefined));
  const [path, setPath] = useState<Path>(draft?.path ?? (managed && overview.ready ? "hosted" : "existing"));
  const [step, setStep] = useState(draft?.step ?? (managed ? "pick" : "connect"));
  const [entry, setEntry] = useState<MailService | undefined>(draft?.entry);
  const [domain, setDomain] = useState(draft?.domain ?? overview.domains[0] ?? "");
  const [plan, setPlan] = useState<Inbound | undefined>(draft?.plan);
  const rules = useSetupRules(
    path === "hosted" && (step === "send" || step === "receive" || step === "review") ? step : undefined,
  );
  const internal = rules.view?.effective.inbound === "internal";
  const relay = rules.gateway?.ready;
  const relayed = relay && rules.gateway?.relayDomains?.includes(domain);
  const route = plan ?? (internal || relayed ? "internal" : "gateway");
  const pending = route === "internal" && !internal;
  const [mx, setMx] = useState(draft?.mx ?? "");
  const [host, setHost] = useState(draft?.host ?? "");
  const [dirty, setDirty] = useState(false);
  const [testing, setTesting] = useState(false);
  const locked = dirty || testing || rules.busy;
  const [chosen, setChosen] = useState<Service | undefined>(draft?.chosen);
  // Only public connection details are resumable. Relay passwords and account grants never enter storage.
  useEffect(() => {
    if (!managed || !key || step === "pick") return;
    if (path === "existing" && step === "review") {
      discard(key);
      return;
    }
    try {
      sessionStorage.setItem(key, JSON.stringify({ path, step, domain, plan, chosen, mx, host, entry }));
    } catch {
      /* Keep working in memory when storage is unavailable. */
    }
  }, [managed, key, path, step, domain, plan, chosen, mx, host, entry]);
  const imap = overview.connect?.find((option) => option.provider === "imap");
  const saved = workMailProvider(imap?.preset);
  const service = chosen ?? (managed ? undefined : (saved?.brand ?? (imap?.preset ? "custom" : undefined)));
  const provider = service === "gmail" || service === "microsoft" ? service : "imap";
  const preview =
    !managed && step === "connect" && provider === "imap" && service !== "custom" && service !== saved?.brand;
  const steps =
    path === "hosted"
      ? ["pick", "domain", "send", "receive", "review"]
      : managed
        ? ["pick", "connect", "review"]
        : ["connect", "review"];
  const index = steps.indexOf(step);
  const publicHost = route === "gateway" ? mx : host;
  function go(next: string) {
    if (locked) return;
    setStep(next);
    heading.current?.focus();
    heading.current?.scrollIntoView({ block: "nearest" });
  }
  useEffect(() => {
    window.addEventListener("focus", reload);
    return () => window.removeEventListener("focus", reload);
  }, [reload]);
  const employee =
    step === "connect" && service
      ? t(provider !== "imap" || imap?.oauth ? "mail.setup.employee.signIn" : "mail.setup.employee.code")
      : t(path === "hosted" && relayed ? "mail.setup.employee.relay" : `mail.setup.employee.${path}`);
  const choice = (key: Path) => {
    const Icon = paths[key];
    return (
      <label htmlFor={"ml-setup-path-" + key} className="ml-setup-path" data-selected={path === key}>
        <span>
          <Icon size={24} aria-hidden="true" />
        </span>
        <span>
          <strong>{t(`mail.setup.${key}`)}</strong>
          <span>{t(`mail.setup.${key}Hint`)}</span>
        </span>
        <Radio
          id={"ml-setup-path-" + key}
          name="ml-setup-path"
          checked={path === key}
          disabled={key === "hosted" && !overview.selfHosted}
          onChange={() => setPath(key)}
        />
      </label>
    );
  };
  return (
    <div className="ml-setup-guide">
      <aside>
        <nav aria-label={t("mail.setup.steps")}>
          {steps.map((item, position) => (
            <button
              key={item}
              type="button"
              aria-current={item === step ? "step" : undefined}
              disabled={
                (locked && item !== step) ||
                (managed && path === "existing" && (item === "review") !== (step === "review"))
              }
              onClick={() => go(item)}
            >
              <span>{position + 1}</span>
              {t(`mail.setup.step.${item}`)}
            </button>
          ))}
        </nav>
        <div className="ml-setup-member">
          <Users size={20} aria-hidden="true" />
          <strong>{t("mail.setup.employee")}</strong>
          <p>{employee}</p>
        </div>
      </aside>
      <div className="ml-setup-main">
        <h3 ref={heading} tabIndex={-1}>
          {t(managed || step !== "connect" ? `mail.setup.heading.${step}` : "mail.setup.defaults")}
        </h3>
        {step === "pick" && (
          <>
            <p>{t("mail.setup.pickHint")}</p>
            <fieldset className="ml-setup-stack">
              <legend>{t("mail.setup.mailboxes")}</legend>
              {choice("existing")}
              {choice("hosted")}
              {!overview.selfHosted && <p>{t("mail.admin.notOffered")}</p>}
            </fieldset>
          </>
        )}
        {step === "domain" && (
          <DomainSetup
            overview={overview}
            domain={domain}
            select={setDomain}
            domainsLink={domainsLink}
            reload={reload}
          />
        )}
        {step === "send" && rules.view && (
          <div className="ad-actions">
            <Button
              disabled={locked}
              onClick={() => void rules.updateRule({ outbound: !rules.view?.effective.outbound })}
            >
              {t(rules.view.effective.outbound ? "mail.services.pause" : "mail.services.allow")}
            </Button>
            <span className="ad-hint">{t("mail.services.scopeSend")}</span>
          </div>
        )}
        {step === "send" && (
          <GatewayAdmin
            domains={overview.domains.includes(domain) ? [domain] : []}
            guide={{
              onDirty: setDirty,
              onSaved: reload,
              onTesting: setTesting,
              flow: (relay) => (
                <>
                  <Flow steps={relay ? ["inbox", "relay", "recipient"] : ["inbox", "recipient"]} />
                  {relay && <Task at="relay" title={t("mail.setup.authorize")} help={t("mail.setup.relayHelp")} />}
                </>
              ),
            }}
          />
        )}
        {rules.error && (
          <div>
            <p className="ad-error" role="alert">
              {rules.error}
            </p>
            <Button onClick={rules.refresh}>{t("mail.routing.reload")}</Button>
          </div>
        )}
        {path === "hosted" &&
          (step === "send" || step === "receive" || step === "review") &&
          !rules.view &&
          !rules.error && <LoadingBar label={t("mail.routing.loading")} />}
        {step === "receive" && rules.view && (
          <Receiving
            domain={domain}
            route={route}
            select={setPlan}
            host={publicHost}
            busy={rules.busy}
            setHost={route === "gateway" ? setMx : setHost}
          >
            {route === "internal" ? (
              <Task at="ows" title={t("mail.setup.internalTitle")}>
                <p>{t(relayed ? "mail.setup.keepMx" : "mail.setup.internalHint")}</p>
                <div className="ad-actions">
                  {internal ? (
                    <output className="ad-status">{t("mail.setup.internalActive")}</output>
                  ) : (
                    <Button
                      variant="filled"
                      disabled={rules.busy || !!rules.error}
                      onClick={() => void rules.updateRule({ inbound: "internal" })}
                    >
                      {t("mail.setup.applyInternal")}
                    </Button>
                  )}
                  <OpenSettings href="#/admin/p/mail.settings/rules">{t("mail.setup.exceptions")}</OpenSettings>
                </div>
              </Task>
            ) : (
              internal && <p className="ml-setup-warning">{t("mail.setup.restricted")}</p>
            )}
          </Receiving>
        )}
        {step === "connect" && (
          <>
            <p>{t("mail.setup.keep")}</p>
            <fieldset className="ml-setup-services" aria-label={t("mail.setup.step.connect")}>
              {services.map(({ brand, labelKey }) => (
                <label key={brand} className="ml-setup-service" data-selected={service === brand}>
                  {brand === "custom" ? <Mail size={20} aria-hidden="true" /> : <MailProviderMark brand={brand} />}
                  <span>{t(labelKey)}</span>
                  <Radio
                    name="ml-service"
                    checked={service === brand}
                    disabled={locked}
                    onChange={() => {
                      setChosen(brand);
                      setEntry(undefined);
                    }}
                  />
                </label>
              ))}
            </fieldset>
            {managed && service && (
              <>
                {provider !== "imap" && (
                  <ProviderSetup
                    key={service}
                    service={service}
                    connected={overview.connected}
                    reload={reload}
                    busy={testing}
                    onBusy={setTesting}
                    onDirty={setDirty}
                  />
                )}
                <ServiceForm
                  key={service}
                  overview={overview}
                  reload={reload}
                  initial={
                    entry ?? {
                      domain: "",
                      provider,
                      enabled: true,
                      members: [],
                      departments: [],
                      name: service === "custom" ? "" : t(services.find((item) => item.brand === service)!.labelKey),
                      preset: workMailProviders.find((item) => item.brand === service)?.servers,
                    }
                  }
                  onDraft={setEntry}
                  onSaved={(value) => {
                    setEntry(value);
                    go("review");
                  }}
                />
              </>
            )}
            {!managed && service && (
              <ProviderSetup
                key={service}
                service={service}
                connected={overview.connected}
                reload={reload}
                busy={testing}
                onBusy={setTesting}
                onDirty={setDirty}
              />
            )}
          </>
        )}
        {step === "review" && path === "existing" && (
          <>
            {managed && entry && (
              <p>
                <output>
                  <strong>{entry.name}</strong> · {entry.domain} · {t("mail.admin.saved")}
                </output>
              </p>
            )}
            <Task at="ows" title={t("mail.setup.available")}>
              {overview.connect
                ?.filter((option) => (!managed && option.available) || option.provider === provider)
                .map((option) => (
                  <p key={option.provider}>
                    <strong>
                      {option.preset?.displayName ||
                        (option.preset && saved ? t(saved.labelKey) : t(`mail.provider.${option.provider}`))}
                    </strong>
                    {" · "}
                    {option.available ? t("mail.setup.ready") : option.reason}
                  </p>
                ))}
              {managed && entry?.preset && (
                <code>
                  {entry.preset.imap.host} · {entry.preset.smtp.host}
                </code>
              )}
              {!managed && imap?.preset && (
                <code>
                  {imap.preset.imap.host} · {imap.preset.smtp.host}
                </code>
              )}
              <Button size="sm" onClick={reload}>
                {t("mail.admin.checkAgain")}
              </Button>
            </Task>
            <SyncSettings />
            <Task at="ows" title={t("mail.setup.pilot")}>
              <p>{t("mail.setup.pilotHint")}</p>
              {overview.connect?.some((option) => option.available) && (
                <OpenSettings href="#/mail?setup=1">{t("mail.admin.openAdd")}</OpenSettings>
              )}
            </Task>
          </>
        )}
        {step === "review" && path === "hosted" && rules.view && (
          <>
            <Task at="ows" title={t("mail.setup.confirm")}>
              <dl className="ml-setup-summary">
                <dt>{t("mail.admin.deliverability.domain")}</dt>
                <dd>{domain || t("mail.setup.chooseDomain")}</dd>
                <dt>{t("mail.routing.inbound")}</dt>
                <dd>{t(`mail.routing.${rules.view.effective.inbound}`)}</dd>
                <dt>{t("mail.routing.outbound")}</dt>
                <dd>
                  {rules.view.effective.outbound
                    ? t(relay ? "mail.setup.relay" : "mail.setup.directSend")
                    : t("mail.routing.deny")}
                </dd>
                {relay && overview.domains.includes(domain) && (
                  <>
                    <dt>{t("mail.setup.domainRoute")}</dt>
                    <dd>
                      {t(
                        !relayed
                          ? "mail.setup.localDelivery"
                          : rules.view.effective.outbound
                            ? "mail.setup.relayDelivery"
                            : "mail.routing.deny",
                      )}
                    </dd>
                  </>
                )}
              </dl>
              {pending && (
                <Button variant="outlined" onClick={() => go("receive")}>
                  {t("mail.setup.pending")}
                </Button>
              )}
              {route !== "internal" && (
                <p className={internal ? "ml-setup-warning" : undefined}>
                  {t(internal ? "mail.setup.restricted" : "mail.setup.reviewHint")}
                </p>
              )}
              <OpenSettings href="#/admin/p/mail.settings/rules">{t("mail.admin.tabs.rules")}</OpenSettings>
            </Task>
            {route === "internal" && (!domain || !overview.ready || !overview.domains.includes(domain)) && (
              <Button variant="outlined" onClick={() => go("domain")}>
                {t("mail.setup.checkDomain")}
              </Button>
            )}
            {route === "internal" &&
              internal &&
              rules.view.effective.outbound &&
              domain &&
              (relay ? (
                <DeliverabilityAdmin
                  key={domain}
                  overview={overview}
                  initialDomain={domain}
                  compact
                  allowSender={!rules.gateway?.from}
                />
              ) : (
                overview.ready && <DeliveryTest domain={domain} compact />
              ))}
            {route !== "internal" && (
              <Task at="dns" title={t("mail.setup.dns")}>
                <p>{t("mail.setup.cutover")}</p>
                {!overview.ready ||
                overview.mode === "test" ||
                !overview.verifiedDomains?.some((row) => row.domain === domain && row.verified) ? (
                  <Button variant="outlined" onClick={() => go("domain")}>
                    {t("mail.setup.checkDomain")}
                  </Button>
                ) : !publicHost ? (
                  <Button variant="outlined" onClick={() => go("receive")}>
                    {t("mail.setup.checkHost")}
                  </Button>
                ) : (
                  <DeliverabilityAdmin overview={overview} initialDomain={domain} initialHost={publicHost} />
                )}
              </Task>
            )}
          </>
        )}
        {dirty && step !== "send" && (
          <p>
            <output>{t("mail.setup.unsaved")}</output>
          </p>
        )}
        <footer>
          {managed && step !== "review" && (
            <Button href="#/admin/p/mail.settings/overview" disabled={locked}>
              {t("mail.services.later")}
            </Button>
          )}
          {index > 0 && !(managed && path === "existing" && step === "review") && (
            <Button disabled={locked} onClick={() => go(steps[index - 1])}>
              {t("mail.add.back")}
            </Button>
          )}
          {step === "review" ? (
            <Button
              variant="filled"
              href="#/admin/p/mail.settings/overview"
              onClick={() => {
                if (managed) discard(key);
              }}
            >
              {t("mail.setup.finish")}
            </Button>
          ) : managed && step === "connect" && service ? null : (
            <Button
              variant="filled"
              disabled={
                locked ||
                preview ||
                (step === "connect" && !service) ||
                (step === "receive" && (!rules.view || pending))
              }
              onClick={() => go(steps[index + 1])}
            >
              {t("mail.setup.next")}
            </Button>
          )}
        </footer>
      </div>
    </div>
  );
}
