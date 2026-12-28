import { expect, test } from "@playwright/test";
import { openWorkspaceDatabase } from "../platform/database/src/open.ts";
import { expectContrast } from "./support/contrast.ts";
import { CORE, freshServer, makeAdministrator, skipStarterPack } from "./support/first-run.ts";

/** Builds a minimal uncompressed ZIP archive (method 0) in memory for upload tests. */
function makeStoredZip(entries: { name: string; content: string }[]): Buffer {
  const localParts: Buffer[] = [];
  const centralParts: Buffer[] = [];
  let offset = 0;
  for (const entry of entries) {
    const name = Buffer.from(entry.name, "utf8");
    const data = Buffer.from(entry.content, "utf8");
    const local = Buffer.alloc(30);
    local.writeUInt32LE(0x04034b50, 0);
    local.writeUInt16LE(20, 4);
    local.writeUInt32LE(data.length, 18);
    local.writeUInt32LE(data.length, 22);
    local.writeUInt16LE(name.length, 26);
    localParts.push(local, name, data);
    const central = Buffer.alloc(46);
    central.writeUInt32LE(0x02014b50, 0);
    central.writeUInt16LE(20, 4);
    central.writeUInt16LE(20, 6);
    central.writeUInt32LE(data.length, 20);
    central.writeUInt32LE(data.length, 24);
    central.writeUInt16LE(name.length, 28);
    central.writeUInt32LE(offset, 42);
    centralParts.push(central, name);
    offset += local.length + name.length + data.length;
  }
  const centralDir = Buffer.concat(centralParts);
  const eocd = Buffer.alloc(22);
  eocd.writeUInt32LE(0x06054b50, 0);
  eocd.writeUInt16LE(entries.length, 8);
  eocd.writeUInt16LE(entries.length, 10);
  eocd.writeUInt32LE(centralDir.length, 12);
  eocd.writeUInt32LE(offset, 16);
  return Buffer.concat([...localParts, centralDir, eocd]);
}

test("a deployment administrator reads the Office node report and verifies a license upload", async ({
  page,
}, info) => {
  const server = await freshServer(CORE + ",files,drive,exchange,office");
  const db = await openWorkspaceDatabase(server.databaseUrl ? "postgres" : "sqlite", {
    directory: server.data,
    url: server.databaseUrl,
  });
  try {
    await page.goto(server.link);
    await makeAdministrator(page);
    await skipStarterPack(page);
    await page.getByRole("button", { name: "Open the workspace" }).click();
    await expect.poll(() => db.accounts.hasAdministratorSignIn()).toBe(true);
    await expect
      .poll(async () =>
        Boolean(
          (await (await page.request.get(server.origin + "/workspace-api/session")).json()).principal?.workspace?.id,
        ),
      )
      .toBe(true);
    await page.goto(server.origin + "/#/admin/p/exchange.settings");
    const section = page.getByRole("region", { name: "Upload a multi-node license" });
    const table = page.getByRole("table", { name: "Office machines" });
    const license = page.getByRole("region", { name: "Office server license" });
    await expect(license).toContainText("127.0.0.1");
    for (const address of ["192.*", "172.*", "10.*", "localhost", "127.*"])
      await expect(license).toContainText(address);
    await expect(license).toContainText("License expires");
    await expect(license).toContainText("Automatic licensing is inactive");
    await expect(license.getByRole("button", { name: "Check for license updates" })).toHaveCount(0);
    await expect(page.getByRole("region", { name: "Office import and export" })).toContainText("No service detected");
    await expect(table).toBeHidden();
    await page.getByText("Advanced settings", { exact: true }).click();
    await expect(table).toContainText("Bundled development license");
    await expect(table).toContainText("One machine");
    await expect(page.getByRole("heading", { name: "Office server license", exact: true })).toHaveCount(1);
    const upload = section.getByLabel("Univer license file (.zip or .json)");
    await expect(section.getByRole("button", { name: "Verify and save license" })).toBeDisabled();
    const chooser = page.waitForEvent("filechooser");
    await section.getByRole("button", { name: "Choose license file" }).click();
    await (
      await chooser
    ).setFiles({
      name: "office.json",
      mimeType: "application/json",
      buffer: Buffer.from(JSON.stringify({ license: "sample-invalid", licenseKey: "browser-sample-private" })),
    });
    await expect(section).toContainText("office.json");
    await section.getByRole("button", { name: "Verify and save license" }).click();
    await expect(section.getByRole("alert")).toContainText("Univer did not accept this license pair");
    await expect(upload).toHaveValue("");
    await expect(page.locator("body")).not.toContainText("browser-sample-private");
    await upload.setInputFiles({
      name: "license-univer.zip",
      mimeType: "application/zip",
      buffer: makeStoredZip([
        { name: "license.txt", content: "zip-sample-invalid" },
        { name: "licenseKey.txt", content: "zip-sample-private" },
      ]),
    });
    await section.getByRole("button", { name: "Verify and save license" }).click();
    await expect(section.getByRole("alert")).toContainText("Univer did not accept this license pair");
    await expect(upload).toHaveValue("");
    await expect(page.locator("body")).not.toContainText("zip-sample-private");
    await page.getByRole("button", { name: "Refresh node reports" }).click();
    await expect(section.getByRole("alert")).toHaveCount(0);
    await expect(table).toContainText("Bundled development license");
    await section.scrollIntoViewIfNeeded();
    await page.screenshot({ path: info.outputPath("office-license-admin.png") });
  } finally {
    await db.close();
    await server.stop();
  }
});

test("Univer Office settings explain automatic renewal and retries in both languages", async ({ page }, info) => {
  const server = await freshServer(CORE + ",files,drive,exchange,office", "off", { WORKSPACE_AUTH: "local" });
  try {
    let state: "online" | "waiting" | "offline" | "host" | "expired" | "error" = "online";
    let checks = 0;
    let failCheck = false;
    await page.route("**/workspace-api/capabilities/exchange.license.refresh", async (route) => {
      expect(route.request().method()).toBe("POST");
      checks++;
      if (failCheck) return route.fulfill({ status: 503, json: {} });
      await route.fulfill({ json: { state: "ready", lastCheckAt: Date.now() } });
    });
    await page.route("**/workspace-api/capabilities/exchange.license.status", async (route) => {
      if (state === "error") return route.fulfill({ status: 503, json: {} });
      const retry = state === "offline";
      const response = await route.fetch();
      const report = await response.json();
      const main = report.machines[0];
      report.editorSource = main.running.source = state === "host" ? "host" : "automatic";
      if (state === "expired") main.running.licenseStatus = "expired";
      main.roles.push("worker");
      main.running.mode = "refused";
      main.running.nodesLimit = 1;
      report.machines.push({
        id: "exchange",
        name: "converter-01",
        roles: ["exchange"],
        reachable: !retry,
        running: retry || state === "waiting" ? undefined : main.running,
      });
      report.automatic = {
        state: retry ? "retry" : "ready",
        lastCheckAt: Date.now() - 60_000,
        nextCheckAt: Date.now() + 3_600_000,
        expiresAt: Date.now() + 86_400_000,
      };
      await route.fulfill({ response, json: report });
    });
    for (const [pack, source, expiry, scheduled, failed, refresh] of [
      [
        "google",
        "Free license from Univer",
        "Free license expires",
        "Next renewal check",
        "Office will retry",
        "Refresh node reports",
      ],
      ["slack", "Univer 免费许可证", "免费许可证将于", "下次续期检查时间", "免费许可证更新失败", "刷新节点状态"],
    ]) {
      state = "online";
      if (pack === "slack") {
        const api = server.origin + "/workspace-api/capabilities/localization.preferences.";
        const view = await (await page.request.post(api + "get", { data: {} })).json();
        const response = await page.request.post(api + "update", {
          data: {
            changes: {
              uiLocale: { value: "zh-CN", expectedVersion: view.preferences.uiLocale.version },
              formatLocale: { value: "zh-CN", expectedVersion: view.preferences.formatLocale.version },
            },
          },
        });
        expect(response.ok()).toBeTruthy();
      }
      await page.goto(server.origin + "/?pack=" + pack + "#/admin/p/exchange.settings");
      const region = page.locator('section[aria-labelledby="office-license"]');
      const status = region.locator('[aria-live="polite"]');
      await expect(status).toContainText(source);
      const advanced = page.locator(".odm-advanced");
      const summary = advanced.locator("summary");
      await expect(summary).toHaveText(pack === "google" ? "Advanced settings" : "高级设置");
      await expect(advanced).not.toHaveAttribute("open");
      await summary.click();
      await expect(advanced.getByRole("table").filter({ hasText: source })).toBeVisible();
      for (const address of ["localhost", "127.*", "10.*", "172.*", "192.*"])
        await expect(region).toContainText(address);
      const exchange = page.locator('section[aria-labelledby="office-exchange"]');
      const collaboration = page.locator('section[aria-labelledby="office-admin-collaboration"]');
      await expect(collaboration).toContainText(
        pack === "google" ? "1 collaboration server online" : "1 台协作服务器在线",
      );
      await expect(collaboration).toContainText(pack === "google" ? "One machine" : "单台服务器");
      await expect(exchange).toContainText(pack === "google" ? "Dedicated server online" : "专用服务器在线");
      await expect(exchange).toContainText("converter-01");
      await expect(page.locator("tr").filter({ hasText: "converter-01" })).not.toContainText(
        pack === "google" ? "One machine" : "单台服务器",
      );
      await summary.click();
      await expect(page.locator("#office-admin-collaboration + p")).toContainText(
        pack === "google" ? "LAN address" : "局域网地址",
      );
      await expect(
        page.getByRole("button", { name: pack === "google" ? "Choose license file" : "选择许可证文件" }),
      ).toBeEnabled();
      await expect(status).toContainText(source);
      await expect(status).toContainText(pack === "google" ? "Valid" : "有效");
      await expect(status).toContainText(expiry);
      await expect(status).toContainText(scheduled);
      const button = page.getByRole("button", { name: refresh });
      const manual = region.getByRole("button", {
        name: pack === "google" ? "Check for license updates" : "检查许可证更新",
      });
      await expect(status).toContainText(pack === "google" ? "Last checked" : "上次检查时间");
      await expect(page.getByText(pack === "google" ? /Status last refreshed/ : /状态刷新于/)).toBeVisible();
      const before = checks;
      await button.click();
      await expect(manual).toBeEnabled();
      expect(checks).toBe(before);
      await manual.click();
      await expect(region.getByRole("status")).toContainText(
        pack === "google" ? "License check complete" : "已完成许可证检查",
      );
      expect(checks).toBe(before + 1);
      failCheck = true;
      await manual.click();
      await expect(region.getByRole("alert")).toContainText(
        pack === "google" ? "Couldn’t request" : "无法发起许可证检查",
      );
      failCheck = false;
      await button.click();
      await expect(region.getByRole("alert")).toHaveCount(0);
      await page.setViewportSize({ width: 1440, height: 900 });
      await page.evaluate(() => {
        document.documentElement.dataset.theme = "light";
      });
      await page.locator("h1").first().scrollIntoViewIfNeeded();
      await page.screenshot({ path: info.outputPath("license-update-" + pack + ".png") });
      for (const width of [1440, 390]) {
        await page.setViewportSize({ width, height: 900 });
        for (const theme of ["light", "dark"]) {
          await page.evaluate((theme) => {
            document.documentElement.dataset.theme = theme;
          }, theme);
          await summary.hover();
          await expectContrast(summary);
          await manual.hover();
          await expectContrast(manual);
          await button.hover();
          await expectContrast(button);
          await expectContrast(status);
          await expectContrast(exchange.locator(".ad-status"));
          expect(await exchange.evaluate((element) => element.scrollWidth <= element.clientWidth + 1)).toBe(true);
          expect(await status.evaluate((element) => element.scrollWidth <= element.clientWidth + 1)).toBe(true);
        }
      }
      state = "waiting";
      await button.click();
      await expect(exchange).toContainText(
        pack === "google" ? "Waiting for a status report" : "等待专用服务器上报状态",
      );
      await expect(exchange).not.toContainText(pack === "google" ? "remove it" : "移除");
      state = "offline";
      await button.click();
      await expect(exchange).toContainText(pack === "google" ? "Dedicated server unavailable" : "专用服务器暂不可用");
      await expect(exchange).toContainText(
        pack === "google" ? "Imports and exports will wait" : "导入导出任务会等待处理",
      );
      await expect(status).toContainText(failed);
      await expect(status).toContainText(expiry);
      await expect(status).not.toContainText(scheduled);
      await region.screenshot({ path: info.outputPath("renewal-" + pack + ".png") });
      state = "host";
      await button.click();
      await expect(status).toContainText(pack === "google" ? "Host-managed license" : "主机配置的许可证");
      await expect(region).toContainText("192.*");
      await expect(status).not.toContainText("192.*");
      await expect(status).not.toContainText(expiry);
      await expect(manual).toHaveCount(0);
      state = "expired";
      await button.click();
      await expect(status).toContainText(pack === "google" ? "has expired" : "许可证已过期");
      await expect(status).not.toContainText(expiry);
      await expect(region).toContainText("192.*");
      await expect(status).not.toContainText("192.*");
      await expect(exchange.locator(".ad-status")).toHaveClass(/refused/);
      state = "error";
      await button.click();
      await expect(page.getByRole("alert")).toContainText(
        pack === "google" ? "Couldn’t check Office" : "暂时无法获取 Office",
      );
      await expect(exchange).toBeHidden();
      state = "online";
      await button.click();
      await expect(status).toContainText(scheduled);
    }
  } finally {
    await server.stop();
  }
});
