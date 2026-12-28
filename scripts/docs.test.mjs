import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { copyFileSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

// Exercise the checkout-only entry point in a disposable repository.
function fixture(context) {
  const cwd = mkdtempSync(join(tmpdir(), "workspace-docs-"));
  context.after(() => rmSync(cwd, { recursive: true, force: true }));
  const env = { ...process.env, PR_BASE_SHA: "", GIT_CONFIG_NOSYSTEM: "1", GIT_CONFIG_GLOBAL: "/dev/null" };
  for (const key of ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_COMMON_DIR"]) delete env[key];
  const git = (...args) => execFileSync("git", args, { cwd, env, encoding: "utf8" }).trim();
  const write = (path, text) => {
    mkdirSync(join(cwd, dirname(path)), { recursive: true });
    writeFileSync(join(cwd, path), text);
  };
  mkdirSync(join(cwd, "scripts"));
  for (const name of ["docs.mjs", "docs-review.ts"]) {
    copyFileSync(join(dirname(fileURLToPath(import.meta.url)), name), join(cwd, "scripts", name));
  }
  const check = (...args) => {
    const result = spawnSync(process.execPath, ["scripts/docs.mjs", ...args], { cwd, env, encoding: "utf8" });
    return { status: result.status, output: result.stdout + result.stderr };
  };
  git("init", "-q", "-b", "main");
  git("config", "user.name", "Documentation tests");
  git("config", "user.email", "docs@example.test");
  const index = "| [0001](decisions/0001-old.md) | Original choice |\n";
  write("docs/README.md", index);
  write("docs/decisions/0001-old.md", "# 0001 Old record\n\nEarlier format\n");
  git("add", ".");
  git("commit", "-qm", "Initial documentation");
  return { check, write, git, env, index };
}

test("local links resolve across directories, repeated headings and code examples", (context) => {
  const { check, write } = fixture(context);
  write("services/README.md", "## The `new` API (v2)\n## The new API (v2)\n[again](#the-new-api-v2-1)\n");
  write(
    "tests/guide.md",
    [
      "[API](../services/README.md#the-new-api-v2)",
      "~~~md",
      "[example](absent.md)",
      "~~~",
      "`[inline](absent.md)`",
      "[external](https://example.org)",
      "[ref]: ../docs/README.md",
    ].join("\n"),
  );
  assert.equal(check().status, 0);
  write("services/README.md", "# Changed heading\n");
  assert.match(check().output, /tests\/guide.md:1: missing Markdown section/);
  write("tests/guide.md", "[local](absent.md)\n[bad](%zz)");
  const result = check();
  assert.equal(result.status, 1);
  assert.match(result.output, /missing local link target/);
  assert.match(result.output, /invalid link encoding/);
});

test("each new decision needs a unique number, a matching heading and a single index row", (context) => {
  const { check, write, index } = fixture(context);
  write("docs/decisions/0001-another.md", "# 0010 Another\n\nDate: 2026-02-28. Status: proposed.");
  write("docs/README.md", index + index + "| [0010](decisions/0001-old.md) | Label |\n");
  const { output, status } = check();
  assert.equal(status, 1);
  for (const problem of [
    "duplicate decision number",
    "decision heading",
    "missing from docs/README.md",
    "duplicate decision index",
    "decision link number",
  ])
    assert.ok(output.includes(problem), output);
});

test("a committed decision is checked against the PR base while an earlier format stays valid", (context) => {
  const { check, write, git, env, index } = fixture(context);
  env.PR_BASE_SHA = git("rev-parse", "HEAD");
  write("docs/README.md", index + "| [0002](decisions/0002-next.md) | Next |\n");
  const file = "docs/decisions/0002-next.md";
  write(file, "# 0002 Next\n\nDate: 2026-02-29. Status: implemented.");
  git("add", "docs");
  git("commit", "-qm", "Add record");
  const invalid = check();
  assert.equal(invalid.status, 1);
  assert.match(invalid.output, /valid decision date/);
  assert.match(invalid.output, /decision status/);
  write(file, "# 0002 Next\n\nDate: 2026-02-28. Status: superseded.");
  assert.match(check().output, /link the superseding decision/);
  write(file, "# 0002 Next\n\nDate: 2026-02-28. Status: accepted.");
  assert.equal(check().status, 0);
});

test("review prompts apply only to new lines and do not reject a document", (context) => {
  const { check, write, git } = fixture(context);
  write("README.md", "The owner asked about a choice.\n");
  git("add", "README.md");
  git("commit", "-qm", "Existing wording");
  write("README.md", "The owner asked about a choice.\nA vendor will add an option.\n");
  const result = check();
  assert.equal(result.status, 0);
  assert.match(result.output, /Review README.md:2:/);
  assert.doesNotMatch(result.output, /Review README.md:1:/);
});

test("publication checks keep paths with spaces and ignore patch headers in Markdown", (context) => {
  const { check, write, git } = fixture(context);
  const files = ["guide.md", "release notes.md"];
  for (const file of files) write(file, "# Guide\n\nExisting line\n");
  git("add", ...files);
  git("commit", "-qm", "Add guides");
  for (const file of files) {
    write(file, "# Guide\n++ b/example.md\n\nExisting line\n/Users/fixture/file\n");
  }
  git("add", ...files);
  for (const result of [check(), check("--staged")]) {
    assert.equal(result.status, 1);
    for (const file of files) {
      assert.ok(result.output.includes(`${file}:5: personal home directory`), result.output);
    }
  }
});

test("older records can be partially superseded only by another decision on the status line", (context) => {
  const { check, write, index } = fixture(context);
  write("docs/README.md", index + "| [0002](decisions/0002-next.md) | Next |\n");
  write("docs/decisions/0002-next.md", "# 0002 Next\n\nDate: 2026-12-11. Status: accepted.");
  const original = "docs/decisions/0001-old.md";
  const header = "# 0001 Old record\n\nStatus: superseded for storage";
  write(original, header + ".\n\nSee [0002](0002-next.md).");
  assert.match(check().output, /link the superseding decision/);
  write(original, header + " by [0001](0001-old.md).");
  assert.match(check().output, /link the superseding decision/);
  write(original, header + " by [0002](0002-next.md).");
  assert.equal(check().status, 0);
});

test("staged links require the file and directory to be included in the commit", (context) => {
  const { check, write, git } = fixture(context);
  write("README.md", "[example](examples/guide.txt) in [examples](examples/)\n");
  write("examples/guide.txt", "Short example\n");
  git("add", "README.md");
  assert.equal(check().status, 0);
  assert.match(check("--staged").output, /missing local link target/);
  git("add", "examples");
  assert.equal(check("--staged").status, 0);
});

test("staged examples are checked even when the working copy is clean, without printing values", (context) => {
  const { check, write, git } = fixture(context);
  const placeholder = "fixture".repeat(6);
  write("README.md", ["~~~", "API_KEY=" + placeholder, "/Users/" + placeholder + "/file", "~~~"].join("\n"));
  git("add", "README.md");
  write("README.md", "Set `API_KEY` in the deployment environment.\n");
  assert.equal(check().status, 0);
  const staged = check("--staged");
  assert.equal(staged.status, 1);
  assert.match(staged.output, /possible credential/);
  assert.match(staged.output, /personal home directory/);
  assert.ok(!staged.output.includes(placeholder));
});

test("source, fixtures and workflows get publication checks without Markdown link checks", (context) => {
  const { check, write, git, env } = fixture(context);
  const file = "client/widget.tsx";
  const original = "// The " + "owner asked about the layout.\n";
  write(file, original);
  git("add", file);
  git("commit", "-qm", "Existing source");
  env.PR_BASE_SHA = git("rev-parse", "HEAD");
  write(file, original + "// Owner " + "Decision A1\nconst text = '[item](missing)';\n");
  write("scripts/test.mjs", "const email = 'fixture@" + "sample.tld';\n");
  write("config/benchmark.json", JSON.stringify({ note: "wp/" + "sample merged with main" }));
  write(".github/workflows/ci.yml", "# A vendor " + "will add support\n");
  write("service/src/main.rs", "// Required by " + "regional law\n");
  write("client/messages.zh-CN.ts", "// \u6cd5\u89c4\u5f3a\u5236\u8981\u6c42\n");
  git("add", ".");
  git("commit", "-qm", "Update source and workflow");
  const result = check();
  assert.equal(result.status, 0);
  assert.doesNotMatch(result.output, /widget.tsx:1:|sample\.tld|Decision A1|missing local link/);
  for (const location of [
    file + ":2",
    "scripts/test.mjs:1",
    "config/benchmark.json:1",
    ".github/workflows/ci.yml:1",
    "service/src/main.rs:1",
    "client/messages.zh-CN.ts:1",
  ]) {
    assert.ok(result.output.includes("Review " + location + ":"), result.output);
  }
});

test("staged workflow settings and untracked examples are checked without exposing the values", (context) => {
  const { check, write, git } = fixture(context);
  const placeholder = "fixture".repeat(6);
  const workflow = ".github/workflows/release.yml";
  write(workflow, "env:\n  VITE_UNIVER_LICENSE: " + placeholder);
  git("add", workflow);
  write(workflow, "env:\n  VITE_UNIVER_LICENSE: ${{ secrets.VITE_UNIVER_LICENSE }}");
  write(".env.example", "WORKSPACE_DATA=/Users/" + placeholder + "/data");
  const staged = check("--staged");
  const local = check();
  assert.equal(staged.status, 1);
  assert.match(staged.output, /release.yml:2: possible credential/);
  assert.doesNotMatch(staged.output, /personal home directory/);
  assert.equal(local.status, 1);
  assert.match(local.output, /\.env.example:1: personal home directory/);
  assert.doesNotMatch(local.output, /possible credential/);
  for (const { output } of [staged, local]) assert.ok(!output.includes(placeholder));
});

test("product owners, synthetic identities and an unfinished acceptance are valid", (context) => {
  const { check, write } = fixture(context);
  write("src/user.test.ts", "// The file owner grants access to mira@example.test and sam@example.org.\n");
  const row = (status) => "| BP23 | Mail | " + status + " (external acceptance pending) |";
  write("docs/roadmap.md", row("in progress"));
  const valid = check();
  assert.equal(valid.status, 0);
  assert.doesNotMatch(valid.output, /Review /);
  for (const description of [
    "external acceptance pending",
    "pending external acceptance",
    "awaiting owner acceptance",
  ]) {
    write("docs/roadmap.md", row("done").replace("external acceptance pending", description));
    const invalid = check();
    assert.equal(invalid.status, 1);
    assert.match(invalid.output, /keep the package in progress/);
  }
});

test("Git failure diagnostics omit captured output and arguments", (context) => {
  const { check, env } = fixture(context);
  env.PR_BASE_SHA = "unavailable-private-fixture";
  const result = check();
  assert.equal(result.status, 1);
  assert.match(result.output, /could not read git ls-tree output/);
  assert.ok(!result.output.includes(env.PR_BASE_SHA));
});
