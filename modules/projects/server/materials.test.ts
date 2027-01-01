import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { Readable } from "node:stream";
import { test } from "node:test";
import { gzipSync } from "node:zlib";
import type { ExecutionContext } from "@open-workspace/core/context";
import type { GoalBinding } from "@open-workspace/core/projects";
import type { CapabilityRegistry } from "@open-workspace/server-core/capabilities";
import type { Documents } from "@open-workspace/server-core/documents";
import type { BlobStorage } from "@open-workspace/server-core/storage";
import type { PreservedMaterial, ProjectMaterials } from "./material-repository.ts";
import { MAX_MATERIAL_BYTES, projectMaterials } from "./materials.ts";

test("a project checks delegated export rights and bounds uploads before reading a blob", async () => {
  const context: ExecutionContext = {
    workspace: "ws",
    role: "member",
    scopes: ["read", "write"],
    channel: "http",
    requestId: "link",
    actor: { kind: "person", id: "ada", name: "Ada" },
  };
  const binding: GoalBinding = {
    id: "pin",
    projectId: "project",
    resource: { workspace: "ws", type: "drive.file", id: "file" },
    pinnedRevision: "2",
    bindingRole: "supporting",
    addedBy: "ada",
    addedAt: "2026-01-01T00:00:00Z",
  };
  let saved: PreservedMaterial | undefined;
  let allowed = false;
  let size = MAX_MATERIAL_BYTES + 1;
  let reads = 0;
  let content = Buffer.from("1234");
  let chunks: string[] = [];
  let fetched = 0;
  const repository: ProjectMaterials = {
    async insert(row, parts) {
      saved = row;
      chunks = parts ?? [];
    },
    async repack(row, previous, parts) {
      assert.equal(previous, saved?.digest);
      saved = row;
      chunks = parts;
    },
    async chunks(_workspace, _project, _binding, start, count) {
      fetched += count;
      return chunks.slice(start, start + count);
    },
    async find() {
      return saved;
    },
    async savedIds() {
      return saved ? [saved.bindingId] : [];
    },
    async release() {
      saved = undefined;
    },
  };
  const materials = projectMaterials({
    repository,
    registry: () =>
      ({
        async grantAllows(_ctx: ExecutionContext, _ref: unknown, action: string) {
          assert.equal(action, "export");
          return allowed;
        },
      }) as unknown as CapabilityRegistry,
    documents: () =>
      ({
        async find() {
          return { id: "file", kind: "upload", name: "Contract", createdAt: 2 };
        },
        async entry() {
          return { id: "file", owner: "alice", sharedDriveId: "team" };
        },
        async allowed() {
          return true;
        },
        async bytes() {
          return { key: "file", size, type: "text/plain" };
        },
      }) as unknown as Documents,
    blobs: () =>
      ({
        async read() {
          reads++;
          return Readable.from([content.subarray(0, 2), content.subarray(2)]);
        },
      }) as unknown as BlobStorage,
  });
  await assert.rejects(materials.preserve(context, binding), { code: "not_found" });
  allowed = true;
  await assert.rejects(materials.preserve(context, binding), { code: "invalid_input" });
  assert.equal(reads, 0);
  size = 3;
  await assert.rejects(materials.preserve(context, binding), { code: "not_found" });
  size = 4;
  await materials.preserve(context, binding);
  assert.equal((await materials.read(context, binding)).dataBase64, "MTIzNA==");
  assert.equal((await materials.read(context, binding, { offset: 1, length: 2 })).dataBase64, "MjM=");
  assert.equal((await materials.read(context, binding, { offset: size, length: 1 })).dataBase64, "");
  content = Buffer.from("abc\u{1F30D}".repeat(128 * 1024));
  size = content.length;
  await materials.preserve(context, binding);
  const offset = 128 * 1024 - 2;
  const range = { offset, length: 65537 };
  fetched = 0;
  assert.equal(
    (await materials.read(context, binding, range)).dataBase64,
    content.subarray(offset, offset + range.length).toString("base64"),
  );
  assert.equal(fetched, 2);
  assert.equal(
    (await materials.read(context, binding, { offset: size - 2, length: 10 })).dataBase64,
    content.subarray(-2).toString("base64"),
  );
  assert.equal(fetched, 3);
  const inside = { offset: 128 * 1024 + 7, length: 65536 };
  assert.equal(
    (await materials.read(context, binding, inside)).dataBase64,
    content.subarray(inside.offset, inside.offset + inside.length).toString("base64"),
  );
  assert.equal(fetched, 4);
  assert.equal((await materials.read(context, binding)).dataBase64, content.toString("base64"));
  for (const bad of [{ offset: 1 }, { length: 10 }, { offset: -1, length: 2 }, { offset: 0, length: 65538 }])
    await assert.rejects(materials.read(context, binding, bad), { code: "invalid_input" });
  chunks[0] = chunks[1];
  await assert.rejects(materials.read(context, binding, { offset: 0, length: 1 }), { code: "not_found" });
  await assert.rejects(materials.read(context, binding, range), { code: "not_found" });
  assert.ok(saved);
  const legacy = Buffer.from(
    JSON.stringify({
      fileId: "file",
      kind: "upload",
      name: "Contract",
      revision: "2",
      dataBase64: content.toString("base64"),
    }),
  );
  saved = {
    ...saved,
    payload: gzipSync(legacy).toString("base64"),
    digest: createHash("sha256").update(legacy).digest("hex"),
  };
  chunks = [];
  assert.equal(
    (await materials.read(context, binding, range)).dataBase64,
    content.subarray(offset, offset + range.length).toString("base64"),
  );
  assert.ok(chunks.length > 1);
  assert.equal((await materials.read(context, binding)).dataBase64, content.toString("base64"));
  fetched = 0;
  allowed = false;
  await assert.rejects(materials.read(context, binding, range), { code: "not_found" });
  assert.equal(fetched, 0);
  await assert.rejects(materials.read(context, binding), { code: "not_found" });
  assert.deepEqual(await materials.retentionTarget(context, binding), {
    app: "drive",
    resourceId: "file",
    containerId: "team",
    userId: "alice",
  });
});
