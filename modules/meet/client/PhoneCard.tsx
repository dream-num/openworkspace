import { useSyncExternalStore } from "react";
import type { DirectoryCard } from "@open-workspace/core/people";
import { currentSession, sessionScope, useSession } from "@open-workspace/client-core/account";
import { inCall, watchInCall } from "@open-workspace/client-core/capture/call-presence";
import { translateParts, useT } from "@open-workspace/client-core/i18n";
import { Phone } from "@open-workspace/client-core/ui/icons";
import { pendingButton } from "@open-workspace/client-core/ui/usePendingAction";
import { keptCall } from "./call/kept";
import { connectPhone, usePhone, type ExtensionRequest } from "./call/phone";
import { CALLS_SERVICE } from "./common";

// Both parts follow the same live directory as Calls, including temporary teams.
function useExtension(card: DirectoryCard) {
  const session = useSession() ?? currentSession();
  const phone = usePhone();
  if (!phone.enabled || !phone.scope || phone.scope !== sessionScope(session) || session?.servicesOff?.includes(CALLS_SERVICE)) return;
  const number = phone.extensions?.find(entry => entry.user === card.id)?.number;
  if (!number || !phone.number) return;
  return { number, from: phone.number, self: card.id === session?.principal?.user.id };
}

export function ExtensionFact({ card }: { card: DirectoryCard }) {
  const extension = useExtension(card);
  if (!extension) return null;
  return <li className="pc-fact">{translateParts("meet.phone.cardExtension", {
    number: <bdi key="number" dir="ltr" className="pc-mark">{extension.number}</bdi>,
  })}</li>;
}

export function ExtensionAction({ card }: { card: DirectoryCard }) {
  const extension = useExtension(card);
  if (!extension || extension.self) return null;
  return <CallButton recipient={card.id} number={extension.number} from={extension.from}/>;
}

function CallButton({ recipient, number, from }: ExtensionRequest) {
  const t = useT();
  const phone = usePhone();
  const occupied = useSyncExternalStore(watchInCall, inCall);
  const kept = useSyncExternalStore(keptCall.subscribe, keptCall.get);
  const pending = phone.dialing === recipient;
  const reason = !phone.ready ? t("meet.phone.down") : occupied || kept || phone.call ? t("meet.phone.occupied") : undefined;
  const label = t("meet.phone.callExtension", { number, from });
  return <button type="button" className="pc-action" data-action-id="phone-extension"
    aria-label={label} title={reason ?? label} aria-description={reason}
    {...pendingButton(pending, !!reason || phone.busy, t("meet.phone.calling"))}
    onClick={() => void connectPhone({ recipient, number, from })}>
    <Phone size={20}/>
  </button>;
}
