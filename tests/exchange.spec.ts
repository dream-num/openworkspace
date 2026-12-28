import { readFile } from "node:fs/promises";
import { expect, test } from "@playwright/test";
import { knowledgePdf } from "../apps/api/src/knowledge-pdf.testing";
import { resetPreferences, setLanguage } from "./support/localization";
import {
  cell,
  saved,
  menu,
  editorMenu,
  downloadSnapshot,
  startEmpty,
  openDriveDocument,
  importAndOpen,
  confirmEditCopy,
} from "./support/workspace";

// Office files in and out, through the workspace server.
test.beforeEach(startEmpty);

test("product homes offer just the formats their editor imports and leave cancelled choices on the device", async ({
  page,
  request,
}) => {
  for (const [kind, [accept, label]] of Object.entries({
    doc: [".docx,.doc", "document"],
    smartdoc: [".docx,.doc", "smart doc"],
    sheet: [".xlsx,.xls,.csv,.tsv", "spreadsheet"],
    base: [".xlsx,.xls,.csv,.tsv", "smart table"],
    slide: [".pptx,.ppt", "presentation"],
    pdf: [".pdf", "PDF"],
  })) {
    await page.goto("/#/" + kind);
    await page.getByRole("button", { name: "Import", exact: true }).click();
    const dialog = page.getByRole("dialog", { name: /^Import into / });
    await expect(dialog.getByRole("tab", { name: "Upload" })).toHaveAttribute("aria-selected", "true");
    const device = dialog.locator('input[type="file"]');
    await expect(device).toHaveAttribute("accept", accept);
    const confirm = dialog.getByRole("button", { name: "Import as new " + label, exact: true });
    await device.setInputFiles({ name: "cancelled.txt", mimeType: "application/pdf", buffer: Buffer.from("test") });
    await expect(confirm).toBeDisabled();
    await expect(dialog.getByText(/Choose one file in a supported format/)).toBeVisible();
    await device.setInputFiles({
      name: "cancelled" + accept.split(",")[0].toUpperCase(),
      mimeType: "",
      buffer: Buffer.from("test"),
    });
    await expect(confirm).toBeEnabled();
    await page.keyboard.press("Escape");
    await expect(dialog).toBeHidden();
  }
  await page.goto("/#/board");
  await expect(page.getByRole("heading", { name: "Recent whiteboards" })).toBeVisible();
  await expect(page.getByRole("button", { name: "Import", exact: true })).toHaveCount(0);
  const files = await (await request.get("/workspace-api/files")).json();
  expect(files.some((file: { name: string }) => file.name.startsWith("cancelled"))).toBe(false);
});

test("Sheets imports an existing compatible Drive upload from list view without changing the original", async ({
  page,
  request,
}) => {
  await page.goto("/#/files");
  await page.getByLabel("File upload").setInputFiles([
    { name: "items.CSV", mimeType: "text/csv", buffer: Buffer.from("Item,Count\nCards,42\n") },
    { name: "items.txt", mimeType: "text/plain", buffer: Buffer.from("skip") },
  ]);
  await expect(cell(page, "items.txt")).toBeVisible();
  await page.goto("/#/sheet");
  await page.getByRole("button", { name: "List view" }).click();
  await page.getByRole("button", { name: "Import", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "Import into Sheets" });
  await dialog.getByRole("searchbox").fill("items");
  await expect(dialog.getByRole("option", { name: /items.txt/ })).toHaveCount(0);
  await dialog.getByRole("option", { name: /items.CSV/ }).press("Enter");
  await dialog.getByRole("button", { name: "Import as new spreadsheet" }).click();
  await expect(page.getByRole("status").getByRole("button", { name: "Open in new tab" })).toBeVisible({
    timeout: 30_000,
  });
  await expect(page).toHaveURL(/#\/sheet$/);
  await expect(page.getByRole("link", { name: /^Open / }).first()).toHaveAccessibleName("Open items");
  const files = await (await request.get("/workspace-api/files")).json();
  expect(files.filter((file: { name: string }) => file.name.startsWith("items"))).toEqual(
    expect.arrayContaining([
      expect.objectContaining({ name: "items.CSV", kind: "upload" }),
      expect.objectContaining({ name: "items", kind: "sheet" }),
    ]),
  );
});

test("a resized editor retains the selected import and the link to the result", async ({ page }) => {
  await page.setViewportSize({ width: 1024, height: 800 });
  await page.goto("/#/sheet");
  await page.getByRole("button", { name: /Blank spreadsheet/ }).click();
  await saved(page);
  const original = page.url();
  await menu(page, "File", "Import");
  const dialog = page.getByRole("dialog", { name: "Import into Sheets" });
  await dialog.locator('input[type="file"]').setInputFiles({
    name: "Counts.csv",
    mimeType: "text/csv",
    buffer: Buffer.from("Item,Count\nCards,42\n"),
  });
  await page.setViewportSize({ width: 390, height: 844 });
  await expect(page.locator("html")).toHaveAttribute("data-form-factor", "mobile");
  await dialog.getByRole("button", { name: "Import as new spreadsheet" }).click();
  await expect(page.locator(".editor-shell.editor-mobile")).toBeVisible({ timeout: 30_000 });
  const open = page.getByRole("status").getByRole("button", { name: "Open in new tab" });
  const [imported] = await Promise.all([page.waitForEvent("popup"), open.click()]);
  await expect(imported.getByLabel("File name")).toHaveValue("Counts");
  await expect(page).toHaveURL(original);
});

test("PDF import on a narrow Chinese home rejects a spreadsheet and retries a failed upload", async ({
  page,
  request,
}) => {
  await setLanguage(request, "zh-CN");
  try {
    await page.setViewportSize({ width: 390, height: 844 });
    await page.goto("/#/pdf");
    await page.getByRole("button", { name: "导入", exact: true }).click();
    const dialog = page.getByRole("dialog", { name: "导入到 PDF" });
    const device = dialog.locator('input[type="file"]');
    const confirm = dialog.getByRole("button", { name: "导入为新 PDF" });
    await device.setInputFiles("tests/fixtures/prices.xlsx");
    await expect(dialog.getByText(/请选择一个支持的文件/)).toBeVisible();
    await expect(confirm).toBeDisabled();
    await device.setInputFiles({ name: "Broken.pdf", mimeType: "application/pdf", buffer: Buffer.from("invalid PDF") });
    await confirm.click();
    await expect(dialog.getByRole("alert")).toHaveText("无法导入此文件。请检查文件格式，并确认工作区服务正在运行。");
    await device.setInputFiles({
      name: "Contract.PDF",
      mimeType: "application/pdf",
      buffer: Buffer.from(knowledgePdf()),
    });
    const upload = Promise.withResolvers<void>();
    await page.route(
      "**/workspace-api/files/*/bytes",
      async (route) => {
        await upload.promise;
        await route.abort();
      },
      { times: 1 },
    );
    try {
      await confirm.click();
      await expect(confirm).toHaveAttribute("aria-busy", "true");
      await expect(confirm).toBeDisabled();
    } finally {
      upload.resolve();
    }
    await expect(dialog.getByRole("alert")).toHaveText("无法连接到服务器。请检查网络连接，然后重试。");
    await confirm.click();
    await expect(page.getByRole("status").getByRole("button", { name: "在新标签页中打开" })).toBeVisible({
      timeout: 30_000,
    });
    await expect(page).toHaveURL(/#\/pdf$/);
    const files = await (await request.get("/workspace-api/files")).json();
    expect(files.some((file: { name: string }) => file.name === "Broken")).toBe(false);
    expect(files.filter((file: { name: string }) => file.name === "Contract")).toEqual([
      expect.objectContaining({ kind: "pdf" }),
    ]);
  } finally {
    await resetPreferences({ request });
  }
});

test("opens an uploaded file with an editor and exports a board as PowerPoint", async ({ page, request }) => {
  const status = await request.get("/workspace-api/server").then((response) => response.json());
  expect(status.ok).toBe(true);
  await page.goto("/#/files");
  await page.getByLabel("File upload").setInputFiles({
    name: "stock.csv",
    mimeType: "text/csv",
    buffer: Buffer.from("Item,Quantity\nPens,82\nCards,42\n"),
  });
  // The upload stays as it is; editing creates a collaborative copy converted on the server.
  await cell(page, "stock.csv").dblclick();
  await expect(page.locator(".dv-paper pre")).toContainText("Pens,82");
  await page.getByTestId("drive-preview-edit-btn").click();
  const copy = await confirmEditCopy(page);
  await expect(copy.getByLabel("File name")).toHaveValue("stock");
  // Before the first save the editor loads and the server converts the file, which a busy machine takes longer over.
  await saved(copy, 20_000);
  const converted = await downloadSnapshot(copy);
  const sheet = converted.data.sheets[converted.data.sheetOrder[0]];
  expect(sheet.cellData[2][0].v).toBe("Cards");
  await copy.close();
  await page.goto("/#/files");
  await expect(cell(page, "stock.csv")).toBeVisible();
  await expect(cell(page, "stock")).toBeVisible();

  // With "Convert uploads" on, an Office file becomes an editor file as it arrives.
  await page.getByRole("button", { name: "Settings" }).click();
  await page.getByLabel(/Convert uploads/).check();
  await page.getByRole("button", { name: "OK", exact: true }).click();
  await page.getByLabel("File upload").setInputFiles("tests/fixtures/prices.xlsx");
  await expect(cell(page, "prices")).toBeVisible();
  await expect(cell(page, "prices.xlsx")).toHaveCount(0);
  const editor = await openDriveDocument(cell(page, "prices"));
  // Its first opening converts it, as above.
  await saved(editor, 20_000);
  const prices = await downloadSnapshot(editor);
  await editor.close();
  expect(prices.kind).toBe("sheet");
  expect(prices.data.sheets[prices.data.sheetOrder[0]].cellData[1][0].v).toBe("Pens");

  // A board is converted by the workspace server itself; an empty one has nothing to convert.
  await page.goto("/#/board");
  await page.getByRole("button", { name: /Blank whiteboard/ }).click();
  await saved(page);
  await editorMenu(page, "Download", "Microsoft PowerPoint (.pptx)");
  await expect(page.getByRole("alert")).toContainText("nothing to export");
  await page.locator(".univer-host").getByRole("button", { name: "Text", exact: true }).click();
  await page.mouse.click(700, 450);
  await page.keyboard.type("Launch plan");
  await page.keyboard.press("Escape");
  await page.mouse.click(1000, 700);
  await saved(page);
  // Without a server license the SDK allows ten exports a month; the export is checked while quota remains.
  if (status.modules.exchange?.exportQuota?.remaining !== 0) {
    const pending = page.waitForEvent("download");
    await editorMenu(page, "Download", "Microsoft PowerPoint (.pptx)");
    const deck = await pending;
    expect(deck.suggestedFilename()).toBe("Untitled whiteboard.pptx");
    expect((await readFile(await deck.path())).subarray(0, 2).toString()).toBe("PK");
  }
});

test("imports and exports Office files through the workspace server", async ({ page, request }) => {
  const status = await request.get("/workspace-api/server").then((response) => response.json());
  expect(status.ok).toBe(true);
  await page.goto("/#/sheet");
  await page.getByRole("button", { name: /Blank spreadsheet/ }).click();
  await saved(page);

  const editor = await importAndOpen(page, {
    name: "stock.csv",
    mimeType: "text/csv",
    buffer: Buffer.from("Item,Quantity\nPens,82\nCards,42\n"),
  });
  await expect(page.getByLabel("File name")).toHaveValue("Untitled spreadsheet");
  await expect(editor.getByLabel("File name")).toHaveValue("stock");
  // Before the first save the editor loads and the server converts the file, which a busy machine takes longer over.
  await saved(editor, 20_000);
  const imported = await downloadSnapshot(editor);
  const sheet = imported.data.sheets[imported.data.sheetOrder[0]];
  expect(sheet.cellData[1][0].v).toBe("Pens");
  expect(Number(sheet.cellData[2][1].v)).toBe(42);

  // Without a server license the SDK allows ten exports a month; the export is checked while quota remains.
  if (status.modules.exchange?.exportQuota?.remaining !== 0) {
    const pending = editor.waitForEvent("download");
    await menu(editor, "File", "Download", "Microsoft Excel (.xlsx)");
    const file = await pending;
    expect(file.suggestedFilename()).toBe("stock.xlsx");
    expect((await readFile(await file.path())).subarray(0, 2).toString()).toBe("PK");
  }
  await expect(editor.getByRole("alert")).toHaveCount(0);
});

test("imports an Excel workbook with a chart and displays the chart in preview, copy-and-edit, and File › Import", async ({
  page,
}, info) => {
  test.setTimeout(120_000);
  const warnings: string[] = [];
  page.context().on("console", (msg) => {
    const text = msg.text();
    if (/chart header configuration is invalid|cannot find unit|unit.*not found/i.test(text)) warnings.push(text);
  });

  // 1. Upload .xlsx with a chart in Drive and inspect read-only preview.
  await page.goto("/#/files");
  await page.getByLabel("File upload").setInputFiles("tests/fixtures/sales-chart.xlsx");
  await cell(page, "sales-chart.xlsx").dblclick();
  await expect(page.locator('.dv-office-host canvas[id^="univer-sheet-main-canvas_"]')).toBeVisible({
    timeout: 30_000,
  });
  await page.waitForTimeout(1500);
  expect(warnings).toEqual([]);
  await info.attach("xlsx-chart-preview", { body: await page.screenshot(), contentType: "image/png" });

  // 2. Create collaborative copy & edit from preview: chart unitId must be rebound to the new Drive file ID.
  await page.getByTestId("drive-preview-edit-btn").click();
  const copy = await confirmEditCopy(page);
  await expect(copy.getByLabel("File name")).toHaveValue("sales-chart");
  await saved(copy, 30_000);
  const copyId = new URL(copy.url()).hash.split("/")[2];
  const copySnap = await downloadSnapshot(copy);
  const copySheetId = copySnap.data.sheetOrder[0];
  const copyDrawingRes = copySnap.data.resources.find((r: { name: string }) => r.name === "SHEET_DRAWING_PLUGIN");
  const copyChartRes = copySnap.data.resources.find((r: { name: string }) => r.name === "SHEET_CHART_PLUGIN");
  expect(copyDrawingRes).toBeTruthy();
  expect(copyChartRes).toBeTruthy();
  const copyDrawings = JSON.parse(copyDrawingRes.data)[copySheetId]?.data ?? {};
  const copyChartEntries = JSON.parse(copyChartRes.data)[copySheetId] ?? [];
  expect(Object.keys(copyDrawings).length).toBeGreaterThan(0);
  expect(copyChartEntries.length).toBeGreaterThan(0);
  for (const drawing of Object.values(copyDrawings) as { unitId?: string }[]) {
    expect(drawing.unitId).toBe(copyId);
  }
  expect(copyChartEntries[0].rangeInfo?.rangeInfo?.unitId).toBe(copyId);
  await copy.waitForTimeout(1500);
  expect(warnings).toEqual([]);
  await info.attach("xlsx-chart-editor", { body: await copy.screenshot(), contentType: "image/png" });

  // 3. Also verify File › Import inside Sheets rebinds and renders the chart cleanly.
  const editor = await importAndOpen(copy, "tests/fixtures/sales-chart.xlsx");
  await saved(editor, 30_000);
  const importedId = new URL(editor.url()).hash.split("/")[2];
  expect(importedId).not.toBe(copyId);
  const importedSnap = await downloadSnapshot(editor);
  const importedSheetId = importedSnap.data.sheetOrder[0];
  const importedDrawings =
    JSON.parse(importedSnap.data.resources.find((r: { name: string }) => r.name === "SHEET_DRAWING_PLUGIN").data)[
      importedSheetId
    ]?.data ?? {};
  const importedCharts =
    JSON.parse(importedSnap.data.resources.find((r: { name: string }) => r.name === "SHEET_CHART_PLUGIN").data)[
      importedSheetId
    ] ?? [];
  expect(Object.keys(importedDrawings).length).toBeGreaterThan(0);
  expect(importedCharts.length).toBeGreaterThan(0);
  for (const drawing of Object.values(importedDrawings) as { unitId?: string }[]) {
    expect(drawing.unitId).toBe(importedId);
  }
  expect(importedCharts[0].rangeInfo?.rangeInfo?.unitId).toBe(importedId);
  await editor.waitForTimeout(1500);
  expect(warnings).toEqual([]);
  await expect(editor.getByRole("alert")).toHaveCount(0);
});
