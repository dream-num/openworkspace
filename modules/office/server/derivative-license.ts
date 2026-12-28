import { createHash, createPrivateKey, generateKeyPairSync, randomBytes, sign } from "node:crypto";
import type { JsonWebKey } from "node:crypto";
import { readFile } from "node:fs/promises";
import type { GuardedOutsideTransport } from "@open-workspace/server-core/outside-transport";
import type { LicensePair } from "./managed-license.ts";

interface Installation {
  manifestDigest: string;
  installId: string;
  installToken: string;
  privateKey: JsonWebKey;
}

export interface FreeLicense extends Installation, LicensePair {
  // The Univer API uses Unix seconds, including in the signed proof.
  refreshAfter: number;
  notAfter: number;
}

const digest = (value: string) => createHash("sha256").update(value).digest("hex");

export async function productManifest() {
  const manifest = (await readFile(new URL("./manifest.txt", import.meta.url), "utf8")).trim();
  if (!/^[\w-]+\.[\w-]+\.[\w-]+$/.test(manifest)) throw new Error("Invalid Office product manifest.");
  return { manifest, manifestDigest: digest(manifest) };
}

function field(value: unknown): string {
  if (typeof value !== "string" || !value.trim()) throw new Error("Incomplete Office license.");
  return value.trim();
}

function seconds(value: unknown): number {
  if (typeof value === "string" && /^\d+$/.test(value)) value = Number(value);
  if (typeof value !== "number" || !Number.isSafeInteger(value) || value <= 0 || value > 8.64e12) {
    throw new Error("Invalid Office license deadline.");
  }
  return value;
}

function grant(input: { license: unknown; licenseKey: unknown; refreshAfter: unknown; notAfter: unknown }) {
  return {
    license: field(input.license),
    licenseKey: field(input.licenseKey),
    refreshAfter: seconds(input.refreshAfter),
    notAfter: seconds(input.notAfter),
  };
}

export function readFreeLicense(value: string): FreeLicense {
  const cached = JSON.parse(value) as FreeLicense;
  const key = cached.privateKey;
  if (key?.kty !== "EC" || key.crv !== "P-256" || !key.d || !key.x || !key.y)
    throw new Error("Invalid Office installation key.");
  return {
    ...grant(cached),
    manifestDigest: field(cached.manifestDigest),
    privateKey: key,
    installId: field(cached.installId),
    installToken: field(cached.installToken),
  };
}

export async function requestFreeLicense(
  transport: GuardedOutsideTransport,
  product: Awaited<ReturnType<typeof productManifest>>,
  timestamp: number,
  cached?: FreeLicense,
): Promise<FreeLicense> {
  const existing = cached?.manifestDigest === product.manifestDigest ? cached : undefined;
  const key = existing
    ? createPrivateKey({ key: existing.privateKey, format: "jwk" })
    : generateKeyPairSync("ec", { namedCurve: "P-256" }).privateKey;
  const privateKey = key.export({ format: "jwk" });
  const { crv, kty, x, y } = privateKey;
  const path = "/universer-api/license/derivatives/" + (existing ? "refresh" : "enroll");
  // These fixed request shapes are in canonical JSON key order at every level. Only the public coordinates leave the server.
  const body = existing
    ? { installId: existing.installId }
    : {
        installPublicKey: { alg: "ES256", jwk: { crv, kty, x, y } },
        manifest: product.manifest,
      };
  const nonce = randomBytes(16).toString("base64url");
  const message = ["POST", path, existing?.installId ?? "", timestamp, nonce, digest(JSON.stringify(body))].join("\n");
  const signature = sign("sha256", Buffer.from(message), { key, dsaEncoding: "ieee-p1363" }).toString("base64url");
  const headers: Record<string, string> = { "Content-Type": "application/json", Accept: "application/json" };
  if (existing) headers.Authorization = "Bearer " + existing.installToken;
  const response = await transport({
    url: "https://univer.ai" + path,
    method: "POST",
    timeoutMs: 15_000,
    headers,
    body: JSON.stringify({ ...body, proof: { timestamp, nonce, signature } }),
  });
  // Never pass service messages, response bodies or credentials to a logger.
  if (response.status !== 200) throw new Error("Univer license request failed.");
  const result = JSON.parse(response.body);
  if (result.error != null && (typeof result.error !== "object" || Array.isArray(result.error))) {
    throw new Error("Invalid Univer license response.");
  }
  const { code, message: reason } = result.error ?? {};
  if (
    ![undefined, null, 0, 1, "0", "1", "OK", "UNDEFINED"].includes(code) ||
    ![undefined, "", "success", "OK"].includes(reason)
  ) {
    throw new Error("Univer declined the license request.");
  }
  return {
    ...grant(result),
    manifestDigest: product.manifestDigest,
    privateKey,
    installId: existing?.installId ?? field(result.installId),
    installToken: existing?.installToken ?? field(result.installToken),
  };
}
