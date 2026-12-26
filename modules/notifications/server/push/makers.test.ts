import assert from "node:assert/strict";
import { test } from "node:test";
import type { StoredDevice } from "../repository.ts";
import { createHuawei } from "./makers.ts";
import type { PushMessage, PushSettings } from "./provider.ts";

test("Huawei errors keep the code but never persist provider response credentials", async (t) => {
  const accessToken = "huawei-access-token-that-must-not-be-stored";
  const deviceToken = "huawei-device-token-that-must-not-be-stored";
  const responses = [
    new Response(JSON.stringify({ access_token: accessToken, expires_in: 3600 }), { status: 200 }),
    new Response(JSON.stringify({ code: "80100001", msg: `Invalid token: Bearer ${accessToken}; device=${deviceToken}` }), { status: 400 }),
  ];
  t.mock.method(globalThis, "fetch", async () => responses.shift()!);

  const values: Record<string, string> = {
    "notifications.huawei.appId": "app-id",
    "notifications.huawei.endpoint": "https://push.example.test",
    "notifications.huawei.tokenEndpoint": "https://push.example.test/oauth/token",
  };
  const settings: PushSettings = {
    value: async (key) => values[key],
    secret: async (key) => key === "notifications.huawei.appSecret" ? "app-secret" : undefined,
  };
  const device = { service: "huawei", token: deviceToken, appId: "app-id" } as StoredDevice;
  const message = {
    title: "Call", payload: { kind: "notification" }, urgency: "normal", collapse: "collapse",
    ttlSeconds: 60, thread: "thread", badge: 1,
  } as PushMessage;

  const result = await createHuawei(() => 0).send(device, message, settings);
  assert.equal(result.state, "failed");
  assert.match(result.detail ?? "", /80100001/);
  assert.match(result.detail ?? "", /\[provider response redacted\]/);
  assert.doesNotMatch(result.detail ?? "", /huawei-access-token-that-must-not-be-stored/);
  assert.doesNotMatch(result.detail ?? "", /huawei-device-token-that-must-not-be-stored/);
  assert.doesNotMatch(result.detail ?? "", /Bearer/);
  assert.ok((result.detail?.length ?? 0) <= 200, "provider detail must be bounded");
});
