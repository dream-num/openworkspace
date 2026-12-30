import { expect, test } from "@playwright/test";
import { captureSmtp, mailText } from "../apps/api/src/testing-smtp";
import { CORE, freshServer, makeAdministrator, skipStarterPack } from "./support/first-run";

test.use({
  launchOptions: {
    args: [
      "--use-fake-device-for-media-stream",
      "--use-fake-ui-for-media-stream",
      "--autoplay-policy=no-user-gesture-required",
    ],
  },
});

test("an external calendar guest joins with a name and passcode and loses access on revocation", async ({
  browser,
  page,
}, info) => {
  test.setTimeout(150_000);
  const server = await freshServer(`${CORE},calendar,todos,rtc,meet,notifications,outbound`, "embedded", {
    WORKSPACE_URL: "",
  });
  // The organizer uses a loopback alias. The email should still point to the primary address.
  const primary = server.origin.replace("127.0.0.1", "localhost");
  const relay = await captureSmtp();
  const outside = await browser.newContext({ locale: "en-US", viewport: { width: 390, height: 844 } });
  try {
    await page.goto(server.link.replace(primary, server.origin));
    await makeAdministrator(page);
    await skipStarterPack(page);
    await expect(page.getByRole("heading", { name: "Your workspace is ready" })).toBeVisible();
    async function call(id: string, input: object) {
      const response = await page.request.post(`${server.origin}/workspace-api/capabilities/${id}`, { data: input });
      expect(response.ok(), id).toBe(true);
      return response.json();
    }
    for (const [key, value] of Object.entries({
      "outbound.route": "smtp",
      "outbound.smtp.host": "127.0.0.1",
      "outbound.smtp.port": relay.port,
      "outbound.smtp.security": "none",
      "outbound.from.address": "calendar@example.test",
      "meet.guestPasscodes": true,
    })) {
      await call("admin.setting.change", { key, value, expectedVersion: 0 });
    }
    const portrait = await call("identity.account.avatar.set", { portraitId: 129 });
    const email = "visitor@example.test";
    await page.goto(`${server.origin}/#/calendar`);
    await page.getByRole("button", { name: "Create", exact: true }).click();
    await page.getByRole("menuitem", { name: "Event", exact: true }).click();
    const dialog = page.getByRole("dialog", { name: "New event" });
    await dialog.getByLabel("Add title").fill("Project review");
    await dialog.getByLabel("Add guests").fill(email);
    await dialog.getByLabel("Add guests").press("Enter");
    await expect(dialog.getByRole("list", { name: "Guests" })).toContainText(email);
    await expect(dialog.getByText("Open Meet video conferencing will be added when saved")).toBeVisible();
    await dialog.getByRole("button", { name: "Remove video conferencing", exact: true }).click();
    await dialog.getByLabel("Add guests").fill("second@example.test");
    await dialog.getByLabel("Add guests").press("Enter");
    await expect(dialog.getByRole("list", { name: "Guests" })).toContainText("second@example.test");
    await expect(dialog.getByRole("button", { name: "Add Open Meet video conferencing" })).toBeVisible();
    await dialog.getByRole("button", { name: "Add Open Meet video conferencing" }).click();
    await info.attach("external-event", {
      body: await dialog.screenshot({ path: info.outputPath("event.png") }),
      contentType: "image/png",
    });
    await dialog.getByRole("button", { name: "Save", exact: true }).click();
    await expect(dialog).toHaveCount(0);
    await expect.poll(() => relay.received.filter((mail) => mail.to === email).length).toBe(1);
    const mail = mailText(relay.received.find((mail) => mail.to === email)!.data);
    const link = mail.split(/\r?\n/).find((line) => line.startsWith(`${primary}/#/meet-guest/`))!;
    const password = /Meeting passcode: (\w+)/.exec(mail)?.[1];
    expect(Boolean(password && link)).toBe(true);
    const code = link.split("/").at(-2)!;
    const { meeting } = await call("meet.meeting.get", { code });
    await page.goto(`${server.origin}/#/meet/${code}`);
    await page.getByRole("button", { name: "Join now" }).click();
    await expect(page.getByTestId("tile")).toHaveCount(1);

    const guest = await outside.newPage();
    const privateReads: string[] = [];
    guest.on("request", (request) => {
      const path = new URL(request.url()).pathname;
      // A cold visit reads the public interface pack before loading the guest page.
      if (path === "/workspace-api/server" && request.method() === "GET") return;
      if (path.startsWith("/workspace-api/") && !path.startsWith("/workspace-api/meet-guests/"))
        privateReads.push(path);
    });
    await guest.goto(link);
    await expect(guest.getByRole("heading", { name: "Join as a guest" })).toBeVisible();
    await info.attach("visitor-lobby", {
      body: await guest.screenshot({ path: info.outputPath("lobby.png") }),
      contentType: "image/png",
    });
    await guest.getByLabel("Display name").fill("Sam");
    await guest.getByLabel("Meeting passcode").fill("wrong");
    await guest.getByRole("button", { name: "Join now" }).click();
    await expect(guest.getByRole("alert")).toBeVisible();
    await guest.getByLabel("Meeting passcode").fill(password!);
    await guest.getByRole("button", { name: "Join now" }).click();
    await expect(guest.getByTestId("tile")).toHaveCount(2);
    await expect(page.getByTestId("tile").filter({ hasText: "Sam · Guest" })).toBeVisible();
    await expect(guest.getByTestId("tile").filter({ hasText: "Ada Lovelace" }).locator("img.m-avatar")).toHaveAttribute(
      "src",
      portrait.picture,
    );
    expect(privateReads).toEqual([]);
    if (process.env.WORKSPACE_TEST_EXPECT_MEDIA === "ready") {
      await guest.getByRole("button", { name: "Turn on camera", exact: true }).click();
      await guest.getByRole("button", { name: "Turn on microphone", exact: true }).click();
      await expect(page.locator('[data-participant="Sam"] video')).toBeVisible({ timeout: 20_000 });
      await expect(page.locator("audio")).not.toHaveCount(0);
      await page.getByRole("button", { name: "Turn on camera", exact: true }).click();
      await expect(guest.getByTestId("tile").filter({ hasText: "Ada Lovelace" }).locator("video")).toBeVisible();
    }
    await call("meet.external.revoke", { meeting: meeting.id, email });
    await expect(guest.getByRole("heading", { name: "The call has ended" })).toBeVisible({ timeout: 10_000 });
    await expect(page.getByTestId("tile")).toHaveCount(1);
  } finally {
    await outside.close();
    await relay.close();
    await server.stop();
  }
});

test("a host shares password, approval and open guest links with just Meet and RTC", async ({
  browser,
  page,
}, info) => {
  test.setTimeout(150_000);
  const server = await freshServer(`${CORE},rtc,meet`);
  const outside = await browser.newContext({ locale: "en-US", viewport: { width: 390, height: 844 } });
  const guest = await outside.newPage();
  try {
    await page.goto(server.link);
    await makeAdministrator(page);
    await skipStarterPack(page);
    await page.getByRole("button", { name: "Open the workspace" }).click();
    await page.goto(server.origin + "/#/meet");
    await page.getByRole("button", { name: "New meeting", exact: true }).click();
    await page.getByRole("menuitem", { name: "Create a meeting for later" }).click();
    const dialog = page.getByRole("dialog");
    const mode = page.getByRole("combobox", { name: "Guest access without sign-in" });
    await expect(mode).toHaveValue("password");
    await expect(mode.getByRole("option")).toHaveCount(2);
    await dialog.getByRole("button", { name: "Copy guest invitation" }).click();
    const link = page.getByLabel("Guest link", { exact: true });
    await expect(link).toHaveValue(/\/password$/);
    const passwordLink = await link.inputValue();
    const passcode = (await dialog.getByText(/^Meeting passcode /).innerText()).split(" ").at(-1)!;
    expect(passwordLink.includes(passcode)).toBe(false);
    await info.attach("meeting-guest-controls", {
      body: await dialog.screenshot({
        path: info.outputPath("controls.png"),
        mask: [link, dialog.getByText(/^Meeting passcode /), dialog.getByTestId("meeting-link")],
      }),
      contentType: "image/png",
    });
    const enable = await page.request.post(server.origin + "/workspace-api/capabilities/admin.setting.change", {
      data: { key: "meet.allowOpenGuestLinks", expectedVersion: 0, value: true },
    });
    expect(enable.ok()).toBe(true);
    await dialog.getByRole("button", { name: "Join now" }).click();
    await expect(page.getByRole("heading", { name: "Ready to join?" })).toBeVisible();
    await page.getByRole("button", { name: "Join now" }).click();
    await expect(page.getByTestId("tile")).toHaveCount(1);
    await guest.goto(passwordLink);
    await guest.getByLabel("Display name").fill("Pat");
    await guest.getByLabel("Meeting passcode").fill(passcode);
    await guest.getByRole("button", { name: "Join now" }).click();
    await expect(page.getByTestId("tile").filter({ hasText: "Pat · Guest" })).toBeVisible();

    await page.getByRole("button", { name: "People", exact: true }).click();
    const panel = page.getByRole("complementary", { name: "People" });
    await panel.locator("summary").filter({ hasText: "Guest access without sign-in" }).click();
    await mode.selectOption("approval");
    await info.attach("guest-approval", {
      body: await panel.screenshot({ path: info.outputPath("approval.png") }),
      contentType: "image/png",
    });
    await page.getByRole("button", { name: "Replace link and copy" }).click();
    await expect(link).toHaveValue(/\/approval$/);
    await expect(guest.getByRole("heading", { name: "The call has ended" })).toBeVisible();
    await guest.goto(await link.inputValue());
    await guest.getByLabel("Display name").fill("Jordan");
    const preview = guest.locator(".mg-preview .m-avatar");
    await expect(preview).toHaveText("J");
    const color = await preview.evaluate((element) => getComputedStyle(element).backgroundColor);
    await expect(guest.getByLabel("Meeting passcode")).toHaveCount(0);
    await guest.getByRole("button", { name: "Ask to join" }).click();
    await expect(guest.getByRole("heading", { name: "Asking to be let in…" })).toBeVisible();
    await info.attach("waiting-room", {
      body: await guest.screenshot({ path: info.outputPath("waiting.png") }),
      contentType: "image/png",
    });
    await expect(page.getByRole("button", { name: "Admit", exact: true })).toBeVisible();
    const visitor = panel.locator(".mp-person").filter({ hasText: "Jordan" }).locator(".m-avatar");
    await expect(visitor).toHaveText("J");
    await expect(visitor).toHaveCSS("background-color", color);
    await info.attach("admission", {
      body: await panel.screenshot({ path: info.outputPath("admit.png"), mask: [link] }),
      contentType: "image/png",
    });
    await page.getByRole("button", { name: "Admit", exact: true }).click();
    await expect(guest.getByTestId("tile")).toHaveCount(2);
    for (const view of [page, guest]) {
      const tile = view.getByTestId("tile").filter({ hasText: "Jordan" }).locator(".m-avatar");
      await expect(tile).toHaveText("J");
      await expect(tile).toHaveCSS("background-color", color);
    }
    await expect(visitor).toHaveText("J");
    await expect(page.getByTestId("tile").filter({ hasText: "Jordan" }).locator(".mc-name")).toHaveText(
      "Jordan · Guest",
    );
    const hostPicture = await page
      .getByTestId("tile")
      .filter({ hasText: "Ada Lovelace" })
      .locator("img.m-avatar")
      .getAttribute("src");
    await expect(guest.getByTestId("tile").filter({ hasText: "Ada Lovelace" }).locator("img.m-avatar")).toHaveAttribute(
      "src",
      hostPicture!,
    );
    await info.attach("guest-call", {
      body: await guest.screenshot({ path: info.outputPath("call.png") }),
      contentType: "image/png",
    });
    await mode.selectOption("open");
    await page.getByRole("button", { name: "Replace link and copy" }).click();
    await expect(link).toHaveValue(/\/open$/);
    await guest.goto(await link.inputValue());
    await guest.getByLabel("Display name").fill("Sam");
    await expect(guest.getByLabel("Meeting passcode")).toHaveCount(0);
    await guest.getByRole("button", { name: "Join now" }).click();
    await expect(page.getByTestId("tile").filter({ hasText: "Sam · Guest" })).toBeVisible();
    await page.getByRole("button", { name: "Revoke link" }).click();
    await info.attach("guest-revocation", {
      body: await panel.screenshot({ path: info.outputPath("revoke.png"), mask: [link] }),
      contentType: "image/png",
    });
    await page.getByRole("button", { name: "Confirm revocation" }).click();
    await expect(guest.getByRole("heading", { name: "The call has ended" })).toBeVisible();
  } finally {
    await outside.close();
    await server.stop();
  }
});
