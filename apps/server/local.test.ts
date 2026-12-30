import assert from "node:assert/strict";
import { mkdtempSync, readFileSync, readdirSync, rmSync, statSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { boundedLog, holdFolder, isNewer } from "./bin/local.mjs";

/*
 * The parts of a start on one's own computer that need no server. scripts/test-local-package.ts has the whole of it,
 * from the archive.
 */
const folder = (context: { after(run: () => void): void }) => {
  const made = mkdtempSync(join(tmpdir(), "ows-local-test-"));
  context.after(() => rmSync(made, { recursive: true, force: true }));
  return made;
};

test("a version knows which one came after it", () => {
  const inOrder = ["0.1.0-beta.2", "0.1.0-beta.10", "0.1.0", "0.1.1-beta.1", "0.1.1", "0.2.0", "1.0.0"];
  for (const [i, a] of inOrder.entries())
    for (const [j, b] of inOrder.entries()) assert.equal(isNewer(a, b), i > j, `${a} after ${b}`);
  assert.equal(isNewer("1.0.0+build", "1.0.0"), false);
});

test("the log keeps two files of its size at most, and goes on where an earlier start left it", (context) => {
  const data = folder(context);
  const path = join(data, "server.log");
  boundedLog(path, 100).write("before\n");
  const log = boundedLog(path, 100);
  for (let line = 0; line < 40; line++) log.write(`line ${line}\n`);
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
