import assert from "node:assert/strict";
import { test } from "node:test";
import {
  asksOwnWork,
  authoringGuide,
  baseOnly,
  baseCellLayout,
  continuesOfficeFile,
  continuesPresentation,
  continuesDraft,
  continuesFolder,
  continuesTodo,
  editsSiteHours,
  officeFilename,
  officeGuideRequest,
  officeTargets,
  workspaceResearch,
} from "./authoring.ts";

test("smart tables keep a record schema while explicit cross-editor requests retain both editors", () => {
  for (const prompt of [
    "新建智能表格《周报》，不要做成电子表格",
    "创建多维表格",
    "创建智能 表格，渠道单选官网、门店。011官网0次",
    "Make a smart table, not a spreadsheet.",
  ]) {
    assert.equal(baseOnly(prompt), true);
    assert.equal(officeGuideRequest(prompt)?.unit, "base");
    assert.match(authoringGuide(prompt), /office_base_write/);
    assert.doesNotMatch(authoringGuide(prompt), /For sheet include rows/);
  }
  assert.equal(baseOnly("把电子表格转成智能表格"), false);
  assert.equal(baseOnly("建智能表格和公司官网"), false);
  assert.equal(baseCellLayout("多维表格，合并 A1 到 B1"), true);
  assert.equal(baseCellLayout("Freeze the first row of a smart table"), true);
  assert.equal(baseOnly("新建一份电子表格和一份智能表格"), false);
  assert.equal(baseOnly("合并 A1:B1", "base"), true);
  assert.ok(baseOnly("在智能表格里合并 A1:B1，不得换成电子表格。"));
  assert.ok(baseOnly("新建智能表格《库存登记》，合并 A1:B1 并冻结首行，不允许换成电子表格。"));
  assert.equal(baseCellLayout("智能表格合并首行单元格"), true);
  assert.equal(baseCellLayout("merge cells A1:B1"), true);
  assert.equal(baseCellLayout("合并两条同名记录"), false);
  assert.equal(baseCellLayout("合并A1和A2两条记录"), false);
  assert.ok(baseOnly("读取智能表格《日报》，合并A1:B1"));
  assert.ok(baseOnly("查找现有智能表格并合并 A1:B1"));
  assert.ok(baseOnly("Search my workspace for the smart table and freeze the first row."));
  assert.ok(baseOnly("新建智能表格，不要做成电子表格，并冻结首行", "sheet"));
  assert.ok(baseOnly("从电子表格读取 B2，生成智能表格并冻结首行", "sheet"));
  assert.equal(baseOnly("创建一份智能表格和一份电子表格，电子表格冻结首行", "sheet"), false);
  assert.equal(baseCellLayout("不要合并单元格，按字段保存"), false);
  assert.ok(continuesDraft("把表头单元格合并", "base"));
});

test("a request for a formula table does not override an explicit editor", () => {
  assert.equal(officeGuideRequest("建表，提成使用公式计算")?.unit, "sheet");
  assert.equal(officeGuideRequest("建表，提成使用公式计算", "base")?.unit, "base");
  assert.equal(officeGuideRequest("智能表格中建表，使用公式字段")?.unit, "base");
  assert.equal(officeGuideRequest("新建表单，说明计算公式"), undefined);
  assert.doesNotMatch(authoringGuide("在智能表格建表，使用公式字段"), /For sheet include rows/);
});

test("an implicit revision must match the previous draft kind", () => {
  assert.ok(continuesTodo("改到次日同一时间，保留位置和数量。"));
  assert.ok(continuesTodo("只把乙标为完成，甲的星和状态不变。"));
  assert.equal(continuesTodo("不要执行，把它改到次日会有什么影响？"), false);
  assert.equal(continuesTodo("新建一个待办，截止时间改到次日。"), false);
  assert.ok(continuesFolder("在待核下面再建二月，已核保持原样。"));
  assert.equal(continuesFolder("待核下面有几个文件？"), false);
  assert.ok(editsSiteHours("把闭店时间改到16点30分，检查移动端的时间也一致。"));
  assert.ok(editsSiteHours("Update the store hours on the mobile website."));
  assert.equal(editsSiteHours("修改页面营业时间，明天定时发布"), false);
  assert.equal(editsSiteHours("把闭店时间改到16点30分，更新日历提醒和网站"), false);
  assert.equal(editsSiteHours("更新日历提醒"), false);
  assert.ok(continuesDraft("增加一个可选勾选，不要开放收集", "form"));
  assert.ok(continuesDraft("Update the mobile page", "site"));
  assert.ok(continuesDraft("把门槛统一改成6000，别把比例一起改掉", "sheet"));
  assert.equal(continuesDraft("把智能表格的公式字段改成数字", "sheet"), false);
  assert.ok(continuesDraft("调整分支连线", "board"));
  assert.ok(continuesDraft("把检查加在中间，删掉直达线", "board"));
  assert.ok(continuesDraft("把门槛改成含5，同步改另一个分支", "board"));
  assert.equal(continuesDraft("调整另一个白板里的分支", "board"), false);
  assert.equal(continuesDraft("调整分支连线", "form"), false);
  assert.equal(continuesDraft("调整《新版》表单", "form"), false);
});

test("only a presentation revision can inherit an unnamed page or notes", () => {
  assert.ok(continuesPresentation("调整第2页的结论，更新讲者备注"));
  assert.ok(continuesPresentation("新增末页，其他页别动"));
  assert.ok(continuesPresentation("需求改到5000次，改结论并核对金额。"));
  assert.ok(continuesPresentation("Update the speaker notes on slide 3."));
  assert.ok(continuesPresentation("修正销量，图表和备注同步改。"));
  assert.equal(continuesPresentation("更新《另一个产品》的第3页"), false);
  assert.equal(continuesPresentation("第2页有哪些图表？"), false);
  assert.equal(continuesPresentation("更新预算表里的数据"), false);
});

test("an in-place edit can forbid a replacement without losing the previous file", () => {
  for (const prompt of [
    "再加一列负责人，不要新建、分享或导出。",
    "按库存降序排序，不新建文件",
    "核对刚才保存的文件，不要修改",
    "Edit it. Don't create a copy.",
  ]) {
    assert.equal(continuesOfficeFile(prompt), true, prompt);
  }
  for (const prompt of [
    "再加一列到《另一张表》",
    "再加一行后另存副本",
    "给刚才的表新建副本",
    "Edit another file",
    "Sort it into a new file",
  ]) {
    assert.equal(continuesOfficeFile(prompt), false, prompt);
  }
});

test("evidence requests preserve explicit search limits and the destination's format", () => {
  for (const prompt of [
    "跨文件汇总",
    "根据已有文件生成报告",
    "查阅《甲》和《乙》",
    "Search across files for a decision",
    "Create a report using existing documents",
  ]) {
    assert.equal(workspaceResearch(prompt), true, prompt);
  }
  for (const prompt of [
    "生成一份传统文档",
    "只用下面的数字，跨文件示例",
    "不要检索已有文件",
    "Create a document without searching the workspace",
  ]) {
    assert.equal(workspaceResearch(prompt), false, prompt);
  }
  assert.match(authoringGuide("结合已有表格制作一份智能文档"), /Both use Markdown/);
  assert.match(authoringGuide("创建带折叠分节的智能文档"), /headings form collapsible sections/);
  assert.deepEqual(officeTargets("参考工作区已有文档生成智能表格"), ["base"]);
  assert.doesNotMatch(authoringGuide("参考已有系统架构图生成一份传统文档"), /office_board_add/);
});

test("site creation keeps the action verb even when selecting the destination after source instructions", () => {
  for (const prompt of [
    "做一个书展网站，首日读书会，次日签售",
    "根据《日程》生成一个活动网站",
    "Create a landing page from this brief",
  ]) {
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
    ["给新人做四页四分钟演示，每页备注标秒数", "slide", undefined],
  ] as const) {
    assert.deepEqual(officeGuideRequest(prompt), {
      unit,
      start: true,
      ...(ref && { resource: "references/" + ref + ".md" }),
    });
  }
  assert.equal(officeGuideRequest("用网站展示思维导图"), undefined);
  assert.equal(officeGuideRequest("做一份活动报名表"), undefined);
  assert.equal(officeGuideRequest("把流程图放在演示文稿里")?.unit, "slide");
  assert.equal(officeGuideRequest("Update the title", "slide")?.unit, "slide");
  assert.equal(officeGuideRequest("Ordinary question"), undefined);
});

test("a question about the person's own work in a period is recognized, and one about others or a plan is not", () => {
  for (const prompt of [
    "总结我这周做了什么",
    "我上周完成了哪些任务？",
    "我这个月批了多少审批",
    "帮我写周报",
    "工作总结",
    "帮我总结一下我本周的工作",
    "总结一下这周的工作",
    "回顾我上个月的工作成果",
    "把本周的工作汇总一下",
    "梳理过去两周的进展",
    "Summarize what I did this week",
    "What have I finished in November?",
    "Recap my week",
    "Draft my monthly report",
    "List what I've finished since Monday",
    "写一份工作总结",
    "总结一下这周做了什么",
    "Write my weekly report for my manager",
  ])
    assert.equal(asksOwnWork(prompt), true, prompt);
  for (const prompt of [
    "我们这周做了什么决定",
    "Ada 上周做了什么",
    "帮我安排下周的工作",
    "这份合同写了什么",
    "总结我们本周的工作",
    "总结一下小李本周的工作",
    "总结这份工作计划",
    "总结本周的会议纪要",
    "总结这个文档",
    "本月报销了多少",
    "今日报价单在哪里",
    "总结小李的周报",
    "把这份周报翻译成英文",
    "我的同事做了什么",
    "我经理上周做了什么",
    "我想知道他完成了没有",
    "帮我看看小李做了什么",
    "写一份销售月报",
    "Write a monthly report on sales for the board",
    "Translate my weekly report into French",
    "Summarize Lee's weekly report",
    "What did Ada do last week?",
    "Plan my week",
    "What should I do today?",
    "Explain what I should do next",
    "Summarize this document",
  ])
    assert.equal(asksOwnWork(prompt), false, prompt);
});

test("editor discovery preserves the active file and every requested destination", () => {
  assert.deepEqual(officeTargets("把《成本表》的 B2 写进文档"), ["doc", "smartdoc"]);
  assert.deepEqual(officeTargets("读取《库存》电子表格的 B2，生成智能表格"), ["base"]);
  assert.deepEqual(officeTargets("搜索单元格中的缺货原因，生成文档和电子表格"), ["doc", "sheet", "smartdoc"]);
  assert.equal(workspaceResearch("生成一份名叫《从 B2 读取单元格》的文档"), false);
  assert.equal(workspaceResearch("只用下面的数字，不要查找单元格 A1"), false);
  for (const kind of ["base", "sheet", "doc", "smartdoc", "slide", "board"]) {
    assert.deepEqual(officeTargets("Update the title", kind), [kind]);
  }
  assert.deepEqual(officeTargets("Create a spreadsheet"), ["sheet"]);
  assert.deepEqual(officeTargets("创建分页文档《交接说明》"), ["doc"]);
  assert.deepEqual(officeTargets("创建无分页智能文档"), ["smartdoc"]);
  assert.deepEqual(officeTargets("创建分页文档和无分页文档"), ["doc", "smartdoc"]);
  assert.deepEqual(officeTargets("Make a presentation from this", "base"), ["slide", "base"]);
  assert.deepEqual(officeTargets("Turn this into a document", "board"), ["doc", "smartdoc", "board"]);
  assert.deepEqual(officeTargets("建立智能表格《数据周报》，不用电子表格"), ["base"]);
  assert.equal(officeTargets("Export the spreadsheet"), undefined);
  assert.equal(officeTargets("Review these attachments", "sheet"), undefined);
  assert.equal(officeTargets("What can you do?"), undefined);
});

test("explicit Chinese filenames preserve a literal title but omit delimiting marks", () => {
  const input = { name: "《交接说明》", text: "# 《交接说明》\n\n保留《参考手册》" };
  const prompt = "创建分页文档，标题用文件名。文件名严格使用《交接说明》。";
  assert.deepEqual(officeFilename(prompt, input), { name: "交接说明", text: "# 交接说明\n\n保留《参考手册》" });
  assert.deepEqual(officeFilename("文件名为《交接说明》", input), { ...input, name: "交接说明" });
  assert.equal(officeFilename(prompt + "保留书名号", input), input);
  assert.equal(officeFilename("参考《交接说明》写一份新文档", input), input);
  assert.equal(officeFilename("文件名为《另一份文件》", input), input);
});
