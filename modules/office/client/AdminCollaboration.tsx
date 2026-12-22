import { useEffect, useRef, useState, type FormEvent } from "react";
import type { AdminPageProps } from "@open-workspace/client-core/admin";
import { HEARTBEAT_MS } from "@open-workspace/core/cluster";
import { callCapability, CapabilityRefusal } from "@open-workspace/client-core/capabilities";
import { displayFormats } from "@open-workspace/client-core/localization";
import { useLocale, useT } from "@open-workspace/client-core/i18n";
import { errorText } from "@open-workspace/client-core/shell";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { resetLicenseCache } from "./license";
import { parseLicenseUpload } from "./license-file";
import "./admin-doc-mgmt.css";

interface Nodes { mode: "one" | "several" | "refused"; nodesLimit: number | null; nodesStatus: string }
interface Machine { id: string; name: string; roles: string[]; reachable: boolean; heartbeatAt?: string; partialRoles?: string[]; running?: Nodes & { licenseStatus: "valid" | "expired" | "not_configured"; source: "host" | "admin" | "automatic" | "development" | "rejected"; revision: number } }
interface LicenseStatus {
  revision: number;
  machines: Machine[];
  editorSource?: "host" | "admin" | "automatic" | "development";
  automatic?: { state: "checking" | "ready" | "retry"; nextCheckAt?: number; expiresAt?: number };
}
function reports(machine: Machine, role: string) {
  return machine.reachable && machine.running && (machine.partialRoles ?? machine.roles).includes(role);
}

function licensed(machine: Machine) {
  return machine.running?.licenseStatus === "valid" && machine.running.source !== "rejected";
}

// An enrolled conversion server reserves the queue even while it is unavailable.
function conversionStatus(machines: Machine[]) {
  const dedicated = machines.find(machine => machine.roles.includes("exchange"));
  if (dedicated) {
    if (!dedicated.reachable) return "offline";
    if (!reports(dedicated, "exchange")) return "waiting";
    return licensed(dedicated) ? "online" : "license";
  }
  const workers = machines.filter(machine => reports(machine, "worker"));
  if (!workers.length) return "missing";
  return workers.every(licensed) ? "shared" : "license";
}

export default function AdminCollaboration({ settings }: AdminPageProps) {
  const t = useT();
  const locale = useLocale();
  const when = (time: number) => displayFormats()?.dateTime(time, { dateStyle: "medium", timeStyle: "short" })
    ?? new Intl.DateTimeFormat(locale, { dateStyle: "medium", timeStyle: "short" }).format(time);
  const [report, setReport] = useState<LicenseStatus>();
  const [unavailable, setUnavailable] = useState(false);
  const [request, setRequest] = useState(0);
  const license = unavailable ? undefined : report;
  const [licenseError, setLicenseError] = useState("");
  const [savedMessage, setSavedMessage] = useState("");
  const picker = useRef<HTMLInputElement>(null);
  const [selected, setSelected] = useState("");
  const [busy, setBusy] = useState(false);
  const local = license?.machines[0]?.running;
  const valid = local?.licenseStatus === "valid" && local.source !== "rejected";
  const automatic = local?.source === "development" || local?.source === "automatic" ? license?.automatic : undefined;
  const editor = license?.editorSource ?? local?.source;
  const collaboration = license?.machines.filter(machine => machine.roles.includes("collab")) ?? [];
  const online = collaboration.filter(machine => reports(machine, "collab"));
  const nodes = online.find(machine => machine.running?.mode === "refused" || !licensed(machine) || machine.running?.nodesStatus !== "normal")?.running ?? online[0]?.running;
  const converter = license?.machines.find(machine => machine.roles.includes("exchange"));
  const exchange = conversionStatus(license?.machines ?? []);
  useEffect(() => {
    if (busy) return;
    const abort = new AbortController();
    let timer: number;
    let pending = false;
    async function refresh() {
      window.clearTimeout(timer);
      if (pending || document.hidden) return;
      pending = true;
      try {
        const current = await callCapability<LicenseStatus>("exchange.license.status", {}, { signal: abort.signal });
        if (!abort.signal.aborted) { setReport(current); setUnavailable(false); }
      } catch {
        if (!abort.signal.aborted) setUnavailable(true);
      } finally {
        pending = false;
        if (!abort.signal.aborted) timer = window.setTimeout(refresh, HEARTBEAT_MS);
      }
    }
    void refresh();
    document.addEventListener("visibilitychange", refresh);
    return () => {
      abort.abort();
      window.clearTimeout(timer);
      document.removeEventListener("visibilitychange", refresh);
    };
  }, [request, busy]);
  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const form = event.currentTarget;
    const file = picker.current?.files?.[0];
    if (!file || !license) return;
    setBusy(true); setSavedMessage(""); setLicenseError("");
    try {
      if (file.size > 256 * 1024) throw new Error(t("office.admin.license.fileError"));
      let pair;
      try { pair = await parseLicenseUpload(new Uint8Array(await file.arrayBuffer())); } catch { throw new Error(t("office.admin.license.fileError")); }
      const result = await callCapability<{ revision: number; nodesLimit: number | null; applied?: boolean; restartRequired?: boolean }>(
        "exchange.license.configure",
        { license: pair.license, licenseKey: pair.licenseKey, expectedVersion: license.revision },
      );
      resetLicenseCache();
      if (result.applied && !result.restartRequired) setSavedMessage(t("office.admin.license.savedLive"));
      else if (result.applied && result.restartRequired) setSavedMessage(t("office.admin.license.savedRestartBus"));
      else setSavedMessage(t("office.admin.license.saved"));
    } catch (failure) {
      if (failure instanceof CapabilityRefusal && failure.code === "invalid_input") setLicenseError(t("office.admin.license.invalid"));
      else if (failure instanceof CapabilityRefusal && failure.code === "precondition_failed") setLicenseError(t("office.admin.license.single"));
      else setLicenseError(errorText(failure));
    }
    finally { form.reset(); setSelected(""); setBusy(false); }
  }
  // A shared store also serves non-collaboration roles. One collab machine needs no cross-machine rooms.
  const mode = (node: Nodes) => node.mode === "refused" && node.nodesLimit === 1 && collaboration.length === 1 ? "one" : node.mode;
  const modeLabel = (node: Nodes) => mode(node) === "refused" && node.nodesLimit !== 1 ? t("office.admin.license.sdkRefused") : t(`office.admin.collaboration.${mode(node)}`);
  const standing = (node: NonNullable<Machine["running"]>) => {
    const problem = node.licenseStatus !== "valid" || node.source === "rejected" || node.nodesStatus !== "normal";
    return <span className={`ad-status${problem || mode(node) === "refused" ? " refused" : mode(node) === "one" ? " not_loaded" : ""}`}>
      {problem ? t("office.admin.collaboration.check") : modeLabel(node)}
    </span>;
  };
  const limit = !nodes ? "" : nodes.nodesLimit === null ? t("office.admin.collaboration.noLimit") : t("office.admin.collaboration.limit", { count: nodes.nodesLimit });
  return <>
    <h1>{t("office.admin.title")}</h1>
    <p className="ad-lead">{t("office.admin.lead")}</p>
    {unavailable ? <p className="ad-error" role="alert">{t("office.admin.unavailable")}</p>
      : !license && <LoadingBar label={t("office.admin.loading")}/>}
    <div className="ad-actions">
      <button type="button" className="ad-button" disabled={busy} onClick={() => { setLicenseError(""); setRequest(value => value + 1); }}>{t("office.admin.license.refresh")}</button>
    </div>
    <section className="ad-setting" aria-labelledby="office-license">
      <div className="ad-setting-head">
        <h3 id="office-license">{t("office.admin.license.title")}</h3>
        {valid && <p>{editor === "automatic" ? t("office.admin.license.coverage")
          : editor === "development" ? t("office.admin.license.localCoverage") : t("office.admin.license.customCoverage")}</p>}
      </div>
      <div className="ad-setting-body">
        {local && <div className="odm-preview" aria-live="polite">
          <div className="odm-inline">
            <strong>{t(`office.admin.license.${local.source}`)}</strong>
            {valid && <span className="ad-status">{t("office.admin.license.valid")}</span>}
          </div>
          {local.licenseStatus !== "valid" && <div className="ad-error">{t(`office.admin.license.${local.licenseStatus}`)}</div>}
          {editor && editor !== local.source && <div>{t("office.admin.license.editor", { source: t(`office.admin.license.${editor}`) })}</div>}
          {valid && local.source === "automatic" && automatic?.expiresAt && <div>{t("office.admin.license.expires", { time: when(automatic.expiresAt) })}</div>}
          {automatic?.state === "checking" ? t("office.admin.license.checking") : automatic?.nextCheckAt &&
            t(automatic.state === "retry" ? "office.admin.license.retry" : "office.admin.license.nextCheck", { time: when(automatic.nextCheckAt) })}
        </div>}
      </div>
    </section>
    {license && <section className="ad-setting" aria-labelledby="office-admin-collaboration">
      <div className="ad-setting-head">
        <h3 id="office-admin-collaboration">{t("office.admin.collaboration.title")}</h3>
        <p>{t(editor === "development" ? "office.admin.collaboration.localHint" : "office.admin.collaboration.hint")}</p>
      </div>
      <div className="ad-setting-body">
        <div className="ad-value odm-inline">
          {nodes && standing(nodes)}
          {nodes && <span>{t("office.admin.collaboration.online", { count: online.length })}</span>}
        </div>
        {nodes && (nodes.licenseStatus !== "valid" || nodes.source === "rejected") ? <p className="ad-error">{t("office.admin.license.checkServers")}</p>
          : nodes ? <>
          <p className="ad-hint">{mode(nodes) === "refused" && nodes.nodesLimit !== 1 ? t("office.admin.license.sdkHint") : t(`office.admin.collaboration.${mode(nodes)}Hint`)}</p>
          <p className="ad-hint">{limit}</p>
          {nodes.nodesStatus !== "normal" && <p className="ad-error" role="alert">{t("office.admin.collaboration.beyond")}</p>}
        </> : <p className="ad-hint">{t("office.admin.collaboration.missing")}</p>}
      </div>
    </section>}
    {license && <section className="ad-setting" aria-labelledby="office-exchange">
      <div className="ad-setting-head">
        <h3 id="office-exchange">{t("office.admin.exchange.title")}</h3>
        <p>{t("office.admin.exchange.hint")}</p>
      </div>
      <div className="ad-setting-body">
        <div className="ad-value odm-inline">
          <span className={`ad-status${exchange === "waiting" ? " planned" : exchange === "shared" || exchange === "online" ? "" : " refused"}`}>
            {t(`office.admin.exchange.${exchange}`)}
          </span>
          {converter && <strong>{converter.name}</strong>}
        </div>
        <p className="ad-hint">{t(`office.admin.exchange.${exchange}Hint`)}</p>
        <a href="#/admin/p/console.cluster">{t("office.admin.exchange.cluster")}</a>
      </div>
    </section>}
    {report && <section className="ad-setting" aria-labelledby="office-upload">
      <div className="ad-setting-head">
        <h3 id="office-upload">{t("office.admin.license.upload")}</h3>
        <p>{t(local?.source === "host" ? "office.admin.license.hostHint" : "office.admin.license.hint")}</p>
      </div>
      <form className="ad-setting-body" onSubmit={submit}>
        <input ref={picker} type="file" name="license" hidden aria-label={t("office.admin.license.file")}
          accept="application/json,.json,application/zip,.zip" disabled={busy}
          onChange={event => { setSelected(event.currentTarget.files?.[0]?.name ?? ""); setLicenseError(""); setSavedMessage(""); }} />
        <div className="odm-inline">
          <button type="button" className="ad-button" disabled={busy} onClick={() => picker.current?.click()}>{t("office.admin.license.choose")}</button>
          <button type="submit" className="ad-button primary" disabled={busy || !selected || !license}>{t("office.admin.license.save")}</button>
        </div>
        <div className="ad-hint" aria-live="polite">{selected || t("office.admin.license.file")}</div>
        {licenseError && <p className="ad-error" role="alert">{licenseError}</p>}
        {savedMessage && <p className="ad-message" role="status">{savedMessage}</p>}
      </form>
    </section>}
    <details className="odm-advanced">
      <summary>{t("office.admin.advanced")}</summary>
      <section className="ad-setting" aria-labelledby="office-machines">
        <div className="ad-setting-head">
          <h3 id="office-machines">{t("office.admin.license.machines")}</h3>
          <p>{t("office.admin.license.reports")}</p>
        </div>
        <div className="ad-setting-body">
          {license && <div className="ad-scroll"><table className="ad-table" aria-label={t("office.admin.license.machines")}><thead><tr><th>{t("office.admin.license.machine")}</th><th>{t("office.admin.license.standing")}</th></tr></thead><tbody>{license.machines.map(machine => {
              const current = machine.running;
              const collab = reports(machine, "collab");
              return <tr key={machine.id}><td>{machine.name}<div className="ad-hint">{machine.roles.join(", ")}</div></td><td>
                {current ? <>
                  <div className="ad-value odm-inline">{collab && standing(current)}<span>{t(`office.admin.license.${current.source}`)}</span></div>
                  {collab && <div>{current.nodesLimit === null ? t("office.admin.collaboration.noLimit") : t("office.admin.collaboration.limit", { count: current.nodesLimit })}</div>}
                  {machine.partialRoles && <p className="ad-hint">{t(machine.partialRoles.length ? "office.admin.license.splitRoles" : "office.admin.license.splitUnknown", { roles: machine.partialRoles.join(", ") })}</p>}
                  {current.licenseStatus !== "valid" && <p className="ad-error">{t(`office.admin.license.${current.licenseStatus}`)}</p>}
                  {collab && current.nodesStatus !== "normal" && <p className="ad-error">{t("office.admin.collaboration.beyond")}</p>}
                  {current.source !== "host" && (license.revision > current.revision || (collab && current.mode === "refused" && current.nodesLimit !== 1)) && <p>{t("office.admin.license.restart")}</p>}
                </> : <div>{t(machine.reachable ? "office.admin.license.unknown" : "office.admin.license.offline")}</div>}
              </td></tr>;
            })}</tbody></table></div>}
        </div>
      </section>
      {settings}
    </details>
  </>;
}
