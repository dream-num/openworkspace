import { createHash } from "node:crypto";
import { transformSnapshotToPdfData } from "@univerjs-pro/collaboration";
import { ExchangeFormat, importBufferToSnapshot } from "@univerjs-pro/exchange-node";
import type { IPdfUnitData } from "@univerjs-pro/pdfs";
// Registers the PDF converter adapter when this helper is imported directly (e.g., in unit tests).
import "@univerjs-pro/exchange-node/pdf";
import { ImageSourceType, UniverInstanceType } from "@univerjs/core";

/**
 * Stores one converted PDF artifact (decoded image, page raster, source PDF, raw stream, or embedded font) as a part
 * of the target Drive file and returns the part's name.
 */
export type PutPdfPart = (bytes: Uint8Array, mediaType: string, fileName?: string) => Promise<string>;

/**
 * Converts raw PDF bytes into a Univer PDF unit snapshot whose external streams (decoded images, page rasters,
 * embedded fonts, raw streams, and original PDF source) are stored as referenced parts of the Drive file.
 *
 * Storing assets as Drive parts populates `resourceBindings` (`kind: "universer-resource"`), which `@univerjs-pro/pdfs-ui`
 * requires in order to render imported PDF images, rasterized pages, and embedded fonts, and avoids bloating the
 * snapshot JSON with inline base64 data.
 */
export async function importPdfForFile(
  bytes: Uint8Array,
  fileName: string,
  unitId: string,
  putPart: PutPdfPart,
): Promise<IPdfUnitData> {
  const result = await importBufferToSnapshot(Buffer.from(bytes.buffer, bytes.byteOffset, bytes.byteLength), {
    type: UniverInstanceType.UNIVER_PDF,
    format: ExchangeFormat.PDF,
    fileName,
    unitId,
    files: {
      async store(item) {
        const name = await putPart(item.bytes, item.mimeType || "application/octet-stream", item.name);
        return { mode: "reference", source: name };
      },
    },
  });
  return transformSnapshotToPdfData(result.snapshot);
}

interface InlinePdfStream {
  id?: string;
  storage?: string;
  value?: string;
  mimeType?: string;
  byteLength?: number;
  uri?: string;
  checksum?: string;
}

interface PdfBinding {
  kind: "universer-resource";
  source: string;
  imageSourceType: ImageSourceType;
  mimeType?: string;
  byteLength?: number;
  checksum?: string;
}

/**
 * Fallback for a PDF snapshot that still carries `inline-base64` streams inside `document.assets.streams` (for
 * example from a client-side `importPdfToSnapshotAsync` call or an uploaded snapshot): externalizes each stream into a
 * Drive file part and populates `resourceBindings` so the PDF renderer can draw its images, page rasters, and fonts.
 * Mutates `snapshot` in place and returns how many streams were moved.
 */
export async function inlinePdfStreamsToParts(
  snapshot: unknown,
  putPart: (bytes: Uint8Array, mediaType: string, fileName?: string) => Promise<string | undefined>,
): Promise<number> {
  if (!snapshot || typeof snapshot !== "object") return 0;
  const unit = snapshot as {
    schema?: unknown;
    name?: string;
    sourceDocumentRef?: { assetId?: string; fileName?: string };
    document?: {
      pages?: Array<{ id?: string; rasterAssetId?: string }>;
      assets?: {
        streams?: Record<string, InlinePdfStream>;
        images?: Record<string, { id?: string; decodedAssetId?: string }>;
        fonts?: Record<string, { id?: string; fontFileStreamAssetId?: string }>;
        attachments?: Record<string, { streamAssetId?: string; fileName?: string }>;
      };
    };
    resourceBindings?: Record<string, PdfBinding>;
  };
  if (unit.schema !== "univer-pdf-unit" || !unit.document?.assets?.streams) return 0;

  const streams = unit.document.assets.streams;
  const attachmentNames = new Map<string, string>();
  for (const attachment of Object.values(unit.document.assets.attachments ?? {})) {
    if (attachment?.streamAssetId && attachment.fileName)
      attachmentNames.set(attachment.streamAssetId, attachment.fileName);
  }

  let moved = 0;
  const bindings = (unit.resourceBindings ??= {});
  for (const [streamId, stream] of Object.entries(streams)) {
    if (!stream || stream.storage !== "inline-base64" || typeof stream.value !== "string" || !stream.value) continue;
    const raw = Buffer.from(stream.value, "base64");
    if (!raw.byteLength) continue;
    const bytes = new Uint8Array(raw.buffer, raw.byteOffset, raw.byteLength);
    const mediaType = stream.mimeType || "application/octet-stream";
    const fileName =
      attachmentNames.get(streamId) ??
      (streamId === unit.sourceDocumentRef?.assetId ? (unit.sourceDocumentRef.fileName ?? unit.name) : streamId);
    const partName = await putPart(bytes, mediaType, fileName);
    if (!partName) continue;
    const checksum = createHash("sha256").update(bytes).digest("hex");
    stream.storage = "external-file";
    stream.uri = partName;
    stream.byteLength = bytes.byteLength;
    stream.checksum = checksum;
    delete stream.value;
    bindings[streamId] = {
      kind: "universer-resource",
      source: partName,
      imageSourceType: ImageSourceType.UUID,
      mimeType: mediaType,
      byteLength: bytes.byteLength,
      checksum,
    };
    moved += 1;
  }

  if (!moved) return 0;

  // Bind image assets, page rasters, and embedded fonts to their decoded stream bindings so `pdfs-ui` resolves them.
  for (const [imageId, image] of Object.entries(unit.document.assets.images ?? {})) {
    const decoded = image?.decodedAssetId ? bindings[image.decodedAssetId] : undefined;
    if (decoded && !bindings[imageId]) bindings[imageId] = { ...decoded };
  }
  for (const page of unit.document.pages ?? []) {
    if (!page?.id) continue;
    const rasterId =
      page.rasterAssetId ?? Object.keys(bindings).find((key) => key.endsWith(`_node_decoded_raster_${page.id}`));
    const raster = rasterId ? bindings[rasterId] : undefined;
    if (raster && !bindings[page.id]) bindings[page.id] = { ...raster };
  }
  for (const [fontId, font] of Object.entries(unit.document.assets.fonts ?? {})) {
    const stream = font?.fontFileStreamAssetId ? bindings[font.fontFileStreamAssetId] : undefined;
    if (stream && !bindings[fontId]) bindings[fontId] = { ...stream };
  }
  return moved;
}
