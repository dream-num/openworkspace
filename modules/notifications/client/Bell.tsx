import { useSession, useSessionAccountItem } from "@open-workspace/client-core/account";
import { useT } from "@open-workspace/client-core/i18n";
import { Popover } from "@open-workspace/client-core/shell";
import { IconButton } from "@open-workspace/client-core/ui/IconButton";
import { Bell as BellIcon, ChevronRight, Moon, Settings } from "@open-workspace/client-core/ui/icons";
import { SelectControl } from "@open-workspace/client-core/ui/Select";
import { ATTENTION_FILTER_KINDS } from "@open-workspace/core/attention";
import { useState } from "react";
import type { MouseEvent } from "react";
import { mark, notificationRoute, refresh, setPauseDialog, useUnread } from "./data";
import type { AttentionFilterStatus } from "./data";
import { NotificationFilters, NotificationList } from "./List";
import "./notifications.css";

export default function Bell() {
  const t = useT();
  const unread = useUnread();
  const quiet = useSessionAccountItem(useSession())?.quiet;
  const [status, setStatus] = useState<AttentionFilterStatus>("all");
  const [kind, setKind] = useState("");
  if (unread === undefined) return null;

  const all = (event: MouseEvent) => {
    event.stopPropagation();
    void mark({ all: true }).then(refresh, refresh);
  };
  const shown = unread > 99 ? "99+" : String(unread);
  return (
    <Popover
      className="nt-bell"
      label={unread ? t("notifications.bellUnread", { count: unread }) : t("notifications.title")}
      offset={8}
      icon={
        <>
          {quiet ? <Moon size={24} filled /> : <BellIcon size={24} filled={unread > 0} />}
          {unread > 0 && (
            <span className="nt-badge" aria-hidden>
              {shown}
            </span>
          )}
        </>
      }
    >
      <div className="nt-panel">
        <div className="nt-head">
          <h2>{t("notifications.title")}</h2>
          {status !== "dismissed" && (
            <button type="button" className="nt-text-button" disabled={!unread} onClick={all}>
              {unread ? t("notifications.markAllReadCount", { count: unread }) : t("notifications.markAllRead")}
            </button>
          )}
          <IconButton
            icon={Moon}
            label={t(quiet ? "workspace.doNotDisturbOn" : "workspace.doNotDisturb")}
            aria-haspopup="dialog"
            onClick={() => setPauseDialog(true)}
          />
          <a
            className="nt-icon-button"
            href="#/notifications/settings"
            aria-label={t("notifications.settings")}
            title={t("notifications.settings")}
          >
            <Settings size={20} />
          </a>
        </div>
        {/* oxlint-disable-next-line jsx-a11y/click-events-have-key-events, jsx-a11y/no-static-element-interactions -- Prevent the surrounding popover from closing on clicks in the filter controls. */}
        <div className="nt-bell-filters" onClick={(event) => event.stopPropagation()}>
          <NotificationFilters status={status} onChange={setStatus} />
          <SelectControl
            className="nt-kind-select"
            aria-label={t("notifications.attention.filterKind")}
            value={kind}
            onChange={(event) => setKind(event.target.value)}
          >
            <option value="">{t("notifications.attention.allKinds")}</option>
            {ATTENTION_FILTER_KINDS.map((entry) => (
              <option key={entry.id} value={entry.id}>
                {t(`notifications.attention.kind.${entry.key}`)}
              </option>
            ))}
          </SelectControl>
        </div>
        <NotificationList status={status} kind={kind || undefined} limit={10} variant="bell" />
        <a className="nt-all" href={notificationRoute(status, kind)}>
          {t("notifications.seeAll")}
          <ChevronRight size={18} aria-hidden />
        </a>
      </div>
    </Popover>
  );
}
