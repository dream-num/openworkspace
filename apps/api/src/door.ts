import type { IncomingMessage, ServerResponse } from "node:http";
import type { Duplex } from "node:stream";
import { workspaceAddresses } from "@open-workspace/server-core/address";
import type { Config } from "@open-workspace/server-core/config";
import type { FastifyInstance } from "fastify";

/**
 * Asks before every listener, the Univer Server SDK's among them, which takes its requests and upgrades before Fastify
 * sees them: a request that `refusal` gives a reason for reaches nothing here and is answered with 421.
 */
export function atTheDoor(app: FastifyInstance, refusal: (request: IncomingMessage) => string | undefined): void {
  const server = app.server;
  const emit = server.emit;
  server.emit = function (this: typeof server, event: string | symbol, ...input: unknown[]) {
    if (event === "request" || event === "upgrade") {
      const why = refusal(input[0] as IncomingMessage);
      if (why && event === "request") {
        (input[1] as ServerResponse)
          .writeHead(421, { "content-type": "application/json", "cache-control": "no-store" })
          .end(JSON.stringify({ code: "unavailable", message: why }));
        return true;
      }
      if (why) {
        (input[1] as Duplex).end("HTTP/1.1 421 Misdirected Request\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        return true;
      }
    }
    return (emit as (this: typeof server, event: string | symbol, ...rest: unknown[]) => boolean).call(
      this,
      event,
      ...input,
    );
  } as typeof server.emit;
}

/**
 * A workspace without accounts that only this computer reaches takes a request for its person's when it is addressed to
 * the workspace: by `WORKSPACE_URL`, by one of the other addresses, or by this computer's own names. With accounts a
 * session says who asks, and without a configured address there is nothing to compare with.
 */
export function keepToAddress(
  app: FastifyInstance,
  config: Pick<Config, "auth" | "url" | "host" | "port" | "address">,
) {
  const here = ["127.0.0.1", "localhost", "[::1]"];
  if (config.auth !== "local" || !config.url || ![...here, "::1"].includes(config.host)) return;
  const own = new Set(workspaceAddresses(config).map((address) => new URL(address).host));
  atTheDoor(app, ({ headers }) => {
    const host = headers.host?.toLowerCase() ?? "";
    // Whatever the port: the one a tunnel or a page server of this computer has is not the workspace's.
    return own.has(host) || here.includes(host.replace(/:\d+$/, ""))
      ? undefined
      : "This workspace answers under its own address only.";
  });
}
