import { expect, test } from "@playwright/test";
import { CORE, freshServer, makeAdministrator, skipStarterPack } from "./support/first-run";

test("an administrator can confirm the browser address or name a primary address and additional trusted origins", async ({
  page,
}, info) => {
  const server = await freshServer(CORE, "off", { WORKSPACE_URL: "" });
  try {
    const automatic = server.origin.replace("127.0.0.1", "localhost");
    expect(server.link.startsWith(automatic + "/")).toBe(true);
    await page.goto(server.link.replace(automatic, server.origin));
    await makeAdministrator(page);
    await skipStarterPack(page);
    await page.getByRole("button", { name: "Open the workspace" }).click();
    await page.goto(server.origin + "/#/admin/p/console.https");
    const section = page.getByRole("region", { name: "Workspace address" });
    await expect(section.getByRole("link", { name: "Check connection" })).toHaveAttribute(
      "href",
      automatic + "/workspace-api/health/live",
    );
    await info.attach("automatic-address", {
      body: await section.screenshot({ path: info.outputPath("address.png") }),
      contentType: "image/png",
    });
    const save = section.getByRole("button", { name: "Save address settings" });
    await expect(save).toBeDisabled();
    await page.setViewportSize({ width: 390, height: 844 });
    await expect(section).toBeVisible();
    expect(await section.evaluate((element) => element.scrollWidth <= element.clientWidth)).toBe(true);
    await info.attach("address-phone", {
      body: await section.screenshot({ path: info.outputPath("address-phone.png") }),
      contentType: "image/png",
    });
    await page.setViewportSize({ width: 1440, height: 900 });
    const remember = section.getByRole("checkbox", { name: "Remember " + server.origin });
    await remember.focus();
    await page.keyboard.press("Space");
    await expect(save).toBeEnabled();
    await section.getByRole("button", { name: "Cancel" }).click();
    await expect(remember).not.toBeChecked();
    await remember.check();
    await section.getByRole("button", { name: "Save address settings" }).click();
    await expect(section.getByRole("status")).toContainText("Restart the workspace");
    await page.reload();
    await expect(section.getByRole("checkbox", { name: "Remember " + server.origin })).toBeChecked();
    await section.getByLabel("Address selection").selectOption("manual");
    await section.getByLabel("Primary address").fill("https://team.example.org");
    await section.getByText("Advanced network settings").click();
    await section.getByLabel("Additional trusted addresses").fill("https://lan.example.org");
    await section.getByLabel("Trusted proxy IP addresses or CIDR ranges").fill("127.0.0.1");
    await expect(section.getByRole("status")).toHaveCount(0);
    await info.attach("manual-address", {
      body: await section.screenshot({ path: info.outputPath("manual.png") }),
      contentType: "image/png",
    });
    await section.getByRole("button", { name: "Save address settings" }).click();
    await expect
      .poll(async () => {
        const response = await page.request.post(server.origin + "/workspace-api/capabilities/workspace.address.get", {
          data: {},
        });
        return (await response.json()).version;
      })
      .toBe(2);
    await page.reload();
    await expect(section.getByLabel("Primary address")).toHaveValue("https://team.example.org");
    await section.getByText("Advanced network settings").click();
    await expect(section.getByLabel("Additional trusted addresses")).toHaveValue("https://lan.example.org");
    await expect(section.getByLabel("Trusted proxy IP addresses or CIDR ranges")).toHaveValue("127.0.0.1");
  } finally {
    await server.stop();
  }
});
