import type { Page } from "@playwright/test";

/** Follow the meeting's visible navigation, including when the parent panel is already open. */
export async function toggleMeetingPanel(page: Page, name: "Host controls" | "Activities" | "Sources") {
  const panel = page.getByRole("complementary", { name, exact: true });
  if (await panel.isVisible()) {
    await panel.getByRole("button", { name: "Close", exact: true }).first().click();
    return;
  }
  const button = page.getByRole("button", { name, exact: true });
  if (!(await button.isVisible())) {
    const parent = name === "Host controls" ? "People" : name === "Activities" ? "More options" : "Meeting details";
    await page.getByRole("button", { name: parent, exact: true }).click();
  }
  await button.click();
}
