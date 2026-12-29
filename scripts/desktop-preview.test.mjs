import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { generateKeyPairSync, verify } from "node:crypto";
import { mkdtempSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { brotliCompressSync, gunzipSync } from "node:zlib";
import { publicOf } from "./release-signing.ts";

test("the desktop preview release signs only reachable viewer assets and separates optional languages", (t) => {
  const dir = mkdtempSync(join(tmpdir(), "desktop-preview-"));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  const viewer = join(dir, "viewer");
  mkdirSync(join(viewer, ".vite"), { recursive: true });
  mkdirSync(join(viewer, "assets"));
  const files = [
    "index.html",
    "assets/main.js",
    "assets/main.css",
    "assets/zh-CN-ui.js",
    "assets/ja-JP-ui.js",
    "assets/zh-HK-ui.js",
    "assets/zh-TW-ui.js",
  ];
  for (const file of files) writeFileSync(join(viewer, file), file);
  writeFileSync(
    join(viewer, ".vite/manifest.json"),
    JSON.stringify({
      "index.html": { file: files[1], css: [files[2]], imports: ["builtIn"], dynamicImports: ["optional", "hongKong"] },
      builtIn: { file: files[3], imports: ["index.html"] },
      optional: { file: files[4] },
      hongKong: { file: files[5], imports: ["taiwan"] },
      taiwan: { file: files[6] },
      gallery: { file: "assets/unused.js" },
    }),
  );
  writeFileSync(join(dir, "import-linux-x86_64.br"), brotliCompressSync("fixture"));
  const { publicKey, privateKey } = generateKeyPairSync("ed25519");
  execFileSync(process.execPath, ["scripts/desktop-preview.ts", "test-manifest", dir, viewer], {
    env: {
      ...process.env,
      OWS_RELEASE_KEY: publicOf(publicKey),
      OWS_RELEASE_SIGNING_KEY: privateKey.export({ type: "pkcs8", format: "pem" }),
    },
  });
  const text = readFileSync(join(dir, "converter.json"));
  const signature = readFileSync(join(dir, "converter.json.sig"), "utf8");
  assert.ok(verify(null, text, publicKey, Buffer.from(signature, "base64")));
  const release = JSON.parse(text);
  assert.equal(release.protocol, 1);
  assert.equal(release.version, release.editorVersion);
  assert.equal(release.packages[0].executableSize, 7);
  function unpack(asset) {
    const bytes = readFileSync(join(dir, asset.name));
    assert.equal(bytes.length, asset.size);
    const entries = [];
    for (let at = 0; at < bytes.length;) {
      const name = bytes.readUInt16LE(at);
      const size = bytes.readUInt32LE(at + 2);
      at += 6;
      const path = bytes.toString("utf8", at, at + name);
      at += name;
      assert.equal(gunzipSync(bytes.subarray(at, at + size)).toString(), path);
      entries.push(path);
      at += size;
    }
    return entries;
  }
  assert.deepEqual(unpack(release.viewer), files.slice(0, 4).toSorted());
  assert.deepEqual(unpack(release.languages["ja-JP"]), [files[4]]);
  assert.deepEqual(release.languages["zh-HK"], release.languages["zh-TW"]);
  assert.deepEqual(unpack(release.languages["zh-HK"]), files.slice(5));
});
