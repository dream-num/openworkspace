import { useRef, useState, type ReactNode } from "react";
import { session } from "@open-workspace/client-core/account";
import { desktopAddress, DesktopRefused } from "@open-workspace/client-core/desktop";
import { useFormFactor } from "@open-workspace/client-core/form-factor";
import { Dialog } from "@open-workspace/client-core/home/dialogs";
import { useT } from "@open-workspace/client-core/i18n";
import { displayDateTime } from "@open-workspace/client-core/model";
import { errorText } from "@open-workspace/client-core/shell";
import { CircleAlert, EllipsisVertical, Monitor, Pencil, Trash2 } from "@open-workspace/client-core/ui/icons";
import { Menu } from "@open-workspace/client-core/ui/Menu";
import { Switch } from "@open-workspace/client-core/ui/Switch";
import { TextField } from "@open-workspace/client-core/ui/TextField";
import { usePendingAction } from "@open-workspace/client-core/ui/usePendingAction";
import type { DeviceAllowance, DeviceView } from "@open-workspace/copilot-contracts";
import { obstacle, trouble } from "./device-choice";
import { changeDevice, removeDevice, useDevices } from "./device-store";

/*
 * The agent programs on the person's computers (decision 0149). They are connected in the desktop app, which is where
 * they run. Here the person says what each may be used for, takes a permission back, or removes one.
 */

function Option({ label, hint, checked, disabled, onChange }: {
  label: string; hint?: ReactNode; checked: boolean; disabled?: boolean; onChange(checked: boolean): void;
}) {
  return <div className="cp-device-option">
    <Switch label={label} checked={checked} disabled={disabled} onCheckedChange={onChange}/>
    {hint && <small>{hint}</small>}
  </div>;
}

function Program({ device, allowed }: { device: DeviceView; allowed?: DeviceAllowance }) {
  const t = useT();
  const [asking, setAsking] = useState<"rename" | "remove">();
  const [computer, setComputer] = useState("");
  const [error, setError] = useState("");
  const [asked, setAsked] = useState("");
  const input = useRef<HTMLInputElement>(null);
  const action = usePendingAction();
  const { id, name, deviceName, folder } = device;
  const why = trouble(device, allowed);
  const refused = why === "refused";
  const change = (update: Parameters<typeof changeDevice>[0]) => {
    setError("");
    changeDevice(update).catch((failure: unknown) => setError(errorText(failure)));
  };
  const close = () => { if (!action.pending) { setAsking(undefined); setAsked(""); } };
  const run = (work: () => Promise<void>) => action.run("dialog", async () => {
    setAsked("");
    try { await work(); setAsking(undefined); } catch (failure) { setAsked(errorText(failure)); }
  });
  // The program can answer on its own computer, and the person would find out elsewhere only when they ask.
  const elsewhere = device.main && !why ? obstacle({ ...device, online: true }, allowed) : undefined;
  const there = t("copilot.device.turnOnThere", { computer: deviceName });
  return <li className="cp-device" aria-label={t("copilot.device.on", { name, computer: deviceName })}>
    <div className="cp-device-head">
      <span className="cp-device-sign" aria-hidden><Monitor size={20}/></span>
      <div className="cp-device-name">
        <strong>{name}</strong>
        <span>{deviceName}{folder && ` · ${t("copilot.device.folder", { folder })}`}</span>
        <span data-online={device.online || undefined}>{device.online ? t("copilot.device.online")
          : device.seenAt ? t("copilot.device.seen", { time: displayDateTime(device.seenAt) }) : t("copilot.device.offline")}</span>
      </div>
      <Menu triggerClassName="cp-icon" triggerLabel={t("copilot.device.more", { name, computer: deviceName })} trigger={<EllipsisVertical size={20}/>} entries={[
        ...(refused ? [] : [{ id: "rename", label: t("copilot.device.rename"), icon: Pencil, onSelect: () => { setComputer(deviceName); setAsking("rename"); } }]),
        { id: "remove", label: t("workspace.remove"), icon: Trash2, danger: true, onSelect: () => setAsking("remove") },
      ]}/>
    </div>
    {why && <p className="cp-device-problem" role="status"><CircleAlert size={18} aria-hidden/>{t(`copilot.device.blocked.${why}`, { name, computer: deviceName })}</p>}
    {!refused && <div className="cp-device-options">
      <Option label={t("copilot.device.main")} checked={device.main} onChange={main => change({ id, main })}
        hint={elsewhere === "organization" && t("copilot.device.blocked.organization", { name, computer: deviceName })}/>
      {(device.handover || allowed?.remote) && <Option label={t("copilot.device.handover")} checked={device.handover} disabled={!device.handover}
        hint={!device.handover && there} onChange={() => change({ id, handover: false })}/>}
      {(device.remote || allowed?.remote) && <Option label={t("copilot.device.remote")} checked={device.remote} disabled={!device.remote}
        hint={!device.remote && (elsewhere === "person" ? t("copilot.device.blocked.person", { name, computer: deviceName }) : there)} onChange={() => change({ id, remote: false })}/>}
      {(device.changes || allowed?.changes) && <Option label={t("copilot.device.changes")} checked={device.changes} disabled={!device.changes}
        hint={!device.changes && there} onChange={() => change({ id, changes: false })}/>}
      {(device.outside || allowed?.outside) && <Option label={t("copilot.device.outside")} checked={device.outside} disabled={!device.outside}
        hint={!device.outside && there} onChange={() => change({ id, outside: false })}/>}
    </div>}
    {error && <p className="cp-error" role="alert">{error}</p>}
    {asking === "rename" && <Dialog title={t("copilot.device.rename")} focus={input} onClose={close}>
      <form onSubmit={event => { event.preventDefault(); if (computer.trim()) void run(() => changeDevice({ id, deviceName: computer.trim() })); }}>
        <TextField label={t("copilot.device.computer")} inputRef={input} value={computer} maxLength={80} error={asked} onChange={event => setComputer(event.target.value)}/>
        <div className="dialog-actions">
          <button type="button" className="text-button" disabled={Boolean(action.pending)} onClick={close}>{t("workspace.cancel")}</button>
          <button type="submit" className="text-button" {...action.button("dialog", !computer.trim())}>{t("workspace.rename")}</button>
        </div>
      </form>
    </Dialog>}
    {asking === "remove" && <Dialog title={t("copilot.device.removeTitle", { name, computer: deviceName })} onClose={close}>
      <p>{t("copilot.device.removeText", { name })}</p>
      {asked && <p role="alert">{asked}</p>}
      <div className="dialog-actions">
        <button type="button" className="text-button" disabled={Boolean(action.pending)} onClick={close}>{t("workspace.cancel")}</button>
        <button type="button" className="text-button" {...action.button("dialog")} onClick={() => void run(() => removeDevice(id))}>{t("workspace.remove")}</button>
      </div>
    </Dialog>}
  </li>;
}

/** Nothing at all where the organization does not offer it and the person has none connected. */
export function DeviceSettings() {
  const t = useT();
  const phone = useFormFactor() === "mobile";
  const { list, error } = useDevices({ watched: true });
  const [opened, setOpened] = useState<{ role: "status" | "alert"; text: string }>();
  if (error && !list) return <div className="cp-settings-pane"><p className="cp-error" role="alert">{error}</p></div>;
  if (!list?.allowed && !list?.devices.length) return null;
  const { allowed, devices } = list;
  const open = async () => {
    setOpened(undefined);
    try {
      const who = await session();
      if (!who) return;
      const address = await desktopAddress(who, { approve: true, open: "#/agent/models" });
      setOpened({ role: "status", text: t("workspace.desktop.opening") });
      window.location.assign(address);
    } catch (failure) {
      setOpened({ role: "alert", text: t(failure instanceof DesktopRefused ? failure.text : "workspace.desktop.failed") });
    }
  };
  return <div className="cp-settings-pane cp-devices">
    <section className="cp-settings-section" aria-labelledby="cp-devices-title">
      <div className="cp-settings-section-head">
        <h3 id="cp-devices-title">{t("copilot.device.title")}</h3>
        <p className="cp-intro">{t(allowed ? "copilot.device.intro" : "copilot.device.off")}</p>
        {allowed && <p className="cp-intro">{t(`copilot.device.reach.${allowed.reach}`)}</p>}
      </div>
      {devices.length > 0 && <ul className="cp-device-list">{devices.map(device => <Program key={device.id} device={device} allowed={allowed}/>)}</ul>}
      {allowed && (phone ? <p className="cp-intro">{t("copilot.device.onComputer")}</p> : <div>
        <button type="button" className="cp-chip" onClick={() => void open()}><Monitor size={18} aria-hidden/>{t(devices.length ? "copilot.device.another" : "copilot.device.setUp")}</button>
      </div>)}
      {opened && <p role={opened.role} className={opened.role === "alert" ? "cp-error" : "cp-intro"}>{opened.text}</p>}
      {error && <p className="cp-error" role="alert">{error}</p>}
    </section>
  </div>;
}
