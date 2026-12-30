import { useLiveRevision } from "@open-workspace/client-core/live";
import { directoryChanged, seatEvents } from "@open-workspace/core/directory-admin";
import type { DirectoryChange, DirectoryList, SeatOverview } from "@open-workspace/core/directory-admin";
import { useEffect } from "react";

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
  activation: ["activation", "members"],
} satisfies Record<string, DirectoryList[]>;

/** Re-read only the affected lists. Several members can change in a single import or handover. */
export function useDirectoryRevision(list?: keyof typeof dependencies) {
  const types = list ? [directoryChanged.type] : [];
  if (list === "seats") types.push(seatEvents[0].type);
  return useLiveRevision(types, (event) => {
    if (!list) return false;
    if (event.type === seatEvents[0].type) return true;
    const { lists } = event.data as DirectoryChange;
    return dependencies[list].some((dependency) => lists.includes(dependency));
  });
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
