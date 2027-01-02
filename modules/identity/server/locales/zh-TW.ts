export default {
  "identity.mail.activate": "啟用你的 Open Workspace 帳戶",
  "identity.mail.instructions":
    "你的機構已為你建立 Open Workspace 帳戶（{email}）。\n\n請在 {hours} 小時內開啟這個一次性啟用連結：\n{link}\n\n你也可以開啟 {origin}，選取「啟用新帳戶」，輸入電子郵件地址和以下一次性啟用碼：\n{code}\n\n如果你不清楚收到這封郵件的原因，請聯絡機構管理員。",
  "identity.mail.recover": "重新取得 Open Workspace 帳戶的存取權",
  "identity.mail.link":
    "有人要求恢復 {email} 的 Open Workspace 帳戶存取權。如果是你本人，請在 {minutes} 分鐘內開啟以下連結。此連結只能使用一次：\n{link}\n\n如果不是你本人，請忽略這封郵件，帳戶不會有任何變更。",
  "identity.shared.forbidden": "你沒有管理這個共用助理的權限。",
  "identity.shared.missing": "無法使用這個共用助理。",
  "identity.shared.invalid": "請選擇這個機構中帳戶有效的內部成員。",
  "identity.shared.conflict": "你開啟這個服務帳戶後，有人變更了帳戶。請重新載入以查看變更。",
  "identity.shared.handover": "將這位成員改為訪客或從機構移除前，請先移轉其服務帳戶。",
  "identity.shared.input": "請輸入名稱和用途，或一次只變更一項管理設定。",
  "identity.shared.unavailable": "無法管理共用助理。",
  "identity.shared.inactive": "啟用這個助理前，請指定帳戶有效的負責人。",
  "identity.platform.revoked": "{platform} 上「{installation}」的機器人權杖已撤銷，該即時通訊整合已停用。",
  "identity.platformSchedule.summary": "每週報告，{start}–{end}。新增檔案：{added}。變更檔案：{changed}。",
  "identity.platformSchedule.quiet": "每週報告，{start}–{end}。目前仍在這裡的檔案在該週都沒有新增或變更。",
  "identity.platformSchedule.more": "另有 {count} 個",
  "identity.platformSchedule.stillPresent": "這份報告列出該週新增或變更且目前仍在這裡的檔案。",
  "identity.platformSchedule.refused": "報告帳戶無權存取每週報告。",
  "identity.platformLink.invitation":
    "請登入 Open Workspace，確認兩個帳戶並連結你的即時通訊帳戶，然後重新傳送訊息。{url}",
  "identity.platformLink.privateRefused":
    "機器人無法傳送私人訊息來連結你的帳戶。請允許機器人傳送私人訊息（在 Teams 中，請為自己新增其應用程式），然後再次提及它。",
  "identity.platformLink.privateRefused.googlechat":
    "應用程式無法傳送私人訊息來連結你的帳戶。請先傳送私人訊息給該應用程式，然後再提及它。",
  "identity.platformLink.privateRefused.dingtalk":
    "機器人無法傳送私人訊息來連結你的帳戶。請管理員確認你能使用 DingTalk 應用程式，然後再次提及機器人。",
  "identity.platformLink.privateRefused.wecom":
    "應用程式無法傳送私人訊息來連結你的帳戶。請管理員確認你在 WeCom 應用程式的可見範圍內，然後再次提及該應用程式。",
  "identity.platformAgent.defaultName": "你的工作區智慧助理",
  "identity.platformAgent.queued": "{agent} 已加入佇列。",
  "identity.platformAgent.running": "{agent} 正在處理。",
  "identity.platformAgent.waiting": "{agent} 正在等你於 Open Workspace 中輸入資訊。{url}",
  "identity.platformAgent.done": "{agent} 已完成任務。",
  "identity.platformAgent.failed": "{agent} 無法完成任務。",
  "identity.platformAgent.cancelled":
    "{named, select, yes {已取消交給 {agent} 的任務。} other {已取消你的工作區智慧助理任務。}}",
  "identity.platformAgent.replyEnded": "這次回覆的授權已失效。請再次提及機器人以授權新任務。",
  "identity.platformAgent.no_model": "目前無法使用 {agent}。",
  "identity.platformAgent.private": "{agent} 已私下回覆。",
  "identity.platformAgent.privateAnswer":
    "{answer}\n\n{named, select, yes {只有你看得到 {agent} 的這則回覆。} other {只有你看得到這則回覆。}}若要在對話中發布，請開啟 {url}",
  "identity.platformTarget.test": "這是來自 Open Workspace 的測試訊息。工作區傳送給 {target} 的訊息會送達這裡。",
};
