import type { StarterPackId, StarterPackLocalizedText as Text } from "./starter-packs.ts";

const text = (en: string, zh: string): Text => ({ en, "zh-CN": zh });

interface Project {
  title: Text;
  update: Text;
  reply: Text;
  steps: [Text, Text, Text];
}

// A blocked handover and a successful trial give each team work at different stages beside its main decision.
interface Portfolio {
  inbox: Text;
  blocked: Project;
  trial: Project;
}

export const portfolios: Record<Exclude<StarterPackId, "blank">, Portfolio> = {
  "small-team": {
    inbox: text("Customer launch desk", "客户上线协作组"),
    blocked: {
      title: text("Atlas · Import rescue", "Atlas 历史数据迁移"),
      update: text(
        "We imported 980 of 1,000 contacts. The last 20 share an email address.",
        "一千条联系人导入了 980 条，剩下 20 条共用了邮箱。",
      ),
      reply: text(
        "Those are branches. Can we match on store number and keep both owners?",
        "那是不同分店。能按门店编号匹配，保留各自的负责人吗？",
      ),
      steps: [
        text("Run a test import", "试导历史联系人"),
        text("Match 20 branch records", "核对 20 条分店记录"),
        text("Reconcile all 1,000 contacts", "验收一千条联系人"),
      ],
    },
    trial: {
      title: text("Self-service setup guide", "自助开通指南"),
      update: text(
        "Eight of ten testers finished setup without calling us. Last week only three did.",
        "十位试用者里有八位独立完成开通，上周只有三位。",
      ),
      reply: text(
        "The two who called were on mobile. I recorded the missing step on a phone.",
        "打电话来的两位都在用手机。我把漏掉的手机操作录好了。",
      ),
      steps: [
        text("Map the first five minutes", "梳理开通前五分钟"),
        text("Watch ten test runs", "观察十次试用"),
        text("Publish the mobile walkthrough", "发布手机操作演示"),
      ],
    },
  },
  finance: {
    inbox: text("Reconciliation desk", "往来对账组"),
    blocked: {
      title: text("Riverside · Unapplied cash", "滨河商贸回款认领"),
      update: text(
        "The bank shows $42,000 from Riverside. The remittance covers only $36,000.",
        "滨河商贸到账 4.2 万美元，回款通知只列了 3.6 万。",
      ),
      reply: text(
        "The missing $6,000 matches a deposit. Can sales get the signed order before close?",
        "差额 6000 美元和一笔定金相符。销售能在结账前拿到签字订单吗？",
      ),
      steps: [
        text("Match the bank line", "匹配银行流水"),
        text("Obtain deposit evidence", "补齐定金凭据"),
        text("Clear the suspense balance", "清理暂挂余额"),
      ],
    },
    trial: {
      title: text("Close · Duplicate invoices", "月结重复票据筛查"),
      update: text(
        "We checked 320 invoices and flagged seven pairs. Five are reissued receipts.",
        "筛了 320 张票，命中七对，其中五对是重开发票。",
      ),
      reply: text(
        "I matched the two remaining pairs to the original claims. Both duplicates are on hold.",
        "余下两对找到了原报销单，重复申请都已暂停。",
      ),
      steps: [
        text("Load the expense register", "汇总报销台账"),
        text("Trace seven invoice pairs", "追溯七对票据"),
        text("Sign off the exception register", "签核异常清单"),
      ],
    },
  },
  manufacturing: {
    inbox: text("Quality and equipment desk", "质量与设备协同组"),
    blocked: {
      title: text("Line 2 · Spindle vibration", "二号线主轴振动排查"),
      update: text(
        "Vibration rose from 2.1 to 4.8 mm/s after the tool change. The line is on hold.",
        "换刀后振动速度从 2.1 升至 4.8 毫米/秒，二号线已暂停。",
      ),
      reply: text(
        "The spare spindle is here. Can maintenance bring the vibration log from the previous shift?",
        "备用主轴已到。设备组能把上一班的振动曲线一起带来吗？",
      ),
      steps: [
        text("Record the vibration spike", "记录振动峰值"),
        text("Compare both shifts with maintenance", "与设备组对比两班曲线"),
        text("Obtain restart clearance", "取得复机许可"),
      ],
    },
    trial: {
      title: text("Second supplier · Seal trial", "第二供应商密封圈试产"),
      update: text(
        "All 200 seals passed the leak test. We used the same fixture as the original supplier.",
        "200 件密封圈全部通过气密测试，工装和原供应商相同。",
      ),
      reply: text(
        "I marked the samples by cavity. The buyer needs the signed report before placing the pilot order.",
        "留样已按模腔编号。采购等签字报告下试单。",
      ),
      steps: [
        text("Qualify the test fixture", "确认测试工装"),
        text("Leak-test 200 samples", "完成 200 件气密测试"),
        text("Sign the pilot lot report", "签发试产报告"),
      ],
    },
  },
  engineering: {
    inbox: text("Release engineering", "发布保障组"),
    blocked: {
      title: text("Mobile · Offline sync", "移动端离线同步"),
      update: text(
        "Two of 50 offline edits appeared twice after the train left the tunnel.",
        "列车出隧道恢复网络后，50 次离线编辑中有两次重复写入。",
      ),
      reply: text(
        "Both edits retried before the first receipt arrived. Can we replay that timing on Android?",
        "两次重试都早于首次回执。能在安卓上按这个时序回放吗？",
      ),
      steps: [
        text("Capture the reconnect trace", "采集重连日志"),
        text("Reproduce the delayed receipt", "复现回执延迟"),
        text("Verify one write per edit", "验证每次编辑只写入一次"),
      ],
    },
    trial: {
      title: text("Build farm · Parallel tests", "构建集群并行测试"),
      update: text(
        "Splitting the suite cut the median build from 18 minutes to 11 across 40 runs.",
        "拆分用例后跑了 40 次，构建耗时中位数从 18 分钟降到 11 分钟。",
      ),
      reply: text(
        "All four workers stayed under the memory limit. I saved the slowest trace for review.",
        "四个执行器都没超内存上限，最慢那次的日志也留好了。",
      ),
      steps: [
        text("Balance test shards", "均衡测试分片"),
        text("Benchmark 40 builds", "对比 40 次构建"),
        text("Roll out the new build queue", "启用新构建队列"),
      ],
    },
  },
  "sales-support": {
    inbox: text("Customer escalations", "客户升级处理组"),
    blocked: {
      title: text("Harbor · Renewal at risk", "港湾科技续约挽回"),
      update: text(
        "Harbor wants to drop 40 seats. The usage report excludes both regional offices.",
        "港湾科技想减掉 40 个席位，现有使用报表漏了两个分部。",
      ),
      reply: text(
        "I found 31 active users there. Can we merge them before the buyer's call?",
        "分部有 31 位活跃用户。采购来电前能合并到报表吗？",
      ),
      steps: [
        text("Log the reduction request", "记录缩席诉求"),
        text("Reconcile regional usage", "核对分部用量"),
        text("Confirm the renewal count", "确认续约席位"),
      ],
    },
    trial: {
      title: text("Priority support pilot", "重点客户专线试点"),
      update: text(
        "We answered 18 of 20 priority tickets in 15 minutes, up from 12 last week.",
        "20 张重点工单有 18 张在 15 分钟内响应，上周是 12 张。",
      ),
      reply: text(
        "Both late tickets arrived at shift change. The evening team agreed to a ten-minute overlap.",
        "两张超时单都赶上交班，晚班同意提前十分钟接入。",
      ),
      steps: [
        text("Set up priority routing", "配置专线分流"),
        text("Review 20 first replies", "复盘 20 张工单首响"),
        text("Publish the overlap rota", "发布重叠值班表"),
      ],
    },
  },
  "hr-admin": {
    inbox: text("Employee services desk", "员工服务协作组"),
    blocked: {
      title: text("North wing · Desk moves", "北区工位搬迁"),
      update: text(
        "We have 36 movers and only 32 connected desks. Four ports are still offline.",
        "36 位同事要搬迁，目前只有 32 个工位联网，四个端口还没通。",
      ),
      reply: text(
        "Facilities can open the floor tomorrow. Can IT test the four ports before the move?",
        "物业明天能开门，信息部能赶在搬家前测完四个端口吗？",
      ),
      steps: [
        text("Map the seating plan", "核对座位图"),
        text("Retest four network ports", "复测四个网络端口"),
        text("Send the move schedule", "发送搬迁时间表"),
      ],
    },
    trial: {
      title: text("Manager mentoring cohort", "新经理导师计划"),
      update: text(
        "All 12 pairs met this month. Nine asked for a second round on giving feedback.",
        "12 对导师学员本月都见过面，九对希望加一场反馈练习。",
      ),
      reply: text(
        "Three mentors volunteered to host a role-play. I reserved the training room.",
        "三位导师愿意带情景演练，我订好了培训室。",
      ),
      steps: [
        text("Match 12 pairs", "完成 12 对匹配"),
        text("Collect first-session notes", "收齐首次交流记录"),
        text("Schedule feedback practice", "排定反馈演练场次"),
      ],
    },
  },
  "legal-procurement": {
    inbox: text("Vendor review desk", "供应商评审组"),
    blocked: {
      title: text("Orchard · Missing annex", "果园物流合同附件补录"),
      update: text(
        "The carrier quoted a two-hour response. The signed schedule still says four.",
        "承运商报价写了两小时响应，签字版附件仍是四小时。",
      ),
      reply: text(
        "The buyer found the revised schedule without a signature. Who can get a countersigned copy?",
        "采购找到了新版附件，但没有签字。谁能跟进双方签字件？",
      ),
      steps: [
        text("Compare service schedules", "比对服务附件"),
        text("Request a countersigned annex", "索取双方签字附件"),
        text("File the agreed response time", "归档响应时限约定"),
      ],
    },
    trial: {
      title: text("Packaging · Joint tender", "包装材料联合招标"),
      update: text(
        "Three bids now cover the same five specifications. The spread fell from 19% to 6%.",
        "三家报价已统一到五项规格，差幅从 19% 缩到 6%。",
      ),
      reply: text(
        "All three confirmed freight is included. I saved their replies with the comparison.",
        "三家都确认含运费，回复已和比价记录放在一起。",
      ),
      steps: [
        text("Align five specifications", "统一五项规格"),
        text("Verify delivered prices", "核实到厂价格"),
        text("Submit the shortlist", "提交入围名单"),
      ],
    },
  },
  "retail-ops": {
    inbox: text("Store operations desk", "门店运营协作组"),
    blocked: {
      title: text("South store · Return gap", "南店退货盘差"),
      update: text(
        "The register shows 18 returns. Only 15 units reached the stockroom.",
        "收银台登记了 18 件退货，后仓只收到 15 件。",
      ),
      reply: text(
        "Three exchanges used a display rack. Can the closing shift scan those tags?",
        "有三次换货经过展示架，晚班能补扫一下吊牌吗？",
      ),
      steps: [
        text("Count returned stock", "清点退货实物"),
        text("Trace three exchange tags", "追查三枚换货吊牌"),
        text("Close the return ledger", "结清退货台账"),
      ],
    },
    trial: {
      title: text("Riverside pop-up opening", "滨江快闪店开业"),
      update: text(
        "The soft opening drew 260 visitors. Moving checkout cut the queue to four minutes.",
        "试营业来了 260 人，收银台换位置后排队缩短到四分钟。",
      ),
      reply: text(
        "The new signs are up. I kept a second checkout free for the weekend rush.",
        "新指示牌已挂好，周末高峰还留了一个备用收银台。",
      ),
      steps: [
        text("Set up the pop-up floor", "完成快闪店陈列"),
        text("Time the checkout queue", "复测收银排队时间"),
        text("Confirm weekend staffing", "确认周末排班"),
      ],
    },
  },
  "consulting-agency": {
    inbox: text("Client delivery desk", "客户交付协作组"),
    blocked: {
      title: text("Lumen · Interview gaps", "流明集团访谈补采"),
      update: text(
        "We completed 16 of 20 interviews. All four missing voices are store managers.",
        "20 场访谈做完 16 场，缺的四位都是店长。",
      ),
      reply: text(
        "Two stores offered time before opening. Can we pair the interviewers and cover both?",
        "两家店能在开店前接受访谈。访谈员能分两组同时去吗？",
      ),
      steps: [
        text("Index 16 transcripts", "编目 16 份访谈记录"),
        text("Book four store managers", "补约四位店长"),
        text("Validate the field findings", "核实一线访谈结论"),
      ],
    },
    trial: {
      title: text("Summit · Pricing workshop", "山峰集团定价工作坊"),
      update: text(
        "Six teams tested three offers. Four picked the middle tier for the support hours.",
        "六组客户试了三种报价，四组为了服务时长选择中档。",
      ),
      reply: text(
        "I separated the other two responses. Both teams wanted shorter contracts.",
        "另外两组的反馈单独理好了，他们都想缩短合约期。",
      ),
      steps: [
        text("Build three offer cards", "制作三张报价卡"),
        text("Run six client sessions", "完成六组客户测试"),
        text("Present the pricing options", "汇报定价方案"),
      ],
    },
  },
  "marketing-brand": {
    inbox: text("Campaign studio", "品牌活动协作组"),
    blocked: {
      title: text("Summer film · Usage rights", "夏季短片素材授权"),
      update: text(
        "Three of the 12 shots are cleared for social only. They appear in the store cut.",
        "12 个镜头中有三个只获社媒授权，门店版也用到了。",
      ),
      reply: text(
        "I have alternate takes for two shots. Can the studio reshoot the close-up?",
        "两个镜头有备选素材，影棚能补拍剩下的特写吗？",
      ),
      steps: [
        text("Audit 12 footage licenses", "核查 12 个镜头授权"),
        text("Replace three restricted shots", "替换三个受限镜头"),
        text("Clear the store cut", "确认门店版可发布"),
      ],
    },
    trial: {
      title: text("Welcome email experiment", "欢迎邮件标题实验"),
      update: text(
        "Across 8,000 sends, the shorter subject lifted opens from 24% to 31%.",
        "共发送 8000 封邮件，短标题组的打开率从 24% 提升到 31%。",
      ),
      reply: text(
        "Unsubscribes held at 0.2% in both groups. I checked the mobile preview too.",
        "两组退订率都是 0.2%，手机预览也检查过了。",
      ),
      steps: [
        text("Split the subscriber list", "拆分订阅名单"),
        text("Compare open and opt-out rates", "比对打开率和退订率"),
        text("Update the welcome sequence", "更新欢迎邮件序列"),
      ],
    },
  },
  "logistics-supply": {
    inbox: text("Dispatch control", "运输调度协作组"),
    blocked: {
      title: text("Route 7 · Missing receipts", "七号线路回单追踪"),
      update: text(
        "Of 64 drops, five still lack a signed receipt. All five used the same vehicle.",
        "64 个配送点还差五张签收单，都在同一台车上。",
      ),
      reply: text(
        "The driver's scanner was offline. Can the depot check the upload queue before billing?",
        "司机的扫描枪离线过。结算前站点能查一下上传队列吗？",
      ),
      steps: [
        text("Match delivery stops", "匹配配送站点"),
        text("Recover five signatures", "补齐五张签收单"),
        text("Release the billing file", "交付结算清单"),
      ],
    },
    trial: {
      title: text("Zone B · Picking route", "B 区拣货动线优化"),
      update: text(
        "The new route cut walking distance from 820 to 610 metres per wave.",
        "新动线把每波拣货步行距离从 820 米缩到 610 米。",
      ),
      reply: text(
        "We checked 30 waves with no extra mispicks. Night shift wants the same shelf map.",
        "复盘了 30 波，错拣没有增加。夜班也想用这张货架图。",
      ),
      steps: [
        text("Map aisle crossings", "标出巷道交叉点"),
        text("Validate 30 waves", "复核 30 波拣货"),
        text("Hand over the night route", "交接夜班动线图"),
      ],
    },
  },
  "construction-engineering": {
    inbox: text("Site coordination", "现场协调组"),
    blocked: {
      title: text("Tower B · Ceiling clash", "B 座吊顶管线碰撞"),
      update: text(
        "The survey found a 60 mm overlap between the duct and cable tray on level six.",
        "六层实测发现风管和桥架重叠 60 毫米。",
      ),
      reply: text(
        "The ceiling crew is waiting. Can both trades mark the same section drawing?",
        "吊顶班组正在等，两家分包能在同一张剖面图上标注吗？",
      ),
      steps: [
        text("Measure the overlap", "实测碰撞范围"),
        text("Coordinate the section drawing", "会签管线剖面图"),
        text("Obtain design approval", "取得设计确认"),
      ],
    },
    trial: {
      title: text("Lobby · Stone mock-up", "大堂石材样板验收"),
      update: text(
        "The owner selected panel B after seeing all three samples under evening lighting.",
        "业主看了三块样板在夜间灯光下的效果，选了 B 板。",
      ),
      reply: text(
        "I sealed a reference piece with the supplier. The batch number is on the back.",
        "我和供应商一起封了实样，背面标了批次号。",
      ),
      steps: [
        text("Install three samples", "铺设三块样板"),
        text("Record the owner's selection", "记录业主选样"),
        text("Issue the finish schedule", "签发饰面材料表"),
      ],
    },
  },
  "healthcare-clinic": {
    inbox: text("Front desk operations", "门诊运营协作组"),
    blocked: {
      title: text("West wing · Room conflict", "西区诊室排班冲突"),
      update: text(
        "Two teams booked Room 5 for the same morning. Room 8 is closed for repairs.",
        "两个团队同一上午排到了五号诊室，八号诊室还在维修。",
      ),
      reply: text(
        "Room 3 is free after ten. Can reception confirm the revised slots before sending reminders?",
        "三号诊室十点后空闲。前台能在发送提醒前确认新时段吗？",
      ),
      steps: [
        text("Flag the double booking", "标记重叠排班"),
        text("Confirm the replacement room", "确认替换诊室"),
        text("Publish the revised rota", "发布调整后的排班"),
      ],
    },
    trial: {
      title: text("Reception · Wayfinding pilot", "门诊导视试点"),
      update: text(
        "Since we moved the signs, daily direction requests fell from 36 to 14.",
        "挪动导视牌后，每天到前台问路的人次从 36 降到 14。",
      ),
      reply: text(
        "Volunteers checked the lift exit too. The new large-print map is visible from both doors.",
        "志愿者也走了一遍电梯出口，两侧门都看得清大字版地图。",
      ),
      steps: [
        text("Map common wrong turns", "标记容易走错的路口"),
        text("Test the new signs", "验证新版导视"),
        text("Hand over the map to reception", "向前台交接导览图"),
      ],
    },
  },
  "education-training": {
    inbox: text("Teaching operations", "教学运营协作组"),
    blocked: {
      title: text("Spring cohort · Project reviews", "春季班结课答辩"),
      update: text(
        "We have 24 teams and 20 review slots. The last four teams share a mentor.",
        "24 支队伍只有 20 个答辩时段，剩下四队是同一位导师。",
      ),
      reply: text(
        "A second panel can start at two. Can we borrow a room with a projector?",
        "第二组评委两点可以开始。能借一间有投影的教室吗？",
      ),
      steps: [
        text("Count panel slots", "清点评委时段"),
        text("Reserve a second room", "预订第二间答辩室"),
        text("Notify all 24 teams", "通知全部 24 支队伍"),
      ],
    },
    trial: {
      title: text("Writing course · Peer feedback", "写作课同伴互评"),
      update: text(
        "All 32 drafts received two reviews. Students cited examples in 56 of the 64 comments.",
        "32 份初稿都收到了两条互评，64 条评语中有 56 条引用了具体例子。",
      ),
      reply: text(
        "I anonymized six examples. The tutors can use them in the next class.",
        "我给六条范例做了匿名处理，助教下节课可以用。",
      ),
      steps: [
        text("Pair the reviewers", "分配互评搭档"),
        text("Read 64 comments", "复核 64 条评语"),
        text("Share six teaching examples", "分享六条教学范例"),
      ],
    },
  },
  "simulated-company": {
    inbox: text("Enterprise customer desk", "大客户协作组"),
    blocked: {
      title: text("Meridian · Single sign-on rollout", "子午线集团单点登录上线"),
      update: text(
        "380 of 400 accounts are ready. The remaining 20 still use the old subsidiary domain.",
        "400 个账号已就绪 380 个，剩下 20 个还在用子公司的旧域名。",
      ),
      reply: text(
        "I split out the affected accounts. Can the directory team confirm the new addresses before launch?",
        "受影响的账号我单独列好了。上线前目录组能确认新地址吗？",
      ),
      steps: [
        text("Run the 400-account pilot", "完成 400 个账号试点"),
        text("Reconcile 20 addresses", "核对 20 个账号地址"),
        text("Confirm access for every office", "验收各分部登录情况"),
      ],
    },
    trial: {
      title: text("Beacon · Quarterly review", "灯塔科技季度回顾"),
      update: text(
        "Weekly adoption rose from 54% to 81% after the workshops. All three offices now run their own sessions.",
        "培训后周使用率从 54% 提升到 81%，三个分部都能自己开课了。",
      ),
      reply: text(
        "The customer agreed to share the training plan internally. I added the regional leads' notes.",
        "客户同意内部分享培训方案，我补上了各分部负责人的反馈。",
      ),
      steps: [
        text("Establish the adoption baseline", "确认使用率基线"),
        text("Review all three offices", "复盘三个分部"),
        text("Present the next-quarter plan", "汇报下季度计划"),
      ],
    },
  },
};
