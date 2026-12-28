import assert from "node:assert/strict";
import { test } from "node:test";
import type { AgentNotice } from "@open-workspace/copilot-contracts";
import en from "./messages.ts";
import zh from "./messages.zh-CN.ts";
import { reviewMaterials } from "./review-materials.ts";

test("a single routine task needs no files, while a project review includes risks, blockers and literal titles", () => {
  const project: NonNullable<AgentNotice["projects"]>[number] = {
    id: "a/b",
    title: "=A1",
    items: [{ kind: "unplanned", date: "2026-11-02", title: "Acceptance", count: 1, taskId: "gate" }],
  };
  for (const catalog of [en, zh]) {
    const t = (id: string, values?: Record<string, string | number>) =>
      catalog[id as keyof typeof catalog].replace(/\{(\w+)\}/g, (_, key: string) => String(values?.[key]));
    const format = (s: string) => s;
    assert.deepEqual(
      reviewMaterials([], [], t, () => "", format),
      [],
    );
    assert.deepEqual(
      reviewMaterials([project], [], t, () => "", format),
      [],
    );
    const [sheet, deck] = reviewMaterials(
      [
        project,
        {
          id: "b",
          title: "Warehouse",
          items: [
            {
              kind: "milestone",
              date: "2026-11-03",
              title: "Handover",
              count: 1,
              openTask: { id: "stock", title: "Check stock" },
            },
          ],
        },
      ],
      [{ projectId: "b", taskId: "stock", title: "Check stock", version: 1, blocked: true }],
      t,
      () => "",
      format,
    );
    assert.ok(sheet.kind === "sheet" && deck.kind === "slide");
    assert.equal(sheet.rows.length, 3);
    assert.equal(sheet.rows[1][0], "'=A1");
    assert.equal(sheet.rows[1][5], "#/calendar/tasks/item/gate");
    assert.equal(sheet.rows[2][4], catalog["copilot.projectAlert.blocked"]);
    assert.match(sheet.rows[2][3], /Check stock/);
    assert.equal(deck.slides.length, 3);
    assert.equal(deck.slides[1].title, "=A1");
    assert.ok(!deck.slides[1].notes.includes("#/"));
    assert.match(deck.slides[1].notes, /Acceptance/);
    assert.match(deck.slides[2].notes, /Check stock/);
    assert.ok(deck.slides[2].notes.includes(catalog["copilot.projectAlert.blocked"]));
  }
});
