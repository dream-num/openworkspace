export default {
  "office.author.agent": "{name}（AI）",
  "office.starter.pending":
    "編集者がテンプレートからファイルを作成しています。しばらくしてからもう一度お試しください。",
  "office.author.app": "{name}（アプリ）",
  "office.author.delegated": "{person}（{app} 経由、AI）",
  "office.covers.browser": "表紙サービスには Chromium ブラウザが必要です（`pnpm covers`）。",
  "office.covers.missing": "表紙サービスを利用できません。",
  "office.covers.page": "表紙サービスにはビルド済みのレンダリングページ（`pnpm build:render`）が必要です。",
  "office.covers.setup":
    "ファイルの表紙を有効にするには、WORKSPACE_COVERS_URL を設定するか `pnpm covers` を実行してください。",
  "office.generate.audioName": "{name}（音声）",
  "office.review.disabled": "組織で作業ツリーを利用できません。管理者が管理コンソールの「機能」で有効にできます。",
  "office.review.service":
    "このサーバーではドキュメントの作業ツリーを管理する共同編集サービスが動作していないため、エージェントの変更をレビュー用に別途保存できません。",
  "office.review.staleDiscardedBody":
    "エージェントの未統合の作業ツリーは {days, number} 日間確認されなかったため破棄されました。",
  "office.review.staleDiscardedTitle": "期限切れのエージェントの下書きを破棄しました",
  "office.review.staleReminderBody":
    "エージェントの作業ツリーが {days, number} 日を超えて保留されています。最新のドキュメントと再照合しました。",
  "office.review.staleReminderTitle": "未統合のエージェントの下書きがレビューを待っています",
  "office.refusal.file": "このファイルは存在しないか、あなたと共有されていません。",
  "office.refusal.worktree": "この作業ツリーはもう存在しないか、表示する権限がありません。",
  "office.refusal.worktreeHidden":
    "エージェントの作業ツリーを開けるのは、このドキュメントを編集できる人とレビュー担当者だけです。まだマージされていない変更が含まれています。",
  "office.review.staleWaiting": "{agent} の下書きは、{days, plural, other {# 日間}}確認を待っています。",
  "office.review.staleConflict":
    "{agent} の下書きは、ドキュメントに合わなくなりました。ほかの人が同じ箇所を変更しています。",
  "office.review.staleDiscardRule": "誰も確認しない場合、{days, plural, other {# 日}}で破棄されます。",
  "office.review.staleDiscarded":
    "{agent} の下書きは、{days, plural, other {# 日}}以内に確認されなかったため破棄されました。ドキュメントは変更されていません。",
  "office.review.openDraft": "下書きを確認",
};
