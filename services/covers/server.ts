import { COVER_CROP, coverServiceRoutes, coverUnits, printableUnits } from "@open-workspace/core/api";
import type { FormCoverContent } from "@open-workspace/core/api";
import fastify from "fastify";
import type { FastifyReply, FastifyRequest } from "fastify";
import { drawFormCover, formCoverSchema } from "./form.ts";
import { servePictures } from "./pictures.ts";
import type { PictureOptions } from "./pictures.ts";
import { createCoverRenderer, isContentError } from "./renderer.ts";

/** Parses an HTTP Accept header to decide whether WebP is preferred over PNG (respecting q=0). */
function prefersWebp(acceptHeader: string | undefined): boolean {
  if (!acceptHeader) return false;
  let webpQ = -1;
  let pngQ = -1;
  for (const part of acceptHeader.toLowerCase().split(",")) {
    const [rawType, ...params] = part.trim().split(";");
    const type = rawType?.trim();
    if (type !== "image/webp" && type !== "image/png") continue;
    let q = 1;
    for (const param of params) {
      const [k, v] = param.trim().split("=");
      if (k?.trim() === "q") {
        const parsed = Number(v);
        q = Number.isFinite(parsed) && parsed >= 0 && parsed <= 1 ? parsed : 0;
      }
    }
    if (type === "image/webp") webpQ = Math.max(webpQ, q);
    if (type === "image/png") pngQ = Math.max(pngQ, q);
  }
  return webpQ > 0 && webpQ >= (pngQ >= 0 ? pngQ : 0);
}

// Chunked JSON has no declared length. Retire conservatively rather than
// serializing a potentially large parsed document a second time.
function renderBytes(request: FastifyRequest) {
  return Number(request.headers["content-length"] ?? 64 * 1024 ** 2);
}

export function serveCovers(options: { pageRoot: string; license?: string; pictures?: PictureOptions }) {
  const renderer = createCoverRenderer(options);
  const app = fastify({ bodyLimit: 64 * 1024 * 1024, requestTimeout: 32_000 });
  app.addContentTypeParser(
    ["application/pdf", "application/octet-stream"],
    { parseAs: "buffer" },
    (_request, body, done) => {
      done(null, body);
    },
  );
  // Share the two slots between uploads and rendering. Parsing first would buffer up to
  // 64 MiB per caller even while the renderer is busy.
  const reading = new Set<FastifyRequest>();
  let pending = 0;
  async function admit(request: FastifyRequest, reply: FastifyReply) {
    if (pending + reading.size >= 2) {
      request.raw.resume();
      return reply.code(429).header("retry-after", "1").send({ message: "The cover renderer is busy." });
    }
    reading.add(request);
    const release = () => reading.delete(request);
    reply.raw.once("finish", release);
    reply.raw.once("close", release);
  }
  function start(request: FastifyRequest) {
    // A client disconnect can release a partial upload, but cannot cancel an active render.
    reading.delete(request);
    pending++;
  }
  app.get("/health/live", async () => ({ live: true }));
  app.get("/" + coverServiceRoutes.ready, async (_request, reply) => {
    const state = await renderer.status();
    return reply.code(state.ready ? 200 : 503).send(state);
  });
  for (const unit of [...coverUnits, "site"] as const) {
    app.post<{ Body: Record<string, unknown> }>(
      "/" + coverServiceRoutes.render(unit),
      {
        onRequest: admit,
        schema: {
          body:
            unit === "site"
              ? {
                  type: "object",
                  required: ["files"],
                  properties: {
                    files: {
                      type: "array",
                      minItems: 1,
                      maxItems: 512,
                      items: {
                        type: "object",
                        required: ["path", "type", "content"],
                        properties: {
                          path: { type: "string", maxLength: 512 },
                          type: { type: "string", maxLength: 128 },
                          content: { type: "string" },
                        },
                      },
                    },
                  },
                }
              : { type: "object", additionalProperties: true },
        },
      },
      async (request, reply) => {
        start(request);
        try {
          const image = await renderer.render(unit, request.body, renderBytes(request));
          if (image.crop) {
            const { left, top, width, height } = image.crop;
            reply.header(COVER_CROP, [left, top, width, height].join(","));
          }
          return reply
            .type(image.contentType ?? "image/png")
            .header("cache-control", "no-store")
            .send(Buffer.from(image.bytes));
        } catch (error) {
          return reply.code(isContentError(error) ? 422 : 503).send({ message: "The cover could not be drawn." });
        } finally {
          pending--;
        }
      },
    );
  }
  app.post<{ Body: FormCoverContent }>(
    "/" + coverServiceRoutes.render("form"),
    {
      onRequest: admit,
      bodyLimit: (512 + 64) * 1024,
      schema: { body: formCoverSchema },
    },
    async (request, reply) => {
      start(request);
      try {
        const image = await drawFormCover(request.body, options.pictures);
        return reply.type("image/webp").header("cache-control", "no-store").send(image);
      } finally {
        pending--;
      }
    },
  );
  app.post<{ Body: Buffer }>("/" + coverServiceRoutes.renderPdf, { onRequest: admit }, async (request, reply) => {
    if (!Buffer.isBuffer(request.body) || !request.body.byteLength) {
      return reply.code(422).send({ message: "Expected PDF bytes." });
    }
    start(request);
    const format = prefersWebp(typeof request.headers.accept === "string" ? request.headers.accept : undefined)
      ? "webp"
      : "png";
    try {
      const image = await renderer.renderPdf(request.body, format);
      return reply
        .type(image.contentType ?? "image/png")
        .header("cache-control", "no-store")
        .send(Buffer.from(image.bytes));
    } catch (error) {
      return reply.code(isContentError(error) ? 422 : 503).send({ message: "The PDF cover could not be drawn." });
    } finally {
      pending--;
    }
  });
  for (const unit of ["board", "slide"] as const) {
    app.post<{ Body: { snapshot: Record<string, unknown>; page: number } }>(
      "/" + coverServiceRoutes.inspect(unit),
      {
        onRequest: admit,
        schema: {
          body: {
            type: "object",
            required: ["snapshot", "page"],
            properties: {
              snapshot: { type: "object", required: ["id"], properties: { id: { type: "string", minLength: 1 } } },
              page: { type: "integer", minimum: 1 },
            },
          },
        },
      },
      async (request, reply) => {
        start(request);
        try {
          const review = await renderer.inspect(unit, request.body.snapshot, request.body.page, renderBytes(request));
          return reply.header("cache-control", "no-store").send(review);
        } catch (error) {
          return reply.code(isContentError(error) ? 422 : 503).send({ message: "The layout could not be inspected." });
        } finally {
          pending--;
        }
      },
    );
  }
  for (const unit of printableUnits) {
    app.post<{ Body: Record<string, unknown> }>(
      "/" + coverServiceRoutes.printPdf(unit),
      {
        onRequest: admit,
        schema: { body: { type: "object", required: ["id"], properties: { id: { type: "string", minLength: 1 } } } },
      },
      async (request, reply) => {
        start(request);
        try {
          const bytes = await renderer.printPdf(unit, request.body, renderBytes(request));
          return reply.type("application/pdf").header("cache-control", "no-store").send(Buffer.from(bytes));
        } catch (error) {
          return reply.code(isContentError(error) ? 422 : 503).send({ message: "The document could not be printed." });
        } finally {
          pending--;
        }
      },
    );
  }
  servePictures(app, options.pictures);
  app.addHook("onClose", () => renderer.close());
  return app;
}
