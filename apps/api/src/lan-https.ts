import { watch } from "node:fs";
import type { FSWatcher } from "node:fs";
import { Server as HttpsServer } from "node:https";
import { workspacePage } from "@open-workspace/server-core/address";
import { startGateway } from "@open-workspace/server-core/cluster/gateway";
import type { Config } from "@open-workspace/server-core/config";
import { readLanAddress } from "@open-workspace/server-core/tls/lan";
import { localCertificates } from "./lan-certificate.ts";

export async function prepareLanListener(
  config: Config,
  desktop?: { ip: string; port: number; accepts: (peer: string) => boolean },
) {
  if (config.node || config.worker === "only" || !config.roles.includes("api") || !config.roles.includes("collab")) {
    throw new Error("Start the API and collaboration together on a single machine for LAN HTTPS.");
  }
  if (config.auth !== "accounts" || config.host !== "127.0.0.1") {
    throw new Error("LAN HTTPS requires WORKSPACE_AUTH=accounts and a loopback backend at HOST=127.0.0.1.");
  }
  if (!Number.isInteger(config.port) || config.port < 1 || config.port > 65535)
    throw new Error("LAN HTTPS needs a fixed TCP port between 1 and 65535.");
  const ip = await readLanAddress(config.data);
  if (desktop && (ip !== desktop.ip || config.url !== `http://127.0.0.1:${config.port}`)) {
    throw new Error("The private listener does not belong to this desktop workspace.");
  }
  const port = desktop?.port ?? config.port;
  const origin = new URL(`https://${ip}:${port}`).origin;
  if (
    !desktop &&
    (config.address?.source === "manual" || config.address?.source === "deployment") &&
    !workspacePage(config)?.startsWith("https://")
  ) {
    throw new Error("A primary address configured alongside LAN HTTPS must also use HTTPS.");
  }
  const certificates = await localCertificates(config.data, ip);
  const first = await certificates.current();
  if ("warning" in first) console.warn(first.warning);
  const backend = { node: "local", name: "local", address: `127.0.0.1:${config.port}` };
  return {
    origin,
    // Bind the public listener only after this process owns the loopback backend.
    async listen() {
      const gateway = await startGateway({
        routes: async () => ({ api: [backend], collab: [backend] }),
        tls: { bundle: first.bytes },
        ...(desktop && { onlyHost: new URL(origin).host }),
      });
      try {
        if (desktop) {
          gateway.server.prependListener("connection", (socket) => {
            if (!socket.remoteAddress || !desktop.accepts(socket.remoteAddress)) socket.destroy();
          });
        }
        await gateway.listen(port, ip);
      } catch (error) {
        await gateway.close(0);
        throw error;
      }
      const server = gateway.server;
      if (!(server instanceof HttpsServer)) {
        await gateway.close(0);
        throw new Error("The LAN listener requires TLS.");
      }
      let fingerprint = first.cert.fingerprint256,
        closed = false,
        changed = false;
      let pending: Promise<void> | undefined;
      const check = () => {
        changed = true;
        pending ??= (async () => {
          while (changed && !closed) {
            changed = false;
            try {
              const next = await certificates.current();
              if ("warning" in next) console.warn(next.warning);
              if (!closed && next.cert.fingerprint256 !== fingerprint) {
                server.setSecureContext({ cert: next.bytes, key: next.bytes });
                fingerprint = next.cert.fingerprint256;
              }
            } catch {
              console.warn(
                "LAN HTTPS could not reload its enrolled certificate. Check the issuer, bundle and system clock.",
              );
            }
          }
        })().finally(() => {
          pending = undefined;
        });
      };
      const timer = setInterval(check, 12 * 60 * 60_000);
      timer.unref();
      // Watching the directory sees the atomic replacement of server.pem, including a manual renewal.
      let watcher: FSWatcher | undefined;
      try {
        watcher = watch(certificates.dir, { persistent: false }, (_event, name) => {
          if (!name || name === "server.pem" || name === "issuer-key.pem") check();
        }).on("error", () => console.warn("LAN HTTPS will check for renewed certificates on its regular schedule."));
      } catch {
        console.warn("LAN HTTPS will check for renewed certificates on its regular schedule.");
      }
      check();
      return {
        ...gateway,
        async close(graceMs?: number) {
          closed = true;
          clearInterval(timer);
          watcher?.close();
          await pending;
          return gateway.close(graceMs);
        },
      };
    },
  };
}
