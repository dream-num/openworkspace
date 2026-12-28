import { expect, test } from "@playwright/test";
import type { Locator, Page } from "@playwright/test";

export async function expectBeside(left: Locator, right: Locator) {
  await expect(left).toBeVisible();
  await expect(right).toBeVisible();
  const first = (await left.boundingBox())!;
  const second = (await right.boundingBox())!;
  expect(first.x + first.width).toBeLessThanOrEqual(second.x + 1);
  expect(first.y + first.height).toBeGreaterThan(second.y);
  expect(second.y + second.height).toBeGreaterThan(first.y);
}

/** Wait for the workspace read-only editor, including its first paint after the lazy mount. */
export async function expectReview(surface: Locator, version?: number) {
  const canvas = surface.locator(".dr-review-canvas");
  await expect(canvas).toHaveAttribute("data-version", version ? String(version) : /^[1-9]\d*$/);
  const host = canvas.locator(".dv-office-host");
  await expect(host).toHaveAttribute("data-state", "ready", { timeout: 20_000 });
  await expect(host).toHaveAttribute("data-readonly", "true");
  await expect(host.locator(".univer-mount > *").first()).toBeVisible();
  await expect(host.locator('[data-u-comp="workbench-skeleton-toolbar"]')).toHaveCount(0);
  await expect(host.locator("canvas:visible, [data-pdf-scroll-container]:visible").first()).toBeVisible();
  await host.evaluate(async () => {
    await document.fonts.ready;
    await new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)));
  });
  return Number(await canvas.getAttribute("data-version"));
}

export async function captureApproval(page: Page, name: string, surface: Locator) {
  await expect(surface).toBeVisible();
  await expect.poll(() => surface.evaluate((node) => node.scrollWidth - node.clientWidth), name).toBeLessThanOrEqual(1);
  await test.info().attach(name, { body: await page.screenshot({ animations: "disabled" }), contentType: "image/png" });
}
