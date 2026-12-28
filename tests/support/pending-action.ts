import { expect } from "@playwright/test";
import type { Locator, Request } from "@playwright/test";

/** Hold the real request while checking the button and its neighbors, then let the scenario finish normally. */
export async function clickOnceWhilePending(button: Locator, capability: string, check?: () => Promise<void>) {
  const page = button.page();
  const path = "/capabilities/" + capability;
  const release = Promise.withResolvers<void>();
  let attempts = 0;
  const count = (request: Request) => {
    if (request.url().endsWith(path)) attempts++;
  };
  page.on("request", count);
  await page.route(
    "**" + path,
    async (route) => {
      await release.promise;
      await route.continue();
    },
    { times: 1 },
  );
  try {
    await button.click();
    await expect(button).toBeDisabled();
    await expect(button).toHaveAttribute("aria-busy", "true");
    const ring = await button.evaluate((node) => {
      const style = getComputedStyle(node, "::after");
      return { animation: style.animationName, radius: style.borderRadius, width: style.width, height: style.height };
    });
    expect(ring).toEqual({ animation: "ow-action-spin", radius: "50%", width: "18px", height: "18px" });
    await button.evaluate((node: HTMLButtonElement) => {
      node.click();
      node.click();
    });
    await expect.poll(() => attempts).toBe(1);
    await check?.();
    expect(attempts).toBe(1);
  } finally {
    release.resolve();
    page.off("request", count);
  }
}
