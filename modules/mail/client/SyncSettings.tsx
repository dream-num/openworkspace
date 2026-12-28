import { useSession } from "@open-workspace/client-core/account";
import { callCapability } from "@open-workspace/client-core/capabilities";
import { useT } from "@open-workspace/client-core/i18n";
import { errorText } from "@open-workspace/client-core/shell";
import { LoadingBar } from "@open-workspace/client-core/ui/LoadingBar";
import { SelectControl } from "@open-workspace/client-core/ui/Select";
import { mailCacheDays, mailSyncKeys } from "@open-workspace/mail-contracts";
import { useState } from "react";

type Setting = { key: string; own?: { version: number }; effective: { value?: string | boolean } };

export function SyncSettings() {
  const t = useT();
  const workspace = useSession()?.principal?.workspace?.id;
  const [rows, setRows] = useState<Setting[]>([]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [saved, setSaved] = useState(false);
  const [mode, age, alerts] = rows;
  const smart = mode?.effective.value === "smart";

  async function refresh(change?: { row: Setting; value: string | boolean }) {
    if (busy || !workspace) return;
    setBusy(true);
    setSaved(false);
    setError("");
    try {
      if (change) {
        setRows(rows.map((row) => (row.key === change.row.key ? { ...row, effective: { value: change.value } } : row)));
        await callCapability("admin.setting.change", {
          key: change.row.key,
          value: change.value,
          expectedVersion: change.row.own?.version ?? 0,
          expectedWorkspace: workspace,
        });
      }
      const settings = await callCapability<Setting[]>("admin.setting.list", { scope: "organization" });
      const found = mailSyncKeys.flatMap((key) => settings.find((row) => row.key === key) ?? []);
      if (found.length !== mailSyncKeys.length) {
        setRows([]);
        setError(t("mail.setup.noPermission"));
        return;
      }
      setRows(found);
      setSaved(!!change);
    } catch (failure) {
      setRows(rows);
      setError(errorText(failure));
    } finally {
      setBusy(false);
    }
  }

  return (
    <details
      className="ml-sync-settings"
      onToggle={(event) => {
        if (event.currentTarget.open) void refresh();
      }}
    >
      <summary>{t("mail.sync.advanced")}</summary>
      {busy && <LoadingBar label={t("mail.admin.loading")} />}
      {mode && (
        <div className="ad-filters">
          <label className="ad-field">
            {t("mail.sync.mode")}
            <SelectControl
              className="ad-input"
              disabled={busy}
              value={String(mode.effective.value)}
              onChange={(event) => void refresh({ row: mode, value: event.target.value })}
            >
              <option value="smart">{t("mail.sync.smart")}</option>
              <option value="onDemand">{t("mail.sync.onDemand")}</option>
            </SelectControl>
          </label>
          <label className="ad-field">
            {t("mail.sync.window")}
            <SelectControl
              className="ad-input"
              disabled={busy || !smart}
              value={String(age.effective.value)}
              onChange={(event) => void refresh({ row: age, value: event.target.value })}
            >
              {mailCacheDays.map((days) => (
                <option key={days} value={days}>
                  {t("mail.sync.days", { count: Number(days) })}
                </option>
              ))}
            </SelectControl>
          </label>
          <label className="ad-switch">
            <input
              type="checkbox"
              role="switch"
              checked={smart && alerts.effective.value === true}
              aria-checked={smart && alerts.effective.value === true}
              disabled={busy || !smart}
              onChange={(event) => void refresh({ row: alerts, value: event.target.checked })}
            />
            <span>{t("mail.sync.alerts")}</span>
          </label>
        </div>
      )}
      {mode && <p className="ad-hint">{t(smart ? "mail.sync.smartHint" : "mail.sync.onDemandHint")}</p>}
      {error && <p role="alert">{error}</p>}
      {saved && (
        <p>
          <output>{t("mail.admin.saved")}</output>
        </p>
      )}
    </details>
  );
}
