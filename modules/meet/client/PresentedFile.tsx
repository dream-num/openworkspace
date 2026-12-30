import { callCapability } from "@open-workspace/client-core/capabilities";
import { useLiveEvents } from "@open-workspace/client-core/live";
import type { CallPresentation } from "@open-workspace/core/call-presentation";
import { useCallback, useEffect, useState } from "react";
import { MEET_EVENTS } from "./common";
import { createFileAppearance, PresentationStage } from "./Presentation";

const nothing = () => {};

/**
 * The file that is presented in a call, alone: `#/meet/present/<call>`. The desktop client draws the call and the
 * stage's own bars, and shows this between them (apps/desktop/apps/meet/src/call/present). It leads the file by the
 * address, and hears there what the person did:
 * - `presenter=1`: the person presents it.
 * - `own=1`: they look around by themselves. The page writes this too, as soon as they go somewhere else in the file.
 * - `dark=0|1`: how the file looks for them alone. Left out, it looks as their workspace does.
 * - `turn=<n>&slide=<id>&play=1`: where they sent a deck from the client's controls. Each time has another number.
 * - `at=<…>`: what the client knows of the presentation. When it changes, it is read anew.
 */
export default function PresentedFile({ call, query }: { call: string; query: string }) {
  const led = new URLSearchParams(query);
  const presenter = led.get("presenter") === "1";
  const at = led.get("at");
  const dark = led.get("dark");
  const [presenting, setPresenting] = useState<CallPresentation>();
  const [changes, setChanges] = useState(0);
  const changed = () => setChanges((count) => count + 1);
  useLiveEvents(
    [MEET_EVENTS.presentationStarted, MEET_EVENTS.presentationStopped],
    (event) => {
      if (event.subject === call) changed();
    },
    changed,
  );
  useEffect(() => {
    let live = true;
    void callCapability<{ presentation?: CallPresentation }>("meet.present.get", { call }).then(({ presentation }) => {
      if (live) setPresenting(presentation);
    }, nothing);
    return () => {
      live = false;
    };
  }, [call, at, changes]);
  const [appearance] = useState(() => {
    const made = createFileAppearance();
    if (dark) made.setDarkMode(dark === "1");
    return made;
  });
  useEffect(() => {
    if (dark) appearance.setDarkMode(dark === "1");
  }, [appearance, dark]);
  const onFollows = useCallback((follows: boolean) => {
    const [path, now] = location.hash.split("?");
    const next = new URLSearchParams(now);
    if (follows !== next.has("own")) return;
    if (follows) next.delete("own");
    else next.set("own", "1");
    location.replace(`${path}?${next}`);
  }, []);
  return (
    <div className="mc mc-file-alone">
      {presenting && (
        <PresentationStage
          key={`${presenting.file.id}:${presenter ? "presenter" : "follower"}:${presenting.viewOnly ? "ro" : "rw"}`}
          call={call}
          presenting={presenting}
          appearance={appearance}
          isPresenter={presenter}
          host={false}
          phone={false}
          led={{
            follows: !led.has("own"),
            onFollows,
            turn: Number(led.get("turn")),
            slide: led.get("slide") ?? undefined,
            plays: led.has("play"),
          }}
          onChanged={nothing}
          onError={nothing}
        />
      )}
    </div>
  );
}
