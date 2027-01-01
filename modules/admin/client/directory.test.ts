import assert from "node:assert/strict";
import { test } from "node:test";
import { CONTEXT_MAX_BYTES } from "@open-workspace/core/surface";
import { directoryForSecretary } from "./directory.ts";

test("Admin keeps precise tab destinations within the conversation budget without reordering the menu", () => {
  const page = {
    path: ["应用", "通知"],
    href: "#/admin/p/notifications.settings",
    modules: ["notifications"],
    keys: Array.from({ length: 600 }, (_, index) => "notifications.setting" + index),
  };
  const tab = {
    path: [...page.path, "移动推送"],
    href: page.href + "/push",
    aliases: "手机推送",
    keys: ["notifications.push.enabled"],
  };
  const other = { path: ["安全", "登录"], href: "#/admin/p/login", keys: ["identity.login"] };
  const rows = [page, tab, other];
  const limit = CONTEXT_MAX_BYTES / 2;
  assert.ok(Buffer.byteLength(JSON.stringify(rows)) > limit);
  // The page keys alone still fit. Putting them first would crowd out the more precise tab.
  assert.ok(
    Buffer.byteLength(JSON.stringify(rows.map((row) => ({ ...row, keys: row === page ? page.keys : undefined })))) <=
      limit,
  );
  const compact = directoryForSecretary(rows)!;
  assert.ok(Buffer.byteLength(JSON.stringify(compact)) <= limit);
  assert.deepEqual(
    compact.map((row) => row.href),
    rows.map((row) => row.href),
  );
  assert.equal(compact[0].keys, undefined);
  assert.deepEqual(compact[1].keys, tab.keys);
  assert.deepEqual(compact[2].keys, other.keys);
  assert.equal(page.keys.length, 600);
});

test("Admin preserves an explicitly managed setting before the generic module form fills the directory", () => {
  const form = {
    href: "#/admin/automation",
    path: ["应用", "流程设置"],
    modules: ["automation"],
    keys: Array.from({ length: 676 }, (_, index) => "automation.setting" + index),
  };
  const connectors = {
    href: "#/admin/p/automation.connectors",
    path: ["连接与集成", "MCP 服务与外部智能体"],
    aliases: "接入外部 MCP 服务器",
    keys: ["automation.peopleAddServers"],
  };
  const compact = directoryForSecretary([form, connectors])!;
  assert.deepEqual(compact[1].keys, connectors.keys);
  assert.equal(compact[0].keys, undefined);
});

test("Admin keeps a small directory intact and declines an oversized menu even after dropping optional links", () => {
  const rows = [{ path: ["应用", "通知"], href: "#/admin/p/notifications.settings" }];
  assert.equal(directoryForSecretary(rows), rows);
  const tabs = Array.from({ length: 400 }, (_, i) => ({ path: ["通知", "标签页"], href: rows[0].href + "/" + i }));
  assert.deepEqual(
    directoryForSecretary([...rows, ...tabs])?.map((row) => row.href),
    [rows[0].href],
  );
  assert.equal(directoryForSecretary(tabs.map((row) => ({ ...row, aliases: "推送" }))), undefined);
});
