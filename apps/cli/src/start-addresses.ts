import { networkInterfaces } from "node:os";
import { isPrivateIpv4, readLanAddress } from "@open-workspace/server-core/tls/lan";

const virtualAdapter =
  /^(lo|utun|tun|tap|docker|br-|veth|virbr|vmnet|vboxnet|tailscale|wg|bridge|awdl|llw|anpi|gif|stf|ap|vethernet|wsl|hyper-v)/i;

/** Prefer a physical LAN or Wi-Fi adapter to a tunnel or container bridge. */
export function detectPrivateIpv4(interfaces = networkInterfaces()) {
  let fallback: string | undefined;
  for (const [name, entries] of Object.entries(interfaces)) {
    for (const entry of entries ?? []) {
      if (entry.internal || !isPrivateIpv4(entry.address)) continue;
      if (!virtualAdapter.test(name)) return entry.address;
      fallback ??= entry.address;
    }
  }
  return fallback;
}

export async function lanSuggestion(data: string) {
  const enrolled = await readLanAddress(data).catch(() => undefined);
  return { ip: enrolled ?? detectPrivateIpv4(), enrolled: !!enrolled };
}

interface StartAddresses {
  launcher: "pnpm" | "ows";
  url: string;
  host: string;
  auth: string;
  collaboration?: boolean;
  https?: boolean;
  suggestion?: { ip?: string; enrolled: boolean };
}

/** Only the workspace origin accepts signed-in edits. A detected interface alone is never a share link. */
export function startAddresses({
  launcher,
  url,
  host,
  auth,
  https,
  suggestion,
  collaboration = true,
}: StartAddresses): string[] {
  const page = URL.parse(url);
  if (!page || !["http:", "https:"].includes(page.protocol)) return [];
  const { hostname, origin } = page;
  const local = hostname === "localhost" || hostname === "[::1]" || /^127\.\d+\.\d+\.\d+$/.test(hostname);
  if (!local) {
    const listening = https || host === hostname || host === "0.0.0.0" || host === "::";
    if (listening && isPrivateIpv4(hostname) && auth === "accounts" && collaboration) {
      return [`  Network:    ${origin}  (LAN collaboration)`];
    }
    return [`  URL:        ${origin}`];
  }
  const lines = [`  Local:      ${origin}`];
  if (auth !== "accounts" || !collaboration || !suggestion) return lines;
  const { ip, enrolled } = suggestion;
  if (!ip) return [...lines, "  Network:    No private IPv4 address detected"];
  if (launcher === "ows" && host !== "127.0.0.1") return lines;
  if (launcher === "ows" && !enrolled) {
    return [
      ...lines,
      "  Network:    To enable LAN collaboration, run",
      `              ows https init --ip ${ip}`,
      "              ows start --lan-https",
    ];
  }
  const command = launcher === "ows" ? "ows start --lan-https" : "pnpm start --https";
  return [...lines, `  Network:    Use ${command} for LAN collaboration (${ip})`];
}
