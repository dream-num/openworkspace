import assert from "node:assert/strict";
import { test } from "node:test";
import { filesAccess } from "./access.ts";
import { memoryFiles } from "./memory.ts";
import { filesRepositoryContract } from "./testing.ts";

filesRepositoryContract("memory", () => memoryFiles());

test("keyword lookup checks bounded batches across private matches and trashed ancestors", async (t) => {
  const store = memoryFiles();
  const caller = { workspace: "default", user: "ada" };
  const base = { parentId: null, createdAt: 1, modifiedAt: 1 };
  for (let i = 0; i < 10_000; i++) {
    await store.put(caller.workspace, "ada", { ...base, id: "other-" + i, kind: "doc", name: "Unrelated" });
  }
  for (let i = 0; i < 40; i++) {
    await store.put(caller.workspace, "ben", { ...base, id: "private-" + i, kind: "doc", name: "Report" });
  }
  await store.put(caller.workspace, "ada", { ...base, id: "trash", kind: "folder", name: "Archive", trashedAt: 2 });
  await store.put(caller.workspace, "ada", { ...base, id: "removed", kind: "doc", name: "Report", parentId: "trash" });
  for (const id of ["v1", "v2", "v3"]) {
    await store.put(caller.workspace, "ada", { ...base, id, kind: "doc", name: "Report" });
  }
  const batches: number[] = [];
  const access = filesAccess(
    {
      ...store,
      async catalog(workspace, ids) {
        assert.ok(ids && ids.length <= 32);
        batches.push(ids.length);
        return store.catalog(workspace, ids);
      },
    },
    undefined,
  );
  const first = await access.lookup(caller, { query: "report", limit: 2 });
  assert.deepEqual(
    first.files.map((file) => file.id),
    ["v1", "v2"],
  );
  assert.equal(first.nextCursor, "v2");
  const last = await access.lookup(caller, { query: "report", cursor: first.nextCursor, limit: 2 });
  assert.deepEqual(
    last.files.map((file) => file.id),
    ["v3"],
  );
  assert.equal(last.nextCursor, undefined);
  assert.deepEqual(batches, [32, 12, 1]);
  t.diagnostic("10,045 entries, authorized candidate batches " + batches.join(", "));
});
