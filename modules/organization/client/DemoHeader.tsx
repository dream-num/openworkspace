import { useSession } from "@open-workspace/client-core/account";
import { callCapability } from "@open-workspace/client-core/capabilities";
import { OWN_ACCOUNTS } from "@open-workspace/core/accounts";
import { administers } from "@open-workspace/core/organization";
import type { AppliedStarterPack, DemoShareStatus } from "@open-workspace/core/starter-packs";
import { lazy, Suspense, useEffect, useState } from "react";
import { localDemoHost } from "./demo-host";

const SampleMenu = lazy(() => import("./SampleMenu"));
const DemoShare = lazy(() => import("./DemoShare"));
type Pack = { applied?: AppliedStarterPack; sharing?: DemoShareStatus };

export default function DemoHeader() {
  const session = useSession();
  const principal = session?.principal;
  const workspace = principal?.workspace;
  const admin = principal?.scopes.includes("admin") || administers(workspace?.role);
  const [hash, setHash] = useState(location.hash);
  useEffect(() => {
    const change = () => setHash(location.hash);
    window.addEventListener("hashchange", change);
    return () => window.removeEventListener("hashchange", change);
  }, []);
  const home = /^#?\/?$|^#\/workbench(?:[/?]|$)/.test(hash);
  if (!admin || !workspace || !session?.methods.some((method) => method.id === OWN_ACCOUNTS)) return null;
  if (!home && !hash.startsWith("#/chat/c/")) return null;
  return (
    <InstalledDemo key={JSON.stringify([workspace.id, principal?.user.id])} room={home ? "" : hash.split(/[/?]/)[3]} />
  );
}

function InstalledDemo({ room }: { room: string }) {
  const [packs, setPacks] = useState<Pack[]>([]);
  useEffect(() => {
    let latest = 0;
    const refresh = () => {
      const request = ++latest;
      void callCapability<{ packs: Pack[] }>("organization.starterpack.list", {})
        .then((result) => {
          if (request === latest) setPacks(result.packs.filter((pack) => pack.sharing && pack.applied));
        })
        .catch(() => {
          if (request === latest) setPacks([]);
        });
    };
    refresh();
    window.addEventListener("focus", refresh);
    return () => {
      latest++;
      window.removeEventListener("focus", refresh);
    };
  }, []);
  const pack = packs.find((item) => {
    const space = item.applied?.resources.team?.spaceId;
    return room ? space && encodeURIComponent(space) === room : item.sharing?.prompt !== "hidden";
  });
  const team = pack?.applied?.resources.team;
  if (!team || !pack?.applied || !pack.sharing) return null;
  const explore = room && (team.inbox || team.caseSpaceIds?.length);
  const share = pack.sharing.prompt !== "hidden" && (!room || !localDemoHost(location.hostname));
  return (
    <Suspense fallback={null}>
      {explore ? <SampleMenu team={team} /> : null}
      {share && <DemoShare key={team.spaceId} applied={pack.applied} sharing={pack.sharing} />}
    </Suspense>
  );
}
