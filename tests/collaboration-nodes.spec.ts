import { expect, test } from "@playwright/test";

/*
 * Collaboration on several machines in Admin (N4; docs/design/cluster.md, section 6). The test server runs alone with
 * the bus in memory, so Admin › Apps › Univer Office settings says collaboration runs on one machine and needs
 * nothing more, with what the Univer license allows, and draws the module's own settings under it. Several machines
 * sharing sessions through the bus, refused sessions while it is down (CL-06) and a machine stopped while people edit
 * (CL-01) are apps/api/src/collaboration-nodes.test.ts's, on both databases.
 */

test("Admin › Apps › Univer Office settings says how collaboration runs across machines, above the module's settings", async ({
  page,
}) => {
  await page.goto("/#/admin/p/exchange.settings");
  await expect(page.getByRole("heading", { name: "Univer Office settings", exact: true, level: 1 })).toBeVisible();
  const row = page.getByRole("region", { name: "Collaboration servers" });
  await expect(row).toContainText("One machine");
  await expect(row).toContainText("first obtain a license that covers the LAN address");
  await expect(row).toContainText("A multi-node license is only needed for multiple collaboration servers.");
  await expect(row).toContainText(/The Univer license (allows \d+ nodes?|sets no limit on nodes)\./);
  const exchange = page.getByRole("region", { name: "Office import and export", exact: true });
  await expect(exchange).toContainText("Handled in the background");
  await expect(exchange).toContainText("create a join token for exchange");
  // The license uploader accepts Univer's official ZIP archive (license.txt + licenseKey.txt) as well as JSON.
  const upload = page.locator('input[type="file"][name="license"]');
  await expect(upload).toHaveAttribute("accept", /\.zip/);
  await expect(upload).toHaveAttribute("accept", /\.json/);
  // Signed-in browsers can resolve the active browser license token without ever receiving licenseKey.
  const runtimeLicense = await page.evaluate(async () => {
    const response = await fetch("/workspace-api/office/license", { credentials: "include", cache: "no-store" });
    return { status: response.status, body: await response.json() };
  });
  expect(runtimeLicense.status).toBe(200);
  expect(typeof runtimeLicense.body.license).toBe("string");
  expect(runtimeLicense.body.license.length).toBeGreaterThan(20);
  expect("licenseKey" in runtimeLicense.body).toBe(false);
  const advanced = page.locator("summary").filter({ hasText: "Advanced settings" });
  await expect(advanced).toBeVisible();
  const runtime = page.getByText("Where documents are worked on", { exact: true });
  await expect(runtime).toBeHidden();
  await advanced.press("Enter");
  await expect(
    page
      .locator(".ad-setting")
      .filter({ has: page.getByRole("heading", { name: "Where documents are worked on", exact: true }) }),
  ).toBeVisible();

  // The console lists the module once, under its page's name.
  await page.goto("/#/admin");
  await expect(
    page
      .getByRole("navigation", { name: "Admin" })
      .getByRole("link", { name: "Univer Office settings", exact: true, includeHidden: true }),
  ).toHaveCount(1);
});
