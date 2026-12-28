import assert from "node:assert/strict";
import { createHash, createPublicKey, verify } from "node:crypto";
import { test } from "node:test";
import { setImmediate } from "node:timers/promises";
import { createBusNetwork } from "@open-workspace/server-core/bus";
import { loadDeployment } from "@open-workspace/server-core/config/loader";
import { memoryConfig } from "@open-workspace/server-core/config/memory";
import { sealedSecrets } from "@open-workspace/server-core/config/secrets";
import { createConfiguration } from "@open-workspace/server-core/config/service";
import type { GuardedOutsideTransport } from "@open-workspace/server-core/outside-transport";
import { automaticOfficeLicense } from "./automatic-license.ts";
import { officeLicense, officeLicenseSetting } from "./managed-license.ts";
import type { LicensePair } from "./managed-license.ts";

const start = 1_800_000_000;
const pair = { license: "test-license", licenseKey: "test-license-key" };
const enrollment = {
  ...pair,
  installId: "installation",
  installToken: "installation-token",
  refreshAfter: start + 120,
  notAfter: start + 300,
};
const ok = (value: unknown) => ({ status: 200, body: JSON.stringify(value) });

function fixture(transport: GuardedOutsideTransport) {
  const definitions = [officeLicenseSetting],
    repository = memoryConfig();
  const configuration = createConfiguration({
    definitions,
    deployment: loadDeployment(definitions, {}),
    repository,
    secrets: sealedSecrets(repository, Buffer.alloc(32)),
  });
  const applied: (LicensePair | undefined)[] = [];
  const apply = async (value?: LicensePair) => {
    applied.push(value);
  };
  const check = async (value: LicensePair) => {
    if (value.license === "refused") throw new Error("Invalid license.");
    return 1;
  };
  return { options: { configuration, transport, check, warn() {} }, apply, applied, repository };
}

test("Office enrolls once, restores the sealed grant and signs scheduled refreshes with the same installation key", async (t) => {
  t.mock.timers.enable({ apis: ["Date", "setTimeout"], now: start * 1000 });
  const requests: Parameters<GuardedOutsideTransport>[0][] = [];
  const renewed = {
    license: "renewed",
    licenseKey: "next-key",
    refreshAfter: String(start + 600),
    notAfter: start + 900,
  };
  const { options, apply, applied, repository } = fixture(async (request) => {
    requests.push(request);
    return ok(requests.length === 1 ? enrollment : renewed);
  });
  const first = await automaticOfficeLicense(options);
  await first.start(apply);
  assert.deepEqual(applied, [pair]);
  await first.close();
  const saved = await repository.get("installation", "office-automatic", officeLicenseSetting.key);
  assert.ok(saved?.value && !saved.value.includes(enrollment.installToken));
  assert.equal((await officeLicense(options.configuration, { ...pair, development: true })).source, "development");
  const second = await automaticOfficeLicense(options);
  t.after(() => second.close());
  assert.deepEqual(second.initial, pair);
  await second.start(apply);
  t.mock.timers.tick(119_999);
  await setImmediate();
  assert.equal(requests.length, 1);
  t.mock.timers.tick(1);
  await setImmediate();
  assert.equal(requests.length, 2);
  assert.deepEqual(applied[1], { license: "renewed", licenseKey: "next-key" });
  assert.deepEqual(second.status(), {
    state: "ready",
    lastCheckAt: (start + 120) * 1000,
    nextCheckAt: (start + 600) * 1000,
    expiresAt: (start + 900) * 1000,
  });
  const { installPublicKey, manifest } = JSON.parse(requests[0].body);
  assert.equal(JSON.parse(Buffer.from(manifest.split(".")[1], "base64url").toString()).productId, "open-workspace-sdk");
  assert.deepEqual(Object.keys(installPublicKey.jwk).sort(), ["crv", "kty", "x", "y"]);
  const key = createPublicKey({ key: installPublicKey.jwk, format: "jwk" });
  for (const [i, request] of requests.entries()) {
    const path = "/universer-api/license/derivatives/" + (i === 0 ? "enroll" : "refresh");
    assert.equal(request.url, "https://univer.ai" + path);
    assert.equal(request.headers.Authorization, i === 0 ? undefined : "Bearer " + enrollment.installToken);
    const { proof, ...body } = JSON.parse(request.body);
    if (i === 1) assert.deepEqual(body, { installId: enrollment.installId });
    const canonical = JSON.stringify(body, [
      "alg",
      "crv",
      "installId",
      "installPublicKey",
      "jwk",
      "kty",
      "manifest",
      "x",
      "y",
    ]);
    const hash = createHash("sha256").update(canonical).digest("hex");
    const text = ["POST", path, i ? enrollment.installId : "", start + i * 120, proof.nonce, hash].join("\n");
    assert.ok(
      verify(
        "sha256",
        Buffer.from(text),
        { key, dsaEncoding: "ieee-p1363" },
        Buffer.from(proof.signature, "base64url"),
      ),
    );
  }
});

test("manual checks share an in-flight request, preserve the grant on failure and reschedule after success", async (t) => {
  t.mock.timers.enable({ apis: ["Date", "setTimeout"], now: start * 1000 });
  let requests = 0;
  const { options, apply, applied } = fixture(async () => {
    requests++;
    if (requests === 1) return ok(enrollment);
    if (requests === 2) throw new Error("Offline");
    return ok({ ...enrollment, license: "updated", refreshAfter: start + 900, notAfter: start + 1800 });
  });
  const provider = await automaticOfficeLicense(options);
  t.after(() => provider.close());
  await provider.start(apply);
  t.mock.timers.tick(1000);
  const [first, second] = await Promise.all([provider.refresh(), provider.refresh()]);
  assert.equal(requests, 2);
  assert.deepEqual(first, second);
  assert.equal(first?.state, "retry");
  assert.equal(first?.lastCheckAt, (start + 1) * 1000);
  assert.equal(first?.expiresAt, enrollment.notAfter * 1000);
  assert.deepEqual(applied, [pair]);
  t.mock.timers.tick(60_000);
  await setImmediate();
  assert.equal(requests, 3);
  const result = provider.status();
  assert.equal(result?.state, "ready");
  assert.equal(result?.nextCheckAt, (start + 900) * 1000);
  assert.equal(applied.at(-1)?.license, "updated");
  t.mock.timers.tick(120_000);
  await setImmediate();
  assert.equal(requests, 3);
  provider.stop();
  assert.equal(await provider.refresh(), undefined);
  assert.equal(requests, 3);
});

test("a failed, malformed, expired or SDK-rejected enrollment leaves the bundled license in place", async (t) => {
  t.mock.timers.enable({ apis: ["Date", "setTimeout"], now: start * 1000 });
  for (const response of [
    { status: 503, body: "" },
    ok({ ...enrollment, error: { code: 403 } }),
    ok({ ...enrollment, error: "denied" }),
    ok({ ...enrollment, installToken: "" }),
    ok({ ...enrollment, refreshAfter: "invalid" }),
    ok({ ...enrollment, notAfter: start }),
    ok({ ...enrollment, license: "refused" }),
  ]) {
    const { options, apply, applied, repository } = fixture(async () => response);
    const provider = await automaticOfficeLicense(options);
    await provider.start(apply);
    assert.equal(provider.status()?.state, "retry");
    assert.equal(provider.status()?.nextCheckAt, (start + 60) * 1000);
    assert.deepEqual(applied, []);
    assert.ok(!(await repository.get("installation", "office-automatic", officeLicenseSetting.key)));
    await provider.close();
  }
});

test("failed renewals keep a valid grant, back off, then restore the bundled license without re-enrolling", async (t) => {
  t.mock.timers.enable({ apis: ["Date", "setTimeout"], now: start * 1000 });
  const paths: string[] = [];
  const { options, apply, applied } = fixture(async (request) => {
    paths.push(request.url);
    if (paths.length === 1) return ok(enrollment);
    if (paths.length === 2) throw new Error("Offline");
    if (paths.length === 3) return ok({ ...enrollment, license: "refused" });
    return { status: 401, body: "INSTALL_UNAUTHENTICATED" };
  });
  const provider = await automaticOfficeLicense(options);
  await provider.start(apply);
  for (const seconds of [120, 60]) {
    t.mock.timers.tick(seconds * 1000);
    await setImmediate();
    assert.deepEqual(applied, [pair]);
    assert.equal(provider.status()?.state, "retry");
  }
  t.mock.timers.tick(120_000);
  await setImmediate();
  assert.deepEqual(applied, [pair, undefined]);
  assert.equal(provider.status()?.expiresAt, undefined);
  assert.equal(paths.length, 4);
  assert.ok(paths.slice(1).every((path) => path.endsWith("/refresh")));
  await provider.close();
  t.mock.timers.tick(3_600_000);
  await setImmediate();
  assert.equal(paths.length, 4);
});

test("one Office process enrolls and its peer picks up the same sealed grant", async (t) => {
  t.mock.timers.enable({ apis: ["Date", "setTimeout"], now: start * 1000 });
  const network = createBusNetwork();
  let requests = 0;
  const { options, apply, applied } = fixture(async () => {
    requests++;
    return ok(enrollment);
  });
  const first = await automaticOfficeLicense({ ...options, bus: network.connect() });
  const second = await automaticOfficeLicense({ ...options, bus: network.connect() });
  t.after(() => first.close());
  t.after(() => second.close());
  await Promise.all([first.start(apply), second.start(apply)]);
  await setImmediate();
  assert.equal(requests, 1);
  assert.deepEqual(applied, [pair, pair]);
});

test("an administrator override cancels an outstanding automatic enrollment", async () => {
  let requested = false;
  const { options, apply, applied } = fixture(async () => {
    requested = true;
    await setImmediate();
    return ok(enrollment);
  });
  const provider = await automaticOfficeLicense(options);
  const attempt = provider.start(apply);
  await setImmediate();
  provider.stop();
  assert.ok(requested);
  await attempt;
  assert.deepEqual(applied, []);
  assert.equal(provider.status(), undefined);
  await provider.close();
});
