import assert from "node:assert/strict";
import { createHash, randomBytes } from "node:crypto";
import { Readable } from "node:stream";
import { test } from "node:test";
import { WorkspaceError } from "@open-workspace/core/errors";
import { FILE_BLOCK } from "@open-workspace/drive-contracts/transfer";
import type { BlobStorage } from "@open-workspace/server-core/storage";
import { memoryBlobStores } from "@open-workspace/server-core/storage/memory";
import { sumsOf, sweepBlobs, SWEEP_GRACE } from "./blobs.ts";
import { blockSums, sumUp } from "./blocks.ts";
import { memoryFiles } from "./memory.ts";

/* The blocks of a file (DT6) on Drive's own rules, with the store in memory; through HTTP and MCP in apps/api/src/file-transfer.test.ts. */

const sha256 = (bytes: Uint8Array) => createHash("sha256").update(bytes).digest("hex");
const blocksOf = (bytes: Buffer, block: number) =>
  Array.from({ length: Math.ceil(bytes.length / block) }, (_, at) =>
    sha256(bytes.subarray(at * block, (at + 1) * block)).slice(0, 32),
  );

async function stored(bytes: Buffer, key = "file.1") {
  const area = memoryBlobStores().area("blobs");
  const pending = await area.begin(key);
  await pending.write([bytes], { final: true });
  await pending.commit();
  const reads: string[] = [];
  let gate = Promise.resolve();
  const blobs: BlobStorage = {
    ...area,
    async read(key, range) {
      reads.push(key);
      if (!key.endsWith(".sums")) await gate;
      return area.read(key, range);
    },
  };
  return {
    area,
    blobs,
    reads,
    hold() {
      let open!: () => void;
      gate = new Promise<void>((resolve) => {
        open = resolve;
      });
      return open;
    },
  };
}

test("DT6: the blocks are the same however the bytes come", async () => {
  const bytes = randomBytes(1003);
  for (const chunk of [1, 7, 64, 100, 1003]) {
    const chunks = Array.from({ length: Math.ceil(bytes.length / chunk) }, (_, at) =>
      bytes.subarray(at * chunk, (at + 1) * chunk),
    );
    assert.deepEqual(await sumUp(Readable.from(chunks), 64), {
      size: 1003,
      sha256: sha256(bytes),
      block: 64,
      hashes: blocksOf(bytes, 64),
    });
  }
  assert.deepEqual((await sumUp(Readable.from([bytes.subarray(0, 128)]), 64)).hashes.length, 2);
  assert.deepEqual((await sumUp(Readable.from([]), 64)).hashes, []);
});

test("DT6: a file is read once for its blocks, whoever asks and however often, and they go with its bytes", async () => {
  const bytes = randomBytes(2 * FILE_BLOCK + 17);
  const { area, blobs, reads, hold } = await stored(bytes);
  const open = hold();
  const sums = blockSums({ blobs });
  const asked = [sums.of("file.1", bytes.length), sums.of("file.1", bytes.length), sums.of("file.1", bytes.length)];
  open();
  for (const answer of await Promise.all(asked))
    assert.deepEqual(answer, {
      size: bytes.length,
      sha256: sha256(bytes),
      block: FILE_BLOCK,
      hashes: blocksOf(bytes, FILE_BLOCK),
    });
  // Another process finds what the first one kept.
  await blockSums({ blobs }).of("file.1", bytes.length);
  assert.equal(reads.filter((key) => key === "file.1").length, 1);

  const repository = memoryFiles();
  const named = new Set(["file.1"]);
  const holding = {
    ...repository,
    referencedBlobs: async (keys: string[]) => {
      assert.ok(!keys.some((key) => key.endsWith(".sums")));
      return keys.filter((key) => named.has(key));
    },
  };
  const later = Date.now() + 2 * SWEEP_GRACE;
  assert.equal((await sweepBlobs({ repository: holding, blobs: area, now: later })).removed, 0);
  assert.ok(await area.stat(sumsOf("file.1")));
  named.clear();
  assert.equal((await sweepBlobs({ repository: holding, blobs: area, now: later })).removed, 2);
});

test("DT6: nobody waits long for blocks, only so many files are read at once, and what was kept wrongly is made anew", async () => {
  const bytes = randomBytes(2 * FILE_BLOCK);
  const { area, blobs, reads, hold } = await stored(bytes);
  for (const key of ["file.2", "file.3"]) await area.copy("file.1", key);
  const unavailable = (error: unknown) => error instanceof WorkspaceError && error.code === "unavailable";
  const open = hold();
  const sums = blockSums({ blobs, patience: 30, atOnce: 1 });
  await assert.rejects(sums.of("file.1", bytes.length), unavailable);
  await assert.rejects(Promise.all([sums.of("file.2", bytes.length), sums.of("file.3", bytes.length)]), unavailable);
  assert.equal(reads.filter((key) => !key.endsWith(".sums")).length, 1);
  open();
  // What began goes on, and is there for the next one.
  for (let tries = 0; tries < 200 && !(await area.stat(sumsOf("file.3"))); tries++)
    await new Promise((go) => setTimeout(go, 10));
  assert.equal((await sums.of("file.3", bytes.length)).sha256, sha256(bytes));
  await assert.rejects(sums.of("file.1", 5000 * FILE_BLOCK), unavailable);

  const pending = await area.begin(sumsOf("file.4"));
  await pending.write([Buffer.from(JSON.stringify({ size: 1, sha256: "x", block: 4, hashes: [] }))], { final: true });
  await pending.commit();
  await area.copy("file.1", "file.4");
  assert.equal((await sums.of("file.4", bytes.length)).sha256, sha256(bytes));
});
