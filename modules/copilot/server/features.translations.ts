import zhCN from "./features.zh-CN.ts";

export default {
  "zh-CN": zhCN,
  "zh-TW": {
    "copilot.agentWork": {
      name: "工作區代理程式自主執行",
      description:
        "個人代理程式會在工作時間依排程自主執行，也會在發生與使用者相關的事項時觸發，並傳送變更內容及工作區工具為使用者傳回的結果。",
      off: "組織尚未啟用自主工作。管理員可在「AI 模型與政策 › 功能」中啟用。",
      noModel: "組織尚未為自主工作選擇模型。管理員可在「AI 模型與政策 › 功能」中選擇。",
    },
    "copilot.answersAloud": {
      name: "朗讀 Copilot 回答",
      description: "應使用者要求，將 Copilot 的回答文字傳送給語音模型朗讀。",
    },
    "copilot.assistant": {
      name: "Copilot",
      description: "側邊欄助理會回答問題並代為操作，並將你的要求及工作區工具為你傳回的內容傳送給模型。",
      off: "組織尚未啟用 Copilot。管理員可前往「管理控制台 › 應用程式 › AI 與知識 › AI 模型與政策 › 功能」啟用。",
      noModel: "組織尚未為 Copilot 選擇模型。管理員可在「AI 模型與政策 › 功能」中選擇。",
    },
    "copilot.callHosting": {
      name: "代理程式主持會議",
      description: "受指派的工作區代理程式會在即時通話中輪流發言，根據共享資料回答問題，並透過通話語音播放回覆。",
    },
    "copilot.dictation": {
      name: "Copilot 語音輸入",
      description: "說話時將音訊傳送給語音模型，轉成 Copilot 提示詞。",
    },
    "copilot.images": {
      name: "Copilot 圖片生成",
      description:
        "使用組織的標準圖片模型在 Copilot 中產生及編輯圖片，會傳送圖片描述和風格指示。編輯時也會傳送提供的原圖。",
    },
  },
  "zh-HK": {
    "copilot.agentWork": {
      name: "工作區代理程式自主執行",
      description:
        "代理程式會在工作時間內按排程自主執行，亦會在發生與用戶相關的事項時執行，並傳送變更內容及工作區工具為用戶傳回的結果。",
      off: "機構尚未啟用自主工作。管理員可在「AI 模型及政策 › 功能」中啟用。",
      noModel: "機構尚未為自主工作選擇模型。管理員可在「AI 模型及政策 › 功能」中選擇。",
    },
    "copilot.answersAloud": {
      name: "朗讀 Copilot 回覆",
      description: "按用戶要求，將 Copilot 的回覆文字傳送至語音模型朗讀。",
    },
    "copilot.assistant": {
      name: "Copilot",
      description: "側欄助理會回答問題及代為操作，將你的要求及工作區工具為你傳回的內容傳送至模型。",
      off: "機構尚未啟用 Copilot。管理員可前往「管理控制台 › 應用程式 › AI 及知識 › AI 模型及政策 › 功能」啟用。",
      noModel: "機構尚未為 Copilot 選擇模型。管理員可在「AI 模型及政策 › 功能」中選擇。",
    },
    "copilot.callHosting": {
      name: "代理程式主持會議",
      description: "獲委任的工作區代理程式會在即時通話中輪流發言，根據共用資料回答問題，並透過通話語音播放回覆。",
    },
    "copilot.dictation": {
      name: "Copilot 語音輸入",
      description: "說話時將音訊傳送至語音模型，轉為 Copilot 提示。",
    },
    "copilot.images": {
      name: "Copilot 圖像生成",
      description:
        "使用機構的標準圖像模型在 Copilot 中產生及編輯圖像，會傳送圖像描述及風格指示。編輯時亦會傳送所提供的原圖。",
    },
  },
  "ja-JP": {
    "copilot.agentWork": {
      name: "ワークスペースエージェントの自律実行",
      description:
        "各自のエージェントが勤務時間内のスケジュールに従ってタスクを実行し、本人に関係する出来事が発生した際にも自律的に対応します。変更内容と、ツールから本人に返された結果を送信します。",
      off: "組織で自律タスクが無効です。管理者は［AI モデルとポリシー › 機能］で有効にできます。",
      noModel: "組織で自律タスク用のモデルが未選択です。管理者は［AI モデルとポリシー › 機能］で選択できます。",
    },
    "copilot.answersAloud": {
      name: "Copilot の回答の読み上げ",
      description: "依頼に応じて Copilot の回答文を音声モデルに送信し、読み上げます。",
    },
    "copilot.assistant": {
      name: "Copilot",
      description:
        "サイドパネルのアシスタントが質問に答え、操作を代行します。依頼内容とワークスペースのツールが本人に返した結果を送信します。",
      off: "組織で Copilot が無効です。管理者は［管理コンソール › アプリ › AI とナレッジ › AI モデルとポリシー › 機能］で有効にできます。",
      noModel: "組織で Copilot 用のモデルが未選択です。管理者は［AI モデルとポリシー › 機能］で選択できます。",
    },
    "copilot.callHosting": {
      name: "エージェントによる会議の進行",
      description:
        "指名されたワークスペースエージェントが通話に参加し、順番に発言して、参加者全員が閲覧できる資料に基づき音声で質問に答えます。",
    },
    "copilot.dictation": {
      name: "Copilot の音声入力",
      description: "話している間に音声を音声モデルに送信し、Copilot のプロンプトに変換します。",
    },
    "copilot.images": {
      name: "Copilot の画像生成",
      description:
        "組織の標準画像モデルで Copilot 内の画像を生成・編集します。画像のプロンプトとスタイルの指示を送信します。編集時には、指定した元の画像も送信します。",
    },
  },
  "ko-KR": {
    "copilot.agentWork": {
      name: "워크스페이스 에이전트 자율 실행",
      description:
        "워크스페이스 에이전트가 근무 시간 중 일정에 따라 작업하거나 사용자와 관련된 사항이 발생할 때 자율적으로 처리합니다. 변경 내용과 워크스페이스 도구가 사용자에게 반환한 결과를 전송합니다.",
      off: "조직에서 자율 작업을 사용 설정하지 않았습니다. 관리자가 AI 모델 및 정책 › 기능에서 켤 수 있습니다.",
      noModel: "조직에서 자율 작업 모델을 선택하지 않았습니다. 관리자가 AI 모델 및 정책 › 기능에서 선택할 수 있습니다.",
    },
    "copilot.answersAloud": {
      name: "Copilot 답변 읽어 주기",
      description: "요청 시 Copilot의 답변 텍스트를 음성 모델로 보내 읽어 줍니다.",
    },
    "copilot.assistant": {
      name: "Copilot",
      description:
        "측면 패널의 어시스턴트가 질문에 답하고 작업을 대신 수행합니다. 사용자의 요청과 워크스페이스 도구가 해당 사용자에게 반환한 내용을 전송합니다.",
      off: "조직에서 Copilot을 사용 설정하지 않았습니다. 관리자가 관리 콘솔 › 앱 › AI 및 지식 › AI 모델 및 정책 › 기능에서 켤 수 있습니다.",
      noModel: "조직에서 Copilot 모델을 선택하지 않았습니다. 관리자가 AI 모델 및 정책 › 기능에서 선택할 수 있습니다.",
    },
    "copilot.callHosting": {
      name: "에이전트의 회의 진행",
      description:
        "지정된 워크스페이스 에이전트가 실시간 통화에서 차례로 발언하며, 모든 참석자가 볼 수 있는 자료를 바탕으로 질문에 음성으로 답합니다.",
    },
    "copilot.dictation": {
      name: "Copilot 음성 입력",
      description: "말하는 동안 오디오를 음성 모델에 보내 Copilot 프롬프트로 변환합니다.",
    },
    "copilot.images": {
      name: "Copilot 이미지 생성",
      description:
        "조직의 표준 이미지 모델로 Copilot에서 이미지를 생성하고 편집합니다. 이미지 프롬프트와 스타일 지침을 전송합니다. 편집할 때 제공한 원본 이미지도 전송합니다.",
    },
  },
  "fr-FR": {
    "copilot.agentWork": {
      name: "Exécution autonome de l’agent de l’espace de travail",
      description:
        "L’agent de l’espace de travail agit de façon autonome selon un planning pendant les heures de travail et lors d’événements concernant l’utilisateur. Il transmet les modifications et les résultats des outils de l’espace de travail pour cet utilisateur.",
      off: "Les tâches autonomes sont désactivées dans votre organisation. Un administrateur peut les activer dans Modèles et règles d’IA › Fonctionnalités.",
      noModel:
        "Votre organisation n’a pas choisi de modèle pour les tâches autonomes. Un administrateur peut en choisir un dans Modèles et règles d’IA › Fonctionnalités.",
    },
    "copilot.answersAloud": {
      name: "Lecture des réponses de Copilot",
      description: "Sur demande, envoie le texte de la réponse de Copilot à un modèle vocal pour le lire à voix haute.",
    },
    "copilot.assistant": {
      name: "Copilot",
      description:
        "L’assistant du panneau latéral répond et agit pour vous. Il envoie votre demande et les résultats que les outils de l’espace de travail vous renvoient.",
      off: "Copilot est désactivé dans votre organisation. Un administrateur peut l’activer dans Administration › Applications › IA et connaissances › Modèles et règles d’IA › Fonctionnalités.",
      noModel:
        "Votre organisation n’a pas choisi de modèle pour Copilot. Un administrateur peut en choisir un dans Modèles et règles d’IA › Fonctionnalités.",
    },
    "copilot.callHosting": {
      name: "Animation de réunion par un agent",
      description:
        "L’agent désigné intervient à son tour dans l’appel en direct et répond à voix haute aux questions à partir des sources partagées.",
    },
    "copilot.dictation": {
      name: "Saisie vocale dans Copilot",
      description: "Envoie l’audio au modèle vocal pendant la dictée pour créer une consigne Copilot.",
    },
    "copilot.images": {
      name: "Génération d’images dans Copilot",
      description:
        "Crée et modifie des images dans Copilot avec le modèle d’image standard de l’organisation. Envoie la description et les indications de style. Pour les modifications, envoie également l’image d’origine fournie.",
    },
  },
  "de-DE": {
    "copilot.agentWork": {
      name: "Selbstständiger Arbeitsbereich-Agent",
      description:
        "Der persönliche Agent arbeitet selbstständig nach Zeitplan während der Arbeitszeit und bei relevanten Ereignissen. Er sendet Änderungen und die für die Person bereitgestellten Ergebnisse der Werkzeuge im Arbeitsbereich.",
      off: "Autonome Aufgaben sind für Ihre Organisation deaktiviert. Die Administration kann sie unter KI-Modelle und Richtlinien › Funktionen aktivieren.",
      noModel:
        "Ihre Organisation hat kein Modell für autonome Aufgaben ausgewählt. Die Administration kann eines unter KI-Modelle und Richtlinien › Funktionen auswählen.",
    },
    "copilot.answersAloud": {
      name: "Copilot-Antworten vorlesen",
      description: "Sendet auf Wunsch die Antwort von Copilot zum Vorlesen an ein Sprachsynthesemodell.",
    },
    "copilot.assistant": {
      name: "Copilot",
      description:
        "Der Assistent in der Seitenleiste antwortet und handelt in Ihrem Auftrag. Er sendet Ihre Anfrage und die Ergebnisse, die Ihnen die Werkzeuge des Arbeitsbereichs liefern.",
      off: "Copilot ist für Ihre Organisation deaktiviert. Die Administration kann ihn unter Verwaltung › Apps › KI und Wissen › KI-Modelle und Richtlinien › Funktionen aktivieren.",
      noModel:
        "Ihre Organisation hat kein Modell für Copilot ausgewählt. Die Administration kann eines unter KI-Modelle und Richtlinien › Funktionen auswählen.",
    },
    "copilot.callHosting": {
      name: "Besprechungsleitung durch einen Agenten",
      description:
        "Der beauftragte Arbeitsbereich-Agent beteiligt sich reihum am laufenden Gespräch und beantwortet Fragen per Sprache anhand gemeinsamer Quellen.",
    },
    "copilot.dictation": {
      name: "Spracheingabe in Copilot",
      description:
        "Sendet Audio während des Sprechens an ein Spracherkennungsmodell, das daraus eine Eingabe für Copilot erstellt.",
    },
    "copilot.images": {
      name: "Bilderstellung in Copilot",
      description:
        "Erstellt und bearbeitet Bilder in Copilot mit dem Standardbildmodell der Organisation. Sendet Bildbeschreibung und Stilvorgaben. Beim Bearbeiten wird auch das bereitgestellte Originalbild gesendet.",
    },
  },
  "es-ES": {
    "copilot.agentWork": {
      name: "Ejecución autónoma del agente del espacio de trabajo",
      description:
        "El agente actúa por su cuenta en horario laboral y cuando ocurre algo relacionado contigo. Envía los cambios y los resultados de las herramientas del espacio de trabajo.",
      off: "Tu organización no ha activado las tareas autónomas. Un administrador puede activarlas en Modelos y políticas de IA › Funciones.",
      noModel:
        "Tu organización no ha elegido un modelo para tareas autónomas. Un administrador puede elegir uno en Modelos y políticas de IA › Funciones.",
    },
    "copilot.answersAloud": {
      name: "Lectura de respuestas de Copilot",
      description:
        "Envía el texto de la respuesta de Copilot a un modelo de voz para leerlo en voz alta cuando se solicita.",
    },
    "copilot.assistant": {
      name: "Copilot",
      description:
        "El asistente del panel lateral responde y actúa en tu nombre. Envía tu solicitud y los resultados que te devuelven las herramientas del espacio de trabajo.",
      off: "Tu organización no ha activado Copilot. Un administrador puede activarlo en Administración › Aplicaciones › IA y conocimiento › Modelos y políticas de IA › Funciones.",
      noModel:
        "Tu organización no ha elegido un modelo para Copilot. Un administrador puede elegir uno en Modelos y políticas de IA › Funciones.",
    },
    "copilot.callHosting": {
      name: "Reuniones dirigidas por un agente",
      description:
        "El agente del espacio de trabajo designado interviene por turnos en la llamada en directo y responde por voz a partir de información que todos los participantes pueden leer.",
    },
    "copilot.dictation": {
      name: "Entrada de voz en Copilot",
      description: "Envía el audio al modelo de voz mientras hablas para convertirlo en una instrucción para Copilot.",
    },
    "copilot.images": {
      name: "Generación de imágenes en Copilot",
      description:
        "Genera y edita imágenes en Copilot con el modelo de imagen estándar de la organización. Envía la descripción y las indicaciones de estilo. Al editar, también envía la imagen original proporcionada.",
    },
  },
  "ca-ES": {
    "copilot.agentWork": {
      name: "Execució autònoma de l’agent de l’espai de treball",
      description:
        "L’agent de l’espai de treball executa tasques programades en horari laboral i actua quan hi ha novetats que t’afecten. Envia els canvis i els resultats de les eines de l’espai de treball en nom teu.",
      off: "L’organització no ha activat les tasques autònomes. Un administrador les pot activar a Models i polítiques d’IA › Funcions.",
      noModel:
        "L’organització no ha triat cap model per a tasques autònomes. Un administrador en pot triar un a Models i polítiques d’IA › Funcions.",
    },
    "copilot.answersAloud": {
      name: "Lectura de respostes de Copilot",
      description:
        "Envia el text de la resposta de Copilot a un model de veu perquè el llegeixi en veu alta quan ho demanis.",
    },
    "copilot.assistant": {
      name: "Copilot",
      description:
        "L’assistent del tauler lateral respon i actua en nom teu. Envia la petició i els resultats que et retornen les eines de l’espai de treball.",
      off: "L’organització no ha activat Copilot. Un administrador el pot activar a Consola d’administració › Aplicacions › IA i coneixement › Models i polítiques d’IA › Funcions.",
      noModel:
        "L’organització no ha triat cap model per a Copilot. Un administrador en pot triar un a Models i polítiques d’IA › Funcions.",
    },
    "copilot.callHosting": {
      name: "Reunions dirigides per un agent",
      description:
        "L’agent de l’espai de treball designat intervé per torns a la trucada i respon en veu alta les preguntes a partir de materials accessibles per a tots els participants.",
    },
    "copilot.dictation": {
      name: "Entrada de veu a Copilot",
      description: "Envia l’àudio al model de veu mentre parles per convertir-lo en una instrucció per a Copilot.",
    },
    "copilot.images": {
      name: "Generació d’imatges a Copilot",
      description:
        "Genera i edita imatges a Copilot amb el model d’imatge estàndard de l’organització. Envia la descripció i les indicacions d’estil. En editar, també envia la imatge original proporcionada.",
    },
  },
  "it-IT": {
    "copilot.agentWork": {
      name: "Esecuzione autonoma dell’agente dello spazio di lavoro",
      description:
        "L’agente esegue attività in autonomia secondo una pianificazione durante l’orario di lavoro e quando si verificano eventi che ti riguardano. Invia le modifiche e i risultati degli strumenti dello spazio di lavoro per tuo conto.",
      off: "Le attività autonome sono disattivate nella tua organizzazione. Un amministratore può attivarle in Modelli e criteri IA › Funzionalità.",
      noModel:
        "La tua organizzazione non ha scelto un modello per le attività autonome. Un amministratore può sceglierne uno in Modelli e criteri IA › Funzionalità.",
    },
    "copilot.answersAloud": {
      name: "Lettura delle risposte di Copilot",
      description:
        "Su richiesta invia il testo della risposta di Copilot a un modello vocale per leggerlo ad alta voce.",
    },
    "copilot.assistant": {
      name: "Copilot",
      description:
        "L’assistente nel pannello laterale risponde e agisce per tuo conto. Invia la richiesta e i risultati restituiti per te dagli strumenti dello spazio di lavoro.",
      off: "Copilot è disattivato nella tua organizzazione. Un amministratore può attivarlo in Console di amministrazione › App › IA e Conoscenze › Modelli e criteri IA › Funzionalità.",
      noModel:
        "La tua organizzazione non ha scelto un modello per Copilot. Un amministratore può sceglierne uno in Modelli e criteri IA › Funzionalità.",
    },
    "copilot.callHosting": {
      name: "Riunioni moderate da un agente",
      description:
        "L’agente dello spazio di lavoro incaricato interviene a turno nella chiamata e risponde a voce alle domande in base alle fonti condivise.",
    },
    "copilot.dictation": {
      name: "Digitazione vocale in Copilot",
      description: "Invia l’audio al modello vocale mentre parli per trasformarlo in una richiesta per Copilot.",
    },
    "copilot.images": {
      name: "Generazione di immagini in Copilot",
      description:
        "Genera e modifica immagini in Copilot con il modello standard dell’organizzazione. Invia la descrizione e le indicazioni di stile. Per le modifiche invia anche l’immagine originale fornita.",
    },
  },
  "pt-BR": {
    "copilot.agentWork": {
      name: "Execução autônoma do agente do espaço de trabalho",
      description:
        "Seu agente atua de forma autônoma conforme uma agenda no horário de trabalho e quando algo diz respeito a você. Envia as alterações e os resultados retornados pelas ferramentas do espaço de trabalho.",
      off: "As tarefas autônomas estão desativadas na sua organização. Um administrador pode ativá-las em Modelos e políticas de IA › Recursos.",
      noModel:
        "Sua organização não escolheu um modelo para tarefas autônomas. Um administrador pode escolher um em Modelos e políticas de IA › Recursos.",
    },
    "copilot.answersAloud": {
      name: "Leitura das respostas do Copilot",
      description: "Quando solicitado, envia a resposta do Copilot a um modelo de voz para leitura em voz alta.",
    },
    "copilot.assistant": {
      name: "Copilot",
      description:
        "O assistente no painel lateral responde e age em seu nome. Envia sua solicitação e os resultados retornados pelas ferramentas do espaço de trabalho.",
      off: "O Copilot está desativado na sua organização. Um administrador pode ativá-lo em Administração › Apps › IA e conhecimento › Modelos e políticas de IA › Recursos.",
      noModel:
        "Sua organização não escolheu um modelo para o Copilot. Um administrador pode escolher um em Modelos e políticas de IA › Recursos.",
    },
    "copilot.callHosting": {
      name: "Reuniões conduzidas por um agente",
      description:
        "O agente designado do espaço de trabalho participa da chamada ao vivo por turnos e responde por voz às perguntas com base nas fontes compartilhadas.",
    },
    "copilot.dictation": {
      name: "Digitação por voz no Copilot",
      description: "Envia o áudio ao modelo de voz enquanto você fala para criar um comando para o Copilot.",
    },
    "copilot.images": {
      name: "Geração de imagens no Copilot",
      description:
        "Gera e edita imagens no Copilot com o modelo de imagem padrão da organização. Envia o comando e as orientações de estilo. Ao editar, também envia a imagem original fornecida.",
    },
  },
  "ru-RU": {
    "copilot.agentWork": {
      name: "Автономная работа агента рабочего пространства",
      description:
        "Личный агент работает самостоятельно по расписанию в рабочее время и при событиях, касающихся пользователя. Отправляет изменения и результаты, полученные для пользователя от инструментов рабочего пространства.",
      off: "В организации отключены автономные задачи. Администратор может включить их в разделе «Модели и политики ИИ › Функции».",
      noModel:
        "В организации не выбрана модель для автономных задач. Администратор может выбрать её в разделе «Модели и политики ИИ › Функции».",
    },
    "copilot.answersAloud": {
      name: "Озвучивание ответов Copilot",
      description: "По запросу отправляет текст ответа Copilot речевой модели для чтения вслух.",
    },
    "copilot.assistant": {
      name: "Copilot",
      description:
        "Ассистент на боковой панели отвечает и действует от вашего имени. Отправляет запрос и результаты, которые инструменты рабочего пространства вернули для вас.",
      off: "В организации отключён Copilot. Администратор может включить его в разделе «Консоль администратора › Приложения › ИИ и знания › Модели и политики ИИ › Функции».",
      noModel:
        "В организации не выбрана модель для Copilot. Администратор может выбрать её в разделе «Модели и политики ИИ › Функции».",
    },
    "copilot.callHosting": {
      name: "Ведение встреч агентом",
      description:
        "Назначенный агент рабочего пространства по очереди с другими участниками выступает на звонке и вслух отвечает на вопросы по общим материалам.",
    },
    "copilot.dictation": {
      name: "Голосовой ввод в Copilot",
      description: "Во время диктовки отправляет звук речевой модели для создания запроса к Copilot.",
    },
    "copilot.images": {
      name: "Генерация изображений в Copilot",
      description:
        "Создаёт и редактирует изображения в Copilot стандартной моделью организации. Отправляет описание изображения и указания по стилю. При редактировании также отправляет предоставленное исходное изображение.",
    },
  },
  "pl-PL": {
    "copilot.agentWork": {
      name: "Samodzielne działanie agenta obszaru roboczego",
      description:
        "Osobisty agent działa samodzielnie według harmonogramu w godzinach pracy oraz w sprawach dotyczących użytkownika. Wysyła zmiany i wyniki zwracane dla użytkownika przez narzędzia obszaru roboczego.",
      off: "Zadania autonomiczne są wyłączone w organizacji. Administrator może je włączyć w sekcji Modele i zasady AI › Funkcje.",
      noModel:
        "Organizacja nie wybrała modelu do zadań autonomicznych. Administrator może go wybrać w sekcji Modele i zasady AI › Funkcje.",
    },
    "copilot.answersAloud": {
      name: "Odczytywanie odpowiedzi Copilot",
      description: "Na żądanie wysyła tekst odpowiedzi Copilot do modelu mowy, aby go odczytać na głos.",
    },
    "copilot.assistant": {
      name: "Copilot",
      description:
        "Asystent w panelu bocznym odpowiada i działa w Twoim imieniu. Wysyła Twoje polecenie oraz wyniki zwracane przez narzędzia obszaru roboczego.",
      off: "Copilot jest wyłączony w organizacji. Administrator może go włączyć w sekcji Administracja › Aplikacje › AI i wiedza › Modele i zasady AI › Funkcje.",
      noModel:
        "Organizacja nie wybrała modelu dla Copilot. Administrator może go wybrać w sekcji Modele i zasady AI › Funkcje.",
    },
    "copilot.callHosting": {
      name: "Prowadzenie spotkań przez agenta",
      description:
        "Wyznaczony agent obszaru roboczego zabiera głos w rozmowie na żywo i odpowiada ustnie na pytania na podstawie wspólnych źródeł.",
    },
    "copilot.dictation": {
      name: "Wprowadzanie głosowe w Copilot",
      description: "Podczas dyktowania wysyła dźwięk do modelu mowy, który tworzy polecenie dla Copilot.",
    },
    "copilot.images": {
      name: "Generowanie obrazów w Copilot",
      description:
        "Tworzy i edytuje obrazy w Copilot za pomocą standardowego modelu obrazów organizacji. Wysyła opis i wytyczne dotyczące stylu. Podczas edycji wysyła również udostępniony obraz źródłowy.",
    },
  },
  "sk-SK": {
    "copilot.agentWork": {
      name: "Samostatná práca agenta pracovného priestoru",
      description:
        "Osobný agent pracuje samostatne podľa plánu počas pracovného času aj pri udalostiach týkajúcich sa používateľa. Odosiela zmeny a výsledky nástrojov pracovného priestoru určené používateľovi.",
      off: "Samostatné úlohy sú v organizácii vypnuté. Správca ich môže zapnúť v časti Modely a pravidlá AI › Funkcie.",
      noModel:
        "Organizácia nevybrala model pre samostatné úlohy. Správca ho môže vybrať v časti Modely a pravidlá AI › Funkcie.",
    },
    "copilot.answersAloud": {
      name: "Čítanie odpovedí Copilot nahlas",
      description: "Na požiadanie odošle text odpovede Copilot rečovému modelu na prečítanie nahlas.",
    },
    "copilot.assistant": {
      name: "Copilot",
      description:
        "Asistent na bočnom paneli odpovedá a koná vo vašom mene. Odosiela vašu požiadavku a výsledky, ktoré vám vrátili nástroje pracovného priestoru.",
      off: "Copilot je v organizácii vypnutý. Správca ho môže zapnúť v časti Správa › Aplikácie › AI a znalosti › Modely a pravidlá AI › Funkcie.",
      noModel:
        "Organizácia nevybrala model pre Copilot. Správca ho môže vybrať v časti Modely a pravidlá AI › Funkcie.",
    },
    "copilot.callHosting": {
      name: "Vedenie stretnutí agentom",
      description:
        "Poverený agent pracovného priestoru sa strieda v živom hovore s účastníkmi a nahlas odpovedá na otázky podľa zdieľaných zdrojov.",
    },
    "copilot.dictation": {
      name: "Hlasové zadávanie v Copilot",
      description: "Počas diktovania odošle zvuk rečovému modelu, ktorý vytvorí pokyn pre Copilot.",
    },
    "copilot.images": {
      name: "Tvorba obrázkov v Copilot",
      description:
        "Vytvára a upravuje obrázky v Copilot štandardným obrazovým modelom organizácie. Odosiela opis obrázka a pokyny k štýlu. Pri úpravách odosiela aj poskytnutý pôvodný obrázok.",
    },
  },
  "id-ID": {
    "copilot.agentWork": {
      name: "Agen ruang kerja mandiri",
      description:
        "Agen ruang kerja bekerja mandiri sesuai jadwal pada jam kerja dan saat ada hal yang menyangkut pengguna. Agen mengirim perubahan dan hasil alat ruang kerja untuk pengguna tersebut.",
      off: "Organisasi Anda belum mengaktifkan tugas mandiri. Administrator dapat mengaktifkannya di Model dan kebijakan AI › Fitur.",
      noModel:
        "Organisasi Anda belum memilih model untuk tugas mandiri. Administrator dapat memilihnya di Model dan kebijakan AI › Fitur.",
    },
    "copilot.answersAloud": {
      name: "Pembacaan jawaban Copilot",
      description: "Saat diminta, teks jawaban Copilot dikirim ke model suara untuk dibacakan.",
    },
    "copilot.assistant": {
      name: "Copilot",
      description:
        "Asisten di panel samping menjawab dan bertindak atas nama Anda. Permintaan Anda serta hasil dari alat ruang kerja akan dikirim.",
      off: "Organisasi Anda belum mengaktifkan Copilot. Administrator dapat mengaktifkannya di Konsol admin › Aplikasi › AI dan pengetahuan › Model dan kebijakan AI › Fitur.",
      noModel:
        "Organisasi Anda belum memilih model untuk Copilot. Administrator dapat memilihnya di Model dan kebijakan AI › Fitur.",
    },
    "copilot.callHosting": {
      name: "Rapat dipandu agen",
      description:
        "Agen ruang kerja yang ditunjuk berbicara bergiliran dalam panggilan langsung dan menjawab dengan suara berdasarkan sumber bersama.",
    },
    "copilot.dictation": {
      name: "Input suara di Copilot",
      description: "Saat Anda berbicara, audio dikirim ke model ucapan untuk diubah menjadi perintah Copilot.",
    },
    "copilot.images": {
      name: "Pembuatan gambar di Copilot",
      description:
        "Membuat dan mengedit gambar di Copilot menggunakan model gambar standar organisasi. Deskripsi gambar, petunjuk gaya, serta gambar asli (saat mengedit) akan dikirim.",
    },
  },
  "vi-VN": {
    "copilot.agentWork": {
      name: "Tác nhân không gian làm việc tự hoạt động",
      description:
        "Tác nhân tự thực hiện nhiệm vụ theo lịch trong giờ làm việc và khi có việc liên quan đến bạn, đồng thời gửi các thay đổi cùng kết quả công cụ trong không gian làm việc trả về.",
      off: "Tổ chức chưa bật tác vụ tự chủ. Quản trị viên có thể bật trong Mô hình và chính sách AI › Tính năng.",
      noModel:
        "Tổ chức chưa chọn mô hình cho tác vụ tự chủ. Quản trị viên có thể chọn trong Mô hình và chính sách AI › Tính năng.",
    },
    "copilot.answersAloud": {
      name: "Đọc to câu trả lời của Copilot",
      description: "Theo yêu cầu, gửi nội dung câu trả lời của Copilot đến mô hình giọng nói để đọc to.",
    },
    "copilot.assistant": {
      name: "Copilot",
      description:
        "Trợ lý ở thanh bên trả lời và thao tác thay bạn. Trợ lý gửi yêu cầu của bạn cùng kết quả mà các công cụ trong không gian làm việc trả về.",
      off: "Tổ chức chưa bật Copilot. Quản trị viên có thể bật ở Quản trị › Ứng dụng › AI và kiến thức › Mô hình và chính sách AI › Tính năng.",
      noModel:
        "Tổ chức chưa chọn mô hình cho Copilot. Quản trị viên có thể chọn trong Mô hình và chính sách AI › Tính năng.",
    },
    "copilot.callHosting": {
      name: "Tác nhân chủ trì cuộc họp",
      description:
        "Tác nhân được chỉ định của không gian làm việc lần lượt phát biểu trong cuộc gọi trực tiếp và trả lời bằng giọng nói dựa trên nguồn dùng chung.",
    },
    "copilot.dictation": {
      name: "Nhập bằng giọng nói trong Copilot",
      description: "Gửi âm thanh đến mô hình giọng nói trong khi bạn nói để tạo câu lệnh cho Copilot.",
    },
    "copilot.images": {
      name: "Tạo hình ảnh trong Copilot",
      description:
        "Tạo và chỉnh sửa ảnh trong Copilot bằng mô hình hình ảnh tiêu chuẩn của tổ chức, gửi kèm mô tả hình ảnh, yêu cầu phong cách và ảnh gốc (khi chỉnh sửa).",
    },
  },
  "ar-SA": {
    "copilot.agentWork": {
      name: "عمل وكيل مساحة العمل بشكل مستقل",
      description:
        "يعمل وكيل مساحة العمل تلقائيًا وفق جدول ضمن ساعات العمل، ويعالج التغييرات وما تعيده أدوات مساحة العمل عند وقوع أمر يخص المستخدم.",
      off: "لم تفعّل مؤسستك المهام المستقلة. يمكن للمشرف تفعيلها ضمن نماذج الذكاء الاصطناعي وسياساته › الميزات.",
      noModel:
        "لم تختر مؤسستك نموذجًا للمهام المستقلة. يمكن للمشرف اختيار نموذج ضمن نماذج الذكاء الاصطناعي وسياساته › الميزات.",
    },
    "copilot.answersAloud": {
      name: "قراءة ردود Copilot بصوت عالٍ",
      description: "يرسل نص رد Copilot إلى نموذج صوتي لقراءته بصوت عالٍ عند الطلب.",
    },
    "copilot.assistant": {
      name: "Copilot",
      description:
        "المساعد في الشريط الجانبي: يجيبك ويتصرّف نيابةً عنك، ويرسل طلبك والنتائج التي تعيدها أدوات مساحة العمل.",
      off: "لم تفعّل مؤسستك Copilot. يمكن للمشرف تفعيله ضمن وحدة تحكم المشرف › التطبيقات › الذكاء الاصطناعي والمعرفة › نماذج الذكاء الاصطناعي وسياساته › الميزات.",
      noModel:
        "لم تختر مؤسستك نموذجًا لـ Copilot. يمكن للمشرف اختيار نموذج ضمن نماذج الذكاء الاصطناعي وسياساته › الميزات.",
    },
    "copilot.callHosting": {
      name: "استضافة الاجتماعات بواسطة وكيل",
      description:
        "يشغّل وكيل مساحة العمل المكلّف في المكالمة المباشرة، حيث يأخذ دوره في الحديث ويجيب صوتيًا عن الأسئلة استنادًا إلى المواد التي يمكن لجميع المشاركين قراءتها.",
    },
    "copilot.dictation": {
      name: "الإدخال الصوتي في Copilot",
      description: "يرسل الصوت إلى النموذج الصوتي أثناء التحدث لتحويله إلى طلب إلى Copilot.",
    },
    "copilot.images": {
      name: "إنشاء الصور في Copilot",
      description:
        "ينشئ الصور ويعدّلها في Copilot باستخدام نموذج الصور القياسي للمؤسسة. يرسل وصف الصورة وإرشادات النمط. عند التعديل، يرسل أيضًا الصورة الأصلية المقدَّمة.",
    },
  },
  "fa-IR": {
    "copilot.agentWork": {
      name: "اجرای مستقل عامل فضای کاری",
      description:
        "عامل به‌طور مستقل و طبق برنامه در ساعات کاری و هنگام رویدادهای مرتبط با کاربر کار می‌کند. تغییرات و نتایج ابزارهای فضای کاری مربوط به آن کاربر را ارسال می‌کند.",
      off: "سازمان شما کارهای مستقل را فعال نکرده است. مدیر می‌تواند در «مدل‌ها و سیاست‌های هوش مصنوعی › قابلیت‌ها» آن‌ها را فعال کند.",
      noModel:
        "سازمان شما برای کارهای مستقل مدل انتخاب نکرده است. مدیر می‌تواند در «مدل‌ها و سیاست‌های هوش مصنوعی › قابلیت‌ها» مدل انتخاب کند.",
    },
    "copilot.answersAloud": {
      name: "خواندن پاسخ‌های Copilot با صدای بلند",
      description: "به درخواست کاربر، متن پاسخ Copilot را برای خواندن با صدای بلند به مدل گفتار می‌فرستد.",
    },
    "copilot.assistant": {
      name: "Copilot",
      description:
        "دستیار پنل کناری: پاسخ می‌دهد و از طرف شما اقدام می‌کند. درخواست شما و نتایجی را که ابزارهای فضای کاری برایتان برمی‌گردانند ارسال می‌کند.",
      off: "سازمان شما Copilot را فعال نکرده است. مدیر می‌تواند آن را در «مدیریت › برنامه‌ها › هوش مصنوعی و دانش › مدل‌ها و سیاست‌های هوش مصنوعی › قابلیت‌ها» فعال کند.",
      noModel:
        "سازمان شما مدلی برای Copilot انتخاب نکرده است. مدیر می‌تواند در «مدل‌ها و سیاست‌های هوش مصنوعی › قابلیت‌ها» مدل انتخاب کند.",
    },
    "copilot.callHosting": {
      name: "میزبانی جلسه توسط عامل",
      description:
        "عامل تعیین‌شدهٔ فضای کاری در تماس زنده به‌نوبت صحبت می‌کند و بر اساس منابعی که برای همهٔ شرکت‌کنندگان قابل‌خواندن است به پرسش‌ها پاسخ صوتی می‌دهد.",
    },
    "copilot.dictation": {
      name: "ورودی صوتی در Copilot",
      description: "هنگام صحبت، صدا را به مدل گفتار می‌فرستد تا آن را به درخواست Copilot تبدیل کند.",
    },
    "copilot.images": {
      name: "تولید تصویر در Copilot",
      description:
        "با مدل تصویری استاندارد سازمان در Copilot تصویر ایجاد و ویرایش می‌کند. شرح تصویر و راهنمای سبک را می‌فرستد. هنگام ویرایش، تصویر اصلی ارائه‌شده را نیز می‌فرستد.",
    },
  },
} satisfies Record<string, typeof zhCN>;
