export default {
  "mail.ability.unsupported": "Questo servizio di posta non supporta questa funzione.",
  "mail.ability.offline": "Il server di posta dell’organizzazione non è configurato o non risponde.",
  "mail.ability.noHosting": "Questa installazione non consente di ospitare un server di posta proprio.",
  "mail.ability.retained": "Questa casella conservata è in sola lettura.",
  "mail.access.blocked": "L’amministratore dell’organizzazione ha disattivato l’accesso esterno tramite {protocol}.",
  "mail.access.guidance":
    "Usa {protocol} con TLS (porta {port}), il tuo indirizzo email completo e una password per l’app.",
  "mail.ai.enableAssistant": "Installa i modelli di IA e attiva l’assistente IA di Posta.",
  "mail.ai.enableWriting": "Installa i modelli di IA e attiva l’assistenza alla scrittura in Posta.",
  "mail.gmail.sendAs": "Configura altri indirizzi mittente in Gmail.",
  "mail.gmail.push":
    "Quando Posta è aperta, controlla periodicamente i nuovi messaggi di Gmail senza usare Cloud Pub/Sub.",
  "mail.gmail.manageAccounts": "Gestisci gli account Gmail su Google.",
  "mail.gmail.body":
    "Gmail non consente di cercare solo nel corpo del messaggio. Usa «Contiene le parole» per cercare in tutto il messaggio.",
  "mail.imap.sharedMailboxes": "Lo spazio di lavoro non può rilevare le caselle condivise tramite IMAP.",
  "mail.imap.sendAs": "Il server SMTP stabilisce quali indirizzi mittente puoi usare.",
  "mail.imap.threadHistory":
    "IMAP legge i messaggi singolarmente e non può verificare se la conversazione ha già ricevuto una risposta.",
  "mail.imap.push":
    "Questo server non supporta IMAP IDLE. La presenza di nuovi messaggi viene verificata periodicamente.",
  "mail.imap.manageAccounts": "Questi account sono gestiti dall’amministratore del server.",
  "mail.imap.drafts": "Il server IMAP non ha una cartella Bozze.",
  "mail.imap.labels": "IMAP organizza i messaggi in cartelle e non supporta le etichette.",
  "mail.imap.archive": "Per archiviare servono IMAP MOVE e una cartella Archivio.",
  "mail.imap.trash": "Per eliminare servono IMAP MOVE e una cartella Cestino.",
  "mail.imap.hasAttachment": "IMAP non consente di filtrare i messaggi in base alla presenza di allegati.",
  "mail.imap.reconnect":
    "Seleziona «Aggiungi un’altra casella» e poi «Altra posta (IMAP)» per riconnetterti e verificare le funzioni del server.",
  "mail.microsoft.push":
    "Quando Posta è aperta, controlla periodicamente i nuovi messaggi senza usare le notifiche di Microsoft Graph.",
  "mail.microsoft.manageAccounts": "Gestisci le caselle e la loro condivisione in Microsoft 365.",
  "mail.microsoft.labels":
    "Microsoft 365 usa cartelle e categorie. Qui le categorie non possono essere usate come etichette.",
  "mail.accounts.application":
    "L’organizzazione non ha configurato l’applicazione presso {provider}. Un amministratore può farlo in Amministrazione › App › Posta.",
  "mail.accounts.disabled": "L’amministratore dell’organizzazione ha disattivato gli account di posta esterni.",
  "mail.accounts.imap":
    "L’organizzazione non consente ancora server IMAP. Un amministratore può indicarli in Amministrazione › App › Posta.",
  "mail.accounts.providerDisabled": "L’organizzazione non consente di connettere caselle di posta qui.",
  "mail.accounts.secrets": "Questo server non conserva segreti cifrati.",
  "mail.delivery.gmail": "Gmail non indica cosa accade a un messaggio dopo averlo accettato.",
  "mail.delivery.imap":
    "SMTP conferma solo che il server ha accettato il messaggio, senza indicare cosa è avvenuto dopo.",
  "mail.delivery.microsoft": "Microsoft Graph non indica cosa accade a un messaggio dopo averlo accettato.",
  "mail.delivery.missingRecord":
    "Lo spazio di lavoro non ha registri di recapito per questo messaggio: non è stato inviato tramite lo spazio di lavoro oppure supera il periodo di conservazione dei registri dell’organizzazione.",
  "mail.gateway.connected": "Connessione a {host}:{port} ({security}) riuscita.",
  "mail.gateway.disabled": "Il gateway di posta in uscita è disattivato.",
  "mail.gateway.failed": "Impossibile stabilire una connessione SMTP al gateway configurato.",
  "mail.gateway.host": "Imposta il nome host del gateway di posta in uscita.",
  "mail.gateway.hostedOnly": "Scegli un dominio ospitato sul server di posta di questa organizzazione.",
  "mail.gateway.loopback":
    "Il protocollo SMTP non crittografato è consentito solo per gli indirizzi di loopback in modalità di prova.",
  "mail.gateway.refused": "Il gateway ha rifiutato le credenziali SMTP configurate.",
  "mail.gateway.signedIn": "Connessione e accesso a {host}:{port} ({security}) riusciti.",
  "mail.import.disabled": "L’amministratore dell’organizzazione ha disattivato l’importazione della posta personale.",
  "mail.import.notify.ended": "{actor} ha terminato la migrazione della tua casella di posta.",
  "mail.import.notify.started": "{actor} ha iniziato a copiare la tua casella di posta.",
  "mail.outbound.problem.credentials": "L’indirizzo del server di posta nativo non può contenere credenziali.",
  "mail.outbound.problem.empty": "L’indirizzo del server di posta nativo non può essere vuoto.",
  "mail.outbound.problem.local":
    "Il test locale ascolta solo su questo computer. Usa 127.0.0.1, localhost o un socket unix://.",
  "mail.outbound.problem.noAnswer": "Il server di posta nativo dell’organizzazione non risponde: {detail}",
  "mail.outbound.problem.noServer":
    "L’organizzazione non ha un server di posta. Un amministratore può configurare il servizio nativo in Amministrazione › App › Posta.",
  "mail.outbound.problem.notReady": "Il server di posta nativo segnala di non essere pronto.",
  "mail.outbound.problem.protocol": "Il server di posta nativo supporta unix://, HTTP o HTTPS.",
  "mail.outbound.problem.remote": "Per un’istanza su un’altra macchina usa HTTPS o un socket unix://.",
  "mail.outbound.problem.socket":
    "L’indirizzo unix:// deve indicare un percorso assoluto del socket come unix:///var/run/open-workspace-mail.sock.",
  "mail.outbound.problem.space": "L’indirizzo del server di posta nativo non può contenere spazi.",
  "mail.outbound.problem.syntax": "L’indirizzo del server di posta nativo non è valido.",
  "mail.outbound.problem.unset":
    "Indirizzo del server di posta non impostato. Un amministratore può impostarlo in Amministrazione › App › Posta.",
  "mail.sync.arrival": "Hai ricevuto nuova posta.",
  "mail.welcome.guide": "Leggi la guida introduttiva",
  "mail.welcome.hello": "Sono il tuo Agente dello spazio di lavoro.",
  "mail.welcome.invite": "Invita un collega",
  "mail.welcome.people": "Trova i colleghi",
  "mail.welcome.phone": "Apri lo spazio di lavoro sul telefono",
  "mail.welcome.subject": "Ti diamo il benvenuto in Open Workspace",
  "mail.welcome.work":
    "Quando l’amministratore avrà connesso un modello, apri Agente per leggere un file caricato, organizzare la settimana o preparare un invito per il team.",
  "mail.refusal.notConnected": "Non hai connesso la casella {address}.",
  "mail.refusal.gmailShared": "Gmail non elenca le caselle condivise con te. Inserisci l’indirizzo della casella.",
  "mail.refusal.mailbox": "Non hai accesso alla casella {address}.",
  "mail.refusal.draft": "Questo messaggio non è una bozza.",
  "mail.refusal.shared": "Non esiste nessuna casella condivisa {address}.",
  "mail.refusal.noMailbox":
    "Questa persona non ha ancora una casella sul server di posta dell’organizzazione. Assegnagliene prima una.",
};
