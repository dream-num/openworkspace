import { expect, test } from "@playwright/test";
import type { Page } from "@playwright/test";
import {
  api,
  call,
  closeAccounts,
  prepareAccounts,
  setAccountLanguage,
  visit,
  workTogetherInNewOrganization,
} from "./support/accounts";
import { turnOff, turnOnWithDefaults } from "./support/features";
import { STUB_KEY, startModelStub } from "./support/model-stub.mjs";

const userId = async (page: Page): Promise<string> =>
  (await (await page.request.get(api("session"))).json()).principal.user.id;

test("group owners and administrators grant and revoke separate push destinations", async ({ browser }) => {
  test.setTimeout(90_000);
  const pages = await prepareAccounts(browser, "Ada Lovelace", "Grace Hopper");
  const [admin, owner, member] = pages;
  let account: { id: string; version: number } | undefined;
  try {
    const name = "Build alerts " + Date.now();
    const created = await call<{ account: { id: string; version: number }; credential: { secret: string } }>(
      admin,
      "identity.serviceaccount.create",
      {
        name,
        responsible: await userId(admin),
        purpose: "Send build results",
      },
    );
    account = created.account;
    const token = await admin.request.post(api("oauth/token"), {
      form: { grant_type: "client_credentials", client_id: account.id, client_secret: created.credential.secret },
    });
    expect(token.ok()).toBe(true);
    const authorization = "Bearer " + (await token.json()).access_token;
    const push = async (args: object) => {
      const response = await admin.request.post(api("mcp?toolsets=chat"), {
        headers: { authorization, accept: "application/json, text/event-stream" },
        data: { jsonrpc: "2.0", id: 1, method: "tools/call", params: { name: "chat_push_send", arguments: args } },
      });
      expect(response.ok()).toBe(true);
      expect((await response.json()).result).toMatchObject({
        content: [{ type: "text", text: expect.stringContaining("push:") }],
      });
    };
    const user = await userId(member);
    const room = await call<{ id: string }>(owner, "chat.conversation.create", {
      kind: "group",
      people: [await userId(admin), user],
    });
    const conversation = room.id;
    const enabled = async (page: Page, target: object) =>
      (await call<{ accounts: { id: string; enabled: boolean }[] }>(page, "chat.push.list", target)).accounts.find(
        (entry) => entry.id === created.account.id,
      )?.enabled;
    await visit(owner, `#/chat/c/${conversation}`);
    await owner.locator(".ch-conversation-head").getByRole("button", { name: "View members" }).click();
    await owner.getByRole("button", { name: "Manage members" }).click();
    const dialog = owner.getByRole("dialog", { name: /Members/ });
    await dialog.getByText("Service account messages", { exact: true }).click();
    const group = dialog.getByRole("switch", { name });
    await expect(group).not.toBeChecked();
    await group.press("Space");
    await expect(group).toBeChecked();
    expect(await enabled(owner, { conversation })).toBe(true);
    await push({ conversation, text: "The nightly build passed." });
    await visit(member, `#/chat/c/${conversation}`);
    await expect(member.getByText("The nightly build passed.", { exact: true }).first()).toBeVisible();
    await setAccountLanguage(admin, "zh-CN");
    await visit(admin, "#/admin/p/identity.serviceaccounts");
    await admin.getByRole("link", { name: new RegExp(name) }).click();
    await expect(admin.getByRole("heading", { name })).toBeVisible();
    await admin.getByRole("tab", { name: "消息推送" }).click();
    const edit = admin.getByRole("tabpanel", { name: "消息推送" });
    await expect(edit.getByText("本次设置仅对「" + name + "」生效。")).toBeVisible();
    const personal = edit.getByRole("switch", { name: "个人通知" });
    await expect(personal).not.toBeChecked();
    await personal.click();
    await expect(edit.getByRole("button", { name: "保存" })).toBeDisabled();
    await edit.getByRole("combobox", { name: "添加成员" }).fill("Grace Hopper");
    await admin.getByRole("option", { name: /Grace Hopper/ }).click();
    await expect(edit.getByText("当前覆盖 1 位成员")).toBeVisible();
    const viewport = admin.viewportSize();
    await admin.setViewportSize({ width: 390, height: 680 });
    const actions = edit.getByRole("button", { name: "保存" });
    await actions.scrollIntoViewIfNeeded();
    expect(await edit.evaluate((element) => element.scrollWidth <= element.clientWidth)).toBe(true);
    if (viewport) await admin.setViewportSize(viewport);
    await edit.getByRole("button", { name: "保存" }).click();
    await expect(edit.getByText("已保存「" + name + "」的推送权限")).toBeVisible();
    expect(await enabled(admin, { user })).toBe(true);
    await group.click();
    await expect(group).not.toBeChecked();
    expect(await enabled(admin, { user })).toBe(true);
    await push({ user, text: "Your build is ready." });
    const inbox = await call<{ notifications: { title: string; body?: string }[] }>(
      member,
      "notifications.notification.list",
    );
    expect(inbox.notifications).toContainEqual(
      expect.objectContaining({ title: "Service account · " + name, body: "Your build is ready." }),
    );
    await admin.reload();
    await expect(personal).toBeChecked();
    await personal.click();
    await edit.getByRole("button", { name: "保存" }).click();
    await expect(edit.getByText("已保存「" + name + "」的推送权限")).toBeVisible();
    expect(await enabled(admin, { user })).toBe(false);
  } finally {
    await setAccountLanguage(admin, "en-US");
    if (account)
      await call(admin, "identity.serviceaccount.update", {
        id: account.id,
        expectedVersion: account.version,
        state: "disabled",
      });
    await closeAccounts(pages);
  }
});

test("Admin assistant uses the selected publisher and verifies a single approval before changing recipients", async ({
  browser,
}) => {
  test.setTimeout(100_000);
  const pages = await prepareAccounts(browser, "Grace Hopper");
  const [admin, member] = pages;
  const model = await startModelStub();
  const features = ["copilot.assistant", "copilot.agentWork"];
  const invoke = (id: string, input: object) => call(admin, id, input);
  let connection: string | undefined;
  try {
    await workTogetherInNewOrganization(admin, member, "Notify " + Date.now());
    const dept = await call<{ id: string }>(admin, "organization.department.create", { name: "Finance" });
    await invoke("organization.member.departments.set", { userId: await userId(member), primaryDepartmentId: dept.id });
    const { account } = await call<{ account: { id: string } }>(admin, "identity.serviceaccount.create", {
      name: "Build monitor",
      purpose: "Build results",
      responsible: await userId(admin),
    });
    const target = { account: account.id, department: dept.id };
    const count = async () =>
      (await call<{ targetCovered: number }>(admin, "chat.pushaudience.inspect", target)).targetCovered;
    connection = (
      await call<{ id: string }>(admin, "models.connection.create", {
        preset: "openai-compatible",
        name: "Admin review",
        address: model.url,
        key: STUB_KEY,
      })
    ).id;
    await invoke("models.connection.test", { id: connection });
    await invoke("models.default.set", { kind: "chat", model: { connection, model: "gpt-4.1" } });
    await turnOnWithDefaults(invoke, features);
    await visit(admin, "#/admin/p/identity.serviceaccounts/" + account.id + "/push");
    await admin.getByRole("button", { name: "Ask the assistant", exact: true }).click();
    const composer = admin.locator(".cp-composer textarea");
    await expect(composer).toHaveValue(/service account/);
    await admin.request.post(`http://127.0.0.1:${model.port}/stub/script`, {
      data: {
        model: "gpt-4.1",
        responses: [
          { toolCalls: [{ name: "chat_pushaudience_inspect", arguments: target }] },
          { toolCalls: [{ name: "chat_pushaudience_adjust", arguments: { ...target, enabled: true } }] },
          { toolCalls: [{ name: "chat_pushaudience_inspect", arguments: target }] },
          { text: "Verified the Finance rule." },
        ],
      },
    });
    const details = "**/capabilities/workspace.request.get";
    await admin.route(details, (route) => route.abort());
    await composer.fill("Enable notifications to Finance from this service account after approval.");
    const submitted = admin.waitForResponse((response) => response.url().endsWith("/capabilities/copilot.run.start"));
    await composer.press("Enter");
    const response = await submitted;
    const { context } = response.request().postDataJSON();
    expect(context.adminContext.selectedServiceAccountId).toBe(account.id);
    expect(context.extensions.adminDirectory).toEqual(
      expect.arrayContaining([expect.objectContaining({ href: "#/admin/p/chat.publishers" })]),
    );
    const { id } = await response.json();
    const read = async () =>
      (
        await call<{ run: { state: string; ask?: { id: string }; steps: { capability: string; outcome: string }[] } }>(
          admin,
          "copilot.run.read",
          { id },
        )
      ).run;
    await expect.poll(async () => (await read()).state, { timeout: 15000 }).toBe("waiting");
    const waiting = await read();
    const request = await call<{ capability: string; shown: { audience: string } }>(admin, "workspace.request.get", {
      id: waiting.ask!.id,
    });
    expect(request.capability).toBe("chat.pushaudience.adjust");
    expect(request.shown.audience).toContain("0 → 1");
    const card = admin.locator(".cp-ask");
    const allow = card.getByRole("button", { name: "Allow", exact: true });
    await expect(card.getByRole("alert")).toContainText("load pending changes");
    await expect(allow).toBeDisabled();
    await admin.unroute(details);
    await card.getByRole("button", { name: "Try again" }).click();
    await expect(card).toContainText(request.shown.audience);
    await expect(allow).toBeEnabled();
    expect(await count()).toBe(0);
    const decision = { id: waiting.ask!.id, decision: "approve" };
    const refused = await member.request.post(api("capabilities/workspace.request.decide"), { data: decision });
    expect([403, 404]).toContain(refused.status());
    await invoke("workspace.request.decide", decision);
    await expect.poll(async () => (await read()).state, { timeout: 15000 }).toBe("done");
    expect((await read()).steps.filter((step) => step.outcome === "done").map((step) => step.capability)).toEqual([
      "chat.pushaudience.inspect",
      "chat.pushaudience.adjust",
      "chat.pushaudience.inspect",
    ]);
    expect(await count()).toBe(1);
    await expect(card).not.toBeVisible();
    // A model-written summary cannot stand in for reviewing each publisher and audience.
    const other = await call<{ account: { id: string } }>(admin, "identity.serviceaccount.create", {
      name: "Delivery monitor",
      purpose: "Delivery results",
      responsible: await userId(admin),
    });
    await admin.request.post(`http://127.0.0.1:${model.port}/stub/script`, {
      data: {
        model: "gpt-4.1",
        responses: [
          {
            toolCalls: [
              {
                name: "ask_for_plan",
                arguments: {
                  title: "Move notifications",
                  acts: [
                    { tool: "chat.pushaudience.adjust", input: { ...target, enabled: false } },
                    {
                      tool: "chat.pushaudience.adjust",
                      input: { ...target, account: other.account.id, enabled: true },
                    },
                  ],
                },
              },
            ],
          },
          { text: "No changes made." },
        ],
      },
    });
    const reviewed = admin.waitForResponse((r) => r.url().endsWith("/capabilities/workspace.request.get") && r.ok());
    await composer.fill("Prepare an approval to move Finance notifications from Build monitor to Delivery monitor.");
    await composer.press("Enter");
    const plan = await (await reviewed).json();
    expect(plan.plan.acts).toHaveLength(2);
    await expect(card.getByRole("link", { name: "Open the request" })).toBeVisible();
    await expect(allow).toBeDisabled();
    await card.getByRole("button", { name: "Don't allow" }).click();
    await expect(card).not.toBeVisible();
    expect(await count()).toBe(1);
  } finally {
    if (connection) {
      await turnOff(invoke, features).catch(() => undefined);
      await invoke("models.connection.remove", { id: connection }).catch(() => undefined);
    }
    await model.close();
    await closeAccounts(pages);
  }
});
