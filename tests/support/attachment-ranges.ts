import { expect } from "@playwright/test";
import type { Locator, Page, Response } from "@playwright/test";

export function longAttachment(start: string) {
  const section = "## Further reading\n\n" + "Notes about the plan. ".repeat(60) + "\n\n";
  return Buffer.from(start + "\n\n" + section.repeat(155) + "End of attachment");
}

// Observe actual responses as well as requests. A server that ignores the range must fail this check.
export function watchAttachment(page: Page, capability: string) {
  const reads: Response[] = [];
  const observe = (response: Response) => {
    if (response.url().endsWith("/capabilities/" + capability)) reads.push(response);
  };
  page.on("response", observe);
  return async (dialog: Locator, data: Buffer) => {
    const reader = dialog.locator(".ow-text-reader");
    await expect(reader).toBeVisible();
    expect(reads).toHaveLength(1);
    await expect
      .poll(
        async () => {
          await reader.evaluate((element) => {
            element.scrollTop = element.scrollHeight;
          });
          return reader.textContent();
        },
        { intervals: [100], timeout: 15000 },
      )
      .toContain("End of attachment");
    page.off("response", observe);
    expect(reads.length).toBeGreaterThan(2);
    expect(await reader.locator(".ow-text-block").count()).toBeLessThan(12);
    let received = 0;
    for (const response of reads) {
      const { offset, length } = response.request().postDataJSON();
      expect(offset).toBe(received);
      expect(length).toBeGreaterThan(0);
      expect(length).toBeLessThanOrEqual(65536);
      const result = await response.json();
      expect(result.size).toBe(data.length);
      expect(result.offset).toBe(offset);
      expect(result.content ?? result.dataBase64).toBe(data.subarray(offset, offset + length).toString("base64"));
      received += length;
    }
    expect(received).toBe(data.length);
  };
}
