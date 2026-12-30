import { expect, test } from "@playwright/test";
import { resetPreferences, setLanguage } from "../support/localization";
import { offerCapabilities, startEmpty, tool } from "../support/workspace";

test.beforeEach(startEmpty);

test("An indexed folder opens in Drive and retrying Ask keeps the same evidence", async ({ page, request }) => {
  const query = "Recordings" + Date.now();
  const name = "Meeting " + query;
  const folder = await tool(request, "drive_folder_create", { name });
  await tool(request, "drive_folder_create", { name: "Friday", folder: folder.id });
  await expect
    .poll(
      async () => {
        const { passages } = await tool(request, "knowledge_search", { query, ranking: "keyword" });
        return passages.map((item: { resource: { id: string } }) => item.resource.id);
      },
      { timeout: 15_000 },
    )
    .toContain(folder.id);
  await page.goto("/#/workbench");
  const results = page.getByRole("region", { name: "Search workspace content" });
  await page.getByRole("searchbox", { name: "Search workspace content" }).fill(query);
  const sources = results.getByRole("region", { name: "Sources", exact: true });
  const recording = sources.getByRole("link", { name });
  await expect(recording).toHaveAttribute("href", "#/folder/" + folder.id);

  const ask = sources.getByRole("button", { name: /^Ask / });
  await expect(ask).toHaveCount(0);
  await page.route("**/workspace-api/session", async (route) => {
    const response = await route.fetch();
    await route.fulfill({ response, json: { ...(await response.json()), modelsConfigured: true } });
  });
  await offerCapabilities(page, "knowledge.answer", "copilot.feedback.submit");
  await page.reload();
  await page.getByRole("searchbox", { name: "Search workspace content" }).fill(query);
  const report = sources.getByTestId("ai-report-problem-menu");
  await report.getByRole("button").click();
  await report.getByRole("button", { name: "Report a problem" }).click();
  const note = report.getByLabel("Optional note");
  await note.fill("Missing source");
  await page.mouse.click(8, 8);
  await expect(note).toHaveValue("Missing source");
  await page.keyboard.press("Escape");
  await expect(note).toHaveCount(0);
  // Dismissing the draft must leave a fresh, unedited menu dismissible by an outside click.
  await report.getByRole("button").click();
  const problem = report.getByRole("button", { name: "Report a problem" });
  await expect(problem).toBeVisible();
  await page.mouse.click(8, 8);
  await expect(problem).toHaveCount(0);
  const attempts: unknown[] = [];
  await page.route("**/capabilities/knowledge.answer", (route) => {
    attempts.push(route.request().postDataJSON());
    if (attempts.length === 1) return route.abort();
    return route.fulfill({ json: { found: false, sources: [] } });
  });
  await ask.click();
  await results.getByRole("button", { name: "Retry" }).click();
  await expect.poll(() => attempts.length).toBe(2);
  expect(attempts[0]).toMatchObject({
    question: query,
    evidence: [{ id: expect.any(String), revision: expect.any(String) }],
  });
  expect(attempts[1]).toEqual(attempts[0]);
  // Drive checks the same capabilities on entry. Finish the search handlers before leaving.
  await page.unrouteAll({ behavior: "wait" });
  await recording.click();
  await expect(page).toHaveURL(new RegExp("#/folder/" + folder.id + "$"));
  await expect(page.getByText("Friday", { exact: true }).first()).toBeVisible();
});

test("Workspace search distinguishes every installed file kind, uploads and folders from both entry points", async ({
  page,
  request,
}, info) => {
  test.setTimeout(90_000);
  const native = [
    ["doc", "Documents", "Meeting notes"],
    ["sheet", "Spreadsheets", "Meeting budget"],
    ["slide", "Presentations", "Meeting slides"],
    ["smartdoc", "Smart docs", "Meeting brief"],
    ["base", "Smart tables", "Meeting tracker"],
    ["board", "Whiteboards", "Meeting board"],
    ["form", "Forms", "Meeting feedback"],
    ["site", "Sites", "Meeting hub"],
    ["folder", "Folders", "Meeting recordings"],
  ];
  const uploads = [
    ["application/pdf", "PDFs", "Meeting agenda.pdf"],
    ["image/png", "Photos & images", "Meeting chart.png"],
    ["video/mp4", "Videos", "Meeting recap.mp4"],
    ["audio/mpeg", "Audio", "Meeting audio.mp3"],
    ["application/zip", "Archives", "Meeting resources.zip"],
    ["text/plain", "Other files", "Meeting minutes.txt"],
    ["text/csv", "Spreadsheets", "Meeting expenses.csv"],
  ];
  for (const [kind, , name] of native) {
    if (kind === "form") await tool(request, "forms_form_create", { title: name });
    else if (kind === "site")
      await tool(request, "sites_project_create", {
        name,
        files: [{ path: "index.html", content: "<h1>Agenda</h1>" }],
      });
    else if (kind === "folder") await tool(request, "drive_folder_create", { name });
    else {
      const made = await request.post("/workspace-api/files", { data: { kind, name, parentId: null } });
      expect(made.ok(), name).toBeTruthy();
    }
  }
  for (const [mediaType, , name] of uploads) {
    const made = await request.post("/workspace-api/files", {
      data: { kind: "upload", name, parentId: null, mediaType, size: 0 },
    });
    expect(made.ok(), name).toBeTruthy();
  }

  await page.goto("/#/workbench");
  const results = page.getByRole("region", { name: "Search workspace content" });
  const bar = page.getByRole("searchbox", { name: "Search workspace content" });
  await bar.fill("meet");
  const types = [...new Set([...native, ...uploads].map(([, label]) => label))];
  let button = "File type";
  for (const label of types) {
    await results.getByRole("button", { name: button, exact: true }).click();
    const items = page.getByRole("menuitem");
    if (button === "File type") await expect(items).toHaveCount(types.length + 1);
    await page.getByRole("menuitem", { name: label, exact: true }).click();
    const links = results.getByRole("link");
    const expected = [...native, ...uploads].filter(([, type]) => type === label).map(([, , name]) => name);
    // Forms creates a separate Smart table for its responses.
    if (label === "Smart tables") expected.push("Meeting feedback (Responses)");
    await expect.poll(async () => (await links.allTextContents()).sort(), { message: label }).toEqual(expected.sort());
    button = label;
    await info.attach(label, { body: await results.screenshot(), contentType: "image/png" });
  }
  await bar.clear();
  await expect(results).toHaveCount(0);
  await page.getByRole("search").getByRole("button", { name: "Advanced search" }).click();
  await results.getByRole("combobox", { name: "File type" }).selectOption("sheet");
  await expect(results.getByRole("link", { name: "Meeting expenses.csv" })).toBeVisible();
  await results.getByRole("combobox", { name: "Owner", exact: true }).selectOption("me");
  await results.getByRole("combobox", { name: "Location", exact: true }).selectOption("my-files");
  await results.getByRole("button", { name: "Search", exact: true }).click();
  await expect(results.getByRole("link")).toHaveCount(2);
  await results.getByRole("button", { name: "Remove filter Owned by me" }).click();
  await results.getByRole("button", { name: "Advanced search" }).click();
  await expect(results.getByRole("combobox", { name: "Owner", exact: true })).toHaveValue("");
  await results.getByRole("checkbox", { name: "Starred" }).check();
  await expect(results.getByRole("status")).toContainText("No readable sources");
  await results.getByRole("button", { name: "Clear filters" }).click();
  await expect(results.getByRole("checkbox", { name: "Starred" })).not.toBeChecked();

  await page.goto("/#/copilot/search");
  await results.getByRole("searchbox").fill("meet");
  await results.getByRole("button", { name: "File name only" }).click();
  await results.getByRole("button", { name: "File type" }).click();
  await page.getByRole("menuitem", { name: "Spreadsheets" }).click();
  await expect(results.getByRole("link")).toHaveCount(2);
  await expect(results.getByRole("link", { name: "Meeting expenses.csv" })).toBeVisible();
  await expect(results.getByRole("link", { name: "Meeting budget" })).toBeVisible();
});

for (const chinese of [false, true]) {
  test(`Workspace search retries, drops stale requests and keeps filters usable on a phone (${chinese ? "zh-CN" : "en-US"})`, async ({
    page,
    request,
  }, info) => {
    await tool(request, "office_document_create", { kind: "doc", name: "Lighthouse design", text: "Planning" });
    if (chinese) await setLanguage(request, "zh-CN");
    try {
      await page.setViewportSize({ width: 390, height: 844 });
      await page.goto("/#/workbench");
      const label = chinese ? "搜索工作区内容" : "Search workspace content";
      const results = page.getByRole("region", { name: label });
      const bar = page.getByRole("searchbox", { name: label });
      const endpoint = "**/capabilities/knowledge.search";
      await page.route(endpoint, (route) => route.abort(), { times: 1 });
      await bar.fill("Lighthouse");
      await results.getByRole("button", { name: chinese ? "重试" : "Retry" }).click();
      const link = results.getByRole("link", { name: "Lighthouse design" });
      await expect(link).toBeVisible();
      await expect(link).toBeInViewport();
      await bar.press("ArrowDown");
      await expect(link).toBeFocused();
      await link.press("ArrowUp");
      await expect(bar).toBeFocused();
      await info.attach(chinese ? "mobile-zh" : "mobile-en", {
        body: await page.screenshot(),
        contentType: "image/png",
      });
      await page.route(
        endpoint,
        async (route) => {
          await expect(results.getByRole("progressbar")).toBeVisible();
          await bar.press("ArrowDown");
          await expect(bar).toBeFocused();
          await bar.fill("Lighthouse");
          await expect(results.getByRole("progressbar")).toHaveCount(0);
          await route.fulfill({ json: { passages: [] } });
        },
        { times: 1 },
      );
      const refreshed = page.waitForResponse(
        (response) =>
          response.url().endsWith("/knowledge.search") && response.request().postDataJSON().query === "Lighthouse",
      );
      await bar.fill("obsolete");
      await refreshed;
      await expect(link).toBeVisible();
      await results.getByRole("button", { name: chinese ? "高级搜索" : "Advanced search" }).click();
      await results.getByRole("combobox", { name: chinese ? "文件类型" : "File type" }).selectOption("doc");
      await expect(link).toBeVisible();
      expect(await results.evaluate((element) => element.scrollWidth - element.clientWidth)).toBeLessThanOrEqual(1);
      await bar.clear();
      await expect(results).toHaveCount(0);
    } finally {
      if (chinese) await resetPreferences({ request });
    }
  });
}

test("Agent search sends each enabled source to Knowledge and keeps the chosen source on screen", async ({
  page,
  request,
}, info) => {
  test.setTimeout(75_000);
  const document = await tool(request, "office_document_create", {
    kind: "doc",
    name: "Meeting notes",
    text: "Meeting agenda",
  });
  await tool(request, "calendar_event_create", {
    title: "Meeting at South Hall",
    time: { kind: "instant", start: "2031-01-07T09:00:00.000Z", end: "2031-01-07T10:00:00.000Z" },
  });
  await tool(request, "todos_item_create", { title: "Circulate meeting agenda" });
  await tool(request, "contacts_contact_create", {
    contact: { name: { full: "Meeting Planner" }, emails: ["planner@example.test"] },
  });
  await tool(request, "projects_project_create", { title: "Meeting logistics" });
  await expect
    .poll(
      async () => {
        const { passages } = await tool(request, "knowledge_search", {
          query: "meeting",
          type: "drive.file",
          ranking: "keyword",
        });
        return passages.filter((item: { resource: { id: string } }) => item.resource.id === document.id).length;
      },
      { timeout: 15_000 },
    )
    .toBe(2);
  await page.goto("/#/copilot/search");
  const results = page.getByRole("region", { name: "Search workspace content" });
  const search = results.getByRole("searchbox");
  await search.fill("meeting");
  const apps = results.getByRole("group", { name: "Filter by app" });
  await expect(apps.getByRole("button", { name: "Drive" })).toBeVisible();
  await results.getByRole("button", { name: "Advanced search" }).click();
  const sources = await results
    .getByRole("combobox", { name: "Source type" })
    .locator("option")
    .evaluateAll((options) =>
      options
        .map((option) => ({ type: option.getAttribute("value")!, label: option.textContent! }))
        .filter((option) => option.type),
    );
  const available = await request.post("/workspace-api/capabilities/knowledge.source.list", { data: {} });
  expect(sources.map((source) => source.type)).toEqual(
    (await available.json()).sources.map((source: { type: string }) => source.type),
  );
  await results.getByRole("button", { name: "Advanced search" }).click();
  await expect(results.getByRole("link", { name: "Circulate meeting agenda" })).toBeVisible();
  await search.press("ArrowDown");
  await expect(results.getByRole("link").first()).toBeFocused();
  await page.keyboard.press("ArrowUp");
  await expect(search).toBeFocused();
  for (const { label, type } of sources) {
    const response = page.waitForResponse(
      (res) => res.url().endsWith("/capabilities/knowledge.search") && res.request().postDataJSON().type === type,
    );
    const tab = apps.getByRole("button", { name: label, exact: true });
    if (await tab.count()) await tab.click();
    else {
      await apps.locator('button[aria-haspopup="menu"]').click();
      await page.getByRole("menuitem", { name: label, exact: true }).click();
    }
    const res = await response;
    expect(res.ok(), label).toBeTruthy();
    const { passages, unavailableModules } = await res.json();
    expect(
      passages.every((item: { resource: { type: string } }) => item.resource.type === type),
      label,
    ).toBeTruthy();
    await expect(results.getByRole("progressbar")).toHaveCount(0);
    await expect(apps.getByRole("button", { name: label, exact: true })).toBeVisible();
    if (type === "drive.file") {
      await expect(results.getByRole("link", { name: "Meeting notes" })).toHaveCount(1);
      await expect(results.getByText("Meeting agenda", { exact: true })).toBeVisible();
    }
    if (passages.length) await expect(results.getByRole("link").first()).toBeVisible();
    else if (!unavailableModules?.length)
      await expect(results.getByText("No readable sources matched your search.")).toBeVisible();
    await info.attach(type, { body: await results.screenshot(), contentType: "image/png" });
  }
});
