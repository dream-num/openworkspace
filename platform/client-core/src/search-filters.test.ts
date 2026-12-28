import assert from "node:assert/strict";
import { test } from "node:test";
import { FILE_RESOURCE_TYPE, planCreate } from "@open-workspace/core/files";
import { createTimeService, fixedClock } from "@open-workspace/intl/time";
import { changeFilters, defaults, searchCatalog, searchRequest } from "./search-filters.ts";

test("Workspace search counts local days including today and excludes tomorrow across daylight saving time", () => {
  const time = createTimeService({ clock: fixedClock("2026-03-09T02:30:00.000Z") });
  const zone = "America/Los_Angeles";
  for (const [date, start] of [
    ["today", "2026-03-08"],
    ["week", "2026-03-02"],
    ["month", "2026-02-07"],
  ] as const) {
    const request = searchRequest("  notes  ", { ...defaults, date }, zone, time);
    assert.equal(request.query, "notes");
    assert.equal(request.from, Date.parse(start + "T08:00:00Z"));
    assert.equal(request.to, Date.parse("2026-03-09T07:00:00Z"));
  }
  const through = searchRequest("notes", { ...defaults, date: "custom", to: "2026-03-08" }, zone, time);
  assert.equal(through.from, undefined);
  assert.equal(through.to, Date.parse("2026-03-09T07:00:00Z"));
});

test("Drive constraints use the live catalog, compose with owner and location, and reset when leaving Drive", () => {
  const folder = {
    ...planCreate([], { id: "folder", name: "Reports", kind: "folder", parentId: null }, 1),
    trashedAt: 2,
  };
  const sheet = planCreate([], { id: "sheet", name: "Forecast.xlsx", kind: "upload", parentId: null }, 1);
  const live = { ...sheet, owner: { id: "other", me: false }, starred: true };
  const files = [
    folder,
    live,
    { ...live, id: "hidden", parentId: folder.id },
    { ...live, id: "plain", starred: false },
    { ...live, id: "doc", name: "Proposal.docx" },
  ];
  const filters = changeFilters(defaults, {
    kind: "sheet",
    location: "shared-with-me",
    owner: "-me",
    starred: true,
    date: "today",
  });
  assert.equal(filters.type, FILE_RESOURCE_TYPE);
  assert.deepEqual([...searchCatalog(files, filters, "UTC").keys()], ["sheet"]);
  assert.equal(searchCatalog(files, { ...filters, owner: "me" }, "UTC").size, 0);
  assert.deepEqual(changeFilters(filters, { type: "calendar.event" }), {
    ...defaults,
    type: "calendar.event",
    date: "today",
  });
  assert.deepEqual(changeFilters(filters, defaults), defaults);
});
