import zhCN from "./settings.zh-CN.ts";

export default {
  "zh-CN": zhCN,
  "zh-TW": {
    "files.publicLinks": {
      label: "允許檔案公開連結",
      description: "允許檔案管理者公開唯讀文字，訪客無需登入。關閉後，現有連結也無法存取。",
    },
    "files.publicLinkPassword": {
      label: "公開連結必須設定密碼",
      description: "停用未設定密碼的公開連結，包括已發出的連結。",
    },
    "files.publicLinkDays": {
      label: "公開連結最長有效天數",
      description: "有效期限超過此上限的連結會立即停止運作。",
    },
    "files.allowSharedDriveCreation": {
      label: "允許建立共用雲端硬碟",
      description: "允許這個機構、部門或群組的成員建立共用雲端硬碟。現有共用雲端硬碟會保留原本的成員和設定。",
    },
    "files.allowPersonalMoveToSharedDrive": {
      label: "允許將個人檔案移至共用雲端硬碟",
      description:
        "允許將「我的雲端硬碟」中的檔案和資料夾移至共用雲端硬碟，並一併移轉擁有權。關閉後，除非部門或群組有例外設定，否則只能複製。",
    },
    "files.sharedDriveMaxItems": {
      label: "每個共用雲端硬碟的項目數量上限",
      description:
        "每個共用雲端硬碟可存放的檔案和資料夾總數上限。預設為 400,000，與 Google Workspace Business Plus 相同。",
    },
    "files.sharedDriveMaxDepth": {
      label: "共用雲端硬碟資料夾巢狀層級上限",
      description: "共用雲端硬碟中資料夾可巢狀排列的層級上限。預設為 20 層，與 Google Workspace Business Plus 相同。",
    },
    "files.sharedDriveMaxMembers": {
      label: "每個共用雲端硬碟的成員人數上限",
      description: "每個共用雲端硬碟可加入的活躍成員人數上限。預設為 600 人，與 Google Workspace Business Plus 相同。",
    },
    "files.maxUploadMegabytes": {
      label: "上傳檔案大小上限",
      description: "單一檔案的上傳大小上限，單位為 MB。預設為 1024 MB，最低可設為 1 MB。機構上限不可高於部署上限。",
    },
    "files.maxPartMegabytes": {
      label: "檔案附屬項目大小上限",
      description:
        "檔案除了本身內容外，單張圖片或其他附屬項目的大小上限（MB）。預設為 50，與 Google 試算表可插入的圖片大小上限相同。機構可設定較低的上限，但不可超過部署上限。",
    },
    "files.maxPartsPerFile": {
      label: "每個檔案的附屬項目數量上限",
      description:
        "單一檔案除了本身內容外，可擁有的圖片或其他附屬項目數量上限。預設為 15,000，與 Google 協作平台單一網站的圖片數量上限相同。機構可調低上限，但不可超過部署上限。",
    },
    "files.newPartHours": {
      label: "清理空間時新圖片的保留時數",
      description:
        "釋放檔案空間時，會保留在這段時間內加入且從未在內容中顯示過的圖片或其他附屬項目。這些項目可能還在寫入檔案，例如瀏覽器曾中斷連線。曾經顯示但已移除的圖片可立即清除。預設為 24 小時。",
    },
    "files.allowFileCreation": {
      label: "允許建立及上傳檔案",
      description: "允許這個機構或群組的成員建立文件、試算表、簡報和資料夾，並上傳檔案。關閉後仍可存取現有檔案。",
    },
    "files.allowedCreationKinds": {
      label: "允許建立的檔案類型",
      description:
        "啟用檔案建立功能時，成員可建立或上傳的類型包括 doc、smartdoc、sheet、slide、base、board、pdf、folder、upload。群組只能縮小機構允許的範圍。",
    },
    "files.nearbyComputers": {
      label: "允許從附近的電腦取得檔案",
      description:
        "允許桌面用戶端從同一網路內同事的電腦取得已同步的檔案，而不必從伺服器下載。每個人在自己的電腦上開啟。每個檔案都由伺服器逐一許可，只提供給有權下載的人，傳輸過程全程加密。",
    },
  },
  "zh-HK": {
    "files.publicLinks": {
      label: "允許檔案公開連結",
      description: "允許檔案管理者公開唯讀文字，訪客無須登入。關閉後，現有連結亦無法存取。",
    },
    "files.publicLinkPassword": {
      label: "公開連結必須設定密碼",
      description: "停用未設定密碼的公開連結，包括已發出的連結。",
    },
    "files.publicLinkDays": {
      label: "公開連結最長有效日數",
      description: "有效期限超過此上限的連結會即時停止運作。",
    },
    "files.allowSharedDriveCreation": {
      label: "允許建立共用雲端硬碟",
      description: "允許此機構、部門或群組的成員建立共用雲端硬碟。現有共用雲端硬碟會保留原有成員和設定。",
    },
    "files.allowPersonalMoveToSharedDrive": {
      label: "允許將個人檔案移至共用雲端硬碟",
      description:
        "允許將「我的雲端硬碟」內的檔案和資料夾移至共用雲端硬碟，一併轉移擁有權。關閉後，除非部門或群組有例外設定，否則只可複製。",
    },
    "files.sharedDriveMaxItems": {
      label: "每個共用雲端硬碟的項目數目上限",
      description:
        "每個共用雲端硬碟可儲存的檔案和資料夾總數上限。預設為 400,000，與 Google Workspace Business Plus 相同。",
    },
    "files.sharedDriveMaxDepth": {
      label: "共用雲端硬碟資料夾層數上限",
      description: "共用雲端硬碟內可嵌套的資料夾層數上限。預設為 20 層，與 Google Workspace Business Plus 相同。",
    },
    "files.sharedDriveMaxMembers": {
      label: "每個共用雲端硬碟的成員人數上限",
      description: "每個共用雲端硬碟可加入的活躍成員人數上限。預設為 600 人，與 Google Workspace Business Plus 相同。",
    },
    "files.maxUploadMegabytes": {
      label: "上載檔案大小上限",
      description: "單一檔案的上載大小上限，以 MB 為單位。預設為 1024 MB，最低可設為 1 MB。機構上限不可超過部署上限。",
    },
    "files.maxPartMegabytes": {
      label: "檔案附屬項目大小上限",
      description:
        "檔案本身內容以外的單張圖片或其他附屬項目大小上限（MB）。預設為 50，與 Google 試算表可插入的圖片大小上限相同。機構可調低上限，但不可超過部署上限。",
    },
    "files.maxPartsPerFile": {
      label: "每個檔案的附屬項目數目上限",
      description:
        "每個檔案本身內容以外的圖片或其他附屬項目數目上限。預設為 15,000，與 Google 協作平台單一網站的圖片數目上限相同。機構可調低上限，但不可超過部署上限。",
    },
    "files.newPartHours": {
      label: "清理空間時新圖片的保留時數",
      description:
        "釋出檔案空間時，會保留在這段時間內加入且從未在內容中顯示過的圖片或其他附屬項目（例如瀏覽器曾斷線，這些項目可能仍在寫入檔案）。曾經顯示但已移除的圖片可立即清除。預設為 24 小時。",
    },
    "files.allowFileCreation": {
      label: "允許建立及上載檔案",
      description: "允許此機構或群組的成員建立文件、試算表、簡報和資料夾，並上載檔案。關閉後仍可存取現有檔案。",
    },
    "files.allowedCreationKinds": {
      label: "允許建立的檔案類型",
      description:
        "成員可建立或上載的檔案類型清單：doc、smartdoc、sheet、slide、base、board、pdf、folder、upload。群組只可收窄機構允許的範圍。",
    },
    "files.nearbyComputers": {
      label: "允許從附近的電腦取得檔案",
      description:
        "允許桌面版用戶端從同一網絡內同事的電腦取得已同步的檔案，而毋須從伺服器下載。每位用戶須在自己的電腦上開啟。每個檔案都由伺服器逐一許可，只提供給有權下載的人，傳輸過程全程加密。",
    },
  },
  "ja-JP": {
    "files.publicLinks": {
      label: "ファイルの公開リンクを許可",
      description:
        "ファイル管理者がログイン不要で閲覧できる読み取り専用テキストを公開できるようにします。オフにすると既存のリンクも無効になります。",
    },
    "files.publicLinkPassword": {
      label: "公開リンクにパスワードを必須にする",
      description:
        "有効にすると、既存のリンクを含め、パスワードが設定されていない公開リンクにアクセスできなくなります。",
    },
    "files.publicLinkDays": {
      label: "公開リンクの最大有効日数",
      description: "この上限より長い有効期間で発行されたリンクは直ちに無効になります。",
    },
    "files.allowSharedDriveCreation": {
      label: "共有ドライブの作成を許可",
      description:
        "この組織、部門、グループのメンバーに共有ドライブの作成を許可します。既存のドライブのメンバーと設定は変わりません。",
    },
    "files.allowPersonalMoveToSharedDrive": {
      label: "個人ファイルの共有ドライブへの移動を許可",
      description:
        "マイドライブから共有ドライブへのファイルやフォルダの移動を許可します。所有権も共有ドライブに移ります。オフの場合、部門やグループの例外を除き、コピーのみ許可されます。",
    },
    "files.sharedDriveMaxItems": {
      label: "共有ドライブあたりのアイテム数の上限",
      description:
        "共有ドライブ 1 つに保存できるファイルとフォルダの合計数の上限です。既定は Google Workspace Business Plus と同じ 400,000 件です。",
    },
    "files.sharedDriveMaxDepth": {
      label: "共有ドライブのフォルダ階層の上限",
      description:
        "共有ドライブでフォルダを入れ子にできる階層数です。既定は Google Workspace Business Plus と同じ 20 階層です。",
    },
    "files.sharedDriveMaxMembers": {
      label: "共有ドライブあたりのメンバー数の上限",
      description:
        "共有ドライブ 1 つのアクティブなメンバー数の上限です。既定は Google Workspace Business Plus と同じ 600 人です。",
    },
    "files.maxUploadMegabytes": {
      label: "アップロードサイズの上限",
      description:
        "ファイルごとの上限を MB で指定します。既定は 1024 MB、最小値は 1 MB です。組織の上限はデプロイの上限を超えられません。",
    },
    "files.maxPartMegabytes": {
      label: "ファイルの構成要素のサイズ上限",
      description:
        "ファイルの本文とは別に保持できる画像などの構成要素 1 つのサイズ上限（MB）です。既定は Google スプレッドシートの画像上限と同じ 50 です。組織はデプロイの上限より低く設定できますが、超えることはできません。",
    },
    "files.maxPartsPerFile": {
      label: "ファイルあたりの構成要素数の上限",
      description:
        "ファイルの本文とは別に保持できる画像などの構成要素数の上限です。既定は Google サイトの 1 サイトあたりの画像上限と同じ 15,000 件です。組織の上限はデプロイの上限より低く設定できますが、超えることはできません。",
    },
    "files.newPartHours": {
      label: "空き容量の確保時に新しい画像を保護する時間",
      description:
        "空き容量を確保する際、この時間内に追加され、本文に一度も表示されていない画像などの構成要素を保持します。ブラウザの接続が切れた場合など、まだ文書への書き込み中である可能性があるためです。以前表示されていた画像が表示されなくなった場合はすぐに削除できます。既定は 24 時間です。",
    },
    "files.allowFileCreation": {
      label: "ファイルの作成とアップロードを許可",
      description:
        "この組織またはグループのメンバーにドキュメント、スプレッドシート、スライド、フォルダの作成とファイルのアップロードを許可します。オフにしても既存のファイルには引き続きアクセスできます。",
    },
    "files.allowedCreationKinds": {
      label: "作成を許可するファイルの種類",
      description:
        "作成が有効な場合、メンバーが作成またはアップロードできる種類は doc、smartdoc、sheet、slide、base、board、pdf、folder、upload です。グループでは、組織の許可範囲を狭めることのみ可能です。",
    },
    "files.nearbyComputers": {
      label: "近くのパソコンからのファイル取得を許可",
      description:
        "デスクトップクライアントがサーバーからダウンロードする代わりに、同じネットワーク内の同僚のパソコンから同期済みファイルを取得できるようにします。設定は各ユーザーが自分のパソコンで有効にします。ファイルごとにサーバーがダウンロード権限のあるユーザーにのみ取得を許可し、転送は暗号化されます。",
    },
  },
  "ko-KR": {
    "files.publicLinks": {
      label: "공개 파일 링크 허용",
      description:
        "파일 관리자가 로그인 없이 볼 수 있는 읽기 전용 텍스트를 게시할 수 있도록 허용합니다. 끄면 기존 링크도 차단됩니다.",
    },
    "files.publicLinkPassword": {
      label: "공개 링크 비밀번호 필수",
      description: "이미 발급된 링크를 포함해 비밀번호가 없는 공개 링크를 차단합니다.",
    },
    "files.publicLinkDays": {
      label: "공개 링크 최대 유효 기간(일)",
      description: "이 한도보다 긴 기간으로 발급된 링크는 즉시 작동이 중지됩니다.",
    },
    "files.allowSharedDriveCreation": {
      label: "공유 드라이브 만들기 허용",
      description:
        "이 조직, 부서 또는 그룹의 구성원이 공유 드라이브를 만들도록 허용합니다. 기존 드라이브의 구성원과 설정은 유지됩니다.",
    },
    "files.allowPersonalMoveToSharedDrive": {
      label: "개인 파일을 공유 드라이브로 이동 허용",
      description:
        "내 드라이브의 파일과 폴더를 공유 드라이브로 옮기고 소유권도 이전할 수 있도록 합니다. 끄면 부서 또는 그룹 예외가 적용되지 않는 한 복사만 허용됩니다.",
    },
    "files.sharedDriveMaxItems": {
      label: "공유 드라이브당 최대 항목 수",
      description:
        "공유 드라이브 하나에 저장할 수 있는 파일과 폴더의 총개수 상한입니다. 기본값은 Google Workspace Business Plus와 같은 400,000개입니다.",
    },
    "files.sharedDriveMaxDepth": {
      label: "공유 드라이브의 최대 폴더 깊이",
      description:
        "공유 드라이브에서 폴더를 중첩할 수 있는 최대 단계 수입니다. 기본값은 Google Workspace Business Plus와 같은 20단계입니다.",
    },
    "files.sharedDriveMaxMembers": {
      label: "공유 드라이브당 최대 구성원 수",
      description:
        "공유 드라이브 하나에 허용되는 최대 활성 구성원 수입니다. 기본값은 Google Workspace Business Plus와 같은 600명입니다.",
    },
    "files.maxUploadMegabytes": {
      label: "최대 업로드 크기",
      description:
        "파일당 최대 업로드 크기(MB)입니다. 기본값은 1024 MB, 최솟값은 1 MB입니다. 조직 한도는 배포 한도를 초과할 수 없습니다.",
    },
    "files.maxPartMegabytes": {
      label: "파일 구성 요소의 최대 크기",
      description:
        "파일 본문 외에 저장할 수 있는 이미지나 기타 구성 요소 하나의 최대 크기(MB)입니다. 기본값은 Google Sheets의 최대 이미지 크기와 같은 50입니다. 조직은 배포 한도보다 낮게만 조정할 수 있습니다.",
    },
    "files.maxPartsPerFile": {
      label: "파일당 최대 구성 요소 수",
      description:
        "파일 본문 외에 저장할 수 있는 이미지나 기타 구성 요소의 최대 개수입니다. 기본값은 Google Sites에서 사이트 하나에 허용하는 최대 이미지 수와 같은 15,000개입니다. 조직은 배포 한도보다 낮게만 조정할 수 있습니다.",
    },
    "files.newPartHours": {
      label: "공간 확보 시 새 이미지 보호 시간",
      description:
        "파일 공간을 확보할 때 이 시간 안에 추가됐지만 본문에 표시된 적 없는 이미지나 기타 구성 요소를 보관합니다. 브라우저 연결이 끊기는 등 아직 문서에 삽입 중일 수 있기 때문입니다. 이전에 표시되다가 사라진 이미지는 바로 삭제할 수 있습니다. 기본값은 24시간입니다.",
    },
    "files.allowFileCreation": {
      label: "파일 만들기 및 업로드 허용",
      description:
        "이 조직이나 그룹의 구성원이 문서, 스프레드시트, 프레젠테이션, 폴더를 만들고 파일을 업로드하도록 허용합니다. 꺼도 기존 파일에는 액세스할 수 있습니다.",
    },
    "files.allowedCreationKinds": {
      label: "생성할 수 있는 파일 형식",
      description:
        "파일 생성이 켜져 있을 때 구성원이 만들거나 업로드할 수 있는 형식은 doc, smartdoc, sheet, slide, base, board, pdf, folder, upload입니다. 그룹은 조직의 허용 범위를 좁힐 수만 있습니다.",
    },
    "files.nearbyComputers": {
      label: "주변 컴퓨터에서 파일 가져오기 허용",
      description:
        "데스크톱 클라이언트가 서버에서 다운로드하는 대신 같은 네트워크에 있는 동료의 컴퓨터에서 동기화된 파일을 가져올 수 있도록 합니다. 각자 자신의 컴퓨터에서 켭니다. 서버는 다운로드 권한이 있는 사람에게만 파일별로 허용하며 전송은 암호화됩니다.",
    },
  },
  "fr-FR": {
    "files.publicLinks": {
      label: "Autoriser les liens publics de fichiers",
      description:
        "Autorisez les gestionnaires de fichiers à publier du texte en lecture seule sans connexion. La désactivation bloque aussi les liens existants.",
    },
    "files.publicLinkPassword": {
      label: "Exiger un mot de passe pour les liens publics",
      description: "Bloquez les liens publics sans mot de passe, y compris ceux déjà créés.",
    },
    "files.publicLinkDays": {
      label: "Durée maximale d’un lien public (jours)",
      description: "Les liens créés pour une durée supérieure à cette limite cessent immédiatement de fonctionner.",
    },
    "files.allowSharedDriveCreation": {
      label: "Autoriser la création de Drive partagés",
      description:
        "Autorisez les membres de cette organisation, de ce service ou de ce groupe à créer des Drive partagés. Les Drive existants conservent leurs membres et paramètres.",
    },
    "files.allowPersonalMoveToSharedDrive": {
      label: "Autoriser le déplacement de fichiers personnels vers des Drive partagés",
      description:
        "Autorisez le déplacement des fichiers et dossiers de Mon Drive vers un Drive partagé, qui en devient propriétaire. Si l’option est désactivée, seule la copie est permise, sauf exception pour un service ou un groupe.",
    },
    "files.sharedDriveMaxItems": {
      label: "Nombre maximal d’éléments par Drive partagé",
      description:
        "Limite absolue du nombre total de fichiers et dossiers d’un Drive partagé. Par défaut, 400 000 comme dans Google Workspace Business Plus.",
    },
    "files.sharedDriveMaxDepth": {
      label: "Profondeur maximale des dossiers d’un Drive partagé",
      description:
        "Nombre maximal de niveaux de dossiers imbriqués dans un Drive partagé. Par défaut, 20 comme dans Google Workspace Business Plus.",
    },
    "files.sharedDriveMaxMembers": {
      label: "Nombre maximal de membres par Drive partagé",
      description:
        "Nombre maximal de membres actifs d’un Drive partagé. Par défaut, 600 comme dans Google Workspace Business Plus.",
    },
    "files.maxUploadMegabytes": {
      label: "Taille maximale d’un fichier importé",
      description:
        "Taille maximale par fichier en Mo. La valeur par défaut est de 1 024 Mo et le minimum de 1 Mo. La limite de l’organisation ne peut dépasser celle du déploiement.",
    },
    "files.maxPartMegabytes": {
      label: "Taille maximale d’un composant de fichier",
      description:
        "Taille maximale en Mo de chaque image ou autre composant conservé en plus du contenu du fichier. Par défaut, 50, la limite des images de Google Sheets. L’organisation peut abaisser la limite du déploiement, sans la dépasser.",
    },
    "files.maxPartsPerFile": {
      label: "Nombre maximal de composants par fichier",
      description:
        "Nombre maximal d’images ou d’autres composants en plus du contenu d’un fichier. Par défaut, 15 000, le maximum d’images par site dans Google Sites. L’organisation peut abaisser la limite du déploiement, sans la dépasser.",
    },
    "files.newPartHours": {
      label: "Durée de protection des nouvelles images lors du nettoyage (heures)",
      description:
        "Lors du nettoyage, conservez les images et autres composants ajoutés dans ce délai et jamais affichés dans le contenu. Leur insertion peut être en cours, par exemple après une déconnexion du navigateur. Une image déjà affichée qui ne l’est plus peut être supprimée aussitôt. Par défaut, 24 heures.",
    },
    "files.allowFileCreation": {
      label: "Autoriser la création et l’importation de fichiers",
      description:
        "Autorisez les membres de cette organisation ou de ce groupe à créer des documents, feuilles de calcul, présentations et dossiers et à importer des fichiers. Les fichiers existants restent accessibles.",
    },
    "files.allowedCreationKinds": {
      label: "Types de fichiers dont la création est autorisée",
      description:
        "Si la création est activée, les membres peuvent créer ou importer les types autorisés parmi doc, smartdoc, sheet, slide, base, board, pdf, folder, upload. Un groupe peut seulement restreindre la liste de l’organisation.",
    },
    "files.nearbyComputers": {
      label: "Autoriser la récupération de fichiers depuis les ordinateurs proches",
      description:
        "Permet au client de bureau de récupérer un fichier synchronisé sur l’ordinateur d’un collègue du même réseau au lieu de le télécharger. Chacun l’active sur son propre ordinateur. Le serveur n’accorde l’accès à chaque fichier qu’aux personnes autorisées à le télécharger, et le transfert est chiffré.",
    },
  },
  "de-DE": {
    "files.publicLinks": {
      label: "Öffentliche Dateilinks erlauben",
      description:
        "Dateiverwaltern erlauben, schreibgeschützte Texte ohne Anmeldung zu veröffentlichen. Beim Deaktivieren werden auch bestehende Links gesperrt.",
    },
    "files.publicLinkPassword": {
      label: "Passwort für öffentliche Links vorschreiben",
      description: "Öffentliche Links ohne Passwort sperren, einschließlich bereits erstellter Links.",
    },
    "files.publicLinkDays": {
      label: "Maximale Gültigkeitsdauer öffentlicher Links (Tage)",
      description: "Links mit längerer Gültigkeitsdauer werden sofort ungültig.",
    },
    "files.allowSharedDriveCreation": {
      label: "Erstellen geteilter Ablagen erlauben",
      description:
        "Mitgliedern dieser Organisation, Abteilung oder Gruppe erlauben, geteilte Ablagen zu erstellen. Mitglieder und Einstellungen vorhandener Ablagen bleiben erhalten.",
    },
    "files.allowPersonalMoveToSharedDrive": {
      label: "Verschieben persönlicher Dateien in geteilte Ablagen erlauben",
      description:
        "Mitgliedern erlauben, Dateien und Ordner aus „Meine Ablage“ in eine geteilte Ablage zu verschieben (das Eigentum geht dabei auf die geteilte Ablage über). Bei Deaktivierung ist nur das Kopieren erlaubt, sofern keine Ausnahme für Abteilungen oder Gruppen gilt.",
    },
    "files.sharedDriveMaxItems": {
      label: "Maximale Anzahl von Elementen je geteilter Ablage",
      description:
        "Obergrenze für die Gesamtzahl der Dateien und Ordner in einer geteilten Ablage (Standardwert: 400.000).",
    },
    "files.sharedDriveMaxDepth": {
      label: "Maximale Ordnertiefe in geteilten Ablagen",
      description: "Maximale Anzahl verschachtelter Ordnerebenen in einer geteilten Ablage (Standardwert: 20).",
    },
    "files.sharedDriveMaxMembers": {
      label: "Maximale Mitgliederzahl je geteilter Ablage",
      description: "Maximale Anzahl aktiver Mitglieder in einer geteilten Ablage (Standardwert: 600).",
    },
    "files.maxUploadMegabytes": {
      label: "Maximale Upload-Größe",
      description:
        "Maximale Größe einer einzelnen Datei in MB (Standardwert: 1024 MB, Mindestwert: 1 MB). Das Organisationslimit darf das Bereitstellungslimit nicht überschreiten.",
    },
    "files.maxPartMegabytes": {
      label: "Maximale Größe eines Dateibestandteils",
      description:
        "Maximale Größe in MB für ein einzelnes Bild oder einen anderen Bestandteil außerhalb des Dateiinhalts. Standardwert: 50 (maximale Bildgröße in Google Sheets). Die Organisation kann einen niedrigeren, aber keinen höheren Wert als das Bereitstellungslimit festlegen.",
    },
    "files.maxPartsPerFile": {
      label: "Maximale Anzahl von Bestandteilen pro Datei",
      description:
        "Maximale Anzahl an Bildern oder anderen Bestandteilen außerhalb des Dateiinhalts pro Datei. Standardwert: 15.000 (Bildlimit einer Website in Google Sites). Die Organisation kann einen niedrigeren, aber keinen höheren Wert als das Bereitstellungslimit festlegen.",
    },
    "files.newPartHours": {
      label: "Schutzdauer neuer Bilder bei der Speicherbereinigung (Stunden)",
      description:
        "Bei der Speicherbereinigung bleiben Bilder und andere Bestandteile erhalten, die innerhalb dieser Stundenzahl hinzugefügt wurden und noch nie im Dateiinhalt angezeigt wurden – etwa nach einem Verbindungsabbruch im Browser. Bereits angezeigte, inzwischen entfernte Bilder können sofort gelöscht werden. Standardwert: 24.",
    },
    "files.allowFileCreation": {
      label: "Erstellen und Hochladen von Dateien erlauben",
      description:
        "Mitgliedern dieser Organisation oder Gruppe erlauben, Dokumente, Tabellen, Präsentationen und Ordner zu erstellen und Dateien hochzuladen. Bei Deaktivierung bleiben vorhandene Dateien zugänglich.",
    },
    "files.allowedCreationKinds": {
      label: "Zulässige Dateitypen beim Erstellen",
      description:
        "Liste der Dateitypen, die Mitglieder erstellen oder hochladen dürfen: doc, smartdoc, sheet, slide, base, board, pdf, folder, upload. Gruppen können die Liste der Organisation nur einschränken.",
    },
    "files.nearbyComputers": {
      label: "Dateien von Computern in der Nähe erlauben",
      description:
        "Ermöglicht es dem Desktop-Client, synchronisierte Dateien von Computern von Teammitgliedern im selben Netzwerk abzurufen, statt sie vom Server herunterzuladen. Jede Person aktiviert diese Funktion auf dem eigenen Computer. Der Server gibt jede Datei einzeln nur für berechtigte Personen frei, und die Übertragung erfolgt vollständig verschlüsselt.",
    },
  },
  "es-ES": {
    "files.publicLinks": {
      label: "Permitir enlaces públicos de archivos",
      description:
        "Permite a los administradores de archivos publicar texto de solo lectura sin iniciar sesión. Si se desactiva, también se bloquean los enlaces existentes.",
    },
    "files.publicLinkPassword": {
      label: "Exigir contraseña en los enlaces públicos",
      description: "Bloquea los enlaces públicos sin contraseña, incluidos los ya emitidos.",
    },
    "files.publicLinkDays": {
      label: "Duración máxima de los enlaces públicos en días",
      description: "Los enlaces emitidos por más tiempo del permitido dejan de funcionar de inmediato.",
    },
    "files.allowSharedDriveCreation": {
      label: "Permitir crear unidades compartidas",
      description:
        "Permite a los miembros de esta organización, departamento o grupo crear unidades compartidas. Las unidades existentes conservan sus miembros y su configuración.",
    },
    "files.allowPersonalMoveToSharedDrive": {
      label: "Permitir mover archivos personales a unidades compartidas",
      description:
        "Permite mover archivos y carpetas de Mi unidad a una unidad compartida, que pasa a ser su propietaria. Si se desactiva, solo se permite copiar, salvo excepciones de departamento o grupo.",
    },
    "files.sharedDriveMaxItems": {
      label: "Máximo de elementos por unidad compartida",
      description:
        "Límite total de archivos y carpetas de una unidad compartida. Por defecto, 400 000, como en Google Workspace Business Plus.",
    },
    "files.sharedDriveMaxDepth": {
      label: "Profundidad máxima de carpetas en una unidad compartida",
      description:
        "Máximo de niveles de carpetas anidadas en una unidad compartida. Por defecto, 20, como en Google Workspace Business Plus.",
    },
    "files.sharedDriveMaxMembers": {
      label: "Máximo de miembros por unidad compartida",
      description:
        "Máximo de miembros activos de una unidad compartida. Por defecto, 600, como en Google Workspace Business Plus.",
    },
    "files.maxUploadMegabytes": {
      label: "Tamaño máximo de subida",
      description:
        "Tamaño máximo por archivo en MB. El valor predeterminado es 1024 MB y el mínimo es 1 MB. El límite de la organización no puede superar el del despliegue.",
    },
    "files.maxPartMegabytes": {
      label: "Tamaño máximo de un componente del archivo",
      description:
        "Tamaño máximo en MB de cada imagen u otro componente adicional al contenido del archivo. Por defecto, 50, el máximo para imágenes en Google Sheets. La organización puede reducir el límite del despliegue, pero no superarlo.",
    },
    "files.maxPartsPerFile": {
      label: "Máximo de componentes por archivo",
      description:
        "Máximo de imágenes u otros componentes además del contenido del archivo. Por defecto, 15 000, el límite de imágenes por sitio en Google Sites. La organización puede reducir el límite del despliegue, pero no superarlo.",
    },
    "files.newPartHours": {
      label: "Horas de protección de imágenes nuevas al liberar espacio",
      description:
        "Al liberar espacio se conservan las imágenes y demás componentes añadidos durante este plazo que aún no se han mostrado. Es posible que se estén insertando, por ejemplo tras perder el navegador la conexión. Las imágenes que se mostraron y ya no aparecen se pueden eliminar al instante. Por defecto, 24 horas.",
    },
    "files.allowFileCreation": {
      label: "Permitir crear y subir archivos",
      description:
        "Permite a los miembros de esta organización o grupo crear documentos, hojas de cálculo, presentaciones y carpetas y subir archivos. Los archivos existentes siguen disponibles.",
    },
    "files.allowedCreationKinds": {
      label: "Tipos de archivo que se pueden crear",
      description:
        "Si la creación está activada, los miembros pueden crear o subir los tipos permitidos entre doc, smartdoc, sheet, slide, base, board, pdf, folder, upload. Un grupo solo puede restringir la lista de la organización.",
    },
    "files.nearbyComputers": {
      label: "Permitir obtener archivos de ordenadores cercanos",
      description:
        "Permite que el cliente de escritorio obtenga un archivo sincronizado del ordenador de un compañero de la misma red en lugar de descargarlo. Cada persona lo activa en su propio ordenador. El servidor autoriza cada archivo solo a quien puede descargarlo y la transferencia está cifrada.",
    },
  },
  "ca-ES": {
    "files.publicLinks": {
      label: "Permet enllaços públics de fitxers",
      description:
        "Permet als gestors de fitxers publicar text només de lectura sense iniciar la sessió. Si es desactiva, també es bloquegen els enllaços existents.",
    },
    "files.publicLinkPassword": {
      label: "Exigeix contrasenya als enllaços públics",
      description: "Bloqueja els enllaços públics sense contrasenya, inclosos els ja emesos.",
    },
    "files.publicLinkDays": {
      label: "Durada màxima dels enllaços públics en dies",
      description: "Els enllaços emesos per més temps que aquest límit deixen de funcionar immediatament.",
    },
    "files.allowSharedDriveCreation": {
      label: "Permet crear unitats compartides",
      description:
        "Permet als membres d’aquesta organització, departament o grup crear unitats compartides. Les unitats existents conserven els membres i la configuració.",
    },
    "files.allowPersonalMoveToSharedDrive": {
      label: "Permet moure fitxers personals a unitats compartides",
      description:
        "Permet moure fitxers i carpetes de La meva unitat a una unitat compartida, que en passa a ser propietària. Si es desactiva, només es permet copiar, llevat d’excepcions de departament o grup.",
    },
    "files.sharedDriveMaxItems": {
      label: "Màxim d’elements per unitat compartida",
      description:
        "Límit total de fitxers i carpetes d’una unitat compartida. Per defecte, 400.000, com a Google Workspace Business Plus.",
    },
    "files.sharedDriveMaxDepth": {
      label: "Profunditat màxima de carpetes en una unitat compartida",
      description:
        "Màxim de nivells de carpetes imbricades en una unitat compartida. Per defecte, 20, com a Google Workspace Business Plus.",
    },
    "files.sharedDriveMaxMembers": {
      label: "Màxim de membres per unitat compartida",
      description:
        "Màxim de membres actius d’una unitat compartida. Per defecte, 600, com a Google Workspace Business Plus.",
    },
    "files.maxUploadMegabytes": {
      label: "Mida màxima de pujada",
      description:
        "Mida màxima per fitxer en MB. El valor per defecte és 1024 MB i el mínim és 1 MB. El límit de l’organització no pot superar el del desplegament.",
    },
    "files.maxPartMegabytes": {
      label: "Mida màxima d’un component del fitxer",
      description:
        "Mida màxima en MB de cada imatge o altre component addicional al contingut del fitxer. Per defecte, 50, el màxim per a imatges a Google Sheets. L’organització pot reduir el límit del desplegament, però no superar-lo.",
    },
    "files.maxPartsPerFile": {
      label: "Màxim de components per fitxer",
      description:
        "Màxim d’imatges o altres components a més del contingut del fitxer. Per defecte, 15.000, el límit d’imatges per lloc de Google Sites. L’organització pot reduir el límit del desplegament, però no superar-lo.",
    },
    "files.newPartHours": {
      label: "Hores de protecció de les imatges noves en alliberar espai",
      description:
        "En alliberar espai es conserven les imatges i altres components afegits durant aquest termini que no s’han mostrat mai. Pot ser que encara s’estiguin inserint, per exemple si el navegador ha perdut la connexió. Les imatges que s’han mostrat i ja no hi són es poden eliminar immediatament. Per defecte, 24 hores.",
    },
    "files.allowFileCreation": {
      label: "Permet crear i pujar fitxers",
      description:
        "Permet als membres d’aquesta organització o grup crear documents, fulls de càlcul, presentacions i carpetes i pujar fitxers. Els fitxers existents continuen accessibles.",
    },
    "files.allowedCreationKinds": {
      label: "Tipus de fitxer que es poden crear",
      description:
        "Amb la creació activada, els membres poden crear o pujar els tipus permesos entre doc, smartdoc, sheet, slide, base, board, pdf, folder, upload. Un grup només pot restringir la llista de l’organització.",
    },
    "files.nearbyComputers": {
      label: "Permet obtenir fitxers d’ordinadors propers",
      description:
        "Permet que el client d’escriptori obtingui un fitxer sincronitzat de l’ordinador d’un company de la mateixa xarxa en lloc de baixar-lo. Cadascú ho activa al seu ordinador. El servidor autoritza cada fitxer només a qui el pot baixar i la transferència està xifrada.",
    },
  },
  "it-IT": {
    "files.publicLinks": {
      label: "Consenti link pubblici ai file",
      description:
        "Consenti ai gestori dei file di pubblicare testo in sola lettura accessibile senza effettuare l’accesso. Disattivando l’opzione vengono bloccati anche i link esistenti.",
    },
    "files.publicLinkPassword": {
      label: "Richiedi una password per i link pubblici",
      description: "Blocca i link pubblici senza password, inclusi quelli già creati.",
    },
    "files.publicLinkDays": {
      label: "Durata massima dei link pubblici in giorni",
      description: "I link creati con una durata superiore a questo limite smettono subito di funzionare.",
    },
    "files.allowSharedDriveCreation": {
      label: "Consenti la creazione di Drive condivisi",
      description:
        "Consenti ai membri dell’organizzazione, del reparto o del gruppo di creare Drive condivisi. I Drive condivisi esistenti mantengono membri e impostazioni.",
    },
    "files.allowPersonalMoveToSharedDrive": {
      label: "Consenti di spostare file personali in Drive condivisi",
      description:
        "Consenti di spostare file e cartelle da Il mio Drive a un Drive condiviso, trasferendo la proprietà al Drive condiviso. Se disattivato, è consentita solo la copia, salvo eccezioni per reparti o gruppi.",
    },
    "files.sharedDriveMaxItems": {
      label: "Numero massimo di elementi per Drive condiviso",
      description:
        "Limite totale di file e cartelle in un Drive condiviso. Il valore predefinito è 400.000, come in Google Workspace Business Plus.",
    },
    "files.sharedDriveMaxDepth": {
      label: "Profondità massima delle cartelle in un Drive condiviso",
      description:
        "Numero massimo di livelli di cartelle annidate in un Drive condiviso. Il valore predefinito è 20, come in Google Workspace Business Plus.",
    },
    "files.sharedDriveMaxMembers": {
      label: "Numero massimo di membri per Drive condiviso",
      description:
        "Numero massimo di membri attivi di un Drive condiviso. Il valore predefinito è 600, come in Google Workspace Business Plus.",
    },
    "files.maxUploadMegabytes": {
      label: "Dimensione massima di caricamento",
      description:
        "Dimensione massima per file in MB. Il valore predefinito è 1024 MB, il minimo 1 MB. Il limite dell’organizzazione non può superare quello della distribuzione.",
    },
    "files.maxPartMegabytes": {
      label: "Dimensione massima di un componente del file",
      description:
        "Dimensione massima in MB di ogni immagine o altro componente aggiuntivo al contenuto del file. Il valore predefinito è 50, il limite per le immagini di Google Sheets. L’organizzazione può ridurre il limite della distribuzione, ma non superarlo.",
    },
    "files.maxPartsPerFile": {
      label: "Numero massimo di componenti per file",
      description:
        "Numero massimo di immagini o altri componenti oltre al contenuto del file. Il valore predefinito è 15.000, il massimo di immagini per sito in Google Sites. L’organizzazione può ridurre il limite della distribuzione, ma non superarlo.",
    },
    "files.newPartHours": {
      label: "Ore di protezione delle nuove immagini durante la pulizia",
      description:
        "Liberando spazio si conservano le immagini e gli altri componenti aggiunti in questo intervallo e mai visualizzati nel contenuto. L’inserimento potrebbe essere ancora in corso, ad esempio se il browser ha perso la connessione. Le immagini già visualizzate che non compaiono più si possono eliminare subito. Il valore predefinito è 24 ore.",
    },
    "files.allowFileCreation": {
      label: "Consenti di creare e caricare file",
      description:
        "Consenti ai membri dell’organizzazione o del gruppo di creare documenti, fogli di calcolo, presentazioni, cartelle e di caricare file. I file esistenti restano accessibili.",
    },
    "files.allowedCreationKinds": {
      label: "Tipi di file che è consentito creare",
      description:
        "Se la creazione è attiva, i membri possono creare o caricare i tipi consentiti tra doc, smartdoc, sheet, slide, base, board, pdf, folder, upload. Un gruppo può solo restringere l’elenco dell’organizzazione.",
    },
    "files.nearbyComputers": {
      label: "Consenti di ricevere file dai computer vicini",
      description:
        "Consente al client desktop di ricevere un file sincronizzato dal computer di un collega nella stessa rete invece di scaricarlo dal server. Ognuno lo attiva sul proprio computer. Il server autorizza ogni file solo a chi può scaricarlo e il trasferimento è crittografato.",
    },
  },
  "pt-BR": {
    "files.publicLinks": {
      label: "Permitir links públicos de arquivos",
      description:
        "Permita que os gerentes de arquivos publiquem textos somente leitura acessíveis sem login. Desativar esta opção também bloqueia links já existentes.",
    },
    "files.publicLinkPassword": {
      label: "Exigir senha para links públicos",
      description: "Bloqueia links públicos sem senha, incluindo os já emitidos.",
    },
    "files.publicLinkDays": {
      label: "Duração máxima de links públicos em dias",
      description: "Links com validade acima desse limite param de funcionar imediatamente.",
    },
    "files.allowSharedDriveCreation": {
      label: "Permitir criar drives compartilhados",
      description:
        "Permita que os membros da organização, departamento ou grupo criem drives compartilhados. Os drives existentes mantêm seus membros e configurações.",
    },
    "files.allowPersonalMoveToSharedDrive": {
      label: "Permitir mover arquivos pessoais para drives compartilhados",
      description:
        "Permita mover arquivos e pastas de Meu Drive para um drive compartilhado, transferindo a propriedade para ele. Quando desativado, só é permitido copiar, salvo exceções de departamento ou grupo.",
    },
    "files.sharedDriveMaxItems": {
      label: "Máximo de itens por drive compartilhado",
      description: "Limite total de arquivos e pastas em um drive compartilhado. O padrão é 400.000.",
    },
    "files.sharedDriveMaxDepth": {
      label: "Profundidade máxima de pastas em um drive compartilhado",
      description: "Máximo de níveis de pastas aninhadas em um drive compartilhado. O padrão é 20.",
    },
    "files.sharedDriveMaxMembers": {
      label: "Máximo de membros por drive compartilhado",
      description: "Máximo de membros ativos em um drive compartilhado. O padrão é 600.",
    },
    "files.maxUploadMegabytes": {
      label: "Tamanho máximo do upload",
      description:
        "Tamanho máximo por arquivo em MB. O padrão é 1024 MB e o mínimo é 1 MB. O limite da organização não pode superar o da implantação.",
    },
    "files.maxPartMegabytes": {
      label: "Tamanho máximo de um componente do arquivo",
      description:
        "Tamanho máximo em MB de cada imagem ou outro componente além do conteúdo do arquivo. O padrão é 50, limite para imagens no Planilhas Google. A organização pode reduzir o limite da implantação, mas não superá-lo.",
    },
    "files.maxPartsPerFile": {
      label: "Máximo de componentes por arquivo",
      description:
        "Número máximo de imagens ou outros componentes além do conteúdo do arquivo. Por padrão, 15.000, o limite de imagens por site no Google Sites. A organização pode reduzir o limite da implantação, mas não superá-lo.",
    },
    "files.newPartHours": {
      label: "Horas de proteção de novas imagens ao liberar espaço",
      description:
        "Ao liberar espaço, as imagens e os demais componentes adicionados nesse período que nunca apareceram no conteúdo são mantidos, pois o envio pode estar em andamento (por exemplo, se o navegador perdeu a conexão). Imagens exibidas antes que não aparecem mais podem ser removidas na hora. O padrão é 24 horas.",
    },
    "files.allowFileCreation": {
      label: "Permitir criar e enviar arquivos",
      description:
        "Permita que os membros da organização ou do grupo criem documentos, planilhas, apresentações e pastas e enviem arquivos. Os arquivos existentes continuam acessíveis.",
    },
    "files.allowedCreationKinds": {
      label: "Tipos de arquivo permitidos para criação",
      description:
        "Lista de tipos de arquivo que os membros podem criar ou enviar: doc, smartdoc, sheet, slide, base, board, pdf, folder, upload. Um grupo só pode restringir a lista da organização.",
    },
    "files.nearbyComputers": {
      label: "Permitir obter arquivos de computadores próximos",
      description:
        "Permite que o cliente para computador obtenha um arquivo sincronizado do computador de um colega na mesma rede em vez de baixá-lo. Cada pessoa ativa isso no próprio computador. O servidor autoriza cada arquivo somente a quem pode baixá-lo, e a transferência é criptografada.",
    },
  },
  "ru-RU": {
    "files.publicLinks": {
      label: "Разрешить публичные ссылки на файлы",
      description:
        "Разрешить управляющим файлами публиковать текст только для чтения без входа в систему. Отключение также блокирует существующие ссылки.",
    },
    "files.publicLinkPassword": {
      label: "Требовать пароль для публичных ссылок",
      description: "Блокировать публичные ссылки без пароля, включая уже созданные.",
    },
    "files.publicLinkDays": {
      label: "Максимальный срок действия публичных ссылок (дни)",
      description: "Ссылки, срок действия которых превышает это ограничение, сразу перестают работать.",
    },
    "files.allowSharedDriveCreation": {
      label: "Разрешить создание общих дисков",
      description:
        "Разрешить участникам этой организации, отдела или группы создавать общие диски. Состав участников и настройки существующих дисков сохраняются.",
    },
    "files.allowPersonalMoveToSharedDrive": {
      label: "Разрешить перенос личных файлов на общие диски",
      description:
        "Разрешить перенос файлов и папок с «Моего диска» на общий диск с передачей ему права собственности. При отключении разрешено только копирование, кроме исключений для отдела или группы.",
    },
    "files.sharedDriveMaxItems": {
      label: "Максимум объектов на общем диске",
      description:
        "Предельное общее число файлов и папок на одном общем диске. По умолчанию 400 000, как в Google Workspace Business Plus.",
    },
    "files.sharedDriveMaxDepth": {
      label: "Максимальная вложенность папок на общем диске",
      description:
        "Максимальное число уровней вложенности папок на общем диске. По умолчанию 20, как в Google Workspace Business Plus.",
    },
    "files.sharedDriveMaxMembers": {
      label: "Максимум участников общего диска",
      description:
        "Предельное число активных участников одного общего диска. По умолчанию 600, как в Google Workspace Business Plus.",
    },
    "files.maxUploadMegabytes": {
      label: "Максимальный размер загрузки",
      description:
        "Максимальный размер файла в МБ. По умолчанию 1024 МБ, минимум 1 МБ. Лимит организации не может превышать лимит развёртывания.",
    },
    "files.maxPartMegabytes": {
      label: "Максимальный размер части файла",
      description:
        "Предельный размер в МБ одного изображения или другой части помимо основного содержимого файла. По умолчанию 50, как для изображений в Google Sheets. Организация может снизить лимит развёртывания, но не превысить его.",
    },
    "files.maxPartsPerFile": {
      label: "Максимальное число частей файла",
      description:
        "Предельное число изображений и других частей помимо основного содержимого файла. По умолчанию 15 000, как для изображений на одном сайте Google Sites. Организация может снизить лимит развёртывания, но не превысить его.",
    },
    "files.newPartHours": {
      label: "Защита новых изображений при очистке места (часы)",
      description:
        "При очистке места сохраняются изображения и другие части, добавленные за это время и ещё ни разу не показанные в документе. Вставка может быть не завершена, например из-за потери связи в браузере. Изображения, которые раньше отображались, а теперь нет, можно удалить сразу. По умолчанию 24 часа.",
    },
    "files.allowFileCreation": {
      label: "Разрешить создание и загрузку файлов",
      description:
        "Разрешить участникам этой организации или группы создавать документы, таблицы, презентации, папки и загружать файлы. Доступ к существующим файлам сохраняется.",
    },
    "files.allowedCreationKinds": {
      label: "Типы файлов, которые можно создавать",
      description:
        "При включённом создании файлов участники могут создавать или загружать разрешённые типы из списка doc, smartdoc, sheet, slide, base, board, pdf, folder, upload. Группа может только сузить список организации.",
    },
    "files.nearbyComputers": {
      label: "Разрешить получать файлы с компьютеров поблизости",
      description:
        "Позволяет настольному клиенту получать синхронизированные файлы с компьютера коллеги в той же сети вместо скачивания с сервера. Пользователи включают эту функцию на своих компьютерах самостоятельно. Сервер выдаёт разрешение на каждый файл только тем, у кого есть права на его скачивание, а передача шифруется.",
    },
  },
  "pl-PL": {
    "files.publicLinks": {
      label: "Zezwalaj na publiczne linki do plików",
      description:
        "Pozwól zarządzającym plikami publikować tekst tylko do odczytu bez logowania. Wyłączenie tej opcji blokuje również istniejące linki.",
    },
    "files.publicLinkPassword": {
      label: "Wymagaj hasła dla linków publicznych",
      description: "Po włączeniu linki publiczne bez hasła (w tym już utworzone) przestają działać.",
    },
    "files.publicLinkDays": {
      label: "Maksymalny czas ważności linku publicznego w dniach",
      description: "Linki ważne dłużej niż wskazany limit natychmiast przestają działać.",
    },
    "files.allowSharedDriveCreation": {
      label: "Zezwalaj na tworzenie dysków współdzielonych",
      description:
        "Pozwól członkom tej organizacji, działu lub grupy tworzyć dyski współdzielone. Istniejące dyski zachowają członków i ustawienia.",
    },
    "files.allowPersonalMoveToSharedDrive": {
      label: "Zezwalaj na przenoszenie plików osobistych na dyski współdzielone",
      description:
        "Pozwól przenosić pliki i foldery z Mojego dysku na dysk współdzielony wraz z prawem własności. Po wyłączeniu można tylko kopiować, chyba że obowiązuje wyjątek dla działu lub grupy.",
    },
    "files.sharedDriveMaxItems": {
      label: "Maksymalna liczba elementów na dysku współdzielonym",
      description:
        "Łączny limit plików i folderów na jednym dysku współdzielonym. Domyślnie 400 000, jak w Google Workspace Business Plus.",
    },
    "files.sharedDriveMaxDepth": {
      label: "Maksymalna głębokość folderów na dysku współdzielonym",
      description:
        "Maksymalna liczba poziomów zagnieżdżenia folderów na dysku współdzielonym. Domyślnie 20, jak w Google Workspace Business Plus.",
    },
    "files.sharedDriveMaxMembers": {
      label: "Maksymalna liczba członków dysku współdzielonego",
      description:
        "Limit aktywnych członków jednego dysku współdzielonego. Domyślnie 600, jak w Google Workspace Business Plus.",
    },
    "files.maxUploadMegabytes": {
      label: "Maksymalny rozmiar przesyłanego pliku",
      description:
        "Maksymalny rozmiar pliku w MB. Domyślnie 1024 MB, minimum 1 MB. Limit organizacji nie może przekroczyć limitu wdrożenia.",
    },
    "files.maxPartMegabytes": {
      label: "Maksymalny rozmiar części pliku",
      description:
        "Maksymalny rozmiar w MB pojedynczego obrazu lub innego elementu poza treścią pliku. Domyślnie 50 – tyle co limit obrazu w Google Sheets. Organizacja może ustawić niższy limit niż limit wdrożenia, ale nie może go przekroczyć.",
    },
    "files.maxPartsPerFile": {
      label: "Maksymalna liczba części pliku",
      description:
        "Limit obrazów lub innych części poza treścią jednego pliku. Domyślnie 15 000 – tyle co limit obrazów w jednej witrynie Google Sites. Organizacja może ustawić niższy limit niż limit wdrożenia, ale nie może go przekroczyć.",
    },
    "files.newPartHours": {
      label: "Czas ochrony nowych obrazów przy zwalnianiu miejsca (godziny)",
      description:
        "Przy zwalnianiu miejsca zachowaj obrazy i inne części dodane w tym czasie, których jeszcze nie wyświetlono w treści. Wstawianie może nadal trwać, np. po utracie połączenia przez przeglądarkę. Obrazy, które były widoczne i już ich nie ma, można usunąć od razu. Domyślnie 24 godziny.",
    },
    "files.allowFileCreation": {
      label: "Zezwalaj na tworzenie i przesyłanie plików",
      description:
        "Pozwól członkom tej organizacji lub grupy tworzyć dokumenty, arkusze, prezentacje i foldery oraz przesyłać pliki. Istniejące pliki pozostają dostępne.",
    },
    "files.allowedCreationKinds": {
      label: "Typy plików dozwolone przy tworzeniu",
      description:
        "Przy włączonym tworzeniu plików członkowie mogą tworzyć lub przesyłać dozwolone typy z listy doc, smartdoc, sheet, slide, base, board, pdf, folder, upload. Grupa może tylko zawęzić listę organizacji.",
    },
    "files.nearbyComputers": {
      label: "Zezwalaj na pobieranie plików z pobliskich komputerów",
      description:
        "Pozwala aplikacji desktopowej pobierać zsynchronizowane pliki z komputera współpracownika w tej samej sieci zamiast z serwera. Każda osoba włącza tę funkcję na własnym komputerze. Serwer zezwala na każdy plik osobno tylko osobom z uprawnieniem do pobierania, a transfer jest szyfrowany.",
    },
  },
  "sk-SK": {
    "files.publicLinks": {
      label: "Povoliť verejné odkazy na súbory",
      description:
        "Povoľte správcom súborov zverejňovať text iba na čítanie bez prihlásenia. Vypnutie zablokuje aj existujúce odkazy.",
    },
    "files.publicLinkPassword": {
      label: "Vyžadovať heslo pre verejný odkaz",
      description: "Zablokuje verejné odkazy bez hesla vrátane už vytvorených odkazov.",
    },
    "files.publicLinkDays": {
      label: "Maximálna platnosť verejného odkazu v dňoch",
      description: "Odkazy s platnosťou dlhšou ako tento limit okamžite prestanú fungovať.",
    },
    "files.allowSharedDriveCreation": {
      label: "Povoliť vytváranie zdieľaných diskov",
      description:
        "Povoľte členom tejto organizácie, oddelenia alebo skupiny vytvárať zdieľané disky. Existujúce disky si zachovajú členov a nastavenia.",
    },
    "files.allowPersonalMoveToSharedDrive": {
      label: "Povoliť presun osobných súborov na zdieľané disky",
      description:
        "Povoľte presun súborov a priečinkov z Môjho disku na zdieľaný disk s prevodom vlastníctva. Po vypnutí je možné iba kopírovanie, ak neplatí výnimka pre oddelenie alebo skupinu.",
    },
    "files.sharedDriveMaxItems": {
      label: "Najvyšší počet položiek na zdieľanom disku",
      description: "Celkový limit súborov a priečinkov na jednom zdieľanom disku (predvolene 400 000).",
    },
    "files.sharedDriveMaxDepth": {
      label: "Najväčšia hĺbka priečinkov na zdieľanom disku",
      description: "Najvyšší počet vnorených úrovní priečinkov na zdieľanom disku (predvolene 20).",
    },
    "files.sharedDriveMaxMembers": {
      label: "Najvyšší počet členov zdieľaného disku",
      description: "Najvyšší počet aktívnych členov jedného zdieľaného disku (predvolene 600).",
    },
    "files.maxUploadMegabytes": {
      label: "Najväčšia veľkosť nahrávaného súboru",
      description:
        "Najväčšia veľkosť súboru v MB. Predvolene 1024 MB, najmenej 1 MB. Limit organizácie nesmie presiahnuť limit nasadenia.",
    },
    "files.maxPartMegabytes": {
      label: "Najväčšia veľkosť časti súboru",
      description:
        "Najväčšia veľkosť jedného obrázka alebo inej časti okrem obsahu súboru v MB. Predvolene 50, čo je limit obrázka v Google Sheets. Organizácia môže limit nasadenia znížiť, ale nie prekročiť.",
    },
    "files.maxPartsPerFile": {
      label: "Najvyšší počet častí súboru",
      description:
        "Najvyšší počet obrázkov alebo iných častí okrem obsahu súboru. Predvolene 15 000, čo je limit obrázkov na jednom webe v Google Sites. Organizácia môže limit nasadenia znížiť, ale nie prekročiť.",
    },
    "files.newPartHours": {
      label: "Ochrana nových obrázkov pri uvoľňovaní miesta (hodiny)",
      description:
        "Pri uvoľňovaní miesta sa zachovajú obrázky a iné časti pridané počas tohto počtu hodín, ktoré sa v obsahu ešte nezobrazili. Možno sa ešte nahrávajú, napríklad z odpojeného prehliadača. Obrázky, ktoré sa predtým zobrazovali a už sa nezobrazujú, možno odstrániť ihneď. Predvolene 24.",
    },
    "files.allowFileCreation": {
      label: "Povoliť vytváranie a nahrávanie súborov",
      description:
        "Povoľte členom organizácie alebo skupiny vytvárať dokumenty, tabuľky, prezentácie a priečinky a nahrávať súbory. Po vypnutí zostanú existujúce súbory naďalej dostupné.",
    },
    "files.allowedCreationKinds": {
      label: "Povolené typy nových súborov",
      description:
        "Zoznam typov súborov, ktoré môžu členovia vytvárať alebo nahrávať: doc, smartdoc, sheet, slide, base, board, pdf, folder, upload. Skupina môže povolenia organizácie iba zúžiť.",
    },
    "files.nearbyComputers": {
      label: "Povoliť preberanie súborov z počítačov v okolí",
      description:
        "Umožňuje počítačovému klientovi prevziať synchronizovaný súbor z počítača kolegu v rovnakej sieti namiesto sťahovania zo servera. Každý si to zapína na vlastnom počítači. Server povolí každý súbor iba tomu, kto si ho smie stiahnuť, a prenos je šifrovaný.",
    },
  },
  "id-ID": {
    "files.publicLinks": {
      label: "Izinkan tautan publik untuk file",
      description:
        "Izinkan pengelola file menerbitkan teks baca saja tanpa perlu masuk. Menonaktifkan opsi ini juga memblokir tautan yang sudah ada.",
    },
    "files.publicLinkPassword": {
      label: "Wajibkan kata sandi untuk tautan publik",
      description: "Blokir tautan publik tanpa kata sandi, termasuk tautan yang sudah dibuat.",
    },
    "files.publicLinkDays": {
      label: "Masa berlaku maksimum tautan publik (hari)",
      description: "Tautan yang dibuat melebihi batas ini langsung berhenti berfungsi.",
    },
    "files.allowSharedDriveCreation": {
      label: "Izinkan pembuatan drive bersama",
      description:
        "Izinkan anggota organisasi, departemen, atau grup ini membuat drive bersama. Anggota dan setelan drive yang ada tetap sama.",
    },
    "files.allowPersonalMoveToSharedDrive": {
      label: "Izinkan pemindahan file pribadi ke drive bersama",
      description:
        "Izinkan pemindahan file dan folder dari Drive Saya ke drive bersama beserta kepemilikannya. Jika nonaktif, hanya penyalinan yang diizinkan kecuali ada pengecualian untuk departemen atau grup.",
    },
    "files.sharedDriveMaxItems": {
      label: "Jumlah maksimum item per drive bersama",
      description:
        "Batas total file dan folder dalam satu drive bersama. Defaultnya 400.000, sama seperti Google Workspace Business Plus.",
    },
    "files.sharedDriveMaxDepth": {
      label: "Kedalaman maksimum folder di drive bersama",
      description:
        "Batas kedalaman folder bertingkat di drive bersama. Defaultnya 20, sama seperti Google Workspace Business Plus.",
    },
    "files.sharedDriveMaxMembers": {
      label: "Jumlah maksimum anggota per drive bersama",
      description:
        "Batas anggota aktif di satu drive bersama. Defaultnya 600, sama seperti Google Workspace Business Plus.",
    },
    "files.maxUploadMegabytes": {
      label: "Ukuran unggahan maksimum",
      description:
        "Ukuran maksimum per file dalam MB. Defaultnya 1024 MB dan minimumnya 1 MB. Batas organisasi tidak boleh melebihi batas penerapan.",
    },
    "files.maxPartMegabytes": {
      label: "Ukuran maksimum bagian file",
      description:
        "Ukuran maksimum dalam MB untuk satu gambar atau bagian lain di luar isi file. Defaultnya 50, batas ukuran gambar di Google Sheets. Organisasi dapat menetapkan batas yang lebih rendah daripada batas penerapan, tetapi tidak boleh melampauinya.",
    },
    "files.maxPartsPerFile": {
      label: "Jumlah maksimum bagian per file",
      description:
        "Jumlah maksimum gambar atau bagian lain di luar isi satu file. Defaultnya 15.000, batas gambar per situs di Google Sites. Organisasi dapat menetapkan batas yang lebih rendah daripada batas penerapan, tetapi tidak boleh melampauinya.",
    },
    "files.newPartHours": {
      label: "Durasi perlindungan gambar baru saat mengosongkan ruang (jam)",
      description:
        "Saat mengosongkan ruang, gambar atau bagian lain yang ditambahkan dalam rentang ini dan belum pernah ditampilkan tetap disimpan. Penyisipan mungkin masih berlangsung, misalnya karena browser terputus. Gambar yang pernah tampil dan kini tidak muncul dapat segera dihapus. Defaultnya 24 jam.",
    },
    "files.allowFileCreation": {
      label: "Izinkan pembuatan dan pengunggahan file",
      description:
        "Izinkan anggota organisasi atau grup ini membuat dokumen, spreadsheet, presentasi, dan folder serta mengunggah file. File yang sudah ada tetap dapat diakses.",
    },
    "files.allowedCreationKinds": {
      label: "Jenis file yang boleh dibuat",
      description:
        "Saat pembuatan file aktif, anggota dapat membuat atau mengunggah jenis yang diizinkan dari doc, smartdoc, sheet, slide, base, board, pdf, folder, upload. Grup hanya dapat mempersempit daftar organisasi.",
    },
    "files.nearbyComputers": {
      label: "Izinkan pengambilan file dari komputer di sekitar",
      description:
        "Izinkan klien desktop mengambil file yang disinkronkan dari komputer rekan kerja di jaringan yang sama, alih-alih mengunduhnya dari server. Setiap orang mengaktifkannya di komputer masing-masing. Server mengizinkan setiap file hanya untuk pengguna yang berhak mengunduhnya, dan transfernya dienkripsi.",
    },
  },
  "vi-VN": {
    "files.publicLinks": {
      label: "Cho phép liên kết công khai cho tệp",
      description:
        "Cho phép người quản lý tệp chia sẻ công khai bản văn bản chỉ đọc mà người xem không cần đăng nhập. Khi tắt, các liên kết hiện có cũng bị chặn.",
    },
    "files.publicLinkPassword": {
      label: "Yêu cầu mật khẩu cho liên kết công khai",
      description:
        "Khi bật, các liên kết công khai chưa đặt mật khẩu sẽ không truy cập được, bao gồm cả liên kết hiện có.",
    },
    "files.publicLinkDays": {
      label: "Số ngày hiệu lực tối đa của liên kết công khai",
      description: "Các liên kết có thời hạn dài hơn giới hạn này sẽ ngừng hoạt động ngay lập tức.",
    },
    "files.allowSharedDriveCreation": {
      label: "Cho phép tạo bộ nhớ dùng chung",
      description:
        "Cho phép thành viên của tổ chức, phòng ban hoặc nhóm này tạo bộ nhớ dùng chung. Các bộ nhớ dùng chung hiện có giữ nguyên thành viên và cài đặt.",
    },
    "files.allowPersonalMoveToSharedDrive": {
      label: "Cho phép chuyển tệp cá nhân sang bộ nhớ dùng chung",
      description:
        "Cho phép chuyển tệp và thư mục từ Drive của tôi sang bộ nhớ dùng chung, chuyển cả quyền sở hữu cho bộ nhớ dùng chung đó. Khi tắt, chỉ được sao chép trừ khi có ngoại lệ cho phòng ban hoặc nhóm.",
    },
    "files.sharedDriveMaxItems": {
      label: "Số mục tối đa cho mỗi bộ nhớ dùng chung",
      description:
        "Giới hạn tổng số tệp và thư mục trong một bộ nhớ dùng chung. Mặc định là 400.000, như Google Workspace Business Plus.",
    },
    "files.sharedDriveMaxDepth": {
      label: "Độ sâu thư mục tối đa trong bộ nhớ dùng chung",
      description:
        "Số cấp thư mục lồng nhau tối đa trong một bộ nhớ dùng chung. Mặc định là 20, như Google Workspace Business Plus.",
    },
    "files.sharedDriveMaxMembers": {
      label: "Số thành viên tối đa cho mỗi bộ nhớ dùng chung",
      description:
        "Số thành viên hoạt động tối đa trong một bộ nhớ dùng chung. Mặc định là 600, như Google Workspace Business Plus.",
    },
    "files.maxUploadMegabytes": {
      label: "Kích thước tệp tải lên tối đa",
      description:
        "Kích thước tối đa mỗi tệp tính bằng MB. Mặc định 1024 MB, tối thiểu 1 MB. Giới hạn của tổ chức không được vượt quá giới hạn triển khai.",
    },
    "files.maxPartMegabytes": {
      label: "Kích thước tối đa của một thành phần tệp",
      description:
        "Kích thước tối đa tính bằng MB của từng ảnh hoặc thành phần khác ngoài nội dung tệp. Mặc định là 50, bằng giới hạn ảnh của Google Sheets. Tổ chức có thể đặt thấp hơn nhưng không vượt quá giới hạn triển khai.",
    },
    "files.maxPartsPerFile": {
      label: "Số thành phần tối đa mỗi tệp",
      description:
        "Số ảnh hoặc thành phần khác tối đa ngoài nội dung mỗi tệp. Mặc định là 15.000, bằng giới hạn ảnh mỗi trang web trong Google Sites. Tổ chức có thể đặt thấp hơn nhưng không vượt quá giới hạn triển khai.",
    },
    "files.newPartHours": {
      label: "Số giờ bảo vệ ảnh mới khi giải phóng dung lượng",
      description:
        "Khi giải phóng dung lượng, các ảnh hoặc thành phần khác được thêm trong khoảng thời gian này và chưa từng hiển thị trong nội dung sẽ được giữ lại. Có thể chúng vẫn đang được chèn, chẳng hạn khi trình duyệt mất kết nối. Ảnh từng hiển thị nhưng không còn xuất hiện có thể bị xóa ngay. Mặc định là 24 giờ.",
    },
    "files.allowFileCreation": {
      label: "Cho phép tạo và tải tệp lên",
      description:
        "Cho phép thành viên tổ chức hoặc nhóm này tạo tài liệu, trang tính, trang trình bày, thư mục và tải tệp lên. Khi tắt, các tệp hiện có vẫn truy cập được.",
    },
    "files.allowedCreationKinds": {
      label: "Loại tệp được phép tạo",
      description:
        "Khi bật tính năng tạo tệp, thành viên có thể tạo hoặc tải lên các loại được phép trong danh sách doc, smartdoc, sheet, slide, base, board, pdf, folder, upload. Nhóm chỉ được thu hẹp danh sách của tổ chức.",
    },
    "files.nearbyComputers": {
      label: "Cho phép lấy tệp từ máy tính ở gần",
      description:
        "Cho phép ứng dụng máy tính lấy tệp đã đồng bộ từ máy tính của đồng nghiệp trong cùng mạng thay vì tải xuống. Mỗi người tự bật trên máy tính của mình. Máy chủ chỉ cho phép từng tệp đối với người có quyền tải xuống và quá trình truyền được mã hóa.",
    },
  },
  "ar-SA": {
    "files.publicLinks": {
      label: "السماح بالروابط العامة للملفات",
      description:
        "اسمح لمديري الملفات بنشر نص عام للقراءة فقط يمكن للزوار عرضه دون تسجيل الدخول. يؤدي إيقاف هذا الخيار إلى تعطيل الروابط الحالية أيضًا.",
    },
    "files.publicLinkPassword": {
      label: "اشتراط كلمة مرور للرابط العام",
      description: "عند التفعيل، يتعذّر الوصول إلى الروابط العامة غير المحمية بكلمة مرور، بما في ذلك الروابط الحالية.",
    },
    "files.publicLinkDays": {
      label: "أقصى مدة صلاحية للرابط العام بالأيام",
      description: "تتوقف الروابط التي تتجاوز مدة صلاحيتها هذا الحد عن العمل فورًا.",
    },
    "files.allowSharedDriveCreation": {
      label: "السماح بإنشاء مساحات تخزين مشتركة",
      description:
        "اسمح لأعضاء هذه المؤسسة أو القسم أو المجموعة بإنشاء مساحات تخزين مشتركة. تحتفظ المساحات الحالية بأعضائها وإعداداتها.",
    },
    "files.allowPersonalMoveToSharedDrive": {
      label: "السماح بنقل الملفات الشخصية إلى مساحات التخزين المشتركة",
      description:
        "اسمح بنقل الملفات والمجلدات من «ملفاتي» إلى مساحة تخزين مشتركة تنتقل إليها ملكيتها. عند التعطيل يُسمح بالنسخ فقط ما لم ينطبق استثناء لقسم أو مجموعة.",
    },
    "files.sharedDriveMaxItems": {
      label: "أقصى عدد للعناصر في مساحة التخزين المشتركة",
      description:
        "الحد الأقصى لإجمالي الملفات والمجلدات في مساحة تخزين مشتركة واحدة. القيمة الافتراضية 400,000 كما في Google Workspace Business Plus.",
    },
    "files.sharedDriveMaxDepth": {
      label: "أقصى عمق للمجلدات في مساحة التخزين المشتركة",
      description:
        "الحد الأقصى لمستويات المجلدات المتداخلة في مساحة تخزين مشتركة. القيمة الافتراضية 20 كما في Google Workspace Business Plus.",
    },
    "files.sharedDriveMaxMembers": {
      label: "أقصى عدد للأعضاء في مساحة التخزين المشتركة",
      description:
        "الحد الأقصى لعدد الأعضاء النشطين في مساحة تخزين مشتركة واحدة. القيمة الافتراضية 600 كما في Google Workspace Business Plus.",
    },
    "files.maxUploadMegabytes": {
      label: "أقصى حجم للملف المرفوع",
      description:
        "أقصى حجم لكل ملف بوحدة MB. القيمة الافتراضية 1024 MB والحد الأدنى 1 MB. لا يمكن أن يتجاوز حد المؤسسة حد النشر.",
    },
    "files.maxPartMegabytes": {
      label: "أقصى حجم لمكوّن الملف",
      description:
        "أقصى حجم بوحدة MB لصورة واحدة أو مكوّن آخر مرفق بمحتوى الملف. القيمة الافتراضية 50، وهي حد حجم الصور في Google Sheets. يمكن للمؤسسة تعيين حد أقل من حد النشر، ولا يمكنها تجاوزه.",
    },
    "files.maxPartsPerFile": {
      label: "أقصى عدد للمكوّنات في الملف",
      description:
        "أقصى عدد للصور أو المكوّنات الأخرى المرفقة بمحتوى الملف. القيمة الافتراضية 15,000، وهي حد الصور لموقع واحد في Google Sites. يمكن للمؤسسة تعيين حد أقل من حد النشر، ولا يمكنها تجاوزه.",
    },
    "files.newPartHours": {
      label: "ساعات حماية الصور الجديدة عند إخلاء المساحة",
      description:
        "عند إخلاء مساحة الملف، يُحتفَظ بالصور والمكوّنات الأخرى التي أُضيفت خلال هذه المدة ولم تظهر في المحتوى مطلقًا؛ إذ قد يكون إدراجها لا يزال قيد الإتمام، كما في حال انقطاع اتصال المتصفّح. أما الصور التي ظهرت سابقًا ولم تعد ظاهرة فيمكن حذفها فورًا. القيمة الافتراضية 24 ساعة.",
    },
    "files.allowFileCreation": {
      label: "السماح بإنشاء الملفات ورفعها",
      description:
        "اسمح لأعضاء هذه المؤسسة أو المجموعة بإنشاء مستندات وجداول بيانات وعروض تقديمية ومجلدات ورفع الملفات. تظل الملفات الحالية متاحة.",
    },
    "files.allowedCreationKinds": {
      label: "أنواع الملفات المسموح بإنشائها",
      description:
        "عند تفعيل إنشاء الملفات، يمكن للأعضاء إنشاء الأنواع المسموحة أو رفعها من القائمة doc, smartdoc, sheet, slide, base, board, pdf, folder, upload. لا يمكن للمجموعة إلا تقييد قائمة المؤسسة.",
    },
    "files.nearbyComputers": {
      label: "السماح بالحصول على الملفات من أجهزة الكمبيوتر القريبة",
      description:
        "يتيح لعميل سطح المكتب الحصول على ملف متزامن من جهاز كمبيوتر زميل على الشبكة نفسها بدلًا من تنزيله. يفعّل كل شخص ذلك على جهازه. ولا يسمح الخادم بكل ملف إلا لمن يحق له تنزيله، ويكون النقل مشفّرًا بالكامل.",
    },
  },
  "fa-IR": {
    "files.publicLinks": {
      label: "اجازه پیوند عمومی برای فایل‌ها",
      description:
        "به مدیران فایل اجازه دهید متن فقط‌خواندنی را بدون نیاز به ورود منتشر کنند. خاموش کردن این گزینه پیوندهای موجود را هم مسدود می‌کند.",
    },
    "files.publicLinkPassword": {
      label: "الزامی بودن گذرواژه برای پیوند عمومی",
      description: "مسدود کردن پیوندهای عمومی بدون گذرواژه، از جمله پیوندهای صادرشدهٔ قبلی.",
    },
    "files.publicLinkDays": {
      label: "حداکثر مدت اعتبار پیوند عمومی به روز",
      description: "پیوندهایی که بیش از این سقف صادر شده باشند فوراً از کار می‌افتند.",
    },
    "files.allowSharedDriveCreation": {
      label: "اجازه ایجاد درایو اشتراکی",
      description:
        "به اعضای سازمان، بخش یا گروه اجازه ایجاد درایو اشتراکی بدهید. اعضا و تنظیمات درایوهای موجود حفظ می‌شوند.",
    },
    "files.allowPersonalMoveToSharedDrive": {
      label: "اجازه انتقال فایل‌های شخصی به درایوهای اشتراکی",
      description:
        "انتقال فایل‌ها و پوشه‌ها از «درایو من» به درایو اشتراکی را همراه با انتقال مالکیت به آن مجاز کنید. در صورت خاموش بودن، جز در موارد استثنای بخش یا گروه فقط کپی مجاز است.",
    },
    "files.sharedDriveMaxItems": {
      label: "حداکثر تعداد موارد در هر درایو اشتراکی",
      description:
        "سقف مجموع فایل‌ها و پوشه‌ها در یک درایو اشتراکی. مقدار پیش‌فرض مانند Google Workspace Business Plus برابر ۴۰۰٬۰۰۰ است.",
    },
    "files.sharedDriveMaxDepth": {
      label: "حداکثر عمق پوشه‌ها در درایو اشتراکی",
      description:
        "حداکثر تعداد سطح‌های پوشه‌های تودرتو در درایو اشتراکی. مقدار پیش‌فرض مانند Google Workspace Business Plus برابر ۲۰ است.",
    },
    "files.sharedDriveMaxMembers": {
      label: "حداکثر تعداد اعضای هر درایو اشتراکی",
      description:
        "سقف تعداد اعضای فعال در یک درایو اشتراکی. مقدار پیش‌فرض مانند Google Workspace Business Plus برابر ۶۰۰ است.",
    },
    "files.maxUploadMegabytes": {
      label: "حداکثر اندازه فایل بارگذاری‌شده",
      description:
        "حداکثر اندازهٔ هر فایل بر حسب مگابایت. مقدار پیش‌فرض ۱۰۲۴ مگابایت و حداقل ۱ مگابایت است. سقف سازمان نمی‌تواند از سقف استقرار بیشتر باشد.",
    },
    "files.maxPartMegabytes": {
      label: "حداکثر اندازه هر جزء فایل",
      description:
        "حداکثر اندازهٔ هر تصویر یا جزء دیگر افزون بر محتوای فایل بر حسب مگابایت. مقدار پیش‌فرض ۵۰ و برابر با سقف اندازهٔ تصویر در Google Sheets است. سازمان می‌تواند سقف استقرار را کاهش دهد اما نمی‌تواند از آن فراتر برود.",
    },
    "files.maxPartsPerFile": {
      label: "حداکثر تعداد اجزای هر فایل",
      description:
        "حداکثر تعداد تصویرها یا اجزای دیگر افزون بر محتوای هر فایل. مقدار پیش‌فرض ۱۵٬۰۰۰ و برابر با سقف تعداد تصویرهای هر سایت در Google Sites است. سازمان می‌تواند سقف استقرار را کاهش دهد اما نمی‌تواند از آن فراتر برود.",
    },
    "files.newPartHours": {
      label: "مدت محافظت از تصاویر جدید هنگام آزادسازی فضا (ساعت)",
      description:
        "هنگام آزادسازی فضا، تصاویر و اجزایی که در این مدت اضافه شده‌اند و هنوز در محتوا نمایش نیافته‌اند حفظ می‌شوند. شاید درج آن‌ها هنوز کامل نشده باشد، مثلاً به‌دلیل قطع ارتباط مرورگر. تصاویر قبلاً نمایش‌داده‌شده که دیگر دیده نمی‌شوند فوراً قابل حذف‌اند. پیش‌فرض ۲۴ ساعت است.",
    },
    "files.allowFileCreation": {
      label: "اجازه ایجاد و بارگذاری فایل‌ها",
      description:
        "به اعضای این سازمان یا گروه اجازه دهید سند، صفحه‌گسترده، ارائه و پوشه ایجاد و فایل بارگذاری کنند. فایل‌های موجود همچنان در دسترس می‌مانند.",
    },
    "files.allowedCreationKinds": {
      label: "انواع فایل مجاز برای ایجاد",
      description:
        "وقتی ایجاد فایل فعال است، اعضا می‌توانند انواع مجاز از فهرست doc, smartdoc, sheet, slide, base, board, pdf, folder, upload را ایجاد یا بارگذاری کنند. گروه فقط می‌تواند فهرست سازمان را محدودتر کند.",
    },
    "files.nearbyComputers": {
      label: "اجازه دریافت فایل از رایانه‌های نزدیک",
      description:
        "به برنامه دسکتاپ اجازه می‌دهد فایل همگام‌شده را به‌جای بارگیری، از رایانهٔ یکی از همکاران در همان شبکه دریافت کند. هر شخص آن را در رایانه خود روشن می‌کند. سرور هر فایل را فقط برای کسی مجاز می‌کند که اجازه بارگیری آن را دارد و انتقال رمزگذاری می‌شود.",
    },
  },
} satisfies Record<string, typeof zhCN>;
