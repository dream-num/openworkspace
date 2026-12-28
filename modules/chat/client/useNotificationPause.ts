import { displayFormats, displayTimeZone } from "@open-workspace/client-core/localization";
import { displayDate } from "@open-workspace/client-core/model";
import { useCallback, useSyncExternalStore } from "react";
import { dayIn } from "./days";

export function notificationResumeTime(until: number, locale: string, now = Date.now()) {
  const day = displayFormats()?.day ?? dayIn(displayTimeZone());
  return displayDate(
    until,
    locale,
    day(until) === day(now)
      ? { hour: "numeric", minute: "2-digit" }
      : { month: "short", day: "numeric", hour: "numeric", minute: "2-digit" },
  );
}

/** Refresh expiring messages and notification pauses when a sleeping tab regains focus. */
export function useBeforeDeadline(until: number | null | undefined) {
  const subscribe = useCallback(
    (notify: () => void) => {
      if (!until) return () => {};
      const deadline = until;
      let timer: number;
      function check() {
        window.clearTimeout(timer);
        const remaining = deadline - Date.now();
        if (remaining > 0) timer = window.setTimeout(check, Math.min(remaining, 2_147_483_647));
        else notify();
      }
      check();
      window.addEventListener("focus", check);
      return () => {
        window.clearTimeout(timer);
        window.removeEventListener("focus", check);
      };
    },
    [until],
  );
  return useSyncExternalStore(
    subscribe,
    () => (until ?? 0) > Date.now(),
    () => false,
  );
}
