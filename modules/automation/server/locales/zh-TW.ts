export default {
  "automation.breaker.openedBody":
    "{connection} 連續失敗 {failures, number} 次後觸發斷路器。受影響的流程會暫停執行，直到連線復原。外部聯絡人（僅限手動聯絡）：{contact}。",
  "automation.breaker.openedNoContact":
    "{connection} 連續失敗 {failures, number} 次後觸發斷路器。受影響的流程會暫停執行，直到連線復原。",
  "automation.breaker.openedTitle": "外部連線已觸發斷路器（{connection}）",
  "automation.connector.poisoningAcknowledged": "已確認風險並核准標記的 MCP 工具（{connector}）",
  "automation.connector.poisoningAcknowledgedBody":
    "管理員已確認提示注入風險（{rules}），並允許使用 {connector} 上的工具 {tools}。",
  "automation.connector.poisoningDetected": "偵測到 MCP 工具有提示注入風險（{connector}）",
  "automation.connector.poisoningDetectedBody":
    "{connector} 上的工具 {tools} 符合提示注入規則（{rules}），已暫停使用，等待審查。",
  "automation.datasync.schemadrift": "來源結構已變更，流程已暫停",
  "automation.datasync.schemadriftBody": "來源結構已變更，因此已暫停「{flow}」。請先檢查並確認新結構，再繼續執行。",
  "automation.notify.announcement": "你所屬機構的公告正等待你審核",
  "automation.notify.answerKept": "{app} 已私下回覆你",
  "automation.notify.answerKeptBody": "對話中可能有人無法查看這則回覆，因此回覆已儲存在工作頁面。",
  "automation.notify.review": "你的個人流程正等待你審核",
  "automation.review.announcement":
    "要以 {service} 的名義在 {space}（{id}）向目前的 {count, plural, other {# 位成員}}發布公告嗎？",
  "flows.missingEvent": "這裡未發布事件 {event}。",
  "flows.missingStep": "這裡未安裝 {step}，或未提供給流程使用。",
  "flows.restart": "登入逾時或無法讀取登入資訊。請在「設定 › 連線」中重新登入。",
  "flows.timeout": "登入逾時，請重新登入。",
  "flows.untitled": "未命名工作流程",
  "automation.refusal.privateOnly": "你的機構只允許流程和代理程式使用自有設備上的服務，而「{name}」不在其中。",
  "automation.refusal.region": "未傳送任何內容到「{name}」。{reason}",
  "automation.refusal.ownServers": "你的機構不允許成員新增或變更自己的 MCP 伺服器。",
  "automation.refusal.webhooksDepartment": "此部門已關閉傳入 Webhook。",
  "automation.refusal.webhooksOrganization": "你的機構已關閉傳入 Webhook。",
  "automation.refusal.webhooksFix": "請管理員為你的機構或部門開啟傳入 Webhook。",
  "automation.refusal.privateData": "未傳送任何內容到「{name}」。你的機構只在自有伺服器上保存以下資料：{kinds}。",
  "automation.data.kind":
    "{kind, select, messages {訊息} documents {文件} recordings {錄音錄影} typed {輸入給助理的文字} files {檔案} other {{kind}}}",
  "automation.refusal.personalWriteForbidden":
    "你的機構不允許個人連線將資料寫入工作區外部。未透過「{name}」傳送任何內容。",
  "automation.refusal.personalWriteApproval": "每次透過「{name}」將資料傳送到工作區外部，都需要你核准。",
  "automation.refusal.personalWriteEnded": "未透過「{name}」傳送任何內容。該核准要求已被拒絕或已失效。",
  "automation.request.personalWrite.title": "要透過「{name}」傳送資料嗎？",
  "automation.request.personalWrite.message": "你的個人連線「{name}」將把資料傳送到工作區外部的 {address}。",
};
