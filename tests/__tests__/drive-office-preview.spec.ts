import { readFile } from "node:fs/promises";
import { expect, test } from "@playwright/test";
import type { Request } from "@playwright/test";
import { resetPreferences, setLanguage } from "../support/localization";
import {
  cell,
  downloadSnapshot,
  firstSheet,
  menu,
  openProduct,
  saved,
  SERVER,
  startEmpty,
  openDriveDocument,
  confirmEditCopy,
} from "../support/workspace";

/*
 * Google Drive standard Office original preview + Edit-copy confirmation flow:
 *  1. Uploading an Office file (prices.xlsx) keeps the original with a spreadsheet icon
 *     and shows a non-blocking quick-action toast (Preview / Edit copy).
 *  2. Double-clicking the original Office file opens an inline read-only Univer preview
 *     without creating a duplicate file or allowing accidental edits.
 *  3. Clicking Edit opens the "Create editable copy?" confirmation modal; cancelling leaves
 *     Drive untouched, while confirming creates a collaborative copy with the chosen name
 *     alongside the untouched original.
 *  4. Double-clicking the native Univer copy opens directly in the full editor with no modal.
 */

test.beforeEach(startEmpty);

test("the Chinese upload notice links to the same copy if the browser blocks a new tab", async ({ page, request }) => {
  await setLanguage(request, "zh-CN");
  try {
    await page.setViewportSize({ width: 390, height: 844 });
    await page.goto("/#/files");
    await page.getByLabel("上传文件", { exact: true }).setInputFiles("tests/fixtures/prices.xlsx");
    await page.getByTestId("drive-upload-toast-edit").click();
    const dialog = page.getByRole("dialog", { name: "创建可编辑副本？" });
    await expect(dialog).toContainText("新标签页");
    await dialog.getByLabel("副本名称").fill("库存核对");
    await page.evaluate(() => {
      window.open = () => null;
    });
    await dialog.getByRole("button", { name: "创建副本并编辑" }).click();
    const link = page.getByRole("link", { name: "在新标签页中打开" });
    await expect(link).toBeVisible();
    const [editor] = await Promise.all([page.waitForEvent("popup"), link.click()]);
    await expect(editor).toHaveURL(/#\/file\//);
    await expect(page).toHaveURL(/#\/files$/);
    const files = await (await request.get(`${SERVER}/workspace-api/files`)).json();
    expect(files.filter((file: { name: string }) => file.name === "库存核对")).toEqual([
      expect.objectContaining({ kind: "sheet" }),
    ]);
  } finally {
    await resetPreferences({ request });
  }
});

test("uploads Office original, previews read-only without duplicating, confirms copy creation, and opens native copy directly", async ({
  page,
  request,
}) => {
  test.setTimeout(120_000);

  // 1. Upload prices.xlsx with default settings (Convert uploads off).
  await page.goto("/#/files");
  await page.getByLabel("File upload").setInputFiles("tests/fixtures/prices.xlsx");

  const originalCard = cell(page, "prices.xlsx");
  await expect(originalCard).toBeVisible();
  await expect(originalCard.locator(".dr-card-head use")).toHaveAttribute("href", /#file-sheet$/);
  await expect(originalCard.locator(".dr-card-head strong")).toHaveText("prices");
  await expect(originalCard.getByTestId("drive-format-badge")).toHaveText("XLSX");

  const toast = page.locator(".dr-toast");
  await expect(toast).toBeVisible();
  await expect(toast).toContainText('Uploaded "prices.xlsx" (original kept)');
  await expect(toast.getByRole("button", { name: "Preview", exact: true })).toBeVisible();
  await expect(toast.getByRole("button", { name: "Edit copy", exact: true })).toBeVisible();

  const initialFiles = (await (await request.get(`${SERVER}/workspace-api/files`)).json()) as {
    id: string;
    name: string;
    kind: string;
  }[];
  const upload = initialFiles.find((file) => file.name === "prices.xlsx");
  expect(upload).toBeDefined();
  expect(initialFiles.filter((file) => file.name.toLowerCase().includes("prices")).map((file) => file.name)).toEqual([
    "prices.xlsx",
  ]);
  const originalBytes = await (await request.get(`${SERVER}/workspace-api/files/${upload!.id}/content`)).body();

  // 2. Double-clicking prices.xlsx opens inline read-only Office preview without creating any duplicate.
  const previewLoad = Promise.withResolvers<void>();
  await page.route("**/OfficePreview-*.js", async (route) => {
    await previewLoad.promise;
    await route.continue();
  });
  const loading = page.getByRole("progressbar", { name: "Loading read-only preview of prices…" });
  try {
    await originalCard.dblclick();
    await expect(loading).toBeVisible();
    await expect(loading).toBeEmpty();
  } finally {
    previewLoad.resolve();
  }
  await expect(page.getByRole("heading", { name: "prices.xlsx" })).toHaveText("prices");
  await expect(page.getByTestId("drive-preview-original-badge")).toHaveText("XLSX · Original · Read-only");
  const pendingDownload = page.waitForEvent("download");
  await page.getByRole("button", { name: "Download", exact: true }).click();
  const download = await pendingDownload;
  expect(download.suggestedFilename()).toBe("prices.xlsx");
  expect(await readFile((await download.path())!)).toEqual(originalBytes);

  const previewHost = page.getByTestId("drive-office-preview-host");
  await expect(previewHost).toBeVisible({ timeout: 30_000 });
  await expect(previewHost).toHaveAttribute("data-readonly", "true");
  await expect(previewHost).toHaveAttribute("data-state", "ready", { timeout: 30_000 });
  await expect(loading).toBeHidden();
  const previewCanvas = previewHost.locator('canvas[id^="univer-sheet-main-canvas_"]');
  await expect(previewCanvas).toBeVisible({ timeout: 30_000 });
  const formulaBar = previewHost.locator('[data-u-comp="formula-bar"]');
  await expect(formulaBar.locator("canvas").first()).toBeVisible();
  const address = formulaBar.locator('[data-u-comp="defined-name"] input');
  await expect(page.getByRole("menubar")).toHaveCount(0);

  const afterPreview = (await (await request.get(`${SERVER}/workspace-api/files`)).json()) as {
    id: string;
    name: string;
  }[];
  expect(afterPreview.filter((file) => file.name.toLowerCase().includes("prices")).map((file) => file.name)).toEqual([
    "prices.xlsx",
  ]);

  // Clicking & typing on the read-only canvas triggers no save and leaves the original bytes untouched.
  const writeRequests: string[] = [];
  const trackWrites = (req: Request) => {
    if (["POST", "PUT", "PATCH"].includes(req.method()) && req.url().includes("/workspace-api/files")) {
      writeRequests.push(`${req.method()} ${req.url()}`);
    }
  };
  page.on("request", trackWrites);
  await previewCanvas.dblclick({ position: { x: 76, y: 35 } });
  await expect(address).toHaveValue("A1");
  await page.keyboard.type("ShouldNotSave");
  // Enter would dismiss a protected-range alert. Navigation should work immediately without it.
  await page.keyboard.press("ArrowDown");
  await expect(address).toHaveValue("A2");
  await expect(page.getByRole("dialog")).toHaveCount(0);
  page.off("request", trackWrites);

  expect(writeRequests).toEqual([]);
  await expect(page.locator(".save-status")).toHaveCount(0);
  const bytesAfterType = await (await request.get(`${SERVER}/workspace-api/files/${upload!.id}/content`)).body();
  expect(bytesAfterType.equals(originalBytes)).toBe(true);

  // 3. Clicking Edit opens the "Create editable copy?" confirmation dialog; Cancel creates nothing.
  const edit = page.getByTestId("drive-preview-edit-btn");
  for (const width of [390, 320, 1440]) {
    await page.setViewportSize({ width, height: 900 });
    // A form factor change mounts a new viewer. The previous one can still report ready during the resize.
    await expect(page.locator("html")).toHaveAttribute("data-form-factor", width === 1440 ? "desktop" : "mobile");
    await expect(previewHost).toHaveAttribute("data-state", "ready", { timeout: 30_000 });
    await expect(edit).toBeInViewport({ ratio: 1 });
    await expect(page.getByRole("button", { name: "More actions", exact: true })).toBeInViewport({ ratio: 1 });
    expect(await page.locator(".dv-bar h1").evaluate((el) => el.clientWidth)).toBeGreaterThan(0);
  }
  await edit.press("Enter");
  const dialog = page.getByTestId("drive-edit-copy-dialog");
  await expect(dialog).toBeVisible();
  await expect(page.getByRole("dialog")).toContainText("Create editable copy?");
  await expect(dialog.getByLabel("Copy name")).toHaveValue("prices");
  await expect(dialog.getByLabel("Copy name")).toBeFocused();

  await dialog.getByRole("button", { name: "Cancel", exact: true }).click();
  await expect(dialog).toHaveCount(0);
  await expect(edit).toBeFocused();
  const afterCancel = (await (await request.get(`${SERVER}/workspace-api/files`)).json()) as { name: string }[];
  expect(afterCancel.filter((file) => file.name.toLowerCase().includes("prices")).map((file) => file.name)).toEqual([
    "prices.xlsx",
  ]);

  // Clicking Edit again, renaming the copy to "Q4 Prices Copy", and confirming opens the collaborative Sheets editor.
  await page.getByTestId("drive-preview-edit-btn").click();
  await expect(dialog).toBeVisible();
  await dialog.getByLabel("Copy name").fill("Q4 Prices Copy");
  await expect(dialog).toContainText("in a new tab");
  const copy = await confirmEditCopy(page);
  await expect(previewHost).toHaveAttribute("data-state", "ready");

  await expect(copy.getByLabel("File name")).toHaveValue("Q4 Prices Copy", { timeout: 30_000 });
  await expect(copy.getByRole("menubar")).toBeVisible({ timeout: 30_000 });
  await saved(copy, 30_000);
  const snapshot = await downloadSnapshot(copy);
  expect(snapshot.kind).toBe("sheet");
  expect(firstSheet(snapshot)[1][0].v).toBe("Pens");
  await copy.close();

  // Returning to Drive confirms BOTH the untouched original prices.xlsx and the new Q4 Prices Copy exist.
  await page.goto("/#/files");
  await expect(cell(page, "prices.xlsx")).toBeVisible();
  await expect(cell(page, "prices.xlsx").getByTestId("drive-format-badge")).toHaveText("XLSX");
  await expect(cell(page, "Q4 Prices Copy")).toBeVisible();
  await expect(cell(page, "Q4 Prices Copy").getByTestId("drive-format-badge")).toHaveCount(0);

  const bytesAfterCopy = await (await request.get(`${SERVER}/workspace-api/files/${upload!.id}/content`)).body();
  expect(bytesAfterCopy.equals(originalBytes)).toBe(true);

  // 4. Double-clicking the native Univer file opens directly into the full editor with zero confirmation dialog.
  const editor = await openDriveDocument(cell(page, "Q4 Prices Copy"));
  await expect(editor.getByLabel("File name")).toHaveValue("Q4 Prices Copy", { timeout: 30_000 });
  await expect(editor.getByRole("menubar")).toBeVisible({ timeout: 30_000 });
  await expect(editor.getByTestId("drive-edit-copy-dialog")).toHaveCount(0);
  await expect(editor.getByTestId("drive-preview-original-badge")).toHaveCount(0);
  await saved(editor, 30_000);
});

test("previews an exported PowerPoint original and keeps its bytes when opening an editable copy", async ({
  page,
  request,
}) => {
  test.setTimeout(120_000);
  await openProduct(page, "Slides");
  await page.getByRole("button", { name: /^Monthly business review/ }).click();
  await saved(page);
  const pending = page.waitForEvent("download");
  await menu(page, "File", "Download", "Microsoft PowerPoint (.pptx)");
  const file = await pending;
  const bytes = await readFile((await file.path())!);
  const name = "Review.pptx";
  await page.goto("/#/files");
  await page.getByLabel("File upload").setInputFiles({
    name,
    buffer: bytes,
    mimeType: "application/vnd.openxmlformats-officedocument.presentationml.presentation",
  });
  const renderErrors: string[] = [];
  page.on("pageerror", (error) => renderErrors.push(error.message));
  await cell(page, name).dblclick();
  await expect(page.getByRole("heading", { name })).toHaveText("Review");
  const host = page.getByTestId("drive-office-preview-host");
  await expect(host).toHaveAttribute("data-state", "ready", { timeout: 30_000 });
  await expect(host.locator("canvas:visible").first()).toBeVisible();
  const thumbnails = host.locator('[data-u-comp="slide-thumbnail-item"]');
  await expect(thumbnails.nth(1)).toBeVisible();
  await thumbnails.nth(1).click();
  await expect(thumbnails.nth(1)).toHaveAttribute("aria-current", "page");
  await thumbnails.nth(1).press("Delete");
  await expect(thumbnails).toHaveCount(5);
  await expect(thumbnails.nth(1)).toHaveAttribute("aria-current", "page");
  await expect(host.getByRole("button", { name: "+ Add slide", exact: true })).toBeHidden();
  expect(renderErrors).toEqual([]);
  await expect(host).toHaveAttribute("data-readonly", "true");
  await expect(page.getByRole("menubar")).toHaveCount(0);
  const files = (await (await request.get(`${SERVER}/workspace-api/files`)).json()) as { id: string; name: string }[];
  const originals = files.filter((file) => file.name === name);
  expect(originals).toHaveLength(1);
  await page.getByTestId("drive-preview-edit-btn").click();
  const copy = await confirmEditCopy(page);
  await expect(thumbnails.nth(1)).toHaveAttribute("aria-current", "page");
  await saved(copy);
  expect(JSON.stringify((await downloadSnapshot(copy)).data)).toContain("More visitors took a guided walk");
  expect(await (await request.get(`${SERVER}/workspace-api/files/${originals[0].id}/content`)).body()).toEqual(bytes);
});
