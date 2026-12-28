import assert from "node:assert/strict";
import { test } from "node:test";
import { startAddresses } from "./start-addresses.ts";

const local = {
  launcher: "ows",
  host: "127.0.0.1",
  url: "http://localhost:3099",
  auth: "accounts",
  suggestion: { ip: "192.168.0.9", enrolled: false },
} as const;

test("ows shows how to enable LAN collaboration and reuses an enrolled address", () => {
  const first = startAddresses(local).join("\n");
  assert.ok(first.includes("Local:      http://localhost:3099"));
  assert.ok(first.includes("ows https init --ip 192.168.0.9"));
  assert.ok(first.includes("ows start --lan-https"));
  assert.ok(!first.includes("://192.168.0.9"));
  const enrolled = startAddresses({ ...local, suggestion: { ip: "10.1.2.3", enrolled: true } }).join("\n");
  assert.ok(enrolled.includes("Use ows start --lan-https for LAN collaboration (10.1.2.3)"));
  assert.ok(!enrolled.includes("https init"));
  const shared = startAddresses({ ...local, url: "https://10.1.2.3:3099", https: true });
  assert.deepEqual(shared, ["  Network:    https://10.1.2.3:3099  (LAN collaboration)"]);
});

test("ows distinguishes a private listener from a configured origin or single-user installation", () => {
  assert.deepEqual(startAddresses({ ...local, host: "0.0.0.0", url: "http://172.16.1.5:3020" }), [
    "  Network:    http://172.16.1.5:3020  (LAN collaboration)",
  ]);
  for (const url of ["https://work.example.org", "http://192.0.2.1", "http://172.32.0.3"]) {
    assert.deepEqual(startAddresses({ ...local, host: "0.0.0.0", url }), ["  URL:        " + url]);
  }
  for (const options of [{ auth: "local" }, { auth: "oidc" }, { collaboration: false }]) {
    assert.deepEqual(startAddresses({ ...local, ...options }), ["  Local:      http://localhost:3099"]);
  }
  assert.match(startAddresses({ ...local, suggestion: { enrolled: false } }).join("\n"), /No private IPv4/);
});
