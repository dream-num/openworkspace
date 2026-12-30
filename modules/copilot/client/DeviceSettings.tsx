import { session } from "@open-workspace/client-core/account";
import { desktopAddress, DesktopRefused } from "@open-workspace/client-core/desktop";
import { useFormFactor } from "@open-workspace/client-core/form-factor";
import { Dialog } from "@open-workspace/client-core/home/dialogs";
import { useT } from "@open-workspace/client-core/i18n";
import { displayDateTime } from "@open-workspace/client-core/model";
import { errorText } from "@open-workspace/client-core/shell";
import { Checkbox } from "@open-workspace/client-core/ui/Checkbox";
import { CircleAlert, EllipsisVertical, Info, Monitor, Pencil, Trash2 } from "@open-workspace/client-core/ui/icons";
import { Menu } from "@open-workspace/client-core/ui/Menu";
import { SelectControl } from "@open-workspace/client-core/ui/Select";
import { Switch } from "@open-workspace/client-core/ui/Switch";
import { TextField } from "@open-workspace/client-core/ui/TextField";
import { usePendingAction } from "@open-workspace/client-core/ui/usePendingAction";
import { deviceAsks } from "@open-workspace/copilot-contracts";
import type { DeviceAllowance, DeviceAsks, DeviceView } from "@open-workspace/copilot-contracts";
import { useId, useRef, useState } from "react";
import type { ReactNode } from "react";
import { choose, chosen, isWithin, levelOf, levelsOf, levelWord, obstacle, rightsOf, trouble } from "./device-choice";
import type { DeviceLevel } from "./device-choice";
import { useNames } from "./device-names";
import { changeDevice, removeDevice, useDevices } from "./device-store";

/*
 * The agent programs on the person's computers (decision 0152). They are connected in the desktop app, which is where
 * they run. Here the person chooses the model it answers with and says what it may be used for, takes a permission
 * back, or removes one. What allows it more stays closed here and says where it is opened. The desktop app has the same
 * lines in the same order.
 */

/** One line of the settings: what it is about, what is chosen, and what that means where it needs a word. */
function Line({ label, hint, children }: { label: string; hint?: ReactNode; children: ReactNode }) {
  return (
    <div className="cp-device-line">
      <span aria-hidden>{label}</span>
      <div>
        {children}
        {hint && <small>{hint}</small>}
      </div>
    </div>
  );
}

/** The model, effort and speed. The first choice of each is the program's own, which it may change itself. */
function Answers({ device }: { device: DeviceView }) {
  const t = useT();
  const names = useNames();
  const [error, setError] = useState("");
  const { id, name, models } = device;
  const { model, effort, speed } = chosen(device);
  const preset = models.find((entry) => entry.preset);
  if (!models.length)
    return (
      <Line label={t("copilot.device.model")}>
        <span>{t("copilot.device.ownModel", { name })}</span>
      </Line>
    );
  const pick = (change: Parameters<typeof choose>[1]) => {
    setError("");
    changeDevice({ id, choice: choose(device, change) }).catch((failure: unknown) => setError(errorText(failure)));
  };
  return (
    <Line
      label={t(
        model && !model.efforts?.length && !model.speeds?.length ? "copilot.device.model" : "copilot.device.answersBy",
      )}
      hint={
        error && (
          <span className="cp-error" role="alert">
            {error}
          </span>
        )
      }
    >
      <div className="cp-device-answers">
        <SelectControl
          className="ow-ui-select"
          aria-label={t("copilot.device.model")}
          value={model && !model.preset ? model.id : ""}
          onChange={(event) => pick({ model: event.target.value || preset?.id })}
        >
          <option value="">
            {preset ? t("copilot.device.default", { model: preset.name }) : t("copilot.device.default.unnamed")}
          </option>
          {models
            .filter((entry) => !entry.preset)
            .map((entry) => (
              <option key={entry.id} value={entry.id}>
                {entry.name}
              </option>
            ))}
        </SelectControl>
        {(!!model?.efforts?.length || !!model?.speeds?.length) && (
          <div className="cp-device-answers">
            {!!model.efforts?.length && (
              <SelectControl
                className="ow-ui-select"
                aria-label={t("copilot.device.effort")}
                value={effort ?? ""}
                onChange={(event) => pick({ effort: event.target.value })}
              >
                {!effort && <option value="">{t("copilot.device.effort")}</option>}
                {model.efforts.map((entry) => (
                  <option key={entry} value={entry}>
                    {names.effort(entry)}
                  </option>
                ))}
              </SelectControl>
            )}
            {!!model.speeds?.length && (
              <SelectControl
                className="ow-ui-select"
                aria-label={t("copilot.device.speed")}
                value={speed ?? ""}
                onChange={(event) => pick({ speed: event.target.value || null })}
              >
                <option value="">{t("copilot.device.speed.standard")}</option>
                {model.speeds.map((entry) => (
                  <option key={entry.id} value={entry.id}>
                    {names.speed(entry)}
                  </option>
                ))}
              </SelectControl>
            )}
          </div>
        )}
      </div>
    </Line>
  );
}

function Program({ device, allowed }: { device: DeviceView; allowed?: DeviceAllowance }) {
  const t = useT();
  const locked = useId();
  const [asking, setAsking] = useState<"rename" | "remove">();
  const [computer, setComputer] = useState("");
  const [error, setError] = useState("");
  const [asked, setAsked] = useState("");
  const input = useRef<HTMLInputElement>(null);
  const action = usePendingAction();
  const { id, name, deviceName, folder, version = "" } = device;
  const why = trouble(device, allowed);
  const refused = why === "refused";
  const change = (update: Parameters<typeof changeDevice>[0]) => {
    setError("");
    changeDevice(update).catch((failure: unknown) => setError(errorText(failure)));
  };
  const close = () => {
    if (!action.pending) {
      setAsking(undefined);
      setAsked("");
    }
  };
  const run = (work: () => Promise<void>) =>
    action.run("dialog", async () => {
      setAsked("");
      try {
        await work();
        setAsking(undefined);
      } catch (failure) {
        setAsked(errorText(failure));
      }
    });
  // The program can answer on its own computer, and the person would find out elsewhere only when they ask.
  const elsewhere = device.main && !why ? obstacle({ ...device, online: true }, allowed) : undefined;
  const level = levelOf(device);
  // The rule may have become narrower than what the person chose. It is shown as it is now.
  const levels = levelsOf(device, allowed);
  // In the terminal the program's own settings say when it asks.
  const asks = level !== "read" && !device.terminal;
  // More than it has is given at its own computer.
  const isClosed =
    levels.some((entry) => !isWithin(entry, level)) ||
    (asks && device.asks === "always" && allowed?.asks !== "always") ||
    (Boolean(allowed?.remote) && !(device.handover && device.remote));
  return (
    <li className="cp-device" aria-label={t("copilot.device.on", { name, computer: deviceName })}>
      <div className="cp-device-head">
        <span className="cp-device-sign" aria-hidden>
          <Monitor size={20} />
        </span>
        <div className="cp-device-name">
          <strong>{name}</strong>
          <span>{deviceName}</span>
          <span data-online={device.online || undefined}>
            {device.online
              ? t("copilot.device.online")
              : device.seenAt
                ? t("copilot.device.seen", { time: displayDateTime(device.seenAt) })
                : t("copilot.device.offline")}
          </span>
        </div>
        <Menu
          triggerClassName="cp-icon"
          triggerLabel={t("copilot.device.more", { name, computer: deviceName })}
          trigger={<EllipsisVertical size={20} />}
          entries={[
            ...(refused
              ? []
              : [
                  {
                    id: "rename",
                    label: t("copilot.device.rename"),
                    icon: Pencil,
                    onSelect: () => {
                      setComputer(deviceName);
                      setAsking("rename");
                    },
                  },
                ]),
            {
              id: "remove",
              label: t("workspace.remove"),
              icon: Trash2,
              danger: true,
              onSelect: () => setAsking("remove"),
            },
          ]}
        />
      </div>
      {why && (
        <output className="cp-device-problem">
          <CircleAlert size={18} aria-hidden />
          {t(`copilot.device.blocked.${why}`, { name, computer: deviceName, version })}
        </output>
      )}
      {!why && device.untested && (
        <p className="cp-device-note" role="note">
          <Info size={18} aria-hidden />
          {t("copilot.device.untested", { name, version })}
        </p>
      )}
      {!refused && (
        <div className="cp-device-options">
          <Line
            label={t("copilot.device.main")}
            hint={elsewhere && t(`copilot.device.blocked.${elsewhere}`, { name, computer: deviceName })}
          >
            <div className="cp-device-switch">
              <Switch
                aria-label={t("copilot.device.main")}
                checked={device.main}
                onCheckedChange={(main) => change({ id, main })}
              />
            </div>
          </Line>
          <Line label={t("copilot.device.folder")}>
            {folder ? (
              <strong dir="auto">{folder}</strong>
            ) : (
              <span>{t(`copilot.device.folder.${device.terminal ? "own" : "none"}`)}</span>
            )}
          </Line>
          <Answers device={device} />
          {(levels.length > 1 || device.terminal) && (
            <Line
              label={t("copilot.device.level")}
              hint={
                level === "outside" &&
                t(device.terminal ? "copilot.device.level.terminalHint" : "copilot.device.level.outsideHint")
              }
            >
              {levels.length > 1 ? (
                <SelectControl
                  className="ow-ui-select"
                  aria-label={t("copilot.device.level")}
                  aria-describedby={isClosed ? locked : undefined}
                  value={level}
                  onChange={(event) => change({ id, ...rightsOf(event.target.value as DeviceLevel) })}
                >
                  {levels.map((entry) => (
                    <option key={entry} value={entry} disabled={!isWithin(entry, level)}>
                      {t(`copilot.device.level.${levelWord(entry, allowed)}`)}
                    </option>
                  ))}
                </SelectControl>
              ) : (
                <span>{t(`copilot.device.level.${levelWord(level, allowed)}`)}</span>
              )}
            </Line>
          )}
          {asks && (
            <Line
              label={t("copilot.device.asks")}
              hint={t(
                allowed?.asks === "always"
                  ? "copilot.device.asks.organization"
                  : `copilot.device.asks.${device.asks === "always" ? "always" : "beyond"}Hint`,
              )}
            >
              <SelectControl
                className="ow-ui-select"
                aria-label={t("copilot.device.asks")}
                aria-describedby={isClosed ? locked : undefined}
                value={device.asks}
                disabled={allowed?.asks === "always"}
                onChange={(event) => change({ id, asks: event.target.value as DeviceAsks })}
              >
                {deviceAsks.map((entry) => (
                  <option key={entry} value={entry} disabled={entry === "outside" && device.asks !== entry}>
                    {t(`copilot.device.asks.${entry === "always" ? entry : "beyond"}`)}
                  </option>
                ))}
              </SelectControl>
            </Line>
          )}
          {(device.handover || device.remote || allowed?.remote) && (
            <Line label={t("copilot.device.from")}>
              <fieldset className="ow-group cp-device-from" aria-label={t("copilot.device.from")}>
                {(["handover", "remote"] as const).map((entry) => (
                  <label key={entry} className="cp-device-check">
                    <Checkbox
                      checked={device[entry]}
                      disabled={!device[entry]}
                      aria-describedby={device[entry] ? undefined : locked}
                      onChange={() => change({ id, [entry]: false })}
                    />
                    {t(`copilot.device.${entry}`)}
                  </label>
                ))}
              </fieldset>
            </Line>
          )}
          {isClosed && (
            <small id={locked} className="cp-device-closed">
              {t("copilot.device.turnOnThere", { computer: deviceName })}
            </small>
          )}
        </div>
      )}
      {error && (
        <p className="cp-error" role="alert">
          {error}
        </p>
      )}
      {asking === "rename" && (
        <Dialog title={t("copilot.device.rename")} focus={input} onClose={close}>
          <form
            onSubmit={(event) => {
              event.preventDefault();
              if (computer.trim()) void run(() => changeDevice({ id, deviceName: computer.trim() }));
            }}
          >
            <TextField
              label={t("copilot.device.computer")}
              inputRef={input}
              value={computer}
              maxLength={80}
              error={asked}
              errorSide="top"
              revealError
              onChange={(event) => {
                setComputer(event.target.value);
                setAsked("");
              }}
            />
            <div className="dialog-actions">
              <button type="button" className="text-button" disabled={Boolean(action.pending)} onClick={close}>
                {t("workspace.cancel")}
              </button>
              <button type="submit" className="text-button" {...action.button("dialog", !computer.trim())}>
                {t("workspace.rename")}
              </button>
            </div>
          </form>
        </Dialog>
      )}
      {asking === "remove" && (
        <Dialog title={t("copilot.device.removeTitle", { name, computer: deviceName })} onClose={close}>
          <p>{t("copilot.device.removeText", { name })}</p>
          {asked && <p role="alert">{asked}</p>}
          <div className="dialog-actions">
            <button type="button" className="text-button" disabled={Boolean(action.pending)} onClick={close}>
              {t("workspace.cancel")}
            </button>
            <button
              type="button"
              className="text-button"
              {...action.button("dialog")}
              onClick={() => void run(() => removeDevice(id))}
            >
              {t("workspace.remove")}
            </button>
          </div>
        </Dialog>
      )}
    </li>
  );
}

/** Nothing at all where the organization does not offer it and the person has none connected. */
export function DeviceSettings() {
  const t = useT();
  const phone = useFormFactor() === "mobile";
  const { list, error } = useDevices({ watched: true });
  const [opened, setOpened] = useState<{ role: "status" | "alert"; text: string }>();
  if (error && !list)
    return (
      <div className="cp-settings-pane">
        <p className="cp-error" role="alert">
          {error}
        </p>
      </div>
    );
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
      setOpened({
        role: "alert",
        text: t(failure instanceof DesktopRefused ? failure.text : "workspace.desktop.failed"),
      });
    }
  };
  return (
    <div className="cp-settings-pane cp-devices">
      <section className="cp-settings-section" aria-labelledby="cp-devices-title">
        <div className="cp-settings-section-head">
          <h3 id="cp-devices-title">{t("copilot.device.title")}</h3>
          <p className="cp-intro">{t(allowed ? "copilot.device.intro" : "copilot.device.off")}</p>
          {allowed && <p className="cp-intro">{t(`copilot.device.reach.${allowed.reach}`)}</p>}
        </div>
        {devices.length > 0 && (
          <ul className="cp-device-list">
            {devices.map((device) => (
              <Program key={device.id} device={device} allowed={allowed} />
            ))}
          </ul>
        )}
        {allowed &&
          (phone ? (
            <p className="cp-intro">{t("copilot.device.onComputer")}</p>
          ) : (
            <div>
              <button type="button" className="cp-chip" onClick={() => void open()}>
                <Monitor size={18} aria-hidden />
                {t(devices.length ? "copilot.device.another" : "copilot.device.setUp")}
              </button>
            </div>
          ))}
        {opened && (
          <p role={opened.role} className={opened.role === "alert" ? "cp-error" : "cp-intro"}>
            {opened.text}
          </p>
        )}
        {error && (
          <p className="cp-error" role="alert">
            {error}
          </p>
        )}
      </section>
    </div>
  );
}
