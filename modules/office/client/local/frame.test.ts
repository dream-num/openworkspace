import assert from "node:assert/strict";
import test from "node:test";
import { readFrame } from "./frame.ts";

function frame(type: number, key: string) {
  const bytes: number[] = [];
  const uint = (n: number) => bytes.push(n & 255, (n >>> 8) & 255, (n >>> 16) & 255, n >>> 24);
  function binary(value: string) {
    const encoded = Buffer.from(value);
    uint(encoded.length);
    uint(0);
    bytes.push(...encoded);
  }
  bytes.push(...Buffer.from("UWIR"));
  uint(1);
  uint(type);
  binary(JSON.stringify({ unitID: "local", [key]: {} }));
  uint(1);
  uint(key.length);
  bytes.push(...Buffer.from(key), 0);
  binary("payload");
  uint(0);
  return Uint8Array.from(bytes).buffer;
}

test("The local reader keeps Office metadata as slices of the in-memory frame", () => {
  for (const [id, key, kind] of [
    [0, "workbook", "sheet"],
    [4, "doc", "doc"],
    [6, "slide", "slide"],
  ] as const) {
    const data = frame(id, key);
    const result = readFrame(data);
    assert.equal(result.kind, kind);
    assert.equal(result.snapshot[key]?.originalMeta?.buffer, data);
    assert.throws(() => readFrame(data.slice(0, -1)));
    assert.throws(() => readFrame(new Uint8Array([...new Uint8Array(data), 0]).buffer));
  }
  assert.throws(() => readFrame(frame(2, "other")));
  assert.throws(() => readFrame(frame(0, "doc")));
  const huge = frame(0, "workbook");
  new DataView(huge).setUint32(16, 1, true);
  assert.throws(() => readFrame(huge));
});
