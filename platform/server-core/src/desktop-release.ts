import { createReadStream } from "node:fs";
import { readFile, stat } from "node:fs/promises";
import { join } from "node:path";
import {
  DESKTOP_DOWNLOADS,
  DESKTOP_MANIFEST,
  DESKTOP_SIGNATURE,
  desktopInstallerName,
  desktopManifest,
  desktopRoutes,
} from "@open-workspace/core/desktop";
import type { DesktopManifest, DesktopRelease } from "@open-workspace/core/desktop";
import type { FastifyInstance } from "fastify";
import { servePreview } from "./desktop-preview.ts";

/*
 * The desktop client a workspace gives out (DT9; decision 0139, item 9). A release of the server comes with the signed
 * description of the client that belongs to it, and a deployment without the internet puts the packages beside it. A
 * package that is not here is had where the project publishes it: the server itself fetches nothing. Whether a package
 * is what it says is the client's to check, by the signature.
 */

/** How long what was read stands, so that a release put in place shows without a restart. */
const FRESH_MS = 60_000;

/** `origin`: the workspace's own address, which the Windows installer is named after. */
export function desktopRelease(folder: string | undefined, origin: string) {
  let read:
    | { at: number; found: Promise<{ release: DesktopRelease; described: DesktopManifest } | undefined> }
    | undefined;
  async function look(from: string) {
    const manifest = await readFile(join(from, DESKTOP_MANIFEST), "utf8").catch(() => undefined);
    const described = manifest === undefined ? undefined : desktopManifest(manifest);
    if (manifest === undefined || !described) return undefined;
    const signature = (await readFile(join(from, DESKTOP_SIGNATURE), "utf8").catch(() => "")).trim();
    return { release: { manifest, ...(signature ? { signature } : {}) }, described };
  }
  const found = (now: number) => {
    if (!folder) return Promise.resolve(undefined);
    if (!read || now - read.at > FRESH_MS) read = { at: now, found: look(folder) };
    return read.found;
  };

  return {
    serve(app: FastifyInstance) {
      servePreview(app, folder);
      app.get<{ Querystring: { optional?: string } }>(
        desktopRoutes.release,
        {
          schema: {
            summary: "The desktop client this workspace gives out",
            tags: ["server"],
            description:
              "The signed desktop release. When absent, optional=1 returns 204 and other requests return 404.",
          },
        },
        async (request, reply) => {
          const here = await found(Date.now());
          reply.header("Cache-Control", "no-cache");
          if (here) return reply.send(here.release);
          if (request.query.optional === "1") return reply.code(204).send();
          return reply.code(404).send({ code: "not_found", message: "This workspace gives out no desktop client." });
        },
      );

      app.get<{ Params: { name: string } }>(
        `${desktopRoutes.packages}/:name`,
        {
          schema: {
            summary: "A package of the desktop client",
            tags: ["server"],
            description: "The package itself, or a redirect to where the project publishes it.",
            params: { type: "object", required: ["name"], properties: { name: { type: "string", maxLength: 128 } } },
          },
        },
        async (request, reply) => {
          const here = await found(Date.now());
          // Only a name the manifest holds leads anywhere, so that no other file of the folder can be asked for.
          const named = here?.described.packages.find((entry) => entry.name === request.params.name);
          if (!here || !named) return reply.code(404).send({ code: "not_found", message: "There is no such package." });
          const path = join(folder!, named.name);
          const file = await stat(path).catch(() => undefined);
          if (!file?.isFile())
            return reply
              .header("Cache-Control", "no-cache")
              .redirect(`${DESKTOP_DOWNLOADS}/v${here.described.version}/${named.name}`, 302);
          // The name a browser saves it under. The address, the bytes and what the manifest says of them stay as they are,
          // since the client itself takes its updates from here.
          const saved = (named.kind === "exe" && desktopInstallerName(origin)) || named.name;
          return reply
            .header("Cache-Control", "no-cache")
            .header("Content-Length", file.size)
            .type("application/octet-stream")
            .header("Content-Disposition", `attachment; filename="${saved}"`)
            .send(createReadStream(path));
        },
      );
    },
  };
}
