import assert from "node:assert/strict";
import { test } from "node:test";
import { authoringGuide, officeGuideRequest, workspaceResearch } from "./authoring.ts";

test("evidence requests preserve explicit search limits and the destination's format", () => {
  for (const prompt of ["跨文件汇总", "根据已有文件生成报告", "查阅《甲》和《乙》", "Search across files for a decision", "Create a report using existing documents"]) {
    assert.equal(workspaceResearch(prompt), true, prompt);
  }
  for (const prompt of ["生成一份传统文档", "只用下面的数字，跨文件示例", "不要检索已有文件", "Create a document without searching the workspace"]) {
    assert.equal(workspaceResearch(prompt), false, prompt);
  }
  assert.match(authoringGuide("结合已有表格制作一份智能文档"), /Both use Markdown/);
  assert.doesNotMatch(authoringGuide("参考已有系统架构图生成一份传统文档"), /office_board_add/);
});

test("site creation keeps the action verb even when selecting the destination after source instructions", () => {
  for (const prompt of ["做一个书展网站，首日读书会，次日签售", "根据《日程》生成一个活动网站", "Create a landing page from this brief"]) {
    const guide = authoringGuide(prompt);
    assert.match(guide, /Never invent dates/);
    assert.match(guide, /sites_project_create once with name and files/);
    assert.doesNotMatch(guide, /sites_part_read|sites_draft_update/);
  }
  assert.match(authoringGuide("修改当前网站的标题", "sites"), /sites_part_read/);
});

test("authoring reads only the task-specific CLI reference and respects explicit products", () => {
  for (const [prompt, unit, ref] of [
    ["Build an editable flowchart", "board", "flow-state"],
    ["请画一个购物车 ER 图", "board", "class-er"],
    ["UML 时序图", "board", "sequence"],
    ["系统架构图", "board", "uml-structure"],
    ["设计思维导图", "board", "mind-map"],
    ["Make an Excel pivot table", "sheet", "pivot-tables"],
    ["电子表格数据验证", "sheet", "data-validation"],
    ["智能文档", "doc", "markdown"],
    ["传统分页文档", "doc", "markdown"],
    ["根据已有文件《验收文档》生成一张表格", "sheet", undefined],
    ["结合已有表格制作一份智能文档", "doc", "markdown"],
    ["参考原文档生成思维导图", "board", "mind-map"],
    ["智能表公式", "base", "formulas"],
  ] as const) {
    assert.deepEqual(officeGuideRequest(prompt), { unit, start: true, ...(ref && { resource: "references/" + ref + ".md" }) });
  }
  assert.equal(officeGuideRequest("用网站展示思维导图"), undefined);
  assert.equal(officeGuideRequest("做一份活动报名表"), undefined);
  assert.equal(officeGuideRequest("把流程图放在演示文稿里")?.unit, "slide");
  assert.equal(officeGuideRequest("Update the title", "slide")?.unit, "slide");
  assert.equal(officeGuideRequest("Ordinary question"), undefined);
});
