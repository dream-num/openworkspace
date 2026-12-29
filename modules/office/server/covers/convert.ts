import { WorkspaceError } from "@open-workspace/core/errors";
import { readArchiveSafely } from "@open-workspace/server-core/export-import/zip";
import type { OfficeJob } from "../computation.ts";

const MAX_UPLOAD_COVER_BYTES = 50 * 1024 * 1024;
const MAX_EXPANDED_COVER_BYTES = 64 * 1024 * 1024;

// Some Office exports append line breaks after the ZIP end record. Keep any actual
// comment intact and give validation and import exactly the same bytes.
function officeArchive(bytes: Buffer): Buffer {
  let end = bytes.length;
  while (end > 22 && (bytes[end - 1] === 10 || bytes[end - 1] === 13)) end--;
  if (end < bytes.length && bytes.readUInt32LE(end - 22) === 0x06054b50 && bytes.readUInt16LE(end - 2) === 0) {
    return bytes.subarray(0, end);
  }
  return bytes;
}

// Only page one is drawn. Keep the referenced masters, layouts and resources but avoid
// serializing every other slide (and its embedded images) into the cover request.
export function firstSlide(snapshot: Record<string, unknown>) {
  const order = snapshot.slideOrder;
  const slides = snapshot.slides;
  if (!Array.isArray(order) || order.length < 2 || !slides || typeof slides !== "object") return snapshot;
  const first = order[0];
  if (typeof first !== "string" || !Object.hasOwn(slides, first)) return snapshot;
  return {
    ...snapshot,
    slideOrder: [first],
    activeSlideId: first,
    slides: { [first]: (slides as Record<string, unknown>)[first] },
  };
}

let configured: { license?: string; licenseKey?: string } | undefined;

/** Runs only in the isolated process. Return just the JSON or PDF bytes needed by the renderer. */
export async function convertCover({ input, credentials }: Extract<OfficeJob, { kind: "cover" }>) {
  if (input.type !== "pdf" && ["xlsx", "docx", "pptx"].includes(input.format)) {
    input.bytes = officeArchive(input.bytes);
    readArchiveSafely(input.bytes, {
      maxArchiveBytes: MAX_UPLOAD_COVER_BYTES,
      maxSingleFileBytes: MAX_EXPANDED_COVER_BYTES,
      maxUncompressedBytes: MAX_EXPANDED_COVER_BYTES,
    });
  }
  const { UniverInstanceType } = await import("@univerjs/core");
  const { ExchangeFormat, configureExchange, exportToBuffer, importBuffer } =
    await import("@univerjs-pro/exchange-node");
  await import("@univerjs-pro/exchange-node/pdf");
  if (!configured || configured.license !== credentials?.license || configured.licenseKey !== credentials?.licenseKey) {
    await configureExchange(credentials ?? {});
    configured = credentials ?? {};
  }
  if (input.type === "pdf") {
    return exportToBuffer(input.snapshot as never, { type: UniverInstanceType.UNIVER_PDF, format: ExchangeFormat.PDF });
  }
  const { bytes, name: fileName, format } = input;
  let snapshot: Record<string, unknown>;
  if (input.type === "sheet") {
    if (format !== "xlsx" && format !== "xls" && format !== "csv" && format !== "tsv")
      throw new WorkspaceError("invalid_input", "This file is not a spreadsheet.");
    const formats = {
      xlsx: ExchangeFormat.XLSX,
      xls: ExchangeFormat.XLS,
      csv: ExchangeFormat.CSV,
      tsv: ExchangeFormat.TSV,
    } as const;
    snapshot = (await importBuffer(bytes, {
      type: UniverInstanceType.UNIVER_SHEET,
      format: formats[format],
      fileName,
    })) as unknown as Record<string, unknown>;
  } else if (input.type === "slide") {
    if (format !== "ppt" && format !== "pptx")
      throw new WorkspaceError("invalid_input", "This file is not a presentation.");
    snapshot = (await importBuffer(bytes, {
      type: UniverInstanceType.UNIVER_SLIDE,
      format: format === "ppt" ? ExchangeFormat.PPT : ExchangeFormat.PPTX,
      fileName,
    })) as unknown as Record<string, unknown>;
  } else {
    if (format !== "doc" && format !== "docx")
      throw new WorkspaceError("invalid_input", "This file is not a document.");
    snapshot = (await importBuffer(bytes, {
      type: UniverInstanceType.UNIVER_DOC,
      format: format === "doc" ? ExchangeFormat.DOC : ExchangeFormat.DOCX,
      fileName,
    })) as unknown as Record<string, unknown>;
  }
  const json = JSON.stringify(input.type === "slide" ? firstSlide(snapshot) : snapshot);
  if (Buffer.byteLength(json) > 64 * 1024 * 1024)
    throw new WorkspaceError("invalid_input", "This document is too large to draw as a cover.");
  return Buffer.from(json);
}
