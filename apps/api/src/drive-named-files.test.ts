import assert from "node:assert/strict";
import { test } from "node:test";
import { accountsServer } from "./testing.ts";
import type { Headers } from "./testing.ts";

/*
 * drive.file.list reads named files: the same lines the whole list has for them, and nothing for a file the caller
 * may not see or that is in Trash with a folder above it. What only names a few files, such as a person's activity,
 * then never reads the catalog of the organization. Through HTTP and MCP.
 */
test("named files are listed as the whole list lists them, and hidden or trashed ones are left out", async (context) => {
  const { capability, mcp, person } = await accountsServer(context, {
    WORKSPACE_MODULES: "organization,authorization,admin,files,drive,notifications",
  });
  const ada = await person("ada", "owner");
  const bob = await person("bob", "member");
  const ok = async <T>(id: string, input: object, who: Headers = ada) => {
    const answer = await capability(id, input, who);
    assert.equal(answer.status, 200, `${id}: ${JSON.stringify(answer.body)}`);
    return answer.body as T;
  };
  const folder = async (name: string, inside?: string) =>
    (await ok<{ id: string }>("drive.folder.create", { name, ...(inside && { folder: inside }) })).id;
  interface Line {
    id: string;
    parentId: string | null;
  }
  const lines = async (input: object, who: Headers = ada) => {
    const listed = await ok<Line[]>("drive.file.list", input, who);
    const { result } = (await mcp("tools/call", { name: "drive_file_list", arguments: input }, who)).body;
    assert.deepEqual(JSON.parse(result.content[0].text), listed);
    return listed;
  };
  const byId = (rows: Line[]) => [...rows].sort((a, b) => a.id.localeCompare(b.id));

  const plans = await folder("Plans");
  const shared = await folder("Shared", plans);
  const inside = await folder("Inside", shared);
  const old = await folder("Old");
  const oldest = await folder("Oldest", old);
  await ok("drive.access.grant", { id: shared, subject: { kind: "user", id: "bob" }, role: "viewer" });
  await ok("drive.file.trash", { id: old });

  for (const [who, ids, found] of [
    // The folders above a named file decide about it and are not answered themselves.
    [ada, [inside, oldest, "missing"], [inside]],
    [bob, [plans, shared, inside, oldest], [shared, inside]],
  ] as const) {
    const whole = await lines({}, who);
    const named = await lines({ ids }, who);
    assert.deepEqual(named.map(({ id }) => id).sort(), [...found].sort());
    assert.deepEqual(byId(named), byId(whole.filter(({ id }) => (ids as readonly string[]).includes(id))));
  }
  assert.equal((await lines({ ids: [shared] }, bob))[0].parentId, null);
  assert.deepEqual(
    (await lines({ ids: [shared, inside], folder: shared })).map(({ id }) => id),
    [inside],
  );
  assert.deepEqual(await lines({ ids: [] }), []);
  assert.equal((await capability("drive.file.list", { ids: Array(1001).fill(inside) }, ada)).status, 400);
});
