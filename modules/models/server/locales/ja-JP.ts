export default {
  "models.learning.proposal.accept": "承認",
  "models.learning.proposal.enable": "承認して有効化",
  "models.learning.proposal.decline": "辞退",
  "models.learning.proposal.weekly":
    "毎週 {weekday} 09:00（{zone}）での実行を提案します。有効化する前に作業提案画面で時刻を変更できます。「承認して有効化」を選ぶと設定した時刻が適用され、「承認」を選ぶとフローに無効な下書きとして保存されます。「辞退」を選ぶとフローは作成されません。",
  "models.learning.proposal.weeklyTime": "毎週{weekday} {time}（{zone}）",
  "models.learning.proposal.saveDraft": "下書きを保存",
  "models.learning.proposal.enableWeekly": "毎週実行する",
  "models.learning.proposal.varying":
    "実行時刻が一定ではありません。下書きを保存するか、時刻を選んで有効にしてください。",
  "models.learning.proposal.manual":
    "プレビューでは変更は行われません。手動実行ごとに 1 件の申請を送信し、承認者と CC 宛先に通知します。最終判断は人が行います。\n{paths}",
  "models.learning.proposal.preview": "実行プレビュー",
  "models.learning.proposal.saved": "保存したフローを開く",
  "models.learning.proposal.inactive": "無効のまま保存しました。フローで手順と実行予定を確認してください。",
  "models.learning.proposal.active": "フローを有効にしました。フローで開始条件と手順を確認できます。",
  "models.learning.proposal.route": "{count} 件の申請から学習した承認経路を確認",
  "models.learning.proposal.pair": "手動スキル、スケジュール、または両方を選択してください。それぞれ承認が必要です。",
  "models.connect.key":
    "プロバイダがキーを拒否しました（401）。何も保存されていません。API キーを確認して、もう一度お試しください。",
  "models.connect.denied":
    "プロバイダがアクセスを拒否しました（403）。何も保存されていません。このキーでモデルを使用する権限があるか確認してください。",
  "models.connect.limit":
    "プロバイダがリクエストの頻度を制限しています（429）。何も保存されていません。しばらくしてからもう一度お試しください。",
  "models.connect.status":
    "プロバイダが HTTP {status} を返しました。何も保存されていません。API アドレスとモデルへのアクセス権を確認してください。",
  "models.connect.failed":
    "モデルへの接続を確認できませんでした。何も保存されていません。API アドレスとネットワークを確認して、もう一度お試しください。",
  "models.connect.noChat":
    "{provider} にはチャットモデルがありませんでした。何も保存されていません。別のプロバイダを選択するか、接続を手動で追加してください。",
  "models.connect.noAnswer":
    "{model} からの応答が空でした。何も保存されていません。別のプロバイダを試すか、接続を手動で追加してください。",
  "models.feature.allOff": "「{name}」のすべての用途が無効になっています。",
  "models.feature.changed": "おすすめの内容が変わりました。利用可能な AI 機能をもう一度確認してください。",
  "models.feature.noModel":
    "「{name}」に対応するモデルが選択されていません。管理者が「管理コンソール › アプリ › AI モデルとポリシー › 機能」で選択できます。",
  "models.feature.off":
    "組織で「{name}」が無効になっています。管理者は「管理コンソール › アプリ › AI モデルとポリシー › 機能」で有効にできます。",
  "models.feature.queues":
    "このサーバーはキューを実行していません（WORKSPACE_WORKER がオフです）。モデルはキューから呼び出されます。",
  "models.feature.withheld":
    "この環境では「{name}」は提供されていません。管理者が {setting} から {id} を削除すると利用できます。",
  "models.learning.erasure.notify.body":
    "提供者から学習データの削除依頼がありました。該当データはエクスポート済みの {count, plural, other {# 件}}のリリース（{releases}）に含まれています。今後のリリースからは除外されますが、外部で学習済みのモデルは再学習が必要です。",
  "models.learning.erasure.notify.title": "学習データの削除がエクスポート済みデータセットのリリースに影響します",
  "models.learning.proposal.flow.body":
    "{count, number} 週連続で{weekday}に「{label}」を実行しています。「自分の学習データ」で提案を確認して承認すると、定期実行フローの下書きを作成できます。",
  "models.learning.proposal.flow.friday": "金曜日",
  "models.learning.proposal.flow.monday": "月曜日",
  "models.learning.proposal.flow.saturday": "土曜日",
  "models.learning.proposal.flow.sunday": "日曜日",
  "models.learning.proposal.flow.thursday": "木曜日",
  "models.learning.proposal.flow.title": "毎週{weekday}に行っている「{label}」をフローにしますか？",
  "models.learning.proposal.flow.tuesday": "火曜日",
  "models.learning.proposal.flow.wednesday": "水曜日",
  "models.member.denied": "個人用モデルにアクセスできません。組織のポリシーを確認するか、設定を開き直してください。",
  "models.member.failed": "個人用モデルの検証または接続に失敗しました。キーとモデルを確認してください。",
  "models.provider.degraded.body":
    "{use} のモデルプロバイダを現在利用できません。通常のルールは AI モデルを使わずに引き続き実行されます。",
  "models.provider.degraded.title": "AI モデルを利用できないため、ルールのみのモードに切り替えました",
  "models.provider.limited.body":
    "{use} で使うモデルにプロバイダのレート制限（429）が適用されています。しばらくしてからもう一度お試しください。ルールに基づく処理は引き続き実行されます。",
  "models.provider.limited.title": "AI モデルの利用が一時的に制限されています",
  "models.release.guardrail.breach.body":
    "プロセスまたはアラートの基準を超えたため、部門への展開を一括でロールバックしました。詳細は AI リリース履歴をご確認ください。",
  "models.release.guardrail.breach.title": "P0：AI リリース {release} が自動的にロールバックされました",
  "models.refusal.choice": "{model} は選択できなくなりました。別のモデルを選んでください。",
  "models.refusal.evaluateFirst": "昇格する前に、このモデルを評価してください。",
  "models.refusal.tidy": "組織では、音声入力の文章整形が有効になっていません。",
  "models.learning.proposal.open": "自分の学習データを開く",
  "models.learning.erasure.open": "学習データを開く",
  "models.release.open": "AI リリースを開く",
  "models.provider.open": "AI の接続を開く",
  "models.release.guardrail.breach.share":
    "{measure, select, firstPassYield {初回合格率} overdueShare {期限超過率} discardRate {破棄率} cardConfirmRate {カード確認率} escalationRate {P0 エスカレーション率} detailOpenRate {詳細表示率} badFeedbackRate {低評価率} other {{measure}}}{scope, select, process { · {process}} other {}}：{value, number, ::percent .#}（上限・下限 {limit, number, ::percent .#}）",
  "models.release.guardrail.breach.number":
    "{measure, select, cycleTime {サイクル時間（分）} costPerCase {ケースあたりの費用（USD）} satisfaction {満足度スコア} throughput {1 人・週あたりのケース数} p0Alerts {1 人 1 日あたりの P0 アラート数} timeToDecision {決定までの時間（分）} other {{measure}}}{scope, select, process { · {process}} other {}}：{value, number}（上限・下限 {limit, number}）",
  "models.refusal.replayBudget":
    "この再現実行の費用は約 {cost} で、今月の再現実行予算の残りは {left} です。管理者が予算を引き上げることができます。",
};
