import { randomUUID } from "node:crypto";
import { readFileSync } from "node:fs";
import { mkdir, rename, rm, writeFile } from "node:fs/promises";
import { networkInterfaces } from "node:os";
import { join } from "node:path";
import type { WorkspaceAddressSettings as AddressSettings, WorkspaceAddressStatus } from "@open-workspace/core/api";
import { WorkspaceError } from "@open-workspace/core/errors";
import type { Config } from "./config.ts";
import { isAllowedOrigin, parseTrustedProxies, requestTransport } from "./transport.ts";
import type { TransportRequest } from "./transport.ts";

export interface WorkspaceAddress {
  source: WorkspaceAddressStatus["source"];
  listener?: string;
  lan?: string;
  /** On a desktop the certificate persists when the listener is switched off. */
  desktop?: boolean;
  aliases: string[];
  proxiesManaged: boolean;
  aliasesManaged: boolean;
}

type Base = Pick<Config, "url" | "port"> & Partial<Pick<Config, "host" | "address">>;
type Site = Pick<Config, "url" | "port" | "address" | "auth" | "trustedProxies">;
const fileName = "workspace-address.json";
const invalid = (message: string): never => {
  throw new WorkspaceError("invalid_input", message);
};

/** Origins have no path, credentials or query. Require an exact scheme, host and optional port. */
export function normalizeOrigin(value: string): string {
  const text = value.trim();
  const url = URL.parse(text);
  if (
    !url ||
    !/^https?:\/\/[^\s/?#@\\]+\/?$/i.test(text) ||
    url.username ||
    url.password ||
    url.port === "0" ||
    ["0.0.0.0", "[::]"].includes(url.hostname) ||
    /[*,]/.test(url.hostname)
  ) {
    return invalid("Enter an HTTP or HTTPS origin with a hostname and optional port.");
  }
  return url.origin;
}

function addresses(values: string[]) {
  return [...new Set(values.map(normalizeOrigin))];
}

function checked(settings: AddressSettings): AddressSettings {
  if (
    !Number.isSafeInteger(settings.version) ||
    settings.version < 0 ||
    !["auto", "manual"].includes(settings.mode) ||
    !Array.isArray(settings.aliases) ||
    !Array.isArray(settings.trustedProxies)
  )
    return invalid("Invalid workspace address settings.");
  const origin = settings.origin ? normalizeOrigin(settings.origin) : undefined;
  if (settings.mode === "manual" && !origin) return invalid("Enter the address people use to open the workspace.");
  const trustedProxies = [...new Set(settings.trustedProxies.map((value) => value.trim()).filter(Boolean))];
  try {
    parseTrustedProxies(trustedProxies);
  } catch {
    return invalid("Enter trusted proxy IP addresses or CIDR ranges.");
  }
  return {
    version: settings.version,
    mode: settings.mode,
    origin,
    aliases: addresses(settings.aliases),
    trustedProxies,
  };
}

function savedSettings(data: string): AddressSettings {
  try {
    return checked(JSON.parse(readFileSync(join(data, fileName), "utf8")));
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code !== "ENOENT") throw error;
    return { version: 0, mode: "auto", aliases: [], trustedProxies: [] };
  }
}

function networkAddress() {
  for (const entries of Object.values(networkInterfaces())) {
    const address = entries?.find((entry) => entry.family === "IPv4" && !entry.internal);
    if (address) return address.address;
  }
}

export function listenerOrigin(host: string, port: number, network = networkAddress): string {
  const selected = host === "0.0.0.0" || host === "::" ? network() : host;
  const name =
    !selected || ["::1", "[::1]", "127.0.0.1"].includes(selected)
      ? "localhost"
      : selected.includes(":") && !selected.startsWith("[")
        ? "[" + selected + "]"
        : selected;
  return new URL("http://" + name + ":" + port).origin;
}

/** The host and every worker resolve the same deployment before any module starts. */
export function resolveAddress(input: {
  data: string;
  url?: string;
  auth: string;
  host: string;
  port: number;
  aliases?: string[];
  trustedProxies?: string[];
}) {
  const saved = savedSettings(input.data);
  const explicit = input.url?.trim();
  const source: WorkspaceAddress["source"] = explicit
    ? "deployment"
    : saved.mode === "manual"
      ? "manual"
      : saved.origin
        ? "confirmed"
        : "listener";
  const listener = source === "listener" ? listenerOrigin(input.host, input.port) : undefined;
  const url = explicit ? normalizeOrigin(explicit) : (saved.origin ?? (input.auth === "local" ? undefined : listener));
  const address: WorkspaceAddress = {
    source,
    listener,
    aliases: addresses(input.aliases ?? saved.aliases),
    aliasesManaged: input.aliases !== undefined,
    proxiesManaged: input.trustedProxies !== undefined,
  };
  const trustedProxies = input.trustedProxies ?? saved.trustedProxies;
  parseTrustedProxies(trustedProxies);
  return { url, address, trustedProxies };
}

/** Stable base for emails, callbacks and background jobs. No incoming request participates. */
export function workspaceOrigin(config: Base): string {
  return config.url
    ? new URL(config.url).origin
    : (config.address?.listener ?? listenerOrigin(config.host ?? "localhost", config.port));
}

/** Local development can have a separate page server. In that case its browser supplies its own origin. */
export function workspacePage(config: Pick<Config, "url">) {
  return config.url ? new URL(config.url).origin : undefined;
}

/** A desktop computer keeps its own loopback sign-in even when links can leave the computer. */
export function workspaceSharePage(config: Pick<Config, "url" | "address">) {
  const page = workspacePage(config);
  return config.address?.desktop ? (config.address.lan ?? page) : page;
}

export function workspaceLink(config: Base, path: string) {
  const base = workspaceOrigin(config);
  const link = new URL(path, base);
  if (link.origin !== base || link.username || link.password) return invalid("Expected a workspace-relative link.");
  return link.href;
}

/** All named workspace hosts, including an enrolled LAN listener on a deployment with a public domain. */
export function workspaceAddresses(config: Base) {
  const names = [workspaceOrigin(config), ...(config.address?.aliases ?? [])];
  if (config.address?.lan) names.push(config.address.lan);
  return [...new Set(names)];
}

/** Only an explicitly trusted last hop can supply forwarded host and protocol. Never used to issue links. */
export function requestAddress(request: TransportRequest, trusted: ReturnType<typeof parseTrustedProxies>) {
  const forwarded = trusted(request.socket?.remoteAddress) ? request.headers["x-forwarded-host"] : undefined;
  const raw = Array.isArray(forwarded) ? forwarded.at(-1) : forwarded;
  const host = raw?.split(",").at(-1)?.trim() ?? request.headers.host;
  if (!host || /[\s,/@?#\\]/.test(host)) return;
  try {
    return normalizeOrigin((requestTransport(request, trusted).encrypted ? "https://" : "http://") + host);
  } catch {
    return;
  }
}

/** Aliases authorize same-site requests only. An unconfirmed request cannot change the deployment's origin. */
export function workspaceAccess(config: Site, fixed?: string) {
  const trusted = parseTrustedProxies(config.trustedProxies ?? []);
  const page = fixed ?? workspacePage(config);
  const aliases = new Set(fixed ? [] : config.address?.aliases);
  if (!fixed && config.address?.source === "listener" && page) {
    const local = new URL(page);
    for (const hostname of ["localhost", "127.0.0.1", "[::1]"]) {
      local.hostname = hostname;
      aliases.add(local.origin);
    }
  }
  function origin(request: TransportRequest) {
    // The built-in LAN gateway preserves Host and terminates TLS on the enrolled address.
    // A desktop host can open and close its private listener without replacing existing sessions.
    const lan = !fixed && config.address?.lan ? new URL(config.address.lan) : undefined;
    if (lan && request.headers.host === lan.host) return lan.origin;
    const candidate = requestAddress(request, trusted);
    if (candidate && aliases.has(candidate)) return candidate;
    if (
      !fixed &&
      config.auth === "accounts" &&
      config.address?.source === "listener" &&
      trusted(request.socket?.remoteAddress) &&
      candidate?.startsWith("https://")
    )
      return candidate;
    return page ?? candidate;
  }
  function accepts(request: TransportRequest, requireOrigin = false) {
    return isAllowedOrigin(request, origin(request), trusted, { strictConfigured: true, requireOrigin });
  }
  return { origin, accepts };
}

/** A deployment address changes at restart, together with cookies, issuers, workers and the WebSocket boundary. */
export function addressAdministration(config: Config) {
  const path = join(config.data, fileName);
  let writing = false;
  const active = workspaceOrigin(config);
  const status = (): WorkspaceAddressStatus => {
    const saved = savedSettings(config.data);
    const aliases = config.address?.aliasesManaged ? config.address.aliases : saved.aliases;
    const trustedProxies = config.address?.proxiesManaged ? (config.trustedProxies ?? []) : saved.trustedProxies;
    const source = config.address?.source ?? "listener";
    const locked = source === "deployment" || Boolean(config.node);
    const next = saved.mode === "manual" ? "manual" : saved.origin ? "confirmed" : "listener";
    const primaryChanged =
      !locked &&
      (source !== "managed" || next === "manual") &&
      (source !== next || Boolean(saved.origin && saved.origin !== active));
    return {
      ...saved,
      aliases,
      trustedProxies,
      active,
      source,
      locked,
      aliasesManaged: Boolean(config.node || config.address?.aliasesManaged),
      proxiesManaged: Boolean(config.node || config.address?.proxiesManaged),
      restartNeeded:
        primaryChanged ||
        JSON.stringify(aliases) !== JSON.stringify(config.address?.aliases ?? []) ||
        JSON.stringify(trustedProxies) !== JSON.stringify(config.trustedProxies ?? []),
    };
  };
  async function save(input: AddressSettings) {
    if (config.node) throw new WorkspaceError("forbidden", "Set a shared deployment address on every cluster node.");
    if (writing) throw new WorkspaceError("conflict", "Another administrator is saving the workspace address.");
    writing = true;
    const temporary = path + "." + randomUUID();
    try {
      const saved = savedSettings(config.data);
      if (saved.version !== input.version)
        throw new WorkspaceError("conflict", "The address changed. Reload the settings.");
      const managed = config.address?.source === "deployment";
      const next = checked({
        ...input,
        version: saved.version + 1,
        ...(managed && { mode: saved.mode, origin: saved.origin }),
        ...(config.address?.aliasesManaged && { aliases: saved.aliases }),
        ...(config.address?.proxiesManaged && { trustedProxies: saved.trustedProxies }),
      });
      if (config.address?.lan && next.mode === "manual" && !next.origin?.startsWith("https://")) {
        return invalid("A primary address configured alongside LAN HTTPS must also use HTTPS.");
      }
      await mkdir(config.data, { recursive: true });
      await writeFile(temporary, JSON.stringify(next) + "\n", { mode: 0o600, flag: "wx" });
      await rename(temporary, path);
      return status();
    } finally {
      writing = false;
      await rm(temporary, { force: true });
    }
  }
  return { status, save };
}
