export default {
  "flows.missingStep": "此处未安装 {step}，或未向流程提供此步骤。",
  "flows.missingEvent": "此处未发布事件 {event}。",
  "flows.untitled": "未命名流程",
  "flows.timeout": "登录超时，请重新登录。",
  "flows.restart": "登录超时或无法读取登录信息，请在“设置 › 连接”中重新登录。",
  "automation.review.announcement":
    "是否以{service}的名义在{space}（{id}）向当前的 {count, number} 位成员发布以下公告？",
  "automation.notify.announcement": "有一条组织公告正在等待你审核",
  "automation.notify.review": "你的个人流程正在等待你审核",
  "automation.notify.answerKept": "{app} 已私下回复你",
  "automation.notify.answerKeptBody": "对话中部分成员可能无法查看此回复，因此已将其保存在任务页面中。",
  "automation.datasync.schemadrift": "流程因数据源结构变更已暂停",
  "automation.datasync.schemadriftBody": "流程“{flow}”因数据源列结构变化已暂停。请先检查并确认新结构，再恢复运行。",
  "automation.connector.poisoningDetected": "检测到 MCP 工具存在提示词注入风险（{connector}）",
  "automation.connector.poisoningDetectedBody":
    "{connector} 上的工具 {tools} 因命中提示词注入规则（{rules}）已被暂扣，等待管理员复核。",
  "automation.connector.poisoningAcknowledged": "已确认风险并允许受标记的 MCP 工具（{connector}）",
  "automation.connector.poisoningAcknowledgedBody":
    "管理员已确认提示词注入风险（{rules}）并允许 {connector} 上的工具 {tools}。",
  "automation.breaker.openedTitle": "外部连接熔断器已打开（{connection}）",
  "automation.breaker.openedBody":
    "连接 {connection} 在连续失败 {failures, number} 次后触发熔断，受影响的流程运行已暂挂，等待恢复。外部联系人（仅限人工联系）：{contact}。",
  "automation.breaker.openedNoContact":
    "连接 {connection} 在连续失败 {failures, number} 次后触发熔断，受影响的流程运行已暂挂，等待恢复。",
  "automation.refusal.privateOnly": "你的组织只允许流程和智能体使用自有服务器上的服务，而“{name}”不在其中。",
  "automation.refusal.region": "未向“{name}”发送任何内容。{reason}",
  "automation.refusal.ownServers": "你的组织不允许成员添加或更改自己的 MCP 服务器。",
  "automation.refusal.webhooksDepartment": "此部门已关闭传入 Webhook。",
  "automation.refusal.webhooksOrganization": "你的组织已关闭传入 Webhook。",
  "automation.refusal.webhooksFix": "请管理员为你的组织或部门开启传入 Webhook。",
  "automation.refusal.privateData": "未向“{name}”发送任何内容。你的组织只在自有服务器上保存以下数据：{kinds}。",
  "automation.data.kind":
    "{kind, select, messages {消息} documents {文档} recordings {录音录像} typed {输入给助手的文字} files {文件} other {{kind}}}",
  "automation.refusal.personalWriteForbidden": "你的组织不允许个人连接向工作区外写入数据。未通过“{name}”发送任何内容。",
  "automation.refusal.personalWriteApproval": "每次通过“{name}”向工作区外发送数据，都需要你批准。",
  "automation.refusal.personalWriteEnded": "未通过“{name}”发送任何内容。相应的批准请求已被拒绝或已失效。",
  "automation.request.personalWrite.title": "要通过“{name}”发送数据吗？",
  "automation.request.personalWrite.message": "你的个人连接“{name}”将把数据发送到工作区外的 {address}。",
};
