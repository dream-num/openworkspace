import type { ISheetBlock, ISnapshot } from "@univerjs/protocol";

// UWIR v1, the interchange format of univer-exchange-import. Metadata and cell blocks are
// binary slices of the same response. Expanding them into JSON number arrays can exhaust a web view.
export function readFrame(buffer: ArrayBuffer) {
  const view = new DataView(buffer);
  const decoder = new TextDecoder("utf-8", { fatal: true });
  let at = 0;
  function uint() {
    const n = view.getUint32(at, true);
    at += 4;
    return n;
  }
  function take(n: number) {
    const result = new Uint8Array(buffer, at, n);
    at += n;
    return result;
  }
  const string = () => decoder.decode(take(uint()));
  function binary() {
    const length = uint();
    if (uint() !== 0) throw new RangeError("Oversize UWIR value");
    return take(length);
  }
  if (decoder.decode(take(4)) !== "UWIR" || uint() !== 1) throw new Error("Unknown import format");
  const format = uint();
  const kind = format === 0 ? "sheet" : format === 4 ? "doc" : format === 6 ? "slide" : undefined;
  if (!kind) throw new Error("Unexpected Office format");
  const snapshot: ISnapshot = JSON.parse(decoder.decode(binary()));
  const main = kind === "sheet" ? snapshot.workbook : snapshot[kind];
  if (!main) throw new Error("Missing document");
  for (let left = uint(); left; left--) {
    const key = string();
    const owned = view.getUint8(at++);
    const id = owned === 1 ? string() : undefined;
    const target =
      id && key === "worksheet" && Object.hasOwn(snapshot.workbook?.sheets ?? {}, id)
        ? snapshot.workbook?.sheets[id]
        : !owned && key === (kind === "sheet" ? "workbook" : kind)
          ? main
          : undefined;
    if (!target) throw new Error("Invalid metadata");
    target.originalMeta = binary();
  }
  const blocks: ISheetBlock[] = [];
  for (let left = uint(); left; left--) {
    blocks.push({ id: string(), startRow: uint(), endRow: uint(), data: binary() });
  }
  if (at !== buffer.byteLength || !main.originalMeta) throw new Error("Invalid Office frame");
  return { kind, snapshot, blocks };
}
