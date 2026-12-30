import assert from "node:assert/strict";
import { generateKeyPairSync } from "node:crypto";
import { test } from "node:test";
import { desktopPublicKey, developerId } from "./desktop-signing.ts";
import { publicOf } from "./release-signing.ts";

test("a desktop release requires the update private key and Apple notarization together", () => {
  const { privateKey, publicKey } = generateKeyPairSync("ed25519");
  const signing = privateKey.export({ type: "pkcs8", format: "pem" });
  const pinned = publicOf(publicKey);
  assert.equal(desktopPublicKey(signing, pinned, true), pinned);
  assert.equal(desktopPublicKey(signing, undefined, true), pinned);
  assert.throws(() => desktopPublicKey("", pinned, true), /Missing desktop/);
  assert.throws(() => desktopPublicKey(signing, pinned, false), /notary/);
  assert.throws(() => desktopPublicKey(signing, "different", true), /mismatch/);
  assert.throws(() => desktopPublicKey(publicKey.export({ type: "spki", format: "pem" }), pinned, true));
  const other = generateKeyPairSync("ec", { namedCurve: "P-256" }).privateKey;
  assert.throws(() => desktopPublicKey(other.export({ type: "pkcs8", format: "pem" }), undefined, true), /Ed25519/);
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
