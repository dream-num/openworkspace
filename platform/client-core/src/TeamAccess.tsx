import type { WorkspaceAddressStatus as Address } from "@open-workspace/core/api";
import { useEffect, useRef, useState } from "react";
import { callCapability } from "./capabilities";
import { useT } from "./i18n";
import { serverStatus } from "./server";
import { Button } from "./ui/Button";
import { Dialog } from "./ui/Dialog";
import { Check, ChevronDown, CircleCheck, Copy, ExternalLink, Lock, Monitor, Users } from "./ui/icons";
import { LoadingBar } from "./ui/LoadingBar";
import { Select } from "./ui/Select";
import { TextField, inIntegerRange } from "./ui/TextField";
import "./team-access.css";

export const teamAdmin = "#/admin/p/console.https";
export const teamInvite = "#/admin/p/organization.users/invite";

/** Only the private desktop launcher opts in. A loopback address alone can also be a development server. */
export function useDesktopTeam() {
  const [offered, setOffered] = useState<boolean | undefined>(location.hostname === "127.0.0.1" ? undefined : false);
  useEffect(() => {
    if (location.hostname !== "127.0.0.1") return;
    let current = true;
    void serverStatus().then((status) => {
      if (current) setOffered(!!status?.desktopTeam);
    });
    return () => {
      current = false;
    };
  }, []);
  return offered;
}

interface Props {
  onClose: () => void;
  onInvite: () => void;
  onChange?: (address: Address) => void;
  initial?: Address;
  /** The directory should go directly to its existing invite form on subsequent visits. */
  inviting?: boolean;
}
export function TeamAccess({ onClose, onInvite, initial, onChange, inviting }: Props) {
  const t = useT();
  const [address, setAddress] = useState(initial);
  const team = address?.team;
  const [network, choose] = useState("");
  const [port, setPort] = useState<string>();
  const origin = useRef<HTMLElement>(null);
  const [advanced, expand] = useState(false);
  const [confirm, setConfirm] = useState(false);
  const [busy, setBusy] = useState(false);
  const [failed, setFailed] = useState(false);
  const [attempt, retry] = useState(0);
  const [copied, setCopied] = useState(false);
  const locked = useRef(false);
  const invite = useRef(onInvite);
  useEffect(() => {
    invite.current = onInvite;
  }, [onInvite]);

  useEffect(() => {
    if (initial && !attempt) return;
    let current = true;
    async function load() {
      try {
        if (inviting) {
          const status = await serverStatus(true);
          if (!current) return;
          if (status?.desktopTeam && status.workspaceOrigin?.startsWith("https://")) {
            invite.current();
            return;
          }
        }
        const next = await callCapability<Address>("workspace.address.get", {});
        if (!current) return;
        if (!next.team) setFailed(true);
        else setAddress(next);
      } catch {
        if (current) setFailed(true);
      }
    }
    void load();
    return () => {
      current = false;
    };
  }, [initial, inviting, attempt]);

  const networks = team?.networks ?? [];
  const active = team?.origin;
  const selected =
    network || (networks.some((one) => one.ip === team?.ip) ? team?.ip : networks.length === 1 ? networks[0].ip : "");
  const value = port ?? String(team?.port ?? 3443);
  const valid = inIntegerRange(value, 1024, 65535);
  async function change(enabled: boolean) {
    if (!address || locked.current || (enabled && (!selected || !valid))) return;
    locked.current = true;
    setBusy(true);
    setFailed(false);
    try {
      const next = await callCapability<Address>("workspace.address.configure", {
        version: address.version,
        team: enabled ? { enabled, ip: selected, port: Number(value) } : { enabled },
      });
      if (!next.team || !!next.team.origin !== enabled) throw new Error("Missing desktop listener state");
      setAddress(next);
      void serverStatus(true);
      onChange?.(next);
      setConfirm(false);
      expand(false);
      if (!enabled) onClose();
    } catch {
      setFailed(true);
      expand(true);
    } finally {
      locked.current = false;
      setBusy(false);
    }
  }
  const stop = () => {
    setFailed(false);
    setConfirm(true);
  };
  const title = confirm
    ? t("workspace.teamAccess.stopTitle")
    : active
      ? t("workspace.teamAccess.ready")
      : t("workspace.teamAccess.title");
  const actions = confirm ? (
    <>
      <Button
        variant="text"
        disabled={busy}
        onClick={() => {
          setConfirm(false);
          setFailed(false);
        }}
      >
        {t("workspace.teamAccess.cancel")}
      </Button>
      <Button variant="danger" disabled={busy} onClick={() => void change(false)}>
        {t("workspace.teamAccess.stop")}
      </Button>
    </>
  ) : active ? (
    <>
      <Button variant="outlined" href={teamAdmin} target="_blank" rel="noopener" icon={ExternalLink}>
        {t("workspace.teamAccess.connect")}
      </Button>
      <Button variant="filled" onClick={onInvite}>
        {t("workspace.teamAccess.invite")}
      </Button>
    </>
  ) : (
    <>
      <Button variant="text" disabled={busy} onClick={onClose}>
        {t("workspace.teamAccess.later")}
      </Button>
      {team && networks.length ? (
        <Button variant="filled" disabled={busy || !selected || !valid} onClick={() => void change(true)}>
          {busy ? t("workspace.teamAccess.checking") : t("workspace.teamAccess.enable")}
        </Button>
      ) : (
        (failed || team) && (
          <Button
            variant="filled"
            onClick={() => {
              setFailed(false);
              setAddress(undefined);
              retry((n) => n + 1);
            }}
          >
            {t("workspace.teamAccess.refresh")}
          </Button>
        )
      )}
    </>
  );

  return (
    <Dialog
      open
      className="ow-team-access"
      title={title}
      actions={actions}
      closeLabel={busy ? undefined : t("workspace.teamAccess.close")}
      onOpenChange={(open) => {
        if (!open && !locked.current) onClose();
      }}
    >
      {busy && <LoadingBar label={t("workspace.teamAccess.checking")} />}
      {failed && (
        <p role="alert">
          {t(
            !team
              ? "workspace.teamAccess.readError"
              : confirm
                ? "workspace.teamAccess.stopError"
                : "workspace.teamAccess.error",
          )}
        </p>
      )}
      {!team ? (
        !failed && <LoadingBar label={t("workspace.teamAccess.loading")} />
      ) : confirm ? (
        <p>{t("workspace.teamAccess.stopDetail")}</p>
      ) : active ? (
        <div className="ow-team-content">
          <p>{t("workspace.teamAccess.readyLead")}</p>
          <div className="ow-team-address">
            <CircleCheck aria-hidden size={24} />
            <bdi ref={origin} dir="ltr">
              {active}
            </bdi>
            <Button
              variant="text"
              size="sm"
              icon={copied ? Check : Copy}
              onClick={async () => {
                try {
                  await navigator.clipboard.writeText(active);
                  setCopied(true);
                } catch {
                  if (origin.current) window.getSelection()?.selectAllChildren(origin.current);
                }
              }}
            >
              {t(copied ? "workspace.teamAccess.copied" : "workspace.teamAccess.copy")}
            </Button>
          </div>
          <p className="ow-team-muted">{t("workspace.teamAccess.trust")}</p>
          {initial && (
            <Button variant="text" size="sm" onClick={stop}>
              {t("workspace.teamAccess.stop")}
            </Button>
          )}
        </div>
      ) : (
        <div className="ow-team-content">
          <p>{t("workspace.teamAccess.lead")}</p>
          <div className="ow-team-points">
            <Lock aria-hidden size={20} />
            <span>{t("workspace.teamAccess.https")}</span>
            <Monitor aria-hidden size={20} />
            <span>{t("workspace.teamAccess.running")}</span>
            <Users aria-hidden size={20} />
            <span>{t("workspace.teamAccess.keep")}</span>
          </div>
          <p className="ow-team-muted">{t("workspace.teamAccess.power")}</p>
          {team.paused && <output>{t("workspace.teamAccess.paused")}</output>}
          {!networks.length ? (
            <output>{t("workspace.teamAccess.offline")}</output>
          ) : (
            <>
              {(networks.length > 1 || advanced) && (
                <Select
                  label={t("workspace.teamAccess.network")}
                  value={selected}
                  disabled={busy}
                  onChange={(event) => choose(event.currentTarget.value)}
                  options={[
                    { value: "", label: t("workspace.teamAccess.choose"), disabled: true },
                    ...networks.map(({ ip, name }) => ({
                      value: ip,
                      label: t("workspace.teamAccess.networkName", { ip, name }),
                    })),
                  ]}
                />
              )}
              <Button
                variant="text"
                size="sm"
                expanded={advanced}
                icon={ChevronDown}
                disabled={busy}
                onClick={() => expand(!advanced)}
              >
                {t("workspace.teamAccess.advanced")}
              </Button>
              {advanced && (
                <>
                  <TextField
                    label={t("workspace.teamAccess.port")}
                    type="number"
                    min={1024}
                    max={65535}
                    value={value}
                    disabled={busy}
                    error={valid ? undefined : t("workspace.teamAccess.portError")}
                    onChange={(event) => setPort(event.currentTarget.value)}
                  />
                  <p className="ow-team-muted">
                    {t("workspace.teamAccess.other")}{" "}
                    <a href={teamAdmin + "/public"} target="_blank" rel="noopener">
                      {t("workspace.teamAccess.manage")}
                    </a>
                  </p>
                </>
              )}
            </>
          )}
          {team.paused && (
            <Button variant="text" disabled={busy} onClick={stop}>
              {t("workspace.teamAccess.stop")}
            </Button>
          )}
        </div>
      )}
    </Dialog>
  );
}
