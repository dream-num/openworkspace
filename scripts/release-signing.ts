import { createPrivateKey, createPublicKey, sign } from "node:crypto";
import type { KeyObject } from "node:crypto";
import { existsSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

/*
 * What a release says of its files, signed with the key every client is built with (DT9): the client's own packages
 * (desktop-package.ts) and the workspace it runs on a person's computer (local-package.ts).
 *
 *   OWS_RELEASE_KEY            the public key, instead of apps/desktop/release.pub
 *   OWS_RELEASE_SIGNING_KEY    the private key, as `desktop-package.ts keys` wrote it
 */
const PUBLIC_KEY = fileURLToPath(new URL("../apps/desktop/release.pub", import.meta.url));

/** Ed25519 keys travel as their 32 bytes in base64: the client checks with nothing else. */
export const publicOf = (key: KeyObject) =>
  Buffer.from(key.export({ format: "jwk" }).x!, "base64url").toString("base64");

/** The public key the clients are built with, or nothing where there is none. */
export function releaseKey() {
  const given = process.env.OWS_RELEASE_KEY ?? (existsSync(PUBLIC_KEY) ? readFileSync(PUBLIC_KEY, "utf8") : "");
  const key = given
    .split("\n")
    .filter((line) => !line.startsWith("#"))
    .join("")
    .trim();
  if (key && Buffer.from(key, "base64").length !== 32) throw new Error("The public key is not one of Ed25519.");
  return key || undefined;
}

/** Writes a manifest and its signature beside the files it describes. Says whether there was a key to sign it with. */
export function writeSigned(folder: string, manifest: string, signature: string, text: string) {
  writeFileSync(join(folder, manifest), text);
  rmSync(join(folder, signature), { force: true });
  const key = process.env.OWS_RELEASE_SIGNING_KEY;
  if (!key) return false;
  const signing = createPrivateKey(key);
  const expected = releaseKey();
  if (expected && expected !== publicOf(createPublicKey(signing)))
    throw new Error("The signing key does not belong to the public key the clients are built with.");
  writeFileSync(join(folder, signature), `${sign(null, Buffer.from(text), signing).toString("base64")}\n`);
  return true;
}
