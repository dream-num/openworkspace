import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, statSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { boundedLog, holdFolder, isNewer, localSetup, localWorkspace } from "./bin/local.mjs";

/*
 * The parts of a start on one's own computer that need no server. scripts/test-local-package.ts has the whole of it,
 * from the archive.
 */
const folder = (context: { after(run: () => void): void }) => {
  const made = mkdtempSync(join(tmpdir(), "ows-local-test-"));
  context.after(() => rmSync(made, { recursive: true, force: true }));
  return made;
};

test("a reinstall respects the existing workspace and never opens a team without accounts", (context) => {
  const data = folder(context);
  const team = localWorkspace(data, true);
  const personal = localWorkspace(data, false);
  assert.equal(team.accounts, true);
  assert.equal(personal.accounts, false);
  mkdirSync(team.workspace);
  assert.deepEqual(localWorkspace(data, false), team);
  mkdirSync(personal.workspace);
  assert.throws(() => localWorkspace(data, true), /Two workspaces/);
  rmSync(team.workspace, { recursive: true });
  assert.deepEqual(localWorkspace(data, true), personal);
});

test("only this server's setup fragment goes to the client", async () => {
  const address = "http://127.0.0.1:3480";
  const token = "sample-setup-fragment-1234";
  const server = (link: string) => ({ notes: async () => ["unrelated", "Set up the workspace: " + link] });
  assert.equal(await localSetup(server(address + "/#/setup/" + token), address), token);
  assert.equal(await localSetup({ notes: async () => [] }, address), undefined);
  await assert.rejects(localSetup(server("https://example.org/#/setup/" + token), address), /Invalid setup/);
  await assert.rejects(localSetup(server(address + "/#/setup/" + token + "?port=1"), address), /Invalid setup/);
});

test("a version knows which one came after it", () => {
  const inOrder = ["0.1.0-beta.2", "0.1.0-beta.10", "0.1.0", "0.1.1-beta.1", "0.1.1", "0.2.0", "1.0.0"];
  for (const [i, a] of inOrder.entries())
    for (const [j, b] of inOrder.entries()) assert.equal(isNewer(a, b), i > j, `${a} after ${b}`);
  assert.equal(isNewer("1.0.0+build", "1.0.0"), false);
});

test("the log keeps two files of its size at most, and goes on where an earlier start left it", (context) => {
  const data = folder(context);
  const path = join(data, "server.log");
  const previous = boundedLog(path, 100);
  previous.write("before\n");
  previous.close();
  const log = boundedLog(path, 100);
  for (let line = 0; line < 40; line++) log.write(`line ${line}\n`);
  log.close();
  assert.deepEqual(readdirSync(data).toSorted(), ["server.log", "server.log.1"]);
  for (const name of readdirSync(data)) assert.ok(statSync(join(data, name)).size <= 100, name);
  assert.ok(readFileSync(path, "utf8").endsWith("line 39\n"));
});

test("a folder is held by one start, until that one gives it back", (context) => {
  const data = folder(context);
  const first = holdFolder(data, 0);
  assert.throws(() => holdFolder(data, 0), { why: "data" });
  first.close();
  holdFolder(data, 0).close();
});
