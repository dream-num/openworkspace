import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { once } from "node:events";
import { cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { PassThrough, Readable } from "node:stream";
import { test } from "node:test";
import { setImmediate as nextTurn } from "node:timers/promises";
import { fetchNativeAsset } from "../../../apps/cli/src/native-download.ts";
import { recorderRelease } from "../../../apps/cli/src/recorder-build.ts";
import { recorderAsset } from "../../../apps/cli/src/recorder-tools.ts";
import { fetchEngines } from "../../../scripts/engines-fetch.mjs";
import { asset, engineRelease, engines, platforms, root } from "../../../scripts/engines.mjs";
import { prepareRelease, publishRelease, releasePlan } from "../../../scripts/publish-native.ts";

function fixture(t) {
  const base = mkdtempSync(join(tmpdir(), "native-releases-"));
  t.after(() => rmSync(base, { recursive: true, force: true }));
  function put(file, value) {
    const path = join(base, file);
    mkdirSync(dirname(path), { recursive: true });
    writeFileSync(path, value);
  }
  return { base, put };
}

test("native releases use distinct tags and collect only the expected binaries and notices", (t) => {
  const recorder = releasePlan("recorder");
  assert.match(recorder.tag, /^recorder-ffmpeg-/);
  assert.equal(recorder.tag, recorderRelease);
  assert.ok(recorder.files.has(recorderAsset));
  assert.equal([...recorder.files.keys()].filter((name) => name.startsWith(recorder.tag)).length, 5);
  assert.ok(recorder.files.has("recorder-build.ts"));
  assert.ok(![...recorder.files.keys()].some((name) => /\.(dylib|dll|so|bz2)$/.test(name)));
  const { base, put } = fixture(t);
  const rust = releasePlan("engines");
  assert.match(rust.tag, /^engines-/);
  const output = join(base, "release");
  assert.throws(() => prepareRelease("engines", base, output), { code: "ENOENT" });
  for (const file of rust.files.values()) put(file, file);
  put("unrelated", "not part of an engine");
  const plan = prepareRelease("engines", base, output);
  assert.ok(!existsSync(join(output, "unrelated")));
  assert.equal(plan.hashes.size, engines().length * (platforms.length + 2) + 1);
  for (const engine of engines())
    for (const platform of platforms) {
      const name = asset(engine, platform);
      assert.equal(plan.hashes.get(name), createHash("sha256").update(name).digest("hex"));
    }
  assert.ok(plan.hashes.has("SHA256SUMS"));
});

test("only a complete verified draft can go public and retries preserve a published tag", (t) => {
  const { base, put } = fixture(t);
  for (const file of releasePlan("engines").files.values()) put(file, file);
  const plan = prepareRelease("engines", base, join(base, "out"));
  const sha = "b".repeat(40);
  let draft,
    assets = [];
  const calls = [];
  const run = (args) => {
    calls.push(args);
    if (args[0] === "api") return JSON.stringify(assets);
    assert.equal(args[2], plan.tag);
    if (args[1] === "view") {
      if (!draft) throw new Error("Release not found");
      return JSON.stringify(draft);
    }
    if (args[1] === "create") {
      assert.ok(args.includes("--draft") && args.includes("--prerelease") && args.includes("--latest=false"));
      draft = { isDraft: true, author: { login: "github-actions[bot]" }, targetCommitish: sha, databaseId: 123 };
    } else if (args[1] === "edit") {
      assert.ok(args.includes("--draft=false") && args.includes("--prerelease") && args.includes("--latest=false"));
      draft.isDraft = false;
    } else assert.equal(args[1], "upload");
    return "";
  };
  assert.throws(() => publishRelease(plan, sha, run), /digest/);
  assert.equal(draft.isDraft, true);
  assert.throws(() => publishRelease(plan, "c".repeat(40), run), /different draft/);
  assets = [...plan.hashes].map(([name, hash]) => ({ name, digest: "sha256:" + hash }));
  assets[0].digest = "sha256:broken";
  assert.throws(() => publishRelease(plan, sha, run), /digest/);
  assets[0].digest = "sha256:" + plan.hashes.get(assets[0].name);
  publishRelease(plan, sha, run);
  assert.equal(draft.isDraft, false);
  calls.length = 0;
  publishRelease(plan, sha, run);
  assert.deepEqual(
    calls.map((args) => args[1]),
    ["view"],
  );
});

test("binary downloads keep making progress past the idle deadline and release their timers", async (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const source = PassThrough();
  let signal;
  const fetcher = async (url, init) => {
    assert.equal(init.redirect, "error");
    signal = init.signal;
    return { ok: true, body: Readable.toWeb(source) };
  };
  const response = await fetchNativeAsset(fetcher, "https://example.com/codec", 60_000, "error");
  const reader = response.body.getReader();
  for (const part of ["one", "two", "three"]) {
    t.mock.timers.tick(45_000);
    source.write(part);
    assert.equal(Buffer.from((await reader.read()).value).toString(), part);
    assert.equal(signal.aborted, false);
  }
  source.end();
  assert.equal((await reader.read()).done, true);
  await nextTurn();
  t.mock.timers.tick(90_000);
  assert.equal(signal.aborted, false);
});

test("the idle timeout also covers a server that never sends headers", async (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const fetcher = async (_url, { signal }) => {
    await once(signal, "abort");
    throw signal.reason;
  };
  const request = fetchNativeAsset(fetcher, "https://example.com/archive", 60_000);
  t.mock.timers.tick(60_000);
  await assert.rejects(request, /stopped making progress/);
});

test("a stalled binary aborts a pending read without accepting the partial body", async (t) => {
  t.mock.timers.enable({ apis: ["setTimeout"] });
  const source = PassThrough();
  const fetcher = async () => ({ ok: true, body: Readable.toWeb(source) });
  const response = await fetchNativeAsset(fetcher, "https://example.com/engine", 15_000);
  const reader = response.body.getReader();
  source.write("partial");
  assert.equal((await reader.read()).done, false);
  const stalled = reader.read();
  t.mock.timers.tick(15_000);
  await assert.rejects(stalled, /stopped making progress/);
  assert.ok(source.destroyed);
});

test("checkout fetches the exact Rust release, skips CI and refreshes on a source-only change", async (t) => {
  const { base, put } = fixture(t);
  for (const file of [
    "scripts/build-engines.mjs",
    "scripts/engine-licenses.mjs",
    "scripts/engines.mjs",
    "scripts/licenses.mjs",
    "LICENSE",
    "engines/search/package.json",
  ]) {
    cpSync(join(root, file), join(base, file));
  }
  put("pnpm-workspace.yaml", "packages:\n  - engines/*\n");
  put("engines/Cargo.lock", "lock\n");
  put("engines/search/src/lib.rs", "fn first() {}\n");
  const tag = engineRelease(base);
  const platform = "linux-x64-gnu";
  const name = asset(engines(base)[0], platform, base);
  const file = join(base, ".data/engines-cache", name);
  const requests = [];
  const options = {
    base,
    platform,
    optional: true,
    env: {},
    async fetcher(url) {
      requests.push(url);
      const current = engineRelease(base);
      if (url === "https://api.github.com/repos/dream-num/openworkspace/releases/tags/" + current) {
        const digest = "sha256:" + createHash("sha256").update(current).digest("hex");
        return Response.json({ assets: [{ name, digest, browser_download_url: "https://example.com/" + name }] });
      }
      assert.equal(url, "https://example.com/" + name);
      return new Response(current);
    },
  };
  await fetchEngines({ ...options, env: { CI: "true" } });
  await fetchEngines({ ...options, env: { npm_config_offline: "true" } });
  assert.equal(requests.length, 0);
  await fetchEngines(options);
  assert.equal(readFileSync(file, "utf8"), tag);
  put("engines/search/src/lib.rs", "fn first() {}\r\n");
  put("engines/target/build/lib.rs", "generated");
  await fetchEngines(options);
  assert.equal(requests.length, 2);
  await fetchEngines({ ...options, env: { CI: "true" } });
  assert.equal(readFileSync(file, "utf8"), tag);
  put("engines/search/src/lib.rs", "fn second() {}\n");
  await fetchEngines({ ...options, env: { npm_config_offline: "true" } });
  assert.equal(existsSync(file), false);
  assert.equal(existsSync(file + ".release"), false);
  assert.equal(requests.length, 2);
  await fetchEngines(options);
  assert.notEqual(engineRelease(base), tag);
  assert.equal(readFileSync(file, "utf8"), engineRelease(base));
  assert.equal(requests.length, 4);
  writeFileSync(file, "corrupt");
  await assert.rejects(
    fetchEngines({
      ...options,
      optional: false,
      fetcher: async (url) =>
        url.startsWith("https://api.github.com/") ? options.fetcher(url) : new Response("wrong"),
    }),
    /invalid checksum/,
  );
  assert.equal(existsSync(file), false);
});
