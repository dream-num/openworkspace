export default {
  "office.author.agent": "{name}（AI）",
  "office.starter.pending": "編輯者必須先從範本完成建立此檔案，請稍後再試。",
  "office.author.app": "{name}（應用程式）",
  "office.author.delegated": "{person}（透過 {app}，AI）",
  "office.covers.browser": "封面服務需要 Chromium 瀏覽器（`pnpm covers`）。",
  "office.covers.missing": "目前無法使用封面服務。",
  "office.covers.page": "封面服務需要建置好的算繪頁面（`pnpm build:render`）。",
  "office.covers.setup": "請設定 WORKSPACE_COVERS_URL 或執行 `pnpm covers` 以啟用檔案封面。",
  "office.generate.audioName": "{name}（音訊）",
  "office.review.disabled": "貴機構未提供工作樹。管理員可在管理控制台的「功能」中啟用。",
  "office.review.service":
    "此伺服器未執行協作服務（該服務負責保存文件工作樹），因此無法單獨保存代理程式的變更以供檢閱。",
  "office.review.staleDiscardedBody": "代理程式尚未合併的工作樹已超過 {days, number} 天未獲確認，已自動捨棄。",
  "office.review.staleDiscardedTitle": "已捨棄過期的代理程式草稿",
  "office.review.staleReminderBody": "代理程式的工作樹已等候超過 {days, number} 天，系統已重新比對最新文件。",
  "office.review.staleReminderTitle": "尚未合併的代理程式草稿等待檢閱",
  "office.refusal.file": "找不到此檔案，或未與你共用。",
  "office.refusal.worktree": "此工作樹已不存在，或你無權查看。",
  "office.refusal.worktreeHidden":
    "只有可以編輯這份文件的人及其審閱者才能開啟代理程式的工作樹。其中包含尚未合併的變更。",
  "office.review.staleWaiting": "{agent} 的草稿已等候確認 {days, plural, other {# 天}}。",
  "office.review.staleConflict": "{agent} 的草稿與文件不再相符：其他人修改了同一處內容。",
  "office.review.staleDiscardRule": "如果無人確認，此草稿將在 {days, plural, other {# 天}} 後捨棄。",
  "office.review.staleDiscarded":
    "{agent} 的草稿因超過 {days, plural, other {# 天}} 無人確認，已遭捨棄。文件並未變更。",
  "office.review.openDraft": "檢閱草稿",
};
