import { expect, test, type Locator, type Page } from "@playwright/test";

export async function expectBeside(left: Locator, right: Locator) {
  await expect(left).toBeVisible();
  await expect(right).toBeVisible();
  const first = (await left.boundingBox())!;
  const second = (await right.boundingBox())!;
  expect(first.x + first.width).toBeLessThanOrEqual(second.x + 1);
  expect(first.y + first.height).toBeGreaterThan(second.y);
  expect(second.y + second.height).toBeGreaterThan(first.y);
}

export async function captureApproval(page: Page, name: string, surface: Locator) {
  await expect(surface).toBeVisible();
  await expect.poll(() => surface.evaluate(node => node.scrollWidth - node.clientWidth), name).toBeLessThanOrEqual(1);
  await test.info().attach(name, { body: await page.screenshot({ animations: "disabled" }), contentType: "image/png" });
}
