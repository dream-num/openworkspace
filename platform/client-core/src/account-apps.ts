import { useMemo } from "react";
import { hasWorkspaceAccounts, useSession } from "./account";
import { apps } from "./apps";
import type { AccountPage, AppManifest } from "./apps";
import { useOfferedApps } from "./offered-apps";

const accountOrder = ["connect", "settings", "notifications", "security"];
const sections = ["account", "agents", "connections", "more"] as const;
type Section = (typeof sections)[number];

interface Entry {
  app: AppManifest;
  page?: AccountPage;
  order: number;
}

/** Apply service and membership gates before expanding a module into its visible settings pages. */
export function useAccountGroups() {
  const who = useSession();
  const current = who?.principal?.workspace;
  const candidates = useMemo(() => {
    if (!current) return [];
    return apps().filter((app) => app.account?.(current));
  }, [current]);
  const offered = useOfferedApps(candidates);

  const groups: Record<Section, Entry[]> = { account: [], agents: [], connections: [], more: [] };
  for (const app of offered) {
    if (app.accountPages) {
      for (const page of app.accountPages) {
        if (page.requiresAccounts && (!hasWorkspaceAccounts(who) || current?.role === "guest")) continue;
        if (page.requiresModel && !who?.modelsConfigured) continue;
        groups[page.group].push({ app, page, order: page.order });
      }
    } else {
      const order = accountOrder.indexOf(app.id);
      if (order >= 0) groups.account.push({ app, order });
      else if (app.id === "connections") groups.connections.push({ app, order: 20 });
      else groups.more.push({ app, order: 0 });
    }
  }
  return sections
    .filter((id) => id === "account" || groups[id].length)
    .map((id) => ({
      id,
      entries: groups[id].sort((a, b) => a.order - b.order),
    }));
}
