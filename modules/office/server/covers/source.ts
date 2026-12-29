import { addAbortSignal } from "node:stream";
import { coverTargetFor } from "@open-workspace/core/api";
import { WorkspaceError } from "@open-workspace/core/errors";
import type { CoverSource } from "@open-workspace/server-core/documents";
import type { BlobStorage } from "@open-workspace/server-core/storage";
import { createOfficeExecutor } from "../computation.ts";
import type { ConvertCover, CoverInput } from "../computation.ts";
import { officeFormatFor } from "../office-format.ts";
import type { CoverClient, RenderedCover } from "./client.ts";
import { firstSlide } from "./convert.ts";

const MAX_UPLOAD_COVER_BYTES = 50 * 1024 * 1024;

async function readBoundedBlob(
  area: BlobStorage,
  key: string,
  maxBytes: number,
  signal?: AbortSignal,
): Promise<Buffer> {
  const stream = await area.read(key);
  if (signal) addAbortSignal(signal, stream);
  const chunks: Buffer[] = [];
  let length = 0;
  for await (const chunk of stream) {
    const piece = Buffer.isBuffer(chunk) ? chunk : Buffer.from(chunk);
    length += piece.byteLength;
    if (length > maxBytes) {
      stream.destroy();
      throw new WorkspaceError("invalid_input", "This file is too large to render as a cover.");
    }
    chunks.push(piece);
  }
  return Buffer.concat(chunks, length);
}

/** Renders the first page of any supported Drive file into a PNG cover. */
export async function renderCoverFromSource(
  source: CoverSource,
  options: {
    renderer: CoverClient;
    uploads?: BlobStorage;
    convert?: ConvertCover;
    signal?: AbortSignal;
    stage?: (name: "read" | "convert" | "render") => void;
    serverLicense?: { license?: string; licenseKey?: string };
  },
): Promise<RenderedCover> {
  if (source.inTrash) throw new WorkspaceError("not_found", "This file is in Trash.");
  if (source.protected)
    throw new WorkspaceError("forbidden", "Covers are not generated for protected or restricted files.");

  const target = coverTargetFor(source);
  if (!target) throw new WorkspaceError("invalid_input", "This file type does not have a rendered cover.");

  const convert = async (input: CoverInput) => {
    options.stage?.("convert");
    if (options.convert) return options.convert(input, options.signal);
    // Standalone template callers have no long-lived server executor.
    const executor = createOfficeExecutor();
    try {
      return await executor.converter(() => options.serverLicense)(input, options.signal);
    } finally {
      await executor.close();
    }
  };
  options.signal?.throwIfAborted();
  if (source.kind === "pdf" && source.snapshot && typeof source.snapshot === "object") {
    const bytes = await convert({ type: "pdf", snapshot: source.snapshot });
    options.stage?.("render");
    return options.renderer.renderPdf(bytes, { signal: options.signal });
  }
  if (source.kind === "upload" || source.kind === "pdf") {
    if (!source.blobKey || !options.uploads)
      throw new WorkspaceError("not_found", "This uploaded file has no stored bytes.");
    options.stage?.("read");
    const bytes = await readBoundedBlob(options.uploads, source.blobKey, MAX_UPLOAD_COVER_BYTES, options.signal);
    options.signal?.throwIfAborted();
    if (target.render === "pdf") {
      options.stage?.("render");
      return options.renderer.renderPdf(bytes, { signal: options.signal });
    }
    const format = officeFormatFor(source.name, source.mediaType);
    if (!format || (target.render !== "sheet" && target.render !== "doc" && target.render !== "slide"))
      throw new WorkspaceError("invalid_input", "This uploaded file format cannot be rendered as a cover.");
    const body = await convert({ type: target.render, bytes, name: source.name, format });
    options.stage?.("render");
    options.signal?.throwIfAborted();
    if (options.renderer.renderJson) return options.renderer.renderJson(target.render, body, options.signal);
    return options.renderer.render(target.render, JSON.parse(body.toString("utf8")), options.signal);
  }

  // Native Univer unit snapshot (`doc`, `smartdoc`, `sheet`, `slide`, `base`, `board`).
  if (target.render === "pdf") {
    throw new WorkspaceError("invalid_input", "This file type does not have a rendered cover.");
  }
  if (!source.snapshot || typeof source.snapshot !== "object") {
    throw new WorkspaceError("not_found", "This file has no saved content yet.");
  }
  const snapshot = source.snapshot as Record<string, unknown>;
  options.stage?.("render");
  return options.renderer.render(
    target.render,
    target.render === "slide" ? firstSlide(snapshot) : snapshot,
    options.signal,
  );
}
