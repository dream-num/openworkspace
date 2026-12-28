import { expect, test } from "@playwright/test";
import type { Page } from "@playwright/test";
import { downloadSnapshot, menu, openProduct, resource, saved, startEmpty, tool } from "../support/workspace";

test.beforeEach(startEmpty);

async function ready(page: Page) {
  await saved(page, 30_000);
  // The file can be saved while the editor is still loading and about to take focus.
  await expect(page.locator('[data-u-comp="workbench-skeleton-content"]')).toHaveCount(0);
}

async function blank(page: Page, product: string) {
  await openProduct(page, product);
  await page
    .getByRole("button", { name: /^Blank / })
    .first()
    .click();
  await ready(page);
}

async function reopen(page: Page) {
  // Download flushes the editor's pending operations before checking the saved copy.
  await downloadSnapshot(page);
  await saved(page, 30_000);
  await page.reload();
  await ready(page);
  return downloadSnapshot(page);
}

// The sidebar is shared. Exercise the document header and the compact Whiteboard entry here.
// The per-editor mention and navigation journeys cover opening the correct discussion.
for (const product of ["Docs", "Whiteboard"]) {
  test(`${product} opens and closes the localized Comments panel without changing the SDK sidebar snapshot`, async ({
    page,
  }) => {
    const errors: string[] = [];
    page.on("pageerror", (error) => errors.push(error.message));
    await blank(page, product);
    const comments = page.getByRole("button", { name: /^(Open )?comments$/i }).first();
    const header = page.locator('[data-u-comp="sidebar"] header');
    await comments.click();
    await expect(header.getByText("Comments", { exact: true })).toBeVisible();
    await header.getByRole("button").first().click();
    await expect(header).toBeHidden();
    await comments.click();
    await expect(header.getByText("Comments", { exact: true })).toBeVisible();
    expect(errors).toEqual([]);
  });
}

for (const product of ["Docs", "Smart Docs"]) {
  test(`${product} enables SmartArt tools for the selected diagram and saves the design and nodes`, async ({
    page,
  }, info) => {
    await blank(page, product);
    await menu(page, "Format");
    await expect(page.getByRole("menuitem", { name: "SmartArt", exact: true })).toBeDisabled();
    await page.keyboard.press("Escape");
    await menu(page, "Insert", "SmartArt");
    await page.getByRole("button", { name: "Basic Process", exact: true }).click();
    await saved(page, 30_000);
    await page.mouse.click(450, 275);
    await expect(page.locator('[data-u-comp="shape-floating-toolbar"]')).toBeHidden();
    await menu(page, "Format", "SmartArt", "Layout");
    await page.getByRole("button", { name: "Step Up Process", exact: true }).click();
    await menu(page, "Format", "SmartArt", "Change colors");
    await page.getByRole("button", { name: "Color scheme 2", exact: true }).first().click();
    await menu(page, "Format", "SmartArt", "SmartArt styles");
    await page.getByRole("button", { name: "White Outline", exact: true }).click();
    await menu(page, "Format");
    const design = page.getByRole("menuitem", { name: "SmartArt", exact: true });
    await design.focus();
    await design.press("ArrowRight");
    await expect(page.getByRole("menuitem", { name: "Layout", exact: true })).toBeFocused();
    for (const name of ["Change colors", "SmartArt styles", "Add and edit shapes"]) {
      await page.keyboard.press("ArrowDown");
      await expect(page.getByRole("menuitem", { name, exact: true })).toBeFocused();
    }
    await page.keyboard.press("ArrowRight");
    const add = page.getByRole("button", { name: "Add shape", exact: true });
    await expect(add).toBeFocused();
    await info.attach("document-diagram-menu", { body: await page.screenshot(), contentType: "image/png" });
    if (product === "Docs") await page.keyboard.press("Enter");
    else await add.click();
    const after = page.getByRole("menuitem", { name: "Add shape after", exact: true });
    await expect(after).toBeVisible();
    await saved(page, 30_000);
    await after.click();
    await expect(page.locator("[data-smart-art-text-node-id] input")).toHaveCount(4);
    await page.mouse.click(1000, 650);
    const [shape] = JSON.parse(resource(await reopen(page), "DOC_SHAPE_PLUGIN"));
    const diagram = shape.shapeData.smartArt;
    expect(diagram.layout.id).toMatch(/\/StepUpProcess$/);
    expect(diagram.style.quickStyleId).toMatch(/\/simple2$/);
    expect(diagram.style.colorStyleId).toMatch(/\/accent0_2$/);
    expect(diagram.rootNodeIds).toHaveLength(4);
  });
}

for (const product of ["Docs", "Slides"]) {
  test(`${product} menu search follows the selected SmartArt and opens its gallery by keyboard`, async ({ page }) => {
    await blank(page, product);
    const search = page.getByRole("combobox", { name: "Search the menus" });
    const results = page.getByRole("option");
    await page.keyboard.press("Alt+Slash");
    await expect(search).toBeFocused();
    await search.fill("SmartArt");
    await expect(results.first()).toContainText("Insert");
    await search.press("Enter");
    await page.getByRole("button", { name: "Basic Process", exact: true }).click();
    await saved(page, 30_000);
    if (product !== "Slides") await page.mouse.click(450, 275);
    await search.fill("SmartArt");
    await expect(results.first()).toContainText("Format");
    await search.fill("SmartArt colors");
    await expect(results.first()).toContainText("Change colors");
    await search.press("Enter");
    const gallery = page.getByRole("menu", { name: "Change colors" });
    await expect(gallery.locator("button:enabled").first()).toBeFocused();
    await page.keyboard.press("Escape");
    await expect(gallery).toBeHidden();
    if (product === "Slides") {
      for (const label of ["Promote", "Move up"]) {
        await search.fill(label);
        await expect(results.filter({ hasText: "Format › SmartArt" })).toBeDisabled();
      }
    }
    await search.fill(product === "Slides" ? "Add shape after" : "Add shape");
    await search.press("Enter");
    if (product !== "Slides") await page.getByRole("button", { name: "Add shape", exact: true }).click();
    await page.getByRole("menuitem", { name: "Add shape after", exact: true }).click();
    await page.mouse.click(1055, 681);
    await search.fill("SmartArt colors");
    await expect(results).toHaveCount(0);
    await search.press("Escape");
    const snapshot = await reopen(page);
    const { data } = snapshot;
    const shape =
      product === "Slides"
        ? Object.values(data.slides[data.slideOrder[0]].elements)[0]
        : JSON.parse(resource(snapshot, "DOC_SHAPE_PLUGIN"))[0];
    expect(shape.shapeData.smartArt.rootNodeIds).toHaveLength(4);
  });
}

test("Docs removes the previous SmartArt extrusion when switching 3D styles", async ({ page }) => {
  await blank(page, "Docs");
  await menu(page, "Insert", "SmartArt");
  await page.getByRole("button", { name: "Basic Process", exact: true }).click();
  await saved(page, 30_000);
  for (const name of ["Brick Scene", "Inset"]) {
    await page.mouse.click(450, 275);
    await menu(page, "Format", "SmartArt", "SmartArt styles");
    await page.getByRole("button", { name, exact: true }).click();
    const [shape] = JSON.parse(resource(await reopen(page), "DOC_SHAPE_PLUGIN"));
    const diagram = shape.shapeData.smartArt;
    const parts = Object.values<{ shapeData: { shape3d?: { extrusionHeight?: number } } }>(diagram.presentationShapes);
    expect(diagram.style.quickStyleId).toMatch(name === "Brick Scene" ? /\/3d5$/ : /\/3d2$/);
    expect(parts.some((part) => part.shapeData.shape3d?.extrusionHeight === 30)).toBe(name === "Brick Scene");
  }
});

test("Docs opens custom insertion options before there is a table of contents", async ({ page }) => {
  await blank(page, "Docs");
  await page.mouse.click(442, 259);
  await page.keyboard.type("Agenda");
  await page.keyboard.press("ControlOrMeta+Alt+1");
  await page.keyboard.press("Enter");
  await menu(page, "Insert", "Page elements", "Table of contents", "Custom table of contents…");
  const dialog = page.getByRole("dialog");
  await expect(dialog).toContainText("Show levels");
  await expect(dialog).toContainText("Show page numbers");
});

test("Docs saves the outline level and citation style and opens the SDK note settings", async ({ page }) => {
  await blank(page, "Docs");
  await page.mouse.click(442, 259);
  await page.keyboard.type("Outline");
  await menu(page, "Tools", "Citations", "Table of contents level", "Level 1");
  await menu(page, "Tools", "Citations", "Citation style", "IEEE");
  const { data } = await reopen(page);
  expect(data.body.paragraphs[0].paragraphStyle.outlineLevel).toBe(0);
  await menu(page, "Tools", "Citations", "Citation style");
  await expect(page.getByRole("menuitemcheckbox", { name: "IEEE" })).toBeChecked();
  await page.mouse.click(1150, 635);
  await page.mouse.click(442, 259);
  await menu(page, "Insert", "Page elements", "Footnote");
  await page.keyboard.type("First note");
  await menu(page, "Tools", "Citations");
  await expect(page.getByRole("menuitem", { name: "Bibliography", exact: true })).toBeDisabled();
  await page.mouse.click(1150, 635);
  await page.mouse.click(452, 259);
  await menu(page, "Tools", "Citations", "Next footnote");
  for (const label of ["Next footnote", "Previous footnote", "Next endnote", "Previous endnote"]) {
    await expect(page.locator(".ow-menu.nested").last().getByText(label, { exact: true })).toBeVisible();
  }
  await page.mouse.click(1150, 635);
  await menu(page, "Tools", "Citations", "Note settings", "Footnote settings");
  await expect(page.getByRole("dialog")).toContainText("Footnote settings");
});

test("Docs inserts Works Cited through the bibliography menu and exposes citation sources", async ({ page }) => {
  await blank(page, "Docs");
  await page.mouse.click(442, 259);
  await page.keyboard.type("References");
  await page.keyboard.press("Enter");
  await menu(page, "Tools", "Citations", "Insert citation…");
  await expect(page.getByText(/Add new source/i).first()).toBeVisible();
  await page.mouse.click(1150, 635);
  await page.mouse.click(442, 259);
  await page.keyboard.press("End");
  await menu(page, "Tools", "Citations", "Bibliography", "Works Cited");
  // A new document has no sources. The editor reports this while inserting the field.
  await page
    .getByRole("dialog", { name: "Reference warnings" })
    .getByRole("button", { name: "Close", exact: true })
    .first()
    .click();
  expect((await reopen(page)).data.body.dataStream).toContain("Works Cited");
});

test("Sheets saves quick conditional formatting and date validation rules", async ({ page }) => {
  await blank(page, "Sheets");
  const grid = page.locator('.univer-host canvas[id^="univer-sheet-main-canvas_"]');
  await grid.click({ position: { x: 76, y: 35 } });
  for (const value of ["12", "21", "25"]) {
    await page.keyboard.type(value);
    await page.keyboard.press("Enter");
  }
  const apply = async (x: number, y: number, group: string, submenu: string, preset: string) => {
    await grid.click({ position: { x, y } });
    await menu(page, group, submenu);
    // The default preset and its parent can share a label.
    await page.locator(".ow-menu.nested").getByRole("menuitem", { name: preset, exact: true }).click();
    await expect(page.getByRole("menu")).toHaveCount(0);
    await saved(page, 30_000);
  };
  await apply(76, 35, "Format", "Data bar", "Data bar");
  await apply(76, 60, "Format", "Icon set", "Shape");
  await apply(188, 35, "Insert", "Date", "Date & time");
  await apply(188, 60, "Insert", "Date", "Date");
  await grid.click({ position: { x: 76, y: 35 } });
  const snapshot = await reopen(page);
  const rules = resource(snapshot, "SHEET_CONDITIONAL_FORMATTING_PLUGIN");
  expect(rules).toContain('"dataBar"');
  expect(rules).toContain('"iconSet"');
  const validation = resource(snapshot, "SHEET_DATA_VALIDATION_PLUGIN");
  expect(validation).toContain('"showTime":true');
  expect(validation.match(/"type":"date"/g)).toHaveLength(2);
});

test("Sheets sets the crosshair color and saves the workbook calculation options", async ({ page }) => {
  await blank(page, "Sheets");
  await menu(page, "View", "Show", "Crosshair highlight color");
  await page.locator('.office-native-panel [style*="background-color"]').nth(2).click();
  await menu(page, "View", "Show");
  await expect(page.getByRole("menuitemcheckbox", { name: "Crosshair highlight", exact: true })).toBeChecked();
  await page.mouse.click(1150, 635);
  const search = page.getByRole("combobox", { name: "Search the menus" });
  await search.fill("Calculation options");
  await search.press("Enter");
  const dialog = page.getByRole("dialog");
  await dialog.getByText("Enable iterative calculation").click();
  await dialog.getByRole("button", { name: "OK", exact: true }).click();
  await expect(dialog).toBeHidden();
  expect((await reopen(page)).data.calculationSettings).toMatchObject({ iterativeCalculation: true });
});

test("Sheets adds and removes the worksheet background image", async ({ page }) => {
  await blank(page, "Sheets");
  const buffer = await page.screenshot({ clip: { x: 10, y: 10, width: 130, height: 93 } });
  await menu(page, "View", "Background image");
  await expect(page.getByRole("menuitem", { name: "Delete background image", exact: true })).toBeDisabled();
  const choosing = page.waitForEvent("filechooser");
  await page.getByText("Add background image", { exact: true }).click();
  const uploaded = page.waitForResponse(
    (response) => response.url().includes("/universer-api/stream/file/upload") && response.ok(),
  );
  await (await choosing).setFiles({ name: "background.png", mimeType: "image/png", buffer });
  await uploaded;
  await saved(page, 30_000);
  const { data } = await reopen(page);
  expect(data.sheets[data.sheetOrder[0]].backgroundImage).toBeTruthy();
  await menu(page, "View", "Background image", "Delete background image");
  const removed = await reopen(page);
  expect(removed.data.sheets[data.sheetOrder[0]].backgroundImage).toBeFalsy();
});

test("Smart Docs saves the appearance and lock of the active control", async ({ page }) => {
  await blank(page, "Smart Docs");
  await menu(page, "Insert", "Content controls", "Plain text");
  await menu(page, "Format", "Content control", "Appearance", "Start/end tags");
  await menu(page, "Format", "Content control", "Lock", "Control cannot be removed");
  const { data } = await reopen(page);
  expect(data.body.customRanges[0].properties).toMatchObject({ kind: "text", appearance: "tags", lock: "sdtLocked" });
});

test("Docs keeps next column, even page and odd page section breaks", async ({ page }) => {
  await blank(page, "Docs");
  await page.mouse.click(442, 259);
  for (const type of ["next column", "even page", "odd page"]) {
    await page.keyboard.type(type);
    await menu(page, "Insert", "Break", `Section break (${type})`);
    await expect(page.getByRole("menu")).toHaveCount(0);
    await saved(page, 30_000);
  }
  const sectionTypes = async () => {
    const { data } = await downloadSnapshot(page);
    return data.body.sectionBreaks.map((section: { sectionType?: number }) => section.sectionType);
  };
  const inserted = await sectionTypes();
  expect(inserted).toEqual(expect.arrayContaining([2, 4, 5]));
  await saved(page, 30_000);
  await page.reload();
  await saved(page, 30_000);
  expect(await sectionTypes()).toEqual(inserted);
});

test("Sheets keeps shrink to fit, opens print layout and reapplies and clears a filter", async ({ page }) => {
  await blank(page, "Sheets");
  const grid = page.locator('.univer-host canvas[id^="univer-sheet-main-canvas_"]');
  const first = { position: { x: 76, y: 35 } };
  await grid.click(first);
  for (const city of ["City", "Rome", "Paris"]) {
    await page.keyboard.type(city);
    await page.keyboard.press("Enter");
  }
  await grid.click(first);
  await menu(page, "Format", "Wrapping", "Shrink to fit");
  await menu(page, "View", "Print layout");
  await expect(page.getByRole("complementary", { name: "Sidebar panel" })).toContainText("Print layout");
  const { data } = await reopen(page);
  const cell = data.sheets[data.sheetOrder[0]].cellData[0][0];
  expect(data.styles[cell.s].stf).toBe(1);
  await grid.click(first);
  await menu(page, "Data");
  for (const name of ["Clear filter conditions", "Re-calc filter conditions", "Add a slicer", "Timeline"]) {
    await expect(page.getByRole("menuitem", { name, exact: true })).toBeDisabled();
  }
  await page.getByRole("menuitem", { name: "Create a filter", exact: true }).click();
  await grid.click({ position: { x: 127, y: 35 } });
  await page.getByRole("treeitem", { name: /Rome/ }).locator('[data-u-comp="checkbox"]').click();
  await page.getByRole("button", { name: "Confirm", exact: true }).click();
  const criteria = async () =>
    JSON.parse(resource(await downloadSnapshot(page), "SHEET_FILTER_PLUGIN"))[data.sheetOrder[0]];
  await menu(page, "Data", "Re-calc filter conditions");
  expect((await criteria()).cachedFilteredOut).toEqual([1]);
  await menu(page, "Data", "Clear filter conditions");
  expect(await criteria()).toMatchObject({ filterColumns: [], cachedFilteredOut: [] });
});

test("Sheets extends a table when typing below it and keeps the new row after reopening", async ({ page }) => {
  await blank(page, "Sheets");
  const grid = page.locator('.univer-host canvas[id^="univer-sheet-main-canvas_"]');
  await grid.click({ position: { x: 76, y: 35 } });
  for (const city of ["City", "Rome", "Paris"]) {
    await page.keyboard.type(city);
    await page.keyboard.press("Enter");
  }
  await grid.click({ position: { x: 76, y: 35 } });
  await page.keyboard.press("Shift+ArrowDown");
  await page.keyboard.press("Shift+ArrowDown");
  await menu(page, "Format", "Convert to table");
  const dialog = page.getByRole("dialog");
  await dialog.getByRole("button", { name: /OK|Confirm/ }).click();
  await expect(dialog).toBeHidden();
  const address = page.locator('.univer-host [data-u-comp="defined-name"] input');
  await address.fill("A4");
  await address.press("Enter");
  await expect(address).not.toBeFocused();
  await page.keyboard.type("Berlin");
  await page.keyboard.press("Enter");
  await expect(address).toHaveValue("A5");
  const snapshot = await reopen(page);
  const id = snapshot.data.sheetOrder[0];
  expect(snapshot.data.sheets[id].cellData[3][0].v).toBe("Berlin");
  expect(JSON.parse(resource(snapshot, "SHEET_TABLE_PLUGIN"))[id].tables[0].range).toMatchObject({
    startRow: 0,
    endRow: 3,
    startColumn: 0,
    endColumn: 0,
  });
});

for (const timeline of [false, true]) {
  test(`Sheets inserts and saves a ${timeline ? "date timeline on a pivot table" : "slicer on a table"}`, async ({
    page,
  }) => {
    await blank(page, "Sheets");
    const grid = page.locator('.univer-host canvas[id^="univer-sheet-main-canvas_"]');
    await grid.click({ position: { x: 76, y: 35 } });
    const field = timeline ? "Date" : "City";
    for (const [label, value] of [
      [field, "Sales"],
      [timeline ? "2026-01-01" : "Rome", "10"],
      [timeline ? "2026-03-02" : "Paris", "20"],
    ]) {
      await page.keyboard.type(label);
      await page.keyboard.press("Tab");
      await page.keyboard.type(value);
      await page.keyboard.press("Enter");
    }
    await grid.click({ position: { x: 76, y: 35 } });
    for (const key of ["Shift+ArrowRight", "Shift+ArrowDown", "Shift+ArrowDown"]) await page.keyboard.press(key);
    if (timeline) {
      await menu(page, "Insert", "Pivot chart", "With pivot table");
      await page.getByRole("button", { name: "OK", exact: true }).click();
      const fields = page.getByRole("complementary", { name: "Sidebar panel" }).locator('[data-u-comp="checkbox"]');
      await fields.first().click();
      await fields.nth(1).click();
      await saved(page, 30_000);
    } else {
      await menu(page, "Format", "Convert to table");
      await page
        .getByRole("dialog")
        .getByRole("button", { name: /OK|Confirm/ })
        .click();
    }
    await grid.last().click({ position: { x: 76, y: 60 } });
    await menu(page, "Data", timeline ? "Timeline" : "Add a slicer");
    const dialog = page.getByRole("dialog");
    await expect(dialog).toContainText(timeline ? "Insert timeline" : "Insert slicer");
    await dialog.getByRole("button", { name: "Apply", exact: true }).click();
    await menu(page, "Format");
    await expect(page.getByRole("menuitem", { name: "Slicer", exact: true })).toBeEnabled();
    await page.keyboard.press("Escape");
    const controls = JSON.parse(resource(await reopen(page), "SHEET_SLICER_PLUGIN"));
    expect(timeline ? controls.timelines : controls.slicers).toHaveLength(1);
    expect(timeline ? controls.timelineCaches : controls.slicerCaches).toMatchObject([{ sourceName: field }]);
  });
}

test("Sheets keeps the selected border style and color on all four edges", async ({ page }, info) => {
  await blank(page, "Sheets");
  await page.locator('.univer-host canvas[id^="univer-sheet-main-canvas_"]').click({ position: { x: 66, y: 32 } });
  const borders = page.getByRole("button", { name: "Borders", exact: true });
  for (const [setting, value] of [
    ["Border style", "Thick"],
    ["Border color", "#C81E1E"],
  ]) {
    await borders.click();
    await page.getByRole("button", { name: setting, exact: true }).click();
    await page.getByRole("button", { name: value, exact: true }).first().click();
    await expect(page.locator(".office-native-panel")).toBeHidden();
  }
  await borders.click();
  await info.attach("border-controls", {
    body: await page.locator(".office-native-panel").screenshot(),
    contentType: "image/png",
  });
  await page.getByRole("button", { name: "All borders", exact: true }).click();
  const { data } = await reopen(page);
  const cell = data.sheets[data.sheetOrder[0]].cellData[0][0];
  for (const edge of ["t", "b", "l", "r"])
    expect(data.styles[cell.s].bd[edge]).toMatchObject({ s: 13, cl: { rgb: "#c81e1e" } });
});

test("Slides pastes plain text and an image separately from the same clipboard contents", async ({ page }) => {
  await page.addInitScript(() => {
    const text = "Plain text from clipboard";
    const item = {
      types: ["text/plain", "image/png"],
      getType: (type: string) =>
        fetch(
          type === "text/plain"
            ? "data:text/plain," + encodeURIComponent(text)
            : document.createElement("canvas").toDataURL(),
        ).then((response) => response.blob()),
    };
    Object.defineProperty(navigator, "clipboard", { value: { readText: async () => text, read: async () => [item] } });
  });
  await blank(page, "Slides");
  await menu(page, "Edit", "Paste without formatting");
  await menu(page, "Edit", "Paste as image");
  const { data } = await reopen(page);
  const elements = Object.values(data.slides[data.slideOrder[0]].elements);
  expect(elements).toHaveLength(2);
  expect(JSON.stringify(elements)).toContain("Plain text from clipboard");
  expect(elements).toContainEqual(expect.objectContaining({ source: expect.any(String) }));
});

test("PDF Find uses the search panel and matches text on the page", async ({ page }) => {
  await blank(page, "PDF");
  await page.getByRole("button", { name: "Text box", exact: true }).click();
  // The new box hears no keys before it has finished loading, and nothing says when it does.
  await expect(page.locator("[data-pdf-docs-text-editor]")).toBeVisible();
  await saved(page, 30_000);
  await expect(page.locator('[data-u-comp="editor"][contenteditable="true"]:focus')).toBeAttached();
  await page.waitForTimeout(300);
  await page.keyboard.type("Find this text");
  await page.mouse.click(690, 710);
  await menu(page, "Edit", "Find");
  const panel = page.locator("[data-pdf-search-panel]");
  await panel.locator("input").fill("Find");
  await expect(panel).toContainText("1/1");
});

test("Slides keeps the chosen theme and reopens its native gallery on that theme", async ({ page }) => {
  await blank(page, "Slides");
  await menu(page, "Slide", "Change theme");
  const gallery = page.getByRole("button", { name: "Gallery", exact: true });
  await gallery.click();
  await expect(gallery).toHaveAttribute("aria-pressed", "true");
  await page.mouse.click(1150, 635);
  expect((await reopen(page)).data.theme.id).toBe("gallery");
  const search = page.getByRole("combobox", { name: "Search the menus" });
  await search.fill("Change theme");
  await search.press("Enter");
  await expect(gallery).toHaveAttribute("aria-pressed", "true");
});

test("Slides edits the selected table cell and keeps the new row and theme", async ({ page }) => {
  await blank(page, "Slides");
  await menu(page, "Insert", "Table");
  await page.locator('.office-table-cell[data-row="3"][data-col="3"]').click();
  await saved(page, 30_000);
  // The first click selects the table. The next selects the cell for row and column operations.
  await page.mouse.click(669, 370);
  await menu(page, "Format", "Table");
  const insert = page.getByRole("menuitem", { name: "Insert row above" });
  if (await insert.isDisabled()) {
    await page.keyboard.press("Escape");
    await page.keyboard.press("Escape");
    await page.mouse.click(669, 370);
    await menu(page, "Format", "Table");
  }
  await insert.click();
  await menu(page, "Format", "Table", "Table styles");
  await page.getByRole("button", { name: "Table theme", exact: true }).click();
  await page.getByRole("button", { name: "Medium 17", exact: true }).click();
  await page.mouse.click(1055, 686);
  const { tables } = JSON.parse(resource(await reopen(page), "SLIDE_TABLE_PLUGIN"));
  const [table] = Object.values(tables) as { rows: unknown[]; styleId: string }[];
  expect(table.rows).toHaveLength(4);
  expect(table.styleId).toBe("univerOrangeMediumFirstColumn");
});

test("Docs runs the menu shortcuts on selected text and leaves dialog input alone", async ({ page }) => {
  await blank(page, "Docs");
  await page
    .locator(".univer-host canvas:visible")
    .last()
    .click({ position: { x: 320, y: 100 } });
  await page.keyboard.type("Selected words");
  await page.keyboard.press("ControlOrMeta+a");
  const toolbar = page.getByRole("toolbar", { name: "Editing toolbar" });
  const size = toolbar.getByLabel("Font size", { exact: true });
  const original = Number(await size.inputValue());
  await page.keyboard.press("ControlOrMeta+Shift+Period");
  await expect(size).toHaveValue(String(original + 1));
  await page.keyboard.press("ControlOrMeta+Shift+Comma");
  await expect(size).toHaveValue(String(original));
  await page.keyboard.press("ControlOrMeta+i");
  const italic = toolbar.getByLabel("Italic", { exact: true });
  await expect(italic).toHaveAttribute("aria-pressed", "true");
  await page.keyboard.press("ControlOrMeta+Backslash");
  await expect(italic).toHaveAttribute("aria-pressed", "false");
  await expect(page.locator('[data-u-comp="sidebar"]')).toBeHidden();
  await page.keyboard.press("ControlOrMeta+Shift+h");
  const dialog = page.getByRole("dialog");
  await expect(dialog).toBeVisible();
  await dialog.getByRole("textbox").first().click();
  await page.keyboard.press("ControlOrMeta+Shift+Period");
  await expect(size).toHaveValue(String(original));
});

test("Docs keeps body, header and footer font sizes independent", async ({ page, request }) => {
  const { id } = await tool(request, "office_document_create", { kind: "doc", name: "Page elements", text: "Body" });
  await page.goto(`/#/file/${id}`);
  await saved(page, 30_000);
  const size = page.getByRole("toolbar", { name: "Editing toolbar" }).getByLabel("Font size", { exact: true });
  const setSize = async (points: string) => {
    await size.click();
    await size.fill(points);
    await size.press("Enter");
    await saved(page, 30_000);
  };
  await page
    .locator(".univer-host canvas:visible")
    .last()
    .click({ position: { x: 320, y: 100 } });
  await menu(page, "Edit", "Select all");
  await page.keyboard.press("ControlOrMeta+b");
  await setSize("15");
  await page.mouse.click(604, 245);
  for (const [part, points] of [
    ["Header", "18"],
    ["Footer", "24"],
  ] as const) {
    await menu(page, "Insert", "Page elements", part);
    await page.keyboard.type(part);
    await saved(page, 30_000);
    for (let i = 0; i < part.length; i++) await page.keyboard.press("Shift+ArrowLeft");
    await page.keyboard.press(part === "Header" ? "ControlOrMeta+i" : "ControlOrMeta+u");
    await setSize(points);
    await page.keyboard.press("Escape");
  }
  const { data } = await reopen(page);
  expect(data.body.dataStream.trim()).toBe("Body");
  expect(data.body.textRuns[0].ts).toMatchObject({ fs: 15, bl: 1 });
  expect(Object.values(data.headers)).toMatchObject([
    { body: { dataStream: "Header\r\n", textRuns: [{ ts: { fs: 18, it: 1 } }] } },
  ]);
  expect(Object.values(data.footers)).toMatchObject([
    { body: { dataStream: "Footer\r\n", textRuns: [{ ts: { fs: 24, ul: { s: 1 } } }] } },
  ]);
});

test("Sheets limits text formatting to the selected characters while editing a cell", async ({ page }) => {
  await blank(page, "Sheets");
  const grid = page.locator('.univer-host canvas[id^="univer-sheet-main-canvas_"]');
  await grid.click({ position: { x: 76, y: 35 } });
  await page.keyboard.type("Team");
  await page.keyboard.press("Shift+ArrowLeft");
  await page.keyboard.press("Shift+ArrowLeft");
  await page.keyboard.press("ControlOrMeta+i");
  const toolbar = page.getByRole("toolbar", { name: "Editing toolbar" });
  await toolbar.getByRole("button", { name: "Bold", exact: true }).click();
  const size = toolbar.getByLabel("Font size", { exact: true });
  await size.click();
  await size.fill("21");
  await size.press("Enter");
  await grid.click({ position: { x: 182, y: 100 } });
  const { data } = await reopen(page);
  const cell = data.sheets[data.sheetOrder[0]].cellData[0][0];
  expect(cell.p.body.dataStream.trim()).toBe("Team");
  expect(cell.p.body.textRuns).toContainEqual(
    expect.objectContaining({ st: 2, ed: 4, ts: expect.objectContaining({ bl: 1, it: 1, fs: 21 }) }),
  );
});

for (const product of ["Docs", "Slides"]) {
  test(`${product} applies table tools to the selected table`, async ({ page }) => {
    await blank(page, product);
    const toolbar = page.getByRole("toolbar", { name: "Editing toolbar" });
    const font = toolbar.getByLabel("Font family", { exact: true });
    const position = product === "Slides" ? undefined : await font.boundingBox();
    await menu(page, "Insert", "Table");
    await page.locator('.office-table-cell[data-row="3"][data-col="3"]').click();
    await saved(page, 30_000);
    if (product === "Slides") {
      await page.mouse.click(669, 370);
      await expect(toolbar.getByLabel("Fill color", { exact: true })).toBeVisible();
      await page.keyboard.press("ControlOrMeta+i");
      await expect(toolbar.getByLabel("Italic", { exact: true })).toHaveAttribute("aria-pressed", "true");
    } else {
      await expect(toolbar.getByLabel("Table options", { exact: true })).toBeVisible();
      expect(await font.boundingBox()).toEqual(position);
    }
    await toolbar.getByLabel("Fill color", { exact: true }).click();
    await page.getByRole("button", { name: "#e06666", exact: true }).click();
    await toolbar.getByLabel("Line color", { exact: true }).click();
    await page.getByRole("button", { name: "#0000ff", exact: true }).click();
    await toolbar.getByLabel("Line weight", { exact: true }).click();
    await page.getByText("3 px", { exact: true }).click();
    await toolbar.getByLabel("Line dash", { exact: true }).click();
    await page.getByText("Dashed", { exact: true }).click();
    if (product === "Slides") {
      const { tables } = JSON.parse(resource(await reopen(page), "SLIDE_TABLE_PLUGIN"));
      const [table] = Object.values(tables) as { rows: { cells: unknown[] }[] }[];
      for (const row of table.rows)
        for (const cell of row.cells) {
          expect(cell).toMatchObject({
            textData: { documentStyle: { textStyle: { it: 1 } } },
            style: { fill: { color: "#e06666" }, borders: { top: { color: "#0000ff", width: 3, dash: "dash" } } },
          });
        }
    } else {
      await toolbar.getByLabel("Table options", { exact: true }).click();
      await page.getByText("Insert row below", { exact: true }).click();
      const { data } = await reopen(page);
      const [table] = Object.values(data.tableSource) as { tableRows: { tableCells: unknown[] }[] }[];
      expect(table.tableRows).toHaveLength(4);
      const [first, next] = table.tableRows[0].tableCells;
      expect(first).toMatchObject({
        backgroundColor: { rgb: "#e06666" },
        borderTop: { color: { rgb: "#0000ff" }, width: { v: 3 }, dashStyle: 3 },
      });
      expect(next).not.toHaveProperty("backgroundColor");
    }
  });
}

test("Slides enables lists only while editing the shape text", async ({ page }) => {
  await insertRectangle(page, "Slides");
  await page.mouse.click(626, 464);
  await menu(page, "Format");
  await expect(page.getByRole("menuitem", { name: "Bullets & numbering", exact: true })).toBeDisabled();
  await page.keyboard.press("Escape");
  await page.mouse.dblclick(626, 464);
  await expect(page.locator('[data-u-comp="shape-text-editor-content"]')).toBeVisible();
  await page.keyboard.type("Team");
  await menu(page, "Format", "Bullets & numbering", "Bulleted list");
  await page.mouse.click(1030, 800);
  const { shapeData } = firstShape(await reopen(page), "Slides");
  expect(shapeData.shapeText.dataModel.doc.body.paragraphs[0].bullet).toBeTruthy();
});

test("Slides limits a table cell shortcut to the selected characters and vertical alignment to the cell", async ({
  page,
}) => {
  await blank(page, "Slides");
  await menu(page, "Insert", "Table");
  await page.locator('.office-table-cell[data-row="3"][data-col="3"]').click();
  await saved(page, 30_000);
  await page.mouse.click(669, 370);
  const toolbar = page.getByRole("toolbar", { name: "Editing toolbar" });
  await expect(toolbar.getByLabel("Fill color", { exact: true })).toBeVisible();
  await page.mouse.click(669, 370);
  await expect(page.locator('[data-u-comp="editor"][contenteditable="true"]:focus')).toBeAttached();
  await page.keyboard.type("Team");
  await page.keyboard.press("Shift+ArrowLeft");
  await page.keyboard.press("Shift+ArrowLeft");
  await page.keyboard.press("ControlOrMeta+i");
  await menu(page, "Format", "Align & indent", "Bottom");
  await page.mouse.click(1055, 686);
  const { tables } = JSON.parse(resource(await reopen(page), "SLIDE_TABLE_PLUGIN"));
  const [table] = Object.values(tables) as {
    rows: { cells: { textData?: { body?: { dataStream: string; textRuns?: unknown[] } } }[] }[];
  }[];
  const cells = table.rows.flatMap((row) => row.cells);
  const edited = cells.find((cell) => cell.textData?.body?.dataStream.trim() === "Team");
  expect(edited?.textData?.body?.textRuns).toContainEqual(
    expect.objectContaining({ st: 2, ed: 4, ts: expect.objectContaining({ it: 1 }) }),
  );
  expect(edited).toMatchObject({ style: { verticalAlign: "bottom" } });
  expect(cells.filter((cell) => cell !== edited)).not.toContainEqual(
    expect.objectContaining({
      style: expect.objectContaining({ verticalAlign: "bottom" }),
    }),
  );
  expect(cells.filter((cell) => JSON.stringify(cell).includes('"it":1'))).toHaveLength(1);
});

test("Slides selects a new group and lets the next shortcut ungroup it", async ({ page }) => {
  await blank(page, "Slides");
  const shape = page.getByRole("button", { name: "Shape", exact: true });
  await shape.click();
  await shape.click();
  await menu(page, "Edit", "Select all");
  await expect(page.getByRole("menu")).toHaveCount(0);
  await page.keyboard.press("ControlOrMeta+Alt+g");
  await menu(page, "Arrange");
  const ungroup = page.getByRole("menuitem", { name: "Ungroup", exact: true });
  await expect(ungroup).toBeEnabled();
  await page.keyboard.press("Escape");
  await expect(ungroup).toBeHidden();
  await page.keyboard.press("ControlOrMeta+Alt+Shift+g");
  await menu(page, "Arrange");
  await expect(ungroup).toBeDisabled();
  await expect(page.getByRole("menuitem", { name: "Group", exact: true })).toBeEnabled();
  await page.keyboard.press("Escape");
  await menu(page, "Format", "Shape", "Group");
  await menu(page, "Arrange");
  await expect(ungroup).toBeEnabled();
  await page.keyboard.press("Escape");
  await menu(page, "Format", "Shape", "Ungroup");
  await menu(page, "Arrange");
  await expect(page.getByRole("menuitem", { name: "Group", exact: true })).toBeEnabled();
});

test("Slides reopens the chart editor without applying text shortcuts to the slide", async ({ page }) => {
  await blank(page, "Slides");
  await menu(page, "Insert", "Chart");
  await page.getByRole("button", { name: "Insert", exact: true }).last().click();
  const editor = page.getByText("Chart editor", { exact: true });
  await expect(editor).toBeVisible();
  await page.mouse.click(1416, 138);
  await expect(editor).toBeHidden();
  await page.mouse.click(832, 463);
  const toolbar = page.getByRole("toolbar", { name: "Editing toolbar" });
  await expect(toolbar.getByLabel("Bold", { exact: true })).toBeHidden();
  await page.keyboard.press("ControlOrMeta+b");
  await toolbar.getByRole("button", { name: "Edit chart", exact: true }).click();
  await expect(editor).toBeVisible();
  await expect(page.getByText("Modify data", { exact: true })).toBeVisible();
});

test("Sheets protects the previous range from paste special and annotations while a drawing is selected", async ({
  page,
}) => {
  await page.addInitScript(() => {
    const html = "<table><tr><td style='font-weight: bold'>100</td></tr></table>";
    const item = {
      types: ["text/html"],
      getType: () => fetch("data:text/html," + encodeURIComponent(html)).then((response) => response.blob()),
    };
    Object.defineProperty(navigator, "clipboard", { value: { readText: async () => "100", read: async () => [item] } });
  });
  await insertRectangle(page, "Sheets");
  // I1 is the last range. Only I2, selected after leaving the drawing, should receive the paste.
  await page.mouse.click(794, 174);
  await page.mouse.click(155, 272);
  const toolbar = page.getByRole("toolbar", { name: "Editing toolbar" });
  const comment = toolbar.getByRole("button", { name: "Insert comment", exact: true });
  await expect(toolbar.getByLabel("Line color", { exact: true })).toBeVisible();
  await expect(comment).toBeDisabled();
  await page.keyboard.press("ControlOrMeta+Alt+m");
  await page.keyboard.press("Shift+F2");
  await page.keyboard.press("ControlOrMeta+Shift+v");
  await page.keyboard.press("ControlOrMeta+Alt+v");
  await menu(page, "Insert");
  for (const name of ["Comment", "Note", "Link"]) {
    await expect(page.getByRole("menuitem", { name, exact: true })).toBeDisabled();
  }
  await expect(
    page.locator('[id*="COMMENT_EDITOR"][contenteditable="true"], [data-u-comp="note-textarea"]'),
  ).toHaveCount(0);
  await page.keyboard.press("Escape");
  await menu(page, "Edit");
  await expect(page.getByRole("menuitem", { name: "Paste special", exact: true })).toBeDisabled();
  await expect(page.getByRole("menuitem", { name: "Delete", exact: true })).toBeDisabled();
  await page.keyboard.press("Escape");
  await page.mouse.click(794, 174);
  await expect(toolbar.getByLabel("Line color", { exact: true })).toBeHidden();
  await expect(comment).toBeEnabled();
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("ControlOrMeta+Shift+v");
  await page.keyboard.press("ControlOrMeta+Alt+v");
  const { data } = await reopen(page);
  const cells = data.sheets[data.sheetOrder[0]].cellData;
  expect(cells[0]?.[8]?.v).toBeUndefined();
  expect(cells[0]?.[8]?.s).toBeUndefined();
  expect(cells[1][8].v).toBe(100);
  const style = cells[1][8].s;
  expect(typeof style === "string" ? data.styles[style] : style).toMatchObject({ bl: 1 });
});

test("Sheets keeps cell formatting when clearing a selection of characters", async ({ page }) => {
  await blank(page, "Sheets");
  const grid = page.locator('.univer-host canvas[id^="univer-sheet-main-canvas_"]');
  const address = page.locator('.univer-host [data-u-comp="defined-name"] input');
  await grid.click({ position: { x: 76, y: 35 } });
  await expect(address).toHaveValue("A1");
  const toolbar = page.getByRole("toolbar", { name: "Editing toolbar" });
  await toolbar.getByLabel("Fill color", { exact: true }).click();
  await page.getByRole("button", { name: "#e06666", exact: true }).click();
  await grid.dblclick({ position: { x: 76, y: 35 } });
  await expect(page.locator('[data-u-comp="editor"][contenteditable="true"]:focus')).toBeAttached();
  await page.keyboard.type("Team");
  await page.keyboard.press("Shift+ArrowLeft");
  await page.keyboard.press("Shift+ArrowLeft");
  await page.keyboard.press("ControlOrMeta+i");
  await expect(toolbar.getByLabel("Horizontal align", { exact: true })).toBeDisabled();
  await page.keyboard.press("ControlOrMeta+Shift+e");
  await page.keyboard.press("ControlOrMeta+Backslash");
  await page.keyboard.press("Enter");
  const { data } = await reopen(page);
  const cell = data.sheets[data.sheetOrder[0]].cellData[0][0];
  const style = typeof cell.s === "string" ? data.styles[cell.s] : cell.s;
  expect(style).toMatchObject({ bg: { rgb: "#e06666" } });
  expect(style.ht).not.toBe(2);
  expect(cell.p.body.dataStream.trim()).toBe("Team");
  expect(cell.p.body.textRuns).toContainEqual(
    expect.objectContaining({ st: 2, ed: 4, ts: expect.objectContaining({ it: 1 }) }),
  );
});

test("Sheets applies formatting shortcuts to the range after returning from a drawing", async ({ page }) => {
  await insertRectangle(page, "Sheets");
  await page.mouse.click(155, 272);
  const toolbar = page.getByRole("toolbar", { name: "Editing toolbar" });
  await expect(toolbar.getByLabel("Line color", { exact: true })).toBeVisible();
  // I1 is outside the inserted drawing.
  await page.mouse.click(794, 174);
  await expect(toolbar.getByLabel("Line color", { exact: true })).toBeHidden();
  await page.keyboard.press("Shift+ArrowRight");
  for (const key of ["b", "i", "u", "Shift+x", "Shift+e"]) await page.keyboard.press(`ControlOrMeta+${key}`);
  const snapshot = await reopen(page);
  const { data } = snapshot;
  const cells = data.sheets[data.sheetOrder[0]].cellData;
  for (const column of [8, 9]) {
    const style = cells[0][column].s;
    expect(typeof style === "string" ? data.styles[style] : style).toMatchObject({
      bl: 1,
      it: 1,
      ul: { s: 1 },
      st: { s: 1 },
      ht: 2,
    });
  }
});

test("Sheets uses the selection as function input and protects the result cell", async ({ page }) => {
  await blank(page, "Sheets");
  const grid = page.locator('.univer-host canvas[id^="univer-sheet-main-canvas_"]');
  const address = page.locator('.univer-host [data-u-comp="defined-name"] input');
  await grid.click({ position: { x: 76, y: 35 } });
  await expect(address).toHaveValue("A1");
  await page.keyboard.type("100");
  await page.keyboard.press("Enter");
  await expect(address).toHaveValue("A2");
  await page.keyboard.type("200");
  await page.keyboard.press("Enter");
  await expect(address).toHaveValue("A3");
  const selectColumn = async () => {
    await grid.click({ position: { x: 76, y: 35 } });
    await expect(address).toHaveValue("A1");
    await page.keyboard.press("Shift+ArrowDown");
  };
  await selectColumn();
  await menu(page, "Insert", "Function", "SUM");
  await saved(page, 30_000);
  await selectColumn();
  const functions = page.getByRole("toolbar", { name: "Editing toolbar" }).getByLabel("Functions", { exact: true });
  await functions.click();
  await expect(page.getByRole("menuitem", { name: "AVERAGE", exact: true })).toBeDisabled();
  await page.keyboard.press("Escape");
  const { data } = await reopen(page);
  const { cellData } = data.sheets[data.sheetOrder[0]];
  expect(cellData[0][0].v).toBe(100);
  expect(cellData[1][0].v).toBe(200);
  expect(cellData[2][0]).toMatchObject({ f: "=SUM(A1:A2)", v: 300 });
});

test("Sheets enables merge for a range and unmerges the same selection", async ({ page }) => {
  await blank(page, "Sheets");
  const toolbar = page.getByRole("toolbar", { name: "Editing toolbar" });
  const merge = toolbar.getByRole("button", { name: "Merge cells", exact: true });
  const grid = page.locator('.univer-host canvas[id^="univer-sheet-main-canvas_"]');
  await grid.click({ position: { x: 76, y: 58 } });
  await expect(page.locator('.univer-host [data-u-comp="defined-name"] input')).toHaveValue("A2");
  await expect(merge).toBeDisabled();
  await page.keyboard.press("Shift+ArrowRight");
  await expect(merge).toBeEnabled();
  await merge.click();
  await expect(merge).toHaveAttribute("aria-pressed", "true");
  await merge.click();
  await expect(merge).toHaveAttribute("aria-pressed", "false");
  const { data } = await downloadSnapshot(page);
  expect(data.sheets[data.sheetOrder[0]].mergeData ?? []).toEqual([]);
});

test("Sheets disables range tools and shortcuts while a chart is selected", async ({ page }) => {
  await blank(page, "Sheets");
  const toolbar = page.getByRole("toolbar", { name: "Editing toolbar" });
  const bold = toolbar.getByRole("button", { name: "Bold", exact: true });
  const size = toolbar.getByLabel("Font size", { exact: true });
  const position = await bold.boundingBox();
  await menu(page, "Insert", "Chart");
  const dialog = page.getByRole("dialog", { name: "Insert chart" });
  await dialog.getByRole("button", { name: "Insert", exact: true }).click();
  await expect(page.getByText("Chart editor", { exact: true })).toBeVisible();
  await page.mouse.click(1416, 138);
  await page.mouse.click(673, 364);
  await expect(bold).toBeDisabled();
  await expect(size).toBeDisabled();
  expect(await bold.boundingBox()).toEqual(position);
  for (const key of ["b", "i", "u", "Shift+x", "Shift+e"]) await page.keyboard.press(`ControlOrMeta+${key}`);
  await menu(page, "Format");
  await expect(page.getByRole("menuitem", { name: "Text", exact: true })).toBeDisabled();
  await page.keyboard.press("Escape");
  await page.mouse.click(90, 173);
  await expect(bold).toBeEnabled();
  await expect(size).toBeEnabled();
  const { data } = await downloadSnapshot(page);
  expect(data.sheets[data.sheetOrder[0]].cellData[0]?.[0]?.s).toBeUndefined();
  await page.mouse.click(90, 173);
  await page.keyboard.press("ControlOrMeta+b");
  await expect(bold).toHaveAttribute("aria-pressed", "true");
});

for (const [product, x, y] of [
  ["Docs", 425, 271],
  ["Sheets", 155, 272],
  ["Slides", 515, 320],
] as const) {
  test(`${product} does not apply text shortcuts through an image`, async ({ page }) => {
    await blank(page, product);
    const buffer = await page.screenshot({ clip: { x: 68, y: 160, width: 260, height: 180 } });
    const choosing = page.waitForEvent("filechooser");
    await menu(page, "Insert", "Image", product === "Sheets" ? "Insert image over cells" : "Upload from computer");
    await (await choosing).setFiles({ name: "image.png", mimeType: "image/png", buffer });
    await saved(page, 30_000);
    const toolbar = page.getByRole("toolbar", { name: "Editing toolbar" });
    const italic = toolbar.getByRole("button", { name: "Italic", exact: true });
    // Wait for the uploaded drawing to reach the canvas before testing its keyboard target.
    await expect(async () => {
      await page.mouse.click(x, y);
      if (product === "Slides") expect(await toolbar.getByLabel("Crop", { exact: true }).isVisible()).toBe(true);
      else expect(await italic.isDisabled()).toBe(true);
    }).toPass({ timeout: 15_000 });
    if (product === "Slides") {
      await expect(toolbar.getByRole("button", { name: "Crop", exact: true })).toBeVisible();
      await expect(toolbar.getByRole("button", { name: "Background", exact: true })).toBeHidden();
    } else {
      await expect(italic).toBeDisabled();
      await expect(toolbar.getByLabel("Font size", { exact: true })).toBeDisabled();
    }
    await page.keyboard.press("ControlOrMeta+i");
    await expect(async () => {
      await page.mouse.click(1030, 800);
      if (product === "Slides") expect(await toolbar.getByLabel("Background", { exact: true }).isVisible()).toBe(true);
      else expect(await italic.isEnabled()).toBe(true);
    }).toPass({ timeout: 10_000 });
    if (product !== "Slides") await expect(italic).toHaveAttribute("aria-pressed", "false");
  });
}

async function insertRectangle(page: Page, product: string) {
  await blank(page, product);
  await menu(page, "Insert", product === "Slides" ? "Shape" : "Drawing");
  await page.locator(".office-shape-gallery").getByRole("button", { name: "Rectangle", exact: true }).click();
  await saved(page, 30_000);
  // Clear any selection made by insertion before testing a single or double click.
  await page.mouse.click(1030, 800);
}

function firstShape(snapshot: Awaited<ReturnType<typeof downloadSnapshot>>, product: string) {
  const { data } = snapshot;
  if (product === "Slides") return Object.values(data.slides[data.slideOrder[0]].elements)[0];
  if (product === "Sheets") return JSON.parse(resource(snapshot, "SHEET_SHAPE_PLUGIN"))[data.sheetOrder[0]][0];
  return JSON.parse(resource(snapshot, "DOC_SHAPE_PLUGIN"))[0];
}

test("Docs keeps the selected text when a larger font resizes a shape", async ({ page }) => {
  await insertRectangle(page, "Docs");
  await page.mouse.click(425, 271);
  const toolbar = page.getByRole("toolbar", { name: "Editing toolbar" });
  await expect(toolbar.getByLabel("Line color", { exact: true })).toBeVisible();
  const font = toolbar.getByRole("combobox", { name: "Font family", exact: true });
  await font.click();
  await page.getByRole("option", { name: "Courier New", exact: true }).click();
  await expect(font).toHaveText("Courier New");
  const size = toolbar.getByLabel("Font size", { exact: true });
  await size.click();
  await size.fill("18");
  await size.press("Enter");
  await expect(size).toHaveValue("18");
  await page.mouse.dblclick(425, 271);
  const editor = page.locator('[data-u-comp="shape-text-editor-content"]');
  await expect(editor).toBeVisible();
  await page.keyboard.type("Team 2026");
  for (let i = 0; i < 4; i++) await page.keyboard.press("Shift+ArrowLeft");
  await menu(page, "Format", "Text", "Size", "48");
  await expect(size).toHaveValue("48");
  await menu(page, "Format", "Text", "Size", "14");
  await expect(size).toHaveValue("14");
  await page.keyboard.press("ControlOrMeta+i");
  await page.mouse.click(1030, 800);
  await expect(editor).toBeHidden();
  const snapshot = await reopen(page);
  expect(snapshot.data.body.dataStream).not.toContain("18");
  const { shapeData } = firstShape(snapshot, "Docs");
  const { textRuns } = shapeData.shapeText.dataModel.doc.body;
  expect(textRuns[0]).toMatchObject({ st: 0, ed: 5, ts: { fs: 18 } });
  expect(textRuns[1]).toMatchObject({ st: 5, ed: 9, ts: { fs: 14, it: 1 } });
});

// A point inside the default rectangle on each editor's canvas.
for (const [product, x, y] of [
  ["Docs", 425, 271],
  ["Sheets", 155, 272],
  ["Slides", 626, 464],
] as const) {
  test(`${product} formats a shape from the editing toolbar after one click`, async ({ page }, info) => {
    await insertRectangle(page, product);
    const toolbar = page.getByRole("toolbar", { name: "Editing toolbar" });
    const floating = page.locator('[data-u-comp="shape-floating-toolbar"]');
    const editor = page.locator('[data-u-comp="shape-text-editor-content"]');
    const fill = toolbar.getByRole("button", { name: "Fill color", exact: true });
    const line = toolbar.getByRole("button", { name: "Line color", exact: true });
    const font = toolbar.getByRole("combobox", { name: "Font family", exact: true });
    const italic = toolbar.getByRole("button", { name: "Italic", exact: true });
    const comment = toolbar.getByRole("button", { name: "Insert comment", exact: true });
    const size = toolbar.getByLabel("Font size", { exact: true });
    await expect(line).toBeHidden();
    const originalSize = product === "Slides" ? undefined : await size.inputValue();
    const pageToolName =
      product === "Slides" ? "Background" : product === "Sheets" ? "Format as currency" : "Paragraph style";
    const pageTool = toolbar.getByLabel(pageToolName, { exact: true });
    await expect(pageTool).toBeVisible();
    if (product === "Slides") await expect(italic).toBeHidden();
    await info.attach("page-toolbar", { body: await toolbar.screenshot(), contentType: "image/png" });
    const positions = () => Promise.all([fill, line, font, size, italic, comment].map((tool) => tool.boundingBox()));
    await page.mouse.click(x, y);
    await expect(line).toBeVisible();
    await expect(pageTool).toBeHidden();
    await info.attach("shape-toolbar", { body: await toolbar.screenshot(), contentType: "image/png" });
    const shapePositions = await positions();
    const left = shapePositions.map((box) => box?.x ?? -1);
    expect(Math.min(...left)).toBeGreaterThan(0);
    expect(left).toEqual([...left].sort((a, b) => a - b));
    if (product === "Docs") {
      await expect(page.locator(".univer-host canvas:visible").last()).toHaveCSS("font-synthesis", /style/);
    }
    await expect(floating).toBeHidden();
    await expect(editor).toBeHidden();

    await size.fill("24");
    await size.press("Enter");
    for (const [label, color] of [
      ["Fill color", "#e06666"],
      ["Line color", "#ff9900"],
      ["Text color", "#073763"],
    ]) {
      await toolbar.getByRole("button", { name: label, exact: true }).click();
      await page.getByRole("button", { name: color, exact: true }).click();
    }
    await expect(editor).toBeHidden();
    await expect(floating).toBeHidden();
    await page.mouse.click(1030, 800);
    await expect(line).toBeHidden();
    await expect(pageTool).toBeVisible();
    if (originalSize !== undefined) await expect(size).toHaveValue(originalSize);
    else await expect(italic).toBeHidden();
    await page.mouse.click(x, y);
    await expect(size).toHaveValue("24");

    // Double-click only to enter text. Apply the next change after leaving text editing.
    await page.mouse.dblclick(x, y);
    await expect(editor).toBeVisible();
    await expect(line).toBeVisible();
    await page.keyboard.insertText("季度计划");
    expect(await positions()).toEqual(shapePositions);
    await info.attach("shape-text-toolbar", { body: await toolbar.screenshot(), contentType: "image/png" });
    await page.mouse.click(1030, 800);
    await expect(editor).toBeHidden();
    await expect(line).toBeHidden();
    await saved(page, 30_000);
    await page.mouse.click(x, y);
    await expect(line).toBeVisible();
    await menu(page, "Format", "Font family", "Georgia");
    if (product === "Sheets") await menu(page, "Format", "Font size", "32");
    else await menu(page, "Format", "Text", product === "Slides" ? "Font size" : "Size", "32");
    await expect(size).toHaveValue("32");
    await menu(page, "Format", "Text", "Bold");
    await expect(toolbar.getByRole("button", { name: "Bold", exact: true })).toHaveAttribute("aria-pressed", "true");
    await italic.click();
    await expect(italic).toHaveAttribute("aria-pressed", "true");
    await menu(page, "Format", "Line color");
    await page.locator('[data-u-comp="color-picker-presets"] button').first().click();
    await toolbar.getByRole("button", { name: "Text color", exact: true }).click();
    await page.getByRole("button", { name: "#0000ff", exact: true }).click();
    await expect(editor).toBeHidden();

    await menu(page, "Format", "Shape", "Floating toolbar");
    await expect(floating).toBeVisible();
    await menu(page, "Format", "Shape", "Floating toolbar");
    await expect(floating).toBeHidden();

    const { shapeData } = firstShape(await reopen(page), product);
    expect(shapeData.fill.color).toBe("#e06666");
    expect(shapeData.stroke.color.toLowerCase()).toBe("#ffffff");
    const { body } = shapeData.shapeText.dataModel.doc;
    expect(body.dataStream.trim()).toBe("季度计划");
    expect(body.textRuns[0].ts).toMatchObject({ ff: "Georgia", fs: 32, bl: 1, it: 1, cl: { rgb: "#0000ff" } });
  });

  test(`${product} applies formatting shortcuts to the selected shape and supports undo`, async ({ page }) => {
    await insertRectangle(page, product);
    const toolbar = page.getByRole("toolbar", { name: "Editing toolbar" });
    await page.mouse.dblclick(x, y);
    await expect(page.locator('[data-u-comp="shape-text-editor-content"]')).toBeVisible();
    await page.keyboard.type("Team");
    await page.mouse.click(1030, 800);
    await page.mouse.click(x, y);
    await expect(toolbar.getByLabel("Line color", { exact: true })).toBeVisible();
    for (const [key, name] of [
      ["b", "Bold"],
      ["i", "Italic"],
      ["u", "Underline"],
      ["Shift+x", "Strikethrough"],
    ]) {
      await page.keyboard.press(`ControlOrMeta+${key}`);
      await expect(toolbar.getByRole("button", { name, exact: true })).toHaveAttribute("aria-pressed", "true");
    }
    await page.keyboard.press("ControlOrMeta+z");
    await expect(toolbar.getByRole("button", { name: "Strikethrough", exact: true })).toHaveAttribute(
      "aria-pressed",
      "false",
    );
    await page.keyboard.press("ControlOrMeta+Shift+l");
    await page.keyboard.press("ControlOrMeta+Shift+e");
    await page.keyboard.press("ControlOrMeta+Shift+r");
    await toolbar.getByRole("button", { name: "Line weight", exact: true }).click();
    await page.getByText("3 px", { exact: true }).click();
    await toolbar.getByRole("button", { name: "Line dash", exact: true }).click();
    await page.getByText("Dashed", { exact: true }).click();
    const snapshot = await reopen(page);
    const { shapeData } = firstShape(snapshot, product);
    expect(shapeData.stroke).toMatchObject({ width: 3, dashType: 4 });
    expect(shapeData.shapeText.dataModel.ha).toBe(3);
    const { body } = shapeData.shapeText.dataModel.doc;
    expect(body.textRuns[0].ts).toMatchObject({ bl: 1, it: 1, ul: { s: 1 } });
    expect(body.textRuns[0].ts.st?.s).toBeFalsy();
    if (product === "Sheets")
      expect(snapshot.data.sheets[snapshot.data.sheetOrder[0]].cellData[0]?.[0]?.s).toBeUndefined();
    if (product === "Docs") expect(snapshot.data.body.textRuns).toHaveLength(0);
  });

  test(`${product} formats only the selected characters while editing a shape`, async ({ page }) => {
    await insertRectangle(page, product);
    const toolbar = page.getByRole("toolbar", { name: "Editing toolbar" });
    const size = toolbar.getByLabel("Font size", { exact: true });
    await page.mouse.click(x, y);
    await size.fill("22");
    await size.press("Enter");
    await page.mouse.click(1030, 800);
    await page.mouse.dblclick(x, y);
    const editor = page.locator('[data-u-comp="shape-text-editor-content"]');
    await expect(editor).toBeVisible();
    // The canvas can be visible before the text editor owns keyboard input.
    await expect(page.locator('[contenteditable="true"]:focus')).toHaveCount(1);
    await page.keyboard.insertText("Team");
    await page.keyboard.press("Shift+ArrowLeft");
    await page.keyboard.press("Shift+ArrowLeft");

    await page.keyboard.press("ControlOrMeta+u");
    await toolbar.getByRole("button", { name: "Fill color", exact: true }).click();
    await page.getByRole("button", { name: "#e06666", exact: true }).click();
    await expect(editor).toBeVisible();
    await toolbar.getByRole("button", { name: "Bold", exact: true }).click();
    await expect(editor).toBeVisible();
    await size.click();
    await size.fill("21");
    await size.press("Enter");
    await expect(size).toHaveValue("21");
    await toolbar.getByRole("button", { name: "Decrease font size" }).click();
    await expect(size).toHaveValue("20");
    await toolbar.getByRole("button", { name: "Increase font size" }).click();
    await expect(size).toHaveValue("21");
    await toolbar.getByRole("button", { name: "Text color", exact: true }).click();
    await page.getByRole("button", { name: "#ff0000", exact: true }).click();
    await menu(page, "Format", "Text", "Italic");
    await expect(editor).toBeVisible();
    await page.mouse.click(1030, 800);
    await expect(editor).toBeHidden();
    const snapshot = await reopen(page);
    const { shapeData } = firstShape(snapshot, product);
    expect(shapeData.fill.color).toBe("#e06666");
    const { body } = shapeData.shapeText.dataModel.doc;
    expect(body.dataStream.trim()).toBe("Team");
    expect(body.textRuns[0]).toMatchObject({ st: 0, ed: 2, ts: { fs: 22 } });
    expect(body.textRuns[0].ts.bl).toBeFalsy();
    expect(body.textRuns[1]).toMatchObject({
      st: 2,
      ed: 4,
      ts: { bl: 1, it: 1, ul: { s: 1 }, fs: 21, cl: { rgb: "#ff0000" } },
    });
    if (product === "Sheets")
      expect(snapshot.data.sheets[snapshot.data.sheetOrder[0]].cellData[0]?.[0]?.s).toBeUndefined();
    if (product === "Docs") expect(snapshot.data.body.textRuns).toHaveLength(0);
  });
}

for (const product of ["Docs", "Sheets", "Slides"]) {
  test(`${product} saves a quick style when changing the selected shape`, async ({ page }) => {
    const line = page
      .getByRole("toolbar", { name: "Editing toolbar" })
      .getByRole("button", { name: "Line color", exact: true });
    await blank(page, product);
    if (product === "Slides") {
      await page.getByRole("button", { name: "Shape", exact: true }).click();
      await menu(page, "Edit", "Select all");
    } else {
      await menu(page, "Insert", "Drawing");
      await page.locator(".office-shape-gallery button").nth(32).click();
      if (product === "Docs") {
        await saved(page, 30_000);
        await page.mouse.click(1030, 800);
        await expect(line).toBeHidden();
        await page.mouse.click(460, 270);
      }
    }
    await expect(line).toBeVisible();
    await menu(page, "Format", "Shape", "Quick styles");
    await page.locator(".office-native-panel button").last().click();
    await page.getByRole("menuitem", { name: "Change shape", exact: true }).click();
    await page.locator(".office-native-panel button").nth(25).click();
    await page.mouse.click(1092, 710);
    const shape = firstShape(await reopen(page), product);
    expect(shape).toMatchObject({ shapeData: { shapeType: "halfFrame", fill: { color: "#548235" } } });
  });
}

for (const path of ["Format", "menu search"]) {
  test(`PDF preserves the inline text selection while opening ${path}`, async ({ page }) => {
    await blank(page, "PDF");
    await page.getByRole("button", { name: "Text box", exact: true }).click();
    // The PDF canvas can focus the inline editor before the new box has finished loading.
    await expect(page.locator("[data-pdf-docs-text-editor]")).toBeVisible();
    await saved(page, 30_000);
    await expect(page.locator('[data-u-comp="editor"][contenteditable="true"]:focus')).toBeAttached();
    // The SDK's editor has the focus some milliseconds before it hears keys, and nothing on the page says when it does.
    await page.waitForTimeout(300);
    await page.keyboard.type("Sample text");
    await page.keyboard.press("ControlOrMeta+a");
    if (path === "Format") {
      await page.keyboard.press("ControlOrMeta+Comma");
      await page.keyboard.press("ControlOrMeta+Period");
      await menu(page, "Format", "Text");
      for (const name of ["Subscript", "Superscript"]) {
        await expect(page.getByRole("menuitem", { name, exact: true })).toBeDisabled();
      }
      await page.getByRole("menu").getByText("Bold", { exact: true }).click();
    } else {
      const search = page.getByRole("combobox", { name: "Search the menus" });
      await search.click();
      await search.fill("Bold");
      await search.press("Enter");
      await page.getByRole("menu").getByText("Bold", { exact: true }).click();
    }
    await page.mouse.click(723, 709);
    await expect(page.locator("[data-pdf-docs-text-editor]")).toHaveCount(0);
    await saved(page, 30_000);
    const { data } = await reopen(page);
    const [entry] = Object.values(data.editState.overlayObjects);
    expect(entry).toMatchObject({
      object: { type: "textBox", runs: [expect.objectContaining({ text: "Sample text", bold: true })] },
    });
  });
}

test("PDF replaces an image in place and saves the new asset", async ({ page }) => {
  await blank(page, "PDF");
  const upload = async (replace: boolean) => {
    const buffer = await page.screenshot({ clip: { x: 10, y: replace ? 80 : 10, width: 130, height: 93 } });
    const choosing = page.waitForEvent("filechooser");
    if (replace) await menu(page, "Format", "Image", "Replace image");
    else await page.getByRole("button", { name: "Image", exact: true }).click();
    const uploaded = page.waitForResponse(
      (response) => response.url().includes("/universer-api/stream/file/upload") && response.ok(),
    );
    await (
      await choosing
    ).setFiles({ name: replace ? "replacement.png" : "original.png", mimeType: "image/png", buffer });
    await uploaded;
    await saved(page, 30_000);
  };
  await upload(false);
  const original = await downloadSnapshot(page);
  const [key] = Object.keys(original.data.editState.overlayObjects);
  const image = original.data.editState.overlayObjects[key].object;
  await upload(true);
  const { data } = await reopen(page);
  const replacement = data.editState.overlayObjects[key].object;
  expect(replacement.assetId).toBeTruthy();
  expect(replacement.assetId).not.toBe(image.assetId);
  expect(replacement.bbox).toEqual(image.bbox);
});
