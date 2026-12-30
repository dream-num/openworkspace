import { useLiveEvents } from "@open-workspace/client-core/live";
import { directoryChanged, seatEvents } from "@open-workspace/core/directory-admin";
import type { DirectoryChange, DirectoryList, SeatOverview } from "@open-workspace/core/directory-admin";
import { useCallback, useEffect, useRef, useState } from "react";

// Paths, effective group membership and role scopes are derived from other lists.
const dependencies = {
  members: ["members", "departments"],
  invitations: ["invitations"],
  former: ["former"],
  groups: ["groups", "members", "departments"],
  departments: ["departments"],
  tree: ["departments", "members", "roles"],
  roles: ["roles", "members", "groups", "departments"],
  seats: ["members", "invitations", "departments"],
  activation: ["activation"],
} satisfies Record<string, DirectoryList[]>;

/** Re-read only the affected lists. Several members can change in a single import or handover. */
export function useDirectoryRevision(list?: keyof typeof dependencies) {
  const [revision, setRevision] = useState(0);
  const frame = useRef<number>(undefined);
  const refresh = useCallback(() => {
    if (document.hidden || frame.current !== undefined) return;
    frame.current = requestAnimationFrame(() => {
      frame.current = undefined;
      setRevision((value) => value + 1);
    });
  }, []);

  const types = list ? [directoryChanged.type] : [];
  if (list === "seats") types.push(seatEvents[0].type);
  useLiveEvents(
    types,
    (event) => {
      if (!list) return;
      if (event.type === seatEvents[0].type) return refresh();
      const { lists } = event.data as DirectoryChange;
      if (dependencies[list].some((dependency) => lists.includes(dependency))) refresh();
    },
    (reason) => {
      if (reason !== "subscribed") refresh();
    },
  );

  useEffect(() => {
    if (!list) return;
    // On return, a roster read already reloads the two onboarding reports.
    if (list !== "activation") {
      document.addEventListener("visibilitychange", refresh);
      window.addEventListener("focus", refresh);
    }
    return () => {
      document.removeEventListener("visibilitychange", refresh);
      window.removeEventListener("focus", refresh);
      if (frame.current !== undefined) cancelAnimationFrame(frame.current);
      frame.current = undefined;
    };
  }, [list, refresh]);
  return revision;
}

/** Expiration has no writer to emit an event. A 30-day link outlives a single browser timeout. */
export function useInvitationExpiry(
  seats: SeatOverview | undefined,
  reloadSeats: () => void,
  reloadInvitations?: () => void,
) {
  useEffect(() => {
    if (!seats?.nextInvitationExpiryInMs) return;
    const end = Date.now() + seats.nextInvitationExpiryInMs;
    let timer: number;
    function check() {
      const remaining = end - Date.now();
      if (remaining > 0) {
        timer = window.setTimeout(check, Math.min(remaining, 2_147_483_647));
      } else if (!document.hidden) {
        reloadSeats();
        reloadInvitations?.();
      }
    }
    check();
    return () => window.clearTimeout(timer);
  }, [seats, reloadSeats, reloadInvitations]);
}
