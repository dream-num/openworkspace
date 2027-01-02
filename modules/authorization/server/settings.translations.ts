import zhCN from "./settings.zh-CN.ts";

export default {
  "zh-CN": zhCN,
  "zh-TW": {
    "authorization.audienceCandidates": {
      label: "每則公開回答檢查的來源數",
      description: "代理程式在通話或聊天室回答時，逐一檢查所有在場者讀取權限的來源數上限。超出的來源不會使用。",
    },
    "authorization.audiencePeople": {
      label: "逐一檢查權限的人數上限",
      description: "通話或聊天室超過此人數時，因無法確認所有人都有讀取權限，代理程式不會使用任何來源。",
    },
    "authorization.audienceSeconds": {
      label: "公開回答檢查結果的可重複使用秒數",
      description:
        "每次回答都會重新確認通話或聊天室的在場成員。沒有人加入或離開時，檢查結果最多可重複使用 5 秒；權限撤銷最遲會在此時間結束後生效。",
    },
    "authorization.minimum.collaborators_invite": {
      label: "新增使用者的最低角色",
      description: "檔案管理者允許新增使用者時可指定的最低角色。檔案設定低於此門檻時，仍採用此角色。",
      options: { viewer: "檢視者", commenter: "加註者", editor: "編輯者", manager: "管理員" },
    },
    "authorization.minimum.collaborators_view": {
      label: "查看存取權名單的最低角色",
      description: "檔案管理者允許查看存取權名單時可指定的最低角色。檔案設定低於此門檻時，仍採用此角色。",
      options: { viewer: "檢視者", commenter: "加註者", editor: "編輯者", manager: "管理員" },
    },
    "authorization.minimum.comment": {
      label: "新增留言的最低角色",
      description: "檔案管理者允許新增留言時可指定的最低角色。檔案設定低於此門檻時，仍採用此角色。",
      options: { viewer: "檢視者", commenter: "加註者", editor: "編輯者", manager: "管理員" },
    },
    "authorization.minimum.copy": {
      label: "複製內容的最低角色",
      description: "檔案管理者允許複製內容時可指定的最低角色。檔案設定低於此門檻時，仍採用此角色。",
      options: { viewer: "檢視者", commenter: "加註者", editor: "編輯者", manager: "管理員" },
    },
    "authorization.minimum.download": {
      label: "下載檔案的最低角色",
      description: "允許下載檔案的最低角色，同時適用下載、列印、匯出和建立副本的統一限制。",
      options: { viewer: "檢視者", commenter: "加註者", editor: "編輯者", manager: "管理員" },
    },
    "authorization.minimum.export": {
      label: "匯出檔案的最低角色",
      description: "允許匯出檔案的最低角色，同時適用下載、列印、匯出和建立副本的統一限制。",
      options: { viewer: "檢視者", commenter: "加註者", editor: "編輯者", manager: "管理員" },
    },
    "authorization.minimum.print": {
      label: "列印的最低角色",
      description: "允許列印檔案的最低角色，同時適用下載、列印、匯出和建立副本的統一限制。",
      options: { viewer: "檢視者", commenter: "加註者", editor: "編輯者", manager: "管理員" },
    },
    "authorization.minimum.duplicate": {
      label: "建立副本的最低角色",
      description: "允許建立檔案副本的最低角色，同時適用下載、列印、匯出和建立副本的統一限制。",
      options: { viewer: "檢視者", commenter: "加註者", editor: "編輯者", manager: "管理員" },
    },
    "authorization.minimum.take_out": {
      label: "下載、列印、匯出和建立副本的最低角色",
      description: "檔案管理者允許下載、列印、匯出和建立副本時可指定的最低角色。檔案設定低於此門檻時，仍採用此角色。",
      options: { viewer: "檢視者", commenter: "加註者", editor: "編輯者", manager: "管理員" },
    },
    "authorization.shareWithMembers": {
      label: "與整個組織共用",
      description: "是否可以一次與組織所有成員共用檔案。一律不包含訪客。",
    },
  },
  "zh-HK": {
    "authorization.audienceCandidates": {
      label: "每次公開回覆檢查的來源數目",
      description: "代理程式在通話或聊天室回覆時，逐一檢查所有在場者讀取權限的來源數目上限。超出的來源不會使用。",
    },
    "authorization.audiencePeople": {
      label: "逐一檢查權限的人數上限",
      description: "通話或聊天室超過此人數時，因無法確認所有人都有讀取權限，代理程式不會使用任何來源。",
    },
    "authorization.audienceSeconds": {
      label: "公開回覆檢查結果的可重用秒數",
      description:
        "每次回覆均會重新確認通話或聊天室的成員。沒有人加入或離開時，最多可重用檢查結果 5 秒。撤銷權限最遲會在此期限屆滿時反映。",
    },
    "authorization.minimum.collaborators_invite": {
      label: "新增用戶的最低角色",
      description: "檔案管理員允許新增用戶時可指定的最低角色。檔案設定低於此門檻時，仍採用此角色。",
      options: { viewer: "檢視者", commenter: "加註者", editor: "編輯者", manager: "管理員" },
    },
    "authorization.minimum.collaborators_view": {
      label: "查看存取權名單的最低角色",
      description: "檔案管理員允許查看存取權名單時可指定的最低角色。檔案設定低於此門檻時，仍採用此角色。",
      options: { viewer: "檢視者", commenter: "加註者", editor: "編輯者", manager: "管理員" },
    },
    "authorization.minimum.comment": {
      label: "新增評論的最低角色",
      description: "檔案管理員允許新增評論時可指定的最低角色。檔案設定低於此門檻時，仍採用此角色。",
      options: { viewer: "檢視者", commenter: "加註者", editor: "編輯者", manager: "管理員" },
    },
    "authorization.minimum.copy": {
      label: "複製內容的最低角色",
      description: "檔案管理員允許複製內容時可指定的最低角色。檔案設定低於此門檻時，仍採用此角色。",
      options: { viewer: "檢視者", commenter: "加註者", editor: "編輯者", manager: "管理員" },
    },
    "authorization.minimum.download": {
      label: "下載檔案的最低角色",
      description: "允許下載檔案的最低角色，同時受「下載、列印、匯出和建立副本」的統一限制。",
      options: { viewer: "檢視者", commenter: "加註者", editor: "編輯者", manager: "管理員" },
    },
    "authorization.minimum.export": {
      label: "匯出檔案的最低角色",
      description: "允許匯出檔案的最低角色，同時受「下載、列印、匯出和建立副本」的統一限制。",
      options: { viewer: "檢視者", commenter: "加註者", editor: "編輯者", manager: "管理員" },
    },
    "authorization.minimum.print": {
      label: "列印的最低角色",
      description: "允許列印檔案的最低角色，同時受「下載、列印、匯出和建立副本」的統一限制。",
      options: { viewer: "檢視者", commenter: "加註者", editor: "編輯者", manager: "管理員" },
    },
    "authorization.minimum.duplicate": {
      label: "建立副本的最低角色",
      description: "允許建立檔案副本的最低角色，同時受「下載、列印、匯出和建立副本」的統一限制。",
      options: { viewer: "檢視者", commenter: "加註者", editor: "編輯者", manager: "管理員" },
    },
    "authorization.minimum.take_out": {
      label: "下載、列印、匯出和建立副本的最低角色",
      description: "檔案管理員允許下載、列印、匯出和建立副本時可指定的最低角色。檔案設定低於此門檻時，仍採用此角色。",
      options: { viewer: "檢視者", commenter: "加註者", editor: "編輯者", manager: "管理員" },
    },
    "authorization.shareWithMembers": {
      label: "與整個機構共用",
      description: "是否可一次過與機構所有成員共用檔案。一律不包括訪客。",
    },
  },
  "ja-JP": {
    "authorization.audienceCandidates": {
      label: "共有する回答ごとに確認する情報源の数",
      description:
        "通話やスペースでエージェントが回答する際、参加者全員の閲覧権限を確認する情報源の上限です。上限を超える情報源は使用されません。",
    },
    "authorization.audiencePeople": {
      label: "一人ずつ権限を確認する人数の上限",
      description:
        "通話やスペースの参加者がこの人数を超えると、全員の閲覧権限を確認できないため、エージェントは情報源を一切使用しません。",
    },
    "authorization.audienceSeconds": {
      label: "共有回答の確認結果を再利用する秒数",
      description:
        "回答のたびに通話やスペースの参加者を確認します。出入りがなければ確認結果を最長 5 秒間再利用します。権限の取り消しは遅くともこの時間内に反映されます。",
    },
    "authorization.minimum.collaborators_invite": {
      label: "ユーザーの追加に必要な最低ロール",
      description:
        "ファイル管理者がユーザーの追加に指定できる最低ロールです。これより低い設定のファイルにもこの下限が適用されます。",
      options: { viewer: "閲覧者", commenter: "閲覧者（コメント可）", editor: "編集者", manager: "管理者" },
    },
    "authorization.minimum.collaborators_view": {
      label: "アクセス権を持つユーザーの確認に必要な最低ロール",
      description:
        "ファイル管理者がアクセス権を持つユーザーの確認に指定できる最低ロールです。これより低い設定のファイルにもこの下限が適用されます。",
      options: { viewer: "閲覧者", commenter: "閲覧者（コメント可）", editor: "編集者", manager: "管理者" },
    },
    "authorization.minimum.comment": {
      label: "コメントの追加に必要な最低ロール",
      description:
        "ファイル管理者がコメントの追加に指定できる最低ロールです。これより低い設定のファイルにもこの下限が適用されます。",
      options: { viewer: "閲覧者", commenter: "閲覧者（コメント可）", editor: "編集者", manager: "管理者" },
    },
    "authorization.minimum.copy": {
      label: "コンテンツのコピーに必要な最低ロール",
      description:
        "ファイル管理者がコンテンツのコピーに指定できる最低ロールです。これより低い設定のファイルにもこの下限が適用されます。",
      options: { viewer: "閲覧者", commenter: "閲覧者（コメント可）", editor: "編集者", manager: "管理者" },
    },
    "authorization.minimum.download": {
      label: "ダウンロードに必要な最低ロール",
      description:
        "ファイルのダウンロードを許可する最低ロールです。ダウンロード、印刷、エクスポート、コピーの作成に関する共通の制限も適用されます。",
      options: { viewer: "閲覧者", commenter: "閲覧者（コメント可）", editor: "編集者", manager: "管理者" },
    },
    "authorization.minimum.export": {
      label: "エクスポートに必要な最低ロール",
      description:
        "ファイルのエクスポートを許可する最低ロールです。ダウンロード、印刷、エクスポート、コピーの作成に関する共通の制限も適用されます。",
      options: { viewer: "閲覧者", commenter: "閲覧者（コメント可）", editor: "編集者", manager: "管理者" },
    },
    "authorization.minimum.print": {
      label: "印刷に必要な最低ロール",
      description:
        "ファイルの印刷を許可する最低ロールです。ダウンロード、印刷、エクスポート、コピーの作成に関する共通の制限も適用されます。",
      options: { viewer: "閲覧者", commenter: "閲覧者（コメント可）", editor: "編集者", manager: "管理者" },
    },
    "authorization.minimum.duplicate": {
      label: "コピーの作成に必要な最低ロール",
      description:
        "ファイルのコピーの作成を許可する最低ロールです。ダウンロード、印刷、エクスポート、コピーの作成に関する共通の制限も適用されます。",
      options: { viewer: "閲覧者", commenter: "閲覧者（コメント可）", editor: "編集者", manager: "管理者" },
    },
    "authorization.minimum.take_out": {
      label: "ダウンロード、印刷、エクスポート、コピーの作成に必要な最低ロール",
      description:
        "ファイル管理者がダウンロード、印刷、エクスポート、コピーの作成に指定できる最低ロールです。これより低い設定のファイルにもこの下限が適用されます。",
      options: { viewer: "閲覧者", commenter: "閲覧者（コメント可）", editor: "編集者", manager: "管理者" },
    },
    "authorization.shareWithMembers": {
      label: "組織全体との共有",
      description: "ファイルを組織の全メンバーと一括共有できるかどうかを指定します。ゲストは常に対象外です。",
    },
  },
  "ko-KR": {
    "authorization.audienceCandidates": {
      label: "공유 답변당 확인할 출처 수",
      description:
        "통화나 스페이스에서 에이전트가 답변할 때 모든 참여자의 읽기 권한을 확인할 최대 출처 수입니다. 한도를 넘는 출처는 사용하지 않습니다.",
    },
    "authorization.audiencePeople": {
      label: "개별 권한 확인 최대 인원",
      description:
        "통화나 스페이스의 인원이 이 수를 넘으면 모두의 읽기 권한을 확인할 수 없으므로 에이전트가 어떤 출처도 사용하지 않습니다.",
    },
    "authorization.audienceSeconds": {
      label: "공유 답변 확인 결과 재사용 시간(초)",
      description:
        "답변마다 통화나 스페이스 참여자를 다시 확인합니다. 참여나 퇴장이 없으면 확인 결과를 최대 5초간 재사용합니다. 취소된 권한은 늦어도 이 시간 안에 반영됩니다.",
    },
    "authorization.minimum.collaborators_invite": {
      label: "사용자 추가에 필요한 최소 역할",
      description:
        "파일 관리자가 사용자 추가에 허용할 수 있는 최소 역할입니다. 더 낮게 설정된 파일에도 이 기준이 적용됩니다.",
      options: { viewer: "뷰어", commenter: "댓글 작성자", editor: "편집자", manager: "관리자" },
    },
    "authorization.minimum.collaborators_view": {
      label: "액세스 권한 보유자 확인에 필요한 최소 역할",
      description:
        "파일 관리자가 액세스 권한 보유자 확인에 허용할 수 있는 최소 역할입니다. 더 낮게 설정된 파일에도 이 기준이 적용됩니다.",
      options: { viewer: "뷰어", commenter: "댓글 작성자", editor: "편집자", manager: "관리자" },
    },
    "authorization.minimum.comment": {
      label: "댓글 작성에 필요한 최소 역할",
      description:
        "파일 관리자가 댓글 작성에 허용할 수 있는 최소 역할입니다. 더 낮게 설정된 파일에도 이 기준이 적용됩니다.",
      options: { viewer: "뷰어", commenter: "댓글 작성자", editor: "편집자", manager: "관리자" },
    },
    "authorization.minimum.copy": {
      label: "콘텐츠 복사에 필요한 최소 역할",
      description:
        "파일 관리자가 콘텐츠 복사에 허용할 수 있는 최소 역할입니다. 더 낮게 설정된 파일에도 이 기준이 적용됩니다.",
      options: { viewer: "뷰어", commenter: "댓글 작성자", editor: "편집자", manager: "관리자" },
    },
    "authorization.minimum.download": {
      label: "다운로드에 필요한 최소 역할",
      description:
        "파일 다운로드를 허용하는 최소 역할이며, 다운로드·인쇄·내보내기·사본 만들기 통합 제한의 적용을 받습니다.",
      options: { viewer: "뷰어", commenter: "댓글 작성자", editor: "편집자", manager: "관리자" },
    },
    "authorization.minimum.export": {
      label: "내보내기에 필요한 최소 역할",
      description:
        "파일 내보내기를 허용하는 최소 역할이며, 다운로드·인쇄·내보내기·사본 만들기 통합 제한의 적용을 받습니다.",
      options: { viewer: "뷰어", commenter: "댓글 작성자", editor: "편집자", manager: "관리자" },
    },
    "authorization.minimum.print": {
      label: "인쇄에 필요한 최소 역할",
      description: "인쇄를 허용하는 최소 역할이며, 다운로드·인쇄·내보내기·사본 만들기 통합 제한의 적용을 받습니다.",
      options: { viewer: "뷰어", commenter: "댓글 작성자", editor: "편집자", manager: "관리자" },
    },
    "authorization.minimum.duplicate": {
      label: "사본 만들기에 필요한 최소 역할",
      description:
        "파일 사본 만들기를 허용하는 최소 역할이며, 다운로드·인쇄·내보내기·사본 만들기 통합 제한의 적용을 받습니다.",
      options: { viewer: "뷰어", commenter: "댓글 작성자", editor: "편집자", manager: "관리자" },
    },
    "authorization.minimum.take_out": {
      label: "다운로드, 인쇄, 내보내기 및 사본 만들기에 필요한 최소 역할",
      description:
        "파일 관리자가 다운로드, 인쇄, 내보내기 및 사본 만들기에 허용할 수 있는 최소 역할입니다. 더 낮게 설정된 파일에도 이 기준이 적용됩니다.",
      options: { viewer: "뷰어", commenter: "댓글 작성자", editor: "편집자", manager: "관리자" },
    },
    "authorization.shareWithMembers": {
      label: "조직 전체와 공유",
      description: "조직의 모든 구성원과 한 번에 파일을 공유할 수 있는지 지정합니다. 게스트는 항상 제외됩니다.",
    },
  },
  "fr-FR": {
    "authorization.audienceCandidates": {
      label: "Sources vérifiées par réponse partagée",
      description:
        "Nombre maximal de sources dont l’agent vérifie l’accès pour chaque participant avant de répondre dans un appel ou un espace. Les autres sont écartées.",
    },
    "authorization.audiencePeople": {
      label: "Nombre maximal de personnes vérifiées individuellement",
      description:
        "Au-delà de cet effectif dans un appel ou un espace, l’agent ne peut garantir que tous ont accès aux sources et n’en utilise aucune.",
    },
    "authorization.audienceSeconds": {
      label: "Réutilisation du contrôle des réponses partagées (secondes)",
      description:
        "La présence est vérifiée à chaque réponse. Sans arrivée ni départ dans l’appel ou l’espace, le résultat est réutilisé au plus 5 secondes. Un retrait d’accès est détecté au plus tard à l’issue de ce délai.",
    },
    "authorization.minimum.collaborators_invite": {
      label: "Rôle minimal pour ajouter des personnes",
      description:
        "Rôle minimal que les gestionnaires du fichier peuvent autoriser pour ajouter des personnes. Ce seuil s’applique aussi aux fichiers dont le réglage est inférieur.",
      options: { viewer: "Lecteur", commenter: "Commentateur", editor: "Éditeur", manager: "Gestionnaire" },
    },
    "authorization.minimum.collaborators_view": {
      label: "Rôle minimal pour voir qui a accès au fichier",
      description:
        "Rôle minimal que les gestionnaires du fichier peuvent autoriser pour voir qui a accès au fichier. Ce seuil s’applique aussi aux fichiers dont le réglage est inférieur.",
      options: { viewer: "Lecteur", commenter: "Commentateur", editor: "Éditeur", manager: "Gestionnaire" },
    },
    "authorization.minimum.comment": {
      label: "Rôle minimal pour commenter",
      description:
        "Rôle minimal que les gestionnaires du fichier peuvent autoriser pour commenter. Ce seuil s’applique aussi aux fichiers dont le réglage est inférieur.",
      options: { viewer: "Lecteur", commenter: "Commentateur", editor: "Éditeur", manager: "Gestionnaire" },
    },
    "authorization.minimum.copy": {
      label: "Rôle minimal pour copier le contenu",
      description:
        "Rôle minimal que les gestionnaires du fichier peuvent autoriser pour copier le contenu. Ce seuil s’applique aussi aux fichiers dont le réglage est inférieur.",
      options: { viewer: "Lecteur", commenter: "Commentateur", editor: "Éditeur", manager: "Gestionnaire" },
    },
    "authorization.minimum.download": {
      label: "Rôle minimal pour télécharger",
      description:
        "Rôle minimal requis pour télécharger des fichiers, également soumis au seuil unifié pour le téléchargement, l’impression, l’exportation et la création de copies.",
      options: { viewer: "Lecteur", commenter: "Commentateur", editor: "Éditeur", manager: "Gestionnaire" },
    },
    "authorization.minimum.export": {
      label: "Rôle minimal pour exporter",
      description:
        "Rôle minimal requis pour exporter des fichiers, également soumis au seuil unifié pour le téléchargement, l’impression, l’exportation et la création de copies.",
      options: { viewer: "Lecteur", commenter: "Commentateur", editor: "Éditeur", manager: "Gestionnaire" },
    },
    "authorization.minimum.print": {
      label: "Rôle minimal pour imprimer",
      description:
        "Rôle minimal requis pour imprimer des fichiers, également soumis au seuil unifié pour le téléchargement, l’impression, l’exportation et la création de copies.",
      options: { viewer: "Lecteur", commenter: "Commentateur", editor: "Éditeur", manager: "Gestionnaire" },
    },
    "authorization.minimum.duplicate": {
      label: "Rôle minimal pour créer des copies",
      description:
        "Rôle minimal requis pour créer des copies de fichiers, également soumis au seuil unifié pour le téléchargement, l’impression, l’exportation et la création de copies.",
      options: { viewer: "Lecteur", commenter: "Commentateur", editor: "Éditeur", manager: "Gestionnaire" },
    },
    "authorization.minimum.take_out": {
      label: "Rôle minimal pour télécharger, imprimer, exporter ou créer des copies",
      description:
        "Rôle minimal que les gestionnaires du fichier peuvent autoriser pour télécharger, imprimer, exporter ou créer des copies. Ce seuil s’applique aussi aux fichiers dont le réglage est inférieur.",
      options: { viewer: "Lecteur", commenter: "Commentateur", editor: "Éditeur", manager: "Gestionnaire" },
    },
    "authorization.shareWithMembers": {
      label: "Partage avec toute l’organisation",
      description:
        "Autoriser le partage d’un fichier avec tous les membres de l’organisation à la fois. Les invités sont toujours exclus.",
    },
  },
  "de-DE": {
    "authorization.audienceCandidates": {
      label: "Geprüfte Quellen pro öffentlicher Antwort",
      description:
        "Maximale Zahl der Quellen, für die der Agent vor einer Antwort in einem Anruf oder Chatraum den Zugriff aller Anwesenden prüft. Weitere Quellen bleiben ungenutzt.",
    },
    "authorization.audiencePeople": {
      label: "Höchstzahl einzeln geprüfter Personen",
      description:
        "Bei mehr Personen im Anruf oder Chatraum nutzt der Agent keine Quellen, da sich der Lesezugriff aller Anwesenden nicht bestätigen lässt.",
    },
    "authorization.audienceSeconds": {
      label: "Gültigkeit der Zugriffsprüfung in Sekunden",
      description:
        "Die Teilnehmer eines Anrufs oder Chatraums werden bei jeder Antwort neu ermittelt. Bleibt die Gruppe gleich, kann das Prüfergebnis bis zu 5 Sekunden lang wiederverwendet werden. Spätestens danach greift ein Zugriffsentzug.",
    },
    "authorization.minimum.collaborators_invite": {
      label: "Mindestrolle – Personen hinzufügen",
      description:
        "Mindestrolle, der Dateiverwalter das Hinzufügen von Personen erlauben dürfen. Bei niedrigeren Dateieinstellungen gilt dieser Wert.",
      options: { viewer: "Betrachter", commenter: "Kommentator", editor: "Bearbeiter", manager: "Verwalter" },
    },
    "authorization.minimum.collaborators_view": {
      label: "Mindestrolle – Zugriffsberechtigte anzeigen",
      description:
        "Mindestrolle, der Dateiverwalter das Anzeigen Zugriffsberechtigter erlauben dürfen. Bei niedrigeren Dateieinstellungen gilt dieser Wert.",
      options: { viewer: "Betrachter", commenter: "Kommentator", editor: "Bearbeiter", manager: "Verwalter" },
    },
    "authorization.minimum.comment": {
      label: "Mindestrolle – Kommentieren",
      description:
        "Mindestrolle, der Dateiverwalter das Kommentieren erlauben dürfen. Bei niedrigeren Dateieinstellungen gilt dieser Wert.",
      options: { viewer: "Betrachter", commenter: "Kommentator", editor: "Bearbeiter", manager: "Verwalter" },
    },
    "authorization.minimum.copy": {
      label: "Mindestrolle – Inhalte kopieren",
      description:
        "Mindestrolle, der Dateiverwalter das Kopieren von Inhalten erlauben dürfen. Bei niedrigeren Dateieinstellungen gilt dieser Wert.",
      options: { viewer: "Betrachter", commenter: "Kommentator", editor: "Bearbeiter", manager: "Verwalter" },
    },
    "authorization.minimum.download": {
      label: "Mindestrolle – Herunterladen",
      description:
        "Mindestrolle für das Herunterladen von Dateien; unterliegt zugleich der gemeinsamen Beschränkung für Herunterladen, Drucken, Exportieren und Erstellen von Kopien.",
      options: { viewer: "Betrachter", commenter: "Kommentator", editor: "Bearbeiter", manager: "Verwalter" },
    },
    "authorization.minimum.export": {
      label: "Mindestrolle – Exportieren",
      description:
        "Mindestrolle für das Exportieren von Dateien; unterliegt zugleich der gemeinsamen Beschränkung für Herunterladen, Drucken, Exportieren und Erstellen von Kopien.",
      options: { viewer: "Betrachter", commenter: "Kommentator", editor: "Bearbeiter", manager: "Verwalter" },
    },
    "authorization.minimum.print": {
      label: "Mindestrolle – Drucken",
      description:
        "Mindestrolle für das Drucken; unterliegt zugleich der gemeinsamen Beschränkung für Herunterladen, Drucken, Exportieren und Erstellen von Kopien.",
      options: { viewer: "Betrachter", commenter: "Kommentator", editor: "Bearbeiter", manager: "Verwalter" },
    },
    "authorization.minimum.duplicate": {
      label: "Mindestrolle – Erstellen von Kopien",
      description:
        "Mindestrolle für das Erstellen von Dateikopien; unterliegt zugleich der gemeinsamen Beschränkung für Herunterladen, Drucken, Exportieren und Erstellen von Kopien.",
      options: { viewer: "Betrachter", commenter: "Kommentator", editor: "Bearbeiter", manager: "Verwalter" },
    },
    "authorization.minimum.take_out": {
      label: "Mindestrolle – Herunterladen, Drucken, Exportieren und Erstellen von Kopien",
      description:
        "Mindestrolle, der Dateiverwalter das Herunterladen, Drucken, Exportieren und Erstellen von Kopien erlauben dürfen. Bei niedrigeren Dateieinstellungen gilt dieser Wert.",
      options: { viewer: "Betrachter", commenter: "Kommentator", editor: "Bearbeiter", manager: "Verwalter" },
    },
    "authorization.shareWithMembers": {
      label: "Freigabe für die gesamte Organisation",
      description:
        "Legt fest, ob eine Datei gleichzeitig für alle Mitglieder der Organisation freigegeben werden darf. Gäste sind immer ausgenommen.",
    },
  },
  "es-ES": {
    "authorization.audienceCandidates": {
      label: "Fuentes verificadas por respuesta compartida",
      description:
        "Máximo de fuentes cuyo acceso comprueba el agente para todos los presentes al responder en una llamada o espacio. Las demás se descartan.",
    },
    "authorization.audiencePeople": {
      label: "Máximo de personas verificadas individualmente",
      description:
        "Si hay más personas en la llamada o el espacio, el agente no usa fuentes porque no puede confirmar que todos puedan leerlas.",
    },
    "authorization.audienceSeconds": {
      label: "Segundos de reutilización de la comprobación de acceso",
      description:
        "Los participantes se comprueban en cada respuesta. Si nadie entra ni sale de la llamada o del espacio, el resultado se reutiliza hasta 5 segundos. Un acceso revocado se detecta como máximo al vencer ese plazo.",
    },
    "authorization.minimum.collaborators_invite": {
      label: "Rol mínimo para añadir personas",
      description:
        "Rol mínimo que los administradores de un archivo pueden permitir para añadir personas. Se aplica aunque el archivo permita un rol inferior.",
      options: { viewer: "Lector", commenter: "Comentador", editor: "Editor", manager: "Administrador" },
    },
    "authorization.minimum.collaborators_view": {
      label: "Rol mínimo para ver quién tiene acceso",
      description:
        "Rol mínimo que los administradores de un archivo pueden permitir para ver quién tiene acceso. Se aplica aunque el archivo permita un rol inferior.",
      options: { viewer: "Lector", commenter: "Comentador", editor: "Editor", manager: "Administrador" },
    },
    "authorization.minimum.comment": {
      label: "Rol mínimo para comentar",
      description:
        "Rol mínimo que los administradores de un archivo pueden permitir para comentar. Se aplica aunque el archivo permita un rol inferior.",
      options: { viewer: "Lector", commenter: "Comentador", editor: "Editor", manager: "Administrador" },
    },
    "authorization.minimum.copy": {
      label: "Rol mínimo para copiar contenido",
      description:
        "Rol mínimo que los administradores de un archivo pueden permitir para copiar contenido. Se aplica aunque el archivo permita un rol inferior.",
      options: { viewer: "Lector", commenter: "Comentador", editor: "Editor", manager: "Administrador" },
    },
    "authorization.minimum.download": {
      label: "Rol mínimo para descargar",
      description:
        "Rol mínimo para descargar archivos; también está sujeto al límite común de descarga, impresión, exportación y creación de copias.",
      options: { viewer: "Lector", commenter: "Comentador", editor: "Editor", manager: "Administrador" },
    },
    "authorization.minimum.export": {
      label: "Rol mínimo para exportar",
      description:
        "Rol mínimo para exportar archivos; también está sujeto al límite común de descarga, impresión, exportación y creación de copias.",
      options: { viewer: "Lector", commenter: "Comentador", editor: "Editor", manager: "Administrador" },
    },
    "authorization.minimum.print": {
      label: "Rol mínimo para imprimir",
      description:
        "Rol mínimo para imprimir archivos; también está sujeto al límite común de descarga, impresión, exportación y creación de copias.",
      options: { viewer: "Lector", commenter: "Comentador", editor: "Editor", manager: "Administrador" },
    },
    "authorization.minimum.duplicate": {
      label: "Rol mínimo para crear copias",
      description:
        "Rol mínimo para crear copias de archivos; también está sujeto al límite común de descarga, impresión, exportación y creación de copias.",
      options: { viewer: "Lector", commenter: "Comentador", editor: "Editor", manager: "Administrador" },
    },
    "authorization.minimum.take_out": {
      label: "Rol mínimo para descargar, imprimir, exportar y crear copias",
      description:
        "Rol mínimo que los administradores de un archivo pueden permitir para descargar, imprimir, exportar y crear copias. Se aplica aunque el archivo permita un rol inferior.",
      options: { viewer: "Lector", commenter: "Comentador", editor: "Editor", manager: "Administrador" },
    },
    "authorization.shareWithMembers": {
      label: "Compartir con toda la organización",
      description: "Permite compartir un archivo con todos los miembros a la vez. Nunca incluye a los invitados.",
    },
  },
  "ca-ES": {
    "authorization.audienceCandidates": {
      label: "Fonts comprovades per resposta compartida",
      description:
        "Màxim de fonts de les quals l’agent comprova l’accés de tots els presents en respondre en una trucada o una sala de xat. Les altres es descarten.",
    },
    "authorization.audiencePeople": {
      label: "Màxim de persones comprovades individualment",
      description:
        "Si hi ha més persones a la trucada o a la sala de xat, l’agent no hi fa servir cap font perquè no pot confirmar que tothom hi tingui accés.",
    },
    "authorization.audienceSeconds": {
      label: "Segons de reutilització de la comprovació d’accés",
      description:
        "Es comproven els participants a cada resposta. Si ningú entra ni surt de la trucada o de la sala de xat, el resultat es reutilitza fins a 5 segons. Els accessos revocats s’apliquen com a màxim al cap d’aquest temps.",
    },
    "authorization.minimum.collaborators_invite": {
      label: "Rol mínim per afegir persones",
      description:
        "Rol mínim que els gestors del fitxer poden permetre per afegir persones. S’aplica també quan el fitxer exigeix un rol inferior.",
      options: { viewer: "Lector", commenter: "Comentador", editor: "Editor", manager: "Gestor" },
    },
    "authorization.minimum.collaborators_view": {
      label: "Rol mínim per veure qui hi té accés",
      description:
        "Rol mínim que els gestors del fitxer poden permetre per veure qui hi té accés. S’aplica també quan el fitxer exigeix un rol inferior.",
      options: { viewer: "Lector", commenter: "Comentador", editor: "Editor", manager: "Gestor" },
    },
    "authorization.minimum.comment": {
      label: "Rol mínim per comentar",
      description:
        "Rol mínim que els gestors del fitxer poden permetre per comentar. S’aplica també quan el fitxer exigeix un rol inferior.",
      options: { viewer: "Lector", commenter: "Comentador", editor: "Editor", manager: "Gestor" },
    },
    "authorization.minimum.copy": {
      label: "Rol mínim per copiar contingut",
      description:
        "Rol mínim que els gestors del fitxer poden permetre per copiar contingut. S’aplica també quan el fitxer exigeix un rol inferior.",
      options: { viewer: "Lector", commenter: "Comentador", editor: "Editor", manager: "Gestor" },
    },
    "authorization.minimum.download": {
      label: "Rol mínim per baixar",
      description:
        "Rol mínim permès per baixar fitxers; també queda subjecte al límit conjunt de baixar, imprimir, exportar i fer còpies.",
      options: { viewer: "Lector", commenter: "Comentador", editor: "Editor", manager: "Gestor" },
    },
    "authorization.minimum.export": {
      label: "Rol mínim per exportar",
      description:
        "Rol mínim permès per exportar fitxers; també queda subjecte al límit conjunt de baixar, imprimir, exportar i fer còpies.",
      options: { viewer: "Lector", commenter: "Comentador", editor: "Editor", manager: "Gestor" },
    },
    "authorization.minimum.print": {
      label: "Rol mínim per imprimir",
      description:
        "Rol mínim permès per imprimir fitxers; també queda subjecte al límit conjunt de baixar, imprimir, exportar i fer còpies.",
      options: { viewer: "Lector", commenter: "Comentador", editor: "Editor", manager: "Gestor" },
    },
    "authorization.minimum.duplicate": {
      label: "Rol mínim per fer còpies",
      description:
        "Rol mínim permès per fer còpies de fitxers; també queda subjecte al límit conjunt de baixar, imprimir, exportar i fer còpies.",
      options: { viewer: "Lector", commenter: "Comentador", editor: "Editor", manager: "Gestor" },
    },
    "authorization.minimum.take_out": {
      label: "Rol mínim per baixar, imprimir, exportar i fer còpies",
      description:
        "Rol mínim que els gestors del fitxer poden permetre per baixar, imprimir, exportar i fer còpies. S’aplica també quan el fitxer exigeix un rol inferior.",
      options: { viewer: "Lector", commenter: "Comentador", editor: "Editor", manager: "Gestor" },
    },
    "authorization.shareWithMembers": {
      label: "Compartir amb tota l’organització",
      description: "Permet compartir un fitxer amb tots els membres alhora. Mai no inclou els convidats.",
    },
  },
  "it-IT": {
    "authorization.audienceCandidates": {
      label: "Fonti verificate per risposta condivisa",
      description:
        "Numero massimo di fonti di cui l’agente verifica l’accesso per tutti i presenti prima di rispondere in una chiamata o in uno spazio. Le altre vengono escluse.",
    },
    "authorization.audiencePeople": {
      label: "Numero massimo di persone verificate singolarmente",
      description:
        "Se nella chiamata o nello spazio ci sono più persone di questo limite, l’agente non usa alcuna fonte perché non può verificare che tutti possano leggerle.",
    },
    "authorization.audienceSeconds": {
      label: "Durata del controllo di accesso in secondi",
      description:
        "I presenti vengono verificati a ogni risposta. Se nessuno entra o esce dalla chiamata o dallo spazio, il risultato si riutilizza per un massimo di 5 secondi. Le revoche vengono rilevate entro tale termine.",
    },
    "authorization.minimum.collaborators_invite": {
      label: "Ruolo minimo per aggiungere persone",
      description:
        "Ruolo minimo che i gestori di un file possono consentire per aggiungere persone. Vale anche se il file prevede un ruolo inferiore.",
      options: { viewer: "Visualizzatore", commenter: "Commentatore", editor: "Editor", manager: "Gestore" },
    },
    "authorization.minimum.collaborators_view": {
      label: "Ruolo minimo per vedere chi ha accesso",
      description:
        "Ruolo minimo che i gestori di un file possono consentire per vedere chi ha accesso. Vale anche se il file prevede un ruolo inferiore.",
      options: { viewer: "Visualizzatore", commenter: "Commentatore", editor: "Editor", manager: "Gestore" },
    },
    "authorization.minimum.comment": {
      label: "Ruolo minimo per commentare",
      description:
        "Ruolo minimo che i gestori di un file possono consentire per commentare. Vale anche se il file prevede un ruolo inferiore.",
      options: { viewer: "Visualizzatore", commenter: "Commentatore", editor: "Editor", manager: "Gestore" },
    },
    "authorization.minimum.copy": {
      label: "Ruolo minimo per copiare contenuti",
      description:
        "Ruolo minimo che i gestori di un file possono consentire per copiare contenuti. Vale anche se il file prevede un ruolo inferiore.",
      options: { viewer: "Visualizzatore", commenter: "Commentatore", editor: "Editor", manager: "Gestore" },
    },
    "authorization.minimum.download": {
      label: "Ruolo minimo per scaricare",
      description:
        "Ruolo minimo che i gestori di un file possono consentire per scaricare. Vale anche se il file prevede un ruolo inferiore.",
      options: { viewer: "Visualizzatore", commenter: "Commentatore", editor: "Editor", manager: "Gestore" },
    },
    "authorization.minimum.export": {
      label: "Ruolo minimo per esportare",
      description:
        "Ruolo minimo che i gestori di un file possono consentire per esportare. Vale anche se il file prevede un ruolo inferiore.",
      options: { viewer: "Visualizzatore", commenter: "Commentatore", editor: "Editor", manager: "Gestore" },
    },
    "authorization.minimum.print": {
      label: "Ruolo minimo per stampare",
      description:
        "Ruolo minimo che i gestori di un file possono consentire per stampare. Vale anche se il file prevede un ruolo inferiore.",
      options: { viewer: "Visualizzatore", commenter: "Commentatore", editor: "Editor", manager: "Gestore" },
    },
    "authorization.minimum.duplicate": {
      label: "Ruolo minimo per creare copie",
      description:
        "Ruolo minimo che i gestori di un file possono consentire per creare copie. Vale anche se il file prevede un ruolo inferiore.",
      options: { viewer: "Visualizzatore", commenter: "Commentatore", editor: "Editor", manager: "Gestore" },
    },
    "authorization.minimum.take_out": {
      label: "Ruolo minimo per scaricare, stampare, esportare e creare copie",
      description:
        "Ruolo minimo che i gestori di un file possono consentire per scaricare, stampare, esportare e creare copie. Vale anche se il file prevede un ruolo inferiore.",
      options: { viewer: "Visualizzatore", commenter: "Commentatore", editor: "Editor", manager: "Gestore" },
    },
    "authorization.shareWithMembers": {
      label: "Condivisione con tutta l’organizzazione",
      description:
        "Consente di condividere un file con tutti i membri in una volta sola. Gli ospiti sono sempre esclusi.",
    },
  },
  "pt-BR": {
    "authorization.audienceCandidates": {
      label: "Fontes verificadas por resposta compartilhada",
      description:
        "Máximo de fontes cujo acesso o agente verifica para todos os presentes ao responder em uma chamada ou sala de chat. As fontes excedentes não são usadas.",
    },
    "authorization.audiencePeople": {
      label: "Máximo de pessoas verificadas individualmente",
      description:
        "Com mais pessoas na chamada ou na sala de chat, o agente não usa fontes, pois não pode confirmar que todos podem lê-las.",
    },
    "authorization.audienceSeconds": {
      label: "Validade da verificação de acesso em segundos",
      description:
        "Os participantes são verificados a cada resposta. Se ninguém entrar ou sair da chamada ou da sala de chat, o resultado é reutilizado por até 5 segundos. A revogação do acesso é detectada dentro desse prazo.",
    },
    "authorization.minimum.collaborators_invite": {
      label: "Função mínima para adicionar pessoas",
      description:
        "Função mínima que administradores do arquivo podem autorizar para adicionar pessoas. Prevalece se o arquivo definir uma função inferior.",
      options: { viewer: "Leitor", commenter: "Comentarista", editor: "Editor", manager: "Administrador" },
    },
    "authorization.minimum.collaborators_view": {
      label: "Função mínima para ver quem tem acesso",
      description:
        "Função mínima que administradores do arquivo podem autorizar para ver quem tem acesso. Prevalece se o arquivo definir uma função inferior.",
      options: { viewer: "Leitor", commenter: "Comentarista", editor: "Editor", manager: "Administrador" },
    },
    "authorization.minimum.comment": {
      label: "Função mínima para comentar",
      description:
        "Função mínima que administradores do arquivo podem autorizar para comentar. Prevalece se o arquivo definir uma função inferior.",
      options: { viewer: "Leitor", commenter: "Comentarista", editor: "Editor", manager: "Administrador" },
    },
    "authorization.minimum.copy": {
      label: "Função mínima para copiar conteúdo",
      description:
        "Função mínima que os administradores do arquivo podem autorizar para copiar conteúdo. Vale mesmo se o arquivo permitir uma função inferior.",
      options: { viewer: "Leitor", commenter: "Comentarista", editor: "Editor", manager: "Administrador" },
    },
    "authorization.minimum.download": {
      label: "Função mínima para baixar",
      description:
        "Função mínima que os administradores do arquivo podem autorizar para baixar. Vale mesmo se o arquivo permitir uma função inferior.",
      options: { viewer: "Leitor", commenter: "Comentarista", editor: "Editor", manager: "Administrador" },
    },
    "authorization.minimum.export": {
      label: "Função mínima para exportar",
      description:
        "Função mínima que os administradores do arquivo podem autorizar para exportar. Vale mesmo se o arquivo permitir uma função inferior.",
      options: { viewer: "Leitor", commenter: "Comentarista", editor: "Editor", manager: "Administrador" },
    },
    "authorization.minimum.print": {
      label: "Função mínima para imprimir",
      description:
        "Função mínima que os administradores do arquivo podem autorizar para imprimir. Vale mesmo se o arquivo permitir uma função inferior.",
      options: { viewer: "Leitor", commenter: "Comentarista", editor: "Editor", manager: "Administrador" },
    },
    "authorization.minimum.duplicate": {
      label: "Função mínima para criar cópias",
      description:
        "Função mínima que os administradores do arquivo podem autorizar para criar cópias. Vale mesmo se o arquivo permitir uma função inferior.",
      options: { viewer: "Leitor", commenter: "Comentarista", editor: "Editor", manager: "Administrador" },
    },
    "authorization.minimum.take_out": {
      label: "Função mínima para baixar, imprimir, exportar e criar cópias",
      description:
        "Função mínima que os administradores do arquivo podem autorizar para baixar, imprimir, exportar e criar cópias. Vale mesmo se o arquivo permitir uma função inferior.",
      options: { viewer: "Leitor", commenter: "Comentarista", editor: "Editor", manager: "Administrador" },
    },
    "authorization.shareWithMembers": {
      label: "Compartilhamento com toda a organização",
      description:
        "Permite compartilhar um arquivo com todos os membros da organização de uma vez. Convidados nunca são incluídos.",
    },
  },
  "ru-RU": {
    "authorization.audienceCandidates": {
      label: "Число проверяемых источников для общего ответа",
      description:
        "Для скольких источников агент проверяет доступ каждого участника при ответе во время звонка или в чате. Остальные источники не используются.",
    },
    "authorization.audiencePeople": {
      label: "Лимит индивидуальной проверки участников",
      description:
        "Если на звонке или в чате больше участников, агент не использует источники, так как не может подтвердить доступ к ним для каждого.",
    },
    "authorization.audienceSeconds": {
      label: "Срок действия проверки общего ответа в секундах",
      description:
        "Состав участников звонка или чата считывается при каждом ответе. Пока никто не присоединился и не вышел, результат проверки используется повторно — не дольше 5 секунд. Отозванный доступ перестаёт действовать не позднее окончания этого срока.",
    },
    "authorization.minimum.collaborators_invite": {
      label: "Минимальная роль — добавление пользователей",
      description:
        "Минимальная роль, которой управляющий файлом может разрешить добавление пользователей. Для файлов с более низким порогом действует это значение.",
      options: { viewer: "Читатель", commenter: "Комментатор", editor: "Редактор", manager: "Управляющий" },
    },
    "authorization.minimum.collaborators_view": {
      label: "Минимальная роль — просмотр списка пользователей с доступом",
      description:
        "Минимальная роль, которой управляющий файлом может разрешить просмотр списка пользователей с доступом. Для файлов с более низким порогом действует это значение.",
      options: { viewer: "Читатель", commenter: "Комментатор", editor: "Редактор", manager: "Управляющий" },
    },
    "authorization.minimum.comment": {
      label: "Минимальная роль — комментирование",
      description:
        "Минимальная роль, которой управляющий файлом может разрешить комментирование. Для файлов с более низким порогом действует это значение.",
      options: { viewer: "Читатель", commenter: "Комментатор", editor: "Редактор", manager: "Управляющий" },
    },
    "authorization.minimum.copy": {
      label: "Минимальная роль — копирование содержимого",
      description:
        "Минимальная роль, которой управляющий файлом может разрешить копирование содержимого. Для файлов с более мягким ограничением действует этот порог.",
      options: { viewer: "Читатель", commenter: "Комментатор", editor: "Редактор", manager: "Управляющий" },
    },
    "authorization.minimum.download": {
      label: "Минимальная роль — скачивание",
      description:
        "Минимальная роль для скачивания файлов. Также действует общее ограничение на скачивание, печать, экспорт и создание копий.",
      options: { viewer: "Читатель", commenter: "Комментатор", editor: "Редактор", manager: "Управляющий" },
    },
    "authorization.minimum.export": {
      label: "Минимальная роль — экспорт",
      description:
        "Минимальная роль для экспорта файлов. Также действует общее ограничение на скачивание, печать, экспорт и создание копий.",
      options: { viewer: "Читатель", commenter: "Комментатор", editor: "Редактор", manager: "Управляющий" },
    },
    "authorization.minimum.print": {
      label: "Минимальная роль — печать",
      description:
        "Минимальная роль для печати файлов. Также действует общее ограничение на скачивание, печать, экспорт и создание копий.",
      options: { viewer: "Читатель", commenter: "Комментатор", editor: "Редактор", manager: "Управляющий" },
    },
    "authorization.minimum.duplicate": {
      label: "Минимальная роль — создание копий",
      description:
        "Минимальная роль для создания копий файлов. Также действует общее ограничение на скачивание, печать, экспорт и создание копий.",
      options: { viewer: "Читатель", commenter: "Комментатор", editor: "Редактор", manager: "Управляющий" },
    },
    "authorization.minimum.take_out": {
      label: "Минимальная роль — скачивание, печать, экспорт и создание копий",
      description:
        "Минимальная роль, которой управляющий файлом может разрешить скачивание, печать, экспорт и создание копий. Для файлов с более мягким ограничением действует этот порог.",
      options: { viewer: "Читатель", commenter: "Комментатор", editor: "Редактор", manager: "Управляющий" },
    },
    "authorization.shareWithMembers": {
      label: "Общий доступ для всей организации",
      description: "Можно ли открыть доступ к файлу сразу всем участникам организации. Гости в этот список не входят.",
    },
  },
  "pl-PL": {
    "authorization.audienceCandidates": {
      label: "Liczba źródeł sprawdzanych dla wspólnej odpowiedzi",
      description:
        "Maksymalna liczba źródeł, dla których agent sprawdza dostęp wszystkich obecnych przed odpowiedzią w rozmowie lub przestrzeni. Pozostałe źródła są pomijane.",
    },
    "authorization.audiencePeople": {
      label: "Limit osób sprawdzanych indywidualnie",
      description:
        "Gdy w rozmowie lub przestrzeni jest więcej osób, agent nie używa źródeł, bo nie może potwierdzić, że wszyscy mają do nich dostęp.",
    },
    "authorization.audienceSeconds": {
      label: "Ważność wyniku kontroli dostępu w sekundach",
      description:
        "Przy każdej odpowiedzi sprawdzany jest skład rozmowy lub przestrzeni. Jeśli nikt nie dołączy ani nie odejdzie, wynik jest ważny do 5 sekund. Cofnięcie dostępu zostanie wykryte najpóźniej po tym czasie.",
    },
    "authorization.minimum.collaborators_invite": {
      label: "Minimalna rola – dodawanie osób",
      description:
        "Najniższa rola, której zarządzający plikiem mogą zezwolić na dodawanie osób. Obowiązuje też w plikach z niższym progiem.",
      options: { viewer: "Czytelnik", commenter: "Komentator", editor: "Edytor", manager: "Menedżer" },
    },
    "authorization.minimum.collaborators_view": {
      label: "Minimalna rola – wyświetlanie osób z dostępem",
      description:
        "Najniższa rola, której zarządzający plikiem mogą zezwolić na wyświetlanie osób z dostępem. Obowiązuje też w plikach z niższym progiem.",
      options: { viewer: "Czytelnik", commenter: "Komentator", editor: "Edytor", manager: "Menedżer" },
    },
    "authorization.minimum.comment": {
      label: "Minimalna rola – komentowanie",
      description:
        "Najniższa rola, jaką zarządzający plikiem mogą dopuścić do komentowania. Obowiązuje też w plikach z niższym progiem.",
      options: { viewer: "Czytelnik", commenter: "Komentator", editor: "Edytor", manager: "Menedżer" },
    },
    "authorization.minimum.copy": {
      label: "Minimalna rola – kopiowanie treści",
      description:
        "Najniższa rola, jaką zarządzający plikiem mogą dopuścić do kopiowania treści. Obowiązuje też w plikach z niższym progiem.",
      options: { viewer: "Czytelnik", commenter: "Komentator", editor: "Edytor", manager: "Menedżer" },
    },
    "authorization.minimum.download": {
      label: "Minimalna rola – pobieranie",
      description:
        "Najniższa rola uprawniona do pobierania plików. Podlega też wspólnemu ograniczeniu dla pobierania, drukowania, eksportu i tworzenia kopii.",
      options: { viewer: "Czytelnik", commenter: "Komentator", editor: "Edytor", manager: "Menedżer" },
    },
    "authorization.minimum.export": {
      label: "Minimalna rola – eksport",
      description:
        "Najniższa rola uprawniona do eksportowania plików. Podlega też wspólnemu ograniczeniu dla pobierania, drukowania, eksportu i tworzenia kopii.",
      options: { viewer: "Czytelnik", commenter: "Komentator", editor: "Edytor", manager: "Menedżer" },
    },
    "authorization.minimum.print": {
      label: "Minimalna rola – drukowanie",
      description:
        "Najniższa rola uprawniona do drukowania plików. Podlega też wspólnemu ograniczeniu dla pobierania, drukowania, eksportu i tworzenia kopii.",
      options: { viewer: "Czytelnik", commenter: "Komentator", editor: "Edytor", manager: "Menedżer" },
    },
    "authorization.minimum.duplicate": {
      label: "Minimalna rola – tworzenie kopii",
      description:
        "Najniższa rola uprawniona do tworzenia kopii plików. Podlega też wspólnemu ograniczeniu dla pobierania, drukowania, eksportu i tworzenia kopii.",
      options: { viewer: "Czytelnik", commenter: "Komentator", editor: "Edytor", manager: "Menedżer" },
    },
    "authorization.minimum.take_out": {
      label: "Minimalna rola – pobieranie, drukowanie, eksport i tworzenie kopii",
      description:
        "Najniższa rola, jaką zarządzający plikiem mogą dopuścić do pobierania, drukowania, eksportu i tworzenia kopii. Obowiązuje też w plikach z niższym progiem.",
      options: { viewer: "Czytelnik", commenter: "Komentator", editor: "Edytor", manager: "Menedżer" },
    },
    "authorization.shareWithMembers": {
      label: "Udostępnianie całej organizacji",
      description: "Czy można udostępnić plik wszystkim członkom organizacji naraz. Goście są zawsze wykluczeni.",
    },
  },
  "sk-SK": {
    "authorization.audienceCandidates": {
      label: "Počet zdrojov overených pre zdieľanú odpoveď",
      description:
        "Najvyšší počet zdrojov, pri ktorých agent pred odpoveďou v hovore alebo miestnosti overí prístup všetkých prítomných. Ďalšie zdroje nepoužije.",
    },
    "authorization.audiencePeople": {
      label: "Max. počet jednotlivo overovaných osôb",
      description:
        "Pri vyššom počte ľudí v hovore alebo miestnosti agent nepoužije žiadne zdroje, pretože nevie potvrdiť, že si ich môže prečítať každý.",
    },
    "authorization.audienceSeconds": {
      label: "Platnosť kontroly prístupu v sekundách",
      description:
        "Účastníci hovoru alebo miestnosti sa zisťujú pri každej odpovedi. Ak sa nikto nepridá ani neodíde, výsledok kontroly možno použiť znova, najviac však 5 sekúnd. Odobratie prístupu sa prejaví najneskôr po tomto čase.",
    },
    "authorization.minimum.collaborators_invite": {
      label: "Minimálna rola – pridávanie ľudí",
      description:
        "Najnižšia rola, ktorej správcovia súboru môžu povoliť pridávanie ľudí. Pri súboroch s nižším nastavením platí toto minimum.",
      options: { viewer: "Čitateľ", commenter: "Komentátor", editor: "Editor", manager: "Správca" },
    },
    "authorization.minimum.collaborators_view": {
      label: "Minimálna rola – zobrazenie osôb s prístupom",
      description:
        "Najnižšia rola, ktorej správcovia súboru môžu povoliť zobrazenie ľudí s prístupom. Pri súboroch s nižším nastavením platí toto minimum.",
      options: { viewer: "Čitateľ", commenter: "Komentátor", editor: "Editor", manager: "Správca" },
    },
    "authorization.minimum.comment": {
      label: "Minimálna rola – komentovanie",
      description:
        "Najnižšia rola, ktorej správcovia súboru môžu povoliť komentovanie. Pri súboroch s nižším nastavením platí toto minimum.",
      options: { viewer: "Čitateľ", commenter: "Komentátor", editor: "Editor", manager: "Správca" },
    },
    "authorization.minimum.copy": {
      label: "Minimálna rola – kopírovanie obsahu",
      description:
        "Najnižšia rola, ktorej správcovia súboru môžu povoliť kopírovanie obsahu. Pri súboroch s nižším nastavením platí toto minimum.",
      options: { viewer: "Čitateľ", commenter: "Komentátor", editor: "Editor", manager: "Správca" },
    },
    "authorization.minimum.download": {
      label: "Minimálna rola – sťahovanie",
      description:
        "Najnižšia rola s oprávnením na sťahovanie súborov; zároveň podlieha jednotnému obmedzeniu pre sťahovanie, tlač, export a vytváranie kópií.",
      options: { viewer: "Čitateľ", commenter: "Komentátor", editor: "Editor", manager: "Správca" },
    },
    "authorization.minimum.export": {
      label: "Minimálna rola – export",
      description:
        "Najnižšia rola s oprávnením na export súborov; zároveň podlieha jednotnému obmedzeniu pre sťahovanie, tlač, export a vytváranie kópií.",
      options: { viewer: "Čitateľ", commenter: "Komentátor", editor: "Editor", manager: "Správca" },
    },
    "authorization.minimum.print": {
      label: "Minimálna rola – tlač",
      description:
        "Najnižšia rola s oprávnením na tlač súborov; zároveň podlieha jednotnému obmedzeniu pre sťahovanie, tlač, export a vytváranie kópií.",
      options: { viewer: "Čitateľ", commenter: "Komentátor", editor: "Editor", manager: "Správca" },
    },
    "authorization.minimum.duplicate": {
      label: "Minimálna rola – vytváranie kópií",
      description:
        "Najnižšia rola s oprávnením na vytváranie kópií súborov; zároveň podlieha jednotnému obmedzeniu pre sťahovanie, tlač, export a vytváranie kópií.",
      options: { viewer: "Čitateľ", commenter: "Komentátor", editor: "Editor", manager: "Správca" },
    },
    "authorization.minimum.take_out": {
      label: "Minimálna rola – sťahovanie, tlač, export a vytváranie kópií",
      description:
        "Najnižšia rola, ktorej správcovia súboru môžu povoliť sťahovanie, tlač, export a vytváranie kópií. Pri súboroch s nižším nastavením platí toto minimum.",
      options: { viewer: "Čitateľ", commenter: "Komentátor", editor: "Editor", manager: "Správca" },
    },
    "authorization.shareWithMembers": {
      label: "Zdieľanie s celou organizáciou",
      description: "Určuje, či možno zdieľať súbor so všetkými členmi organizácie naraz. Hostia nie sú nikdy zahrnutí.",
    },
  },
  "id-ID": {
    "authorization.audienceCandidates": {
      label: "Jumlah sumber yang diperiksa per jawaban bersama",
      description:
        "Jumlah maksimum sumber yang aksesnya diperiksa agen untuk semua peserta saat menjawab di panggilan atau ruang. Sumber lainnya tidak digunakan.",
    },
    "authorization.audiencePeople": {
      label: "Jumlah maksimum orang yang diperiksa satu per satu",
      description:
        "Jika peserta panggilan atau ruang melebihi batas ini, agen tidak menggunakan sumber apa pun karena tidak dapat memastikan semua peserta boleh membacanya.",
    },
    "authorization.audienceSeconds": {
      label: "Masa berlaku pemeriksaan akses (detik)",
      description:
        "Peserta panggilan atau ruang diperiksa setiap kali menjawab. Jika tidak ada yang masuk atau keluar, hasil dipakai hingga 5 detik. Pencabutan akses terdeteksi paling lambat saat waktu ini habis.",
    },
    "authorization.minimum.collaborators_invite": {
      label: "Peran minimum untuk menambahkan orang",
      description:
        "Peran terendah yang dapat diizinkan pengelola file untuk menambahkan orang. Batas ini juga berlaku pada file dengan setelan lebih rendah.",
      options: { viewer: "Pelihat", commenter: "Pemberi komentar", editor: "Editor", manager: "Pengelola" },
    },
    "authorization.minimum.collaborators_view": {
      label: "Peran minimum untuk melihat siapa yang memiliki akses",
      description:
        "Peran terendah yang dapat diizinkan pengelola file untuk melihat siapa yang memiliki akses. Batas ini juga berlaku pada file dengan setelan lebih rendah.",
      options: { viewer: "Pelihat", commenter: "Pemberi komentar", editor: "Editor", manager: "Pengelola" },
    },
    "authorization.minimum.comment": {
      label: "Peran minimum untuk memberi komentar",
      description:
        "Peran terendah yang dapat diizinkan pengelola file untuk memberi komentar. Batas ini juga berlaku pada file dengan setelan lebih rendah.",
      options: { viewer: "Pelihat", commenter: "Pemberi komentar", editor: "Editor", manager: "Pengelola" },
    },
    "authorization.minimum.copy": {
      label: "Peran minimum untuk menyalin konten",
      description:
        "Peran terendah yang dapat diizinkan pengelola file untuk menyalin konten. Batas ini juga berlaku pada file dengan setelan lebih rendah.",
      options: { viewer: "Pelihat", commenter: "Pemberi komentar", editor: "Editor", manager: "Pengelola" },
    },
    "authorization.minimum.download": {
      label: "Peran minimum untuk mengunduh",
      description:
        "Peran terendah yang dapat diizinkan pengelola file untuk mengunduh. Batas ini juga berlaku pada file dengan setelan lebih rendah.",
      options: { viewer: "Pelihat", commenter: "Pemberi komentar", editor: "Editor", manager: "Pengelola" },
    },
    "authorization.minimum.export": {
      label: "Peran minimum untuk mengekspor",
      description:
        "Peran terendah yang dapat diizinkan pengelola file untuk mengekspor. Batas ini juga berlaku pada file dengan setelan lebih rendah.",
      options: { viewer: "Pelihat", commenter: "Pemberi komentar", editor: "Editor", manager: "Pengelola" },
    },
    "authorization.minimum.print": {
      label: "Peran minimum untuk mencetak",
      description:
        "Peran terendah yang dapat diizinkan pengelola file untuk mencetak. Batas ini juga berlaku pada file dengan setelan lebih rendah.",
      options: { viewer: "Pelihat", commenter: "Pemberi komentar", editor: "Editor", manager: "Pengelola" },
    },
    "authorization.minimum.duplicate": {
      label: "Peran minimum untuk membuat salinan",
      description:
        "Peran terendah yang dapat diizinkan pengelola file untuk membuat salinan. Batas ini juga berlaku pada file dengan setelan lebih rendah.",
      options: { viewer: "Pelihat", commenter: "Pemberi komentar", editor: "Editor", manager: "Pengelola" },
    },
    "authorization.minimum.take_out": {
      label: "Peran minimum untuk mengunduh, mencetak, mengekspor, dan membuat salinan",
      description:
        "Peran terendah yang dapat diizinkan pengelola file untuk mengunduh, mencetak, mengekspor, dan membuat salinan. Batas ini juga berlaku pada file dengan setelan lebih rendah.",
      options: { viewer: "Pelihat", commenter: "Pemberi komentar", editor: "Editor", manager: "Pengelola" },
    },
    "authorization.shareWithMembers": {
      label: "Berbagi dengan seluruh organisasi",
      description: "Izinkan berbagi file dengan semua anggota organisasi sekaligus. Tamu selalu dikecualikan.",
    },
  },
  "vi-VN": {
    "authorization.audienceCandidates": {
      label: "Số nguồn kiểm tra cho mỗi câu trả lời công khai",
      description:
        "Số nguồn tối đa mà tác nhân kiểm tra quyền đọc của từng người có mặt khi trả lời trong cuộc gọi hoặc phòng trò chuyện. Các nguồn vượt quá sẽ không được dùng.",
    },
    "authorization.audiencePeople": {
      label: "Số người có mặt tối đa được kiểm tra từng người",
      description:
        "Nếu số người trong cuộc gọi hoặc phòng trò chuyện vượt quá mức này, tác nhân sẽ không dùng nguồn nào vì không thể xác minh tất cả đều có quyền đọc.",
    },
    "authorization.audienceSeconds": {
      label: "Số giây tái sử dụng kết quả kiểm tra cho câu trả lời công khai",
      description:
        "Hệ thống kiểm tra những người có mặt trong cuộc gọi hoặc phòng trò chuyện ở mỗi lần trả lời. Nếu không có ai tham gia hay rời đi, kết quả kiểm tra được dùng lại tối đa 5 giây. Quyền truy cập bị thu hồi sẽ có hiệu lực chậm nhất sau khoảng thời gian này.",
    },
    "authorization.minimum.collaborators_invite": {
      label: "Vai trò tối thiểu để thêm người",
      description:
        "Vai trò thấp nhất mà người quản lý tệp có thể cho phép để thêm người. Mức này vẫn áp dụng khi tệp đặt yêu cầu thấp hơn.",
      options: {
        viewer: "Người xem",
        commenter: "Người nhận xét",
        editor: "Người chỉnh sửa",
        manager: "Người quản lý",
      },
    },
    "authorization.minimum.collaborators_view": {
      label: "Vai trò tối thiểu để xem ai có quyền truy cập",
      description:
        "Vai trò thấp nhất mà người quản lý tệp có thể cho phép để xem ai có quyền truy cập. Mức này vẫn áp dụng khi tệp đặt yêu cầu thấp hơn.",
      options: {
        viewer: "Người xem",
        commenter: "Người nhận xét",
        editor: "Người chỉnh sửa",
        manager: "Người quản lý",
      },
    },
    "authorization.minimum.comment": {
      label: "Vai trò tối thiểu để nhận xét",
      description:
        "Vai trò thấp nhất mà người quản lý tệp có thể cho phép để nhận xét. Mức này vẫn áp dụng khi tệp đặt yêu cầu thấp hơn.",
      options: {
        viewer: "Người xem",
        commenter: "Người nhận xét",
        editor: "Người chỉnh sửa",
        manager: "Người quản lý",
      },
    },
    "authorization.minimum.copy": {
      label: "Vai trò tối thiểu để sao chép nội dung",
      description:
        "Vai trò thấp nhất mà người quản lý tệp có thể cho phép để sao chép nội dung. Mức này vẫn áp dụng khi tệp đặt yêu cầu thấp hơn.",
      options: {
        viewer: "Người xem",
        commenter: "Người nhận xét",
        editor: "Người chỉnh sửa",
        manager: "Người quản lý",
      },
    },
    "authorization.minimum.download": {
      label: "Vai trò tối thiểu để tải xuống",
      description:
        "Vai trò tối thiểu được phép tải tệp xuống, đồng thời chịu giới hạn chung cho tải xuống, in, xuất và tạo bản sao.",
      options: {
        viewer: "Người xem",
        commenter: "Người nhận xét",
        editor: "Người chỉnh sửa",
        manager: "Người quản lý",
      },
    },
    "authorization.minimum.export": {
      label: "Vai trò tối thiểu để xuất",
      description:
        "Vai trò tối thiểu được phép xuất tệp, đồng thời chịu giới hạn chung cho tải xuống, in, xuất và tạo bản sao.",
      options: {
        viewer: "Người xem",
        commenter: "Người nhận xét",
        editor: "Người chỉnh sửa",
        manager: "Người quản lý",
      },
    },
    "authorization.minimum.print": {
      label: "Vai trò tối thiểu để in",
      description:
        "Vai trò tối thiểu được phép in, đồng thời chịu giới hạn chung cho tải xuống, in, xuất và tạo bản sao.",
      options: {
        viewer: "Người xem",
        commenter: "Người nhận xét",
        editor: "Người chỉnh sửa",
        manager: "Người quản lý",
      },
    },
    "authorization.minimum.duplicate": {
      label: "Vai trò tối thiểu để tạo bản sao",
      description:
        "Vai trò tối thiểu được phép tạo bản sao tệp, đồng thời chịu giới hạn chung cho tải xuống, in, xuất và tạo bản sao.",
      options: {
        viewer: "Người xem",
        commenter: "Người nhận xét",
        editor: "Người chỉnh sửa",
        manager: "Người quản lý",
      },
    },
    "authorization.minimum.take_out": {
      label: "Vai trò tối thiểu để tải xuống, in, xuất và tạo bản sao",
      description:
        "Vai trò thấp nhất mà người quản lý tệp có thể cho phép để tải xuống, in, xuất và tạo bản sao. Mức này vẫn áp dụng khi tệp đặt yêu cầu thấp hơn.",
      options: {
        viewer: "Người xem",
        commenter: "Người nhận xét",
        editor: "Người chỉnh sửa",
        manager: "Người quản lý",
      },
    },
    "authorization.shareWithMembers": {
      label: "Chia sẻ với toàn tổ chức",
      description: "Cho phép chia sẻ tệp với tất cả thành viên trong tổ chức cùng lúc. Luôn loại trừ khách.",
    },
  },
  "ar-SA": {
    "authorization.audienceCandidates": {
      label: "عدد المصادر المفحوصة لكل رد مشترك",
      description:
        "أقصى عدد من المصادر التي يتحقّق الوكيل من إمكانية وصول جميع الحاضرين إليها عند الرد في مكالمة أو غرفة دردشة. لا تُستخدم المصادر الزائدة.",
    },
    "authorization.audiencePeople": {
      label: "الحد الأقصى لعدد الحاضرين للتحقق الفردي",
      description:
        "إذا تجاوز عدد الحاضرين في المكالمة أو غرفة الدردشة هذا الحد، فلن يستخدم الوكيل أي مصدر لتعذّر التأكد من قدرة الجميع على قراءته.",
    },
    "authorization.audienceSeconds": {
      label: "مدة إعادة استخدام نتيجة التحقق للرد المشترك بالثواني",
      description:
        "تُراجع قائمة الحاضرين مع كل رد. وما دام لم ينضم أحد إلى المكالمة أو غرفة الدردشة ولم يغادرها، يمكن إعادة استخدام نتيجة التحقق لمدة أقصاها 5 ثوانٍ، ويسري سحب إذن الوصول في موعد أقصاه نهاية هذه المدة.",
    },
    "authorization.minimum.collaborators_invite": {
      label: "الحد الأدنى للدور المطلوب لإضافة أشخاص",
      description:
        "أدنى دور يمكن لمديري الملف السماح له بتنفيذ هذا الإجراء: إضافة أشخاص. يسري أيضًا على الملفات التي حُدّد لها دور أدنى.",
      options: { viewer: "مُشاهد", commenter: "معلّق", editor: "محرّر", manager: "مدير" },
    },
    "authorization.minimum.collaborators_view": {
      label: "الحد الأدنى للدور المطلوب لمعرفة من لديه إذن الوصول",
      description:
        "أدنى دور يمكن لمديري الملف السماح له بتنفيذ هذا الإجراء: معرفة من لديه إذن الوصول. يسري أيضًا على الملفات التي حُدّد لها دور أدنى.",
      options: { viewer: "مُشاهد", commenter: "معلّق", editor: "محرّر", manager: "مدير" },
    },
    "authorization.minimum.comment": {
      label: "الحد الأدنى للدور المطلوب للتعليق",
      description:
        "أدنى دور يمكن لمديري الملف السماح له بتنفيذ هذا الإجراء: التعليق. يسري أيضًا على الملفات التي حُدّد لها دور أدنى.",
      options: { viewer: "مُشاهد", commenter: "معلّق", editor: "محرّر", manager: "مدير" },
    },
    "authorization.minimum.copy": {
      label: "الحد الأدنى للدور المطلوب لنسخ المحتوى",
      description:
        "أدنى دور يمكن لمديري الملف السماح له بتنفيذ هذا الإجراء: نسخ المحتوى. يسري أيضًا على الملفات التي حُدّد لها دور أدنى.",
      options: { viewer: "مُشاهد", commenter: "معلّق", editor: "محرّر", manager: "مدير" },
    },
    "authorization.minimum.download": {
      label: "الحد الأدنى للدور المطلوب للتنزيل",
      description: "أدنى دور يُسمح له بتنزيل الملفات، ويخضع أيضًا للحد الموحّد للتنزيل والطباعة والتصدير وإنشاء النسخ.",
      options: { viewer: "مُشاهد", commenter: "معلّق", editor: "محرّر", manager: "مدير" },
    },
    "authorization.minimum.export": {
      label: "الحد الأدنى للدور المطلوب للتصدير",
      description: "أدنى دور يُسمح له بتصدير الملفات، ويخضع أيضًا للحد الموحّد للتنزيل والطباعة والتصدير وإنشاء النسخ.",
      options: { viewer: "مُشاهد", commenter: "معلّق", editor: "محرّر", manager: "مدير" },
    },
    "authorization.minimum.print": {
      label: "الحد الأدنى للدور المطلوب للطباعة",
      description: "أدنى دور يُسمح له بطباعة الملفات، ويخضع أيضًا للحد الموحّد للتنزيل والطباعة والتصدير وإنشاء النسخ.",
      options: { viewer: "مُشاهد", commenter: "معلّق", editor: "محرّر", manager: "مدير" },
    },
    "authorization.minimum.duplicate": {
      label: "الحد الأدنى للدور المطلوب لإنشاء النسخ",
      description:
        "أدنى دور يُسمح له بإنشاء نسخ من الملفات، ويخضع أيضًا للحد الموحّد للتنزيل والطباعة والتصدير وإنشاء النسخ.",
      options: { viewer: "مُشاهد", commenter: "معلّق", editor: "محرّر", manager: "مدير" },
    },
    "authorization.minimum.take_out": {
      label: "الحد الأدنى للدور المطلوب للتنزيل والطباعة والتصدير وإنشاء النسخ",
      description:
        "أدنى دور يمكن لمديري الملف السماح له بتنفيذ هذا الإجراء: التنزيل والطباعة والتصدير وإنشاء النسخ. يسري أيضًا على الملفات التي حُدّد لها دور أدنى.",
      options: { viewer: "مُشاهد", commenter: "معلّق", editor: "محرّر", manager: "مدير" },
    },
    "authorization.shareWithMembers": {
      label: "المشاركة مع المؤسسة بأكملها",
      description: "السماح بمشاركة الملف مع جميع أعضاء المؤسسة دفعة واحدة. يُستثنى الضيوف دائمًا.",
    },
  },
  "fa-IR": {
    "authorization.audienceCandidates": {
      label: "تعداد منابع بررسی‌شده برای هر پاسخ مشترک",
      description:
        "حداکثر تعداد منابعی که عامل هنگام پاسخ در تماس یا اتاق گپ، دسترسی همهٔ حاضران به آن‌ها را بررسی می‌کند. منابع اضافی استفاده نمی‌شوند.",
    },
    "authorization.audiencePeople": {
      label: "حداکثر شمار افراد برای بررسی جداگانه",
      description:
        "اگر شمار افراد در تماس یا اتاق گپ از این مقدار بیشتر باشد، عامل از هیچ منبعی استفاده نمی‌کند؛ زیرا نمی‌تواند دسترسی خواندن همه را تأیید کند.",
    },
    "authorization.audienceSeconds": {
      label: "مدت استفادهٔ دوباره از نتیجهٔ بررسی پاسخ مشترک به ثانیه",
      description:
        "در هر پاسخ فهرست حاضران تماس یا اتاق گپ دوباره بررسی می‌شود. اگر کسی وارد یا خارج نشود، نتیجه تا ۵ ثانیه قابل استفاده است. لغو دسترسی حداکثر تا پایان این مدت شناسایی می‌شود.",
    },
    "authorization.minimum.collaborators_invite": {
      label: "حداقل نقش برای افزودن افراد",
      description:
        "پایین‌ترین نقشی که مدیران فایل می‌توانند برای افزودن افراد مجاز کنند. این حد برای فایل‌هایی با نقش پایین‌تر هم اعمال می‌شود.",
      options: { viewer: "بیننده", commenter: "نظردهنده", editor: "ویرایشگر", manager: "مدیر" },
    },
    "authorization.minimum.collaborators_view": {
      label: "حداقل نقش برای مشاهدهٔ افراد دارای دسترسی",
      description:
        "پایین‌ترین نقشی که مدیران فایل می‌توانند برای مشاهدهٔ افراد دارای دسترسی مجاز کنند. این حد برای فایل‌هایی با نقش پایین‌تر هم اعمال می‌شود.",
      options: { viewer: "بیننده", commenter: "نظردهنده", editor: "ویرایشگر", manager: "مدیر" },
    },
    "authorization.minimum.comment": {
      label: "حداقل نقش برای ثبت نظر",
      description:
        "پایین‌ترین نقشی که مدیران فایل می‌توانند برای ثبت نظر مجاز کنند. این حد برای فایل‌هایی با نقش پایین‌تر هم اعمال می‌شود.",
      options: { viewer: "بیننده", commenter: "نظردهنده", editor: "ویرایشگر", manager: "مدیر" },
    },
    "authorization.minimum.copy": {
      label: "حداقل نقش برای کپی کردن محتوا",
      description:
        "پایین‌ترین نقشی که مدیران فایل می‌توانند برای کپی کردن محتوا مجاز کنند. این حد برای فایل‌هایی با نقش پایین‌تر هم اعمال می‌شود.",
      options: { viewer: "بیننده", commenter: "نظردهنده", editor: "ویرایشگر", manager: "مدیر" },
    },
    "authorization.minimum.download": {
      label: "حداقل نقش برای بارگیری",
      description:
        "پایین‌ترین نقشی که مدیران فایل می‌توانند برای بارگیری مجاز کنند. این حد برای فایل‌هایی با نقش پایین‌تر هم اعمال می‌شود.",
      options: { viewer: "بیننده", commenter: "نظردهنده", editor: "ویرایشگر", manager: "مدیر" },
    },
    "authorization.minimum.export": {
      label: "حداقل نقش برای خروجی گرفتن",
      description:
        "پایین‌ترین نقشی که مدیران فایل می‌توانند برای خروجی گرفتن مجاز کنند. این حد برای فایل‌هایی با نقش پایین‌تر هم اعمال می‌شود.",
      options: { viewer: "بیننده", commenter: "نظردهنده", editor: "ویرایشگر", manager: "مدیر" },
    },
    "authorization.minimum.print": {
      label: "حداقل نقش برای چاپ",
      description:
        "پایین‌ترین نقشی که مدیران فایل می‌توانند برای چاپ مجاز کنند. این حد برای فایل‌هایی با نقش پایین‌تر هم اعمال می‌شود.",
      options: { viewer: "بیننده", commenter: "نظردهنده", editor: "ویرایشگر", manager: "مدیر" },
    },
    "authorization.minimum.duplicate": {
      label: "حداقل نقش برای ایجاد رونوشت",
      description:
        "پایین‌ترین نقشی که مدیران فایل می‌توانند برای ایجاد رونوشت مجاز کنند. این حد برای فایل‌هایی با نقش پایین‌تر هم اعمال می‌شود.",
      options: { viewer: "بیننده", commenter: "نظردهنده", editor: "ویرایشگر", manager: "مدیر" },
    },
    "authorization.minimum.take_out": {
      label: "حداقل نقش برای بارگیری، چاپ، خروجی گرفتن و ایجاد رونوشت",
      description:
        "پایین‌ترین نقشی که مدیران فایل می‌توانند برای بارگیری، چاپ، خروجی گرفتن و ایجاد رونوشت مجاز کنند. این حد برای فایل‌هایی با نقش پایین‌تر هم اعمال می‌شود.",
      options: { viewer: "بیننده", commenter: "نظردهنده", editor: "ویرایشگر", manager: "مدیر" },
    },
    "authorization.shareWithMembers": {
      label: "اشتراک‌گذاری با کل سازمان",
      description: "آیا می‌توان فایل را یک‌باره با همهٔ اعضای سازمان به اشتراک گذاشت؟ مهمانان هرگز شامل نمی‌شوند.",
    },
  },
} satisfies Record<string, typeof zhCN>;
