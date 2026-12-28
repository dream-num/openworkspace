import type { Session } from "@open-workspace/core/api";
import type { DirectoryCard } from "@open-workspace/core/people";
import { useMemo } from "react";
import { useOffered } from "../offered-apps";
import { personActions } from "./actions";

/** A card can change while a mailbox or conversation check for the previous person is still in flight. */
export function usePersonActions(card: DirectoryCard | undefined, session: Session | null | undefined) {
  const actions = useMemo(() => {
    if (!card || !session) return [];
    return personActions(card, session.servicesOff).map((action) => ({
      ...action,
      offered: action.available?.bind(action, card),
    }));
  }, [card, session]);
  return useOffered(actions);
}
