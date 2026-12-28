import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

const read = (path) => readFileSync(fileURLToPath(new URL(path, import.meta.url)), "utf8");

test("the recorder image downloads the OpenH264 module and license pinned by the host installer", () => {
  const image = read("../services/recorder/Dockerfile");
  const installer = read("../apps/cli/src/recorder-build.ts");
  const digests = image.match(/\b[0-9a-f]{64}\b/g) ?? [];
  assert.equal(digests.length, 3, "the image pins both Linux modules and the license");
  for (const digest of digests) {
    assert.ok(installer.includes(digest), `the image digest ${digest} is not in apps/cli/src/recorder-build.ts`);
  }
  for (const module of ["libopenh264-2.7.0-linux64.8.so", "libopenh264-2.7.0-linux-arm64.8.so"]) {
    assert.ok(image.includes(module) && installer.includes(module), `${module} is missing from the image or installer`);
  }
});
