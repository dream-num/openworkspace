import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

const script = fileURLToPath(new URL("../change-scope.sh", import.meta.url));

function scope(...paths) {
  const result = execFileSync("bash", [script], { encoding: "utf8", input: paths.join("\n") });
  return Object.fromEntries(
    result
      .trim()
      .split("\n")
      .map((line) => line.split("=")),
  );
}

test("documentation and workflows alone keep product jobs idle, including parity-only edits", () => {
  assert.equal(scope("notes with spaces.md", "docs/page.txt", ".github/workflows/ci.yml").code, "false");
  assert.equal(scope("docs/parity/business-plus.md").parity_only, "true");
  const mixed = scope("docs/parity/business-plus.md", "apps/web/src/main.tsx");
  assert.equal(mixed.code, "true");
  assert.equal(mixed.parity_only, undefined);
  assert.equal(mixed.schema, "false");
});

test("both snapshot engines, migrations and the verifier require the PR label check alongside code verification", () => {
  for (const path of [
    "platform/database/schema-snapshot.sqlite.json",
    "platform/database/schema-snapshot.postgres.json",
    "platform/database/src/schema/mail.ts",
    "scripts/migrations.mjs",
    "scripts/schema-snapshot.mjs",
  ]) {
    assert.deepEqual(scope(path, "README.md", "modules/chat/client/Chat.tsx"), { code: "true", schema: "true" });
  }
});
