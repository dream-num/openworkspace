import { createReadStream } from "node:fs";
import { readFile, stat } from "node:fs/promises";
import { join } from "node:path";
import { desktopRoutes } from "@open-workspace/core/desktop";
import type { FastifyInstance } from "fastify";

interface Asset {
  name: string;
  size: number;
  sha256: string;
}

// Only release assets. The workspace never receives a local document or even its name.
// Signature verification belongs to the client, which holds the project's public key.
async function read(folder: string) {
  const [manifest, signature] = await Promise.all([
    readFile(join(folder, "converter.json"), "utf8"),
    readFile(join(folder, "converter.json.sig"), "utf8"),
  ]);
  const value = JSON.parse(manifest);
  if (value.product !== "open-workspace-preview" || !signature.trim() || !Array.isArray(value.packages)) return;
  const viewers: Asset[] = [value.viewer, ...Object.values<Asset>(value.languages ?? {})];
  const assets: Asset[] = [...viewers, ...value.packages];
  if (
    !assets.every(
      (file) =>
        file &&
        typeof file.name === "string" &&
        Number.isSafeInteger(file.size) &&
        file.size > 0 &&
        file.size <= 64 * 1024 * 1024 &&
        /^[a-f0-9]{64}$/.test(file.sha256),
    )
  )
    return;
  if (
    !viewers.every((file) => file.name === `viewer-${file.sha256}.pack`) ||
    !value.packages.every((file: Asset) => /^import-(macos|linux|windows)-(aarch64|x86_64)\.br$/.test(file.name))
  )
    return;
  return { release: { manifest, signature: signature.trim() }, assets };
}

export function servePreview(app: FastifyInstance, folder?: string) {
  const find = () => (folder ? read(folder).catch(() => undefined) : undefined);
  app.get(
    desktopRoutes.converter,
    {
      schema: { summary: "The signed local Office preview release", tags: ["server"] },
    },
    async (_, reply) => {
      const found = await find();
      reply.header("Cache-Control", "no-store");
      return found ? reply.send(found.release) : reply.code(404).send({ code: "not_found" });
    },
  );
  app.get<{ Params: { name: string } }>(
    desktopRoutes.converter + "/:name",
    {
      schema: {
        summary: "A compressed component of the local Office viewer",
        tags: ["server"],
        params: { type: "object", required: ["name"], properties: { name: { type: "string", maxLength: 100 } } },
      },
    },
    async (request, reply) => {
      const asset = (await find())?.assets.find((file) => file.name === request.params.name);
      if (!folder || !asset) return reply.code(404).send({ code: "not_found" });
      const path = join(folder, asset.name);
      const file = await stat(path).catch(() => undefined);
      if (!file?.isFile() || file.size !== asset.size) return reply.code(404).send({ code: "not_found" });
      return reply
        .type("application/octet-stream")
        .header("Content-Length", asset.size)
        .header("Cache-Control", "no-transform, no-store")
        .send(createReadStream(path));
    },
  );
}
