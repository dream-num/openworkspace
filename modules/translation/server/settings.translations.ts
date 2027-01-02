import zhCN from "./settings.zh-CN.ts";

export default {
  "zh-CN": zhCN,
  "zh-TW": {
    "translation.automatic": {
      label: "Chat 自動翻譯",
      description:
        "將以其他語言撰寫的 Chat 訊息翻譯為讀者的語言，按一下即可查看原文。組織預設值沿用部署設定，成員預設值沿用組織設定；除非上層已鎖定，否則每個人都可自行開啟或關閉。僅在有翻譯服務提供 Chat 翻譯時顯示。",
    },
    "translation.automaticLock": {
      label: "鎖定自動翻譯",
      description: "部署環境強制所有組織與成員沿用 Chat 自動翻譯設定的原因。留空則由組織與個人自行選擇。",
    },
  },
  "zh-HK": {
    "translation.automatic": {
      label: "Chat 自動翻譯",
      description:
        "將外語訊息翻譯成讀者的語言，按一下即可查看原文。機構預設沿用部署設定，成員預設沿用機構設定。上層未鎖定時可自行開關。只在 Chat 翻譯服務可用時提供。",
    },
    "translation.automaticLock": {
      label: "鎖定自動翻譯",
      description: "部署環境強制所有機構及成員沿用 Chat 自動翻譯設定的原因。留空即可自行選擇。",
    },
  },
  "ja-JP": {
    "translation.automatic": {
      label: "チャットの自動翻訳",
      description:
        "他言語のチャットメッセージを読む人の言語に翻訳して表示し、ワンクリックで原文を確認できます。既定値は環境から組織、組織からメンバーに引き継がれます。上位でロックされていなければ個人でオン・オフを切り替えられます。チャット用の翻訳機能が有効な場合にのみ利用できます。",
    },
    "translation.automaticLock": {
      label: "自動翻訳のロック",
      description:
        "チャットの自動翻訳設定を環境の設定値に固定し、すべての組織と個人に適用する理由です。空欄にすると、組織や個人で個別に選択できます。",
    },
  },
  "ko-KR": {
    "translation.automatic": {
      label: "채팅 자동 번역",
      description:
        "다른 언어로 작성된 채팅 메시지를 읽는 사람의 언어로 번역해 표시하며, 한 번 클릭하면 원문을 볼 수 있습니다. 배포 설정은 조직의 기본값이 되고 조직 설정은 구성원의 기본값이 됩니다. 상위 수준에서 잠그지 않으면 개인이 켜거나 끌 수 있습니다. 채팅 번역 기능이 필요합니다.",
    },
    "translation.automaticLock": {
      label: "자동 번역 잠금",
      description:
        "모든 조직과 사용자에게 배포 환경의 채팅 자동 번역 설정을 강제하는 이유입니다. 비워 두면 각자 선택할 수 있습니다.",
    },
  },
  "fr-FR": {
    "translation.automatic": {
      label: "Traduction automatique dans Chat",
      description:
        "Traduit les messages Chat rédigés dans une autre langue dans celle du lecteur. Un clic affiche l’original. La valeur du déploiement s’applique par défaut aux organisations et la leur aux membres. Chacun peut la modifier sauf verrouillage supérieur. Nécessite un service de traduction pour Chat.",
    },
    "translation.automaticLock": {
      label: "Verrouillage de la traduction automatique",
      description:
        "Motif imposant à tous le réglage du déploiement pour la traduction automatique dans Chat. Si le champ est vide, les organisations et les utilisateurs peuvent choisir.",
    },
  },
  "de-DE": {
    "translation.automatic": {
      label: "Automatische Übersetzung im Chat",
      description:
        "Zeigt fremdsprachige Nachrichten in der Sprache der lesenden Person an. Ein Klick zeigt das Original. Der Bereitstellungswert dient als Standard für Organisationen und deren Wert wiederum für die Mitglieder. Ohne übergeordnete Sperre können alle selbst umschalten. Nur verfügbar, wenn ein Übersetzungsdienst für Chat eingerichtet ist.",
    },
    "translation.automaticLock": {
      label: "Sperre für automatische Übersetzung",
      description:
        "Grund, warum die Bereitstellung die automatische Übersetzung im Chat für alle Organisationen und Personen fest vorgibt. Leer lassen, damit Organisationen und Personen selbst wählen können.",
    },
  },
  "es-ES": {
    "translation.automatic": {
      label: "Traducción automática en Chat",
      description:
        "Muestra mensajes de otros idiomas en el idioma del lector, con el original a un clic. Las organizaciones heredan el valor de la instalación y los miembros el de su organización. Cada persona puede cambiarlo salvo bloqueo superior. Requiere un traductor para Chat.",
    },
    "translation.automaticLock": {
      label: "Bloqueo de traducción automática",
      description:
        "Motivo para imponer a todos la traducción automática de Chat definida en la instalación. Si se deja en blanco, cada organización y cada persona pueden elegir.",
    },
  },
  "ca-ES": {
    "translation.automatic": {
      label: "Traducció automàtica al xat",
      description:
        "Mostra missatges en altres idiomes en la llengua del lector, amb l’original a un clic. Les organitzacions hereten el valor de la instal·lació i els membres el de l’organització. Cadascú pot canviar-lo si cap nivell superior no el bloqueja. Cal un traductor per al xat.",
    },
    "translation.automaticLock": {
      label: "Bloqueig de la traducció automàtica",
      description:
        "Motiu per imposar a tothom la configuració de traducció automàtica del xat de la instal·lació. En blanc, cada organització i persona tria.",
    },
  },
  "it-IT": {
    "translation.automatic": {
      label: "Traduzione automatica in Chat",
      description:
        "Mostra i messaggi di Chat in altre lingue nella lingua di chi legge, con l’originale a un clic. Le organizzazioni ereditano il valore della distribuzione e i membri quello dell’organizzazione. Ognuno può attivarlo o disattivarlo per sé, salvo blocchi a livello superiore. Richiede un servizio di traduzione per Chat.",
    },
    "translation.automaticLock": {
      label: "Blocco della traduzione automatica",
      description:
        "Motivo per applicare a tutte le organizzazioni e le persone il valore di traduzione automatica in Chat della distribuzione. Se vuoto, organizzazioni e persone possono scegliere.",
    },
  },
  "pt-BR": {
    "translation.automatic": {
      label: "Tradução automática no Chat",
      description:
        "Mostra mensagens de outros idiomas no idioma de quem lê, com o original a um clique. As organizações herdam o padrão da implantação e os membros, o da organização; cada pessoa pode ativar ou desativar para si, salvo bloqueio superior. Requer um serviço de tradução para o Chat.",
    },
    "translation.automaticLock": {
      label: "Bloqueio da tradução automática",
      description:
        "Motivo pelo qual a implantação fixa a tradução automática no Chat para todas as organizações e pessoas. Deixe em branco para que cada organização e pessoa possa escolher.",
    },
  },
  "ru-RU": {
    "translation.automatic": {
      label: "Автоперевод в чате",
      description:
        "Показывает сообщения на других языках в переводе на язык читателя; оригинал открывается одним нажатием. Организации наследуют настройку экземпляра, участники — настройку организации и могут менять её, если она не заблокирована выше. Доступно только при наличии сервиса перевода для чата.",
    },
    "translation.automaticLock": {
      label: "Блокировка автоперевода",
      description:
        "Причина, по которой значение автоперевода в чате закреплено для всех организаций и пользователей. Оставьте пустым, чтобы организации и пользователи выбирали сами.",
    },
  },
  "pl-PL": {
    "translation.automatic": {
      label: "Automatyczne tłumaczenie na czacie",
      description:
        "Wyświetla wiadomości w innych językach przetłumaczone na język odbiorcy, z podglądem oryginału jednym kliknięciem. Organizacje dziedziczą ustawienie wdrożenia, a członkowie – ustawienie organizacji; każdy może je włączyć lub wyłączyć dla siebie, chyba że zostało zablokowane na wyższym poziomie. Dostępne tylko wtedy, gdy włączono usługę tłumaczenia na czacie.",
    },
    "translation.automaticLock": {
      label: "Blokada automatycznego tłumaczenia",
      description:
        "Powód, dla którego wartość automatycznego tłumaczenia na czacie na poziomie wdrożenia obowiązuje wszystkie organizacje i użytkowników. Pozostaw puste, aby organizacje i użytkownicy mogli wybierać samodzielnie.",
    },
  },
  "sk-SK": {
    "translation.automatic": {
      label: "Automatický preklad v čete",
      description:
        "Zobrazuje správy v čete napísané v inom jazyku v jazyku čitateľa, pričom pôvodný text je dostupný jedným kliknutím. Organizácie preberajú predvolenú hodnotu nasadenia a členovia hodnotu organizácie; každý si ju môže zapnúť alebo vypnúť, pokiaľ nie je zamknutá na vyššej úrovni. Dostupné len pri aktívnej službe prekladu v čete.",
    },
    "translation.automaticLock": {
      label: "Zámok automatického prekladu",
      description:
        "Dôvod vynútenia hodnoty automatického prekladu v čete z nasadenia pre všetkých. Prázdne pole ponechá voľbu organizáciám aj používateľom.",
    },
  },
  "id-ID": {
    "translation.automatic": {
      label: "Terjemahan otomatis di Chat",
      description:
        "Menampilkan pesan Chat berbahasa lain dalam bahasa masing-masing pembaca; teks aslinya dapat dilihat dengan satu klik. Nilai penerapan menjadi default organisasi, dan nilai organisasi menjadi default anggota. Setiap orang dapat mengaktifkan atau menonaktifkannya jika tidak dikunci di tingkat atas. Hanya tersedia jika ada layanan terjemahan Chat.",
    },
    "translation.automaticLock": {
      label: "Penguncian terjemahan otomatis",
      description:
        "Alasan penerapan mewajibkan nilai setelan terjemahan otomatis Chat miliknya untuk semua organisasi dan pengguna. Kosongkan agar organisasi dan pengguna dapat memilih sendiri.",
    },
  },
  "vi-VN": {
    "translation.automatic": {
      label: "Dịch tự động trong Chat",
      description:
        "Hiển thị tin nhắn tiếng nước ngoài bằng ngôn ngữ của người đọc; nhấp một lần để xem bản gốc. Tổ chức kế thừa mặc định của hệ thống và thành viên kế thừa mặc định của tổ chức. Mỗi người có thể tự bật hoặc tắt nếu không bị khóa ở cấp cao hơn. Cần có dịch vụ dịch cho Chat.",
    },
    "translation.automaticLock": {
      label: "Khóa dịch tự động",
      description:
        "Lý do áp dụng bắt buộc cài đặt dịch tự động trong Chat của hệ thống cho mọi người. Để trống để tổ chức và cá nhân tự chọn.",
    },
  },
  "ar-SA": {
    "translation.automatic": {
      label: "الترجمة التلقائية في الدردشة",
      description:
        "يعرض رسائل الدردشة المكتوبة بلغة أخرى بلغة كل قارئ مع إتاحة النص الأصلي بنقرة واحدة. تمثّل قيمة النشر الإعداد الافتراضي للمؤسسات، وتمثّل قيمة المؤسسة الإعداد الافتراضي لأعضائها؛ ويمكن لكل شخص تفعيلها أو إيقافها ما لم تُقفل في مستوى أعلى. يتوفّر فقط عند تفعيل خدمة ترجمة للدردشة.",
    },
    "translation.automaticLock": {
      label: "قفل الترجمة التلقائية",
      description:
        "سبب فرض إعداد النشر للترجمة التلقائية في الدردشة على الجميع. اتركه فارغًا لتختار المؤسسات والأفراد بأنفسهم.",
    },
  },
  "fa-IR": {
    "translation.automatic": {
      label: "ترجمهٔ خودکار در گپ",
      description:
        "پیام‌های گپ به زبان‌های دیگر را به زبان خواننده ترجمه می‌کند و متن اصلی با یک کلیک در دسترس است. سازمان‌ها پیش‌فرض نصب و اعضا پیش‌فرض سازمان را به ارث می‌برند. اگر سطح بالاتر آن را قفل نکرده باشد، هر فرد می‌تواند تغییرش دهد. مترجم گپ لازم است.",
    },
    "translation.automaticLock": {
      label: "قفل ترجمهٔ خودکار",
      description:
        "دلیل قفل کردن تنظیم ترجمهٔ خودکار در گپ برای همهٔ سازمان‌ها و افراد در سطح نصب. اگر خالی باشد، سازمان‌ها و افراد خودشان انتخاب می‌کنند.",
    },
  },
} satisfies Record<string, typeof zhCN>;
