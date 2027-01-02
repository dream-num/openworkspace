export default {
  "automation.breaker.openedBody":
    "Aktivovala sa ochrana pripojenia {connection}. Počet zlyhaní za sebou: {failures, number}. Dotknuté spustenia sú pozastavené do obnovenia pripojenia. Externý kontakt (len manuálne): {contact}.",
  "automation.breaker.openedNoContact":
    "Aktivovala sa ochrana pripojenia {connection}. Počet zlyhaní za sebou: {failures, number}. Dotknuté spustenia sú pozastavené do obnovenia pripojenia.",
  "automation.breaker.openedTitle": "Aktivovala sa ochrana externého pripojenia ({connection})",
  "automation.connector.poisoningAcknowledged": "Označený nástroj MCP schválený po potvrdení rizika ({connector})",
  "automation.connector.poisoningAcknowledgedBody":
    "Správca potvrdil zistenia o vkladaní škodlivých pokynov ({rules}) a povolil nástroje {tools} v konektore {connector}.",
  "automation.connector.poisoningDetected": "Nástroj MCP označený pre riziko vloženia škodlivých pokynov ({connector})",
  "automation.connector.poisoningDetectedBody":
    "Zistili sa vzory vkladania škodlivých pokynov ({rules}). Používanie nástrojov {tools} v konektore {connector} je pozastavené do kontroly.",
  "automation.datasync.schemadrift": "Tok bol pozastavený pre zmenu schémy",
  "automation.datasync.schemadriftBody":
    "Tok „{flow}“ bol pozastavený pre zmenu zdrojovej schémy. Pred pokračovaním novú schému skontrolujte a potvrďte.",
  "automation.notify.announcement": "Oznam vašej organizácie čaká na vašu kontrolu",
  "automation.notify.answerKept": "Súkromná odpoveď od {app}",
  "automation.notify.answerKeptBody":
    "Niektorí účastníci konverzácie nemusia mať prístup k odpovedi, preto je uložená na stránke úlohy.",
  "automation.notify.review": "Váš osobný tok čaká na kontrolu",
  "automation.review.announcement":
    "Zverejniť v mene {service} v priestore {space} ({id}) pre {count, plural, one {# aktuálneho člena} few {# aktuálnych členov} many {# aktuálneho člena} other {# aktuálnych členov}}?",
  "flows.missingEvent": "Udalosť {event} sa tu nezverejňuje.",
  "flows.missingStep": "Krok {step} tu nie je nainštalovaný ani dostupný pre toky.",
  "flows.restart":
    "Čas na prihlásenie vypršal alebo sa údaje nedajú prečítať. Skúste to znova v časti Nastavenia › Pripojenia.",
  "flows.timeout": "Čas na prihlásenie vypršal. Prihláste sa znova.",
  "flows.untitled": "Tok bez názvu",
  "automation.refusal.privateOnly":
    "Vaša organizácia povoľuje tokom a agentom používať iba služby na vlastných počítačoch a {name} medzi ne nepatrí.",
  "automation.refusal.region": "Do {name} sa nič neodoslalo. {reason}",
  "automation.refusal.ownServers": "Vaša organizácia nepovoľuje pridávať ani meniť vlastné servery MCP.",
  "automation.refusal.webhooksDepartment": "Prichádzajúce webhooky sú pre toto oddelenie vypnuté.",
  "automation.refusal.webhooksOrganization": "Prichádzajúce webhooky sú pre vašu organizáciu vypnuté.",
  "automation.refusal.webhooksFix":
    "Požiadajte správcu, aby zapol prichádzajúce webhooky pre vašu organizáciu alebo oddelenie.",
  "automation.refusal.privateData":
    "Do {name} sa nič neodoslalo. Vaša organizácia uchováva tieto údaje na vlastných serveroch: {kinds}.",
  "automation.data.kind":
    "{kind, select, messages {správy} documents {dokumenty} recordings {nahrávky} typed {texty napísané asistentovi} files {súbory} other {{kind}}}",
  "automation.refusal.personalWriteForbidden":
    "Vaša organizácia nepovoľuje osobným pripojeniam zápis mimo pracovného priestoru. Cez „{name}“ sa nič neodoslalo.",
  "automation.refusal.personalWriteApproval":
    "Odoslanie údajov mimo pracovného priestoru cez „{name}“ vyžaduje zakaždým vaše schválenie.",
  "automation.refusal.personalWriteEnded":
    "Cez „{name}“ sa nič neodoslalo. Žiadosť o schválenie bola zamietnutá alebo už nie je otvorená.",
  "automation.request.personalWrite.title": "Odoslať údaje cez „{name}“?",
  "automation.request.personalWrite.message":
    "Vaše osobné pripojenie „{name}“ odošle údaje mimo pracovného priestoru na adresu {address}.",
};
