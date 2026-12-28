export default {
  "automation.breaker.openedBody":
    "{connection} で {failures, number} 回連続して失敗し、サーキットブレーカーが作動しました。復旧するまで対象のフローの実行を保留します。外部連絡先（手動連絡のみ）：{contact}。",
  "automation.breaker.openedNoContact":
    "{connection} で {failures, number} 回連続して失敗し、サーキットブレーカーが作動しました。復旧するまで対象のフローの実行を保留します。",
  "automation.breaker.openedTitle": "外部接続のサーキットブレーカーが作動しました（{connection}）",
  "automation.connector.poisoningAcknowledged": "リスク確認後に報告対象の MCP ツールを承認（{connector}）",
  "automation.connector.poisoningAcknowledgedBody":
    "管理者がプロンプトインジェクションの検出結果（{rules}）を確認し、{connector} のツール {tools} を許可しました。",
  "automation.connector.poisoningDetected": "MCP ツールでプロンプトインジェクションのリスクを検出（{connector}）",
  "automation.connector.poisoningDetectedBody":
    "プロンプトインジェクションのパターン（{rules}）が検出されたため、{connector} のツール {tools} を審査が終わるまで保留しました。",
  "automation.datasync.schemadrift": "スキーマの変更によりフローを一時停止しました",
  "automation.datasync.schemadriftBody":
    "ソースのスキーマが変更されたため「{flow}」を一時停止しました。再開前に新しいスキーマを確認し、承認してください。",
  "automation.notify.announcement": "組織のお知らせがあなたの確認を待っています",
  "automation.notify.answerKept": "{app} から非公開の返信が届きました",
  "automation.notify.answerKeptBody":
    "会話の参加者の中にこの回答を閲覧できない人がいる可能性があるため、タスクのページに保存しました。",
  "automation.notify.review": "個人用フローがあなたの確認を待っています",
  "automation.review.announcement":
    "{service} として {space}（{id}）の現在のメンバー {count, number} 人に投稿しますか？",
  "flows.missingEvent": "ここではイベント {event} が公開されていません。",
  "flows.missingStep": "ここでは {step} が未インストールか、フローで利用できません。",
  "flows.restart":
    "ログインがタイムアウトしたか、ログイン情報を読み取れません。［設定］›［接続］からやり直してください。",
  "flows.timeout": "ログインがタイムアウトしました。もう一度ログインしてください。",
  "flows.untitled": "無題のフロー",
  "automation.refusal.privateOnly":
    "組織の設定により、フローとエージェントが使えるのは自社のマシン上のサービスだけです。{name} はそれに含まれていません。",
  "automation.refusal.region": "{name} には何も送信されていません。{reason}",
  "automation.refusal.ownServers": "組織の設定により、個人の MCP サーバーを追加または変更することはできません。",
  "automation.refusal.webhooksDepartment": "この部門では受信 Webhook がオフになっています。",
  "automation.refusal.webhooksOrganization": "組織では受信 Webhook がオフになっています。",
  "automation.refusal.webhooksFix": "組織または部門で受信 Webhook をオンにするよう、管理者に依頼してください。",
  "automation.refusal.privateData":
    "{name} には何も送信されていません。組織は次のデータを自社のサーバーに保持しています：{kinds}。",
  "automation.data.kind":
    "{kind, select, messages {メッセージ} documents {ドキュメント} recordings {録音・録画} typed {アシスタントに入力した文章} files {ファイル} other {{kind}}}",
  "automation.refusal.personalWriteForbidden":
    "組織は、個人用接続によるワークスペース外への書き込みを許可していません。「{name}」では何も送信されていません。",
  "automation.refusal.personalWriteApproval":
    "「{name}」でワークスペース外にデータを送信するには、毎回あなたの承認が必要です。",
  "automation.refusal.personalWriteEnded":
    "「{name}」では何も送信されていません。承認リクエストは却下されたか、すでに無効です。",
  "automation.request.personalWrite.title": "「{name}」でデータを送信しますか？",
  "automation.request.personalWrite.message":
    "個人用接続「{name}」が、ワークスペース外の {address} にデータを送信します。",
};
