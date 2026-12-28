import assert from "node:assert/strict";
import { test } from "node:test";
import { readConfig } from "@open-workspace/server-core/config";
import { PageElementTypeEnum, resolveSlideElementTextDocument } from "@univerjs-pro/slides";
import type { ISlideData } from "@univerjs-pro/slides";
import { UniverInstanceType } from "@univerjs/core";
import { withUniver } from "./headless.ts";
import { initialContent } from "./initial-content.ts";
import { compileSlide } from "./slide-svg.ts";
import { addSlides, changeSlide, openPresentation, readPresentation, reviewSlideTitle } from "./slides.ts";

const license = readConfig({ WORKSPACE_DATA: "/tmp/workspace-unused" }).browserLicense;

test("a generated cover keeps its editable title, body contrast and notes through a second edit", async () => {
  const file = { id: "report", name: "Report", kind: "slide" as const };
  const { snapshot } = await initialContent(license, file, {
    brief: true,
    slides: [{ title: "Store launch", body: "Six stores", notes: "Awaiting approval" }],
  });
  await withUniver(license, { id: file.id, type: UniverInstanceType.UNIVER_SLIDE }, async (api) => {
    const deck = openPresentation(api, file.id, file.name, snapshot);
    const [page] = readPresentation(deck).slides;
    assert.ok(page.elements.some((item) => item.type === PageElementTypeEnum.Shape));
    assert.equal(reviewSlideTitle(deck, page.id), "Store launch");
    reviewSlideTitle(deck, page.id, "December launch");
    changeSlide(deck, "set_body", { slide: 1, text: "Eight stores" });
    const [edited] = readPresentation(deck).slides;
    assert.deepEqual(
      edited.elements.flatMap((item) => (item.text ? [item.text] : [])),
      ["December launch", "Eight stores"],
    );
    assert.equal(edited.notes, "Awaiting approval");
    for (const item of edited.elements.filter((item) => item.text)) {
      const doc = resolveSlideElementTextDocument(deck.save().slides[page.id].elements[item.id]);
      assert.ok(doc?.body?.textRuns?.[0]?.ts?.cl?.rgb);
    }
  });
});

test("creating a multi-slide presentation leaves slide 1 active, and adding slides keeps the active slide", async () => {
  const { snapshot } = await initialContent(
    license,
    { id: "deck-1", name: "Council briefing", kind: "slide" },
    {
      slides: [
        { title: "Agenda", body: "Bridge\nBudget" },
        { title: "The bridge", body: "Closed in March" },
      ],
    },
  );
  const data = snapshot as ISlideData;
  assert.equal(data.slideOrder.length, 2);
  assert.equal(data.activeSlideId, data.slideOrder[0], "a new multi-slide presentation opens on slide 1");

  const updated = await withUniver(license, { id: "deck-1", type: UniverInstanceType.UNIVER_SLIDE }, async (api) => {
    const presentation = openPresentation(api, "deck-1", "Council briefing", structuredClone(data));
    assert.equal(presentation.getActiveSlide()?.getId(), data.slideOrder[0]);
    await addSlides(api, presentation, [{ title: "Next steps", body: "Approve budget" }]);
    assert.equal(
      presentation.getActiveSlide()?.getId(),
      data.slideOrder[0],
      "adding slides keeps the previously active slide",
    );
    return presentation.save();
  });
  assert.equal(updated.slideOrder.length, 3);
  assert.equal(updated.activeSlideId, data.slideOrder[0]);
});

test("CLI SVG pages persist native text and geometry, preserve adjacent pages and replace in place", async () => {
  const unit = { id: "svg-review", type: UniverInstanceType.UNIVER_SLIDE };
  const svg = (text: string) => `<svg width="960" height="540">
    <rect width="960" height="540" fill="#114466"/>
    <path d="M55 60 L180 75 L120 30 Z" fill="#ffbb00"/>
    <text x="480" y="180" text-anchor="middle" font-size="36" fill="#FFFFFF">${text}</text></svg>`;
  const saved = await withUniver(license, unit, async (api) => {
    const deck = openPresentation(api, unit.id, "Board review", undefined);
    const first = await compileSlide(api, deck, { page: 1, svg: svg("目标"), notes: "Verify next week" });
    await compileSlide(api, deck, { page: 2, svg: svg("Risks") });
    await assert.rejects(
      compileSlide(api, deck, { page: 1, svg: svg("Q1    Q2") }),
      /Page 1 was not changed.*consecutive spaces/s,
    );
    assert.equal(readPresentation(deck).slides[0].elements[2].text, "目标");
    const revised = await compileSlide(api, deck, { page: 1, svg: svg("新目标") });
    assert.equal(revised.slides[0].id, first.slides[0].id);
    await assert.rejects(compileSlide(api, deck, { page: 4, svg: svg("Wrong") }), /append/);
    await assert.rejects(compileSlide(api, deck, { page: 1, svg: svg("Wrong").replace("960", "800") }), /size/);
    await assert.rejects(
      compileSlide(api, deck, { page: 2, svg: '<svg><image href="file:///data.jpg"/></svg>' }),
      /self-contained/,
    );
    return deck.save();
  });
  await withUniver(license, unit, (api) => {
    const deck = openPresentation(api, unit.id, "Board review", saved);
    const { slides } = readPresentation(deck);
    assert.equal(slides.length, 2);
    assert.equal(slides[0].elements.length, 3);
    assert.equal(slides[0].notes, "Verify next week");
    assert.equal(slides[0].elements[2].text, "新目标");
    assert.equal(slides[1].elements[2].text, "Risks");
    changeSlide(deck, "set_text", { slide: 1, element: slides[0].elements[2].id, text: "Confirmed" });
    assert.equal(readPresentation(deck).slides[0].elements[2].text, "Confirmed");
  });
});
