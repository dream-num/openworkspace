import zhCN from "./features.zh-CN.ts";

export default {
  "zh-CN": zhCN,
  "zh-TW": {
    "office.generation": {
      name: "產生簡報",
      description:
        "依指示製作簡報、草擬或修改單張投影片，也能草擬、校對或精簡文件。套用前會先顯示變更。會傳送指示、目前文件或簡報的相關內容、範例文件和指定的來源文件。",
    },
    "office.sheetAi": {
      name: "試算表中的 AI",
      description:
        "計算儲存格與範圍中的 =AI() 公式、依指示產生與修訂表格及公式，並建立可編輯的試算表畫布。會傳送你的提示詞、參照的儲存格範圍與指定的來源文件。",
    },
    "office.illustrations": {
      name: "簡報插圖與文件配圖",
      description: "依描述產生簡報插圖及文件配圖，插入前可預覽。會傳送描述及選用的目前投影片或文件內容。",
    },
    "office.imageIsolation": {
      name: "擷取圖片主體",
      description:
        "移除圖片背景，將主體存成透明背景 PNG，供文件與簡報使用。會將所選圖片與選用的主體提示傳送給指定的圖片模型。",
    },
    "office.spoken": {
      name: "文件朗讀與投影片旁白",
      description:
        "逐節朗讀文件，將音訊檔存放在文件旁，並為簡報的每張投影片產生旁白稿與音訊。會將文件段落或投影片旁白稿傳送給所選的語音模型。",
    },
  },
  "zh-HK": {
    "office.generation": {
      name: "產生簡報",
      description:
        "按指示製作簡報、草擬或修改單張投影片，亦能草擬、校對或精簡文件。套用前會先顯示變更。會傳送指示、目前文件或簡報的相關內容、範例文件及指定的來源文件。",
    },
    "office.sheetAi": {
      name: "試算表中的 AI",
      description:
        "計算儲存格及範圍內的 =AI() 公式、按指示產生及修訂表格與公式，並建立可編輯的試算表畫布。會傳送提示、所參照的儲存格範圍及指定的來源文件。",
    },
    "office.illustrations": {
      name: "簡報插圖及文件配圖",
      description: "按描述產生簡報插圖及文件配圖，插入前可先預覽。會傳送畫面描述及選用的目前投影片或文件內容。",
    },
    "office.imageIsolation": {
      name: "擷取圖片主體",
      description:
        "移除圖片背景，將主體擷取為透明背景 PNG，方便在文件及簡報中預覽及插入。會將所選圖片及選用的主體提示傳送至所選的圖像模型。",
    },
    "office.spoken": {
      name: "文件朗讀及投影片旁白",
      description:
        "逐節朗讀文件，將音訊檔儲存在文件旁，並為簡報的每張投影片產生旁白稿及音訊。會將文件段落或投影片旁白稿傳送至所選的語音模型。",
    },
  },
  "ja-JP": {
    "office.generation": {
      name: "プレゼンテーションの生成",
      description:
        "指示に基づいてプレゼンテーションや個別のスライドを作成するほか、ドキュメントの下書き作成、校正、短縮も行い、変更を反映する前にレビュー用に表示します。入力した指示、現在のドキュメントまたはプレゼンテーションのコンテキスト、サンプルドキュメント、および指定した参照ドキュメントが送信されます。",
    },
    "office.sheetAi": {
      name: "スプレッドシートの AI",
      description:
        "スプレッドシートでセルや範囲の =AI() 数式を計算し、指示に基づくシートや数式の作成・修正、編集可能なスプレッドシートキャンバスの生成を行います。プロンプト、参照されたセル範囲、および指定した参照ドキュメントが送信されます。",
    },
    "office.illustrations": {
      name: "スライドのイラストとドキュメントの画像",
      description:
        "スライド用のイラストやドキュメント用の画像を生成し、挿入前にプレビューを表示します。入力した画像の説明と、必要に応じて現在のスライドまたはドキュメントのコンテキストが送信されます。",
    },
    "office.imageIsolation": {
      name: "画像の被写体切り抜き",
      description:
        "画像の背景を削除し、ドキュメントやスライドでプレビューして挿入できる透過背景 PNG として被写体を切り抜きます。選択した画像と任意の被写体のヒントが、選択した画像モデルに送信されます。",
    },
    "office.spoken": {
      name: "ドキュメントの読み上げとスライドのナレーション",
      description:
        "ドキュメントをセクション単位で読み上げてドライブ上の同じ場所に音声ファイルを保存し、プレゼンテーションの各スライドのナレーション原稿と音声を生成します。ドキュメントのセクションまたはスライドのナレーション原稿が、選択した音声モデルに送信されます。",
    },
  },
  "ko-KR": {
    "office.generation": {
      name: "프레젠테이션 생성",
      description:
        "지시에 따라 프레젠테이션이나 개별 슬라이드를 만들고, 문서의 초안을 작성하거나 교정·요약합니다. 변경사항을 적용하기 전에 미리 검토할 수 있습니다. 사용자의 지시, 현재 문서나 프레젠테이션의 맥락, 예시 문서, 지정한 참조 문서를 전송합니다.",
    },
    "office.sheetAi": {
      name: "스프레드시트의 AI",
      description:
        "셀과 범위의 =AI() 수식을 계산하고, 지시에 따라 수식이 포함된 스프레드시트를 생성·수정하며, 편집 가능한 스프레드시트 캔버스를 만듭니다. 프롬프트, 참조한 셀 범위(선택 사항), 지정한 참조 문서를 전송합니다.",
    },
    "office.illustrations": {
      name: "일러스트 및 이미지",
      description:
        "설명을 바탕으로 슬라이드용 일러스트와 문서용 이미지를 생성하며, 삽입하기 전에 미리 볼 수 있습니다. 화면 설명과 현재 슬라이드 또는 문서의 맥락(선택 사항)을 전송합니다.",
    },
    "office.imageIsolation": {
      name: "이미지 피사체 분리",
      description:
        "문서와 슬라이드에서 미리 보고 삽입할 수 있도록 배경을 제거하고 주요 피사체를 투명 PNG로 분리합니다. 선택한 이미지와 피사체 힌트(선택 사항)를 지정한 이미지 모델에 전송합니다.",
    },
    "office.spoken": {
      name: "문서 읽어 주기 및 슬라이드 내레이션",
      description:
        "문서를 섹션별로 읽어 드라이브의 해당 문서 옆에 오디오 파일로 저장하고, 각 슬라이드의 내레이션 대본과 오디오를 생성합니다. 문서 섹션이나 슬라이드 내레이션을 선택한 음성 모델에 전송합니다.",
    },
  },
  "fr-FR": {
    "office.generation": {
      name: "Génération de présentations",
      description:
        "Crée une présentation ou une diapositive à partir de vos consignes, et rédige, relit ou condense un document en soumettant les modifications pour validation avant de les appliquer. Envoie vos consignes, le contexte du document ou de la présentation en cours, le document d’exemple et les sources indiquées.",
    },
    "office.sheetAi": {
      name: "IA dans les feuilles de calcul",
      description:
        "Calcule les formules =AI() dans les cellules et les plages, génère ou modifie des tableaux et des formules à partir de vos consignes, et crée des canevas de feuille de calcul modifiables. Envoie votre consigne, les plages de cellules référencées et les documents sources indiqués.",
    },
    "office.illustrations": {
      name: "Illustrations et images",
      description:
        "Crée des illustrations dans les présentations et des images dans les documents à partir d’une description, avec aperçu avant insertion. Envoie la description visuelle et, en option, le contexte de la diapositive ou du document en cours.",
    },
    "office.imageIsolation": {
      name: "Extraction du sujet d’une image",
      description:
        "Supprime l’arrière-plan et extrait le sujet au format PNG transparent pour le prévisualiser et l’insérer dans vos documents et présentations. Envoie l’image sélectionnée et une indication facultative sur le sujet au modèle d’image choisi.",
    },
    "office.spoken": {
      name: "Lecture de documents et narration des diapositives",
      description:
        "Lit le document section par section et enregistre le fichier audio à côté dans Drive, et génère un texte de narration ainsi que l’audio pour chaque diapositive d’une présentation. Envoie les sections du document ou les textes de narration au modèle vocal sélectionné.",
    },
  },
  "de-DE": {
    "office.generation": {
      name: "Präsentationen erstellen",
      description:
        "Erstellt nach Vorgabe Präsentationen oder einzelne Folien und verfasst, korrigiert oder kürzt Dokumente; Änderungen werden vor der Übernahme zur Prüfung angezeigt. Sendet Anweisungen, den Kontext des geöffneten Dokuments oder der Präsentation, das Beispieldokument sowie angegebene Quelldokumente.",
    },
    "office.sheetAi": {
      name: "KI in Tabellen",
      description:
        "Berechnet =AI()-Formeln in Zellen und Bereichen, generiert und überarbeitet Tabellen sowie Formeln nach Vorgabe und erstellt bearbeitbare Tabellenentwürfe. Sendet die Eingabe, referenzierte Zellbereiche und angegebene Quelldokumente.",
    },
    "office.illustrations": {
      name: "Illustrationen und Bilder",
      description:
        "Erstellt aus einer Beschreibung Illustrationen für Folien und Bilder für Dokumente mit Vorschau vor dem Einfügen. Sendet die Beschreibung und optional den Kontext der geöffneten Folie oder des Dokuments.",
    },
    "office.imageIsolation": {
      name: "Bildmotiv freistellen",
      description:
        "Entfernt den Bildhintergrund und stellt das Motiv als transparentes PNG zur Vorschau und zum Einfügen in Dokumente und Folien frei. Sendet das ausgewählte Bild und optional einen Hinweis zum Motiv an das gewählte Bildmodell.",
    },
    "office.spoken": {
      name: "Dokumente vorlesen und Folien vertonen",
      description:
        "Liest Dokumente abschnittsweise vor und speichert die Audiodatei daneben in Drive; erstellt zudem Sprechertexte und Audio für jede Präsentationsfolie. Sendet Dokumentabschnitte oder Sprechertexte an das gewählte Sprachsynthesemodell.",
    },
  },
  "es-ES": {
    "office.generation": {
      name: "Generación de presentaciones",
      description:
        "Crea presentaciones o diapositivas a partir de instrucciones y redacta, corrige o acorta documentos, mostrando una vista previa antes de aplicar cambios. Envía las instrucciones, el contexto del documento o la presentación abiertos, el ejemplo y los documentos de origen indicados.",
    },
    "office.sheetAi": {
      name: "IA en Hojas de cálculo",
      description:
        "Calcula fórmulas =AI() en celdas e intervalos, crea y revisa hojas de cálculo con fórmulas y genera lienzos editables. Envía la instrucción, los intervalos de referencia opcionales y los documentos de origen indicados.",
    },
    "office.illustrations": {
      name: "Ilustraciones e imágenes",
      description:
        "Crea ilustraciones para diapositivas e imágenes para documentos a partir de una descripción y las muestra antes de insertarlas. Envía la descripción y, opcionalmente, el contexto de la diapositiva o el documento abiertos.",
    },
    "office.imageIsolation": {
      name: "Aislar el sujeto de la imagen",
      description:
        "Quita el fondo y aísla el sujeto como PNG transparente para documentos y diapositivas. Envía la imagen y una indicación opcional sobre el sujeto al modelo de imagen seleccionado.",
    },
    "office.spoken": {
      name: "Lectura de documentos y narración de diapositivas",
      description:
        "Lee el documento por secciones y guarda un archivo de audio junto a él en Drive. Genera el guion y la narración para cada diapositiva. Envía las secciones o los guiones al modelo de voz elegido.",
    },
  },
  "ca-ES": {
    "office.generation": {
      name: "Generació de presentacions",
      description:
        "Crea presentacions segons les instruccions, redacta o modifica diapositives i redacta, corregeix o escurça documents. Mostra els canvis abans d’aplicar-los. Envia les instruccions, el context del document o la presentació oberts, l’exemple i els documents d’origen indicats.",
    },
    "office.sheetAi": {
      name: "IA als fulls de càlcul",
      description:
        "Calcula fórmules =AI() en cel·les i intervals, crea i revisa fulls de càlcul amb fórmules i genera llenços editables. Envia la instrucció, els intervals de referència opcionals i els documents d’origen indicats.",
    },
    "office.illustrations": {
      name: "Il·lustracions i imatges",
      description:
        "Crea il·lustracions per a diapositives i imatges per a documents a partir d’una descripció i les mostra abans d’inserir-les. Envia la descripció i, opcionalment, el context de la diapositiva o el document oberts.",
    },
    "office.imageIsolation": {
      name: "Aïllament del subjecte de la imatge",
      description:
        "Treu el fons i aïlla el subjecte en un PNG transparent per a documents i diapositives. Envia la imatge i una pista opcional sobre el subjecte al model d’imatge triat.",
    },
    "office.spoken": {
      name: "Lectura de documents i narració de diapositives",
      description:
        "Llegeix el document per seccions i en desa un fitxer d’àudio al costat. Genera el guió i l’àudio de narració per a cada diapositiva. Envia les seccions o els guions al model de veu triat.",
    },
  },
  "it-IT": {
    "office.generation": {
      name: "Generazione di presentazioni",
      description:
        "Crea presentazioni in base alle istruzioni, prepara o modifica singole diapositive e redige, corregge o sintetizza documenti, mostrando le modifiche in anteprima. Invia le istruzioni, il contesto del documento o della presentazione corrente, il documento di esempio e le fonti indicate.",
    },
    "office.sheetAi": {
      name: "IA in Fogli",
      description:
        "Calcola le formule =AI() in celle e intervalli, crea e modifica fogli di lavoro e formule in base alle istruzioni e genera fogli interattivi modificabili. Invia la richiesta, gli eventuali intervalli di celle citati e i documenti di origine indicati.",
    },
    "office.illustrations": {
      name: "Illustrazioni e immagini",
      description:
        "Crea illustrazioni per le diapositive e immagini per i documenti a partire da una descrizione, con anteprima prima dell’inserimento. Invia la descrizione e l’eventuale contesto della diapositiva o del documento aperto.",
    },
    "office.imageIsolation": {
      name: "Isolamento del soggetto dell’immagine",
      description:
        "Rimuove lo sfondo e isola il soggetto in un PNG trasparente per documenti e diapositive. Invia l’immagine e l’eventuale indicazione sul soggetto al modello di immagini scelto.",
    },
    "office.spoken": {
      name: "Lettura di documenti e narrazione delle diapositive",
      description:
        "Legge il documento per sezioni e salva un file audio in Drive accanto al documento. Crea il testo e l’audio della narrazione per ogni diapositiva. Invia le sezioni del documento o i testi della narrazione al modello vocale scelto.",
    },
  },
  "pt-BR": {
    "office.generation": {
      name: "Geração de apresentações",
      description:
        "Cria apresentações a partir de instruções, elabora ou altera slides e redige, revisa ou encurta documentos, exibindo as alterações para revisão antes de aplicá-las. Envia as instruções, o contexto do documento ou da apresentação atual, o documento de exemplo e os documentos de origem indicados.",
    },
    "office.sheetAi": {
      name: "IA no Planilhas",
      description:
        "Calcula fórmulas =AI() em células e intervalos, cria e revisa planilhas com fórmulas e gera telas editáveis de planilhas. Envia o comando, os intervalos de referência opcionais e os documentos de origem indicados.",
    },
    "office.illustrations": {
      name: "Ilustrações e imagens",
      description:
        "Cria ilustrações para slides e imagens para documentos com base em uma descrição e mostra uma prévia antes de inseri-las. Envia a descrição e, opcionalmente, o contexto do slide ou do documento atual.",
    },
    "office.imageIsolation": {
      name: "Isolamento de objeto em imagens",
      description:
        "Remove o fundo e isola o objeto principal em um PNG transparente para documentos e slides. Envia a imagem e uma dica opcional sobre o objeto ao modelo de imagem escolhido.",
    },
    "office.spoken": {
      name: "Leitura de documentos e narração de slides",
      description:
        "Lê o documento por seção e salva um arquivo de áudio ao lado dele no Drive. Também cria o roteiro e o áudio da narração de cada slide. Envia as seções ou os roteiros ao modelo de voz escolhido.",
    },
  },
  "ru-RU": {
    "office.generation": {
      name: "Создание презентаций",
      description:
        "Создаёт презентации и отдельные слайды по описанию, а также готовит, вычитывает и сокращает документы, предлагая изменения на проверку перед применением. Отправляет инструкции, контекст текущего документа или презентации, образец документа и указанные исходные документы.",
    },
    "office.sheetAi": {
      name: "ИИ в Таблицах",
      description:
        "Вычисляет формулы =AI() в ячейках и диапазонах, формирует и обновляет таблицы с формулами по описанию, а также создаёт редактируемый холст таблицы. Отправляет запрос, указанные диапазоны ячеек и выбранные исходные документы.",
    },
    "office.illustrations": {
      name: "Иллюстрации и изображения",
      description:
        "Создаёт по описанию иллюстрации для слайдов и изображения для документов и показывает их перед вставкой. Отправляет описание и при необходимости контекст текущего слайда или документа.",
    },
    "office.imageIsolation": {
      name: "Выделение объекта на изображении",
      description:
        "Удаляет фон и сохраняет основной объект в PNG с прозрачным фоном для просмотра и вставки в документы и слайды. Отправляет выбранное изображение и необязательную подсказку об объекте выбранной модели обработки изображений.",
    },
    "office.spoken": {
      name: "Озвучивание документов и слайдов",
      description:
        "Озвучивает документ по разделам и сохраняет аудиофайл рядом с ним. Создаёт текст и озвучку для каждого слайда. Отправляет разделы или текст диктора выбранной модели синтеза речи.",
    },
  },
  "pl-PL": {
    "office.generation": {
      name: "Generowanie prezentacji",
      description:
        "Tworzy prezentację według instrukcji, opracowuje lub zmienia slajdy oraz pisze, poprawia lub skraca dokumenty. Pokazuje zmiany przed ich zastosowaniem. Wysyła instrukcje, kontekst otwartego dokumentu lub prezentacji, przykładowy dokument i wskazane dokumenty źródłowe.",
    },
    "office.sheetAi": {
      name: "AI w Arkuszach",
      description:
        "Oblicza formuły =AI() w komórkach i zakresach, generuje i modyfikuje tabele z formułami oraz tworzy edytowalne kanwy arkuszy. Wysyła polecenie, wskazane zakresy komórek oraz wybrane dokumenty źródłowe.",
    },
    "office.illustrations": {
      name: "Ilustracje i obrazy",
      description:
        "Na podstawie opisu tworzy ilustracje do slajdów i obrazy do dokumentów. Wyświetla podgląd przed wstawieniem. Wysyła opis i opcjonalnie kontekst otwartego slajdu lub dokumentu.",
    },
    "office.imageIsolation": {
      name: "Wyodrębnianie obiektu z obrazu",
      description:
        "Usuwa tło i wyodrębnia główny obiekt jako plik PNG z przezroczystym tłem do podglądu i wstawienia w dokumentach oraz slajdach. Wysyła wybrany obraz i opcjonalną wskazówkę dotyczącą obiektu do wybranego modelu obrazu.",
    },
    "office.spoken": {
      name: "Czytanie dokumentów i narracja slajdów",
      description:
        "Czyta dokument sekcjami i zapisuje obok niego plik audio. Tworzy tekst i nagranie narracji dla każdego slajdu. Wysyła sekcje lub tekst narracji do wybranego modelu mowy.",
    },
  },
  "sk-SK": {
    "office.generation": {
      name: "Generovanie prezentácií",
      description:
        "Vytvorí prezentáciu podľa pokynov, navrhne alebo upraví snímku a pripraví, skontroluje či skráti dokument. Zmeny pred použitím zobrazí na kontrolu. Odosiela pokyny, kontext otvoreného dokumentu alebo prezentácie, vzorový dokument a určené zdrojové dokumenty.",
    },
    "office.sheetAi": {
      name: "AI v tabuľkách",
      description:
        "Vyhodnocuje vzorce =AI() v bunkách a rozsahoch, vytvára a upravuje tabuľky so vzorcami a vytvára upraviteľné plátna tabuliek. Odosiela pokyn, prípadné odkazované rozsahy buniek a určené zdrojové dokumenty.",
    },
    "office.illustrations": {
      name: "Ilustrácie a obrázky",
      description:
        "Podľa opisu vytvorí ilustrácie na snímky a obrázky do dokumentov s náhľadom pred vložením. Odosiela opis a voliteľne kontext otvorenej snímky alebo dokumentu.",
    },
    "office.imageIsolation": {
      name: "Izolácia objektu na obrázku",
      description:
        "Odstráni pozadie a vyčlení hlavný objekt ako súbor PNG s priehľadným pozadím na náhľad a vloženie do dokumentov a snímok. Vybraný obrázok a voliteľné upresnenie objektu odošle zvolenému obrazovému modelu.",
    },
    "office.spoken": {
      name: "Čítanie dokumentov a komentár k snímkam",
      description:
        "Prečíta dokument po častiach a vedľa neho na Disk uloží zvukový súbor. Pre každú snímku prezentácie vytvorí text komentára aj zvuk. Časti dokumentu alebo komentáre odošle vybranému hlasovému modelu.",
    },
  },
  "id-ID": {
    "office.generation": {
      name: "Pembuatan presentasi",
      description:
        "Membuat presentasi dari petunjuk, menyusun atau mengubah satu slide, serta menyusun, mengoreksi, atau meringkas dokumen. Perubahan ditampilkan sebelum diterapkan. Petunjuk, konteks dokumen atau presentasi yang sedang dibuka, dokumen contoh, dan dokumen sumber yang dipilih akan dikirim.",
    },
    "office.sheetAi": {
      name: "AI di Spreadsheet",
      description:
        "Menghitung rumus =AI() dalam sel dan rentang, membuat dan merevisi spreadsheet dengan rumus, serta membuat kanvas spreadsheet yang dapat diedit. Mengirim perintah, rentang sel rujukan opsional, dan dokumen sumber yang ditentukan.",
    },
    "office.illustrations": {
      name: "Ilustrasi dan gambar",
      description:
        "Membuat ilustrasi slide dan gambar dokumen dari deskripsi, dengan pratinjau sebelum disisipkan. Mengirim deskripsi dan konteks opsional dari slide atau dokumen yang terbuka.",
    },
    "office.imageIsolation": {
      name: "Pemisahan subjek gambar",
      description:
        "Menghapus latar belakang dan memisahkan subjek utama sebagai PNG transparan untuk dokumen dan slide. Mengirim gambar dan petunjuk subjek opsional ke model gambar yang dipilih.",
    },
    "office.spoken": {
      name: "Pembacaan dokumen dan narasi slide",
      description:
        "Membaca dokumen per bagian dan menyimpan audio di samping dokumen. Membuat naskah dan audio narasi setiap slide. Mengirim bagian dokumen atau naskah narasi ke model suara yang dipilih.",
    },
  },
  "vi-VN": {
    "office.generation": {
      name: "Tạo bản trình bày",
      description:
        "Tạo bản trình bày hoặc từng trang chiếu theo chỉ dẫn; soạn thảo, hiệu đính hoặc rút gọn tài liệu, đồng thời cho xem xét trước khi áp dụng thay đổi. Gửi chỉ dẫn, ngữ cảnh tài liệu hoặc bản trình bày đang mở, tài liệu mẫu và tài liệu nguồn đã chỉ định.",
    },
    "office.sheetAi": {
      name: "AI trong Trang tính",
      description:
        "Tính công thức =AI() trong ô và dải ô, tạo và chỉnh sửa bảng tính có công thức, đồng thời tạo vùng làm việc bảng tính có thể chỉnh sửa. Gửi câu lệnh, dải ô tham chiếu nếu có và tài liệu nguồn được chỉ định.",
    },
    "office.illustrations": {
      name: "Hình minh họa và hình ảnh",
      description:
        "Tạo hình minh họa cho trang chiếu và hình ảnh cho tài liệu từ mô tả, có xem trước khi chèn. Gửi mô tả và ngữ cảnh tùy chọn của trang chiếu hoặc tài liệu đang mở.",
    },
    "office.imageIsolation": {
      name: "Tách chủ thể trong ảnh",
      description:
        "Xóa nền và tách chủ thể thành ảnh PNG trong suốt dùng cho tài liệu và trang chiếu. Gửi ảnh và gợi ý tùy chọn về chủ thể đến mô hình hình ảnh đã chọn.",
    },
    "office.spoken": {
      name: "Đọc tài liệu và thuyết minh trang chiếu",
      description:
        "Đọc từng phần tài liệu và tạo tệp âm thanh bên cạnh tài liệu. Tạo kịch bản và âm thanh thuyết minh cho từng trang chiếu. Gửi các phần tài liệu hoặc kịch bản đến mô hình giọng nói đã chọn.",
    },
  },
  "ar-SA": {
    "office.generation": {
      name: "إنشاء العروض التقديمية",
      description:
        "يُنشئ عرضًا تقديميًا وفق التعليمات، ويُعدّ شريحة مفردة أو يعدّلها، ويكتب المستندات أو يدقّقها أو يختصرها، مع عرض التغييرات للمراجعة قبل تطبيقها. يُرسل التعليمات وسياق المستند أو العرض التقديمي المفتوح والمستند النموذجي والمصادر المحددة.",
    },
    "office.sheetAi": {
      name: "الذكاء الاصطناعي في جداول البيانات",
      description:
        "يحسب صيغ =AI() في الخلايا والنطاقات، وينشئ جداول البيانات وصيغها ويعدّلها وفق التعليمات، ويُنشئ لوحات جداول بيانات قابلة للتعديل. يُرسل الطلب ونطاقات الخلايا المُشار إليها والمستندات المصدر المحددة.",
    },
    "office.illustrations": {
      name: "الرسوم التوضيحية والصور",
      description:
        "ينشئ رسومًا توضيحية للشرائح وصورًا للمستندات من وصف، ويعرضها للمعاينة قبل الإدراج. يُرسل الوصف وسياق الشريحة أو المستند المفتوح اختياريًا.",
    },
    "office.imageIsolation": {
      name: "عزل العنصر الرئيسي في الصورة",
      description:
        "يزيل خلفية الصورة ويعزل العنصر الرئيسي في ملف PNG شفاف لمعاينتها وإدراجها في المستندات والشرائح. يُرسل الصورة المحددة وتلميح العنصر الاختياري إلى نموذج الصور المحدد.",
    },
    "office.spoken": {
      name: "قراءة المستندات والتعليق الصوتي على الشرائح",
      description:
        "يقرأ المستند قسمًا قسمًا ويحفظ الملف الصوتي بجانبه في Drive، وينشئ نص التعليق الصوتي وملفه الصوتي لكل شريحة. يُرسل أقسام المستند أو نصوص التعليق الصوتي إلى النموذج الصوتي المحدد.",
    },
  },
  "fa-IR": {
    "office.generation": {
      name: "ایجاد ارائه",
      description:
        "در ارائه‌ها بر اساس توضیحات شما ارائه یا تک‌اسلاید می‌سازد و در سندها پیش‌نویس تهیه، ویرایش یا خلاصه‌سازی می‌کند و تغییرات را پیش از اعمال برای بازبینی نمایش می‌دهد. توضیحات کاربر، بافت سند یا ارائهٔ فعلی، سند نمونه و اسناد منبع مشخص‌شده را ارسال می‌کند.",
    },
    "office.sheetAi": {
      name: "هوش مصنوعی در صفحه‌گسترده",
      description:
        "فرمول‌های =AI() را در سلول‌ها و محدوده‌ها محاسبه می‌کند، صفحه‌گسترده و فرمول را بر اساس توضیحات می‌سازد و اصلاح می‌کند و بوم صفحه‌گستردهٔ قابل‌ویرایش ایجاد می‌کند. درخواست کاربر، محدوده‌های ارجاع‌شده و اسناد منبع مشخص‌شده را ارسال می‌کند.",
    },
    "office.illustrations": {
      name: "تصویرسازی و عکس‌ها",
      description:
        "بر اساس توضیحات کاربر، برای اسلایدها تصویرسازی و برای سندها تصویر تولید می‌کند و پیش از درج، پیش‌نمایش آن را نشان می‌دهد. توضیحات تصویر و در صورت نیاز، بافت اسلاید یا سند فعلی را ارسال می‌کند.",
    },
    "office.imageIsolation": {
      name: "جداسازی سوژهٔ تصویر",
      description:
        "پس‌زمینهٔ تصویر را حذف و سوژه را به‌صورت PNG با پس‌زمینهٔ شفاف استخراج می‌کند تا در سندها و اسلایدها پیش‌نمایش و درج شود. تصویر انتخاب‌شده و توضیحات اختیاری سوژه را به مدل تصویر انتخابی ارسال می‌کند.",
    },
    "office.spoken": {
      name: "خواندن اسناد و گویندگی اسلایدها",
      description:
        "سند را بخش‌به‌بخش می‌خواند و فایل صوتی را در درایو ذخیره می‌کند و برای هر اسلاید ارائه، متن گویندگی و صدا تولید می‌کند. بخش‌های سند یا متن گویندگی اسلاید را به مدل گفتار انتخابی ارسال می‌کند.",
    },
  },
} satisfies Record<string, typeof zhCN>;
