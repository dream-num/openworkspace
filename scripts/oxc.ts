import { execFileSync } from "node:child_process";
import { lstatSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { runNode } from "./run-node.ts";

function git(...args: string[]) {
  return execFileSync("git", args, { encoding: "utf8", maxBuffer: 32 * 1024 * 1024 });
}

function changedFiles() {
  const base =
    process.env.OXC_BASE ||
    (git("branch", "--remotes", "--list", "origin/main").trim()
      ? git("merge-base", "origin/main", "HEAD").trim()
      : "HEAD");
  const tracked = git("diff", "--name-only", "--diff-filter=ACMR", "-z", base, "--");
  const added = git("ls-files", "--others", "--exclude-standard", "-z");
  return (tracked + added)
    .split("\0")
    .filter((file) => file && lstatSync(file, { throwIfNoEntry: false })?.isFile())
    .map((file) => `./${file}`);
}

const [tool, ...args] = process.argv.slice(2);
if (tool !== "oxlint" && tool !== "oxfmt") throw new Error("Expected oxlint or oxfmt");
const cli = fileURLToPath(new URL(`bin/${tool}`, import.meta.resolve(`${tool}/package.json`)));

// Put explicit paths first. An option value such as the 2 in --threads 2 must never trigger a repository-wide write.
const first = args.find((arg) => !["--fix", "--write", "--check"].includes(arg));
if (first && !first.startsWith("-")) {
  runNode(cli, ...args);
} else {
  const files = changedFiles();
  if (!files.length) console.log(`${tool}: no changed files`);
  // Keep each command line below Windows' argument limit even for large changes.
  for (let i = 0; i < files.length; i += 100) {
    runNode(cli, "--no-error-on-unmatched-pattern", ...args, ...files.slice(i, i + 100));
  }
}
