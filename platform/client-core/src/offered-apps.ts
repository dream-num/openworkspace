import { useCallback, useEffect, useMemo, useState } from "react";
import { isSuiteEnabled, subscribeSession, useSession } from "./account";
import { appById, modelFeature, turnedOff } from "./apps";
import type { AppManifest } from "./apps";
import { useLiveEvents } from "./live";

type Candidate = Pick<AppManifest, "id" | "offered" | "offeredEvents">;

/** Check candidates before showing them. A late answer cannot add an entry for a previous workspace or person. */
export function useOffered<T extends Candidate>(candidates: readonly T[]) {
  const [offered, setOffered] = useState<{ candidates: readonly T[]; ids: ReadonlySet<string> }>();
  const [check, setCheck] = useState({ turn: 0, refresh: false });
  const refresh = useCallback(() => setCheck(({ turn }) => ({ turn: turn + 1, refresh: true })), []);
  const watched = candidates.some((item) => item.offeredEvents?.length);
  useLiveEvents(
    candidates.flatMap((item) => item.offeredEvents ?? []),
    refresh,
    refresh,
  );

  // The live channel sends the events about AI features to nobody yet: nothing decides who may read them. So the page
  // also asks when the person comes back to the window or goes to another page, where a recent "ready" is good enough.
  useEffect(() => {
    if (!watched) return;
    const revisit = () => setCheck(({ turn }) => ({ turn: turn + 1, refresh: false }));
    // A refresh clears even in-flight availability checks. Feature changes can leave the session object identical.
    const unsubscribe = subscribeSession(refresh);
    window.addEventListener("focus", refresh);
    window.addEventListener("hashchange", revisit);
    return () => {
      unsubscribe();
      window.removeEventListener("focus", refresh);
      window.removeEventListener("hashchange", revisit);
    };
  }, [watched, refresh]);

  useEffect(() => {
    let live = true;
    for (const item of candidates) {
      if (!item.offered) continue;
      void item.offered({ refresh: check.refresh }).then(
        (yes) => {
          if (!live) return;
          setOffered((previous) => {
            const current = previous?.candidates === candidates ? previous.ids : undefined;
            if (Boolean(current?.has(item.id)) === yes) return previous;
            const ids = new Set(current);
            if (yes) ids.add(item.id);
            else ids.delete(item.id);
            return { candidates, ids };
          });
        },
        () => {
          /* A check that failed says nothing: an open panel stays, and what was never confirmed stays hidden. */
        },
      );
    }
    return () => {
      live = false;
    };
  }, [candidates, check]);

  return useMemo(
    () =>
      candidates.filter((item) => !item.offered || (offered?.candidates === candidates && offered.ids.has(item.id))),
    [candidates, offered],
  );
}

/** The same prerequisites apply to launcher tiles, settings, personal start pages and side panels. */
export function useOfferedApps(candidates: readonly AppManifest[]) {
  const who = useSession();
  const enabled = useMemo(
    () =>
      candidates.filter(
        (app) =>
          app.state !== "planned" &&
          !turnedOff(app, who?.servicesOff) &&
          (!app.offered || who?.principal?.workspace) &&
          (!app.requiresModel || who?.modelsConfigured) &&
          (!app.requiresSuite || isSuiteEnabled(who, app.requiresSuite)),
      ),
    [candidates, who],
  );
  return useOffered(enabled);
}

/** A contextual link follows the same checks as its app's navigation entry. */
export function useOfferedApp(id: string | undefined) {
  const candidates = useMemo(() => {
    const app = id && appById(id);
    return app ? [app] : [];
  }, [id]);
  return useOfferedApps(candidates)[0];
}

/** For actions with their own model assignment, independent of the workspace conversation panel. */
export function useModelFeature(id: string) {
  const who = useSession();
  const candidates = useMemo(() => (who?.principal?.workspace ? [{ id, ...modelFeature(id) }] : []), [who, id]);
  return useOffered(candidates).length > 0;
}
