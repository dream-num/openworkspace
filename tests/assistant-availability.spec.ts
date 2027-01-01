import { expect, test } from "@playwright/test";
import { turnOnWithDefaults } from "./support/features";
import { freshServer, makeAdministrator, WITH_AI } from "./support/first-run";
import { STUB_KEY, startModelStub } from "./support/model-stub.mjs";

async function setChatModel(call: (id: string, input: object) => Promise<unknown>, address: string) {
  const connection = (await call("models.connection.create", {
    preset: "openai-compatible",
    name: "Conversation model",
    address,
    key: STUB_KEY,
  })) as { id: string };
  await call("models.connection.test", { id: connection.id });
  await call("models.default.set", { kind: "chat", model: { connection: connection.id, model: "gpt-4.1" } });
}

test("a member's open page offers the assistant at its next page once an administrator turns it on", async ({
  page,
  browser,
}) => {
  test.setTimeout(150_000);
  const server = await freshServer(WITH_AI + ",notifications", "embedded");
  const model = await startModelStub();
  const member = await browser.newPage();
  const call = async (id: string, input: object = {}) => {
    const response = await page.request.post(server.origin + "/workspace-api/capabilities/" + id, { data: input });
    expect(response.ok(), id + ": " + (await response.text())).toBe(true);
    return response.json();
  };
  try {
    await page.goto(server.link);
    await makeAdministrator(page);
    // The model comes first, so that turning the assistant on later changes nothing in the member's session.
    await setChatModel(call, model.url);
    const { link } = await call("organization.invitation.create", {
      email: "bob@example.test",
      role: "member",
      link: true,
    });
    await member.goto(link);
    await member.getByLabel("Your name").fill("Bob");
    const password = member.getByRole("button", { name: "Use a password instead" });
    if (await password.isVisible()) await password.click();
    await member.getByLabel("Create a password").fill("bronze birch violet river");
    await member.getByLabel("Confirm", { exact: true }).fill("bronze birch violet river");
    await member.getByRole("button", { name: "Create account" }).click();
    await expect(member.getByRole("heading", { name: "Welcome, Bob" })).toBeVisible();

    // Everything the page asks when it opens and joins the live channel is answered before the assistant is turned on.
    await member.goto(server.origin + "/#/files");
    await member.reload({ waitUntil: "networkidle" });
    const assistant = member.locator('button[data-panel="copilot"]');
    await expect(member.getByRole("button", { name: "New", exact: true })).toBeVisible();
    await expect(assistant).toHaveCount(0);
    expect(await turnOnWithDefaults(call, ["copilot.assistant"])).toEqual(["copilot.assistant"]);

    await member.goto(server.origin + "/#/notifications");
    await expect(assistant).toBeVisible();

    // A check the server could not answer closes nothing.
    await assistant.click();
    const panel = member.getByRole("complementary", { name: /^Ask / });
    await expect(panel).toBeVisible();
    const availability = "**/workspace-api/capabilities?availability=*copilot.run.start*";
    await member.route(availability, (route) => route.fulfill({ status: 503, json: {} }));
    const refused = member.waitForResponse(
      (response) => response.url().includes("copilot.run.start") && response.status() === 503,
    );
    await member.evaluate(() => window.dispatchEvent(new Event("focus")));
    await refused;
    await member.unroute(availability);
    await member.goto(server.origin + "/#/files");
    await expect(member.getByRole("button", { name: "New", exact: true })).toBeVisible();
    await expect(panel).toBeVisible();
  } finally {
    await member.close();
    await model.close();
    await server.stop();
  }
});

test("EXT-11: a private assistant draft survives switching Chat off and on", async ({ page }) => {
  test.setTimeout(120_000);
  const server = await freshServer(WITH_AI + ",chat", "embedded", { WORKSPACE_AUTH: "local" });
  const model = await startModelStub();
  const call = async (id: string, input: object) => {
    const response = await page.request.post(server.origin + "/workspace-api/capabilities/" + id, {
      headers: { origin: server.origin },
      data: input,
    });
    expect(response.ok(), id + ": " + (await response.text())).toBe(true);
    return response.json();
  };
  try {
    await setChatModel(call, model.url);
    await turnOnWithDefaults(call, ["copilot.assistant"]);
    const projectRequests: string[] = [];
    page.on("request", (request) => {
      if (request.url().endsWith("/projects.identity.me")) projectRequests.push(request.url());
    });
    await page.goto(server.origin + "/#/chat/agent");
    const draft = page.locator(".cp-agent-thread .cp-composer textarea");
    const highlights = page.getByText("Chat highlights", { exact: true });
    await expect(highlights).toBeVisible();
    await draft.fill("A private draft");
    for (const on of [false, true]) {
      await call("workspace.module.turn", { module: "chat", on });
      await expect(highlights).toBeVisible({ visible: on });
      await expect(draft).toHaveValue("A private draft");
    }
    expect(projectRequests).toEqual([]);
    await page.reload();
    await expect(draft).toHaveValue("");
  } finally {
    await model.close();
    await server.stop();
  }
});
