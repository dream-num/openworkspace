import assert from "node:assert/strict";
import { test } from "node:test";
import { productLocalization } from "@open-workspace/server-core/localization";
import { textCost } from "@open-workspace/server-core/models";
import type { OwnProgramItem, OwnProgramMaterial } from "@open-workspace/server-core/own-programs";
import {
  conversationFiles,
  conversationMaterial,
  questionHistory,
  questionWithControl,
  retainsEvidence,
  reviewAnswer,
} from "./answer-review.ts";
import { ocrAttachments } from "./attachments.ts";
import { authoringGuide, officeGuideRequest } from "./authoring.ts";
import { materialOf } from "./programs.ts";
import { chatAnswerFormat, withoutSourceNames } from "./prompt.ts";
import { copilotMessages } from "./run-messages.ts";

test("a filename reply focuses accessible attachments without changing the message window", () => {
  const material = materialOf({
    place: "Room",
    pointed: [],
    around: [{ ...item("batch", 1), attachments: [file("plan.md"), file("cover.png")] }],
    more: { tool: "chat_message_list", input: {} },
  });
  assert.deepEqual(conversationFiles(material, "plan.md"), ["plan.md"]);
  assert.deepEqual(conversationFiles(material, "What accompanies plan.md?"), material.attachments);
  assert.deepEqual(conversationFiles(material, "unknown.md"), material.attachments);
});

test("image names stay with the ordered inputs when the client reuses the chat window", () => {
  const source = JSON.stringify({
    request: { attachments: [{ ...file("a"), name: "cover.png" }] },
    pointed: [{ ...item("quote", 1), attachments: [{ ...file("b"), name: "chart.png" }] }],
    around: [{ ...item("batch", 2), attachments: [file("unused")] }],
  });
  const answer = "Which day?\n```workspace-choices\nMonday\nTuesday\n```";
  const previous = { prompt: "Describe chart.png after I pick a day.", answer };
  const sent = JSON.parse(conversationMaterial(source, undefined, previous, ["b", "a", "other"])!);
  assert.deepEqual(sent.inlineImages, [
    { file: "b", name: "chart.png", inputImage: 1 },
    { file: "a", name: "cover.png", inputImage: 2 },
    { file: "other", inputImage: 3 },
  ]);
  assert.equal(sent.followUp.request, previous.prompt);
});

test("a deferred visual task and an explicit reread refresh pixels while unrelated replies reuse them", async () => {
  const t = await copilotMessages({ localization: productLocalization });
  const readAgain = t("copilot.review.readAgain");
  const source = JSON.stringify({ around: [{ ...item("batch", 1), attachments: [file("chart.png")] }] });
  const refresh = (answer: string, prompt: string, first: boolean, request = "Use the picture") => {
    const previous = { prompt: request, answer };
    const material = conversationMaterial(source, undefined, previous, ["chart.png"], { prompt, first, readAgain });
    return JSON.parse(material!).refreshImages;
  };
  assert.equal(refresh('{"needsInput":"Which day?"}', "Tuesday", true), true);
  assert.equal(refresh("Which day?", "Tuesday", true), true);
  const question = "Which day?\n```workspace-choices\nMonday\nTuesday\n```";
  assert.equal(refresh(question, "Tuesday", false, "Use chart.png"), true);
  assert.equal(refresh(question, "Tuesday", false), undefined);
  assert.equal(refresh("I cannot view the picture.", readAgain, false), true);
  assert.equal(refresh("Done", "Inspect chart.png", false), true);
  assert.equal(refresh("Done", "Recalculate the total", true), undefined);
});

test("a named input is evidence while an explicit output still selects its guide", () => {
  const files = [{ name: "summary.docx" }];
  const read = withoutSourceNames("Use summary.docx to answer in chat", files);
  assert.equal(authoringGuide(read, "chat"), "");
  assert.equal(officeGuideRequest(read), undefined);
  const create = withoutSourceNames("Create a spreadsheet based on summary.docx", files);
  assert.equal(officeGuideRequest(create)?.unit, "sheet");
});

test("chat evidence has room for both private reply controls within a small format budget", () => {
  assert.ok(textCost(chatAnswerFormat) < 550);
  assert.match(chatAnswerFormat, /workspace-choices/);
  assert.match(chatAnswerFormat, /"kind":"form"/);
});

const file = (id: string) => ({ id, name: id, kind: "doc", revision: 7 });
const item = (id: string, minute: number, text = "Text"): OwnProgramItem => ({
  id,
  by: "Lee",
  at: new Date(Date.UTC(2026, 11, 29, 12, minute)).toISOString(),
  text,
});

test("of too much a program is not given the oldest, and what the words point to stays longest (decision 0152)", () => {
  const material: OwnProgramMaterial = {
    place: "Launch team",
    pointed: [item("quoted", 5)],
    around: [item("old", 1, "x".repeat(400)), item("later", 6), item("last", 7)],
    more: { tool: "chat_message_list", input: { conversation: "room", before: 9 } },
  };
  const all = materialOf(material);
  assert.deepEqual(JSON.parse(all.text), material);
  assert.deepEqual(all.items, ["old", "quoted", "later", "last"]);

  const crowded = materialOf({ ...material, around: [item("overflow", 1, "量".repeat(5000)), ...material.around] });
  assert.deepEqual(crowded.items, all.items);
  assert.ok(textCost(crowded.text) <= 3000);

  const less = materialOf(material, 500);
  assert.deepEqual(less.items, ["quoted", "later", "last"]);
  assert.ok(less.text.length <= 500);
  // It stays whole JSON, whatever had to go.
  assert.deepEqual(JSON.parse(less.text), { ...material, around: material.around.slice(1) });
  assert.deepEqual(materialOf(material, 260).items, ["quoted"]);
  const none = materialOf(material, 1);
  assert.deepEqual(none.items, []);
  assert.deepEqual((JSON.parse(none.text) as OwnProgramMaterial).more, material.more);
});

test("only files on the request and the messages that fit go to a program, each once", () => {
  const material: OwnProgramMaterial = {
    place: "Team",
    request: { attachments: [file("direct")] },
    pointed: [{ ...item("root", 1), attachments: [file("quoted")] }],
    around: [
      { ...item("old", 2, "a".repeat(2000)), attachments: [file("dropped")] },
      { ...item("recent", 3), attachments: [file("direct"), file("latest")] },
    ],
    more: { tool: "chat_message_list", input: {} },
  };
  const kept = materialOf(material, 1000);
  assert.deepEqual(kept.items, ["root", "recent"]);
  assert.deepEqual(kept.attachments, ["direct", "quoted", "latest"]);
  assert.doesNotMatch(kept.text, /dropped/);
});

test("queued chat evidence accepts new arrivals but rejects revoked, edited or replaced sources", () => {
  const source = { ...item("message", 2), attachments: [file("brief")] };
  const snapshot = (...around: OwnProgramItem[]) => JSON.stringify({ place: "Team", pointed: [], around });
  const original = snapshot(source);
  assert.equal(retainsEvidence(original, snapshot(source, item("new", 3))), true);
  assert.equal(retainsEvidence(original, snapshot()), false);
  assert.equal(retainsEvidence(original, snapshot({ ...source, text: "Changed" })), false);
  assert.equal(retainsEvidence(original, snapshot({ ...source, attachments: [] })), false);
  assert.equal(
    retainsEvidence(original, snapshot({ ...source, attachments: [{ ...file("brief"), revision: 8 }] })),
    false,
  );
});

test("only complete choices and forms can fill a private reply, with no action from the model", () => {
  const question = "How will you get there?";
  const ask = (source: string) => questionWithControl(question + "\n" + source);
  const choices = "```workspace-choices\nWalk\nCycle\n```";
  const form = '```workspace-view\n{"kind":"form","title":"Trip","fields":[{"label":"When","type":"date"}]}\n```';
  for (const control of [choices, form]) assert.deepEqual(ask(control), { text: question, control });
  assert.deepEqual(ask(choices + "\nI will wait."), { text: question + "\n\nI will wait.", control: choices });
  for (const broken of [choices.slice(0, -3), choices.replace("Walk", "Cycle"), form.replace("date", "password")])
    assert.deepEqual(ask(broken), { text: question });
  assert.equal(ask("```workspace-html\n<button>Send</button>\n```"), undefined);
  assert.equal(ask("```workspace-draft\nCycle\n```"), undefined);
});

test("AGP-031: a capacity shortfall or unreadable evidence asks privately in the existing turn", async () => {
  const t = await copilotMessages({ localization: productLocalization });
  const work = { history: [], prompt: "Pack 58 samples at most 7 samples per rack." };
  const review = (answer: string) => reviewAnswer(work, answer, t);
  assert.match(review("We need 8 racks.")!, /minimum is 9/);
  assert.equal(review("We need 9 racks."), undefined);
  assert.equal(review("We need 10 racks."), undefined);
  assert.equal(review("Use 8 trays."), undefined);
  assert.equal(questionWithControl("Please re-upload the report."), undefined);
  assert.equal(questionWithControl("请重新上传附件。"), undefined);
  assert.equal(review("Use 8 racks for the first 56 and one more for the last 2."), undefined);
  assert.equal(
    reviewAnswer(
      { prompt: "Another project", history: [{ prompt: work.prompt, answer: "9 racks" }] },
      "We need 3 racks.",
      t,
    ),
    undefined,
  );
  const attached = {
    prompt: "Read notes.docx",
    history: [],
    material: JSON.stringify({ excerpts: [{ file: "a", name: "notes.docx", excerpt: null }] }),
  };
  const retry = reviewAnswer(attached, "Everything is fine.", t)!;
  assert.match(retry, /readable copy/);
  const [, again, partial] = questionWithControl(retry)!.control!.split("\n");
  const attempts = [
    { prompt: attached.prompt, answer: retry },
    { prompt: again, answer: retry },
  ];
  const retried = { ...attached, history: attempts, prompt: again };
  assert.equal(reviewAnswer(retried, "Everything is fine.", t), retry);
  assert.equal(reviewAnswer({ ...retried, prompt: partial }, "Only the summary is available.", t), undefined);
  assert.equal(review("2 + 4 * 7 = 30"), undefined);
  const correction = review("8 * 7 = 58")!;
  assert.match(correction, /56/);
  const previous = { prompt: work.prompt, answer: correction };
  const selected = questionWithControl(correction)!.control!.split("\n")[1];
  assert.ok(selected.includes("8 * 7 = 56"));
  const accepted = { prompt: selected, history: [previous] };
  assert.equal(reviewAnswer(accepted, "Subtotal\n8 * 7 = 58", t), "Subtotal\n8 * 7 = 56");
  assert.notEqual(reviewAnswer(accepted, "7 * 7 = 58", t), "7 * 7 = 49");
  for (const [prompt, result] of [
    ["Store 25 litres at most 10.2 litres per container.", "We need 3 containers."],
    ["2050 files, at most 1,024 files per folder.", "We need 3 folders."],
    ["45 litres, at most 10 litres per container, leave 4 spare lids.", "We need 5 containers."],
  ])
    assert.equal(reviewAnswer({ prompt, history: [] }, result, t), undefined);
  const continued = JSON.parse(conversationMaterial("{}", undefined, previous)!);
  assert.equal(continued.followUp.question, correction);
  assert.equal(continued.followUp.request, work.prompt);
  assert.equal(conversationMaterial(undefined, undefined, previous), undefined);
  assert.equal(review("8 * 7 = 56"), undefined);
  assert.ok(questionWithControl(review("I couldn't read the attached manifest.")!)?.control);
  assert.equal(review('{"needsInput":"Which rack?"}'), undefined);
  assert.equal(review("Which size?\n```workspace-choices\nLarge\nSmall\n```"), undefined);

  const zh = await copilotMessages({ localization: { ...productLocalization, uiLocale: "zh-CN" } });
  const task = {
    prompt: "请核算总数",
    history: [],
    material: JSON.stringify({ around: [{ text: "46箱，每辆车最多装9箱。" }] }),
  };
  assert.match(reviewAnswer(task, "共需5辆车。", zh)!, /至少需要 6/);
  assert.equal(reviewAnswer(task, "共需6辆车。", zh), undefined);
  assert.match(reviewAnswer(task, "共 7 辆车，满载 6 辆即可运完 46 箱。", zh)!, /6 × 9 = 54 > 46/);
  assert.equal(reviewAnswer(task, "共 7 辆车，满载 5 辆，另 1 辆只装 1 箱，1 辆备用。", zh), undefined);
  assert.equal(reviewAnswer(task, "共 7 辆车，不能满载 6 辆。", zh), undefined);
  assert.match(
    reviewAnswer({ prompt: "46 crates, 9 crates per truck", history: [] }, "Total 7 trucks, 6 full trucks.", t)!,
    /54 > 46/,
  );
  const change = { ...task, prompt: "每辆车的上限改为 8 箱，另留 1 辆空车备用。" };
  assert.match(reviewAnswer(change, "总计 6 辆，末车装 6 箱", zh)!, /至少需要 7/);
  assert.equal(reviewAnswer(change, "总计 7 辆，末车装 6 箱", zh), undefined);
  const spare = { history: [{ prompt: "42箱，每车最多8箱。", answer: "5辆车" }], prompt: "另留1辆备用" };
  const askSpare = reviewAnswer(spare, "总计6辆车。", zh)!;
  assert.match(askSpare, /至少需要 7/);
  const spareRetry = {
    history: [...spare.history, { prompt: spare.prompt, answer: askSpare }],
    prompt: questionWithControl(askSpare)!.control!.split("\n")[1],
  };
  assert.equal(reviewAnswer(spareRetry, "总计6辆车。", zh), askSpare);
  assert.equal(reviewAnswer(spare, "总计7辆车。", zh), undefined);
  const changed = {
    ...task,
    prompt: "共 42 箱，每辆车最多装 8 箱，另加 1 辆备用车，请核算总数。",
    material: JSON.stringify({ excerpts: [{ file: "old", excerpt: "46箱，每辆车最多装9箱。" }] }),
  };
  const check = reviewAnswer(changed, "总计 6 辆车。是否修改总计 6 辆的草稿？", zh)!;
  assert.match(check, /42.*至少需要 7/);
  const resume = {
    ...changed,
    prompt: questionWithControl(check)!.control!.split("\n")[1],
    history: [{ prompt: changed.prompt, answer: check }],
  };
  assert.equal(reviewAnswer(resume, "总计 6 辆车。", zh), check);
  resume.history.push({ prompt: resume.prompt, answer: check });
  assert.equal(reviewAnswer(resume, "总计 6 辆车。", zh), check);
  assert.equal(reviewAnswer(resume, "总计 7 辆车。", zh), undefined);
  assert.equal(reviewAnswer(changed, "原总计 6 辆车。新总计 7 辆车。", zh), undefined);
  assert.ok(questionWithControl(reviewAnswer(task, "无法读取附件。", zh)!)?.control);
  assert.ok(questionWithControl(reviewAnswer(task, "抱歉，我无法查看 chart.png 的内容。", zh)!)?.control);
  assert.ok(questionWithControl("我无法直接查看图片。"));
  assert.ok(questionWithControl("Sorry, I cannot view the attached image."));
  assert.equal(questionWithControl("You can view the image in Drive."), undefined);
});

test("AGP-031: carry corrections and the chosen reserve past intervening questions, never the draft", async () => {
  const zh = await copilotMessages({ localization: { ...productLocalization, uiLocale: "zh-CN" } });
  const work = {
    history: [
      { prompt: "另留一辆备用车", answer: "8辆" },
      { prompt: "改为共49箱，每辆车最多装9箱，其他安排沿用刚才的选择。", answer: "共7辆车" },
      { prompt: "核对等式", answer: "9 × 6 = 54" },
      { prompt: "还缺什么？", answer: "司机和时间？每辆车最多装99箱。" },
    ],
    prompt: "周五下午，沿用刚才改过的货量、上限和备用车选择。",
    material: JSON.stringify({ excerpts: [{ file: "original", excerpt: "53箱，每辆车最多装8箱。" }] }),
  };
  const narrowed = {
    prompt: "plan.docx",
    history: [{ prompt: "改为共49箱，每辆车最多装9箱，另留一辆备用车。", answer: zh("copilot.review.narrow") }],
  };
  assert.match(reviewAnswer(narrowed, "总计6辆车。", zh)!, /至少需要 7/);
  assert.equal(reviewAnswer(narrowed, "总计7辆车。", zh), undefined);
  const short = {
    history: [
      {
        prompt: "改为共49箱，每辆车最多装9箱，另留一辆备用车。",
        answer: "出发时间？\n\x60\x60\x60workspace-choices\n周五下午\n周六上午\n\x60\x60\x60",
      },
    ],
    prompt: "周五下午",
  };
  assert.match(reviewAnswer(short, "总计6辆车（含1辆备用车）。", zh)!, /至少需要 7/);
  assert.equal(reviewAnswer({ ...short, prompt: "新任务，核对总数。" }, "总计6辆车。", zh), undefined);
  short.history[0].answer = "出发时间？";
  assert.match(reviewAnswer(short, "总计6辆车（含1辆备用车）。", zh)!, /至少需要 7/);
  short.history[0].answer = JSON.stringify({ needsInput: "出发时间？" });
  assert.match(reviewAnswer(short, "总计6辆车（含1辆备用车）。", zh)!, /至少需要 7/);
  const wrong = "共 49 箱分 6 辆车（含 1 辆备用车）。";
  assert.match(reviewAnswer(work, wrong, zh)!, /49.*9.*至少需要 7/);
  assert.equal(reviewAnswer(work, "共49箱分7辆车（含1辆备用车）。", zh), undefined);
  assert.equal(reviewAnswer(work, "分6辆车运送，另留1辆备用车。", zh), undefined);
  assert.equal(reviewAnswer({ ...work, prompt: "沿用之前的货量，取消备用车。" }, "共6辆车。", zh), undefined);
  assert.equal(reviewAnswer({ ...work, prompt: "新任务，36箱，每辆车最多装9箱。" }, "共4辆车。", zh), undefined);
  assert.equal(reviewAnswer({ ...work, prompt: "请写一条问候。" }, wrong, zh), undefined);
});

test("AGP-031: recognize a reserve inside a compact total without a prefix", async () => {
  const zh = await copilotMessages({ localization: { ...productLocalization, uiLocale: "zh-CN" } });
  const task = { history: [], prompt: "共31箱，每车最多7箱，另留1辆备用。" };
  const review = (answer: string) => reviewAnswer(task, answer, zh);
  const question = review("31箱 · 5辆含1备用 · 末车3箱")!;
  assert.match(question, /至少需要 6/);
  assert.ok(questionWithControl(question)?.control);
  assert.equal(review("5 辆车（含 1 辆备用车）"), question);
  assert.equal(review("| 车数 | 5 辆（含 1 辆备用） |\n\n摘要：5辆含1备用"), question);
  assert.equal(review("| 车数 | 6 辆（含 1 辆备用） |\n\n摘要：6辆含1备用"), undefined);
  assert.equal(review("6辆含1备用"), undefined);
  assert.equal(review("5辆装货，另有1辆备用。"), undefined);
  assert.equal(review("共5辆装货，另有1辆备用。"), undefined);
  assert.equal(review("需要2辆叉车，配送车6辆，其中1辆备用。"), undefined);
  assert.equal(review("5台含1备用"), undefined);
  assert.equal(review("5辆含1备用，调整为6辆含1备用"), undefined);
  assert.equal(review("原计划5辆（含1辆备用），现改为6辆车。"), undefined);
  assert.equal(review("旧方案：5辆（含1辆备用），现在需要6辆。"), undefined);
  assert.equal(review("5辆含1备用轮胎"), undefined);
  const parts = { history: [], prompt: "共31箱，每车最多7箱，另留1个备用轮胎。" };
  assert.equal(reviewAnswer(parts, "派5辆车。轮胎2个（含1个备用）。", zh), undefined);
  const machines = { history: [], prompt: "22件，每台机器最多装6件，另留一台备用。" };
  assert.match(reviewAnswer(machines, "4台（包括一台备用）", zh)!, /至少需要 5/);
});

test("AGP-031: a failed read offers a bounded retry and respects a partial-answer choice", async () => {
  const t = await copilotMessages({ localization: productLocalization });
  const work = { prompt: "What does the report say?", history: [] };
  assert.ok(questionWithControl(reviewAnswer(work, t("copilot.chat.repeated"), t)!)?.control);
  const retry = reviewAnswer(work, "The filename is visible.", t, undefined, true)!;
  const partial = questionWithControl(retry)!.control!.split("\n")[2];
  assert.equal(reviewAnswer({ ...work, prompt: partial }, "I cannot read the file.", t, undefined, true), undefined);
  assert.ok(questionWithControl(reviewAnswer(work, "- I could not open the report.", t)!)?.control);
});

test("a short reply keeps the last complete control inside the history budget, even after a long answer", () => {
  for (const control of [
    "```workspace-choices\nEast\nWest\n```",
    '```workspace-form\n{"title":"Trip","fields":[{"label":"When","type":"date"}]}\n```',
  ]) {
    const prompt = "Book a trip.";
    const answer = "Which route?\n" + control + "\n" + "Details. ".repeat(2000);
    const last = { prompt, answer };
    const preview = questionHistory(last, "West", 1200)!;
    assert.equal(preview.prompt, prompt);
    assert.ok(preview.answer.startsWith("[excerpt] Which route?"));
    assert.equal(questionWithControl(preview.answer)?.control, control);
    assert.ok(textCost(preview.prompt) + textCost(preview.answer) <= 1200);
    assert.equal(last.answer, answer);
    assert.equal(JSON.parse(conversationMaterial("{}", undefined, last)!).followUp.question, preview.answer);
    assert.equal(questionHistory(last, "West", 20), undefined);
    assert.equal(questionHistory({ prompt, answer: control.slice(0, -3) }, "West", 1200), undefined);
  }
});

test("direct image input bypasses the OCR policy and omits the OCR tool even when the reader is installed", async () => {
  const images = ["image/png", "image/webp"].map((mediaType) => ({
    id: mediaType,
    name: "Image",
    kind: "upload",
    mediaType,
    size: 128,
  }));
  const inline = new Set(images.map(({ id }) => id));
  const all = await ocrAttachments("default", images, inline, () => assert.fail("all images are already inline"));
  assert.equal(all?.size, 0);
  assert.equal(await ocrAttachments("default", [], inline), undefined);
  const extra = { ...images[0], id: "extra" };
  const rest = await ocrAttachments("default", [...images, extra], inline, () => ({
    ocrPolicy: async () => (type) => type === "image/png",
  }));
  assert.deepEqual([...(rest ?? [])], ["extra"]);
});
