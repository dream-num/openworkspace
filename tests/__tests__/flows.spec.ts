import { expect, test } from "@playwright/test";
import type { APIRequestContext, Page } from "@playwright/test";
import { api as accountsApi, call, closeAccounts, prepareAccounts, visit } from "../support/accounts";
import { resetPreferences, setLanguage } from "../support/localization";
import { offerCapabilities, openProduct, SERVER, startEmpty, tool } from "../support/workspace";

/*
 * Flows (F1; docs/requirements-flows.md): the app and the quick panel in Chat, the flowchart editor, its checks,
 * test runs, runs that fail and resume, sharing, and Admin. The mail, the sheet with
 * named columns and the chat of the acceptance scenarios are the stand-ins of the automation module's test fixture
 * (modules/automation/server/fixture.ts).
 */

async function capability<T = unknown>(request: APIRequestContext, id: string, input: object = {}): Promise<T> {
  const response = await request.post(`${SERVER}/workspace-api/capabilities/${id}`, { data: input });
  expect(response.ok(), `${id}: ${await response.text()}`).toBe(true);
  return response.json() as Promise<T>;
}
interface IFlow {
  id: string;
  draftRevision: number;
  enabled: boolean;
  definition: Definition;
  paused?: { reason: string };
}
type Definition = { document: object; schedule?: object; input?: object; do: object[] };

const exported = (name: string) => ({ as: `\${ $context + { ${name}: . } }` });
const head = (name: string, title: string) => ({ dsl: "1.0.0", namespace: "default", name, version: "1.0.0", title });
const checkIf = (name: string, when: string, yes: object[], labels = ["Over 1,000", "Otherwise"]) => ({
  [name]: {
    do: [
      {
        [`${name}Condition`]: {
          // oxlint-disable-next-line unicorn/no-thenable -- The workflow format requires then as the branch destination.
          switch: [{ [`${name}Yes`]: { when, then: `${name}Yes` } }, { [`${name}No`]: { then: `${name}No` } }],
        },
      },
      // oxlint-disable-next-line unicorn/no-thenable -- The workflow format requires then as the branch destination.
      { [`${name}Yes`]: { do: yes, then: "exit", metadata: { label: labels[0] } } },
      { [`${name}No`]: { do: [], metadata: { label: labels[1] } } },
    ],
  },
});
/** When a mail arrives: read it, add a row to the table, and tell in Chat when it is over 1,000. */
const invoices = (table: string, title = "Invoices"): Definition => ({
  document: head("invoices", title),
  schedule: { on: { one: { with: { type: "flowsfixture.mail.received" } } } },
  do: [
    {
      read: {
        call: "flowsfixture.mail.read:1@default",
        with: { id: "${ $workflow.input[0].data.id }" },
        export: exported("read"),
      },
    },
    {
      addRow: {
        call: "flowsfixture.table.row.add:1@default",
        with: { table, row: { From: "${ $context.read.from }", Amount: "${ $context.read.text | tonumber }" } },
        export: exported("addRow"),
      },
    },
    checkIf("checkIf", "${ $context.addRow.values.Amount > 1000 }", [
      {
        tell: {
          call: "flowsfixture.chat.message.send:1@default",
          with: { space: "finance", text: '${ "Invoice over 1,000 from \\($context.read.from)" }' },
          export: exported("tell"),
        },
      },
    ]),
  ],
});

/** Flows left on would start runs in the cases after this one: each case deletes its own. */
async function deleteFlows(request: APIRequestContext) {
  for (const flow of await capability<{ id: string }[]>(request, "automation.flow.list", { format: "document" })) {
    await request.post(`${SERVER}/workspace-api/capabilities/automation.flow.delete`, { data: { id: flow.id } });
  }
}
const until = async (what: string, done: () => Promise<boolean>) => {
  await expect.poll(done, { message: what, timeout: 20_000 }).toBe(true);
};
/** Sets the organization's own value of a setting, or removes it when `value` is left out. */
async function setting(request: APIRequestContext, key: string, value?: unknown) {
  const listed = await capability<{ key: string; own?: { version: number } }[]>(request, "admin.setting.list", {
    scope: "organization",
  });
  const version = listed.find((entry) => entry.key === key)?.own?.version ?? 0;
  await capability(request, "admin.setting.change", {
    key,
    expectedVersion: version,
    ...(value === undefined ? {} : { value }),
  });
}

test.describe("Flows in a workspace of one's own", () => {
  test.beforeEach(startEmpty);
  test.afterEach(async ({ request }) => deleteFlows(request));

  test("a switch with named terminal steps shows mutually exclusive paths and their guards", async ({
    page,
    request,
  }) => {
    const flow = await capability<IFlow>(request, "automation.flow.create", {
      definition: {
        document: head("route-review", "Review routes"),
        do: [
          {
            choose: {
              switch: [
                // oxlint-disable-next-line unicorn/no-thenable -- The workflow format requires then as the branch destination.
                { large: { when: "${ $workflow.input.total > 1000 }", then: "submit" } },
                // oxlint-disable-next-line unicorn/no-thenable -- The workflow format requires then as the branch destination.
                { changed: { then: "review" } },
              ],
            },
          },
          // oxlint-disable-next-line unicorn/no-thenable -- The workflow format requires then as the branch destination.
          { review: { set: { needsReview: true }, then: "exit" } },
          // oxlint-disable-next-line unicorn/no-thenable -- The workflow format requires then as the branch destination.
          { submit: { set: { needsReview: false }, then: "exit" } },
        ],
      },
    });
    await page.goto(`/#/flows/f/${flow.id}`);
    const paths = page.locator(".fl-terminal .fl-path");
    await expect(paths).toHaveCount(2);
    await expect(paths.first().locator("[data-pointer]")).toHaveAttribute("data-pointer", "/do/2/submit");
    await expect(paths.last()).toContainText("Stop for review");
    await page.locator('[data-pointer="/do/0/choose"]').click();
    await page.getByText("Full condition", { exact: true }).click();
    await expect(page.locator(".fl-terminal-list code")).toContainText("$workflow.input.total > 1000");
  });

  test("FAT-01: Studio opens from the launcher and Chat, on Discover, Flows and Activity", async ({
    page,
    request,
  }) => {
    await openProduct(page, "Studio");
    const nav = page.getByRole("navigation", { name: "Studio", exact: true });
    await expect(nav.getByRole("link", { name: "Skills" })).toHaveCount(0);
    await expect(nav.getByRole("link", { name: "Discover" })).toHaveAttribute("aria-current", "page");
    await expect(page.getByRole("heading", { name: "Automate your work", level: 1 })).toBeVisible();
    await nav.getByRole("link", { name: "Flows" }).click();
    await expect(page.getByRole("heading", { name: "Flows", level: 1 })).toBeVisible();
    await page.getByRole("navigation", { name: "Flows" }).getByRole("link", { name: "Activity" }).click();
    await expect(
      page.getByRole("navigation", { name: "Flows" }).getByRole("link", { name: "Activity" }),
    ).toHaveAttribute("aria-current", "page");

    // The quick panel belongs to Chat, including when a document editor is installed.
    const doc = await tool(request, "office_document_create", { kind: "doc", name: "Minutes", text: "Agenda" });
    await page.goto(`/#/file/${doc.id}`);
    await expect(page.getByRole("textbox", { name: "File name" })).toHaveValue("Minutes");
    await expect(page.getByRole("button", { name: "Studio", exact: true })).toHaveCount(0);
    await page.goto("/#/chat");
    await page.getByRole("button", { name: "Studio", exact: true }).click();
    const panel = page.getByRole("complementary", { name: "Studio" });
    await expect(panel.getByRole("tab", { name: "Discover" })).toHaveAttribute("aria-selected", "true");
    await expect(panel.getByRole("button", { name: "Start from scratch" })).toBeVisible();
    await panel.getByRole("tab", { name: "Discover" }).focus();
    await page.keyboard.press("ArrowRight");
    await expect(panel.getByRole("tab", { name: "Flows", exact: true })).toBeFocused();
    await expect(panel.getByText("No flows yet.")).toBeVisible();
    await panel.getByRole("tab", { name: "Activity" }).click();
    await expect(panel.getByRole("combobox", { name: "Flow" })).toHaveValue("");
    await panel.getByRole("link", { name: "Open Studio" }).click();
    await expect(
      page.getByRole("navigation", { name: "Flows" }).getByRole("link", { name: "Activity" }),
    ).toHaveAttribute("aria-current", "page");
  });

  test("Studio opens approval starters from Discover in the Approval Center", async ({ page }) => {
    await page.goto("/#/flows");
    await page.getByRole("link", { name: /Customize in Approval Center: Expense Claim/i }).click();
    await expect(page).toHaveURL(/#\/approvals\/templates\?starter=expense-claim$/);
    await expect(page.getByRole("heading", { name: "Approval templates" })).toBeVisible();
    await expect(page.getByRole("textbox", { name: "Template name" })).toHaveValue(/expense claim/i);
  });

  test("Studio shows Chinese starter and action labels while keeping the published IDs", async ({ page, request }) => {
    const flow = await capability<IFlow>(request, "automation.flow.create", {
      definition: {
        document: head("labels", "Localized labels"),
        do: [],
      },
    });
    await setLanguage(request, "zh-CN");
    try {
      await page.goto(`/#/flows/f/${flow.id}`);
      await page.locator('[data-pointer="starter"]').click();
      const starts = page.getByRole("combobox", { name: "触发方式" });
      await starts.selectOption({ label: "应用事件" });
      const events = page.getByRole("dialog", { name: "应用事件" });
      const apps = events.getByRole("combobox", { name: "全部应用" });
      await apps.click();
      const filter = page.getByPlaceholder("搜索“全部应用”");
      const groups = page.getByRole("group", { name: "分类", exact: true });
      await groups.getByRole("button", { name: "沟通协作" }).click();
      await expect(page.getByRole("option", { name: "日历", exact: true })).toBeVisible();
      await expect(page.getByRole("option", { name: "智能助手", exact: true })).toHaveCount(0);
      await expect(filter).toBeFocused();
      await filter.fill("日历");
      await filter.press("Escape");
      await expect(events).toBeVisible();
      await expect(apps).toBeFocused();
      await expect(apps).toHaveText("全部应用");
      await events.getByRole("searchbox").fill("copilot.skill.created");
      await expect(events.locator(".fl-option")).toContainText("技能已创建");
      await events.getByRole("searchbox").fill("开会前");
      await expect(events.locator(".fl-option-title").first()).toHaveText("会议到达设定的触发时间");
      await events.getByRole("searchbox").fill("calendar.occurrence.due");
      await events.getByRole("button", { name: /^会议到达设定的触发时间/ }).click();
      await expect(starts.locator("option:checked")).toHaveText("会议到达设定的触发时间");
      await expect(page.locator(".fl-starter")).not.toContainText("calendar.occurrence.due");
      await page.getByRole("button", { name: "选择步骤" }).click();
      const search = page.getByRole("searchbox", { name: "搜索步骤" });
      await expect(page.getByRole("region", { name: "推荐下一步" })).toContainText("根据会议信息决定是否继续");
      for (const [query, label] of [
        ["发邮件", "发送邮件"],
        ["send email", "发送邮件"],
        ["发起审批", "请求批准"],
        ["如果", "检查条件"],
        ["判断", "检查条件"],
        ["循环", "对每一项"],
        ["延迟", "等待"],
        ["新增一行", "添加记录"],
        ["Branch", "检查条件"],
      ]) {
        await search.fill(query);
        await expect(page.locator(".fl-option-title").first(), query).toHaveText(label);
      }
      for (const [id, label] of [
        ["workspace.startpage.get", "查看起始页"],
        ["workspace.request.list", "列出工作区请求"],
        ["office.doc.image.place", "在文档中插入图片"],
      ]) {
        await search.fill(id);
        const option = page.locator(".fl-option").filter({ hasText: label });
        await expect(option).toBeVisible();
        await expect(option).not.toContainText(id);
        await expect(option.locator(".fl-option-line")).toHaveText(/\p{Script=Han}/u);
      }
      await search.fill("插入文末");
      await expect(page.locator(".fl-option").filter({ hasText: "在文档中插入图片" })).toBeVisible();
      await search.fill("calendar.timezone.list");
      const choice = page.getByRole("button", { name: /^查看时区列表/ });
      await expect(choice).toBeVisible();
      await search.fill("list timezone");
      await expect(choice).toBeVisible();
      await search.fill("查看时区列表");
      await choice.click();
      await expect(page.getByRole("heading", { name: "查看时区列表" })).toBeVisible();
      const details = page.locator(".fl-panel-form details").filter({ hasText: "操作详情" });
      await details.locator("summary").first().click();
      await expect(details.locator("p")).toContainText("时区数据库的版本");
      await expect(details).not.toContainText("Lists the IANA time zones");
      await expect(details.locator("code")).toBeHidden();
      await details.getByText("技术详情", { exact: true }).click();
      await expect(details.locator("code")).toHaveText("calendar.timezone.list");
      await expect
        .poll(async () => (await capability<IFlow>(request, "automation.flow.get", { id: flow.id })).definition)
        .toMatchObject({
          schedule: { on: { one: { with: { type: "calendar.occurrence.due" } } } },
          do: [expect.anything()],
        });
      const saved = await capability<IFlow>(request, "automation.flow.get", { id: flow.id });
      expect(Object.values(saved.definition.do[0])).toContainEqual(
        expect.objectContaining({ call: "calendar.timezone.list:1@default" }),
      );
      await page.reload();
      await expect(page.locator(".fl-card-title").filter({ hasText: "查看时区列表" })).toBeVisible();
    } finally {
      await resetPreferences({ request });
    }
  });

  test("Studio offers current site templates and preserves the choice in an older flow", async ({ page, request }) => {
    const flow = await capability<IFlow>(request, "automation.flow.create", {
      definition: {
        document: head("site-templates", "Site drafts"),
        do: [
          { first: { call: "sites.project.create:1@default", with: { name: "Handbook", template: "project" } } },
          { second: { call: "sites.project.create:1@default", with: { name: "Portfolio" } } },
        ],
      },
    });
    await page.goto(`/#/flows/f/${flow.id}`);
    const picker = page.locator(".fl-panel-form").getByRole("combobox", { name: "Template" });
    await page.locator('[data-pointer="/do/0/first"]').click();
    await expect(picker).toHaveText("project");
    await page.locator('[data-pointer="/do/1/second"]').click();
    await picker.click();
    const options = page.getByRole("listbox");
    await expect(options.getByRole("option")).toHaveCount(22); // Choose, blank and the 20 gallery entries.
    await expect(options.getByRole("option", { name: "project", exact: true })).toHaveCount(0);
    const search = page.getByPlaceholder("Search in Template");
    await search.fill("studio");
    await options.getByRole("option", { name: "studio", exact: true }).click();
    await expect
      .poll(async () => (await capability<IFlow>(request, "automation.flow.get", { id: flow.id })).definition)
      .toMatchObject({
        do: [{ first: { with: { template: "project" } } }, { second: { with: { template: "studio" } } }],
      });
  });

  test("Studio translates action inputs and keeps the selected API value in the draft", async ({ page, request }) => {
    const flow = await capability<IFlow>(request, "automation.flow.create", {
      definition: {
        document: head("inputs", "请求列表"),
        do: [{ list: { call: "workspace.request.list:1@default", with: {} } }],
      },
    });
    await setLanguage(request, "zh-CN");
    try {
      await page.goto(`/?pack=slack#/flows/f/${flow.id}`);
      await page.locator(".fl-card-title").filter({ hasText: "列出工作区请求" }).click();
      const panel = page.locator(".fl-panel-form");
      await panel.getByText("操作详情", { exact: true }).click();
      await expect(panel).toContainText("默认显示最近的 50 条");
      await expect(panel).toContainText("选择自己提交、待自己处理或已亲自处理的请求");
      await expect(panel).not.toContainText("The caller's own requests");
      const role = panel.getByRole("combobox", { name: "范围" });
      await role.selectOption({ label: "待我处理" });
      const states = panel.getByRole("group", { name: "请求状态" });
      await states.getByRole("checkbox", { name: "等待中" }).check();
      await states.getByRole("checkbox", { name: "已批准" }).check();
      await expect
        .poll(async () => (await capability<IFlow>(request, "automation.flow.get", { id: flow.id })).definition.do[0])
        .toMatchObject({ list: { with: { role: "decider", states: ["waiting", "approved"] } } });
      const line = page.locator(".fl-card-line").filter({ hasText: "待我处理" });
      await expect(line).toContainText("范围");
      await expect(line).toContainText("已批准");
      await expect(line).not.toContainText("waiting");
    } finally {
      await resetPreferences({ request });
    }
  });

  test("Studio translates nested settings, nullable numbers and user-defined AI field controls", async ({
    page,
    request,
  }) => {
    const flow = await capability<IFlow>(request, "automation.flow.create", {
      definition: {
        document: head("field-catalog", "字段设置"),
        do: [
          { group: { call: "organization.group.create:1@default", with: { name: "Research" } } },
          { delay: { call: "mail.undo.preference.update:1@default", with: { seconds: null } } },
          {
            extract: {
              call: "automation.ai.extract:1@default",
              with: { text: "Invoice", fields: { invoiceTotal: { type: "number" } } },
            },
          },
          { writeNode: { call: "automation.datanode.write:1@default", with: {} } },
        ],
      },
    });
    await setLanguage(request, "zh-CN");
    try {
      await page.goto(`/#/flows/f/${flow.id}`);
      const panel = page.locator(".fl-panel-form");
      await page.locator('[data-pointer="/do/0/group"]').click();
      await expect(panel).toContainText("选择自由加入、申请加入或仅限受邀者");
      await panel.getByRole("combobox", { name: "加入规则" }).selectOption({ label: "申请加入" });
      await expect(page.locator('[data-pointer="/do/0/group"]')).toContainText("加入规则：申请加入");
      await page.locator('[data-pointer="/do/1/delay"]').click();
      const delay = panel.getByRole("combobox", { name: "撤回时限" });
      await expect(delay.locator("option:checked")).toHaveText("恢复默认值");
      await delay.selectOption({ label: "20 秒" });
      await page.locator('[data-pointer="/do/2/extract"]').click();
      await expect(panel.locator(".fl-pair > input").first()).toHaveValue("invoiceTotal");
      await expect(panel).toContainText("描述模型要查找的内容");
      await expect(panel).not.toContainText("What the model looks for");
      await panel.getByRole("combobox", { name: "类型", exact: true }).selectOption({ label: "日期" });
      await expect
        .poll(async () => (await capability<IFlow>(request, "automation.flow.get", { id: flow.id })).definition.do)
        .toMatchObject([
          { group: { with: { settings: { joinPolicy: "ask" } } } },
          { delay: { with: { seconds: 20 } } },
          { extract: { with: { fields: { invoiceTotal: { type: "date" } } } } },
          { writeNode: { call: "automation.datanode.write:1@default" } },
        ]);
      await page.locator('[data-pointer="/do/3/writeNode"]').click();
      await expect(panel.locator(".fl-panel-note")).toContainText("会影响工作区外部");
      await expect(panel.locator(".fl-ds-step-form")).not.toContainText("reaches outside the workspace");
    } finally {
      await resetPreferences({ request });
    }
  });

  test("Studio keeps field definitions together and step actions reachable at narrow widths (FLW-012)", async ({
    page,
    request,
  }) => {
    const flow = await capability<IFlow>(request, "automation.flow.create", {
      definition: {
        document: head("triage", "Export triage"),
        do: [
          {
            extract: {
              call: "automation.ai.extract:1@default",
              with: {
                text: "Export failed",
                fields: {
                  version: { type: "string", description: "App version" },
                  platform: { type: "string" },
                },
              },
              export: exported("extract"),
            },
          },
          {
            classify: {
              call: "automation.ai.classify:1@default",
              with: { text: "Export failed", categories: ["Export", "Login"] },
            },
          },
          { review: { call: "automation.announcement.review:1@default", with: {} } },
        ],
      },
    });
    await page.goto(`/#/flows/f/${flow.id}`);
    const panel = page.getByRole("complementary", { name: "Step" });
    const pick = (pointer: string) => page.locator(`[data-pointer="${pointer}"]`).click();
    await pick("/do/0/extract");
    const first = panel.locator(".fl-record").first();
    await expect(first).toHaveAccessibleName("version");
    const name = first.getByRole("textbox", { name: "Name", exact: true });
    const type = first.getByRole("combobox", { name: "Type" });
    const description = first.getByRole("textbox", { name: "Description" });
    await expect(type).toHaveValue("string");
    expect((await name.boundingBox())!.y).toEqual((await type.boundingBox())!.y);
    expect((await description.locator("..").boundingBox())!.width).toBeGreaterThan((await name.boundingBox())!.width);
    await name.selectText();
    await page.keyboard.type("platform");
    await expect(first.getByRole("alert")).toContainText("This name is already in use.");
    expect((await name.boundingBox())!.y).toEqual((await type.boundingBox())!.y);
    await page.keyboard.type("Code");
    await expect(panel.getByRole("alert")).toHaveCount(0);
    await expect(name).toBeFocused();
    await name.press("Tab");
    await expect(first).toHaveAccessibleName("platformCode");
    await type.selectOption({ label: "Number" });
    await panel.getByRole("button", { name: "Add a field" }).click();
    await panel.getByRole("button", { name: "Remove platform", exact: true }).click();
    await expect
      .poll(async () => (await capability<IFlow>(request, "automation.flow.get", { id: flow.id })).definition.do[0])
      .toEqual({
        extract: {
          call: "automation.ai.extract:1@default",
          with: {
            text: "Export failed",
            fields: {
              platformCode: { type: "number", description: "App version" },
              field3: { type: "string" },
            },
          },
          export: exported("extract"),
        },
      });

    for (const width of [960, 390, 320]) {
      await page.setViewportSize({ width, height: 844 });
      for (const pointer of ["/do/1/classify", "/do/2/review", "/do/0/extract"]) {
        await pick(pointer);
        await expect(panel).toHaveJSProperty("scrollTop", 0);
        expect(await panel.evaluate((element) => element.scrollWidth - element.clientWidth)).toBe(0);
        await expect(panel.getByRole("button", { name: "Remove step" })).toBeInViewport({ ratio: 1 });
        await panel.evaluate((element) => {
          element.scrollTop = element.scrollHeight;
        });
      }
    }
  });

  test("Studio commits a complete field name without renaming a sibling or losing a required input (FLW-012)", async ({
    page,
    request,
  }) => {
    const flow = await capability<IFlow>(request, "automation.flow.create", {
      definition: {
        document: head("rename", "Rename fields"),
        input: {
          schema: {
            format: "json",
            document: {
              type: "object",
              required: ["cost"],
              properties: { version: { type: "string" }, cost: { type: "number" } },
            },
          },
        },
        do: [{ keep: { set: { version: "v1", platform: "macOS" } } }],
      },
    });
    await page.goto(`/#/flows/f/${flow.id}`);
    await page.locator('[data-pointer="/do/0/keep"]').click();
    const field = page.getByRole("textbox", { name: "Name of a field of keep" }).nth(1);
    await field.selectText();
    await page.keyboard.type("version");
    await expect(field).toHaveAttribute("aria-invalid", "true");
    await field.press("Tab");
    await expect(field).toHaveValue("platform");
    await field.selectText();
    await page.keyboard.type("2026Cost");
    await field.press("Tab");
    const saved = async () => (await capability<IFlow>(request, "automation.flow.get", { id: flow.id })).definition;
    await expect
      .poll(async () => (await saved()).do)
      .toEqual([{ keep: { set: { version: "v1", "2026Cost": "macOS" } } }]);
    // The name commits between pointer down and click. Integer keys must not move another row under the pointer.
    await field.fill("2026");
    await page.getByRole("button", { name: "Remove 2026Cost" }).click();
    await expect.poll(async () => (await saved()).do).toEqual([{ keep: { set: { version: "v1" } } }]);

    await page.locator('[data-pointer="starter"]').click();
    const input = page.locator(".fl-manual-input").getByRole("textbox", { name: "Name" }).nth(1);
    await input.selectText();
    await page.keyboard.type("2026Cost");
    await input.press("Enter");
    await expect
      .poll(async () => (await saved()).input)
      .toEqual({
        schema: {
          format: "json",
          document: {
            type: "object",
            required: ["2026Cost"],
            properties: { version: { type: "string" }, "2026Cost": { type: "number" } },
          },
        },
      });
    await input.fill("2026");
    await input.press("Tab");
    await expect(input).toHaveValue("2026");
    await expect(page.locator(".fl-manual-input").nth(1).getByRole("checkbox")).toBeChecked();
  });

  test("switching from Contains back to equality preserves boolean values", async ({ page, request }) => {
    const flow = await capability<IFlow>(request, "automation.flow.create", {
      definition: {
        document: head("urgent", "Review urgent work"),
        input: {
          schema: {
            format: "json",
            document: { type: "object", properties: { urgent: { type: "boolean", title: "Urgent" } } },
          },
        },
        do: [checkIf("priority", "${ $workflow.input.urgent == true }", [{ notify: { set: { urgent: true } } }])],
      },
    });
    await page.goto(`/#/flows/f/${flow.id}`);
    const branch = page.locator(".fl-branch-head");
    await branch.locator(".fl-card").click();
    const panel = page.getByRole("complementary", { name: "Step" });
    const operator = panel.getByRole("combobox", { name: "Comparison" });
    const choice = panel.getByRole("combobox", { name: "Value", exact: true });
    await expect(choice).toHaveValue("true");
    await operator.selectOption("contains");
    await operator.selectOption("==");
    await expect(choice).toHaveValue("true");
    await expect(branch).toContainText("Urgent = Yes");
    await operator.selectOption("contains");
    await panel.getByRole("textbox", { name: "Value", exact: true }).fill("other");
    await operator.selectOption("!=");
    await expect(choice).toHaveValue("");
    await expect(page.getByRole("switch")).toBeDisabled();
    await choice.selectOption("false");
    await expect(page.getByRole("switch")).toBeEnabled();
    await page.reload();
    await expect(branch).toContainText("Urgent ≠ No");
  });

  test("Check if checks every rule, previews the boundary and highlights the path that ran", async ({
    page,
    request,
  }) => {
    const flow = await capability<IFlow>(request, "automation.flow.create", {
      definition: {
        document: head("review-amount", "Review expenses"),
        input: {
          schema: {
            format: "json",
            document: {
              type: "object",
              required: ["amount"],
              properties: { amount: { type: "number", title: "Expense amount" } },
            },
          },
        },
        do: [],
      },
    });
    await page.goto(`/#/flows/f/${flow.id}`);
    await page.getByRole("button", { name: "Choose a step" }).click();
    await page
      .getByRole("dialog", { name: "Add a step" })
      .getByRole("button", { name: /^Check if/ })
      .click();
    const panel = page.getByRole("complementary", { name: "Step" });
    const toggle = page.getByRole("switch");
    const branch = page.locator(".fl-branch-head");
    await expect(branch).toContainText("Condition not set");
    await expect(toggle).toBeDisabled();
    const compare = async (operator: string, value: string) => {
      await panel.getByRole("button", { name: "Insert a variable" }).click();
      await page
        .getByRole("dialog", { name: "Insert a variable" })
        .getByRole("button", { name: /Expense amount/ })
        .click();
      await panel.getByRole("combobox", { name: "Comparison" }).last().selectOption(operator);
      await panel.getByRole("spinbutton", { name: "Value" }).last().fill(value);
    };
    await compare(">", "1000");
    await expect(toggle).toBeEnabled();
    await panel.getByRole("button", { name: "Add condition" }).click();
    await expect(toggle).toBeDisabled();
    await compare("<", "2000");
    await expect(branch).toContainText("Expense amount > 1000 and Expense amount < 2000");
    await panel.getByRole("button", { name: "Match any (OR)" }).click();
    await expect(branch).toContainText("Expense amount > 1000 or Expense amount < 2000");
    await panel.getByRole("button", { name: "Match all (AND)" }).click();
    await expect(toggle).toBeEnabled();
    await page.reload();
    await expect(branch).toContainText("Expense amount > 1000 and Expense amount < 2000");
    await page.getByRole("button", { name: "Test run", exact: true }).click();
    const testRun = page.getByRole("complementary", { name: "Test run" });
    const amount = testRun.getByRole("spinbutton", { name: /Expense amount/ });
    await amount.fill("1000");
    await expect(testRun.getByRole("status")).toContainText("Otherwise");
    await amount.fill("1001");
    await expect(testRun.getByRole("status")).toContainText("If true");
    await expect(page.locator(".fl-path-match")).toHaveCount(0);
    await testRun.getByRole("button", { name: "Start test run" }).click();
    await expect(page.getByRole("region", { name: "If true" }).locator(".fl-path-match")).toHaveText("Matched");
    await expect(branch).toContainText("Done");
    await branch.locator(".fl-card").click();
    await expect(testRun).toContainText("Took If true");
    // Only a finished run yields to the next input preview. Its last step can finish first.
    await expect(testRun.getByRole("status")).toContainText("Done");
    await amount.fill("2000");
    await expect(testRun.getByRole("status")).toContainText("Otherwise");
    await expect(page.locator(".fl-path-match")).toHaveCount(0);
    await page.getByRole("button", { name: "Test run", exact: true }).click();
    await branch.locator(".fl-card").click();
    await panel.getByRole("button", { name: "Remove condition" }).last().click();
    await expect(panel.getByRole("combobox", { name: "Comparison" })).toHaveCount(1);
    await panel.getByRole("button", { name: "Add a path" }).click();
    await expect(branch).toContainText("3 paths");
    await expect(toggle).toBeDisabled();
    await page.setViewportSize({ width: 390, height: 844 });
    await expect(page.locator(".fl-path")).toHaveCount(3);
    await expect
      .poll(() => page.locator(".fl-canvas").evaluate((canvas) => canvas.scrollWidth - canvas.clientWidth))
      .toBe(0);
  });

  test("Check if keeps grouped comparisons, opens deeper paths and follows them in a test run", async ({
    page,
    request,
  }) => {
    const flow = await capability<IFlow>(request, "automation.flow.create", {
      definition: {
        document: head("review-path", "Review expenses"),
        input: {
          schema: {
            format: "json",
            document: {
              type: "object",
              required: ["amount"],
              properties: { amount: { type: "number", title: "Expense amount" } },
            },
          },
        },
        do: [
          checkIf(
            "review",
            "${ $workflow.input.amount > 0 and ($workflow.input.amount < 500 or $workflow.input.amount > 1000) }",
            [
              checkIf(
                "budget",
                "${ $workflow.input.amount > 5000 }",
                [
                  checkIf(
                    "audit",
                    "${ $workflow.input.amount > 10000 }",
                    [{ record: { set: { status: "Audit" } } }],
                    ["Audit", "Finance"],
                  ),
                ],
                ["Large expense", "Small expense"],
              ),
            ],
            ["Review", "Standard"],
          ),
        ],
      },
    });
    await page.goto(`/#/flows/f/${flow.id}`);
    const first = page.locator(".fl-branch-head").first();
    await first.locator(".fl-card").click();
    const panel = page.getByRole("complementary", { name: "Step" });
    const group = panel.locator(".fl-rule-group");
    await group.getByRole("button", { name: "Match all (AND)" }).click();
    await expect(first).toContainText("and (Expense amount < 500 and Expense amount > 1000)");
    await expect(page.getByRole("switch")).toBeEnabled();
    await page.reload();
    await expect(first).toContainText("and (Expense amount < 500 and Expense amount > 1000)");
    await first.locator(".fl-card").click();
    await group.getByRole("button", { name: "Match any (OR)" }).click();
    await group.getByRole("button", { name: "Add a group" }).click();
    await expect(page.getByRole("switch")).toBeDisabled();
    await group.locator(".fl-rule-group").getByRole("button", { name: "Remove group" }).click();
    await expect(page.getByRole("switch")).toBeEnabled();
    await expect(page.locator(".fl-path")).toHaveCount(4);
    await page.setViewportSize({ width: 390, height: 844 });
    await expect
      .poll(() => page.locator(".fl-canvas").evaluate((canvas) => canvas.scrollWidth - canvas.clientWidth))
      .toBe(0);
    await page.setViewportSize({ width: 1280, height: 900 });
    await page.getByRole("button", { name: /Open branch/ }).click();
    const nav = page.getByRole("navigation", { name: "Branch navigation" });
    await expect(nav).toContainText("Large expense");
    await expect(page.locator(".fl-path")).toHaveCount(2);
    await nav.getByRole("button", { name: "Entire flow" }).click();
    await expect(page.locator(".fl-enter")).toBeVisible();
    await page.getByRole("button", { name: "Test run", exact: true }).click();
    const testRun = page.getByRole("complementary", { name: "Test run" });
    const amount = testRun.getByRole("spinbutton", { name: /Expense amount/ });
    await amount.fill("500");
    await expect(testRun.getByRole("status")).toContainText("Standard");
    await amount.fill("10001");
    await expect(testRun.getByRole("status")).toContainText("Review → Large expense → Audit");
    await testRun.getByRole("button", { name: "Start test run" }).click();
    await expect(page.locator(".fl-path-match")).toHaveCount(3);
    await expect(page.locator(".fl-enter")).toHaveCount(0);
    await expect(page.getByRole("region", { name: "Audit" }).locator(".fl-path-match")).toBeVisible();
  });

  test("Check if enables comparison fields after a variable is chosen and saves the comparison", async ({
    page,
    request,
  }) => {
    const definition = invoices("table");
    definition.do = [definition.do[0], checkIf("condition", "${ true }", [])];
    const flow = await capability<IFlow>(request, "automation.flow.create", { definition });
    await page.goto(`/#/flows/f/${flow.id}`);
    await page.locator('[data-pointer="/do/1/condition"]').click();
    const panel = page.getByRole("complementary", { name: "Step" });
    const operator = panel.getByRole("combobox", { name: "Comparison" });
    const value = panel.getByRole("textbox", { name: "Value" });
    await expect(operator).toBeDisabled();
    await expect(value).toBeDisabled();
    await panel.getByRole("button", { name: "Insert a variable" }).click();
    const picker = page.getByRole("dialog", { name: "Insert a variable" });
    await picker.getByRole("searchbox").fill("subject");
    await picker.getByRole("button", { name: "read › subject", exact: true }).click();
    await operator.selectOption({ label: "contains" });
    await value.fill("invoice");
    await expect
      .poll(async () => (await capability<IFlow>(request, "automation.flow.get", { id: flow.id })).definition.do[1])
      .toEqual(checkIf("condition", '${ ($context.read.subject | tostring | contains("invoice")) }', []));
  });

  test("Studio translates nested alternatives in a JSON field guide and the card summary", async ({
    page,
    request,
  }) => {
    const flow = await capability<IFlow>(request, "automation.flow.create", {
      definition: {
        document: head("recipient-guide", "转发预览"),
        do: [
          {
            preview: {
              call: "chat.forward.preview:1@default",
              with: {
                recipients: [{ recipient: { kind: "me" } }],
                conversation: "sample",
                message: "example",
              },
            },
          },
        ],
      },
    });
    await setLanguage(request, "zh-CN");
    try {
      await page.goto(`/#/flows/f/${flow.id}`);
      const card = page.locator('[data-pointer="/do/0/preview"]');
      await expect(card).toContainText("类型：我");
      await card.click();
      const guide = page.locator(".fl-json-fields");
      await guide.getByText("JSON 字段说明").click();
      await expect(guide).toContainText("我 · 成员 · 会话 · 目标 · 外部人员");
      await expect(guide).toContainText("从收件人搜索结果获取成员");
      await expect(guide).not.toContainText("outsidePerson");
    } finally {
      await resetPreferences({ request });
    }
  });

  test("My flows opens the first draft and Activity refreshes runs without losing its filters", async ({
    page,
    request,
  }) => {
    await page.setViewportSize({ width: 1440, height: 747 });
    await page.goto("/#/flows/mine");
    const nav = page.getByRole("navigation", { name: "Studio", exact: true });
    await expect(nav.getByRole("link", { name: "Flows" })).toHaveCSS("width", "218px");
    await expect(nav.getByRole("link", { name: "Flows" })).toHaveCSS("height", "44px");
    await expect(page.getByRole("heading", { name: "No flows yet." })).toBeVisible();
    await page.getByRole("button", { name: "Start from scratch" }).click();
    await expect(page.getByRole("button", { name: "Choose a step" })).toBeVisible();
    const draftId = new URL(page.url()).hash.split("/").at(-1)!;
    await page.setViewportSize({ width: 390, height: 844 });
    await page.goto("/#/flows/activity");
    const flowFilter = page.getByRole("combobox", { name: "Flow" });
    await flowFilter.selectOption(draftId);

    const flow = await capability<IFlow>(request, "automation.flow.create", {
      definition: {
        document: head("refresh", "Refresh fixture"),
        do: [{ list: { call: "flowsfixture.chat.message.list:1@default", with: { space: "finance" } } }],
      },
    });
    const run = await capability<{ run: string }>(request, "automation.flow.run", {
      id: flow.id,
      mode: "test",
      revision: flow.draftRevision,
    });
    await expect
      .poll(async () => (await capability<{ state: string }>(request, "automation.run.get", { id: run.run })).state)
      .toBe("done");

    const state = page.getByRole("combobox", { name: "State" });
    await state.selectOption("failed");
    await expect(page.getByRole("heading", { name: "No runs match these filters." })).toBeVisible();
    await page.getByRole("button", { name: "Refresh" }).click();
    await expect(state).toHaveValue("failed");
    await expect(flowFilter).toHaveValue(draftId);
    await expect(page.getByRole("heading", { name: "No runs match these filters." })).toBeVisible();
    await page.getByRole("button", { name: "Clear filters" }).click();
    await expect(page.locator(`a[href="#/flows/r/${run.run}"]`)).toHaveText("Refresh fixture");
    await flowFilter.selectOption(flow.id);
    await expect(page.locator("html")).toHaveJSProperty("scrollWidth", 390);
  });

  test("Studio finds a meeting template by either topic and narrows approval templates", async ({ page, request }) => {
    await page.goto("/#/flows");
    const categories = page.getByRole("group", { name: "Template categories" });
    const search = page.getByRole("searchbox", { name: "Search templates" });
    await search.fill("follow-up email");
    for (const name of ["Meetings", "Email follow-up"]) {
      await categories.getByRole("button", { name }).click();
      await expect(page.locator(".fl-template h3")).toHaveText(["Review a follow-up email from my meeting"]);
    }
    await categories.getByRole("button", { name: "Approval workflows" }).click();
    await expect(page.locator(".fl-template")).toHaveCount(0);
    await search.fill("expense claim");
    await expect(page.locator(".fl-template h3")).toHaveText([/expense claim/i]);
    await categories.getByRole("button", { name: "Clear filters" }).click();
    await expect(search).toHaveValue("");
    await expect(categories.getByRole("button", { name: "All templates" })).toHaveAttribute("aria-pressed", "true");
    await setLanguage(request, "zh-CN");
    try {
      await page.reload();
      await page.getByRole("searchbox", { name: "搜索模板" }).fill("自动汇总");
      await expect(page.locator(".fl-template h3")).toHaveText(["费用报销"]);
    } finally {
      await resetPreferences({ request });
    }
  });

  test("Studio reuses capability details across lookups and counts each matching flow once", async ({
    page,
    request,
  }) => {
    const zones = { call: "calendar.timezone.list:1@default", with: {} };
    const flow = await capability<IFlow>(request, "automation.flow.create", {
      definition: {
        document: head("zones", "Check time zones"),
        do: [{ first: zones }, checkIf("condition", "${ true }", [{ nested: zones }])],
      },
    });
    await page.goto("/#/flows/catalog");
    const main = page.getByRole("main");
    await expect(main.locator(".fl-option").first()).toBeVisible();
    const requests: string[] = [];
    page.on("request", (request) => {
      const endpoint = request.url().split("/").at(-1);
      if (endpoint && ["automation.flow.list", "automation.template.list", "capabilities"].includes(endpoint))
        requests.push(endpoint);
    });
    const details = page.getByRole("dialog");
    for (const id of ["calendar.occurrence.due", "calendar.timezone.list", "office.document.create"]) {
      await main.getByRole("searchbox").fill(id);
      await main.locator(".fl-option").first().click();
      const match = id === "calendar.timezone.list";
      await expect(details.getByRole("heading", { name: match ? "Used in 1 flow" : "Used in 0 flows" })).toBeVisible();
      await expect(details.getByRole("link", { name: "Check time zones" })).toHaveCount(match ? 1 : 0);
      if (id === "calendar.occurrence.due") expect(requests).not.toContain("capabilities");
      await details.getByRole("button", { name: "Close", exact: true }).click();
    }
    expect(requests.sort()).toEqual(["automation.flow.list", "automation.template.list", "capabilities"]);

    await main.getByRole("searchbox").fill("calendar.timezone.list");
    await main.locator(".fl-option").first().click();
    await expect(details.getByRole("link", { name: "Check time zones" })).toBeVisible();
    await capability(request, "automation.flow.update", {
      id: flow.id,
      expectedRevision: flow.draftRevision,
      definition: { ...flow.definition, do: [] },
    });
    await expect(details.getByRole("heading", { name: "Used in 0 flows" })).toBeVisible();
  });

  test("Studio browses app events, opens a draft and reuses a favorite step on a phone", async ({
    page,
    request,
  }, info) => {
    await page.goto("/#/flows");
    await page.getByRole("link", { name: "Capability library" }).click();
    const main = page.getByRole("main");
    await expect(main.locator(".fl-option").first()).toBeVisible();
    await info.attach("studio-capability-library", {
      body: await page.locator(".fl-main").screenshot(),
      contentType: "image/png",
    });
    const firstBatch = await main.locator(".fl-option").count();
    expect(firstBatch).toBeLessThan(100);
    await main.getByRole("button", { name: "Show more", exact: true }).click();
    expect(await main.locator(".fl-option").count()).toBeGreaterThan(firstBatch);
    await main.getByRole("button", { name: "Show all apps" }).click();
    await main.getByRole("button", { name: /^Calendar .*events/ }).click();
    const apps = main.getByRole("combobox", { name: "All apps" });
    await expect(apps).toHaveText("Calendar");
    await apps.click();
    const search = page.getByPlaceholder("Search in All apps");
    const groups = page.getByRole("group", { name: "Categories", exact: true });
    await groups.getByRole("button", { name: "Files & docs" }).click();
    await expect(page.getByRole("option", { name: "Calendar", exact: true })).toHaveCount(0);
    await expect(page.getByRole("option", { name: "Drive", exact: true })).toBeVisible();
    await groups.getByRole("button", { name: "All", exact: true }).click();
    await expect(page.getByRole("option", { name: "Calendar", exact: true })).toBeVisible();
    await search.fill("no such app");
    await expect(page.locator(".fl-choice-popup")).toContainText("No matches");
    await search.press("Escape");
    await expect(apps).toBeFocused();
    await expect(apps).toHaveText("Calendar");
    await main.getByRole("combobox", { name: "All types" }).selectOption("event");
    await main.getByRole("searchbox").fill("calendar.occurrence.due");
    await main.locator(".fl-option").click();
    await page.getByRole("button", { name: "Create a flow with this" }).click();
    await expect(page).toHaveURL(/#\/flows\/f\//);
    const [flow] = await capability<IFlow[]>(request, "automation.flow.list", { format: "document" });
    expect(flow.enabled).toBe(false);
    expect(flow.definition.schedule).toMatchObject({ on: { one: { with: { type: "calendar.occurrence.due" } } } });
    await page.locator('[data-pointer="starter"]').click();
    await page.getByRole("button", { name: "Change event" }).click();
    await info.attach("studio-event-picker", {
      body: await page.getByRole("dialog", { name: "App event" }).screenshot(),
      contentType: "image/png",
    });
    await page.getByRole("searchbox", { name: "Search events" }).press("Escape");
    await expect(page.locator("#fl-starter")).toHaveValue("calendar.occurrence.due");
    await page.setViewportSize({ width: 390, height: 844 });
    await page.getByRole("button", { name: "Choose a step" }).click();
    const picker = page.getByRole("dialog", { name: "Add a step" });
    await picker.getByRole("button", { name: "Filters", exact: true }).click();
    await picker.getByRole("combobox", { name: "All apps" }).click();
    await groups.getByRole("button", { name: "Communication" }).click();
    await page.getByRole("option", { name: "Calendar", exact: true }).click();
    await expect(picker.getByRole("combobox", { name: "All apps" })).toHaveText("Calendar");
    await picker.getByRole("combobox", { name: "All types" }).selectOption("query");
    await picker.getByRole("searchbox").fill("calendar.timezone.list");
    await picker.getByRole("button", { name: /^Favorite / }).click();
    await info.attach("studio-phone-steps", { body: await picker.screenshot(), contentType: "image/png" });
    await picker.getByRole("button", { name: "Close" }).click();
    await page.getByRole("button", { name: "Choose a step" }).click();
    await picker.getByRole("button", { name: "Filters", exact: true }).click();
    await picker.getByRole("combobox", { name: "All items" }).selectOption("favorites");
    await expect(picker.locator(".fl-option")).toHaveCount(1);
    await expect(page.locator("html")).toHaveJSProperty("scrollWidth", 390);
    await picker.locator(".fl-option").click();
    await expect
      .poll(async () => (await capability<IFlow>(request, "automation.flow.get", { id: flow.id })).definition.do.length)
      .toBe(1);
    await page.goto("/#/flows/catalog");
    await main.getByRole("combobox", { name: "All items" }).selectOption("recent");
    await main.locator(".fl-option").first().click();
    await expect(page.getByRole("dialog").getByRole("link")).toHaveAttribute("href", `#/flows/f/${flow.id}`);
    await page.getByRole("button", { name: "Create a flow with this" }).click();
    await expect(page).toHaveURL(/#\/flows\/f\//);
    const drafts = await capability<IFlow[]>(request, "automation.flow.list", { format: "document" });
    const copy = drafts.find((item) => item.id !== flow.id)!;
    expect(copy.enabled).toBe(false);
    expect(JSON.stringify(copy.definition.do)).toContain("calendar.timezone.list:1@default");
  });

  test("Studio finds steps by everyday names without changing Common or the saved call", async ({ page, request }) => {
    await page.goto("/#/flows/catalog");
    const search = page.getByRole("searchbox", { name: "Search events and steps" });
    await search.fill("new row");
    await expect(page.locator(".fl-option-title").first()).toHaveText("A record is added to a table or named range");
    await search.fill("append row");
    await expect(page.locator(".fl-option-title").first()).toHaveText("Add a record");
    await page.getByRole("combobox", { name: "All items" }).selectOption("common");
    await expect(page.locator(".fl-option-title").filter({ hasText: "Add a record" })).toHaveCount(0);

    const flow = await capability<IFlow>(request, "automation.flow.create", {
      definition: { document: head("review", "Expenses"), do: [] },
    });
    await page.goto(`/#/flows/f/${flow.id}`);
    await page.getByRole("button", { name: "Choose a step" }).click();
    const picker = page.getByRole("dialog", { name: "Add a step" });
    for (const [query, label] of [
      ["if", "Check if"],
      ["iterate", "For each"],
      ["delay", "Wait"],
      ["request approval", "Ask for approval"],
    ]) {
      await picker.getByRole("searchbox").fill(query);
      await expect(picker.locator(".fl-option-title").first(), query).toHaveText(label);
    }
    await picker.getByRole("button", { name: /^Ask for approval/ }).click();
    await expect
      .poll(async () =>
        (await capability<IFlow>(request, "automation.flow.get", { id: flow.id })).definition.do.flatMap((step) =>
          Object.values(step).map((task) => task.call),
        ),
      )
      .toEqual(["automation.decision.ask:1@default"]);
  });

  test("Studio combines starter, app, status and nested step filters without matching unrelated flows", async ({
    page,
    request,
  }) => {
    await capability(request, "automation.flow.create", {
      definition: {
        document: head("nested", "Nested lookup"),
        do: [checkIf("condition", "${ true }", [{ zones: { call: "calendar.timezone.list:1@default", with: {} } }])],
      },
    });
    await capability(request, "automation.flow.create", { definition: { document: head("other", "Other"), do: [] } });
    await page.goto("/#/flows/mine");
    await page.getByRole("searchbox").fill("conditional branch");
    await expect(page.locator("tbody tr")).toHaveCount(1);
    await expect(page.locator("tbody tr")).toContainText("Nested lookup");
    await page.getByRole("combobox", { name: "All starters" }).selectOption("manual");
    await page.getByRole("combobox", { name: "All apps" }).selectOption({ label: "Calendar" });
    await page.getByRole("combobox", { name: "All step types" }).selectOption("query");
    await page.getByRole("combobox", { name: "Filter by" }).selectOption("draft");
    await page.getByRole("searchbox").fill("nested timezone");
    await expect(page.locator("tbody tr")).toHaveCount(1);
    await page.getByRole("button", { name: "Favorite Nested lookup" }).click();
    await page.getByRole("combobox", { name: "All step types" }).selectOption("action");
    await expect(page.locator("tbody tr")).toHaveCount(0);
    await page.getByRole("button", { name: "Clear filters" }).click();
    await expect(page.locator("tbody tr")).toHaveCount(2);
    await page.getByRole("combobox", { name: "All flows" }).selectOption("favorites");
    await expect(page.locator("tbody tr")).toHaveCount(1);
  });

  test("Studio filters drafts separately from enabled and turned-off flows", async ({ page, request }) => {
    await capability<IFlow>(request, "automation.flow.create", {
      definition: {
        document: head("statuses", "Status changes"),
        do: [{ list: { call: "calendar.timezone.list:1@default", with: {} } }],
      },
    });
    await page.goto("/#/flows/mine");
    const filter = page.getByRole("combobox", { name: "Filter by" });
    const row = page.getByRole("row", { name: /Status changes/ });
    await filter.selectOption("draft");
    await expect(row).toContainText("Draft");
    await row.getByRole("switch").click();
    await expect(page.getByText("No flows match this status.")).toBeVisible();
    await filter.selectOption("on");
    await expect(row.getByRole("switch")).toBeChecked();
    await row.getByRole("switch").click();
    await expect(row).toHaveCount(0);
    await filter.selectOption("off");
    await expect(row).toContainText("Off");
    await filter.selectOption("");
    await expect(page.getByRole("link", { name: "Status changes" })).toBeVisible();
  });

  test("flow tiles follow the starter and nested actions in order and update after an edit", async ({
    page,
    request,
  }) => {
    const flow = await capability<IFlow>(request, "automation.flow.create", {
      definition: {
        document: head("step-icons", "Calendar and Sheets"),
        do: [
          checkIf("check", "${ true }", [
            { first: { call: "calendar.timezone.list:1@default", with: {} } },
            { second: { call: "calendar.timezone.list:1@default", with: {} } },
          ]),
          { sheet: { call: "office.document.create:1@default", with: { kind: "sheet", name: "Results" } } },
        ],
      },
    });
    await page.goto("/#/flows/mine");
    const row = page.getByRole("row", { name: /Calendar and Sheets/ });
    const tile = row.getByRole("img");
    await expect(tile).toHaveAccessibleName("Started by a person · Check if · Calendar · Calendar · 1 more step");
    await expect(tile).toHaveCSS("width", "48px");
    await expect(tile.locator(".fl-mark-item")).toHaveCount(4);
    await tile.click();
    await page.locator('[data-pointer="/do/1/sheet"]').click();
    await expect(page.locator('[data-pointer="/do/1/sheet"]')).toContainText("Sheets");
    await page.locator(".fl-branch-head").getByRole("button", { name: "Manage step" }).click();
    await page.getByRole("dialog", { name: "Manage step" }).getByRole("button", { name: "Remove step" }).click();
    await expect
      .poll(async () => (await capability<IFlow>(request, "automation.flow.get", { id: flow.id })).definition.do.length)
      .toBe(1);
    await page.goto("/#/flows/mine");
    await expect(tile).toHaveAccessibleName("Started by a person · Sheets");
    await expect(tile.locator(".fl-mark-item")).toHaveCount(2);
  });

  test("a phone library follows a saved edit and keeps the agent and product artwork", async ({
    page,
    context,
    request,
  }) => {
    await offerCapabilities(page, "copilot.run.start");
    const title = "Review active projects";
    const flow = await capability<IFlow>(request, "automation.flow.create", {
      definition: {
        document: {
          ...head("review-register", title),
          metadata: { agentStarter: { condition: "Review an updated project." } },
        },
        schedule: { on: { any: [{ with: { type: "files.file.changed" } }] } },
        do: [
          { review: { call: "projects.project.list:1@default", with: {} } },
          { zones: { call: "calendar.timezone.list:1@default", with: {} } },
          { register: { call: "office.document.create:1@default", with: { kind: "sheet", name: "Register" } } },
          { sites: { call: "sites.project.list:1@default", with: {} } },
        ],
      },
    });
    await page.setViewportSize({ width: 390, height: 844 });
    await page.goto("/#/flows/mine");
    const row = page.getByRole("row", { name: new RegExp(title) });
    const tile = row.getByRole("img");
    await expect(tile).toHaveAccessibleName("When my agent decides · Projects · Calendar · Sheets · 1 more step");
    await expect(row.locator(".fl-flow-starter")).toContainText("When my agent decides");
    await expect(tile.locator("img")).toHaveAttribute(
      "src",
      (await page.locator('button[data-panel="copilot"] img').getAttribute("src"))!,
    );
    await expect(tile.locator("use").first()).toHaveAttribute("href", /#app-projects$/);
    await expect(row.getByRole("link", { name: title }).locator("span").last()).toBeInViewport({ ratio: 1 });
    const starterFits = await row.evaluate((element) => {
      const starter = element.querySelector(".fl-flow-starter")!;
      return starter.getBoundingClientRect().bottom <= element.getBoundingClientRect().bottom;
    });
    expect(starterFits).toBe(true);
    const editor = await context.newPage();
    await editor.goto(`/#/flows/f/${flow.id}`);
    const calendar = editor.locator('[data-pointer="/do/1/zones"]');
    await calendar.click();
    await calendar.locator("..").getByRole("button", { name: "Manage step" }).click();
    await editor.getByRole("dialog", { name: "Manage step" }).getByRole("button", { name: "Remove step" }).click();
    await expect(tile).toHaveAccessibleName("When my agent decides · Projects · Sheets · Sites");
    await expect(tile.locator("use").last()).toHaveAttribute("href", /#app-sites$/);
  });

  test("GAT-16: a flow on a schedule shows its rule and its zone, is turned on from the page, and says when it runs next", async ({
    page,
    request,
  }) => {
    const flow = await capability<IFlow>(request, "automation.flow.create", {
      definition: {
        document: {
          ...head("weekday-report", "Weekday report"),
          metadata: { schedule: { timeZone: "America/New_York" } },
        },
        schedule: { cron: "0 9 * * 1-5" },
        do: [{ zones: { call: "calendar.timezone.list:1@default", with: {} } }],
      },
    });
    await page.goto("/#/flows/mine");
    const row = page.getByRole("row").filter({ hasText: "Weekday report" });
    await expect(row).toContainText("On a schedule · 0 9 * * 1-5 · America/New_York", { timeout: 30_000 });
    await row.getByRole("link", { name: "Weekday report" }).click();
    // The starter says what it is; its times are not edited in the page yet, and the page says so instead of offering a form that does nothing.
    const starter = page.locator(".fl-starter");
    await expect(starter).toContainText("On a schedule");
    await expect(starter).toContainText("0 9 * * 1-5 · America/New_York");
    await expect(starter.locator(".fl-card")).not.toHaveClass(/invalid/);
    const panel = page.getByRole("complementary", { name: "Step" });
    await expect(panel.getByRole("combobox", { name: "Starts" }).locator("option:checked")).toHaveText("On a schedule");
    await expect(panel.getByRole("textbox", { name: "Cron expression" })).toHaveValue("0 9 * * 1-5");
    await expect(panel.getByRole("combobox", { name: "Time zone (IANA)" })).toHaveText("America/New_York");
    await page.getByRole("switch").click();
    await expect(page.getByRole("switch")).toHaveAttribute("aria-checked", "true");
    // Turned on, its zone and policy are fixed and its next occurrence is nine o'clock there.
    const on = await capability<{
      schedule?: {
        cron: string;
        timeZone: string;
        dst: object;
        expired: string;
        defaults: string[];
        next?: { occurrence: string; at: string };
      };
    }>(request, "automation.flow.get", { id: flow.id });
    expect(on.schedule).toMatchObject({
      cron: "0 9 * * 1-5",
      timeZone: "America/New_York",
      dst: { skipped: "skip", repeated: "earlier" },
      expired: "cancel",
      defaults: ["dst", "expired"],
    });
    expect(on.schedule?.next?.occurrence).toMatch(/^\d{4}-\d{2}-\d{2}T09:00:00$/);
    const there = await capability<{ local: string }>(request, "calendar.time.resolve", {
      instant: on.schedule!.next!.at,
      timeZone: "America/New_York",
    });
    expect(there.local).toBe(on.schedule!.next!.occurrence);
  });

  test("Studio leaves space around steps in branches and loops, including without insertion buttons", async ({
    page,
    request,
  }) => {
    const flow = await capability<IFlow>(request, "automation.flow.create", {
      definition: {
        document: head("layout", "Review expenses"),
        do: [
          checkIf("review", "${ true }", [{ prepare: { set: { status: "Pending" } } }, { pause: { wait: "PT1H" } }]),
          { each: { for: { each: "item", in: "${ [1, 2] }" }, do: [{ record: { set: { status: "Reviewed" } } }] } },
        ],
      },
    });
    const canvas = page.locator(".fl-canvas");
    for (const pack of ["google", "slack"]) {
      await page.setViewportSize({ width: 1440, height: 900 });
      await page.goto(`/?pack=${pack}#/flows/f/${flow.id}`);
      await expect(canvas.locator(".fl-path .fl-card")).toHaveCount(2);
      for (const preview of [false, true]) {
        if (preview) {
          await page.getByRole("button", { name: "Test run", exact: true }).click();
          await expect(canvas.locator(".fl-plus")).toHaveCount(0);
        }
        for (const width of [1440, 390]) {
          await page.setViewportSize({ width, height: 900 });
          // Slack removes its desktop rail after the viewport changes. Measure the chart once the rail moves.
          await expect
            .poll(() => canvas.evaluate((box) => box.clientWidth))
            .toBeGreaterThan(width === 1440 ? 580 : 300);
          const layout = await canvas.evaluate((box) => {
            const [left, right] = [...box.querySelectorAll(".fl-path")].map((el) => el.getBoundingClientRect());
            const [first, second] = [...box.querySelectorAll(".fl-path .fl-card")].map((el) =>
              el.getBoundingClientRect(),
            );
            const insets = [...box.querySelectorAll(".fl-path .fl-card, .fl-frame .fl-card")].flatMap((card) => {
              const edge = card.closest(".fl-path, .fl-frame")!.getBoundingClientRect();
              const rect = card.getBoundingClientRect();
              return [rect.left - edge.left, edge.right - rect.right, rect.top - edge.top, edge.bottom - rect.bottom];
            });
            return {
              overflow: box.scrollWidth - box.clientWidth,
              inset: Math.min(...insets),
              stepGap: second.top - first.bottom,
              columnGap: right.left - left.right,
              rowGap: right.top - left.bottom,
            };
          });
          expect(layout.overflow).toBe(0);
          expect(layout.inset).toBeGreaterThanOrEqual(12);
          expect(layout.stepGap).toBeGreaterThanOrEqual(20);
          expect(width === 1440 ? layout.columnGap : layout.rowGap).toBeGreaterThanOrEqual(16);
        }
      }
    }
  });

  test("Studio keeps zoom icons square and aligned as the percentage changes (FLW-011)", async ({ page, request }) => {
    const flow = await capability<IFlow>(request, "automation.flow.create", {
      definition: {
        document: head("zoom", "Zoom"),
        do: Array.from({ length: 5 }, (_, index) => ({ [`pause${index}`]: { wait: { minutes: 5 } } })),
      },
    });
    for (const [pack, size] of [
      ["google", 40],
      ["slack", 36],
    ] as const) {
      await page.setViewportSize({ width: 1440, height: 860 });
      await page.goto(`/?pack=${pack}#/flows/f/${flow.id}`);
      const zoom = page.getByRole("toolbar", { name: "Zoom" });
      const zoomOut = zoom.getByRole("button", { name: "Zoom out" });
      const zoomIn = zoom.getByRole("button", { name: "Zoom in" });
      const fit = zoom.getByRole("button", { name: "Fit to screen" });
      await expect(zoom).toHaveText("100%");
      for (const button of [zoomOut, zoomIn, fit]) {
        const target = (await button.boundingBox())!;
        const mark = (await button.locator("svg path").boundingBox())!;
        expect(target).toMatchObject({ width: size, height: size });
        expect(mark).toMatchObject({ width: 18, height: 18 });
        expect(mark.x + mark.width / 2).toBeCloseTo(target.x + size / 2);
        expect(mark.y + mark.height / 2).toBeCloseTo(target.y + size / 2);
      }
      const before = await fit.boundingBox();
      await zoomOut.click();
      await expect(zoom).toHaveText("90%");
      expect(await fit.boundingBox()).toEqual(before);
      await zoomIn.click();
      await expect(zoom).toHaveText("100%");
      const canvas = page.locator(".fl-canvas");
      for (const width of [1440, 390]) {
        await page.setViewportSize({ width, height: 860 });
        await canvas.evaluate((box) => {
          box.scrollTop = box.scrollHeight;
        });
        await fit.click();
        await expect(canvas).toHaveJSProperty("scrollTop", 0);
        // A transformed chart can report a fractional intersection ratio even when all four edges fit.
        const chart = canvas.locator(".fl-root");
        await expect(chart).toBeInViewport();
        await expect
          .poll(() =>
            chart.evaluate((root) => {
              const bounds = root.getBoundingClientRect();
              const frame = root.closest(".fl-canvas")!.getBoundingClientRect();
              return (
                bounds.left >= Math.max(frame.left, 0) &&
                bounds.right <= Math.min(frame.right, innerWidth) &&
                bounds.top >= Math.max(frame.top, 0) &&
                bounds.bottom <= Math.min(frame.bottom, innerHeight)
              );
            }),
          )
          .toBe(true);
      }
    }
  });

  test("Studio keeps the flow insertion buttons round in both interface packs", async ({ page, request }) => {
    const flow = await capability<IFlow>(request, "automation.flow.create", {
      definition: {
        document: head("insertion", "Request review"),
        do: [
          { list: { call: "workspace.request.list:1@default", with: { role: "decider" } } },
          { pause: { wait: { minutes: 5 } } },
        ],
      },
    });
    for (const pack of ["google", "slack"]) {
      await page.goto(`/?pack=${pack}#/flows/f/${flow.id}`);
      const nav = page.getByRole("navigation", { name: "Studio", exact: true });
      const icon = nav.getByRole("link", { name: "Flows" }).locator("svg");
      await expect(icon).toBeVisible();
      if (pack === "google") await expect(page.locator(".ph-logo use")).toHaveAttribute("href", /#app-flows$/);
      else {
        const studio = page.locator('[data-rail-app="flows"] svg path');
        await expect(studio).toBeAttached();
        expect(await icon.locator("path").getAttribute("d")).not.toBe(await studio.getAttribute("d"));
      }
      const insert = page.locator(".fl-root > .fl-plus:not(.last) > button");
      await expect(insert).toHaveCount(2);
      for (const button of await insert.all()) {
        await expect(button).toHaveCSS("border-radius", "50%");
        expect(await button.boundingBox()).toMatchObject({ width: 24, height: 24 });
      }
      await expect(page.locator(".fl-root > .fl-plus.last button")).toHaveCSS("height", "40px");
    }
  });

  test("a missing first action can be added from its card on desktop and a narrow screen", async ({
    page,
    request,
  }) => {
    for (const width of [1440, 390]) {
      await page.setViewportSize({ width, height: width === 1440 ? 747 : 844 });
      const flow = await capability<IFlow>(request, "automation.flow.create", {
        definition: { document: head("empty", "Empty flow"), do: [] },
      });
      await page.goto(`/#/flows/f/${flow.id}`);
      const empty = page.locator(".fl-empty-step");
      await expect(empty.getByRole("note")).toContainText("The flow has no steps");
      await expect(page.locator(".fl-starter")).not.toHaveClass(/invalid/);
      const panel = page.getByRole("complementary", { name: "Step" });
      await expect(panel).toBeVisible();
      if (width === 1440) {
        await expect(panel).toHaveCSS("width", "576px");
        await expect(empty.locator(".fl-card")).toHaveCSS("width", "600px");
        await expect(empty.locator(".fl-card-icon")).toHaveCSS("width", "40px");
      }
      await empty.getByRole("button", { name: "Choose a step" }).click();
      const picker = page.getByRole("dialog");
      await picker.getByRole("searchbox", { name: "Search steps" }).fill("list chat message");
      await picker.getByRole("button", { name: /^List chat message/ }).click();
      await expect(panel.getByText("List chat message needs space.", { exact: false })).toBeVisible();
      await panel.getByRole("textbox", { name: "space" }).fill("finance");
      await expect(page.getByRole("status").filter({ hasText: "Checks pass" })).toBeVisible();
      await page.reload();
      await expect(page.locator(".fl-card").filter({ hasText: "List chat message" })).toHaveCount(1);
      await expect(page.locator("html")).toHaveJSProperty("scrollWidth", width);
      await page.getByRole("button", { name: "Test run", exact: true }).click();
      await page.getByRole("button", { name: "Start test run" }).click();
      await expect(page.locator(".fl-card.run.done").filter({ hasText: "List chat message" })).toBeVisible();
    }
  });

  test("Studio suggests useful steps without a model and keeps search and filters exact", async ({
    page,
    request,
  }, info) => {
    const flow = await capability<IFlow>(request, "automation.flow.create", {
      definition: {
        document: head("messages", "Incoming mail"),
        schedule: { on: { one: { with: { type: "mail.message.arrived" } } } },
        do: [],
      },
    });
    await page.setViewportSize({ width: 390, height: 844 });
    await page.goto(`/#/flows/f/${flow.id}`);
    await page.getByRole("button", { name: "Choose a step" }).click();
    const picker = page.getByRole("dialog", { name: "Add a step" });
    const suggested = picker.getByRole("region", { name: "Suggested next steps" });
    await expect(suggested.locator(".fl-option-title")).toHaveText(["Check if", "Add a record"]);
    await expect(picker.getByRole("button", { name: /^Check if/ })).toHaveCount(1);
    await expect(suggested.locator(".fl-option:disabled")).toHaveCount(0);
    await expect(picker.getByRole("button", { name: "Suggest with AI" })).toHaveCount(0);
    await info.attach("suggestions-on-phone", { body: await picker.screenshot(), contentType: "image/png" });
    await picker.getByRole("searchbox").fill("timezone");
    await expect(suggested).toHaveCount(0);
    await picker.getByRole("searchbox").clear();
    await picker.getByRole("button", { name: "Filters", exact: true }).click();
    await picker.getByRole("combobox", { name: "All types" }).selectOption("action");
    await expect(suggested).toHaveCount(0);
    await picker.getByRole("button", { name: "Clear filters" }).click();
    await suggested.getByRole("button", { name: /^Check if/ }).click();
    await expect(page.locator(".fl-branch-head")).toHaveCount(1);
    await expect(page.locator("html")).toHaveJSProperty("scrollWidth", 390);
  });

  test("Studio only suggests list operations where the output is in scope", async ({ page, request }) => {
    const flow = await capability<IFlow>(request, "automation.flow.create", {
      definition: {
        document: head("paths", "Scoped suggestions"),
        do: [
          checkIf(
            "condition",
            "${ true }",
            [{ lookup: { call: "calendar.timezone.list:1@default", with: {}, export: exported("lookup") } }],
            ["Look up", "Skip"],
          ),
        ],
      },
    });
    await page.goto(`/#/flows/f/${flow.id}`);
    const picker = page.getByRole("dialog", { name: "Add a step" });
    const suggested = picker.getByRole("region", { name: "Suggested next steps" });
    const add = (name: string) =>
      page.getByRole("region", { name, exact: true }).getByRole("button", { name: "Add a step here" });
    for (const slot of [
      add("Look up").first(),
      add("Skip").first(),
      page.getByRole("button", { name: "Add a step here" }).last(),
    ]) {
      await slot.click();
      await expect(picker).toBeVisible();
      await expect(suggested).toHaveCount(0);
      await picker.getByRole("searchbox").press("Escape");
    }
    await add("Look up").last().click();
    await expect(suggested.locator(".fl-option-title")).toHaveText(["For each", "Filter a list", "Check if"]);
    await expect(suggested.getByRole("button", { name: /^For each/ })).toContainText("lookup › zones");
    await expect(suggested.getByRole("button", { name: /^Check if/ })).toContainText("lookup › authoritative");
    await suggested.getByRole("button", { name: /^For each/ }).click();
    await expect(page.locator(".fl-loop")).toContainText("Repeat for each item in [lookup › zones]");
    await expect(page.locator(".fl-loop > .fl-join")).toHaveText("Continue after all items");
    await page.getByRole("button", { name: "Undo edit" }).click();
    await add("Look up").last().click();
    await suggested.getByRole("button", { name: /^Filter a list/ }).click();
    await expect(page.locator(".fl-set")).toContainText("[lookup › zones]");
    await page.getByRole("button", { name: "Undo edit" }).click();
    await add("Look up").last().click();
    await picker.getByRole("searchbox").fill("For each");
    await picker.getByRole("button", { name: /^For each/ }).click();
    await expect(page.locator(".fl-loop")).toContainText("Choose a list");
  });

  test("Checks reveals the exact action five branches deep", async ({ page, request }) => {
    let steps: object[] = [{ missingSpace: { call: "flowsfixture.chat.message.list:1@default", with: {} } }];
    for (let index = 5; index > 0; index--)
      steps = [checkIf(`check${index}`, "${ true }", steps, [`Review ${index}`, "Skip"])];
    const flow = await capability<IFlow>(request, "automation.flow.create", {
      definition: {
        document: head("deep-review", "Review requests"),
        do: steps,
      },
    });
    await page.goto(`/#/flows/f/${flow.id}`);
    await page.getByRole("button", { name: "1 issue" }).click();
    await page.getByRole("button", { name: "Go to missingSpace" }).click();
    const target = page.locator('[data-pointer$="/missingSpace"]');
    await expect(target).toBeFocused();
    await expect(target).toBeInViewport();
    await expect(page.getByRole("navigation", { name: "Branch navigation" })).toContainText("Review 4");
    await page.getByRole("textbox", { name: "Space", exact: true }).fill("finance");
    await expect(page.getByRole("button", { name: "Checks pass" })).toBeVisible();
  });

  test("switching insertion points keeps the search and adds only to the highlighted path", async ({
    page,
    request,
  }, info) => {
    const flow = await capability<IFlow>(request, "automation.flow.create", {
      definition: {
        document: head("routing", "Expense review"),
        input: {
          schema: {
            format: "json",
            document: { type: "object", properties: { amount: { type: "number", title: "Amount" } } },
          },
        },
        do: [
          checkIf(
            "amount",
            "${ $workflow.input.amount > 5000 }",
            [checkIf("budget", "${ $workflow.input.amount > 9000 }", [], ["Finance", "Director"])],
            ["Review", "Manager"],
          ),
        ],
      },
    });
    await page.goto(`/#/flows/f/${flow.id}`);
    const add = (name: string) =>
      page.getByRole("region", { name, exact: true }).locator(".fl-plus.last button").last();
    const merge = page.locator(".fl-root > .fl-plus.last button");
    const picker = page.getByRole("dialog", { name: "Add a step" });
    const location = picker.locator(".fl-insertion");
    const search = picker.getByRole("searchbox");
    await add("Finance").click();
    await expect(location).toContainText("Review › Finance");
    await expect(location).toContainText("Amount > 9000");
    await expect(page.locator(".fl-card.selected")).toHaveCount(0);
    await search.fill("delay");
    await merge.click();
    await expect(location).toContainText("Paths rejoin");
    expect(
      await merge.evaluate((button) => getComputedStyle(button).color !== getComputedStyle(button).backgroundColor),
    ).toBe(true);
    await expect(location).not.toContainText("Finance");
    await expect(search).toHaveValue("delay");
    await expect(search).toBeFocused();
    await add("Director").click();
    await expect(location).toContainText("Review › Director");
    await expect(location).toContainText("When no earlier condition matches");
    await expect(add("Director")).toHaveAttribute("aria-expanded", "true");
    await expect(merge).toHaveAttribute("aria-expanded", "false");
    await expect(search).toHaveValue("delay");
    await info.attach("studio-insertion-point", {
      body: await page.locator(".fl-editor").screenshot(),
      contentType: "image/png",
    });
    await search.press("ArrowDown");
    await expect(picker.locator(".fl-option").first()).toBeFocused();
    await page.keyboard.press("ArrowUp");
    await expect(search).toBeFocused();
    await search.dispatchEvent("keydown", { key: "Enter", isComposing: true });
    await expect(picker).toBeVisible();
    await search.press("Enter");
    const inserted = page.getByRole("region", { name: "Director" }).locator(".fl-wait .fl-card-main");
    await expect(inserted).toBeFocused();
    await expect(inserted).toBeInViewport();
    await expect(page.locator(".fl-wait")).toHaveCount(1);
    await expect(page.getByRole("status").filter({ hasText: "Checks pass" })).toBeVisible();
    await page.reload();
    await expect(inserted).toBeVisible();
    await merge.click();
    await search.fill("delay");
    await search.press("ArrowDown");
    await page.keyboard.press("Enter");
    await expect(page.locator(".fl-root > .fl-wait .fl-card-main")).toBeFocused();
  });

  test("the step picker restores keyboard focus and step menu edits persist through undo and redo", async ({
    page,
    request,
  }) => {
    const flow = await capability<IFlow>(request, "automation.flow.create", {
      definition: { document: head("history", "Edit history"), do: [] },
    });
    await page.goto(`/#/flows/f/${flow.id}`);
    const add = page.getByRole("button", { name: "Choose a step" });
    await add.click();
    const search = page.getByRole("searchbox", { name: "Search steps" });
    await expect(search).toBeFocused();
    await expect(search).toHaveCSS("box-shadow", "none");
    await expect(search.locator("..")).toHaveCSS("outline-style", "solid");
    await search.fill("unknown-step-xyz");
    await expect(page.getByText("No matching steps")).toBeVisible();
    await search.press("Escape");
    await expect(add).toBeFocused();
    await add.click();
    await search.fill("wait");
    await page
      .getByRole("dialog")
      .getByRole("button", { name: /^Wait / })
      .first()
      .click();
    const action = page.locator(".fl-wait .fl-card-main");
    await expect(action).toBeFocused();
    await page.getByRole("button", { name: "Manage step" }).click();
    const menu = page.getByRole("dialog", { name: "Manage step" });
    await expect(menu.getByRole("button", { name: "Move down" })).toBeDisabled();
    await menu.getByRole("button", { name: "Remove step" }).click();
    await expect(add).toBeVisible();
    await page.getByRole("button", { name: "Undo edit" }).click();
    await expect(action).toBeVisible();
    await action.press("Control+Shift+z");
    await expect(add).toBeVisible();
    await page.getByRole("button", { name: "Undo edit" }).click();
    await expect(page.getByRole("status").filter({ hasText: "Checks pass" })).toBeVisible();
    await page.reload();
    await expect(action).toBeVisible();
    await page.getByRole("button", { name: "Run history", exact: true }).click();
    const history = page.getByRole("complementary", { name: "Run history" });
    await expect(history.getByRole("combobox", { name: "Flow", exact: true })).toHaveCount(0);
    await expect(history.getByRole("button", { name: "Refresh" })).toBeEnabled();
  });

  test("flow tools open checks directly and keep version history and trash in the keyboard menu", async ({
    page,
    request,
  }) => {
    const flow = await capability<IFlow>(request, "automation.flow.create", {
      definition: {
        document: head("tools", "Review expense reports for the operations department"),
        do: [{ pause: { wait: { minutes: 5 } } }],
      },
    });
    await page.goto(`/#/flows/f/${flow.id}`);
    const tools = page.getByRole("group", { name: "Flow tools" });
    await tools.getByRole("button", { name: "Checks pass" }).click();
    await expect(page.getByRole("complementary", { name: "Checks" })).toContainText("Everything checks out");
    const more = tools.getByRole("button", { name: "More flow actions" });
    await more.press("Enter");
    const versions = page.getByRole("menuitem", { name: "Version history" });
    await expect(versions).toBeVisible();
    await page.keyboard.press("Escape");
    await expect(more).toBeFocused();
    await more.press("ArrowDown");
    await expect(versions).toBeFocused();
    await page.keyboard.press("Enter");
    await expect(page.getByRole("complementary", { name: "Version history" })).toContainText("Draft");
    await page.setViewportSize({ width: 320, height: 640 });
    await expect.poll(() => tools.evaluate((el) => el.scrollWidth - el.clientWidth)).toBe(0);
    await more.click();
    const trash = page.getByRole("menuitem", { name: "Move to Trash" });
    await expect(trash).toBeInViewport();
    await trash.click();
    await expect(page).toHaveURL(/#\/flows\/mine$/);
  });

  test("the variable picker searches and inserts only outputs available to the selected step", async ({
    page,
    request,
  }) => {
    for (const width of [1440, 390, 320]) {
      await page.setViewportSize({ width, height: width === 1440 ? 747 : width === 390 ? 844 : 640 });
      const definition = invoices("table");
      definition.do = [
        definition.do[0],
        {
          notify: {
            call: "flowsfixture.chat.message.send:1@default",
            with: { space: "finance" },
            export: exported("notify"),
          },
        },
      ];
      const flow = await capability<IFlow>(request, "automation.flow.create", { definition });
      await page.goto(`/#/flows/f/${flow.id}`);
      await page.locator('[data-pointer="/do/1/notify"]').click();
      const panel = page.getByRole("complementary", { name: "Step" });
      const field = panel
        .locator(".fl-field")
        .filter({ has: page.getByRole("textbox", { name: "Text", exact: true }) });
      const text = field.getByRole("textbox", { name: "Text", exact: true });
      await text.focus();
      await expect(text).toHaveCSS("box-shadow", "none");
      await expect(text.locator("..")).toHaveCSS("outline-style", "solid");
      const insert = field.getByRole("button", { name: "Insert a variable" });
      await insert.click();
      const picker = page.getByRole("dialog", { name: "Insert a variable" });
      const search = picker.getByRole("searchbox", { name: "Search variables" });
      await expect(search).toBeFocused();
      await expect(search).not.toHaveCSS("box-shadow", "none");
      const bounds = await picker.boundingBox();
      expect(bounds).toBeTruthy();
      expect(bounds!.x).toBeGreaterThanOrEqual(0);
      expect(bounds!.x + bounds!.width).toBeLessThanOrEqual(width);
      if (width === 1440) {
        await expect(picker).toHaveCSS("width", "320px");
        await expect(search).toHaveCSS("width", "272px");
        await expect(search).toHaveCSS("height", "32px");
      }
      await search.fill("notify");
      await expect(picker.getByRole("status")).toHaveText("No matching variables");
      await page.keyboard.press("Escape");
      await expect(insert).toBeFocused();
      await insert.click();
      await expect(search).toHaveValue("");
      await picker
        .locator("summary")
        .filter({ hasText: /^read$/ })
        .click();
      await expect(picker.getByRole("button", { name: "read › from", exact: true })).toBeVisible();
      await search.fill("SUBJECT");
      const subject = picker.getByRole("button", { name: "read › subject", exact: true });
      await subject.focus();
      await page.keyboard.press("Enter");
      await expect(picker).toHaveCount(0);
      await expect(panel.getByRole("button", { name: "Remove read › subject" })).toBeVisible();
      await expect(page.getByRole("status").filter({ hasText: "Checks pass" })).toBeVisible();
      await page.reload();
      await page.locator('[data-pointer="/do/1/notify"]').click();
      await expect(panel.getByRole("button", { name: "Remove read › subject" })).toBeVisible();
      await expect(page.locator("html")).toHaveJSProperty("scrollWidth", width);
    }
  });

  test("FAT-03, FAT-04: steps are added at a + and dragged to another; what no longer fits is flagged on its card, and the flow stays off", async ({
    page,
    request,
  }) => {
    const table = await capability<{ id: string }>(request, "flowsfixture.table.create", {
      name: "Invoices",
      columns: ["From", "Amount"],
    });
    const flow = await capability<IFlow>(request, "automation.flow.create", { definition: invoices(table.id) });
    await page.goto(`/#/flows/f/${flow.id}`);
    const chart = page.getByRole("list", { name: "Steps" });
    await expect(page.getByRole("status").filter({ hasText: "Checks pass" })).toBeVisible();

    // FAT-04: a step at the + inside the "Over 1,000" path.
    const over = chart.getByRole("region", { name: "Over 1,000" });
    await expect(over.locator(".fl-plus.last button")).toHaveCSS("width", "24px");
    await over.getByRole("button", { name: "Add a step here" }).last().click();
    const add = page.getByRole("dialog");
    await add.getByRole("searchbox", { name: "Search steps" }).fill("list chat message");
    await add.getByRole("button", { name: /^List chat message/ }).click();
    await expect(over.locator(".fl-card")).toHaveCount(2);
    // Its form is open, and the input it needs is flagged until it is filled.
    await expect(page.getByRole("status").filter({ hasText: "1 issue" })).toBeVisible();
    await expect(over.locator(".fl-card").last()).toContainText("List chat message needs space. Fill in space.");
    await page.getByRole("complementary", { name: "Step" }).getByRole("textbox", { name: "space" }).fill("finance");
    await expect(page.getByRole("status").filter({ hasText: "Checks pass" })).toBeVisible();
    // The step that reads the mail is dragged to the end: the chart redraws, and what read its output is flagged.
    // Dragged by its handle onto the + at the end.
    await chart
      .locator(".fl-card", { has: page.locator('[data-pointer="/do/0/read"]') })
      .locator(".fl-grip")
      .dragTo(chart.locator(":scope > .fl-plus.last button"));
    await expect(chart.locator(":scope > .fl-node").last()).toContainText("Read mail");
    await expect(page.getByRole("status").filter({ hasText: /\d+ issues?/ })).toBeVisible();
    const addRow = chart.locator(".fl-card").filter({ hasText: "Add table row" });
    await expect(addRow).toContainText(
      "read is not available here: the step that gives it is not on every path to this one.",
    );
    // Moved back from the keyboard: nothing is left unconnected, and the checks pass again.
    await chart.locator('[data-pointer="/do/2/read"]').click();
    await page.getByRole("button", { name: "Move up" }).click();
    await expect(chart.locator('[data-pointer="/do/1/read"]')).toBeVisible();
    await page.getByRole("button", { name: "Move up" }).click();
    await expect(chart.locator('[data-pointer="/do/0/read"]')).toBeVisible();
    await expect(page.getByRole("status").filter({ hasText: "Checks pass" })).toBeVisible();

    // FAT-03: the sheet's column the step writes to is removed; turning the flow on fails on that card.
    await capability(request, "flowsfixture.table.column.remove", { table: table.id, column: "Amount" });
    await page.getByRole("switch").click();
    await expect(
      page
        .getByRole("alert")
        .filter({ hasText: "Invoices stays off: a check failed. Invoices has no column Amount any more" }),
    ).toBeVisible();
    await expect(page.getByRole("switch")).toHaveAttribute("aria-checked", "false");
    await expect(addRow).toContainText(
      "Invoices has no column Amount any more, which this step writes to. Choose a column Invoices has, or add Amount back to it.",
    );
    await page.getByRole("button", { name: /\d+ issues?/ }).click();
    await page.getByRole("button", { name: "Go to addRow" }).click();
    await expect(
      page.getByRole("complementary").getByText("Invoices has no column Amount any more", { exact: false }),
    ).toBeVisible();
    expect((await capability<IFlow>(request, "automation.flow.get", { id: flow.id })).enabled).toBe(false);
  });

  test("a conflicting draft cannot activate or test the previous revision, and an active flow can still be turned off", async ({
    page,
    request,
  }) => {
    const table = await capability<{ id: string }>(request, "flowsfixture.table.create", {
      name: "Invoices",
      columns: ["From", "Amount"],
    });
    const flow = await capability<IFlow>(request, "automation.flow.create", { definition: invoices(table.id) });
    await capability(request, "automation.flow.turnon", { id: flow.id, revision: flow.draftRevision });
    await page.goto(`/#/flows/f/${flow.id}`);
    await expect(page.getByText("Checks pass", { exact: true })).toBeVisible();
    await capability(request, "automation.flow.update", {
      id: flow.id,
      expectedRevision: flow.draftRevision,
      definition: invoices(table.id, "Changed elsewhere"),
    });
    await page.locator('[data-pointer="/do/0/read"]').click();
    await page.getByRole("combobox", { name: "Move to…" }).selectOption("/do/2/checkIf/do/2/checkIfNo/do#0");
    await expect(page.getByRole("region", { name: "Otherwise" })).toContainText("Read mail");
    await expect(page.getByRole("alert")).toContainText("changed somewhere else");
    const toggle = page.getByRole("switch");
    await expect(toggle).toBeEnabled();
    await toggle.click();
    await expect(toggle).toHaveAttribute("aria-checked", "false");
    await expect(toggle).toBeDisabled();
    await page.getByRole("button", { name: "Test run", exact: true }).click();
    await expect(page.getByRole("button", { name: "Start test run" })).toBeDisabled();
  });

  test("FAT-05: a test run on a real mail shows each card's input and output, and the Chat step asks before sending", async ({
    page,
    request,
  }) => {
    const chatTexts = async () =>
      (await capability<{ text: string }[]>(request, "flowsfixture.chat.message.list", { space: "finance" })).map(
        (message) => message.text,
      );
    const previousMessages = await chatTexts();
    const table = await capability<{ id: string }>(request, "flowsfixture.table.create", {
      name: "Invoices",
      columns: ["From", "Amount"],
    });
    const flow = await capability<IFlow>(request, "automation.flow.create", { definition: invoices(table.id) });
    await capability(request, "flowsfixture.mail.deliver", {
      from: "billing@example.com",
      subject: "Earlier invoice",
      text: "900",
    });
    await capability(request, "flowsfixture.mail.deliver", {
      from: "billing@example.com",
      subject: "Invoice 42",
      text: "1200",
    });
    await page.goto(`/#/flows/f/${flow.id}`);
    await page.getByRole("button", { name: "Test run" }).click();
    const side = page.getByRole("complementary", { name: "Test run" });
    await expect(side.getByRole("radio").nth(1)).toHaveAccessibleName(/Invoice 42/);
    await side.getByRole("radio", { name: /Invoice 42/ }).check();
    await side.getByRole("button", { name: "Start test run" }).click();
    const chart = page.getByRole("list", { name: "Steps" });
    await expect(chart.locator(".fl-card").filter({ hasText: "Send chat message" })).toContainText("Waits for you");
    await expect(chart.locator(".fl-card").filter({ hasText: "Read mail" })).toContainText("Done");
    await expect(chart.locator(".fl-card").filter({ hasText: "Add table row" })).toContainText("Previewed");
    await expect(chart.getByRole("region", { name: "Over 1,000" })).toHaveClass(/taken/);
    // The Chat step waits to be confirmed; the preview added no row.
    await expect(side.getByText("This step acts for real. The test run waits for you to say it may.")).toBeVisible();
    expect(
      (await capability<{ rows: unknown[] }>(request, "flowsfixture.table.read", { table: table.id })).rows,
    ).toEqual([]);
    await chart.locator('[data-pointer="/do/1/addRow"]').click();
    await expect(side.getByLabel("Input")).toContainText('"Amount": 1200');
    await expect(side.getByLabel("Output")).toContainText('"preview": true');
    await chart.locator(".fl-card").filter({ hasText: "Send chat message" }).getByRole("button").first().click();
    await side.getByRole("button", { name: "Run it for real" }).click();
    await expect(chart.locator(".fl-card").filter({ hasText: "Send chat message" })).toContainText("Done");
    expect(await chatTexts()).toEqual([...previousMessages, "Invoice over 1,000 from billing@example.com"]);
  });

  test("FAT-06, FAT-11: a run fails at the step that lost access with what fixes it, resumes from there, and a flow that keeps failing tells once and is paused", async ({
    page,
    request,
  }) => {
    const table = await capability<{ id: string }>(request, "flowsfixture.table.create", {
      name: "Invoices",
      columns: ["From", "Amount"],
    });
    const flow = await capability<IFlow>(request, "automation.flow.create", { definition: invoices(table.id) });
    await capability(request, "automation.flow.turnon", { id: flow.id, revision: flow.draftRevision });
    await capability(request, "flowsfixture.table.access.set", { table: table.id, person: "local-user", edit: false });
    await capability(request, "flowsfixture.mail.deliver", { from: "a@example.com", subject: "Invoice", text: "500" });
    let failed = "";
    await until("the run to fail", async () => {
      failed =
        (
          await capability<{ id: string; state: string }[]>(request, "automation.run.list", {
            format: "document",
            flow: flow.id,
          })
        ).find((run) => run.state === "failed")?.id ?? "";
      return Boolean(failed);
    });

    // Activity lists it; its page says what failed, why, and what fixes it, with the button that does it.
    await page.goto("/#/flows/activity");
    await page.getByRole("table").getByRole("link", { name: "Invoices" }).click();
    const step = page.getByRole("complementary", { name: "Step of the run" });
    await expect(step.getByRole("alert")).toContainText("Local user can no longer edit Invoices.");
    await expect(step.getByRole("alert")).toContainText(
      "Ask for access for Local user, then resume the run from this step.",
    );
    await expect(
      page.getByRole("list", { name: "Steps" }).locator(".fl-card").filter({ hasText: "Read mail" }),
    ).toContainText("Done");
    await capability(request, "flowsfixture.table.access.set", { table: table.id, person: "local-user", edit: true });
    await step.getByRole("button", { name: "Resume from this step" }).click();
    await expect(page.getByRole("status").filter({ hasText: "Done" }).first()).toBeVisible();
    const resumed = await capability<{ steps: { name: string; attempt: number }[] }>(request, "automation.run.get", {
      id: failed,
    });
    expect(
      resumed.steps.filter((entry) => entry.name !== "checkIfCondition").map((entry) => [entry.name, entry.attempt]),
    ).toEqual([
      ["read", 1],
      ["addRow", 2],
    ]);

    // FAT-11: the organization pauses a flow after twenty failed runs in a row; its owner is told once.
    await setting(request, "automation.pauseAfterFailedRuns", 20);
    await capability(request, "flowsfixture.table.access.set", { table: table.id, person: "local-user", edit: false });
    for (let mail = 0; mail < 20; mail++)
      await capability(request, "flowsfixture.mail.deliver", {
        from: `c${mail}@example.com`,
        subject: "Invoice",
        text: "1",
      });
    await until("the flow to be paused", async () =>
      Boolean((await capability<IFlow>(request, "automation.flow.get", { id: flow.id })).paused),
    );
    await page.goto("/#/flows/mine");
    const notices = page.getByRole("alert").filter({ hasText: "Invoices was paused" });
    await expect(notices).toHaveCount(1);
    await expect(notices).toContainText(
      "Paused after 20 failed runs in a row. The last failed because: Local user can no longer edit Invoices.",
    );
    await expect(page.getByRole("switch", { name: "Turn Invoices on or off" })).toHaveAttribute(
      "aria-checked",
      "false",
    );
    let after: string | undefined;
    let told = 0;
    do {
      const page: { events: { data: { id: string } }[]; more: boolean; cursor?: string } = await capability(
        request,
        "workspace.event.list",
        { types: ["automation.flow.failing"], limit: 200, after },
      );
      told += page.events.filter((event) => event.data.id === flow.id).length;
      after = page.more ? page.cursor : undefined;
    } while (after);
    expect(told, "told once when it began to fail, and once again when it failed anew").toBe(2);
    await setting(request, "automation.pauseAfterFailedRuns");
  });

  test("FAT-10: an agent drafts and checks a flow over MCP; it is saved off, and the person turns it on in My flows", async ({
    page,
    request,
  }) => {
    const table = await capability<{ id: string }>(request, "flowsfixture.table.create", {
      name: "Invoices",
      columns: ["From", "Amount"],
    });
    const made = (await tool(request, "automation_flow_create", {
      definition: invoices(table.id, "Invoices from the agent"),
    })) as IFlow;
    expect(made.enabled).toBe(false);
    const checked = (await tool(request, "automation_flow_verify", { id: made.id, revision: made.draftRevision })) as {
      findings: { severity: string }[];
    };
    expect(checked.findings.filter((finding) => finding.severity === "error")).toEqual([]);
    await page.goto("/#/flows/mine");
    const toggle = page.getByRole("switch", { name: "Turn Invoices from the agent on or off" });
    await expect(toggle).toHaveAttribute("aria-checked", "false");
    await toggle.click();
    await expect(toggle).toHaveAttribute("aria-checked", "true");
  });

  test("FAT-12: a 50-step flow with three branches is drawn and checked within a second, and read in order as a list", async ({
    page,
    request,
  }) => {
    const list = (index: number) => ({
      [`list${index}`]: {
        call: "flowsfixture.chat.message.list:1@default",
        with: { space: `space-${index}` },
        export: exported(`list${index}`),
      },
    });
    const steps: object[] = Array.from({ length: 41 }, (_each, index) => list(index));
    for (let branch = 0; branch < 3; branch++)
      steps.push(
        checkIf(
          `branch${branch}`,
          `\${ ($context.list${branch} | length) > ${branch} }`,
          [list(41 + branch * 2), list(42 + branch * 2)],
          ["Yes", "No"],
        ),
      );
    const flow = await capability<IFlow>(request, "automation.flow.create", {
      definition: { document: head("long", "Fifty steps"), do: steps },
    });
    await page.goto(`/#/flows/f/${flow.id}`);
    await expect(page.getByRole("status").filter({ hasText: "Checks pass" })).toBeVisible();
    const chart = page.getByRole("list", { name: "Steps" });
    await expect(chart.locator(".fl-card")).toHaveCount(51);
    const timings = await page.evaluate(() =>
      ["ow-flows-chart", "ow-flows-verify"].map((name) => performance.getEntriesByName(name)[0]?.duration ?? -1),
    );
    expect(timings[0]).toBeGreaterThanOrEqual(0);
    expect(timings[0]).toBeLessThan(1000);
    expect(timings[1]).toBeGreaterThanOrEqual(0);
    expect(timings[1]).toBeLessThan(1000);
    // Read by assistive technology as an ordered list: the starter, then each step, with each path a list of its own.
    const items = chart.locator(":scope > li:not([role=none])");
    await expect(items).toHaveCount(45);
    await expect(items.first()).toContainText("Starter");
    await expect(items.nth(1)).toContainText("List chat message");
    await expect(chart.getByRole("region", { name: "Yes" })).toHaveCount(3);
    await expect(chart.getByRole("region", { name: "Yes" }).first().getByRole("listitem")).toHaveCount(2);
  });

  test("a manual flow runs from the panel with the values it asks for (FLW-002), and Admin lists and pauses every flow (FLW-041)", async ({
    page,
    request,
  }) => {
    const table = await capability<{ id: string }>(request, "flowsfixture.table.create", {
      name: "Ledger",
      columns: ["Item"],
    });
    const flow = await capability<IFlow>(request, "automation.flow.create", {
      definition: {
        document: head("ledger", "Add to the ledger"),
        input: {
          schema: {
            format: "json",
            document: { type: "object", required: ["item"], properties: { item: { type: "string" } } },
          },
        },
        do: [
          {
            add: {
              call: "flowsfixture.table.row.add:1@default",
              with: { table: table.id, row: { Item: "${ $workflow.input.item }" } },
              export: exported("add"),
            },
          },
        ],
      },
    });
    await capability(request, "automation.flow.turnon", { id: flow.id, revision: flow.draftRevision });
    await page.goto("/#/chat");
    await page.getByRole("button", { name: "Studio", exact: true }).click();
    const panel = page.getByRole("complementary", { name: "Studio" });
    await panel.getByRole("tab", { name: "Discover" }).focus();
    await page.keyboard.press("ArrowRight");
    await expect(panel.getByRole("tab", { name: "Flows", exact: true })).toBeFocused();
    await panel.getByRole("button", { name: "Run Add to the ledger" }).click();
    await panel.getByLabel("item *").fill("Pens");
    await panel.getByRole("button", { name: "Run", exact: true }).click();
    await expect(panel.getByRole("tab", { name: "Activity" })).toHaveAttribute("aria-selected", "true");
    await expect(panel.getByRole("row").filter({ hasText: "Add to the ledger" })).toContainText("Done");
    await expect(page).toHaveURL(/#\/chat$/);
    expect(
      (await capability<{ rows: unknown[] }>(request, "flowsfixture.table.read", { table: table.id })).rows,
    ).toEqual([{ Item: "Pens" }]);

    // Admin › Apps › Flows: the flow, whom it runs as and its last run; paused with a reason its owner reads.
    await page.goto("/#/admin/p/automation.flows");
    const row = page.getByRole("row").filter({ hasText: "Add to the ledger" });
    await expect(row).toContainText("Local user");
    await expect(row).toContainText("flowsfixture.table.row.add");
    await row.getByRole("button", { name: "Pause Add to the ledger" }).click();
    await row.getByRole("textbox", { name: "Reason" }).fill("Under review");
    await row.getByRole("button", { name: "Pause", exact: true }).click();
    await expect(row).toContainText("Under review");
    await page.goto("/#/flows/mine");
    await expect(
      page.getByRole("alert").filter({ hasText: "Add to the ledger was paused: Under review" }),
    ).toBeVisible();
  });
});

test.describe("Browsing Studio on a touch screen", () => {
  test.use({ hasTouch: true, viewport: { width: 390, height: 844 } });
  test.beforeEach(startEmpty);

  test("a phone tap beside the plus opens the step sheet with room for results", async ({ page, request }, info) => {
    const flow = await capability<IFlow>(request, "automation.flow.create", {
      definition: {
        document: head("phone", "Review"),
        do: [{ pause: { wait: { minutes: 5 } } }],
      },
    });
    try {
      for (const pack of ["google", "slack"]) {
        await page.goto(`/?pack=${pack}#/flows/f/${flow.id}`);
        const plus = page.locator(".fl-root > .fl-plus").first().getByRole("button");
        await plus.scrollIntoViewIfNeeded();
        const bounds = (await plus.boundingBox())!;
        await page.touchscreen.tap(bounds.x - 4, bounds.y + bounds.height / 2);
        const picker = page.getByRole("dialog", { name: "Add a step" });
        await expect(picker).toBeVisible();
        await expect(picker.getByRole("searchbox")).not.toBeFocused();
        await expect(picker.getByRole("combobox")).toHaveCount(0);
        await expect(picker.locator(".fl-option").nth(4)).toBeInViewport({ ratio: 1 });
        await info.attach(`studio-${pack}-phone-steps`, { body: await page.screenshot(), contentType: "image/png" });
        await picker.getByRole("button", { name: "Filters", exact: true }).tap();
        await expect(picker.getByRole("combobox", { name: "All types" })).toBeVisible();
        await picker.getByRole("button", { name: "Close" }).tap();
        await expect(plus).toBeFocused();
      }
    } finally {
      await deleteFlows(request);
    }
  });

  test("filtering by category needs no typing and resets when the menu closes", async ({ page }) => {
    await page.goto("/#/flows/catalog");
    const apps = page.getByRole("combobox", { name: "All apps", exact: true });
    await apps.tap();
    const categories = page.getByRole("group", { name: "Categories", exact: true });
    await categories.getByRole("button", { name: "Communication" }).tap();
    await expect(page.getByPlaceholder("Search in All apps")).not.toBeFocused();
    await page.getByRole("option", { name: "Calendar", exact: true }).tap();
    await expect(apps).toHaveText("Calendar");
    await apps.tap();
    await expect(categories.getByRole("button", { name: "All", exact: true })).toHaveAttribute("aria-pressed", "true");
    await expect(page.getByRole("option", { name: "Drive", exact: true })).toBeVisible();
  });
});

test.describe("Flows shared between people", () => {
  let accounts: Page[];
  test.beforeAll(async ({ browser }) => {
    accounts = await prepareAccounts(browser, "Ada Lovelace", "Grace Hopper");
  });
  test.afterAll(async () => {
    await closeAccounts(accounts ?? []);
  });

  test("FAT-08: Ada shares a flow with Grace, who copies it; her copy is hers and runs as her", async () => {
    test.setTimeout(120_000);
    const [, ada, grace] = accounts;
    const graceId: string = (await (await grace.request.get(accountsApi("session"))).json()).principal.user.id;
    const stamp = Date.now();
    const notes = await call<{ id: string }>(ada, "office.document.create", {
      kind: "doc",
      name: `Ada's notes ${stamp}`,
      text: "Private",
    });
    const flow = await call<IFlow>(ada, "automation.flow.create", {
      definition: {
        document: head("notes", `Read my notes ${stamp}`),
        do: [
          { readNotes: { call: "office.doc.read:1@default", with: { id: notes.id }, export: exported("readNotes") } },
        ],
      },
    });
    await call(ada, "drive.access.grant", { id: flow.id, subject: { kind: "user", id: graceId }, role: "viewer" });

    await visit(grace, "#/flows/mine");
    const row = grace.getByRole("row").filter({ hasText: `Read my notes ${stamp}` });
    await expect(row).toContainText("Shared");
    await expect(row.getByRole("switch")).toBeDisabled();
    await row.getByRole("link", { name: `Read my notes ${stamp}` }).click();
    await expect(
      grace.getByRole("note").filter({ hasText: "Ada Lovelace shared this flow with you to read." }),
    ).toBeVisible();
    await grace.getByRole("button", { name: "More flow actions" }).click();
    await expect(grace.getByRole("menuitem", { name: "Version history" })).toBeVisible();
    await expect(grace.getByRole("menuitem", { name: "Move to Trash" })).toHaveCount(0);
    await expect(grace.getByRole("menuitem", { name: "Organization run settings" })).toHaveCount(0);
    await grace.keyboard.press("Escape");
    await grace.getByRole("button", { name: "Make a copy" }).click();
    await expect(grace.getByRole("textbox", { name: "Flow name" })).toHaveValue(`Copy of Read my notes ${stamp}`);
    await grace.getByRole("switch").click();
    await expect(grace.getByRole("switch")).toHaveAttribute("aria-checked", "true");
    const copy = (
      await call<{ id: string; name: string; owner: { id: string } }[]>(grace, "automation.flow.list", {
        format: "document",
      })
    ).find((entry) => entry.name === `Copy of Read my notes ${stamp}`)!;
    expect(copy.owner.id).toBe(graceId);
    // Her copy runs as her, and Ada's notes are not hers to read.
    const started = await call<{ run: string }>(grace, "automation.flow.run", { id: copy.id, mode: "live" });
    await visit(grace, `#/flows/r/${started.run}`);
    await expect(grace.getByRole("status").filter({ hasText: "As Grace Hopper" })).toContainText("Failed");
    await expect(grace.getByRole("complementary", { name: "Step of the run" }).getByRole("alert")).toContainText(
      "Check that it is still there and that Grace Hopper can open it",
    );
    for (const id of [copy.id]) await call(grace, "automation.flow.delete", { id });
    await call(ada, "automation.flow.delete", { id: flow.id });
  });
});
