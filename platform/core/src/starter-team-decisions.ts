import type { StarterPackId, StarterPackLocalizedText as Text } from "./starter-packs.ts";

const text = (en: string, zh: string): Text => ({ en, "zh-CN": zh });

export const briefing = {
  budget: text("Service budget · {vendor}", "{vendor} 服务预算"),
  budgetNote: text(
    "Use the ${amount} quote for “{service}” as a baseline. Which costs would recur next year?",
    "以「{service}」的 {amount} 美元报价为基准，哪些费用明年还会发生？",
  ),
  compare: text("Check recurring costs with {vendor}", "向 {vendor} 核实续用成本"),
  training: text("Shadowing · {role}", "{role}带教计划"),
  exercise: text(
    "{name} will walk the new team through “{title}”. Ask each person to explain the handover in their own words.",
    "由{name}带新人复盘「{title}」，请每个人轮流讲一遍怎么交接。",
  ),
  rehearsal: text("Rehearse the handover with {name}", "跟{name}演练交接流程"),
  quoted: text("Quote received from {vendor}", "收到 {vendor} 的报价"),
  title: text("Translate the {title} slides", "翻译《{title}》演示稿"),
  terms: text(
    "The quote covers all six slides and speaker notes. Please check the figures against the workbook before sending the translation.",
    "报价含六页演示稿和演讲备注。交付译稿前，请对照测算表核实数字。",
  ),
};

// A new fact after the original analysis leaves two defensible choices. Keep the evidence,
// the cost of one option and the acceptance check together across Chat, Projects and Approvals.
interface Decision {
  title: Text;
  question: Text;
  options: [Text, Text];
  arguments: [Text, Text];
  finding: Text;
  check: Text;
  steps: [Text, Text, Text];
  service: Text;
  vendor: string;
  amount: number;
  terms: Text;
}

export const decisions: Record<Exclude<StarterPackId, "blank">, Decision> = {
  "small-team": {
    title: text("Six stalled invitations", "六支团队的邀请排查"),
    question: text(
      "Three demo slots, six stalled teams. Who gets a live walkthrough first?",
      "六支团队卡在邀请页，首场实操只容得下三支。先帮谁？",
    ),
    options: [
      text("Three trials expiring tonight", "今晚试用到期的三支"),
      text("Three teams with editors online", "协作者已在线的三支"),
    ],
    finding: text(
      "Three invitations bounced. The other three arrived, but the editors landed in a personal space.",
      "三封邀请被退回，另外三封送达了，但协作者进了个人空间。",
    ),
    arguments: [
      text(
        "I have replacement addresses. If we wait until tomorrow those three trials will be locked.",
        "新地址我拿到了。等到明天，这三支团队的试用空间就锁了。",
      ),
      text(
        "I can get the other three editors on a call now and watch exactly where they lose the shared file.",
        "另外三位协作者现在能连线，我想看他们在哪一步找不到共享文件。",
      ),
    ],
    check: text(
      "A delivered invitation is only half the test. I’ll check the second edit in version history.",
      "收到邀请只算走了一半，我会在版本记录里核对第二个人的编辑。",
    ),
    steps: [
      text("Trace six invitation links", "追踪六条邀请链接"),
      text("Set the order for both sessions", "排定两场辅导的顺序"),
      text("Verify edits by six collaborators", "核对六位协作者的编辑记录"),
    ],
    service: text("Live support for a second onboarding session", "第二场上手辅导的外援服务"),
    vendor: "Cedar Training",
    amount: 480,
    terms: text(
      "The trainer can cover the second group tonight. Pay only for teams that attend.",
      "外聘讲师今晚能接第二组，按实际到场团队结算。",
    ),
  },
  finance: {
    title: text("S-418 · Residual balance", "S-418 尾差追查"),
    question: text(
      "Matching S-418 leaves $700 unexplained. Which evidence do we get before cutoff?",
      "匹配 S-418 后还有 700 美元未解释。截止前先补哪份证据？",
    ),
    options: [
      text("Bank confirmation for payroll · $500", "工资户银行回函 · 500 美元"),
      text("Refund batch detail · $200", "退款批次明细 · 200 美元"),
    ],
    finding: text(
      "I replayed the second bank file. Payroll is short $500 and returns are $200 over. Those are separate exceptions.",
      "我用第二份流水试算过了。工资户少 500 美元，退款户多 200 美元，要分开查。",
    ),
    arguments: [
      text(
        "The bank takes one more confirmation request before noon. Payroll is the larger exposure.",
        "银行午前还能受理一次询证，工资户的差额更大。",
      ),
      text(
        "The refund processor rolls its batch at noon. We can still get the original line IDs now.",
        "退款平台中午切批，现在还能调出原始流水号。",
      ),
    ],
    check: text(
      "I’ll keep the close on hold until both entries have independent supporting records.",
      "两笔各自补齐凭证之前，我会保留关账限制。",
    ),
    steps: [
      text("Isolate the two unmatched accounts", "分离两笔未清项"),
      text("Assign the first confirmation", "安排首笔询证"),
      text("Reconcile both accounts to zero", "逐户核对至差额归零"),
    ],
    service: text("Expedited payroll confirmation", "工资户加急询证"),
    vendor: "Harbor Clearing",
    amount: 95,
    terms: text(
      "The bank charges only if it returns the signed payroll confirmation before cutoff. The standard copy arrives tomorrow.",
      "截止前收到银行签章回函才收加急费，普通回函明天到。",
    ),
  },
  manufacturing: {
    title: text("Lot 412 · Serial trace", "412 批次追溯"),
    question: text(
      "Lot 412 has 18 minutes to spare. Six labels won’t scan. How do we verify them?",
      "412 批次只剩 18 分钟机动时间，6 张标签扫不出码。怎么复核？",
    ),
    options: [
      text("Two-person check · 15 min", "双人核对原始工单 · 15 分钟"),
      text("Rescan the whole tray · 25 min", "整盘换机复扫 · 25 分钟"),
    ],
    finding: text(
      "The second station brings rework down to 162 of our 180 minutes. Six labels on tray B3 have faded.",
      "增开工位后，180 分钟工时还要用掉 162 分钟。B3 盘有 6 张标签褪色了。",
    ),
    arguments: [
      text(
        "The stamped serials are legible. Two of us can match them to the job cards with three minutes left.",
        "钢印还看得清。两个人对着原始工单逐件核，交班前还能余 3 分钟。",
      ),
      text(
        "A full rescan gives us a record for every piece. We’d need the next shift for the last seven minutes.",
        "整盘复扫能留下每件的电子记录，最后 7 分钟要交给下一班。",
      ),
    ],
    check: text(
      "Whichever way we go, keep 412 on hold until Quality signs every serial number.",
      "两种办法都要等质量组逐件签字，412 批次继续隔离。",
    ),
    steps: [
      text("Isolate the six unreadable labels", "隔离六件标签异常品"),
      text("Choose the trace method for tray B3", "敲定 B3 盘追溯方式"),
      text("File the signed serial register", "归档已签字的序列号清单"),
    ],
    service: text("Lot 412 · Mobile scanning service", "412 批次移动复扫服务"),
    vendor: "Atlas Trace",
    amount: 680,
    terms: text(
      "The mobile unit can scan the whole tray in 25 minutes. The quote includes a serial log and the shift handover.",
      "移动设备整盘复扫要 25 分钟，报价含逐件记录和跨班交接。",
    ),
  },
  engineering: {
    title: text("Checkout · Cold cache replay", "结账冷缓存回放"),
    question: text(
      "The patch cuts excess failures from 320 to 40. Which test gets the next 15 minutes?",
      "补丁把超预算失败从 320 次降到 40 次。下一个 15 分钟窗口先测什么？",
    ),
    options: [
      text("Replay cold starts at 5% traffic", "保持 5% 流量，重放冷启动"),
      text("Split retries onto an isolated replica", "隔离副本，单测重试请求"),
    ],
    finding: text(
      "A warm replay passed. The first checkout after a restart still fails intermittently.",
      "热缓存回放已通过，重启后的首笔结账仍偶发失败。",
    ),
    arguments: [
      text(
        "I can flush the test cache and replay the same traffic. That keeps the two windows comparable.",
        "清掉测试缓存再放同一批流量，前后两个窗口就能直接比较。",
      ),
      text(
        "Retries share the original request ID. A clean replica would tell us whether we counted the same cart twice.",
        "重试沿用原请求号。用独立副本能看清同一购物车有没有被重复计数。",
      ),
    ],
    check: text(
      "We stay at 5% until every endpoint passes two windows in a row.",
      "所有接口连续两个窗口达标前，灰度保持 5%。",
    ),
    steps: [
      text("Capture the first failed checkout", "留存首笔失败请求"),
      text("Choose the replay environment", "选定回放环境"),
      text("Compare two clean windows by endpoint", "逐接口复核两个达标窗口"),
    ],
    service: text("Isolated checkout replay environment", "结账回放隔离环境"),
    vendor: "Pine Compute",
    amount: 360,
    terms: text(
      "The quote covers a dedicated replica for two runs with scrubbed traces. The replica expires after the test.",
      "报价含两轮独立副本回放，只使用脱敏记录，测试后释放副本。",
    ),
  },
  "sales-support": {
    title: text("Bluepeak · Export acceptance", "Bluepeak 导出验收"),
    question: text(
      "Bluepeak has one test slot before the 200-seat review. Which export proves the fix?",
      "Bluepeak 在 200 席增购评审前只剩一次复测机会。用哪份报表验收？",
    ),
    options: [
      text("The original failed report · 80,000 rows", "复测原故障报表 · 8 万行"),
      text("A peak month · 120,000 rows", "验证月末峰值 · 12 万行"),
    ],
    finding: text(
      "The 80,000-row export completes now. The customer has since sent a larger month-end sample.",
      "原来失败的 8 万行已经能导出了。客户又发来一份更大的月末样本。",
    ),
    arguments: [
      text(
        "Procurement wants a signed comparison against the original ticket. We can reconcile that one line by line.",
        "采购要的是原工单的签字对照结果，这份我们能逐行核对。",
      ),
      text(
        "The next close is bigger. I’d rather find the limit in a supervised test than on their first live run.",
        "下次月结量更大。我想趁客户在场先摸清上限，免得上线后再出问题。",
      ),
    ],
    check: text(
      "I’ll keep the forecast at 40% until the customer signs off on the export.",
      "客户签字验收前，我会把赢单率留在 40%。",
    ),
    steps: [
      text("Collect the two export samples", "收齐两份导出样本"),
      text("Agree the acceptance dataset", "约定验收数据集"),
      text("Attach signed results to the renewal", "将签字结果附到续约商机"),
    ],
    service: text("Bluepeak · Supervised load test", "Bluepeak 峰值压测服务"),
    vendor: "Summit Test Lab",
    amount: 1280,
    terms: text(
      "The lab will witness the 120,000-row run and certify the row count. The customer still signs acceptance.",
      "测试方见证 12 万行导出并出具行数核对报告，最终验收仍由客户签字。",
    ),
  },
  "hr-admin": {
    title: text("First-day device handover", "首日设备交接"),
    question: text(
      "One laptop is still missing after the transfer. How do we cover the first shift?",
      "调拨后还缺一台电脑。新人第一班怎么安排？",
    ),
    options: [
      text("Rent a configured laptop for one day", "短租一台已配置的电脑"),
      text("Swap the morning lab with orientation", "上午改上入职课，实操调到下午"),
    ],
    finding: text(
      "Four transferred laptops have asset tags. One new hire still has no device for the morning lab.",
      "调来的四台电脑都有资产编号，还有一位新人上午实操没机器。",
    ),
    arguments: [
      text(
        "All mentors are booked for the morning. A rental keeps the group together.",
        "导师都约在上午，租一台就能全组按时实操。",
      ),
      text(
        "One loaner comes back at noon. I can swap the two sessions if IT clears it in time.",
        "中午会归还一台借用机。IT 来得及重置的话，我可以把两节课对调。",
      ),
    ],
    check: text(
      "I’ll match each handover receipt to one person and one asset tag before the lab.",
      "实操前我会核对签收单，确保一人一机、编号唯一。",
    ),
    steps: [
      text("Audit the four transfer tags", "复核四个调拨编号"),
      text("Cover the last workstation", "补齐最后一个工位"),
      text("Reconcile the signed device log", "核销设备签收表"),
    ],
    service: text("One-day laptop rental and setup", "首日电脑短租与配置"),
    vendor: "Cedar Rentals",
    amount: 145,
    terms: text(
      "The rental includes setup and collection. Cancel before dispatch if the loaner clears inspection.",
      "租金含配置和回收。借用机验收通过后，发货前可取消。",
    ),
  },
  "legal-procurement": {
    title: text("Renewal · Service accounts", "续约服务账号复核"),
    question: text(
      "The 300-license offer leaves 20 spare. A scan found 24 service accounts. What do we negotiate?",
      "300 套报价只留了 20 套余量，扫描却发现 24 个服务账号。怎么谈？",
    ),
    options: [
      text("Keep 300 and define exemptions", "保留 300 套，写明豁免范围"),
      text("Add four month-to-month seats", "增补 4 套按月付费许可"),
    ],
    finding: text(
      "The usage report covers 280 people. The 24 unattended jobs appear in a different export.",
      "用量表只统计了 280 人，24 个无人值守任务在另一份导出表里。",
    ),
    arguments: [
      text(
        "Four jobs run only in the test tenant. The vendor can name them in the addendum.",
        "有四个任务只在测试环境运行，可以让供应商在补充协议里逐一列明。",
      ),
      text(
        "Those jobs also run during recovery drills. A monthly option covers the overlap without an annual commitment.",
        "恢复演练也会跑这四个任务。按月补席位能覆盖重叠期，又不用多签一年。",
      ),
    ],
    check: text(
      "I’ll compare the signed exception list with the account IDs before the renewal notice goes out.",
      "发续约通知前，我会把签字版豁免清单和账号逐一对上。",
    ),
    steps: [
      text("Identify unattended accounts", "标出无人值守账号"),
      text("Set the four-account fallback", "敲定四个账号的备选条款"),
      text("Match the signed license schedule", "核对签字版许可清单"),
    ],
    service: text("Four temporary licenses for the recovery drill", "恢复演练临时许可"),
    vendor: "Cloud Harbor",
    amount: 160,
    terms: text(
      "The quote covers four licenses for one month with no automatic renewal. Use it only if the exemption is declined.",
      "报价含四套许可、有效期一个月，不自动续费。仅在豁免未获确认时启用。",
    ),
  },
  "retail-ops": {
    title: text("East store · Last 30 orders", "东店最后 30 单"),
    question: text(
      "Even after the transfer, East is 30 units short. How do we keep the pickup promise?",
      "调拨后东店仍缺 30 件，怎么兑现自提承诺？",
    ),
    options: [
      text("One extra van before 18:00", "18 点前加派一辆车"),
      text("Offer pickup at the station store", "征得同意后改到车站店自提"),
    ],
    finding: text(
      "East has 480 confirmed orders and 450 units after transfer. The station store has exactly 30 unreserved units.",
      "东店确认了 480 单，调拨后有 450 件。车站店正好有 30 件未预留库存。",
    ),
    arguments: [
      text(
        "The van can leave at 16:20. One delivery lets all 30 customers keep their pickup location.",
        "车最早 16:20 能发，一趟就能让 30 位顾客都按原门店取货。",
      ),
      text(
        "The station is on the evening commute. We could offer a change and move only the units people decline.",
        "车站店在下班路上，可以先征求意见，只运没同意改店的部分。",
      ),
    ],
    check: text(
      "I’ll leave new orders capped until every pickup has one stock reservation, never two.",
      "我会先维持限单，等每笔自提单都只锁定一件库存再放开。",
    ),
    steps: [
      text("Locate 30 unreserved units", "找齐 30 件未锁库存"),
      text("Set a pickup plan for the last 30", "敲定尾单自提方案"),
      text("Check reservations against receipts", "核对锁库记录与取货凭证"),
    ],
    service: text("East store · Extra van for 30 units", "东店 30 件加急调拨车"),
    vendor: "Maple Dispatch",
    amount: 240,
    terms: text(
      "One van holds all 30 units. Dispatch needs a decision by 16:20 to reach East before 18:00.",
      "一车可装完 30 件，16:20 前确认派车才能在 18 点前送抵东店。",
    ),
  },
  "consulting-agency": {
    title: text("Helios · Scope change", "Helios 范围变更"),
    question: text(
      "Helios still needs 18 extra hours after reuse. What goes in the client proposal?",
      "复用调研后还超出 18 小时，给 Helios 哪版方案？",
    ),
    options: [
      text("Keep both workshops and quote 18 hours", "保留两场，追加 18 小时报价"),
      text("Replace one workshop with a review", "一场改书面评审，守住原预算"),
    ],
    finding: text(
      "The revised estimate is 338 hours against 320 signed. The extra time is all in facilitation and follow-up.",
      "新版估算 338 小时，合同 320 小时，超出来的都是主持和会后整理。",
    ),
    arguments: [
      text(
        "The two regions asked to negotiate priorities live. I can send a separate change order for the time.",
        "两个区域都想当面商定优先级，我可以把新增工时单独列成变更单。",
      ),
      text(
        "Both regions use the same scoring sheet. A written review would remove all 18 hours.",
        "两个区域用同一张评分表，改成一次书面评审就能省下这 18 小时。",
      ),
    ],
    check: text(
      "I’ll confirm the deliverables in writing before reserving either facilitator.",
      "我会先书面确认交付范围，再锁定主持人档期。",
    ),
    steps: [
      text("Separate the 18 excess hours", "单列超出的 18 小时"),
      text("Select the client proposal", "选定对客提案"),
      text("Collect the signed scope revision", "收回签字版范围变更单"),
    ],
    service: text("Helios · Second facilitator agreement", "Helios 第二场主持服务协议"),
    vendor: "Birch Facilitation",
    amount: 1440,
    terms: text(
      "Reserve the facilitator only against a signed change order. The written review needs no outside support.",
      "客户签署变更单后才预订主持服务，书面评审无需外援。",
    ),
  },
  "marketing-brand": {
    title: text("Search · Refund audit", "搜索投放退款核查"),
    question: text(
      "The test reached 340 orders, but 28 have open refunds. When do we call a winner?",
      "实验组达到 340 单，其中 28 单正在退款。什么时候判定胜负？",
    ),
    options: [
      text("Report 312 settled orders now", "先按已结算的 312 单出结果"),
      text("Wait 48 hours for refund status", "等 48 小时再按退款结果结算"),
    ],
    finding: text(
      "Cancellations were excluded before the test. The 28 new refund requests arrived after payment.",
      "实验前已经剔除取消单，这 28 笔退款都是付款后新发起的。",
    ),
    arguments: [
      text(
        "The buying window closes tonight. We can publish a conservative result without raising spend.",
        "今晚就要锁投放排期，先报保守结果也能维持原预算。",
      ),
      text(
        "The control group had a full refund window. Cutting this one short would compare different periods.",
        "对照组走完了退款期，实验组提前截数，两组观察时间就不同了。",
      ),
    ],
    check: text(
      "I’ll match each refund to its order ID before we compare net contribution.",
      "我会先把每笔退款匹配到订单号，再比较两组净贡献。",
    ),
    steps: [
      text("Tag the 28 open refunds", "标出 28 笔未结退款"),
      text("Set the experiment cutoff", "确定实验截数时间"),
      text("Recalculate contribution after refunds", "重算退款后的净贡献"),
    ],
    service: text("Independent checkout attribution audit", "结账归因独立复核"),
    vendor: "Metric Grove",
    amount: 750,
    terms: text(
      "The reviewer will reconcile both test groups over the same 48 hours. No extra advertising spend is included.",
      "复核方按同一段 48 小时核对两组归因，不含追加广告费。",
    ),
  },
  "logistics-supply": {
    title: text("Dock 3 · Backup capacity", "三号月台备用运力"),
    question: text(
      "Only 16 of 32 return slots are confirmed. How many expedited trucks do we hold for 17:30?",
      "回程车的 32 个托位只确认了 16 个。17:30 截单前保留几辆加急车？",
    ),
    options: [
      text("Hold six and release one on arrival", "留 6 辆，回程车到场再退 1 辆"),
      text("Hold five and move 16 pallets overnight", "留 5 辆，另 16 托改走夜班"),
    ],
    finding: text(
      "The first 16 slots are at gate two. The second driver is still in the inbound queue.",
      "首批 16 个托位已经到二号门，第二位司机还在进场队列里。",
    ),
    arguments: [
      text(
        "We can cancel the sixth truck until 17:00. After that we pay for the full trip.",
        "第六辆车可以留到 17 点，过点取消也要付全程运费。",
      ),
      text(
        "The night run has 16 free slots. Those pallets would arrive one hour later but still inside the receiving window.",
        "夜班还有 16 个空位，到货会晚一小时，仍在收货窗口内。",
      ),
    ],
    check: text(
      "I’ll match the gate scans to the manifest before releasing any backup truck.",
      "我会先把门岗扫码记录与装运单对齐，再释放备用车。",
    ),
    steps: [
      text("Verify the first 16 slots", "核实首批 16 个托位"),
      text("Reserve the last 16 pallet positions", "锁定最后 16 个托位"),
      text("Match the gate log to the manifest", "核对门岗记录与装运单"),
    ],
    service: text("Dock 3 · Sixth truck reservation", "三号月台第六辆加急车"),
    vendor: "Northline Freight",
    amount: 920,
    terms: text(
      "One 16-pallet vehicle is available. Cancellation is free until 17:00, then the full trip is payable.",
      "承运商可留一辆 16 托车，17 点前免费取消，之后按全程计费。",
    ),
  },
  "construction-engineering": {
    title: text("BOQ-07 · West corner", "BOQ-07 西侧转角"),
    question: text(
      "40 m² remain unsigned after the joint survey. How should we verify the $3,400 claim?",
      "联测后还剩 40 平方米没签认。这 3,400 美元怎么核实？",
    ),
    options: [
      text("Bring a survey lift back today", "今天调回升降平台补测"),
      text("Measure after scaffold removal", "等拆架后复测，转下期申报"),
    ],
    finding: text(
      "The signed survey now covers 1,240 of 1,280 m². The last 40 m² are behind the west scaffold.",
      "联测签认量到了 1,240 平方米，申报的 1,280 平方米里还差西侧脚手架后的 40 平方米。",
    ),
    arguments: [
      text(
        "The survey team is still on site. A second lift can reach the corner before they leave.",
        "联测组还在现场，再调一台平台就能在他们离场前测完转角。",
      ),
      text(
        "The scaffold comes down in two days. We can certify the signed area now and avoid a second rental.",
        "两天后就拆架。先按已签量出证，剩下的可以省一次租赁费。",
      ),
    ],
    check: text(
      "I’ll exclude the west corner from the certificate until both parties sign the measurement sheet.",
      "双方在测量单上签字之前，我会把西侧转角单列在本期证书之外。",
    ),
    steps: [
      text("Mark the 40 m² on the elevation", "在立面图上标出 40 平方米"),
      text("Book the west corner survey", "预约西侧转角复测"),
      text("Attach the countersigned survey to BOQ-07", "将会签测量单附到 BOQ-07"),
    ],
    service: text("West corner · Additional lift hire", "西侧转角升降平台加租"),
    vendor: "Granite Access",
    amount: 540,
    terms: text(
      "One afternoon of lift hire includes the operator. No extension if the survey moves to the next certificate.",
      "报价含半天平台租赁及操作员费用，复测转下期则无需续租。",
    ),
  },
  "healthcare-clinic": {
    title: text("Gloves · Split delivery", "手套分批到货"),
    question: text(
      "Only 12 of 18 boxes cleared receipt. How do we cover the 12-box gap to 120?",
      "18 盒到货只验收了 12 盒，离 120 盒目标还差 12 盒。怎么补？",
    ),
    options: [
      text("Order two full cases now", "现在订 2 箱，共 20 盒"),
      text("Order one and verify the last six boxes", "先订 1 箱，追查剩下 6 盒"),
    ],
    finding: text(
      "We have 96 boxes plus 12 signed in. Six labels don’t match the packing slip and those boxes are still separate.",
      "原有 96 盒，已签收 12 盒。还有 6 盒标签与装箱单不符，已单独存放。",
    ),
    arguments: [
      text(
        "One case holds ten. Two cases would bring confirmed stock to 128 without counting the disputed boxes.",
        "每箱 10 盒。订两箱就有 128 盒，不用把存疑的 6 盒算进去。",
      ),
      text(
        "The supplier can send a corrected manifest before the second cutoff. If all six pass, one case brings us to 124.",
        "供应商能在第二次截单前补单。6 盒若全部验收通过，订一箱就有 124 盒。",
      ),
    ],
    check: text(
      "I’ll record only signed quantities and keep the six boxes out of available stock until verified.",
      "我只登记签收数量，6 盒待核品在验收前不计入可用库存。",
    ),
    steps: [
      text("Separate the six unmatched boxes", "分开存放 6 盒待核品"),
      text("Confirm the number of full cases", "确定整箱采购数量"),
      text("Reconcile the corrected packing slip", "核对更正后的装箱单"),
    ],
    service: text("Gloves · Second-case delivery", "手套第二箱加送服务"),
    vendor: "Willow Supply",
    amount: 86,
    terms: text(
      "The quote covers a separate delivery of the second case if the six boxes cannot be accepted before cutoff.",
      "若 6 盒待核品在截单前仍未通过验收，按此报价单独加送第二箱。",
    ),
  },
  "education-training": {
    title: text("Analytics · Lab timetable", "数据分析实验课调课"),
    question: text(
      "Two of the four transfers now clash with a required class. How do we seat all 54 learners?",
      "四位转班学员中有两位与必修课撞课，54 人怎么排？",
    ),
    options: [
      text("Extend the lab for two learners", "给两人加开晚间实验课"),
      text("Arrange two voluntary seat swaps", "征集两位同学自愿换班"),
    ],
    finding: text(
      "We have 50 places and two confirmed transfers. The other two learners cannot miss their required seminar.",
      "本班已有 50 个席位，两人确认转班，另外两人不能缺席必修研讨课。",
    ),
    arguments: [
      text(
        "The lab has two free stations at 18:00. A tutor could cover the same exercise that evening.",
        "18 点实验室有两台空机，安排助教就能在当晚完成同一份实验。",
      ),
      text(
        "Two students in the main group asked about switching. I can check both schedules before we add a class.",
        "原班有两位同学问过换班，我能在加课前先核实他们的课表。",
      ),
    ],
    check: text(
      "I’ll check that each learner appears once on the final roll and has an assigned workstation.",
      "我会按学号核对最终名单，每人只出现一次，并且都有对应工位。",
    ),
    steps: [
      text("Find timetable conflicts", "列出课表冲突"),
      text("Reserve two alternative places", "锁定两个替代席位"),
      text("Verify 54 distinct lab assignments", "复核 54 个实验课安排无重复"),
    ],
    service: text("Analytics · Evening tutoring session", "数据分析晚间助教服务"),
    vendor: "Elm Learning",
    amount: 180,
    terms: text(
      "The evening tutor will supervise two workstations and grade the same exercise. Cancel if both swaps are confirmed.",
      "晚间助教负责两个工位和同一份实验的评分。两人都换班成功即可取消。",
    ),
  },
  "simulated-company": {
    title: text("Globex · Seat reservation", "Globex 席位预留"),
    question: text(
      "Globex confirmed 250 seats and wants 50 on standby. How do we protect the November launch?",
      "Globex 确认了 250 席，另 50 席待定。11 月上线要预留多少？",
    ),
    options: [
      text("Reserve 250 and add seats on demand", "先备 250 席，签字后再扩容"),
      text("Reserve 300 and keep 50 inactive", "预留 300 席，冻结其中 50 席"),
    ],
    finding: text(
      "The new roster has 250 names. A second office may join on launch day, but its 50 seats are unsigned.",
      "最新名单有 250 人。第二个办公室可能当天加入，但另外 50 席还没签字。",
    ),
    arguments: [
      text(
        "The customer can wait one day for extra seats. I’d avoid paying to hold capacity we may never use.",
        "客户可以等一天再开通增购席位，我倾向于省下这笔可能用不上的预留费。",
      ),
      text(
        "Both offices have the same training slot. A hold lets us activate the extra seats as soon as the order lands.",
        "两个办公室共用一场培训。现在先留容量，签单后就能赶上同一场。",
      ),
    ],
    check: text(
      "I’ll keep the 50 optional seats off the invoice. A capacity hold is not a signed order.",
      "预留容量不代表客户已签约。我会把这 50 个可选席位排除在账单之外。",
    ),
    steps: [
      text("Check the 250-name roster", "核对 250 人开通名单"),
      text("Choose a capacity reservation", "确定席位预留方案"),
      text("Match activated seats to the signed order", "逐项核对已开通席位和签字订单"),
    ],
    service: text("Globex · Reserve capacity for 50 seats", "Globex 额外 50 席容量预留"),
    vendor: "Pine Compute",
    amount: 550,
    terms: text(
      "The supplier can hold 50 inactive seats for 48 hours. We pay the reservation fee even if Globex declines.",
      "供应商能为 50 个未启用席位保留 48 小时容量。即使 Globex 放弃增购，预留费也不退。",
    ),
  },
};
