import assert from "node:assert/strict";
import { generateKeyPairSync } from "node:crypto";
import { test } from "node:test";
import { desktopPublicKey, developerId, notaryOptions } from "./desktop-signing.ts";
import { publicOf } from "./release-signing.ts";

test("a desktop release requires the update private key and Apple notarization together", () => {
  const { privateKey, publicKey } = generateKeyPairSync("ed25519");
  const signing = privateKey.export({ type: "pkcs8", format: "pem" });
  const pinned = publicOf(publicKey);
  assert.equal(desktopPublicKey(signing, pinned, true), pinned);
  assert.equal(desktopPublicKey(signing, undefined, true), pinned);
  assert.throws(() => desktopPublicKey("", pinned, true), /Missing desktop/);
  assert.throws(() => desktopPublicKey(signing, pinned, false), /notarization/);
  assert.throws(() => desktopPublicKey(signing, "different", true), /mismatch/);
  assert.throws(() => desktopPublicKey(publicKey.export({ type: "spki", format: "pem" }), pinned, true));
  const other = generateKeyPairSync("ec", { namedCurve: "P-256" }).privateKey;
  assert.throws(() => desktopPublicKey(other.export({ type: "pkcs8", format: "pem" }), undefined, true), /Ed25519/);
});

test("notarization uses the temporary profile without passing the Apple ID password to packaging", () => {
  assert.equal(notaryOptions({}), undefined);
  assert.deepEqual(notaryOptions({ OWS_NOTARY_KEYCHAIN: "/tmp/signing", APPLE_PASSWORD: "example" }), [
    "--keychain-profile",
    "ows-release",
    "--keychain",
    "/tmp/signing",
  ]);
  assert.throws(() => notaryOptions({ OWS_NOTARY_KEY: "local.p8" }), /key ID or issuer/);
  assert.deepEqual(notaryOptions({ OWS_NOTARY_KEY: "local.p8", OWS_NOTARY_KEY_ID: "id", OWS_NOTARY_ISSUER: "team" }), [
    "--key",
    "local.p8",
    "--key-id",
    "id",
    "--issuer",
    "team",
  ]);
});

test("macOS signing selects one valid Developer ID Application in the imported keychain", () => {
  const hash = "AB".repeat(20);
  const name = "Developer ID Application: Example (TEAM)";
  const valid = `  1) ${hash} "${name}"`;
  const other = `  2) ${"CD".repeat(20)} "Developer ID Application: Other (TEAM)"`;
  const development = `  3) ${"EF".repeat(20)} "Apple Development: Example (TEAM)"`;
  const listing = [valid, other, development, "     3 valid identities found"].join("\n");
  assert.equal(developerId(valid + "\n" + development), hash);
  assert.equal(developerId(listing, name), hash);
  assert.equal(developerId(listing, hash.toLowerCase()), hash);
  assert.throws(() => developerId(listing), /Expected one/);
  assert.throws(() => developerId(listing, "Unknown"), /Expected one/);
  assert.throws(() => developerId(development), /Expected one/);
  assert.throws(() => developerId("     0 valid identities found"), /Expected one/);
});
