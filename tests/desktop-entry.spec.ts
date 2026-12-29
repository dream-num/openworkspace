import { createHash, randomBytes } from "node:crypto";
import { expect, test } from "@playwright/test";
import type { Browser, Page } from "@playwright/test";
import { api, call, closeAccounts, PAGE, prepareAccounts, setAccountLanguage, visit } from "./support/accounts";
import { expectContrast } from "./support/contrast";

/*
 * The ways to the desktop client (DT9, DAT-26; docs/guides/desktop.md, "Getting it"), on the server with accounts: its
 * page with and without a sign-in, the link on the sign-in page and the card that offers it once. The packages are
 * stood in for here; the server's half is in apps/api/src/desktop-release.test.ts and desktop.test.ts.
 */

let pages: Page[];
test.beforeAll(async ({ browser }) => {
  pages = await prepareAccounts(browser, "Grace Hopper");
});
test.afterAll(() => closeAccounts(pages ?? []));
// Before each case and after it, also after one that ran out of time: the other files need the client allowed too.
const allowed = async () => {
  const [hedy, grace] = pages;
  await access(hedy, true);
  await setAccountLanguage(grace, "en-US");
};
test.beforeEach(allowed);
test.afterEach(allowed);

/** Whether the organization lets its people use the client. */
async function access(hedy: Page, value: boolean) {
  const key = "identity.desktopAccess";
  type Listed = { key: string; own?: { version: number } }[];
  const listed = await call<Listed>(hedy, "admin.setting.list", { scope: "organization" });
  const expectedVersion = listed.find((entry) => entry.key === key)?.own?.version ?? 0;
  await call(hedy, "admin.setting.change", { key, value, expectedVersion });
}

/** What a workspace that gives the client out answers. The server's half is in apps/api/src/desktop-release.test.ts. */
async function giveOut(page: Page) {
  const entry = (system: string, arch: string, kind: string) => ({
    name: `open-workspace-0.2.0-${system}-${arch}.${kind}`,
    system,
    arch,
    kind,
    size: 48_000_000,
    sha256: "a".repeat(64),
  });
  const manifest = JSON.stringify({
    product: "open-workspace-desktop",
    version: "0.2.0",
    packages: [
      entry("macos", "aarch64", "dmg"),
      entry("macos", "x86_64", "dmg"),
      entry("windows", "x86_64", "exe"),
      entry("linux", "x86_64", "deb"),
      entry("linux", "x86_64", "tar.gz"),
    ],
  });
  await page.route(api("desktop/release"), (route) => route.fulfill({ json: { manifest } }));
}
const words = {
  "en-US": {
    title: "Get the desktop app",
    steps: ["Download and install", "Open and sign in"],
    own: /^(Mac with|Windows|Debian or Ubuntu)/,
    others: "For other computers",
    open: "Open the desktop app",
  },
  "zh-CN": {
    title: "\u83b7\u53d6\u684c\u9762\u5e94\u7528",
    steps: ["\u4e0b\u8f7d\u5e76\u5b89\u88c5", "\u6253\u5f00\u5e76\u767b\u5f55"],
    own: /Mac|Windows|Debian/,
    others: "\u5176\u4ed6\u7535\u8111",
    open: "\u6253\u5f00\u684c\u9762\u5e94\u7528",
  },
} as const;
/** The page as it is drawn for whoever looks at it, up to its last link. */
async function expectSteps(page: Page, language: keyof typeof words) {
  const { title, steps, own, others, open } = words[language];
  await expect(page.getByRole("heading", { name: title, level: 1 })).toBeVisible();
  await expect(page.locator(".get-desktop-steps h2")).toHaveText([...steps]);
  const first = page.locator(".get-desktop a").first();
  await expect(first).toHaveText(own);
  await expect(first).toHaveAttribute("href", /^\/workspace-api\/desktop\/packages\/open-workspace-0\.2\.0-/);
  await expect(page.locator('.get-desktop a[href*="/packages/"]')).toHaveCount(5);
  await expect(page.locator(".get-desktop-typed bdi")).toHaveText(PAGE);
  await first.hover();
  for (const part of [
    first,
    first.locator(".get-desktop-size"),
    page.locator(".get-desktop-steps p").first(),
    page.getByText(open, { exact: true }),
    page.locator(".get-desktop-typed bdi"),
    page.getByRole("heading", { name: others }),
    page.locator(".get-desktop-others a span").first(),
    page.locator(".get-desktop-others .get-desktop-size").last(),
  ])
    await expectContrast(part);
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
}

// oxlint-disable-next-line no-empty-pattern -- Playwright takes the fixtures only as a pattern, and this test needs none.
test("The page takes a person through both steps, in both languages and packs (DAT-26)", async ({}, testInfo) => {
  test.setTimeout(120_000);
  const [hedy, grace] = pages;
  await grace.setViewportSize({ width: 1440, height: 900 });
  await visit(grace, "#/files");
  await grace.evaluate(() => localStorage.removeItem("ow.desktop.connected"));
  try {
    // Without a release there is nothing to offer, and the page says so.
    await visit(grace, "#/desktop");
    await expect(grace.getByText("This workspace gives out no desktop app yet.")).toBeVisible();
    await giveOut(grace);
    for (const language of Object.keys(words) as (keyof typeof words)[]) {
      await setAccountLanguage(grace, language);
      for (const pack of ["google", "slack"])
        for (const colorScheme of ["light", "dark"] as const)
          for (const width of [1280, 390]) {
            await grace.emulateMedia({ colorScheme });
            await grace.setViewportSize({ width, height: 844 });
            await visit(grace, `?pack=${pack}#/desktop`);
            await expectSteps(grace, language);
            await grace.screenshot({
              path: testInfo.outputPath(`get-${pack}-${language}-${colorScheme}-${width}.png`),
              fullPage: true,
            });
          }
    }
    await setAccountLanguage(grace, "en-US");
    await grace.setViewportSize({ width: 1440, height: 900 });
    // The menu leads there until a computer was connected from this browser, and the client opens with the session.
    await visit(grace, "#/files");
    await grace.getByRole("button", { name: /^Account: Grace Hopper/ }).click();
    await grace.getByRole("link", { name: "Get the desktop app" }).click();
    const answered = grace.waitForResponse(api("desktop/code"));
    await grace.getByRole("button", { name: "Open the desktop app" }).click();
    const { address } = (await (await answered).json()) as { address: string };
    expect(address).toMatch(/^open-workspace:\/\/connect\?/);
    await expect(grace.getByRole("status").filter({ hasText: "Opening the desktop app." })).toBeVisible();

    // An organization that has turned the client off says so before anyone installs it.
    await access(hedy, false);
    await visit(grace, "#/desktop");
    await expect(grace.getByText("Your organization does not allow the desktop app.")).toBeVisible();
    await expect(grace.locator(".get-desktop a")).toHaveCount(0);
  } finally {
    await grace.unroute(api("desktop/release"));
    await grace.emulateMedia({ colorScheme: "light" });
  }
});

test("Before signing in, the sign-in page leads to the client and back (DAT-26)", async ({ browser }) => {
  const context = await browser.newContext({ locale: "en-US", permissions: ["clipboard-read", "clipboard-write"] });
  const page = await context.newPage();
  const link = page.getByRole("link", { name: "Download the desktop app" });
  try {
    const asked = page.waitForResponse(api("desktop/release"));
    await visit(page, "");
    await asked;
    await expect(page.getByRole("heading", { name: "Sign in" })).toBeVisible();
    await expect(link).toHaveCount(0);

    await giveOut(page);
    await visit(page, "");
    await expectContrast(link);
    // A phone has no client to install, and the page inside the client is in it already.
    await page.setViewportSize({ width: 390, height: 844 });
    await expect(link).toHaveCount(0);
    await page.setViewportSize({ width: 1280, height: 844 });
    await link.click();
    await expect(page).toHaveURL(`${PAGE}/#/desktop`);
    await expectSteps(page, "en-US");
    await expect(page).toHaveTitle(/^Get the desktop app - /);

    // Nobody is signed in, so the client learns the address and nothing else.
    const open = page.getByRole("link", { name: "Open the desktop app" });
    await expect(open).toHaveAttribute("href", `open-workspace://workspace?server=${encodeURIComponent(PAGE)}`);
    await page.getByRole("button", { name: "Copy link" }).click();
    await expect(page.getByRole("button", { name: "Link copied" })).toBeVisible();
    expect(await page.evaluate(() => navigator.clipboard.readText())).toBe(PAGE);

    await page.getByRole("link", { name: "Back to sign in" }).click();
    await expect(page.getByRole("heading", { name: "Sign in" })).toBeVisible();
    // A computer that asks to be connected is still answered by someone who is signed in.
    await visit(page, `#/desktop?port=49152&state=${"s".repeat(16)}&challenge=${"c".repeat(43)}`);
    await expect(page.getByRole("heading", { name: "Sign in" })).toBeVisible();
  } finally {
    await context.close();
  }
});

/** A new member in a browser of their own, whose start page is Workbench and who has skipped the newcomer's steps. */
async function newcomer(browser: Browser, name: string) {
  const password = `${randomBytes(18).toString("base64url")}A1!`;
  const email = `${name.split(" ")[0].toLowerCase()}.${randomBytes(6).toString("hex")}@example.com`;
  const invitation = { email, role: "member", link: true };
  const { link } = await call<{ link: string }>(pages[0], "organization.invitation.create", invitation);
  const enter = async (route: string, data: object) => {
    const context = await browser.newContext({ viewport: { width: 1280, height: 844 } });
    const page = await context.newPage();
    const answer = await page.request.post(api(route), { data, headers: { origin: PAGE } });
    expect(answer.ok(), await answer.text()).toBe(true);
    await giveOut(page);
    return page;
  };
  const token = link.split("/join/").at(-1);
  const page = await enter("account/create", { token, name, password });
  await call(page, "workspace.startpage.set", { scope: "personal", target: "workbench" });
  return { page, again: () => enter("account/sign-in/password", { email, password }) };
}
const card = (page: Page) => page.getByRole("dialog", { name: /^Install the desktop app: / });
/** The card is late or not at all: what it waits for has been answered before its absence says anything. */
async function expectNone(page: Page, address = "") {
  const asked = page.waitForResponse(api("capabilities/identity.desktop.offer.get"));
  await visit(page, address);
  await asked;
  await expect(page.getByRole("button", { name: /^Account: / })).toBeVisible();
  await page.waitForTimeout(1_000);
  await expect(card(page)).toHaveCount(0);
}

test("A person is offered the client once: after the newcomer's steps, until they answer, in any browser (DAT-26)", async ({
  browser,
}, testInfo) => {
  test.setTimeout(120_000);
  const { page, again } = await newcomer(browser, "Nora Declines");
  const other = await again();
  try {
    // One thing at a time: the newcomer's own steps come first.
    await expectNone(page);
    await call(page, "identity.onboarding.defer");
    await visit(page, "");
    await expect(card(page)).toBeVisible();
    await expect(page).toHaveURL(/#\/workbench/);
    // It makes way for the menus beside it, belongs to the page they start on, and never to a phone.
    const account = page.getByRole("button", { name: /^Account: Nora Declines/ });
    for (const menu of [account, page.getByRole("button", { name: "Apps", exact: true })]) {
      await menu.click();
      await expect(menu).toHaveAttribute("aria-expanded", "true");
      await expect(card(page)).toHaveCount(0);
      await page.keyboard.press("Escape");
      await expect(card(page)).toBeVisible();
    }
    await page.setViewportSize({ width: 390, height: 844 });
    await expect(card(page)).toHaveCount(0);
    await page.setViewportSize({ width: 1280, height: 844 });
    await visit(page, "#/files");
    await expect(account).toBeVisible();
    await expect(card(page)).toHaveCount(0);

    for (const pack of ["google", "slack"])
      for (const colorScheme of ["light", "dark"] as const) {
        await page.emulateMedia({ colorScheme });
        await visit(page, `?pack=${pack}#/workbench`);
        await expect(card(page)).toBeVisible();
        const [offer, avatar] = [(await card(page).boundingBox())!, (await account.boundingBox())!];
        // Under the avatar at the end of a header, or beside it at the foot of a rail.
        if (pack === "google") expect(offer.y).toBeGreaterThan(avatar.y + avatar.height);
        else expect(offer.x).toBeGreaterThan(avatar.x + avatar.width);
        for (const part of [
          card(page).locator("p"),
          card(page).getByRole("link", { name: "Download" }),
          card(page).getByRole("button", { name: "No, thanks" }),
        ]) {
          await part.hover();
          await expectContrast(part);
        }
        await page.screenshot({ path: testInfo.outputPath(`offer-${pack}-${colorScheme}.png`) });
      }

    const answered = page.waitForResponse(api("capabilities/identity.desktop.offer.answer"));
    await card(page).getByRole("button", { name: "No, thanks" }).click();
    await expect(card(page)).toHaveCount(0);
    expect((await answered).ok()).toBe(true);
    await expectNone(page);
    await expectNone(other);
  } finally {
    await page.context().close();
    await other.context().close();
  }
});

test("Download answers the card too, and so does connecting a computer (DAT-26)", async ({ browser }) => {
  test.setTimeout(120_000);
  const taker = await newcomer(browser, "Tara Takes");
  const user = await newcomer(browser, "Ursula Uses");
  try {
    await call(taker.page, "identity.onboarding.defer");
    await visit(taker.page, "");
    await card(taker.page).getByRole("link", { name: "Download" }).click();
    await expect(taker.page).toHaveURL(`${PAGE}/#/desktop`);
    await expectSteps(taker.page, "en-US");
    await taker.page.getByRole("link", { name: "Back to workspace" }).click();
    await expectNone(taker.page);

    await call(user.page, "identity.onboarding.defer");
    await visit(user.page, "");
    await expect(card(user.page)).toBeVisible();
    const { principal } = (await (await user.page.request.get(api("session"))).json()) as {
      principal: { user: { id: string }; workspace: { id: string } };
    };
    const verifier = randomBytes(32).toString("base64url");
    const challenge = createHash("sha256").update(verifier).digest("base64url");
    const made = await user.page.request.post(api("desktop/code"), {
      headers: { origin: PAGE },
      data: {
        account: principal.user.id,
        workspace: principal.workspace.id,
        approve: true,
        desktop: { port: 49152, state: randomBytes(16).toString("base64url"), challenge },
      },
    });
    const code = new URL(((await made.json()) as { address: string }).address).searchParams.get("code");
    const connected = await fetch(api("desktop/session"), {
      method: "POST",
      headers: { "Content-Type": "application/json", "User-Agent": "OpenWorkspaceDesktop/0.1.0" },
      body: JSON.stringify({ code, verifier, client: { version: "0.1.0", system: "linux" } }),
    });
    expect(connected.status).toBe(200);
    await expectNone(user.page);
  } finally {
    await taker.page.context().close();
    await user.page.context().close();
  }
});
