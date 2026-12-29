import { Popover } from "@base-ui/react/popover";
import type { Session } from "@open-workspace/core/api";
import { desktopOfferCapabilities } from "@open-workspace/core/desktop-offer";
import type { DesktopOffer as Offer } from "@open-workspace/core/desktop-offer";
import { personalOnboardingCapabilities } from "@open-workspace/core/setup";
import type { PersonalOnboardingView } from "@open-workspace/core/setup";
import { useEffect, useId, useMemo, useState, useSyncExternalStore } from "react";
import { sessionScope } from "./account";
import { landingAddress, onboardingFor } from "./apps";
import { callCapability } from "./capabilities";
import { desktopHere } from "./desktop";
import { useT } from "./i18n";
import { currentPack } from "./interface";
import { usePopoverPlacement } from "./overlays/placement";
import { Button } from "./ui/Button";
import { Monitor } from "./ui/icons";
import "./desktop-entry.css";

/*
 * The one time the page speaks of the desktop client by itself: a card at the account's button, on the page a person
 * starts on. The server keeps that it was answered, or that a client was connected, for the account
 * (core/desktop-offer.ts). It waits until the newcomer's own steps are done or skipped, so that nobody is asked two
 * things at once, and takes neither the focus nor the page.
 */

/** The session it is settled for: nothing more to ask until the page is loaded again. */
let settled: string | undefined;

/** The first part of an address, which is the app on the screen; the workspace's own root has none. */
const place = (address = "") => address.replace(/^#?\/?/, "").split(/[/?]/)[0];

/** Where this person starts, or `undefined` where they are not offered the client. */
async function offeredOn(who: Session): Promise<string | undefined> {
  const { allowed, state } = await callCapability<Offer>(desktopOfferCapabilities.get.id, {});
  const { here } = allowed && state === "open" ? await desktopHere() : {};
  if (!here) {
    settled = sessionScope(who);
    return undefined;
  }
  const newcomer = await callCapability<PersonalOnboardingView>(personalOnboardingCapabilities.get.id, {});
  const { visibleSteps } = onboardingFor(who, who.principal?.workspace?.role === "guest");
  const left = newcomer.remainingSteps.some((step) => visibleSteps.includes(step));
  if (left && newcomer.state !== "completed" && newcomer.state !== "deferred") return undefined;
  const packDefault = currentPack()?.capabilities?.defaultStartPage;
  return place(await landingAddress(who.servicesOff, { bareRoot: true, packDefault }));
}

const onRoute = (listener: () => void) => {
  window.addEventListener("hashchange", listener);
  return () => window.removeEventListener("hashchange", listener);
};

export default function DesktopOffer({ who }: { who: Session }) {
  const t = useT();
  const text = useId();
  const scope = sessionScope(who);
  const placement = usePopoverPlacement();
  const [marker, setMarker] = useState<HTMLSpanElement | null>(null);
  const [start, setStart] = useState<string>();
  const route = useSyncExternalStore(onRoute, () => window.location.hash);

  useEffect(() => {
    if (settled === scope) return;
    let shown = true;
    void offeredOn(who).then(
      (address) => {
        if (shown) setStart(address);
      },
      () => {},
    );
    return () => {
      shown = false;
    };
    // The session object is new at each check of it; the person and the organization are what counts.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [scope]);

  function answer() {
    settled = scope;
    setStart(undefined);
    void callCapability(desktopOfferCapabilities.answer.id, {}).catch(() => {});
  }

  // The button is another one once its menu has loaded, so it is looked up each time the card is placed.
  const anchor = useMemo(
    () => ({
      getBoundingClientRect: () =>
        marker?.previousElementSibling?.querySelector(".popover-trigger")?.getBoundingClientRect() ?? new DOMRect(),
      contextElement: marker?.parentElement ?? undefined,
    }),
    [marker],
  );
  return (
    <>
      <span ref={setMarker} hidden />
      <Popover.Root open={start !== undefined && start === place(route)}>
        <Popover.Portal>
          <Popover.Positioner
            className="desktop-offer-place"
            positionMethod="fixed"
            anchor={anchor}
            side={placement.side ?? "bottom"}
            align={placement.align ?? "end"}
            sideOffset={placement.offset ?? 10}
            collisionPadding={8}
            collisionAvoidance={{ side: "flip", align: "shift", fallbackAxisSide: "none" }}
          >
            <Popover.Popup
              className="ow-ui-popover desktop-offer"
              aria-labelledby={text}
              initialFocus={false}
              finalFocus={false}
            >
              <Monitor size={24} />
              <p id={text}>{t("workspace.desktop.offer")}</p>
              <div className="desktop-offer-answers">
                <Button onClick={answer}>{t("workspace.desktop.offerNo")}</Button>
                <Button variant="tonal" href="#/desktop" onClick={answer}>
                  {t("workspace.desktop.offerYes")}
                </Button>
              </div>
            </Popover.Popup>
          </Popover.Positioner>
        </Popover.Portal>
      </Popover.Root>
    </>
  );
}
