import zhCN from "./settings.zh-CN.ts";

export default {
  "zh-CN": zhCN,
  "zh-TW": {
    "recording.allowed": {
      label: "允許錄製",
      description: "允許獲授權的主辦人錄製通話。即使部署設定允許錄製，組織仍可關閉這項功能。",
    },
    "recording.outputFormat": {
      label: "會議錄製格式",
      description:
        "為所有組織的新錄製內容選擇合成影片格式。處理完成後只保留一份經過驗證的會議回放。純音訊合成使用 Ogg 格式。",
      options: { mp4: "MP4（H.264 + Opus）", webm: "WebM（VP8 + Opus）" },
    },
    "recording.autoStart": {
      label: "自動錄製會議",
      description:
        "允許錄製時，主辦人或共同主辦人建立媒體連線後，自動錄製麥克風、攝影機和共用螢幕。停止後只有主辦人可手動重新開始。",
    },
    "recording.quality": {
      label: "共用螢幕錄製畫質",
      description: "影片和共用螢幕的預設錄製畫質：標準 720p、高畫質 1080p，或高細節共用螢幕（適合投影片和文字）。",
      options: { standard: "標準（720p）", high: "高畫質（1080p）", screen_hd: "高細節共用螢幕（1080p）" },
    },
    "recording.recorderRegion": {
      label: "錄製服務所在區域",
      description:
        "請使用「管理控制台 › 帳號 › 資料區域」中的名稱指定錄製服務執行的區域。若留空，限制資料處理或儲存地點的組織將無法錄製。",
    },
    "recording.retentionDays": {
      label: "錄製內容保留天數",
      description: "錄製內容最多保留的天數。組織可縮短部署設定的期限。留空表示此處不設期限。",
    },
    "recording.recorderUrl": {
      label: "錄製服務位址",
      description: "錄製服務的內部 HTTP 或 HTTPS 位址。留空時無法錄製，通話不受影響。",
    },
    "recording.recorderSecret": {
      label: "錄製服務密鑰",
      description: "工作區與錄製服務間驗證要求的共用密鑰，至少 32 位元組。",
    },
    "recording.recorderTimeoutSeconds": {
      label: "錄製服務逾時（秒）",
      description: "工作區等待錄製服務回應單次要求的最長秒數。",
    },
    "recording.exitAddresses": {
      label: "允許接收錄製媒體串流的位址",
      description:
        "錄製服務可要求媒體服務傳送串流的目的地，請填寫 IP 位址或 IPv4 網段，例如 10.0.4.0/24。跨主機傳輸使用 SRTP。",
    },
    "recording.transcription": {
      label: "自動轉錄錄製內容",
      description: "選擇在錄製結束後不自動轉錄、僅轉錄完整錄製內容，或也轉錄部分錄製內容。預設不自動轉錄。",
      options: { off: "關閉", ready: "僅限完整錄製", "ready-or-partial": "完整或部分錄製" },
    },
  },
  "zh-HK": {
    "recording.allowed": {
      label: "允許錄製",
      description: "允許獲授權的主持人錄製通話。即使部署設定允許錄製，機構仍可關閉此功能。",
    },
    "recording.outputFormat": {
      label: "會議錄製格式",
      description: "為所有機構的新錄製內容選擇合成影片格式。處理後只保留一份經驗證的會議重播。純音訊合成使用 Ogg。",
      options: { mp4: "MP4（H.264 + Opus）", webm: "WebM（VP8 + Opus）" },
    },
    "recording.autoStart": {
      label: "自動錄製會議",
      description:
        "允許錄製時，主持人或聯席主持人建立媒體連接後，自動錄製咪高峰、攝影機和分享畫面。停止後只有主持人可手動重新開始。",
    },
    "recording.quality": {
      label: "分享畫面錄製畫質",
      description: "影片和分享畫面的預設錄製畫質，可選標準 720p、高清 1080p，或適合簡報和文字的高細節分享畫面。",
      options: { standard: "標準（720p）", high: "高清（1080p）", screen_hd: "高細節分享畫面（1080p）" },
    },
    "recording.recorderRegion": {
      label: "錄製服務所在區域",
      description:
        "請使用「管理控制台 › 帳戶 › 資料區域」中的名稱指定錄製服務運行的區域。若留空，限制數據處理或儲存地點的機構將無法錄製。",
    },
    "recording.retentionDays": {
      label: "錄製內容保留天數",
      description: "錄製內容最多保留的天數。機構可縮短部署設定的期限。留空表示此處不設期限。",
    },
    "recording.recorderUrl": {
      label: "錄製服務地址",
      description: "錄製服務的內部 HTTP 或 HTTPS 地址。留空時無法錄製，通話不受影響。",
    },
    "recording.recorderSecret": {
      label: "錄製服務密鑰",
      description: "工作區與錄製服務之間驗證請求的共享密鑰，至少 32 位元組。",
    },
    "recording.recorderTimeoutSeconds": {
      label: "錄製服務逾時（秒）",
      description: "工作區等待錄製服務回應單次請求的最長秒數。",
    },
    "recording.exitAddresses": {
      label: "允許接收錄製媒體串流的地址",
      description:
        "錄製服務可要求媒體服務傳送串流的目的地，請填寫 IP 地址或 IPv4 網段，例如 10.0.4.0/24。跨主機傳輸使用 SRTP。",
    },
    "recording.transcription": {
      label: "自動轉錄錄製內容",
      description: "選擇在錄製結束後不自動轉錄、僅轉錄完整錄製內容，或也轉錄部分錄製內容。預設不自動轉錄。",
      options: { off: "關閉", ready: "僅限完整錄製", "ready-or-partial": "完整或部分錄製" },
    },
  },
  "ja-JP": {
    "recording.allowed": {
      label: "録画を許可",
      description: "権限のある主催者が通話を録画できます。環境全体で録画が許可されていても、組織で無効にできます。",
    },
    "recording.outputFormat": {
      label: "会議の録画形式",
      description:
        "全組織の新しい録画の合成動画形式を選択します。処理後は検証済みの再生用動画を 1 つだけ保持します。音声のみの合成には Ogg を使用します。",
      options: { mp4: "MP4（H.264 + Opus）", webm: "WebM（VP8 + Opus）" },
    },
    "recording.autoStart": {
      label: "会議を自動録画",
      description:
        "録画が許可されている場合、主催者または共同主催者がメディアに接続すると、マイク、カメラ、共有画面の録画が自動で始まります。停止後の再開は主催者の手動操作が必要です。",
    },
    "recording.quality": {
      label: "共有画面の録画画質",
      description:
        "動画と共有画面の既定の録画画質です。標準の 720p、高画質の 1080p、スライドや文字を鮮明に録画する高精細な共有画面から選びます。",
      options: { standard: "標準（720p）", high: "高画質（1080p）", screen_hd: "高精細な共有画面（1080p）" },
    },
    "recording.recorderRegion": {
      label: "録画サービスのリージョン",
      description:
        "録画サービスの稼働リージョンを「管理コンソール › アカウント › データリージョン」の名前で指定します。空欄の場合、データの処理場所や保存場所を制限する組織では録画できません。",
    },
    "recording.retentionDays": {
      label: "録画の保持日数",
      description: "録画を保持する最長日数です。組織は環境全体の上限を短縮できます。空欄の場合、ここでは制限しません。",
    },
    "recording.recorderUrl": {
      label: "録画サービスのアドレス",
      description:
        "録画サービスの内部 HTTP または HTTPS アドレスです。空欄の場合、録画は未設定と表示されますが、通話は継続します。",
    },
    "recording.recorderSecret": {
      label: "録画サービスのシークレット",
      description: "ワークスペースと録画サービスの間でリクエストを認証する 32 バイト以上の共有シークレットです。",
    },
    "recording.recorderTimeoutSeconds": {
      label: "録画サービスのタイムアウト（秒）",
      description: "ワークスペースがリクエストごとに録画サービスの応答を待つ最長秒数です。",
    },
    "recording.exitAddresses": {
      label: "録画ストリームの送信許可先",
      description:
        "録画サービスがメディアサービスに送信先として指定できる IP アドレスと IPv4 ネットワーク（例: 10.0.4.0/24）です。別のホストへの送信には SRTP を使います。",
    },
    "recording.transcription": {
      label: "録画の自動文字起こし",
      description:
        "録画終了後に自動で文字起こしをしないか、完全な録画のみ行うか、部分的な録画も含めるかを選べます。既定はオフです。",
      options: { off: "オフ", ready: "完全な録画のみ", "ready-or-partial": "完全な録画と部分的な録画" },
    },
  },
  "ko-KR": {
    "recording.allowed": {
      label: "녹화 허용",
      description:
        "권한이 있는 호스트가 통화를 녹화할 수 있습니다. 배포 환경에서 녹화를 허용해도 조직에서 끌 수 있습니다.",
    },
    "recording.outputFormat": {
      label: "회의 녹화 형식",
      description:
        "모든 조직의 새 녹화에 사용할 합성 동영상 형식을 선택합니다. 처리 후 검증된 녹화 파일 한 개만 보관합니다. 오디오만 합성할 때는 Ogg를 사용합니다.",
      options: { mp4: "MP4 (H.264 + Opus)", webm: "WebM (VP8 + Opus)" },
    },
    "recording.autoStart": {
      label: "회의 자동 녹화",
      description:
        "녹화가 허용되면 호스트나 공동 호스트가 미디어에 연결할 때 마이크, 카메라, 공유 화면을 자동으로 녹화합니다. 중지 후에는 호스트가 직접 다시 시작해야 합니다.",
    },
    "recording.quality": {
      label: "공유 화면 녹화 화질",
      description:
        "동영상과 공유 화면의 기본 녹화 화질입니다. 표준 720p, 고화질 1080p 또는 슬라이드와 텍스트가 선명한 고정밀 공유 화면을 선택합니다.",
      options: { standard: "표준(720p)", high: "고화질(1080p)", screen_hd: "고정밀 공유 화면(1080p)" },
    },
    "recording.recorderRegion": {
      label: "녹화 서비스 리전",
      description:
        "관리 콘솔 › 계정 › 데이터 리전에 표시된 이름으로 녹화 서비스 리전을 지정합니다. 비워 두면 데이터 처리 또는 저장 위치를 제한하는 조직은 녹화할 수 없습니다.",
    },
    "recording.retentionDays": {
      label: "녹화 보관 일수",
      description:
        "녹화를 보관할 최대 일수입니다. 조직은 배포 환경의 기간을 단축할 수 있습니다. 비워 두면 여기서는 제한하지 않습니다.",
    },
    "recording.recorderUrl": {
      label: "녹화 서비스 주소",
      description:
        "녹화 서비스의 내부 HTTP 또는 HTTPS 주소입니다. 비워 두면 녹화가 구성되지 않았다고 표시되며 통화는 계속됩니다.",
    },
    "recording.recorderSecret": {
      label: "녹화 서비스 보안 비밀",
      description: "워크스페이스와 녹화 서비스 간 요청을 인증하는 32바이트 이상의 공유 보안 비밀입니다.",
    },
    "recording.recorderTimeoutSeconds": {
      label: "녹화 서비스 제한 시간(초)",
      description: "요청마다 워크스페이스가 녹화 서비스 응답을 기다리는 최대 시간(초)입니다.",
    },
    "recording.exitAddresses": {
      label: "녹화 미디어 스트림 수신 허용 주소",
      description:
        "녹화 서비스가 미디어 서비스에 전송 대상으로 요청할 수 있는 IP 주소 또는 IPv4 네트워크(예: 10.0.4.0/24)입니다. 호스트 간 전송에는 SRTP를 사용합니다.",
    },
    "recording.transcription": {
      label: "녹화 자동 텍스트 변환",
      description:
        "녹화 종료 후 자동 변환을 끄거나, 전체 녹화만 변환하거나, 부분 녹화도 포함할 수 있습니다. 기본적으로 꺼져 있습니다.",
      options: { off: "끄기", ready: "전체 녹화만", "ready-or-partial": "전체 또는 부분 녹화" },
    },
  },
  "fr-FR": {
    "recording.allowed": {
      label: "Autoriser l’enregistrement",
      description:
        "Permet aux organisateurs autorisés d’enregistrer les appels. L’organisation peut désactiver l’enregistrement même si le déploiement l’autorise.",
    },
    "recording.outputFormat": {
      label: "Format d’enregistrement des réunions",
      description:
        "Format vidéo combiné des nouveaux enregistrements pour toutes les organisations. Une seule version vérifiée est conservée après traitement. Les mixages audio seuls utilisent Ogg.",
      options: { mp4: "MP4 (H.264 + Opus)", webm: "WebM (VP8 + Opus)" },
    },
    "recording.autoStart": {
      label: "Enregistrer automatiquement les réunions",
      description:
        "Si l’enregistrement est autorisé, les micros, caméras et écrans partagés sont enregistrés dès la connexion multimédia d’un organisateur ou coorganisateur. Après un arrêt, seul un organisateur peut relancer l’enregistrement manuellement.",
    },
    "recording.quality": {
      label: "Qualité d’enregistrement des écrans partagés",
      description:
        "Qualité par défaut pour les vidéos et écrans partagés. Standard 720p, haute 1080p ou écran partagé détaillé pour des diapositives et textes nets.",
      options: { standard: "Standard (720p)", high: "Haute (1080p)", screen_hd: "Écran partagé détaillé (1080p)" },
    },
    "recording.recorderRegion": {
      label: "Région du service d’enregistrement",
      description:
        "Région du service d’enregistrement indiquée sous Console d’administration › Compte › Régions de données. Si elle est vide, les organisations limitant les lieux de traitement ou de stockage des données ne peuvent pas enregistrer.",
    },
    "recording.retentionDays": {
      label: "Durée de conservation des enregistrements (jours)",
      description:
        "Nombre maximal de jours de conservation. L’organisation peut raccourcir la limite du déploiement. Un champ vide n’impose ici aucune limite.",
    },
    "recording.recorderUrl": {
      label: "Adresse du service d’enregistrement",
      description:
        "Adresse HTTP ou HTTPS privée du service d’enregistrement. Si elle est vide, l’enregistrement est signalé comme non configuré, sans interrompre les appels.",
    },
    "recording.recorderSecret": {
      label: "Secret du service d’enregistrement",
      description:
        "Secret partagé d’au moins 32 octets pour authentifier les requêtes entre l’espace de travail et le service d’enregistrement.",
    },
    "recording.recorderTimeoutSeconds": {
      label: "Délai d’attente du service d’enregistrement (secondes)",
      description:
        "Durée maximale (en secondes) pendant laquelle l’espace de travail attend la réponse du service d’enregistrement pour une requête.",
    },
    "recording.exitAddresses": {
      label: "Adresses autorisées à recevoir les flux d’enregistrement",
      description:
        "Adresses IP ou réseaux IPv4, par exemple 10.0.4.0/24, auxquels l’enregistreur peut demander au service multimédia d’envoyer les flux. Les transferts entre hôtes passent par SRTP.",
    },
    "recording.transcription": {
      label: "Transcription automatique des enregistrements",
      description:
        "À la fin de l’enregistrement, ne rien transcrire automatiquement, transcrire uniquement les enregistrements complets ou inclure les partiels. Désactivé par défaut.",
      options: {
        off: "Désactivée",
        ready: "Enregistrements complets uniquement",
        "ready-or-partial": "Enregistrements complets ou partiels",
      },
    },
  },
  "de-DE": {
    "recording.allowed": {
      label: "Aufzeichnungen erlauben",
      description:
        "Berechtigte Gastgeber dürfen Anrufe aufzeichnen. Organisationen können diese Funktion auch dann deaktivieren, wenn sie für die Bereitstellung zugelassen ist.",
    },
    "recording.outputFormat": {
      label: "Aufzeichnungsformat für Besprechungen",
      description:
        "Videoformat für zusammengesetzte Aufzeichnungen, die in beliebigen Organisationen neu gestartet werden. Nach der Verarbeitung bleibt nur eine geprüfte Wiedergabeversion erhalten. Reine Audiomischungen verwenden Ogg.",
      options: { mp4: "MP4 (H.264 + Opus)", webm: "WebM (VP8 + Opus)" },
    },
    "recording.autoStart": {
      label: "Besprechungen automatisch aufzeichnen",
      description:
        "Falls erlaubt, beginnt die Aufzeichnung von Mikrofonen, Kameras und geteilten Bildschirmen, sobald ein Gastgeber oder Co-Gastgeber eine Medienverbindung herstellt. Nach dem Beenden kann nur ein Gastgeber sie manuell neu starten.",
    },
    "recording.quality": {
      label: "Aufzeichnungsqualität geteilter Bildschirme",
      description:
        "Standardqualität für Video und geteilte Bildschirme. Zur Wahl stehen 720p, hohe Qualität mit 1080p oder detailreiche Bildschirmfreigabe für scharfe Folien und Texte.",
      options: {
        standard: "Standard (720p)",
        high: "Hoch (1080p)",
        screen_hd: "Detailreiche Bildschirmfreigabe (1080p)",
      },
    },
    "recording.recorderRegion": {
      label: "Region des Aufzeichnungsdienstes",
      description:
        "Region des Aufzeichnungsdienstes gemäß Admin-Konsole › Konto › Datenregionen. Bei leerem Feld können Organisationen mit Vorgaben zum Ort der Datenverarbeitung oder -speicherung nicht aufzeichnen.",
    },
    "recording.retentionDays": {
      label: "Aufbewahrung von Aufzeichnungen (Tage)",
      description:
        "Maximale Aufbewahrungsdauer in Tagen. Die Organisation kann die Frist der Installation verkürzen. Ein leeres Feld setzt hier keine Frist.",
    },
    "recording.recorderUrl": {
      label: "Adresse des Aufzeichnungsdienstes",
      description:
        "Interne HTTP- oder HTTPS-Adresse des Aufzeichnungsdienstes. Bleibt das Feld leer, sind keine Aufzeichnungen möglich; Anrufe bleiben unberührt.",
    },
    "recording.recorderSecret": {
      label: "Geheimer Schlüssel des Aufzeichnungsdienstes",
      description:
        "Gemeinsamer geheimer Schlüssel mit mindestens 32 Byte zur Prüfung von Anfragen zwischen Arbeitsbereich und Aufzeichnungsdienst.",
    },
    "recording.recorderTimeoutSeconds": {
      label: "Zeitlimit für den Aufzeichnungsdienst (Sekunden)",
      description:
        "Maximale Wartezeit in Sekunden auf die Antwort des Aufzeichnungsdienstes pro Anfrage des Arbeitsbereichs.",
    },
    "recording.exitAddresses": {
      label: "Erlaubte Ziele für Aufzeichnungsstreams",
      description:
        "IP-Adressen oder IPv4-Netze wie 10.0.4.0/24, an die der Mediendienst auf Anfrage des Aufzeichnungsdienstes Streams senden darf. Für andere Hosts wird SRTP verwendet.",
    },
    "recording.transcription": {
      label: "Aufzeichnungen automatisch transkribieren",
      description:
        "Wählen Sie aus, ob Aufzeichnungen nie automatisch, nur wenn sie vollständig sind oder auch bei teilweisen Aufzeichnungen transkribiert werden sollen. Standardmäßig deaktiviert.",
      options: {
        off: "Deaktiviert",
        ready: "Nur vollständige Aufzeichnungen",
        "ready-or-partial": "Vollständige oder teilweise Aufzeichnungen",
      },
    },
  },
  "es-ES": {
    "recording.allowed": {
      label: "Permitir grabaciones",
      description:
        "Permite a los anfitriones autorizados grabar llamadas. La organización puede desactivar la grabación aunque el despliegue la permita.",
    },
    "recording.outputFormat": {
      label: "Formato de grabación de reuniones",
      description:
        "Formato de vídeo combinado para las nuevas grabaciones de todas las organizaciones. Tras el procesamiento se conserva una única grabación verificada. Las mezclas de solo audio usan Ogg.",
      options: { mp4: "MP4 (H.264 + Opus)", webm: "WebM (VP8 + Opus)" },
    },
    "recording.autoStart": {
      label: "Grabar reuniones automáticamente",
      description:
        "Si se permite grabar, se graban los micrófonos, las cámaras y las pantallas compartidas cuando el anfitrión o coanfitrión establece la conexión multimedia. Una vez detenida, solo un anfitrión puede reiniciar la grabación manualmente.",
    },
    "recording.quality": {
      label: "Calidad de grabación de pantallas compartidas",
      description:
        "Calidad predeterminada para vídeos y pantallas compartidas. Estándar 720p, alta 1080p o pantalla compartida de alto detalle para diapositivas y texto nítidos.",
      options: {
        standard: "Estándar (720p)",
        high: "Alta (1080p)",
        screen_hd: "Pantalla compartida de alto detalle (1080p)",
      },
    },
    "recording.recorderRegion": {
      label: "Región del servicio de grabación",
      description:
        "Región del servicio de grabación según Consola de administración › Cuenta › Regiones de datos. Si se deja en blanco, las organizaciones que limitan dónde se procesan o almacenan los datos no podrán grabar.",
    },
    "recording.retentionDays": {
      label: "Conservación de grabaciones (días)",
      description:
        "Máximo de días de conservación. La organización puede acortar el plazo del despliegue. Si se deja en blanco, no se establece aquí ningún plazo.",
    },
    "recording.recorderUrl": {
      label: "Dirección del servicio de grabación",
      description:
        "Dirección HTTP o HTTPS privada del servicio de grabación. Si está vacía, se indica que la grabación no está configurada y las llamadas continúan.",
    },
    "recording.recorderSecret": {
      label: "Secreto del servicio de grabación",
      description:
        "Secreto compartido de al menos 32 bytes para autenticar solicitudes entre el espacio de trabajo y el servicio de grabación.",
    },
    "recording.recorderTimeoutSeconds": {
      label: "Tiempo de espera del servicio de grabación (segundos)",
      description:
        "Segundos máximos que el espacio de trabajo espera la respuesta del servicio de grabación por solicitud.",
    },
    "recording.exitAddresses": {
      label: "Direcciones autorizadas para recibir flujos de grabación",
      description:
        "Direcciones IP o redes IPv4, como 10.0.4.0/24, a las que el grabador puede solicitar que el servicio multimedia envíe flujos. Entre hosts se usa SRTP.",
    },
    "recording.transcription": {
      label: "Transcribir grabaciones automáticamente",
      description:
        "Al terminar la grabación, no transcribir automáticamente, transcribir solo grabaciones completas o incluir también las parciales. Desactivado por defecto.",
      options: {
        off: "Desactivado",
        ready: "Solo grabaciones completas",
        "ready-or-partial": "Grabaciones completas o parciales",
      },
    },
  },
  "ca-ES": {
    "recording.allowed": {
      label: "Permet l’enregistrament",
      description:
        "Permet als amfitrions autoritzats enregistrar trucades. L’organització pot desactivar l’enregistrament encara que el desplegament el permeti.",
    },
    "recording.outputFormat": {
      label: "Format d’enregistrament de reunions",
      description:
        "Format de vídeo combinat per als enregistraments nous de totes les organitzacions. Després del processament es conserva una única reproducció verificada. Les mescles només d’àudio fan servir Ogg.",
      options: { mp4: "MP4 (H.264 + Opus)", webm: "WebM (VP8 + Opus)" },
    },
    "recording.autoStart": {
      label: "Enregistra reunions automàticament",
      description:
        "Si es permet enregistrar, s’enregistren els micròfons, les càmeres i les pantalles compartides quan l’amfitrió o coamfitrió es connecta al servei multimèdia. Un cop aturat, només un amfitrió pot reiniciar l’enregistrament manualment.",
    },
    "recording.quality": {
      label: "Qualitat d’enregistrament de les pantalles compartides",
      description:
        "Qualitat predeterminada per a vídeos i pantalles compartides. Estàndard 720p, alta 1080p o pantalla compartida amb més detall per a diapositives i text nítids.",
      options: {
        standard: "Estàndard (720p)",
        high: "Alta (1080p)",
        screen_hd: "Pantalla compartida amb més detall (1080p)",
      },
    },
    "recording.recorderRegion": {
      label: "Regió del servei d’enregistrament",
      description:
        "Regió del servei d’enregistrament segons Consola d’administració › Compte › Regions de dades. Si es deixa en blanc, les organitzacions que limiten on es processen o s’emmagatzemen les dades no podran enregistrar.",
    },
    "recording.retentionDays": {
      label: "Conservació dels enregistraments (dies)",
      description:
        "Màxim de dies que es conserven els enregistraments. L’organització pot escurçar el termini del desplegament. Si es deixa en blanc, no s’hi fixa cap termini.",
    },
    "recording.recorderUrl": {
      label: "Adreça del servei d’enregistrament",
      description:
        "Adreça HTTP o HTTPS interna del servei d’enregistrament. Si es deixa en blanc, no es podrà enregistrar i les trucades no es veuran afectades.",
    },
    "recording.recorderSecret": {
      label: "Secret del servei d’enregistrament",
      description:
        "Secret compartit d’almenys 32 bytes per autenticar les sol·licituds entre l’espai de treball i el servei d’enregistrament.",
    },
    "recording.recorderTimeoutSeconds": {
      label: "Temps d’espera del servei d’enregistrament (segons)",
      description:
        "Temps màxim que l’espai de treball espera la resposta del servei d’enregistrament per a cada sol·licitud.",
    },
    "recording.exitAddresses": {
      label: "Adreces autoritzades a rebre fluxos d’enregistrament",
      description:
        "Adreces IP o xarxes IPv4, com ara 10.0.4.0/24, a les quals el servei d’enregistrament pot demanar al servei multimèdia que enviï fluxos. Entre amfitrions s’utilitza SRTP.",
    },
    "recording.transcription": {
      label: "Transcriu els enregistraments automàticament",
      description:
        "Tria si vols que no es transcrigui automàticament, que només es transcriguin enregistraments complets o que s’incloguin també els parcials. Desactivat per defecte.",
      options: {
        off: "Desactivat",
        ready: "Només enregistraments complets",
        "ready-or-partial": "Enregistraments complets o parcials",
      },
    },
  },
  "it-IT": {
    "recording.allowed": {
      label: "Consenti la registrazione",
      description:
        "Consente agli organizzatori autorizzati di registrare le chiamate. L’organizzazione può disattivare la registrazione anche se l’installazione la consente.",
    },
    "recording.outputFormat": {
      label: "Formato di registrazione delle riunioni",
      description:
        "Formato video combinato per le nuove registrazioni di tutte le organizzazioni. Dopo l’elaborazione si conserva una sola versione verificata per la riproduzione. Il mix di solo audio usa Ogg.",
      options: { mp4: "MP4 (H.264 + Opus)", webm: "WebM (VP8 + Opus)" },
    },
    "recording.autoStart": {
      label: "Registra le riunioni automaticamente",
      description:
        "Se consentito, la registrazione di microfoni, videocamere e schermi condivisi inizia alla connessione multimediale di un organizzatore o coorganizzatore. Dopo l’arresto solo un organizzatore può riavviarla manualmente.",
    },
    "recording.quality": {
      label: "Qualità di registrazione degli schermi condivisi",
      description:
        "Qualità predefinita per video e schermi condivisi. Standard 720p, alta 1080p o schermo condiviso ad alto dettaglio per diapositive e testo nitidi.",
      options: {
        standard: "Standard (720p)",
        high: "Alta (1080p)",
        screen_hd: "Schermo condiviso ad alto dettaglio (1080p)",
      },
    },
    "recording.recorderRegion": {
      label: "Regione del servizio di registrazione",
      description:
        "Regione del servizio di registrazione indicata in Amministrazione › Account › Regioni dei dati. Se il campo è vuoto, le organizzazioni che limitano i luoghi di trattamento o archiviazione dei dati non possono registrare.",
    },
    "recording.retentionDays": {
      label: "Conservazione delle registrazioni (giorni)",
      description:
        "Numero massimo di giorni di conservazione. L’organizzazione può ridurre il limite dell’installazione. Se lasciato vuoto, non impone limiti.",
    },
    "recording.recorderUrl": {
      label: "Indirizzo del servizio di registrazione",
      description:
        "Indirizzo HTTP o HTTPS privato del servizio di registrazione. Se vuoto, la registrazione risulta non configurata e le chiamate continuano.",
    },
    "recording.recorderSecret": {
      label: "Segreto del servizio di registrazione",
      description:
        "Segreto condiviso di almeno 32 byte per autenticare le richieste tra lo spazio di lavoro e il servizio di registrazione.",
    },
    "recording.recorderTimeoutSeconds": {
      label: "Timeout del servizio di registrazione (secondi)",
      description:
        "Secondi massimi di attesa dello spazio di lavoro per la risposta del servizio di registrazione a una richiesta.",
    },
    "recording.exitAddresses": {
      label: "Indirizzi autorizzati a ricevere i flussi di registrazione",
      description:
        "Indirizzi IP o reti IPv4, come 10.0.4.0/24, a cui il registratore può chiedere al servizio multimediale di inviare i flussi. Tra host si usa SRTP.",
    },
    "recording.transcription": {
      label: "Trascrivi automaticamente le registrazioni",
      description:
        "Al termine della registrazione scegli se non trascrivere automaticamente, trascrivere solo le registrazioni complete o includere anche quelle parziali. Disattivato per impostazione predefinita.",
      options: {
        off: "Disattivata",
        ready: "Solo registrazioni complete",
        "ready-or-partial": "Registrazioni complete o parziali",
      },
    },
  },
  "pt-BR": {
    "recording.allowed": {
      label: "Permitir gravação",
      description:
        "Permite que organizadores autorizados gravem chamadas. A organização pode desativar a gravação mesmo que a implantação a permita.",
    },
    "recording.outputFormat": {
      label: "Formato de gravação das reuniões",
      description:
        "Formato de vídeo combinado para novas gravações de todas as organizações. Após o processamento, apenas uma versão verificada é mantida para reprodução. Gravações somente de áudio usam o formato Ogg.",
      options: { mp4: "MP4 (H.264 + Opus)", webm: "WebM (VP8 + Opus)" },
    },
    "recording.autoStart": {
      label: "Gravar reuniões automaticamente",
      description:
        "Se a gravação estiver ativada, microfones, câmeras e telas compartilhadas serão gravados automaticamente assim que um organizador ou coorganizador conectar a mídia. Depois de interrompida, apenas um organizador pode reiniciar a gravação manualmente.",
    },
    "recording.quality": {
      label: "Qualidade de gravação de telas compartilhadas",
      description:
        "Qualidade padrão para vídeos e telas compartilhadas. Padrão 720p, alta 1080p ou tela compartilhada com alto nível de detalhe para slides e textos nítidos.",
      options: {
        standard: "Padrão (720p)",
        high: "Alta (1080p)",
        screen_hd: "Tela compartilhada com alto nível de detalhe (1080p)",
      },
    },
    "recording.recorderRegion": {
      label: "Região do serviço de gravação",
      description:
        "Região do serviço de gravação conforme Console do administrador › Conta › Regiões de dados. Se ficar em branco, organizações que restringem onde os dados são processados ou armazenados não poderão gravar.",
    },
    "recording.retentionDays": {
      label: "Retenção de gravações (dias)",
      description:
        "Número máximo de dias que as gravações podem ser mantidas. A organização pode reduzir o prazo definido na implantação. Se ficar em branco, nenhum limite é aplicado aqui.",
    },
    "recording.recorderUrl": {
      label: "Endereço do serviço de gravação",
      description:
        "Endereço HTTP ou HTTPS interno do serviço de gravação. Se ficar em branco, a gravação não fica disponível e as chamadas continuam normalmente.",
    },
    "recording.recorderSecret": {
      label: "Segredo do serviço de gravação",
      description:
        "Segredo compartilhado de pelo menos 32 bytes para autenticar solicitações entre o espaço de trabalho e o serviço de gravação.",
    },
    "recording.recorderTimeoutSeconds": {
      label: "Tempo limite do serviço de gravação (segundos)",
      description:
        "Tempo máximo, em segundos, que o espaço de trabalho aguarda a resposta do serviço de gravação por solicitação.",
    },
    "recording.exitAddresses": {
      label: "Endereços permitidos para receber fluxos de gravação",
      description:
        "Endereços IP ou redes IPv4, como 10.0.4.0/24, para os quais o gravador pode pedir que o serviço de mídia envie fluxos. Entre hosts é usado SRTP.",
    },
    "recording.transcription": {
      label: "Transcrever gravações automaticamente",
      description:
        "Ao fim da gravação, escolha não transcrever automaticamente, transcrever apenas gravações completas ou incluir as parciais. Desativado por padrão.",
      options: {
        off: "Desativada",
        ready: "Somente gravações completas",
        "ready-or-partial": "Gravações completas ou parciais",
      },
    },
  },
  "ru-RU": {
    "recording.allowed": {
      label: "Разрешить запись",
      description:
        "Ведущие с нужными правами могут записывать звонки. Организация может отключить запись, даже если она разрешена в развёртывании.",
    },
    "recording.outputFormat": {
      label: "Формат записи встреч",
      description:
        "Формат итогового видео для новых записей во всех организациях. После обработки остаётся одна проверенная копия для воспроизведения. Если записывается только звук, используется формат Ogg.",
      options: { mp4: "MP4 (H.264 + Opus)", webm: "WebM (VP8 + Opus)" },
    },
    "recording.autoStart": {
      label: "Автоматически записывать встречи",
      description:
        "Если запись разрешена, микрофоны, камеры и демонстрация экрана записываются с момента подключения ведущего или соведущего к медиасервису. После остановки возобновить запись может только ведущий вручную.",
    },
    "recording.quality": {
      label: "Качество записи демонстрации экрана",
      description:
        "Качество записи видео и демонстрации экрана по умолчанию: стандартное (720p), высокое (1080p) или детальная запись экрана для чётких слайдов и текста.",
      options: {
        standard: "Стандартное (720p)",
        high: "Высокое (1080p)",
        screen_hd: "Детальная запись экрана (1080p)",
      },
    },
    "recording.recorderRegion": {
      label: "Регион сервиса записи",
      description:
        "Регион сервиса записи из раздела «Администрирование › Аккаунт › Регионы хранения данных». Если оставить поле пустым, организации с ограничениями на место обработки или хранения данных не смогут вести запись.",
    },
    "recording.retentionDays": {
      label: "Срок хранения записей (дни)",
      description:
        "Максимальный срок хранения записей в днях. Организация может сократить срок, заданный для развёртывания. Если оставить поле пустым, срок здесь не ограничивается.",
    },
    "recording.recorderUrl": {
      label: "Адрес сервиса записи",
      description:
        "Внутренний HTTP- или HTTPS-адрес сервиса записи. Если оставить поле пустым, запись будет недоступна, но на звонки это не повлияет.",
    },
    "recording.recorderSecret": {
      label: "Секретный ключ сервиса записи",
      description:
        "Общий секретный ключ длиной не менее 32 байт для проверки запросов между рабочим пространством и сервисом записи.",
    },
    "recording.recorderTimeoutSeconds": {
      label: "Время ожидания сервиса записи (секунды)",
      description: "Сколько секунд рабочее пространство может ждать ответ сервиса записи на один запрос.",
    },
    "recording.exitAddresses": {
      label: "Разрешённые адреса для передачи потоков записи",
      description:
        "IP-адреса и подсети IPv4 (например, 10.0.4.0/24), куда медиасервис может отправлять потоки по запросу сервиса записи. При передаче между хостами используется SRTP.",
    },
    "recording.transcription": {
      label: "Автоматическая расшифровка записей",
      description:
        "После завершения записи можно не запускать расшифровку автоматически, расшифровывать только полные записи или также частичные. По умолчанию отключено.",
      options: { off: "Отключено", ready: "Только полные записи", "ready-or-partial": "Полные или частичные записи" },
    },
  },
  "pl-PL": {
    "recording.allowed": {
      label: "Zezwalaj na nagrywanie",
      description:
        "Upoważnieni prowadzący mogą nagrywać rozmowy. Organizacja może wyłączyć nagrywanie nawet wtedy, gdy wdrożenie na nie zezwala.",
    },
    "recording.outputFormat": {
      label: "Format nagrania spotkania",
      description:
        "Format wynikowego wideo dla nowych nagrań we wszystkich organizacjach. Po przetworzeniu pozostaje jedna zweryfikowana wersja do odtworzenia. Nagrania samego dźwięku są zapisywane w formacie Ogg.",
      options: { mp4: "MP4 (H.264 + Opus)", webm: "WebM (VP8 + Opus)" },
    },
    "recording.autoStart": {
      label: "Automatycznie nagrywaj spotkania",
      description:
        "Jeśli nagrywanie jest dozwolone, po połączeniu prowadzącego lub współprowadzącego z usługą multimedialną nagrywane są mikrofony, kamery i udostępnione ekrany. Po zatrzymaniu tylko prowadzący może ręcznie wznowić nagrywanie.",
    },
    "recording.quality": {
      label: "Jakość nagrania udostępnionego ekranu",
      description:
        "Domyślna jakość nagrania wideo i ekranu. Standardowa 720p, wysoka 1080p lub szczegółowy obraz ekranu zapewniający czytelne slajdy i tekst.",
      options: {
        standard: "Standardowa (720p)",
        high: "Wysoka (1080p)",
        screen_hd: "Szczegółowy obraz ekranu (1080p)",
      },
    },
    "recording.recorderRegion": {
      label: "Region usługi nagrywania",
      description:
        "Region działania usługi nagrywania zgodnie z nazwą w sekcji Administracja › Konto › Regiony danych. Jeśli pole pozostanie puste, organizacje ograniczające miejsce przetwarzania lub przechowywania danych nie będą mogły nagrywać.",
    },
    "recording.retentionDays": {
      label: "Czas przechowywania nagrań (dni)",
      description:
        "Maksymalna liczba dni przechowywania. Organizacja może skrócić okres ustawiony we wdrożeniu. Puste pole nie ustala tutaj limitu.",
    },
    "recording.recorderUrl": {
      label: "Adres usługi nagrywania",
      description:
        "Wewnętrzny adres HTTP lub HTTPS usługi nagrywania. Jeśli pole pozostanie puste, nagrywanie nie będzie dostępne, ale połączenia będą działać bez zakłóceń.",
    },
    "recording.recorderSecret": {
      label: "Tajny klucz usługi nagrywania",
      description:
        "Wspólny tajny klucz o długości co najmniej 32 bajtów do uwierzytelniania żądań między obszarem roboczym a usługą nagrywania.",
    },
    "recording.recorderTimeoutSeconds": {
      label: "Limit czasu usługi nagrywania (sekundy)",
      description:
        "Maksymalny czas (w sekundach) oczekiwania obszaru roboczego na odpowiedź usługi nagrywania na pojedyncze żądanie.",
    },
    "recording.exitAddresses": {
      label: "Adresy uprawnione do odbierania strumieni nagrań",
      description:
        "Adresy IP lub sieci IPv4, np. 10.0.4.0/24, do których usługa multimedialna może wysyłać strumienie na żądanie usługi nagrywania. Przesyłanie między hostami odbywa się przez SRTP.",
    },
    "recording.transcription": {
      label: "Automatyczna transkrypcja nagrań",
      description:
        "Określa, czy po zakończeniu nagrywania nie tworzyć transkrypcji automatycznie, transkrybować tylko pełne nagrania, czy również nagrania częściowe. Domyślnie wyłączona.",
      options: { off: "Wyłączona", ready: "Tylko pełne nagrania", "ready-or-partial": "Pełne lub częściowe nagrania" },
    },
  },
  "sk-SK": {
    "recording.allowed": {
      label: "Povoliť nahrávanie",
      description:
        "Oprávnení hostitelia môžu nahrávať hovory. Organizácia môže nahrávanie vypnúť, aj keď ho nasadenie povoľuje.",
    },
    "recording.outputFormat": {
      label: "Formát nahrávky stretnutia",
      description:
        "Vyberte formát zlúčeného videa pre nové nahrávky všetkých organizácií. Po spracovaní sa uchová len jeden overený záznam na prehrávanie. Čisto zvukové nahrávky používajú formát Ogg.",
      options: { mp4: "MP4 (H.264 + Opus)", webm: "WebM (VP8 + Opus)" },
    },
    "recording.autoStart": {
      label: "Automaticky nahrávať stretnutia",
      description:
        "Ak je nahrávanie povolené, po pripojení hostiteľa alebo spoluhostiteľa k médiám sa automaticky nahrávajú mikrofóny, kamery a zdieľané obrazovky. Po zastavení ho môže znova spustiť iba hostiteľ ručne.",
    },
    "recording.quality": {
      label: "Kvalita záznamu zdieľanej obrazovky",
      description:
        "Predvolená kvalita záznamu videa a zdieľanej obrazovky. Štandardná 720p, vysoká 1080p alebo podrobný záznam obrazovky pre ostré snímky a text.",
      options: {
        standard: "Štandardná (720p)",
        high: "Vysoká (1080p)",
        screen_hd: "Podrobný záznam obrazovky (1080p)",
      },
    },
    "recording.recorderRegion": {
      label: "Oblasť nahrávacej služby",
      description:
        "Oblasť nahrávacej služby podľa názvu v časti Správa › Účet › Oblasti údajov. Ak je pole prázdne, organizácie, ktoré obmedzujú miesto spracovania alebo uloženia údajov, nemôžu nahrávať.",
    },
    "recording.retentionDays": {
      label: "Uchovávanie nahrávok (dni)",
      description:
        "Najvyšší počet dní uchovávania nahrávok. Organizácia môže lehotu nastavenú pre nasadenie skrátiť. Ak pole zostane prázdne, táto lehota sa neuplatní.",
    },
    "recording.recorderUrl": {
      label: "Adresa nahrávacej služby",
      description:
        "Interná adresa HTTP alebo HTTPS nahrávacej služby. Ak zostane prázdna, nahrávanie nebude dostupné, ale hovory budú pokračovať bez obmedzenia.",
    },
    "recording.recorderSecret": {
      label: "Tajný kľúč nahrávacej služby",
      description:
        "Zdieľaný tajný kľúč (najmenej 32 bajtov) na overovanie požiadaviek medzi pracovným priestorom a nahrávacou službou.",
    },
    "recording.recorderTimeoutSeconds": {
      label: "Časový limit nahrávacej služby (sekundy)",
      description:
        "Maximálny čas (v sekundách), počas ktorého pracovný priestor čaká na odpoveď nahrávacej služby na jednu požiadavku.",
    },
    "recording.exitAddresses": {
      label: "Povolené adresy na príjem prúdov nahrávok",
      description:
        "Adresy IP alebo siete IPv4, napríklad 10.0.4.0/24, kam môže mediálna služba posielať prúdy na žiadosť nahrávacej služby. Medzi hostiteľmi sa používa SRTP.",
    },
    "recording.transcription": {
      label: "Automatický prepis nahrávok",
      description:
        "Vyberte, či sa nahrávky nemajú automaticky prepisovať, majú sa prepisovať iba úplné nahrávky, alebo aj čiastočné nahrávky. Predvolene vypnuté.",
      options: { off: "Vypnutý", ready: "Iba úplné nahrávky", "ready-or-partial": "Úplné alebo čiastočné nahrávky" },
    },
  },
  "id-ID": {
    "recording.allowed": {
      label: "Izinkan perekaman",
      description:
        "Mengizinkan host berwenang merekam panggilan. Organisasi dapat menonaktifkan perekaman meski lingkungan deployment mengizinkannya.",
    },
    "recording.outputFormat": {
      label: "Format rekaman rapat",
      description:
        "Format video gabungan untuk rekaman baru di semua organisasi. Setelah diproses, hanya satu versi terverifikasi yang disimpan untuk diputar ulang. Gabungan audio saja menggunakan format Ogg.",
      options: { mp4: "MP4 (H.264 + Opus)", webm: "WebM (VP8 + Opus)" },
    },
    "recording.autoStart": {
      label: "Rekam rapat secara otomatis",
      description:
        "Jika diizinkan, mikrofon, kamera, dan layar yang dibagikan otomatis direkam saat host atau rekan host terhubung ke media. Setelah dihentikan, hanya host yang dapat memulai ulang secara manual.",
    },
    "recording.quality": {
      label: "Kualitas rekaman layar yang dibagikan",
      description:
        "Kualitas rekaman default video dan layar bersama. Pilih standar 720p, tinggi 1080p, atau layar bersama dengan detail tinggi untuk slide dan teks yang tajam.",
      options: {
        standard: "Standar (720p)",
        high: "Tinggi (1080p)",
        screen_hd: "Layar bersama dengan detail tinggi (1080p)",
      },
    },
    "recording.recorderRegion": {
      label: "Wilayah layanan perekaman",
      description:
        "Wilayah layanan perekaman sesuai nama di Konsol admin › Akun › Wilayah data. Jika kosong, organisasi yang membatasi lokasi pemrosesan atau penyimpanan data tidak dapat merekam.",
    },
    "recording.retentionDays": {
      label: "Retensi rekaman (hari)",
      description:
        "Jumlah hari maksimum penyimpanan. Organisasi dapat mempersingkat batas deployment. Kosongkan untuk tidak menetapkan batas di sini.",
    },
    "recording.recorderUrl": {
      label: "Alamat layanan perekaman",
      description:
        "Alamat HTTP atau HTTPS privat layanan perekaman. Jika kosong, muncul pemberitahuan bahwa perekaman belum disetel dan panggilan tetap berjalan.",
    },
    "recording.recorderSecret": {
      label: "Kunci rahasia layanan perekaman",
      description:
        "Kunci rahasia bersama minimal 32 byte untuk mengautentikasi permintaan antara ruang kerja dan layanan perekaman.",
    },
    "recording.recorderTimeoutSeconds": {
      label: "Batas waktu layanan perekaman (detik)",
      description: "Jumlah detik maksimum ruang kerja menunggu respons layanan perekaman per permintaan.",
    },
    "recording.exitAddresses": {
      label: "Alamat yang diizinkan menerima aliran rekaman",
      description:
        "Alamat IP atau jaringan IPv4 seperti 10.0.4.0/24 yang boleh diminta perekam sebagai tujuan pengiriman aliran media. Transfer antarhost menggunakan SRTP.",
    },
    "recording.transcription": {
      label: "Transkripsikan rekaman secara otomatis",
      description:
        "Setelah perekaman, pilih tanpa transkripsi otomatis, hanya rekaman lengkap, atau sertakan juga rekaman sebagian. Nonaktif secara default.",
      options: { off: "Nonaktif", ready: "Hanya rekaman lengkap", "ready-or-partial": "Rekaman lengkap atau sebagian" },
    },
  },
  "vi-VN": {
    "recording.allowed": {
      label: "Cho phép ghi lại",
      description:
        "Cho phép người tổ chức có quyền ghi lại cuộc gọi. Tổ chức vẫn có thể tắt tính năng này ngay cả khi hệ thống triển khai cho phép.",
    },
    "recording.outputFormat": {
      label: "Định dạng bản ghi cuộc họp",
      description:
        "Định dạng video tổng hợp cho các bản ghi mới của mọi tổ chức. Sau khi xử lý, chỉ một bản phát lại đã xác minh được giữ lại. Bản ghi chỉ có âm thanh dùng định dạng Ogg.",
      options: { mp4: "MP4 (H.264 + Opus)", webm: "WebM (VP8 + Opus)" },
    },
    "recording.autoStart": {
      label: "Tự động ghi lại cuộc họp",
      description:
        "Nếu cho phép ghi, hệ thống tự động ghi micrô, camera và màn hình chia sẻ khi người tổ chức hoặc đồng tổ chức thiết lập kết nối đa phương tiện. Sau khi dừng, chỉ người tổ chức mới có thể bật lại thủ công.",
    },
    "recording.quality": {
      label: "Chất lượng ghi màn hình chia sẻ",
      description:
        "Chất lượng ghi mặc định cho video và màn hình chia sẻ: chuẩn 720p, cao 1080p hoặc màn hình chia sẻ chi tiết cao (phù hợp cho trang trình bày và văn bản).",
      options: { standard: "Chuẩn (720p)", high: "Cao (1080p)", screen_hd: "Màn hình chia sẻ chi tiết cao (1080p)" },
    },
    "recording.recorderRegion": {
      label: "Khu vực dịch vụ ghi",
      description:
        "Khu vực chạy dịch vụ ghi, sử dụng tên trong Quản trị › Tài khoản › Khu vực dữ liệu. Nếu để trống, tổ chức giới hạn nơi xử lý hoặc lưu trữ dữ liệu sẽ không thể ghi.",
    },
    "recording.retentionDays": {
      label: "Thời gian lưu bản ghi (ngày)",
      description:
        "Số ngày lưu trữ tối đa cho bản ghi. Tổ chức có thể rút ngắn thời hạn do hệ thống triển khai đặt. Để trống nếu không giới hạn tại đây.",
    },
    "recording.recorderUrl": {
      label: "Địa chỉ dịch vụ ghi",
      description:
        "Địa chỉ HTTP hoặc HTTPS nội bộ của dịch vụ ghi. Nếu để trống, tính năng ghi sẽ không hoạt động nhưng cuộc gọi vẫn diễn ra bình thường.",
    },
    "recording.recorderSecret": {
      label: "Khóa bí mật của dịch vụ ghi",
      description:
        "Khóa bí mật dùng chung dài ít nhất 32 byte để xác thực yêu cầu giữa không gian làm việc và dịch vụ ghi.",
    },
    "recording.recorderTimeoutSeconds": {
      label: "Thời gian chờ dịch vụ ghi (giây)",
      description: "Số giây tối đa không gian làm việc chờ dịch vụ ghi phản hồi mỗi yêu cầu.",
    },
    "recording.exitAddresses": {
      label: "Địa chỉ được phép nhận luồng ghi",
      description:
        "Địa chỉ IP hoặc dải mạng IPv4 (ví dụ: 10.0.4.0/24) mà dịch vụ ghi có thể yêu cầu dịch vụ đa phương tiện gửi luồng đến. Truyền tải giữa các máy chủ sử dụng SRTP.",
    },
    "recording.transcription": {
      label: "Tự động chép lời bản ghi",
      description:
        "Chọn không tự động chép lời, chỉ chép lời bản ghi đầy đủ hoặc chép lời cả bản ghi một phần. Mặc định tắt.",
      options: { off: "Tắt", ready: "Chỉ bản ghi đầy đủ", "ready-or-partial": "Bản ghi đầy đủ hoặc một phần" },
    },
  },
  "ar-SA": {
    "recording.allowed": {
      label: "السماح بالتسجيل",
      description: "يسمح للمضيفين المخوّلين بتسجيل المكالمات. يمكن للمؤسسة إيقاف التسجيل حتى إذا سمحت به بيئة النشر.",
    },
    "recording.outputFormat": {
      label: "تنسيق تسجيل الاجتماع",
      description:
        "اختر تنسيق الفيديو المدمج للتسجيلات الجديدة في جميع المؤسسات. بعد اكتمال المعالجة، تُحفظ نسخة واحدة موثّقة فقط لإعادة تشغيل الاجتماع. يستخدم الدمج الصوتي فقط تنسيق Ogg.",
      options: { mp4: "MP4 (H.264 + Opus)", webm: "WebM (VP8 + Opus)" },
    },
    "recording.autoStart": {
      label: "تسجيل الاجتماعات تلقائيًا",
      description:
        "عند السماح بالتسجيل، تُسجَّل الميكروفونات والكاميرات والشاشات المشتركة تلقائيًا بمجرد اتصال المضيف أو المضيف المشارك بالوسائط. بعد الإيقاف، لا يُستأنف التسجيل إلا إذا شغّله المضيف يدويًا.",
    },
    "recording.quality": {
      label: "جودة تسجيل الشاشة المشتركة",
      description:
        "دقة التسجيل الافتراضية للفيديو ومشاركة الشاشة: 720p القياسية، أو 1080p العالية، أو شاشة مشتركة عالية التفاصيل (مناسبة للشرائح والنصوص).",
      options: { standard: "قياسية (720p)", high: "عالية (1080p)", screen_hd: "شاشة مشتركة عالية التفاصيل (1080p)" },
    },
    "recording.recorderRegion": {
      label: "منطقة خدمة التسجيل",
      description:
        "منطقة تشغيل خدمة التسجيل باسمها في «الإدارة › الحساب › مناطق البيانات». إذا تُرك الحقل فارغًا، فلن تتمكن المؤسسات التي تقيّد موقع معالجة البيانات أو تخزينها من التسجيل.",
    },
    "recording.retentionDays": {
      label: "مدة الاحتفاظ بالتسجيلات (بالأيام)",
      description:
        "أقصى عدد أيام للاحتفاظ بالتسجيلات. يمكن للمؤسسة تقصير المدة المحددة في بيئة النشر. اترك الحقل فارغًا لعدم تحديد مدة هنا.",
    },
    "recording.recorderUrl": {
      label: "عنوان خدمة التسجيل",
      description: "عنوان HTTP أو HTTPS الداخلي لخدمة التسجيل. إذا تُرك فارغًا، يتعذّر التسجيل ولا تتأثر المكالمات.",
    },
    "recording.recorderSecret": {
      label: "المفتاح السري لخدمة التسجيل",
      description: "مفتاح سري مشترك لا يقل عن 32 بايت للتحقق من الطلبات بين مساحة العمل وخدمة التسجيل.",
    },
    "recording.recorderTimeoutSeconds": {
      label: "مهلة خدمة التسجيل (بالثواني)",
      description: "أقصى عدد ثوانٍ تنتظره مساحة العمل لرد خدمة التسجيل على طلب واحد.",
    },
    "recording.exitAddresses": {
      label: "العناوين المسموح لها بتلقّي تدفقات التسجيل",
      description:
        "عناوين IP أو نطاقات IPv4 مثل 10.0.4.0/24 التي يمكن لخدمة التسجيل أن تطلب من خدمة الوسائط إرسال تدفقات الوسائط إليها. يُستخدم SRTP للنقل بين المضيفين.",
    },
    "recording.transcription": {
      label: "تفريغ التسجيلات تلقائيًا",
      description:
        "اختر عدم التفريغ التلقائي، أو تفريغ التسجيلات الكاملة فقط، أو تفريغ التسجيلات الجزئية أيضًا. التفريغ التلقائي متوقف افتراضيًا.",
      options: { off: "متوقف", ready: "التسجيلات الكاملة فقط", "ready-or-partial": "التسجيلات الكاملة أو الجزئية" },
    },
  },
  "fa-IR": {
    "recording.allowed": {
      label: "اجازهٔ ضبط",
      description:
        "میزبانان مجاز می‌توانند تماس‌ها را ضبط کنند. حتی اگر محیط استقرار ضبط را مجاز بداند، سازمان می‌تواند آن را خاموش کند.",
    },
    "recording.outputFormat": {
      label: "قالب ضبط جلسه",
      description:
        "قالب ویدیوی ترکیبی برای ضبط‌های جدید همهٔ سازمان‌ها. پس از پردازش، فقط یک نسخهٔ تأییدشده برای پخش دوباره نگه داشته می‌شود. ترکیب صرفاً صوتی با قالب Ogg انجام می‌شود.",
      options: { mp4: "MP4 (H.264 + Opus)", webm: "WebM (VP8 + Opus)" },
    },
    "recording.autoStart": {
      label: "ضبط خودکار جلسه‌ها",
      description:
        "اگر ضبط مجاز باشد، با اتصال میزبان یا هم‌میزبان به رسانه، ضبط میکروفون‌ها، دوربین‌ها و صفحه‌های به‌اشتراک‌گذاشته‌شده به‌طور خودکار آغاز می‌شود. پس از توقف، فقط میزبان می‌تواند آن را به‌صورت دستی دوباره شروع کند.",
    },
    "recording.quality": {
      label: "کیفیت ضبط اشتراک‌گذاری صفحه",
      description:
        "کیفیت پیش‌فرض ضبط ویدیو و اشتراک‌گذاری صفحه: استاندارد (720p)، بالا (1080p) یا اشتراک‌گذاری صفحه با جزئیات زیاد (مناسب برای اسلایدها و متن).",
      options: {
        standard: "استاندارد (720p)",
        high: "بالا (1080p)",
        screen_hd: "اشتراک‌گذاری صفحه با جزئیات زیاد (1080p)",
      },
    },
    "recording.recorderRegion": {
      label: "منطقهٔ سرویس ضبط",
      description:
        "منطقه‌ای که سرویس ضبط در آن اجرا می‌شود، با نام درج‌شده در «مدیریت › حساب › مناطق داده». اگر خالی بماند، سازمان‌هایی که محل پردازش یا ذخیرهٔ داده را محدود می‌کنند، نمی‌توانند ضبط کنند.",
    },
    "recording.retentionDays": {
      label: "مدت نگهداری ضبط‌ها (روز)",
      description:
        "حداکثر تعداد روزهای نگهداری محتوای ضبط‌شده. سازمان می‌تواند مدت تعیین‌شده در محیط استقرار را کوتاه‌تر کند. اگر خالی باشد، اینجا محدودیتی تعیین نمی‌شود.",
    },
    "recording.recorderUrl": {
      label: "نشانی سرویس ضبط",
      description:
        "نشانی داخلی HTTP یا HTTPS سرویس ضبط. اگر خالی بماند امکان ضبط وجود ندارد، اما تماس‌ها بدون اختلال ادامه می‌یابند.",
    },
    "recording.recorderSecret": {
      label: "کلید محرمانهٔ سرویس ضبط",
      description: "کلید محرمانهٔ مشترک با حداقل 32 بایت برای اعتبارسنجی درخواست‌های بین فضای کاری و سرویس ضبط.",
    },
    "recording.recorderTimeoutSeconds": {
      label: "مهلت انتظار سرویس ضبط (ثانیه)",
      description: "حداکثر زمان انتظار فضای کاری به ثانیه برای پاسخ سرویس ضبط به هر درخواست.",
    },
    "recording.exitAddresses": {
      label: "نشانی‌های مجاز برای دریافت جریان رسانهٔ ضبط",
      description:
        "نشانی‌های IP یا شبکه‌های IPv4 مانند 10.0.4.0/24 که سرویس ضبط می‌تواند از سرویس رسانه بخواهد جریان‌ها را به آن‌ها بفرستد. انتقال بین میزبان‌ها با SRTP است.",
    },
    "recording.transcription": {
      label: "رونویسی خودکار ضبط‌ها",
      description:
        "انتخاب کنید که رونویسی خودکار انجام نشود، فقط برای ضبط‌های کامل انجام شود، یا برای ضبط‌های ناقص هم انجام شود. پیش‌فرض خاموش است.",
      options: { off: "خاموش", ready: "فقط ضبط‌های کامل", "ready-or-partial": "ضبط‌های کامل یا ناقص" },
    },
  },
} satisfies Record<string, typeof zhCN>;
