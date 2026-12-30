import assert from "node:assert/strict";
import { randomBytes } from "node:crypto";
import {
  mkdirSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  rmSync,
  statSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { brotliDecompressSync, gunzipSync } from "node:zlib";
import { compress } from "./compress.mjs";

test("a page's text files get smaller copies with their content and their time, and nothing else does", async (context) => {
  const page = mkdtempSync(join(tmpdir(), "workspace-compress-"));
  context.after(() => rmSync(page, { recursive: true, force: true }));
  mkdirSync(join(page, "assets"));
  const text = "export const words = 'one two three';\n".repeat(200);
  writeFileSync(join(page, "assets", "index-abc.js"), text);
  writeFileSync(join(page, "assets", "small-abc.js"), "export {};");
  writeFileSync(join(page, "assets", "photo-abc.png"), text);
  writeFileSync(join(page, "index.html"), text);

  const sum = await compress(page);
  assert.deepEqual([sum.files, sum.before], [1, text.length]);
  assert.ok(sum.after < text.length / 10);
  assert.deepEqual(readdirSync(join(page, "assets")).sort(), [
    "index-abc.js",
    "index-abc.js.br",
    "index-abc.js.gz",
    "photo-abc.png",
    "small-abc.js",
  ]);
  assert.deepEqual(readdirSync(page).sort(), ["assets", "index.html"]);
  const file = join(page, "assets", "index-abc.js");
  assert.equal(brotliDecompressSync(readFileSync(`${file}.br`)).toString(), text);
  assert.equal(gunzipSync(readFileSync(`${file}.gz`)).toString(), text);
  assert.equal(Math.round(statSync(`${file}.br`).mtimeMs), Math.round(statSync(file).mtimeMs));
  // Once more changes nothing: the copies are not compressed themselves.
  assert.equal((await compress(page)).files, 1);
});

test("a file that gains nothing any more has no copy of what it was", async (context) => {
  const page = mkdtempSync(join(tmpdir(), "workspace-compress-"));
  context.after(() => rmSync(page, { recursive: true, force: true }));
  const names = ["shrunk.json", "random.txt"];
  for (const name of names) writeFileSync(join(page, name), "the same words again and again\n".repeat(200));
  assert.equal((await compress(page)).files, 2);
  assert.equal(readdirSync(page).length, 6);
  writeFileSync(join(page, "shrunk.json"), "{}");
  writeFileSync(join(page, "random.txt"), randomBytes(4096));
  assert.deepEqual(await compress(page), { files: 0, before: 0, after: 0 });
  assert.deepEqual(readdirSync(page).sort(), names.sort());
});

test("a folder named like a file and a link to somewhere else are passed over", async (context) => {
  const root = mkdtempSync(join(tmpdir(), "workspace-compress-"));
  context.after(() => rmSync(root, { recursive: true, force: true }));
  const page = join(root, "page"),
    outside = join(root, "outside"),
    text = "kept to itself\n".repeat(200);
  mkdirSync(join(page, "folder.js"), { recursive: true });
  mkdirSync(outside);
  writeFileSync(join(page, "folder.js", "inside.js"), text);
  writeFileSync(join(outside, "secret.json"), text);
  symlinkSync(join(outside, "secret.json"), join(page, "linked.json"));
  symlinkSync(join(outside, "nothing.json"), join(page, "dangling.json"));
  symlinkSync(outside, join(page, "linked-folder"));
  assert.equal((await compress(page)).files, 1);
  assert.deepEqual(readdirSync(page).sort(), ["dangling.json", "folder.js", "linked-folder", "linked.json"]);
  assert.deepEqual(readdirSync(join(page, "folder.js")).sort(), ["inside.js", "inside.js.br", "inside.js.gz"]);
  assert.deepEqual(readdirSync(outside), ["secret.json"]);
});
