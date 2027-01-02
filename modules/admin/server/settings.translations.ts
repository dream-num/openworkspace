import zhCN from "./settings.zh-CN.ts";

export default {
  "zh-CN": zhCN,
  "zh-TW": {
    "admin.dataExportRetentionDays": {
      label: "資料匯出封存檔保留天數",
      description: "組織資料匯出完成後，封存檔可供下載的天數。預設為 30 天，與 Google Workspace 資料匯出相同。",
    },
    "admin.memberTakeoutAllowed": {
      label: "允許成員匯出自己的資料（Takeout）",
      description:
        "啟用後，訪客以外的組織成員可申請並下載僅含本人資料的 Takeout 封存檔。所有操作都會記錄在管理員稽核記錄中。",
    },
  },
  "zh-HK": {
    "admin.dataExportRetentionDays": {
      label: "數據匯出封存檔保留日數",
      description: "機構數據匯出完成後，封存檔可供下載的日數。預設為 30 日，與 Google Workspace 數據匯出相同。",
    },
    "admin.memberTakeoutAllowed": {
      label: "允許成員自助匯出個人數據（Takeout）",
      description:
        "啟用後，訪客以外的機構成員可發起並下載只含本人數據的個人 Takeout 匯出檔，所有操作均會記錄在管理員審計記錄中。",
    },
  },
  "ja-JP": {
    "admin.dataExportRetentionDays": {
      label: "データエクスポートアーカイブの保存日数",
      description:
        "組織のデータエクスポート完了後、アーカイブをダウンロードできる日数です。既定は Google Workspace のデータエクスポートと同じ 30 日です。",
    },
    "admin.memberTakeoutAllowed": {
      label: "メンバーによる自分のデータのエクスポートを許可（Takeout）",
      description:
        "有効にすると、ゲスト以外の組織メンバーが自分のデータだけを含む Takeout アーカイブをリクエストしてダウンロードできます。すべての操作は管理者の監査ログに記録されます。",
    },
  },
  "ko-KR": {
    "admin.dataExportRetentionDays": {
      label: "데이터 내보내기 보관 파일 유지 기간(일)",
      description:
        "조직 데이터 내보내기가 완료된 후 보관 파일을 다운로드할 수 있는 기간입니다. 기본값은 Google Workspace 데이터 내보내기와 같은 30일입니다.",
    },
    "admin.memberTakeoutAllowed": {
      label: "구성원의 개인 데이터 내보내기 허용(Takeout)",
      description:
        "사용 설정하면 게스트가 아닌 조직 구성원이 본인의 데이터만 포함된 개인 Takeout 파일을 요청하고 다운로드할 수 있으며, 모든 작업은 관리자 감사 로그에 기록됩니다.",
    },
  },
  "fr-FR": {
    "admin.dataExportRetentionDays": {
      label: "Conservation des archives d’exportation de données (jours)",
      description:
        "Nombre de jours pendant lesquels l’archive des données de l’organisation reste téléchargeable après l’exportation. Par défaut, 30 jours comme pour l’exportation de données Google Workspace.",
    },
    "admin.memberTakeoutAllowed": {
      label: "Autoriser les membres à exporter leurs données (Takeout)",
      description:
        "Une fois l’option activée, les membres hors invités peuvent demander et télécharger une archive Takeout contenant uniquement leurs données. Chaque étape figure dans le journal d’audit de l’organisation.",
    },
  },
  "de-DE": {
    "admin.dataExportRetentionDays": {
      label: "Aufbewahrung von Datenexportarchiven (Tage)",
      description:
        "So viele Tage bleibt ein fertiges Datenexportarchiv der Organisation vor dem Ablauf zum Herunterladen verfügbar (standardmäßig 30 Tage, wie beim Datenexport von Google Workspace).",
    },
    "admin.memberTakeoutAllowed": {
      label: "Mitgliedern den Export eigener Daten erlauben (Takeout)",
      description:
        "Wenn aktiviert, können Organisationsmitglieder (außer Gästen) einen persönlichen Takeout-Export anfordern und herunterladen, der ausschließlich ihre eigenen Daten enthält. Alle Vorgänge werden im Admin-Prüfprotokoll protokolliert.",
    },
  },
  "es-ES": {
    "admin.dataExportRetentionDays": {
      label: "Conservación de archivos de exportación de datos (días)",
      description:
        "Días durante los que el archivo de datos de la organización se puede descargar tras la exportación. El valor predeterminado es de 30 días, como en Google Workspace.",
    },
    "admin.memberTakeoutAllowed": {
      label: "Permitir a los miembros exportar sus propios datos (Takeout)",
      description:
        "Si se activa, los miembros que no sean invitados pueden solicitar y descargar una exportación de Takeout solo con sus datos. Todas las acciones quedan registradas en el registro de auditoría de administración.",
    },
  },
  "ca-ES": {
    "admin.dataExportRetentionDays": {
      label: "Conservació dels arxius d’exportació de dades (dies)",
      description:
        "Dies durant els quals l’arxiu d’exportació de dades de l’organització es pot baixar abans que caduqui. Per defecte, 30 dies, com a Google Workspace.",
    },
    "admin.memberTakeoutAllowed": {
      label: "Permet que els membres exportin les seves dades (Takeout)",
      description:
        "Si s’activa, els membres de l’organització que no siguin convidats poden sol·licitar i baixar un arxiu de Takeout només amb les seves dades. Totes les accions queden registrades al registre d’auditoria d’administració.",
    },
  },
  "it-IT": {
    "admin.dataExportRetentionDays": {
      label: "Conservazione degli archivi di esportazione dati (giorni)",
      description:
        "Giorni in cui è possibile scaricare l’archivio dei dati dell’organizzazione dopo l’esportazione. Il valore predefinito è 30 giorni, come in Google Workspace.",
    },
    "admin.memberTakeoutAllowed": {
      label: "Consenti ai membri di esportare i propri dati (Takeout)",
      description:
        "Se attivo, i membri non ospiti possono richiedere e scaricare un archivio Takeout con i soli dati personali. Ogni operazione viene registrata nel log di controllo dell’amministratore.",
    },
  },
  "pt-BR": {
    "admin.dataExportRetentionDays": {
      label: "Retenção dos arquivos de exportação de dados (dias)",
      description:
        "Dias em que o arquivo de dados da organização fica disponível para download após a exportação. O padrão é 30 dias, como na exportação de dados do Google Workspace.",
    },
    "admin.memberTakeoutAllowed": {
      label: "Permitir que os membros exportem os próprios dados (Takeout)",
      description:
        "Quando ativada, a opção permite que membros que não sejam convidados solicitem e baixem uma exportação Takeout apenas com os próprios dados. Todas as ações são registradas no registro de auditoria do administrador.",
    },
  },
  "ru-RU": {
    "admin.dataExportRetentionDays": {
      label: "Срок хранения архивов экспорта данных (дней)",
      description:
        "Сколько дней после экспорта данных организации можно скачать архив. По умолчанию 30 дней, как при экспорте данных Google Workspace.",
    },
    "admin.memberTakeoutAllowed": {
      label: "Разрешить участникам экспорт своих данных (Takeout)",
      description:
        "Если этот параметр включён, участники организации (кроме гостей) могут запрашивать и скачивать персональный архив Takeout только со своими данными. Все действия фиксируются в журнале аудита администратора.",
    },
  },
  "pl-PL": {
    "admin.dataExportRetentionDays": {
      label: "Okres przechowywania archiwów eksportu danych (dni)",
      description:
        "Liczba dni, przez które po eksporcie można pobrać archiwum danych organizacji. Domyślnie 30 dni, jak w eksporcie danych Google Workspace.",
    },
    "admin.memberTakeoutAllowed": {
      label: "Zezwalaj członkom na eksport własnych danych (Takeout)",
      description:
        "Po włączeniu członkowie organizacji, z wyjątkiem gości, mogą rozpocząć i pobrać osobisty eksport Takeout wyłącznie z własnymi danymi. Wszystkie działania są rejestrowane w dzienniku audytu administratora.",
    },
  },
  "sk-SK": {
    "admin.dataExportRetentionDays": {
      label: "Uchovávanie archívov exportovaných údajov (dni)",
      description:
        "Počet dní, počas ktorých je dokončený archív exportu údajov organizácie dostupný na stiahnutie pred vypršaním platnosti (predvolene 30 dní, rovnako ako pri exporte údajov Google Workspace).",
    },
    "admin.memberTakeoutAllowed": {
      label: "Povoliť členom export vlastných údajov (Takeout)",
      description:
        "Po zapnutí môžu členovia organizácie okrem hostí požiadať o osobný export Takeout obsahujúci iba ich vlastné údaje a stiahnuť si ho. Všetky akcie sa zaznamenávajú v denníku auditu správcu.",
    },
  },
  "id-ID": {
    "admin.dataExportRetentionDays": {
      label: "Masa simpan arsip ekspor data (hari)",
      description:
        "Jumlah hari arsip ekspor data organisasi yang telah selesai tersedia untuk diunduh sebelum kedaluwarsa (default 30 hari, sama seperti ekspor data Google Workspace).",
    },
    "admin.memberTakeoutAllowed": {
      label: "Izinkan anggota mengekspor data mereka sendiri (Takeout)",
      description:
        "Jika diaktifkan, anggota organisasi selain tamu dapat meminta dan mengunduh ekspor Takeout pribadi yang hanya berisi data mereka sendiri. Semua tindakan dicatat di log audit admin.",
    },
  },
  "vi-VN": {
    "admin.dataExportRetentionDays": {
      label: "Thời hạn lưu tệp xuất dữ liệu (ngày)",
      description:
        "Số ngày có thể tải xuống tệp lưu trữ dữ liệu của tổ chức sau khi xuất xong. Mặc định là 30 ngày, giống tính năng xuất dữ liệu của Google Workspace.",
    },
    "admin.memberTakeoutAllowed": {
      label: "Cho phép thành viên tự xuất dữ liệu cá nhân (Takeout)",
      description:
        "Khi bật, thành viên tổ chức (trừ khách) có thể yêu cầu và tải xuống bản xuất Takeout cá nhân chỉ chứa dữ liệu của riêng mình. Mọi thao tác đều được ghi vào nhật ký kiểm tra của quản trị viên.",
    },
  },
  "ar-SA": {
    "admin.dataExportRetentionDays": {
      label: "مدة الاحتفاظ بأرشيف تصدير البيانات (بالأيام)",
      description:
        "عدد الأيام التي يبقى فيها أرشيف بيانات المؤسسة متاحًا للتنزيل بعد اكتمال التصدير. القيمة التلقائية 30 يومًا كما في تصدير بيانات Google Workspace.",
    },
    "admin.memberTakeoutAllowed": {
      label: "السماح للأعضاء بتصدير بياناتهم الخاصة (Takeout)",
      description:
        "عند التفعيل، يمكن لأعضاء المؤسسة من غير الضيوف طلب أرشيف Takeout يقتصر على بياناتهم وتنزيله، وتُسجَّل جميع العمليات في سجل تدقيق المشرف.",
    },
  },
  "fa-IR": {
    "admin.dataExportRetentionDays": {
      label: "مدت نگهداری بایگانی خروجی داده‌ها (روز)",
      description:
        "تعداد روزهایی که بایگانی داده‌های سازمان پس از پایان خروجی‌گیری پیش از انقضا برای بارگیری در دسترس است (پیش‌فرض مانند خروجی داده‌های Google Workspace برابر ۳۰ روز است).",
    },
    "admin.memberTakeoutAllowed": {
      label: "اجازهٔ خروجی‌گیری اعضا از داده‌های خود (Takeout)",
      description:
        "با فعال‌سازی این گزینه، اعضای سازمان به‌جز مهمانان می‌توانند خروجی Takeout شخصی که فقط شامل داده‌های خودشان است را درخواست و بارگیری کنند. همهٔ عملیات در گزارش حسابرسی مدیر ثبت می‌شود.",
    },
  },
} satisfies Record<string, typeof zhCN>;
