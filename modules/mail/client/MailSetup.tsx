import { Fragment, useEffect, useId, useRef, useState, type ReactNode } from "react";
import { useOrganizationAdminLink } from "@open-workspace/client-core/admin";
import { callCapability } from "@open-workspace/client-core/capabilities";
import { useT } from "@open-workspace/client-core/i18n";
import { errorText } from "@open-workspace/client-core/shell";
import { Button } from "@open-workspace/client-core/ui/Button";
import { IconButton } from "@open-workspace/client-core/ui/IconButton";
import { Building, ChevronRight, CircleHelp, Copy, ExternalLink, Globe, Link, Mail, MailOpen, Send, ShieldCheck, Users } from "@open-workspace/client-core/ui/icons";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { Radio } from "@open-workspace/client-core/ui/Radio";
import { SelectControl } from "@open-workspace/client-core/ui/Select";
import { TextField } from "@open-workspace/client-core/ui/TextField";
import { Tooltip } from "@open-workspace/client-core/ui/Tooltip";
import type { MailSenderView } from "@open-workspace/core/notification";
import type { MailOverview } from "@open-workspace/mail-contracts";
import { DeliverabilityAdmin } from "./AdminDeliverability";
import { GatewayAdmin } from "./AdminMailPolicies";
import { SetupServers } from "./SetupServers";
import "./setup.css";

const paths = { existing: Link, hosted: MailOpen, notices: Send };
type Path = keyof typeof paths;
type Inbound = "gateway" | "scan" | "direct" | "internal";
type Location = "ows" | "dns" | "provider" | "network" | "filter" | "relay";
const nodes = { outside: Globe, gateway: ShieldCheck, ingress: Building, scan: ShieldCheck, inbox: MailOpen, member: Users, recipient: Mail, relay: Send };
const routes: Record<Inbound, (keyof typeof nodes)[]> = {
  gateway: ["outside", "gateway", "inbox"],
  scan: ["outside", "ingress", "scan", "inbox"],
  direct: ["outside", "inbox"],
  internal: ["member", "inbox", "member"],
};

function Task({ at, title, children }: { at: Location; title: string; children: ReactNode }) {
  const t = useT();
  return <section className="ml-setup-task">
    <h4><span data-place={at}>{t(`mail.setup.at.${at}`)}</span>{title}</h4>
    {children}
  </section>;
}

/** Leave the guide open when another admin page owns the settings. */
function OpenSettings({ href, children }: { href: string; children: ReactNode }) {
  const t = useT();
  return <Button variant="outlined" size="sm" icon={ExternalLink} href={href} target="_blank" rel="noopener" title={t("mail.setup.newTab")}>{children}</Button>;
}

function CopyValue({ label, value }: { label: string; value: string }) {
  const t = useT();
  const [copied, setCopied] = useState("");
  const [failed, setFailed] = useState(false);
  async function copy() {
    try { await navigator.clipboard.writeText(value); setCopied(value); setFailed(false); }
    catch { setFailed(true); }
  }
  return <div className="ml-setup-copy">
    <span>{label}</span><code dir="ltr">{value}</code>
    <Button icon={Copy} size="sm" onClick={() => void copy()}>{t(copied === value ? "mail.admin.deliverability.copied" : "mail.admin.deliverability.copy")}</Button>
    {failed && <span role="status">{t("mail.setup.copyFailed")}</span>}
  </div>;
}

function Flow({ steps }: { steps: (keyof typeof nodes)[] }) {
  const t = useT();
  return <div className="ml-setup-flow" role="group" aria-label={t("mail.setup.flow")}>
    {steps.map((key, index) => {
      const Icon = nodes[key];
      const node = <span><Icon size={22} aria-hidden="true"/>{t(`mail.setup.node.${key}`)}</span>;
      return <Fragment key={index}>
        {index > 0 && <ChevronRight size={18} aria-hidden="true"/>}
        {key === "gateway" || key === "scan"
          ? <Tooltip content={t(`mail.setup.${key}Help`)} delay={150}>{node}</Tooltip>
          : node}
      </Fragment>;
    })}
  </div>;
}

function InboundChoice({ route, selected, select, expanded, toggle }: {
  route: Inbound; selected: boolean; select: () => void; expanded: boolean; toggle: () => void;
}) {
  const t = useT();
  const id = useId();
  const title = t(`mail.setup.${route}`);
  const help = t(`mail.setup.${route}Help`);
  return <div className="ml-setup-choice">
    <Radio name="ml-inbound" checked={selected} onChange={select} label={title}/>
    <Tooltip content={<span role="tooltip" id={id}>{help}</span>} delay={150}>
      <IconButton icon={CircleHelp} label={t("mail.setup.explain", { title })} title="" size="sm" aria-expanded={expanded}
        aria-describedby={id} onClick={toggle} onKeyDown={event => { if (expanded && event.key === "Escape") toggle(); }}/>
    </Tooltip>
  </div>;
}

function Receiving({ domain, route, select, host, setHost }: {
  domain: string; route: Inbound; select: (route: Inbound) => void; host: string; setHost: (host: string) => void;
}) {
  const t = useT();
  const [help, setHelp] = useState<Inbound>();
  return <>
    <fieldset className="ml-setup-options">
      <legend>{t("mail.setup.receiveQuestion")}</legend>
      {(["gateway", "scan", "direct", "internal"] as const).map(key =>
        <InboundChoice key={key} route={key} selected={key === route} select={() => { select(key); setHelp(undefined); }}
          expanded={help === key} toggle={() => setHelp(help === key ? undefined : key)}/>)}
      {help && <p className="ml-setup-explanation" role="status">{t(`mail.setup.${help}Help`)}</p>}
    </fieldset>
    <Flow steps={routes[route]}/>
    {route === "internal" ? <Task at="ows" title={t("mail.setup.internalTitle")}>
      <p>{t("mail.setup.internalHint")}</p>
      <OpenSettings href="#/admin/p/mail.settings/rules">{t("mail.admin.tabs.rules")}</OpenSettings>
    </Task> : <>
      {route === "gateway" && <Task at="filter" title={t("mail.setup.forward")}>
        <p>{t("mail.setup.forwardHint")}</p>
        {domain && <CopyValue label={t("mail.admin.deliverability.domain")} value={domain}/>}
      </Task>}
      <Task at="network" title={t("mail.setup.ingress")}>
        <p>{t(route === "gateway" ? "mail.setup.allowGateway" : "mail.setup.allowPublic")}</p>
        {route === "direct" && <p className="ml-setup-warning">{t("mail.setup.directHelp")}</p>}
        {route === "scan" && <>
          <p>{t("mail.setup.scanHint")}</p>
          <details>
            <summary>{t("mail.setup.scannerConfig")}</summary>
            <p>{t("mail.setup.example")}</p>
            <CopyValue label={t("mail.setup.spam")} value={"WORKSPACE_MAIL_RSPAMD_URL=http://rspamd:11333\nWORKSPACE_MAIL_RSPAMD_FAIL_MODE=closed"}/>
            <CopyValue label={t("mail.setup.virus")} value="WORKSPACE_MAIL_CLAMAV_ADDR=clamd:3310"/>
            <p>{t("mail.setup.failMode")}</p>
          </details>
        </>}
      </Task>
      <Task at="ows" title={t("mail.setup.prepare")}>
        <label className="ad-field">{t(route === "gateway" ? "mail.setup.gatewayHost" : "mail.setup.mailHost")}
          <TextField className="ad-input" value={host} dir="ltr" placeholder={t(route === "gateway" ? "mail.setup.mxExample" : "mail.setup.mailExample")}
            onChange={event => setHost(event.target.value.trim())}/>
        </label>
        <p>{t("mail.setup.mxHint")}</p>
      </Task>
    </>}
  </>;
}

type Domain = { domain: string; record: string; verifiedAt?: number };

function DomainSetup({ overview, domainsLink, domain, select, reload }: {
  overview: MailOverview; domainsLink?: string; domain: string; select: (domain: string) => void; reload: () => void;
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
    void callCapability<Domain[]>("organization.domain.list", {}, { signal }).then(answer => {
      if (!signal.aborted) setList(answer);
    }, failure => { if (!signal.aborted) setError(errorText(failure)); });
    return () => controller.abort();
  }, [domainsLink, revision]);
  const domains = [...new Set([...overview.domains, ...(list ?? []).map(row => row.domain)])];
  const selected = list?.find(row => row.domain === domain);
  const verified = selected?.verifiedAt || overview.verifiedDomains?.some(row => row.domain === domain && row.verified);
  async function updateDomain(action: "add" | "verify") {
    if (busy) return;
    setBusy(true); setError("");
    try {
      if (action === "add") {
        const entry = await callCapability<Domain>("organization.domain.add", { domain: name.trim() });
        select(entry.domain);
        setName("");
      } else {
        await callCapability("organization.domain.verify", { domain });
      }
      refresh(value => value + 1);
      reload();
    } catch (failure) { setError(errorText(failure)); }
    finally { setBusy(false); }
  }
  return <>
    <Task at="ows" title={t("mail.setup.chooseDomain")}>
      {domains.length > 0 && <label className="ad-field">{t("mail.admin.deliverability.domainSelect")}
        <SelectControl className="ad-input" value={domain} disabled={busy} onChange={event => select(event.target.value)}>
          <option value="">{t("mail.setup.chooseDomain")}</option>
          {domains.map(name => <option key={name} value={name}>{name}</option>)}
        </SelectControl>
      </label>}
      {domainsLink ? <div className="ad-actions">
        <OpenSettings href={domainsLink}>{t("mail.admin.manageDomains")}</OpenSettings>
        <Button size="sm" onClick={() => { setError(""); refresh(value => value + 1); reload(); }}>{t("mail.admin.checkAgain")}</Button>
      </div> : <p>{t("mail.admin.askForDomain")}</p>}
      {domainsLink && !list && !error && <LoadingBar label={t("mail.admin.loading")}/>}
      {domainsLink && list && !selected && <form className="ad-filters" onSubmit={event => { event.preventDefault(); void updateDomain("add"); }}>
        <label className="ad-field">{t("mail.setup.newDomain")}
          <TextField className="ad-input" dir="ltr" required disabled={busy} value={name} placeholder={t("mail.admin.deliverability.domainPlaceholder")}
            onChange={event => setName(event.target.value)}/>
        </label>
        <Button type="submit" variant="outlined" disabled={busy || !name.trim()}>{t("mail.setup.addDomain")}</Button>
      </form>}
    </Task>
    {verified ? <p className="ad-status">{t("mail.admin.domainVerified")}</p> : <>
      <Task at="dns" title={t("mail.setup.verifyDomain")}>
        <p>{t("mail.setup.txt")}</p>
        {selected && <CopyValue value={selected.record} label={t("mail.setup.record")}/>}
      </Task>
      {selected && <Task at="ows" title={t("mail.setup.verify")}>
        <p>{t("mail.setup.verifyHint")}</p>
        <Button variant="outlined" disabled={busy} onClick={() => void updateDomain("verify")}>{t("mail.setup.verify")}</Button>
      </Task>}
    </>}
    {error && <p className="ad-error" role="alert">{error}</p>}
    <Task at="ows" title={t("mail.setup.assign")}>
      <p>{t("mail.setup.assignHint")}</p>
      {(!overview.ready || !overview.domains.includes(domain)) && <p>{t("mail.setup.connectServer")}</p>}
      {overview.mode === "test" && <p className="ml-setup-warning">{t("mail.admin.thisMachine")}</p>}
      <div className="ad-actions">
        <OpenSettings href="#/admin/p/mail.settings/server">{t("mail.admin.tabs.server")}</OpenSettings>
        <OpenSettings href="#/admin/p/mail.settings/mailboxes">{t("mail.admin.tabs.mailboxes")}</OpenSettings>
      </div>
    </Task>
  </>;
}

function Notifications({ review }: { review: boolean }) {
  const t = useT();
  const link = useOrganizationAdminLink("#/admin/p/outbound.settings");
  const [view, setView] = useState<MailSenderView>();
  const [error, setError] = useState("");
  const [revision, refresh] = useState(0);
  useEffect(() => {
    if (!link) return;
    const controller = new AbortController();
    const { signal } = controller;
    void callCapability<MailSenderView>("outbound.sender.get", {}, { signal }).then(answer => {
      if (!signal.aborted) { setView(answer); setError(""); }
    }, failure => { if (!signal.aborted) setError(errorText(failure)); });
    return () => controller.abort();
  }, [link, revision]);
  return <>
    {!review && <Task at="relay" title={t("mail.setup.identity")}>
      <p>{t("mail.setup.identityHint")}</p>
    </Task>}
    <Task at="ows" title={t(review ? "mail.setup.testSender" : "mail.setup.sender")}>
      <p>{t(review ? "mail.setup.sendTest" : "mail.setup.senderHint")}</p>
      {link ? <>
        {view && <p role="status">
          <strong>{t(`mail.setup.${view.state}`)}</strong> · {view.from?.address} · {t(`mail.setup.route.${view.route}`)}
          {view.smtp.host && view.route === "smtp" && <> · {view.smtp.host} · {view.smtp.port}</>}
        </p>}
        {error && <p className="ad-error" role="alert">{error}</p>}
        {!view && !error && <LoadingBar label={t("mail.admin.loading")}/>}
        <div className="ad-actions">
          <OpenSettings href={link}>{t("mail.setup.openSender")}</OpenSettings>
          <Button onClick={() => refresh(value => value + 1)}>{t("mail.admin.checkAgain")}</Button>
        </div>
      </> : <p>{t("mail.setup.askOwner")}</p>}
    </Task>
  </>;
}

export function MailSetup({ overview, reload, domainsLink }: { overview: MailOverview; reload: () => void; domainsLink?: string }) {
  const t = useT();
  const heading = useRef<HTMLHeadingElement>(null);
  const [path, setPath] = useState<Path>(overview.ready ? "hosted" : "existing");
  const [step, setStep] = useState("pick");
  const [domain, setDomain] = useState(overview.domains[0] ?? "");
  const [route, setRoute] = useState<Inbound>("gateway");
  const [mx, setMx] = useState("");
  const [host, setHost] = useState("");
  const [dirty, setDirty] = useState(false);
  const [auth, setAuth] = useState<"oauth" | "password">("password");
  const imap = overview.connect?.find(option => option.provider === "imap");
  const steps = path === "hosted" ? ["pick", "domain", "receive", ...(route === "internal" ? [] : ["send"]), "review"]
    : ["pick", path === "existing" ? "connect" : "notify", "review"];
  const index = steps.indexOf(step);
  const publicHost = route === "gateway" ? mx : host;
  function go(next: string) {
    if (dirty) return;
    setStep(next);
    heading.current?.focus();
    heading.current?.scrollIntoView({ block: "nearest" });
  }
  useEffect(() => {
    window.addEventListener("focus", reload);
    return () => window.removeEventListener("focus", reload);
  }, [reload]);
  const employee = t(`mail.setup.employee.${path}`);
  const choice = (key: Path) => {
    const Icon = paths[key];
    return <label className="ml-setup-path" data-selected={path === key}>
      <span><Icon size={24} aria-hidden="true"/></span>
      <span><strong>{t(`mail.setup.${key}`)}</strong><span>{t(`mail.setup.${key}Hint`)}</span></span>
      <Radio name="ml-setup-path" checked={path === key} disabled={key === "hosted" && !overview.selfHosted} onChange={() => setPath(key)}/>
    </label>;
  };
  return <div className="ml-setup">
    <aside>
      <nav aria-label={t("mail.setup.steps")}>
        {steps.map((item, position) => <button key={item} type="button" aria-current={item === step ? "step" : undefined}
          disabled={dirty && item !== step} onClick={() => go(item)}>
          <span>{position + 1}</span>{t(`mail.setup.step.${item}`)}
        </button>)}
      </nav>
      <div className="ml-setup-member"><Users size={20} aria-hidden="true"/><strong>{t("mail.setup.employee")}</strong><p>{employee}</p></div>
    </aside>
    <div className="ml-setup-main">
      <h3 ref={heading} tabIndex={-1}>{t(`mail.setup.heading.${step}`)}</h3>
      {step === "pick" && <>
        <p>{t("mail.setup.pickHint")}</p>
        <fieldset className="ml-setup-stack">
          <legend>{t("mail.setup.mailboxes")}</legend>
          {choice("existing")}{choice("hosted")}
          {!overview.selfHosted && <p>{t("mail.admin.notOffered")}</p>}
        </fieldset>
        <fieldset className="ml-setup-stack"><legend>{t("mail.setup.system")}</legend>{choice("notices")}</fieldset>
      </>}
      {step === "domain" && <DomainSetup overview={overview} domain={domain} select={setDomain} domainsLink={domainsLink} reload={reload}/>}
      {step === "receive" && <Receiving domain={domain} route={route} select={setRoute} host={publicHost} setHost={route === "gateway" ? setMx : setHost}/>}
      {step === "send" && <>
        <p>{t("mail.setup.outboundHint")}</p>
        <Task at="relay" title={t("mail.setup.authorize")}>
          <p>{t("mail.setup.authorizeHint")}</p>
          {domain && <CopyValue label={t("mail.admin.deliverability.domain")} value={domain}/>}
        </Task>
        <Task at="ows" title={t("mail.setup.outgoing")}>
          <GatewayAdmin guide={{
            onDirty: setDirty, onSaved: reload,
            flow: relay => <Flow steps={relay ? ["inbox", "relay", "recipient"] : ["inbox", "recipient"]}/>,
          }}/>
        </Task>
      </>}
      {step === "connect" && <>
        <p>{t("mail.setup.keep")}</p>
        <fieldset className="ml-setup-options">
          <legend>{t("mail.setup.auth")}</legend>
          <Radio name="ml-auth" label={t("mail.setup.password")} checked={auth === "password"} disabled={dirty} onChange={() => setAuth("password")}/>
          <Radio name="ml-auth" label={t("mail.setup.oauth")} checked={auth === "oauth"} disabled={dirty} onChange={() => setAuth("oauth")}/>
        </fieldset>
        <Task at="provider" title={t("mail.setup.access")}>
          <p>{t(auth === "oauth" ? "mail.setup.register" : "mail.setup.enable")}</p>
          {auth === "oauth" && overview.connected?.redirectUri && <CopyValue label={t("mail.admin.redirectUri")} value={overview.connected.redirectUri}/>}
        </Task>
        <Task at="ows" title={t("mail.setup.policy")}>
          <p>{t(auth === "oauth" ? "mail.setup.oauthSettings" : "mail.setup.allowed")}</p>
          {overview.connected?.imapServers.length ? <code>{overview.connected.imapServers.join(", ")}</code> : null}
          <div className="ad-actions">
            <OpenSettings href="#/admin/p/mail.settings/external?provider=imap">{t("mail.setup.imapSettings")}</OpenSettings>
            {auth === "oauth" && (["google", "microsoft"] as const).map(key =>
              <OpenSettings key={key} href={`#/admin/p/mail.settings/external?provider=${key}`}>{t(key === "google" ? "mail.provider.gmail" : "mail.provider.microsoft")}</OpenSettings>)}
            <Button size="sm" onClick={reload}>{t("mail.admin.checkAgain")}</Button>
          </div>
          {!imap?.available && <p role="status">{imap?.reason}</p>}
        </Task>
        {(auth === "password" || imap?.oauth) && <Task at="ows" title={t("mail.setup.defaults")}>
          <p>{t("mail.setup.defaultsHint")}</p>
          <SetupServers option={imap} allowed={overview.connected?.imapServers ?? []} reload={reload} onDirty={setDirty}/>
        </Task>}
      </>}
      {path === "notices" && step !== "pick" && <Notifications key={step} review={step === "review"}/>}
      {step === "review" && path === "existing" && <>
        <Task at="ows" title={t("mail.setup.available")}>
          {overview.connect?.map(option => <p key={option.provider}>
            <strong>{t(`mail.provider.${option.provider}`)}</strong> · {option.available ? t("mail.setup.ready") : option.reason}
          </p>)}
          {imap?.preset && <code>{imap.preset.imap.host} · {imap.preset.smtp.host}</code>}
          <Button size="sm" onClick={reload}>{t("mail.admin.checkAgain")}</Button>
        </Task>
        <Task at="ows" title={t("mail.setup.pilot")}>
          <p>{t("mail.setup.pilotHint")}</p>
          {overview.connect?.some(option => option.available) && <OpenSettings href="#/mail?setup=1">{t("mail.admin.openAdd")}</OpenSettings>}
        </Task>
      </>}
      {step === "review" && path === "hosted" && <>
        <Flow steps={routes[route]}/>
        <Task at="ows" title={t("mail.setup.confirm")}>
          <p>{domain || t("mail.setup.chooseDomain")} · {t(`mail.setup.${route}`)}{route !== "internal" && <> · {t(overview.gatewayEnabled ? "mail.setup.relay" : "mail.setup.directSend")}</>}</p>
          <p>{t(route === "internal" ? "mail.setup.internalHint" : "mail.setup.reviewHint")}</p>
          <OpenSettings href="#/admin/p/mail.settings/rules">{t("mail.admin.tabs.rules")}</OpenSettings>
        </Task>
        {route !== "internal" && <Task at="dns" title={t("mail.setup.dns")}>
          <p>{t("mail.setup.cutover")}</p>
          {!overview.ready || overview.mode === "test" || !overview.verifiedDomains?.some(row => row.domain === domain && row.verified)
            ? <Button variant="outlined" onClick={() => go("domain")}>{t("mail.setup.checkDomain")}</Button>
            : !publicHost ? <Button variant="outlined" onClick={() => go("receive")}>{t("mail.setup.checkHost")}</Button>
            : <DeliverabilityAdmin overview={overview} initialDomain={domain} initialHost={publicHost}/>}
        </Task>}
      </>}
      {dirty && <p role="status">{t("mail.setup.unsaved")}</p>}
      <footer>
        {index > 0 && <Button disabled={dirty} onClick={() => go(steps[index - 1])}>{t("mail.add.back")}</Button>}
        {step === "review" ? <Button variant="filled" href="#/admin/p/mail.settings/overview">{t("mail.setup.finish")}</Button>
          : <Button variant="filled" disabled={dirty} onClick={() => go(steps[index + 1])}>{t("mail.setup.next")}</Button>}
      </footer>
    </div>
  </div>;
}
