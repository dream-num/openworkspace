import { createPrivateKey, createPublicKey } from "node:crypto";
import { readFileSync } from "node:fs";
import { publicOf, releaseKey } from "./release-signing.ts";

/** Only the public half of the update identity may leave the release job. */
export function desktopPublicKey(signing: string | undefined, pinned: string | undefined, hasNotary: boolean) {
  if (!signing) throw new Error("Missing desktop signing key");
  const key = createPrivateKey(signing);
  if (key.asymmetricKeyType !== "ed25519") throw new Error("Expected Ed25519");
  const publicKey = publicOf(createPublicKey(key));
  if (pinned && pinned !== publicKey) throw new Error("Desktop release public key mismatch");
  if (!hasNotary) throw new Error("Desktop releases require an Apple notary key, key ID and issuer");
  return publicKey;
}

/** Only consider valid identities in the temporary keychain. Never fall back to the runner's default. */
export function developerId(identities: string, requested?: string) {
  const matches = [];
  for (const line of identities.split("\n")) {
    const match = /^\s*\d+\)\s+([a-f0-9]{40})\s+"(Developer ID Application: .+)"\s*$/i.exec(line);
    if (!match) continue;
    const [, fingerprint, name] = match;
    if (!requested || requested === name || requested.toUpperCase() === fingerprint.toUpperCase()) {
      matches.push(fingerprint);
    }
  }
  if (matches.length !== 1) throw new Error("Expected one valid Developer ID Application identity");
  return matches[0];
}

if (import.meta.main) {
  if (process.argv[2] === "verify") {
    const key = desktopPublicKey(process.env.OWS_RELEASE_SIGNING_KEY, releaseKey(), process.env.HAS_NOTARY === "true");
    console.log(`public=${key}`);
  } else if (process.argv[2] === "identity") {
    console.log(developerId(readFileSync(0, "utf8"), process.env.IDENTITY));
  } else {
    throw new Error("Expected verify or identity");
  }
}
