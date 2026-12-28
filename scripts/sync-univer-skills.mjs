import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdirSync, readFileSync, readdirSync, unlinkSync, writeFileSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { fileURLToPath } from "node:url";

const checkout = process.argv[2];
if (!checkout) throw new Error("Provide a local univer-cli checkout.");
const root = fileURLToPath(new URL("../modules/office/cli-guides/", import.meta.url));
const source = "apps/cli/src/skills/runtime/";
const git = (...args) => execFileSync("git", ["-C", checkout, ...args]);
const check = process.argv.includes("--check");
const revision = git(
  "rev-parse",
  "--verify",
  check ? JSON.parse(readFileSync(join(root, "manifest.json"), "utf8")).revision : process.argv[3] || "origin/main",
)
  .toString()
  .trim();
const files = git("ls-tree", "-r", "--name-only", revision, source).toString().trim().split("\n");
const hashes = {};
function sync(name, bytes) {
  const path = join(root, name);
  if (check) {
    if (!readFileSync(path).equals(bytes)) throw new Error("Upstream content differs in " + name);
  } else {
    mkdirSync(dirname(path), { recursive: true });
    writeFileSync(path, bytes);
  }
}
for (const file of files) {
  const name = file.slice(source.length);
  if (!/^[a-z-]+\/(SKILL|references\/[a-z0-9-]+)\.md$/.test(name))
    throw new Error("Review new runtime resource " + file);
  const bytes = git("show", revision + ":" + file);
  hashes[name] = createHash("sha256").update(bytes).digest("hex");
  sync(name, bytes);
}
sync("LICENSE", git("show", revision + ":LICENSE"));
sync("manifest.json", Buffer.from(JSON.stringify({ revision, source, hashes }, null, 2) + "\n"));
for (const entry of readdirSync(root, { recursive: true, withFileTypes: true })) {
  const file = join(entry.parentPath, entry.name);
  const name = relative(root, file).replaceAll("\\", "/");
  if (!entry.isFile() || !/^[a-z-]+\/(SKILL|references\/[a-z0-9-]+)\.md$/.test(name) || Object.hasOwn(hashes, name))
    continue;
  if (check) throw new Error("Removed upstream resource " + name);
  unlinkSync(file);
}
console.log(revision, files.length, "runtime resources");
