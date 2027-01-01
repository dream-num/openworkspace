import { randomUUID } from "node:crypto";
import { readFile, rename, rm, writeFile } from "node:fs/promises";
import { get } from "node:https";
import { BlockList } from "node:net";
import { networkInterfaces } from "node:os";
import { join } from "node:path";
import type { DesktopTeamAccess } from "@open-workspace/core/api";
import { WorkspaceError } from "@open-workspace/core/errors";
import type { Config } from "@open-workspace/server-core/config";
import { initializeLanHttps, isPrivateIpv4, readLanInfo } from "@open-workspace/server-core/tls/lan";
import { prepareLanListener } from "./lan-https.ts";

export type TeamSelection = { enabled: boolean; ip?: string; port?: number };
export interface DesktopTeam {
  status(): DesktopTeamAccess;
  configure(selection: TeamSelection): Promise<DesktopTeamAccess>;
}
interface Network {
  name: string;
  ip: string;
  subnet: string;
  mac: string;
}

export function privateNetworks(interfaces = networkInterfaces()): Network[] {
  const networks: Network[] = [];
  for (const [name, entries] of Object.entries(interfaces)) {
    for (const entry of entries ?? []) {
      const ip = entry.address;
      if (entry.internal || !entry.cidr || !isPrivateIpv4(ip)) continue;
      const prefix = Number(entry.cidr.split("/")[1]);
      const minimum = ip.startsWith("10.") ? 8 : ip.startsWith("172.") ? 12 : 16;
      if (!Number.isInteger(prefix) || prefix < minimum || prefix > 30) continue;
      const mask = entry.netmask.split(".").map(Number);
      const base = ip.split(".").map((value, index) => Number(value) & mask[index]);
      networks.push({ ip, name, mac: entry.mac, subnet: base.join(".") + "/" + prefix });
    }
  }
  return networks.filter((a) => networks.every((b) => a === b || a.ip !== b.ip));
}

async function reachable(data: string, origin: string) {
  const ca = await readFile(join(data, "lan-https", "root.pem"));
  await new Promise<void>((resolve, reject) => {
    const request = get(origin + "/readyz", { ca, agent: false, signal: AbortSignal.timeout(5000) }, (response) => {
      response.resume();
      if (response.statusCode === 200) resolve();
      else reject(new Error("The private workspace is not ready."));
    });
    request.on("error", reject);
  });
}

async function open(config: Config, network: Network, port: number, restore: boolean) {
  const { data } = config;
  const info = await readLanInfo(data);
  if (info?.ip === network.ip) return listen(config, network, port);
  if (restore) throw new Error("The saved device trust no longer matches.");
  // A new address needs a new, IP-constrained issuer. Preserve the previous trust on failed binds.
  const directory = join(data, "lan-https");
  const previous = info && join(data, ".previous-lan-" + randomUUID());
  if (previous) await rename(directory, previous);
  try {
    await initializeLanHttps(data, network.ip);
    const live = await listen(config, network, port);
    if (previous)
      await rm(previous, { recursive: true, force: true }).catch(() =>
        console.warn("Check the previous LAN issuer directory."),
      );
    return live;
  } catch (error) {
    if (previous) {
      await rm(directory, { recursive: true, force: true });
      await rename(previous, directory);
    }
    throw error;
  }
}

async function listen(config: Config, network: Network, port: number) {
  const peers = new BlockList();
  const [base, prefix] = network.subnet.split("/");
  peers.addSubnet(base, Number(prefix), "ipv4");
  const listener = await prepareLanListener(config, {
    ip: network.ip,
    port,
    accepts: (peer) => peers.check(peer, "ipv4"),
  });
  const gateway = await listener.listen();
  try {
    await reachable(config.data, listener.origin);
    return { origin: listener.origin, close: () => gateway.close(0) };
  } catch (error) {
    await gateway.close(0);
    throw error;
  }
}

type Selection = Network & { port: number };
function matches(one: Network, other: Network) {
  return one.ip === other.ip && one.subnet === other.subnet && one.mac === other.mac && one.name === other.name;
}
function validPort(port?: number): port is number {
  return typeof port === "number" && Number.isInteger(port) && port >= 1024 && port <= 65535;
}

/** This adapter is supplied exclusively by the signed desktop launcher. No server setting can turn it on. */
export function desktopTeam(config: Config, cancelEnrollment: () => void, host = { networks: privateNetworks, open }) {
  if (
    !config.address ||
    config.auth !== "accounts" ||
    config.host !== "127.0.0.1" ||
    config.url !== `http://127.0.0.1:${config.port}`
  )
    throw new Error("Only a local accounts workspace can offer team access.");
  const address = config.address;
  address.desktop = true;
  const file = join(config.data, "team-access.json");
  let saved: Selection | undefined;
  let live: Awaited<ReturnType<typeof open>> | undefined;
  let changing = false;
  let closed = false;
  let watch: ReturnType<typeof setInterval> | undefined;

  function status(): DesktopTeamAccess {
    return {
      networks: host.networks().map(({ ip, name }) => ({ ip, name })),
      ip: saved?.ip,
      port: saved?.port ?? 3443,
      origin: live?.origin,
      paused: !!saved && !live,
    };
  }
  async function stop() {
    clearInterval(watch);
    const previous = live;
    live = undefined;
    delete address.lan;
    cancelEnrollment();
    await previous?.close();
  }
  async function start(network: Network, port: number, restore: boolean) {
    const next = await host.open(config, network, port, restore);
    try {
      if (closed || !host.networks().some((one) => matches(one, network))) throw new Error("Network changed.");
      if (!restore) {
        const chosen = { ...network, port };
        await writeFile(file + ".new", JSON.stringify(chosen), { mode: 0o600 });
        await rename(file + ".new", file);
        saved = chosen;
      }
      if (closed) throw new Error("Server closed.");
      live = next;
      address.lan = next.origin;
      watch = setInterval(() => {
        if (!host.networks().some((one) => matches(one, network))) void stop();
      }, 10_000);
      watch.unref();
    } catch (error) {
      await next.close();
      throw error;
    }
  }
  return {
    status,
    async restore() {
      if (closed || changing || live) return;
      changing = true;
      try {
        const known: Selection = JSON.parse(await readFile(file, "utf8"));
        if (!validPort(known.port) || !isPrivateIpv4(known.ip)) return;
        saved = known;
        const match = host.networks().find((one) => matches(one, known));
        if (match) await start(match, known.port, true);
      } catch {
        // A missing network or unavailable port must not block opening the workspace on its own computer.
      } finally {
        changing = false;
      }
    },
    async configure(selection: TeamSelection) {
      if (changing || closed) throw new WorkspaceError("conflict", "The workspace address is changing.");
      changing = true;
      try {
        if (!selection.enabled) {
          await rm(file, { force: true });
          saved = undefined;
          await stop();
        } else {
          const network = host.networks().find(({ ip }) => ip === selection.ip);
          if (!network || !validPort(selection.port))
            throw new WorkspaceError("invalid_input", "Choose a local network and a port.");
          if (live) throw new WorkspaceError("conflict", "Team access is already on.");
          await start(network, selection.port, false);
        }
        return status();
      } catch (error) {
        if (error instanceof WorkspaceError) throw error;
        throw new WorkspaceError("conflict", "The private listener could not be changed. Check the network and port.");
      } finally {
        changing = false;
      }
    },
    async close() {
      closed = true;
      await stop();
    },
  };
}
