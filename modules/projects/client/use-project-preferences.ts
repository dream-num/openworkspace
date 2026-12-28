import { sessionScope, useSession } from "@open-workspace/client-core/account";
import { callCapability } from "@open-workspace/client-core/capabilities";
import { useLiveEvents } from "@open-workspace/client-core/live";
import { errorText } from "@open-workspace/client-core/shell";
import { scheduleLoad } from "@open-workspace/client-core/ui/lifecycle";
import { PROJECT_CAPABILITIES, PROJECT_EVENTS } from "@open-workspace/core/projects";
import type { ProjectPreferences } from "@open-workspace/core/projects";
import { createContext, useContext, useCallback, useEffect, useRef, useState } from "react";

type Snapshot = { version: number; value: ProjectPreferences };

export function useProjectPreferences(scope: string) {
  const key = JSON.stringify([sessionScope(useSession()), scope]);
  const [state, setState] = useState<Snapshot & { key: string }>();
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const generation = useRef(0);
  const current = state?.key === key ? state : undefined;
  const refresh = useCallback(async () => {
    const request = ++generation.current;
    try {
      const result = await callCapability<Snapshot>(PROJECT_CAPABILITIES.preferences, { scope });
      if (request === generation.current) {
        setState((old) => (old?.key === key && old.version >= result.version ? old : { ...result, key }));
        setError("");
      }
    } catch (reason) {
      if (request === generation.current) setError(errorText(reason));
    }
  }, [key, scope]);
  useEffect(
    () =>
      scheduleLoad(() => {
        void refresh();
        window.addEventListener("focus", refresh);
        return () => {
          generation.current++;
          window.removeEventListener("focus", refresh);
        };
      }),
    [refresh],
  );
  useLiveEvents([PROJECT_EVENTS.preferencesSaved], refresh, refresh);
  async function save(value: ProjectPreferences) {
    if (busy || !current) return false;
    setBusy(true);
    setError("");
    try {
      const result = await callCapability<Snapshot>(PROJECT_CAPABILITIES.savePreferences, {
        scope,
        version: current.version,
        value,
      });
      setState((old) => (old?.key === key && old.version < result.version ? { ...result, key } : old));
      return true;
    } catch (reason) {
      await refresh();
      setError(errorText(reason));
      return false;
    } finally {
      setBusy(false);
    }
  }
  return { value: current?.value, version: current?.version, busy, save, error };
}

// Navigation, personal views and intake edit the same versioned snapshot.
export const CurrentProjectPreferences = createContext<ReturnType<typeof useProjectPreferences> | null>(null);

export function useCurrentProjectPreferences() {
  const preferences = useContext(CurrentProjectPreferences);
  if (!preferences) throw new Error("Project preferences require a dashboard.");
  return preferences;
}
