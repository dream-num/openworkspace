import { registerSessionAccountItem, sessionScope, useSession } from "@open-workspace/client-core/account";
import { useT } from "@open-workspace/client-core/i18n";
import { DoNotDisturbDialog, DoNotDisturbEntry } from "@open-workspace/client-core/ui/DoNotDisturb";
import { Moon } from "@open-workspace/client-core/ui/icons";
import { DEFAULT_NOTIFICATION_PAUSE_MINUTES } from "@open-workspace/core/attention";
import type { NotificationPause } from "@open-workspace/core/attention";
import { useEffect, useState } from "react";
import { getAttentionPreferences, setPauseDialog, updateNotificationPause, usePauseDialog } from "./data";

/** One session owns the dialog, so closing a bell, card or account popover never unmounts it. */
export function WorkspacePause({
  pause,
  reload,
  saved,
}: {
  pause?: NotificationPause;
  reload(): void;
  saved(value: NotificationPause): void;
}) {
  const scope = sessionScope(useSession());
  const t = useT();
  const open = usePauseDialog();
  const [durations, setDurations] = useState<readonly number[]>(DEFAULT_NOTIFICATION_PAUSE_MINUTES);
  const [now, tick] = useState(Date.now);
  const manual = (pause?.pausedUntil ?? 0) > now ? pause?.pausedUntil : undefined;
  const focus = (pause?.focusUntil ?? 0) > now ? pause?.focusUntil : undefined;
  const until = Math.max(manual ?? 0, focus ?? 0) || null;

  useEffect(() => {
    if (!scope) return;
    return registerSessionAccountItem({
      scope,
      quiet: pause ? !!until : undefined,
      item: <DoNotDisturbEntry until={until} onOpen={() => setPauseDialog(true)} />,
      status: until
        ? {
            label: t("workspace.doNotDisturbOn"),
            icon: (
              <span className="ow-ui-quiet-status" aria-hidden>
                <Moon size={14} filled />
              </span>
            ),
          }
        : undefined,
    });
  }, [scope, until, !!pause, t]);
  useEffect(
    () => () => {
      setPauseDialog(false);
    },
    [],
  );
  useEffect(() => {
    if (!open) return;
    let live = true;
    void getAttentionPreferences().then(
      (prefs) => {
        if (live && prefs.pauseMinutes) setDurations(prefs.pauseMinutes);
      },
      () => {},
    );
    return () => {
      live = false;
    };
  }, [open]);
  useEffect(() => {
    const refresh = () => {
      tick(Date.now());
      reload();
    };
    const first = Math.min(manual ?? Infinity, focus ?? Infinity);
    const timer = Number.isFinite(first)
      ? window.setTimeout(refresh, Math.max(0, Math.min(first - Date.now(), 2_147_483_647)))
      : undefined;
    window.addEventListener("focus", refresh);
    return () => {
      window.clearTimeout(timer);
      window.removeEventListener("focus", refresh);
    };
  }, [manual, focus, reload, now]);

  return open ? (
    <DoNotDisturbDialog
      until={manual ?? null}
      focusUntil={focus}
      durations={durations}
      onClose={() => setPauseDialog(false)}
      onSave={async (pausedUntil) => saved(await updateNotificationPause(pausedUntil))}
    />
  ) : null;
}
