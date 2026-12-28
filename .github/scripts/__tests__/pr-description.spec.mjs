import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

test("PR edits check publication without copying private text to the log", (t) => {
  const dir = mkdtempSync(join(tmpdir(), "pr-description-"));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  const event = join(dir, "event.json");
  function check(title, body) {
    writeFileSync(event, JSON.stringify({ pull_request: { title, body } }));
    return spawnSync(process.execPath, [fileURLToPath(new URL("../pr-description.mjs", import.meta.url))], {
      encoding: "utf8",
      env: { ...process.env, GITHUB_EVENT_PATH: event },
    });
  }
  const title = "ci(checks): review publication";
  assert.equal(check(title, null).status, 0);
  assert.equal(check("Missing type", "").status, 1);
  const result = check(title, ["", "home", "synthetic-user", "private-note"].join("/"));
  assert.equal(result.status, 1);
  assert.match(result.stderr, /body, line 1/);
  assert.doesNotMatch(result.stderr, /private-note/);
});
