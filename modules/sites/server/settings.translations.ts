import zhCN from "./settings.zh-CN.ts";

export default {
  "zh-CN": zhCN,
  "zh-TW": {
    "sites.draftFiles": {
      label: "草稿檔案數量上限",
      description: "單一網站草稿最多可包含的檔案數量。",
    },
    "sites.draftMegabytes": {
      label: "草稿容量上限",
      description: "單一網站草稿的容量上限預設為 10 MB。圖片、影片和音訊會另外儲存在雲端硬碟中。",
    },
    "sites.home.landing": {
      label: "登入後開啟公司首頁",
      description:
        "公司首頁瀏覽對象中的成員登入後，是否先開啟公司首頁。關閉後，成員將從原本的起始頁開始，公司首頁仍保留在應用程式啟動器和其網址中。",
    },
    "sites.home.logoKilobytes": {
      label: "公司首頁標誌大小上限",
      description: "公司首頁標誌圖片的大小上限（單位：KB）。標誌會隨頁首傳送給每位開啟公司首頁的人，預設為 256 KB。",
    },
    "sites.origin": {
      label: "網站內容來源",
      description: "為預覽與已發布網頁設定獨立的主機名稱，並將其指向此伺服器。",
    },
    "sites.programsPublish": {
      label: "允許程式發布網站",
      description: "允許 MCP 和命令列程式代表具備發布權限的使用者發布及還原網站版本。",
    },
    "sites.publicPublishing": {
      label: "允許公開發布網站（匿名存取）",
      description:
        "允許網站管理者將已發布的網站設為公開，讓持有連結的外部訪客免登入即可查看靜態內容（不含私人試算表繫結資料）。",
    },
  },
  "zh-HK": {
    "sites.draftFiles": {
      label: "草稿檔案數目上限",
      description: "每份網站草稿可包含的檔案數目上限，預設為 500。",
    },
    "sites.draftMegabytes": {
      label: "草稿容量上限",
      description: "每份網站草稿的容量上限預設為 10 MB。圖片、影片和音訊會另外儲存在雲端硬碟。",
    },
    "sites.home.landing": {
      label: "登入後開啟公司主頁",
      description:
        "指定公司主頁的適用對象登入後是否先開啟公司主頁。關閉後仍從原有起始頁開始，也可從應用程式啟動器或原網址開啟公司主頁（SITE-12）。",
    },
    "sites.home.logoKilobytes": {
      label: "公司主頁標誌大小上限",
      description:
        "公司主頁標誌圖片的大小上限（KB）。每位開啟公司主頁的人都會隨頁首收到標誌。Google 未公佈 Google 協作平台的標誌上限，因此本模組預設為 256 KB。",
    },
    "sites.origin": {
      label: "網站內容來源",
      description:
        "設定與工作區分開的網站頁面網址，例如 https://sites.example.com，並將其指向此伺服器。如未設定，網站只會保留草稿，無法預覽或發佈。",
    },
    "sites.programsPublish": {
      label: "允許程式發佈網站",
      description:
        "允許應用程式透過 MCP 或命令列，代表有權限的用戶發佈及還原網站版本。關閉後，程式可提交草稿和要求預覽，由用戶在網站頁面發佈。",
    },
    "sites.publicPublishing": {
      label: "允許公開發佈網站（匿名存取）",
      description:
        "允許網站擁有者和管理員公開發佈網站，讓訪客憑連結毋須登入即可查看靜態內容。預設關閉。匿名訪客一律無法存取綁定的私人試算表資料。",
    },
  },
  "ja-JP": {
    "sites.draftFiles": {
      label: "下書きのファイル数上限",
      description: "1 つのサイトの下書きに含められる最大ファイル数です。",
    },
    "sites.draftMegabytes": {
      label: "下書きのサイズ上限",
      description:
        "1 つのサイトの下書きのサイズ上限は既定で 10 MB です。画像、動画、音声はドライブに別途保存されます。",
    },
    "sites.home.landing": {
      label: "ログイン後に会社のホームページを開く",
      description:
        "会社のホームページの対象ユーザーがログイン後に最初にこのページを開くかどうかを設定します。オフにすると従来の開始ページが表示され、会社のホームページはアプリランチャーや URL から開けます。",
    },
    "sites.home.logoKilobytes": {
      label: "会社のホームページのロゴサイズ上限",
      description:
        "会社のホームページのロゴ画像の上限サイズ（KB）です。ロゴはページを開く全員にヘッダーとともに送信されます。既定は 256 KB です。",
    },
    "sites.origin": {
      label: "サイト配信元",
      description:
        "サイトの配信先としてワークスペースとは別のアドレス（例：https://sites.example.com）を指定し、このサーバーに向けます。未設定の場合は下書きの保存のみ可能で、プレビューや公開はできません。",
    },
    "sites.programsPublish": {
      label: "プログラムによるサイト公開を許可",
      description:
        "公開権限を持つユーザーに代わり、MCP やコマンドラインのプログラムからサイトの公開とバージョンの復元を行うことを許可します。オフの場合、プログラムは下書きの送信とプレビューの要求のみ可能で、公開はユーザーがサイト画面で行います。",
    },
    "sites.publicPublishing": {
      label: "サイトの一般公開を許可（匿名アクセス）",
      description:
        "サイトのオーナーと管理者に一般公開を許可します。訪問者はリンクからログインせずに静的コンテンツを閲覧できます。既定はオフです。非公開のスプレッドシートの連携データは匿名の訪問者には公開されません。",
    },
  },
  "ko-KR": {
    "sites.draftFiles": {
      label: "초안당 최대 파일 수",
      description: "사이트 초안에 포함할 수 있는 최대 파일 수입니다.",
    },
    "sites.draftMegabytes": {
      label: "최대 초안 크기",
      description: "사이트 초안의 기본 최대 크기는 10 MB입니다. 이미지, 동영상, 오디오는 드라이브에 별도로 저장됩니다.",
    },
    "sites.home.landing": {
      label: "로그인하면 회사 홈 열기",
      description:
        "회사 홈의 대상 사용자가 로그인 후 회사 홈에서 시작할지 설정합니다. 끄면 기존 시작 페이지가 열리며 앱 런처와 해당 주소에서 회사 홈을 계속 열 수 있습니다.",
    },
    "sites.home.logoKilobytes": {
      label: "회사 홈 로고의 최대 크기",
      description:
        "회사 홈 로고 이미지의 최대 크기(KB)입니다. 회사 홈을 여는 모든 사용자에게 헤더와 함께 전송됩니다. 기본값은 256 KB입니다.",
    },
    "sites.origin": {
      label: "사이트 제공 출처",
      description:
        "사이트 페이지를 제공할 주소(예: https://sites.example.com)를 워크스페이스와 별도로 설정하고 이 서버를 가리키도록 합니다. 설정하지 않으면 초안만 보관하며 미리보기와 게시가 불가능합니다.",
    },
    "sites.programsPublish": {
      label: "프로그램의 사이트 게시 허용",
      description:
        "앱이 MCP 또는 명령줄을 통해 권한 있는 사용자를 대신하여 사이트 버전을 게시하고 복원하도록 허용합니다. 끄면 프로그램은 초안 제출과 미리보기 요청만 하고 사용자가 사이트 페이지에서 게시합니다.",
    },
    "sites.publicPublishing": {
      label: "사이트 공개 게시 허용(익명 액세스)",
      description:
        "사이트 소유자와 관리자가 사이트를 공개해 방문자가 링크로 로그인 없이 정적 콘텐츠를 보도록 허용합니다. 기본적으로 꺼져 있습니다. 연결된 비공개 스프레드시트 데이터는 익명 방문자에게 공개되지 않습니다.",
    },
  },
  "fr-FR": {
    "sites.draftFiles": {
      label: "Nombre maximal de fichiers par brouillon",
      description: "Nombre maximal de fichiers dans un brouillon de site, 500 par défaut (SITE-13).",
    },
    "sites.draftMegabytes": {
      label: "Taille maximale d’un brouillon",
      description:
        "Un brouillon de site peut contenir jusqu’à 10 Mo par défaut. Les images, vidéos et fichiers audio sont stockés séparément dans Drive (SITE-13).",
    },
    "sites.home.landing": {
      label: "Ouvrir l’accueil de l’entreprise à la connexion",
      description:
        "Les personnes visées par l’accueil de l’entreprise peuvent y accéder dès la connexion. Si l’option est désactivée, elles retrouvent leur page habituelle. L’accueil reste accessible via le lanceur d’applications et son adresse (SITE-12).",
    },
    "sites.home.logoKilobytes": {
      label: "Taille maximale du logo de l’accueil de l’entreprise",
      description:
        "Taille maximale du logo de l’accueil de l’entreprise en Ko. Le logo est envoyé avec l’en-tête à chaque visiteur. Google ne publiant pas de limite pour les logos Google Sites, la valeur par défaut est de 256 Ko.",
    },
    "sites.origin": {
      label: "Origine des sites",
      description:
        "Indiquez une adresse distincte de celle de l’espace de travail, par exemple https://sites.example.com, et faites-la pointer vers ce serveur. Sans elle, les brouillons sont conservés, mais aucun aperçu ni aucune publication n’est possible.",
    },
    "sites.programsPublish": {
      label: "Autoriser les programmes à publier des sites",
      description:
        "Autorisez les applications à publier et restaurer des versions de sites via MCP ou la ligne de commande pour les utilisateurs habilités. Sinon, les programmes soumettent les brouillons et demandent les aperçus, puis les utilisateurs publient depuis la page Sites.",
    },
    "sites.publicPublishing": {
      label: "Autoriser les sites publics en accès anonyme",
      description:
        "Autorisez les propriétaires et gestionnaires à publier des sites dont le contenu statique est accessible par lien sans connexion. Option désactivée par défaut. Les données liées à des feuilles de calcul privées restent invisibles aux visiteurs anonymes.",
    },
  },
  "de-DE": {
    "sites.draftFiles": {
      label: "Maximale Dateizahl pro Entwurf",
      description: "Maximale Anzahl von Dateien in einem Website-Entwurf, standardmäßig 500 (SITE-13).",
    },
    "sites.draftMegabytes": {
      label: "Maximale Entwurfsgröße",
      description:
        "Ein Website-Entwurf darf standardmäßig bis zu 10 MB umfassen. Bilder, Videos und Audio werden separat in Drive gespeichert (SITE-13).",
    },
    "sites.home.landing": {
      label: "Nach der Anmeldung auf der Firmenstartseite starten",
      description:
        "Festlegen, ob die Zielgruppe der Firmenstartseite nach der Anmeldung dort startet. Ist die Option deaktiviert, öffnet sich die bisherige Startseite. Die Firmenstartseite bleibt im App-Launcher und unter ihrer Adresse erreichbar (SITE-12).",
    },
    "sites.home.logoKilobytes": {
      label: "Maximale Logogröße auf der Firmenstartseite",
      description:
        "Maximale Größe des Firmenlogos in KB. Alle Besucher der Firmenstartseite erhalten es mit der Kopfzeile. Da Google keine Grenze für Logos in Google Sites veröffentlicht, verwendet dieses Modul standardmäßig 256 KB.",
    },
    "sites.origin": {
      label: "Ursprungsadresse für Websites",
      description:
        "Für Websites eine eigene Adresse außerhalb des Arbeitsbereichs angeben, z. B. https://sites.example.com, und auf diesen Server verweisen. Ohne Adresse bleiben Entwürfe erhalten; Vorschau und Veröffentlichung sind dann nicht möglich.",
    },
    "sites.programsPublish": {
      label: "Veröffentlichen von Websites durch Programme erlauben",
      description:
        "Programme dürfen über MCP oder die Befehlszeile im Namen berechtigter Personen Website-Versionen veröffentlichen und wiederherstellen. Ist diese Option deaktiviert, reichen Programme Entwürfe ein und fordern Vorschauen an; die Veröffentlichung erfolgt durch Personen direkt in Websites.",
    },
    "sites.publicPublishing": {
      label: "Öffentliche Websites mit anonymem Zugriff erlauben",
      description:
        "Website-Inhabern und -Verwaltern erlauben, statische Inhalte per Link ohne Anmeldung zugänglich zu machen. Standardmäßig deaktiviert. Verknüpfte Daten privater Tabellen bleiben anonymen Besuchern immer verborgen.",
    },
  },
  "es-ES": {
    "sites.draftFiles": {
      label: "Máximo de archivos por borrador",
      description: "Máximo de archivos que admite el borrador de un sitio, 500 por defecto (SITE-13).",
    },
    "sites.draftMegabytes": {
      label: "Tamaño máximo de un borrador",
      description:
        "Por defecto, el borrador de un sitio admite hasta 10 MB. Drive almacena imágenes, vídeos y audio por separado (SITE-13).",
    },
    "sites.home.landing": {
      label: "Abrir la página de inicio de la empresa al iniciar sesión",
      description:
        "Elige si los destinatarios de la página de inicio de la empresa empiezan en ella al iniciar sesión. Si se desactiva, se abre la página habitual y la de la empresa sigue disponible en el menú de aplicaciones y en su dirección (SITE-12).",
    },
    "sites.home.logoKilobytes": {
      label: "Tamaño máximo del logotipo de la página de inicio de la empresa",
      description:
        "Tamaño máximo del logotipo en KB. Se envía con el encabezado a quienes abren la página de inicio de la empresa. Google no publica un límite para los logotipos de Google Sites, por lo que el módulo usa 256 KB por defecto.",
    },
    "sites.origin": {
      label: "Origen de los sitios",
      description:
        "Configura una dirección para los sitios distinta de la del espacio de trabajo, como https://sites.example.com, y apúntala a este servidor. Sin ella se conservan los borradores, pero no se pueden previsualizar ni publicar.",
    },
    "sites.programsPublish": {
      label: "Permitir que los programas publiquen sitios",
      description:
        "Permite a las aplicaciones publicar y restaurar versiones de sitios por MCP o línea de comandos en nombre de usuarios autorizados. Si se desactiva, los programas envían borradores y solicitan vistas previas, y los usuarios publican desde la página de sitios.",
    },
    "sites.publicPublishing": {
      label: "Permitir sitios públicos con acceso anónimo",
      description:
        "Permite a propietarios y administradores publicar sitios cuyo contenido estático puede verse con el enlace sin iniciar sesión. Desactivado por defecto. Los visitantes anónimos nunca ven datos vinculados de hojas de cálculo privadas.",
    },
  },
  "ca-ES": {
    "sites.draftFiles": {
      label: "Màxim de fitxers per esborrany",
      description: "Màxim de fitxers que admet l’esborrany d’un lloc, 500 per defecte (SITE-13).",
    },
    "sites.draftMegabytes": {
      label: "Mida màxima d’un esborrany",
      description:
        "Per defecte, l’esborrany d’un lloc pot contenir fins a 10 MB. Drive emmagatzema les imatges, els vídeos i l’àudio per separat (SITE-13).",
    },
    "sites.home.landing": {
      label: "Obre la pàgina inicial de l’empresa en iniciar sessió",
      description:
        "Tria si els destinataris de la pàgina inicial de l’empresa hi comencen en iniciar la sessió. Si es desactiva, s’obre la pàgina habitual i la de l’empresa continua disponible al menú d’aplicacions i a la seva adreça (SITE-12).",
    },
    "sites.home.logoKilobytes": {
      label: "Mida màxima del logotip de la pàgina inicial de l’empresa",
      description:
        "Mida màxima del logotip en KB. S’envia amb la capçalera a qui obre la pàgina inicial de l’empresa. Google no publica cap límit per als logotips de Google Sites, de manera que el mòdul fa servir 256 KB per defecte.",
    },
    "sites.origin": {
      label: "Origen dels llocs web",
      description:
        "Configura una adreça per als llocs diferent de la de l’espai de treball, com ara https://sites.example.com, i fes-la apuntar a aquest servidor. Sense adreça es conserven els esborranys, però no es poden previsualitzar ni publicar.",
    },
    "sites.programsPublish": {
      label: "Permet que els programes publiquin llocs web",
      description:
        "Permet a les aplicacions publicar i restaurar versions de llocs per MCP o línia d’ordres en nom d’usuaris autoritzats. Si es desactiva, els programes envien esborranys i demanen previsualitzacions, i els usuaris publiquen des de la pàgina de llocs.",
    },
    "sites.publicPublishing": {
      label: "Permet llocs públics amb accés anònim",
      description:
        "Permet als propietaris i gestors publicar llocs amb contingut estàtic accessible per enllaç sense iniciar sessió. Desactivat per defecte. Els visitants anònims no veuen mai dades vinculades de fulls privats.",
    },
  },
  "it-IT": {
    "sites.draftFiles": {
      label: "Numero massimo di file per bozza",
      description: "Numero massimo di file in una bozza di sito, 500 per impostazione predefinita (SITE-13).",
    },
    "sites.draftMegabytes": {
      label: "Dimensione massima di una bozza",
      description:
        "Una bozza di sito può contenere fino a 10 MB per impostazione predefinita. Drive salva immagini, video e audio separatamente (SITE-13).",
    },
    "sites.home.landing": {
      label: "Apri la pagina iniziale aziendale all’accesso",
      description:
        "Scegli se i destinatari della pagina iniziale aziendale la vedono all’accesso. Se disattivato, si apre la pagina abituale e quella aziendale resta disponibile nell’Avvio app e al suo indirizzo (SITE-12).",
    },
    "sites.home.logoKilobytes": {
      label: "Dimensione massima del logo della pagina iniziale aziendale",
      description:
        "Dimensione massima del logo in KB. Viene inviato con l’intestazione a chi apre la pagina iniziale aziendale. Google non pubblica un limite per i loghi di Google Sites, perciò il modulo usa 256 KB per impostazione predefinita.",
    },
    "sites.origin": {
      label: "Origine dei siti",
      description:
        "Imposta per i siti un indirizzo diverso da quello dello spazio di lavoro, ad esempio https://sites.example.com, e fallo puntare a questo server. Senza indirizzo le bozze restano salvate, ma non sono disponibili anteprima e pubblicazione.",
    },
    "sites.programsPublish": {
      label: "Consenti ai programmi di pubblicare siti",
      description:
        "Consenti ai programmi di pubblicare e ripristinare versioni dei siti tramite MCP o riga di comando per conto di utenti autorizzati. Se disattivato, i programmi possono comunque inviare bozze e richiedere anteprime, mentre gli utenti pubblicano dalla pagina di Siti.",
    },
    "sites.publicPublishing": {
      label: "Consenti siti pubblici con accesso anonimo",
      description:
        "Consenti a proprietari e gestori di pubblicare siti con contenuti statici accessibili tramite link senza accedere. Opzione disattivata per impostazione predefinita. I dati collegati di fogli privati non sono mai visibili ai visitatori anonimi.",
    },
  },
  "pt-BR": {
    "sites.draftFiles": {
      label: "Máximo de arquivos por rascunho",
      description: "Número máximo de arquivos no rascunho de um site (500 por padrão).",
    },
    "sites.draftMegabytes": {
      label: "Tamanho máximo de um rascunho",
      description:
        "Por padrão, o rascunho de um site pode ter até 10 MB. Imagens, vídeos e áudios são armazenados separadamente no Drive.",
    },
    "sites.home.landing": {
      label: "Abrir a página inicial da empresa ao fazer login",
      description:
        "Define se as pessoas com acesso à página inicial da empresa começam nela após o login. Se desativado, a página inicial padrão é aberta e a página da empresa continua disponível no inicializador de apps e no endereço habitual.",
    },
    "sites.home.logoKilobytes": {
      label: "Tamanho máximo do logotipo da página inicial da empresa",
      description:
        "Tamanho máximo da imagem do logotipo da página inicial da empresa, em KB. O logotipo é enviado no cabeçalho para quem abrir a página. O padrão é 256 KB.",
    },
    "sites.origin": {
      label: "Origem dos sites",
      description:
        "Defina para os sites um endereço diferente do espaço de trabalho, como https://sites.example.com, e aponte para este servidor. Sem ele, os rascunhos são mantidos, mas não é possível visualizar nem publicar.",
    },
    "sites.programsPublish": {
      label: "Permitir que programas publiquem sites",
      description:
        "Permite que programas publiquem e restaurem versões de sites via MCP ou linha de comando em nome de usuários com permissão de publicação. Se desativado, os programas enviam rascunhos e solicitam prévias, e os usuários publicam na página do Sites.",
    },
    "sites.publicPublishing": {
      label: "Permitir sites públicos com acesso anônimo",
      description:
        "Permite que proprietários e gestores publiquem sites com conteúdo estático acessível por link sem login. Desativado por padrão. Visitantes anônimos nunca veem dados vinculados de planilhas privadas.",
    },
  },
  "ru-RU": {
    "sites.draftFiles": {
      label: "Максимум файлов в черновике",
      description: "Максимальное количество файлов в черновике сайта (по умолчанию — 500).",
    },
    "sites.draftMegabytes": {
      label: "Максимальный размер черновика",
      description:
        "По умолчанию черновик сайта может содержать до 10 МБ. Изображения, видео и аудио хранятся отдельно на Диске.",
    },
    "sites.home.landing": {
      label: "Открывать главную страницу компании при входе",
      description:
        "Открывать ли главную страницу компании при входе пользователям из её аудитории. При отключении открывается прежняя стартовая страница, а главная страница компании остаётся доступна в меню приложений и по своему адресу.",
    },
    "sites.home.logoKilobytes": {
      label: "Максимальный размер логотипа на главной странице компании",
      description:
        "Максимальный размер логотипа главной страницы компании в КБ. Логотип передаётся в шапке каждому посетителю. По умолчанию — 256 КБ.",
    },
    "sites.origin": {
      label: "Источник страниц сайтов",
      description:
        "Укажите для сайтов отдельный от рабочего пространства адрес, например https://sites.example.com, и направьте его на этот сервер. Без этого адреса черновики сохраняются, но предпросмотр и публикация недоступны.",
    },
    "sites.programsPublish": {
      label: "Разрешить программам публиковать сайты",
      description:
        "Разрешить программам публиковать и восстанавливать версии сайтов через MCP или командную строку от имени пользователей с нужными правами. Если отключено, программы отправляют черновики и запрашивают предпросмотр, а публикацию выполняют пользователи на странице «Сайты».",
    },
    "sites.publicPublishing": {
      label: "Разрешить публичные сайты с анонимным доступом",
      description:
        "Разрешить владельцам и администраторам публиковать сайты, чтобы по ссылке можно было просматривать статическое содержимое без входа. По умолчанию отключено. Данные связанных закрытых таблиц недоступны анонимным посетителям.",
    },
  },
  "pl-PL": {
    "sites.draftFiles": {
      label: "Maksymalna liczba plików w wersji roboczej",
      description: "Maksymalna liczba plików w jednej wersji roboczej witryny.",
    },
    "sites.draftMegabytes": {
      label: "Maksymalny rozmiar wersji roboczej",
      description:
        "Domyślny maksymalny rozmiar wersji roboczej jednej witryny to 10 MB. Obrazy, filmy i pliki audio są przechowywane osobno na Dysku.",
    },
    "sites.home.landing": {
      label: "Otwieraj stronę główną firmy po zalogowaniu",
      description:
        "Określa, czy osoby z grupy odbiorców strony głównej firmy widzą ją jako pierwszą po zalogowaniu. Po wyłączeniu otwiera się dotychczasowa strona startowa, a strona główna firmy pozostaje dostępna w menu aplikacji i pod swoim adresem.",
    },
    "sites.home.logoKilobytes": {
      label: "Maksymalny rozmiar logo strony głównej firmy",
      description:
        "Maksymalny rozmiar pliku logo strony głównej firmy w KB. Logo jest wysyłane w nagłówku do każdej osoby otwierającej stronę główną firmy. Domyślnie 256 KB.",
    },
    "sites.origin": {
      label: "Źródło treści witryn",
      description:
        "Ustaw dla witryn adres inny niż adres obszaru roboczego, np. https://sites.example.com, i skieruj go na ten serwer. Bez adresu wersje robocze pozostaną zapisane, ale podgląd i publikacja będą niedostępne.",
    },
    "sites.programsPublish": {
      label: "Zezwalaj programom na publikowanie witryn",
      description:
        "Pozwól aplikacjom publikować i przywracać wersje witryn przez MCP lub wiersz poleceń w imieniu uprawnionych użytkowników. Po wyłączeniu programy przesyłają wersje robocze i proszą o podgląd, a użytkownicy publikują na stronie witryn.",
    },
    "sites.publicPublishing": {
      label: "Zezwalaj na publiczne witryny z dostępem anonimowym",
      description:
        "Pozwól właścicielom i zarządzającym publikować witryny z treścią statyczną dostępną przez link bez logowania. Domyślnie wyłączone. Anonimowi goście nigdy nie widzą powiązanych danych z prywatnych arkuszy.",
    },
  },
  "sk-SK": {
    "sites.draftFiles": {
      label: "Najvyšší počet súborov v koncepte",
      description: "Najvyšší počet súborov v koncepte webu, predvolene 500 (SITE-13).",
    },
    "sites.draftMegabytes": {
      label: "Najväčšia veľkosť konceptu",
      description:
        "Koncept webu môže mať predvolene najviac 10 MB. Obrázky, videá a zvuk sa ukladajú samostatne na Disku (SITE-13).",
    },
    "sites.home.landing": {
      label: "Po prihlásení otvoriť domovskú stránku spoločnosti",
      description:
        "Určte, či sa cieľovej skupine po prihlásení najprv otvorí domovská stránka spoločnosti. Po vypnutí sa otvorí pôvodná úvodná stránka a domovská stránka spoločnosti zostane dostupná v spúšťači aplikácií a na svojej adrese (SITE-12).",
    },
    "sites.home.logoKilobytes": {
      label: "Najväčšia veľkosť loga domovskej stránky spoločnosti",
      description:
        "Najväčšia veľkosť obrázka loga v KB. Logo sa posiela s hlavičkou každému návštevníkovi domovskej stránky spoločnosti. Google nezverejňuje limit pre logá služby Google Sites, preto modul predvolene používa 256 KB.",
    },
    "sites.origin": {
      label: "Pôvod obsahu webov",
      description:
        "Zadajte pre weby adresu odlišnú od adresy pracovného priestoru, napr. https://sites.example.com, a nasmerujte ju na tento server. Bez nej sa koncepty zachovajú, ale ukážka ani publikovanie nebudú dostupné.",
    },
    "sites.programsPublish": {
      label: "Povoliť programom publikovať weby",
      description:
        "Povoľte programom publikovať a obnovovať verzie webov cez MCP alebo príkazový riadok v mene oprávnených používateľov. Po vypnutí môžu programy odosielať koncepty a žiadať o ukážky, zatiaľ čo používatelia publikujú z aplikácie Weby.",
    },
    "sites.publicPublishing": {
      label: "Povoliť verejné publikovanie webov (anonymný prístup)",
      description:
        "Povoľte vlastníkom a správcom publikovať weby so statickým obsahom dostupným cez odkaz bez prihlásenia. Predvolene vypnuté. Anonymní návštevníci nikdy neuvidia prepojené údaje zo súkromných tabuliek.",
    },
  },
  "id-ID": {
    "sites.draftFiles": {
      label: "Jumlah maksimum file per draf",
      description: "Jumlah maksimum file dalam satu draf situs; default 500 (SITE-13).",
    },
    "sites.draftMegabytes": {
      label: "Ukuran draf maksimum",
      description:
        "Secara default, setiap draf situs dapat memuat hingga 10 MB. Drive menyimpan gambar, video, dan audio secara terpisah (SITE-13).",
    },
    "sites.home.landing": {
      label: "Buka beranda perusahaan setelah masuk",
      description:
        "Tentukan apakah audiens beranda perusahaan langsung diarahkan ke beranda perusahaan setelah masuk. Jika nonaktif, halaman awal sebelumnya tetap digunakan, sementara beranda perusahaan tetap tersedia di peluncur aplikasi dan alamatnya (SITE-12).",
    },
    "sites.home.logoKilobytes": {
      label: "Ukuran maksimum logo beranda perusahaan",
      description:
        "Ukuran maksimum logo beranda perusahaan dalam KB. Logo dikirim bersama header ke setiap pengunjung beranda. Google tidak memublikasikan batas logo Google Sites sehingga modul ini menetapkan default 256 KB.",
    },
    "sites.origin": {
      label: "Asal halaman situs",
      description:
        "Atur alamat situs terpisah dari ruang kerja, misalnya https://sites.example.com, dan arahkan ke server ini. Tanpa alamat ini, draf tetap tersimpan tetapi tidak dapat dipratinjau atau diterbitkan.",
    },
    "sites.programsPublish": {
      label: "Izinkan program menerbitkan situs",
      description:
        "Izinkan program menerbitkan dan memulihkan versi situs melalui MCP atau baris perintah atas nama pengguna yang berwenang. Jika nonaktif, program mengirim draf dan meminta pratinjau, lalu pengguna menerbitkannya dari halaman situs.",
    },
    "sites.publicPublishing": {
      label: "Izinkan situs publik dengan akses anonim",
      description:
        "Izinkan pemilik dan pengelola menerbitkan situs agar konten statis dapat dilihat melalui tautan tanpa masuk. Secara default dinonaktifkan. Pengunjung anonim tidak pernah melihat data spreadsheet pribadi yang tertaut.",
    },
  },
  "vi-VN": {
    "sites.draftFiles": {
      label: "Số tệp tối đa trong bản nháp",
      description: "Số tệp tối đa trong bản nháp trang web, mặc định là 500 (SITE-13).",
    },
    "sites.draftMegabytes": {
      label: "Dung lượng bản nháp tối đa",
      description:
        "Mặc định mỗi bản nháp trang web có thể chứa tối đa 10 MB. Drive lưu riêng hình ảnh, video và âm thanh (SITE-13).",
    },
    "sites.home.landing": {
      label: "Mở trang chủ công ty sau khi đăng nhập",
      description:
        "Chọn có mở trang chủ công ty ngay sau khi đăng nhập cho những người thuộc đối tượng xem hay không. Khi tắt, hệ thống sẽ mở trang bắt đầu thông thường, còn trang chủ công ty vẫn có trong trình chạy ứng dụng và tại địa chỉ riêng (SITE-12).",
    },
    "sites.home.logoKilobytes": {
      label: "Kích thước logo tối đa của trang chủ công ty",
      description:
        "Kích thước tối đa của logo tính bằng KB. Logo được gửi cùng đầu trang cho mỗi người mở trang chủ công ty. Google không công bố giới hạn logo cho Google Sites nên mô-đun mặc định dùng 256 KB.",
    },
    "sites.origin": {
      label: "Nguồn phân phát trang web",
      description:
        "Đặt địa chỉ riêng để phân phát trang web, khác với không gian làm việc, ví dụ https://sites.example.com, và trỏ tới máy chủ này. Nếu thiếu địa chỉ, bản nháp vẫn được lưu nhưng không thể xem trước hoặc xuất bản.",
    },
    "sites.programsPublish": {
      label: "Cho phép chương trình xuất bản trang web",
      description:
        "Cho phép ứng dụng xuất bản và khôi phục phiên bản trang web qua MCP hoặc dòng lệnh thay mặt người dùng có quyền. Khi tắt, chương trình gửi bản nháp và yêu cầu xem trước, còn người dùng xuất bản từ trang quản lý trang web.",
    },
    "sites.publicPublishing": {
      label: "Cho phép xuất bản trang web công khai (truy cập ẩn danh)",
      description:
        "Cho phép chủ sở hữu và người quản lý xuất bản trang web để khách có liên kết xem nội dung tĩnh mà không cần đăng nhập. Mặc định tắt. Khách ẩn danh không bao giờ thấy dữ liệu liên kết từ bảng tính riêng tư.",
    },
  },
  "ar-SA": {
    "sites.draftFiles": {
      label: "أقصى عدد للملفات في المسودة",
      description: "الحد الأقصى لعدد الملفات التي يمكن أن تتضمّنها مسودة الموقع الواحد.",
    },
    "sites.draftMegabytes": {
      label: "أقصى حجم للمسودة",
      description:
        "يبلغ الحد الأقصى لحجم مسودة الموقع الواحد 10 MB افتراضيًا. وتُخزَّن الصور ومقاطع الفيديو والصوتيات بشكل منفصل في Drive.",
    },
    "sites.home.landing": {
      label: "فتح الصفحة الرئيسية للشركة عند تسجيل الدخول",
      description:
        "حدّد ما إذا كانت الصفحة الرئيسية للشركة تُفتح أولاً عند تسجيل دخول جمهورها. وعند التعطيل، يبدأون من صفحة البدء السابقة، وتبقى الصفحة الرئيسية للشركة متاحة في مشغّل التطبيقات وعبر عنوانها.",
    },
    "sites.home.logoKilobytes": {
      label: "أقصى حجم لشعار الصفحة الرئيسية للشركة",
      description:
        "الحد الأقصى لحجم صورة شعار الصفحة الرئيسية للشركة بوحدة KB. يُرسَل الشعار ضمن الترويسة إلى كل من يفتح الصفحة الرئيسية للشركة. القيمة الافتراضية 256 KB.",
    },
    "sites.origin": {
      label: "مصدر محتوى المواقع",
      description:
        "خصّص اسم مضيف منفصلًا لصفحات المعاينة والصفحات المنشورة، مثل https://sites.example.com، ووجّهه إلى هذا الخادم. فمن دونه، تُحفظ المسودات ولا تتوفر المعاينة أو النشر.",
    },
    "sites.programsPublish": {
      label: "السماح للبرامج بنشر المواقع",
      description:
        "اسمح لبرامج MCP وسطر الأوامر بنشر إصدارات المواقع واستعادتها نيابةً عن المستخدمين ذوي صلاحية النشر. عند التعطيل، ترسل البرامج المسودات وتطلب المعاينة، وينشر المستخدمون من صفحة المواقع.",
    },
    "sites.publicPublishing": {
      label: "السماح بالنشر العام للمواقع (وصول مجهول)",
      description:
        "اسمح لمالكي المواقع ومديريها بنشرها علنًا ليتمكن الزوار من عرض المحتوى الثابت عبر رابط دون تسجيل الدخول. الخيار معطّل افتراضيًا. لا تظهر بيانات جداول البيانات الخاصة المرتبطة أبدًا للزوار المجهولين.",
    },
  },
  "fa-IR": {
    "sites.draftFiles": {
      label: "حداکثر تعداد فایل‌های پیش‌نویس",
      description: "حداکثر تعداد فایل‌ها در هر پیش‌نویس سایت، به‌طور پیش‌فرض 500 (SITE-13).",
    },
    "sites.draftMegabytes": {
      label: "حداکثر اندازه پیش‌نویس",
      description:
        "هر پیش‌نویس سایت به‌طور پیش‌فرض تا 10 MB ظرفیت دارد. تصاویر، ویدیو و صدا جداگانه در درایو ذخیره می‌شوند (SITE-13).",
    },
    "sites.home.landing": {
      label: "باز کردن صفحهٔ اصلی شرکت پس از ورود",
      description:
        "تعیین کنید مخاطبان صفحهٔ اصلی شرکت پس از ورود از آنجا شروع کنند یا نه. در حالت خاموش صفحهٔ آغازین قبلی باز می‌شود و صفحهٔ شرکت همچنان از راه‌انداز برنامه‌ها و نشانی خود در دسترس است (SITE-12).",
    },
    "sites.home.logoKilobytes": {
      label: "حداکثر اندازهٔ نشان صفحهٔ اصلی شرکت",
      description:
        "حداکثر اندازهٔ تصویر نشان بر حسب KB. نشان همراه سربرگ برای هر بازدیدکنندهٔ صفحهٔ اصلی شرکت فرستاده می‌شود. چون Google سقف اندازهٔ نشان Google Sites را منتشر نمی‌کند، این ماژول به‌طور پیش‌فرض 256 KB در نظر می‌گیرد.",
    },
    "sites.origin": {
      label: "مبدأ صفحه‌های سایت",
      description:
        "نشانی جداگانه‌ای از فضای کاری برای ارائهٔ صفحه‌های سایت، مانند https://sites.example.com، تعیین و به این سرور هدایت کنید. بدون آن پیش‌نویس‌ها باقی می‌مانند، اما پیش‌نمایش و انتشار ممکن نیست.",
    },
    "sites.programsPublish": {
      label: "اجازه انتشار سایت توسط برنامه‌ها",
      description:
        "به برنامه‌ها اجازه دهید از طریق MCP یا خط فرمان به نمایندگی از کاربران مجاز نسخه‌های سایت را منتشر و بازیابی کنند. در حالت خاموش، برنامه‌ها پیش‌نویس می‌فرستند و پیش‌نمایش درخواست می‌کنند و کاربران از صفحه سایت‌ها منتشر می‌کنند.",
    },
    "sites.publicPublishing": {
      label: "اجازه انتشار عمومی سایت با دسترسی ناشناس",
      description:
        "به مالکان و مدیران سایت اجازه انتشار عمومی بدهید تا بازدیدکنندگان با پیوند و بدون ورود محتوای ثابت را ببینند. پیش‌فرض خاموش است. داده‌های پیوندی صفحه‌گسترده‌های خصوصی هرگز به بازدیدکنندگان ناشناس نشان داده نمی‌شوند.",
    },
  },
} satisfies Record<string, typeof zhCN>;
