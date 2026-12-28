import assert from "node:assert/strict";
import { describe, it } from "node:test";
import { readConfig } from "@open-workspace/server-core/config";
import { configureExchange, ExchangeFormat, exportToBuffer } from "@univerjs-pro/exchange-node";
import "@univerjs-pro/exchange-node/pdf";
import { ImageSourceType, UniverInstanceType } from "@univerjs/core";
import { importPdfForFile, inlinePdfStreamsToParts } from "./pdf-import.ts";

/** Builds a minimal valid 1-page PDF containing a 2x2 RGB bitmap XObject (like a scanned PDF). */
function buildImagePdf(): Uint8Array {
  const imageBytes = Buffer.from([255, 0, 0, 0, 0, 255, 0, 0, 255, 255, 0, 0]);
  const contentStream = "q 200 0 0 200 100 400 cm /Im0 Do Q\n";
  const objects = [
    "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n",
    "2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n",
    "3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /XObject << /Im0 5 0 R >> >> /Contents 4 0 R >>\nendobj\n",
    `4 0 obj\n<< /Length ${Buffer.byteLength(contentStream)} >>\nstream\n${contentStream}endstream\nendobj\n`,
    `5 0 obj\n<< /Type /XObject /Subtype /Image /Width 2 /Height 2 /ColorSpace /DeviceRGB /BitsPerComponent 8 /Length ${imageBytes.byteLength} >>\nstream\n`,
  ];
  const chunks: Buffer[] = [Buffer.from("%PDF-1.4\n", "latin1")];
  const offsets: number[] = [0];
  let offset = chunks[0].byteLength;
  for (let i = 0; i < objects.length; i += 1) {
    offsets.push(offset);
    if (i === 4) {
      const head = Buffer.from(objects[i], "latin1");
      const tail = Buffer.from("\nendstream\nendobj\n", "latin1");
      chunks.push(head, imageBytes, tail);
      offset += head.byteLength + imageBytes.byteLength + tail.byteLength;
    } else {
      const buf = Buffer.from(objects[i], "latin1");
      chunks.push(buf);
      offset += buf.byteLength;
    }
  }
  const xrefOffset = offset;
  let xref = `xref\n0 ${offsets.length}\n0000000000 65535 f \n`;
  for (let i = 1; i < offsets.length; i += 1) {
    xref += `${String(offsets[i]).padStart(10, "0")} 00000 n \n`;
  }
  xref += `trailer\n<< /Size ${offsets.length} /Root 1 0 R >>\nstartxref\n${xrefOffset}\n%%EOF\n`;
  chunks.push(Buffer.from(xref, "latin1"));
  const merged = Buffer.concat(chunks);
  return new Uint8Array(merged.buffer, merged.byteOffset, merged.byteLength);
}

describe("PDF import with Drive file parts", () => {
  it("stores decoded images, page rasters, and source PDF as parts and round-trips export", async () => {
    const { license, licenseKey } = readConfig().serverLicense;
    await configureExchange({ license, licenseKey }).catch(() => configureExchange({}));
    const pdfBytes = buildImagePdf();
    const stored = new Map<string, { bytes: Uint8Array; mediaType: string; fileName?: string }>();
    let seq = 0;

    const unit = await importPdfForFile(pdfBytes, "scanned.pdf", "pdf-unit-1", async (bytes, mediaType, fileName) => {
      const name = `part-${++seq}`;
      stored.set(name, { bytes, mediaType, fileName });
      return name;
    });

    assert.equal(unit.document.pages.length, 1);
    assert.ok(stored.size >= 3, `expected decoded image, page raster, and source PDF parts; got ${stored.size}`);
    const bindings = unit.resourceBindings ?? {};
    assert.ok(Object.keys(bindings).length >= 3, "expected resourceBindings to be populated for PDF rendering");
    const pageId = unit.document.pages[0].id;
    assert.equal(bindings[pageId]?.kind, "universer-resource");
    assert.equal(bindings[pageId]?.imageSourceType, ImageSourceType.UUID);
    // Every inline-base64 stream has been moved out to external Drive parts.
    for (const stream of Object.values(unit.document.assets.streams)) {
      assert.equal(stream.storage, "external-file");
      assert.equal(stream.value, undefined);
    }

    // Export back from the unit data loading referenced parts.
    const exported = await exportToBuffer(unit, {
      type: UniverInstanceType.UNIVER_PDF,
      format: ExchangeFormat.PDF,
      files: {
        async load(req) {
          const hit = stored.get(req.source);
          assert.ok(hit, `missing part ${req.source}`);
          return { bytes: hit.bytes };
        },
      },
    });
    assert.ok(Buffer.from(exported.slice(0, 5)).toString("latin1").startsWith("%PDF-"));
  });

  it("externalizes inline-base64 PDF streams and binds images, rasters, and fonts", async () => {
    const pngBytes = Buffer.from(
      "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNkYAAAAAYAAjCB0C8AAAAASUVORK5CYII=",
      "base64",
    );
    const fontBytes = Buffer.from("OTTO0001");
    const snapshot: Record<string, unknown> = {
      schema: "univer-pdf-unit",
      name: "inline.pdf",
      document: {
        pages: [{ id: "page-1", rasterAssetId: "raster-1" }],
        assets: {
          images: { "img-1": { id: "img-1", decodedAssetId: "stream-img-1" } },
          fonts: { "font-1": { id: "font-1", fontFileStreamAssetId: "stream-font-1" } },
          streams: {
            "stream-img-1": {
              id: "stream-img-1",
              storage: "inline-base64",
              mimeType: "image/png",
              value: pngBytes.toString("base64"),
            },
            "raster-1": {
              id: "raster-1",
              storage: "inline-base64",
              mimeType: "image/png",
              value: pngBytes.toString("base64"),
            },
            "stream-font-1": {
              id: "stream-font-1",
              storage: "inline-base64",
              mimeType: "font/otf",
              value: fontBytes.toString("base64"),
            },
          },
        },
      },
    };
    let seq = 0;
    const moved = await inlinePdfStreamsToParts(snapshot, async () => `part-${++seq}`);
    assert.equal(moved, 3);
    const bindings = snapshot.resourceBindings as Record<
      string,
      { kind: string; source: string; imageSourceType: string }
    >;
    assert.equal(bindings["img-1"]?.kind, "universer-resource");
    assert.equal(bindings["img-1"]?.source, "part-1");
    assert.equal(bindings["page-1"]?.source, "part-2");
    assert.equal(bindings["font-1"]?.source, "part-3");
  });
});
