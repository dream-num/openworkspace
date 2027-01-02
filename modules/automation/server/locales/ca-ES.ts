export default {
  "automation.breaker.openedBody":
    "S’ha activat la protecció de {connection} després de {failures, number} errors consecutius. Les execucions afectades queden en espera fins que es restableixi la connexió. Contacte extern (només manual): {contact}.",
  "automation.breaker.openedNoContact":
    "S’ha activat la protecció de {connection} després de {failures, number} errors consecutius. Les execucions afectades queden en espera fins que es restableixi la connexió.",
  "automation.breaker.openedTitle": "S’ha activat l’interruptor de protecció de la connexió externa ({connection})",
  "automation.connector.poisoningAcknowledged": "Eina MCP marcada i aprovada després d’acceptar el risc ({connector})",
  "automation.connector.poisoningAcknowledgedBody":
    "Un administrador ha reconegut els indicis d’injecció d’instruccions ({rules}) i ha permès l’ús de {tools} a {connector}.",
  "automation.connector.poisoningDetected": "Eina MCP marcada per risc d’injecció d’instruccions ({connector})",
  "automation.connector.poisoningDetectedBody":
    "S’han detectat patrons d’injecció d’instruccions ({rules}). S’ha suspès l’ús de {tools} a {connector} fins que es revisin.",
  "automation.datasync.schemadrift": "Flux en pausa per un canvi d’esquema",
  "automation.datasync.schemadriftBody":
    "S’ha posat en pausa «{flow}» perquè ha canviat l’esquema d’origen. Revisa i confirma l’esquema nou abans de reprendre’l.",
  "automation.notify.announcement": "Hi ha un anunci de la teva organització pendent de revisió",
  "automation.notify.answerKept": "{app} t’ha respost en privat",
  "automation.notify.answerKeptBody":
    "Pot ser que algú de la conversa no pugui veure aquesta resposta. Per això s’ha desat a la pàgina de la tasca.",
  "automation.notify.review": "El teu flux personal està pendent de revisió",
  "automation.review.announcement":
    "Vols publicar com a {service} a {space} ({id}) per a {count, plural, one {# membre actual} other {# membres actuals}}?",
  "flows.missingEvent": "L’esdeveniment {event} no es publica aquí.",
  "flows.missingStep": "{step} no està instal·lat o no està disponible per als fluxos aquí.",
  "flows.restart": "La sessió ha caducat o no es pot llegir. Torna a iniciar-la a Configuració › Connexions.",
  "flows.timeout": "S’ha esgotat el temps d’espera. Torna a iniciar la sessió.",
  "flows.untitled": "Flux sense títol",
  "automation.refusal.privateOnly":
    "La teva organització només permet que els fluxos i els agents facin servir serveis de les seves màquines, i {name} no n’és un.",
  "automation.refusal.region": "No s’ha enviat res a {name}. {reason}",
  "automation.refusal.ownServers": "La teva organització no permet afegir ni canviar servidors MCP propis.",
  "automation.refusal.webhooksDepartment": "Els webhooks entrants estan desactivats per a aquest departament.",
  "automation.refusal.webhooksOrganization": "Els webhooks entrants estan desactivats per a la teva organització.",
  "automation.refusal.webhooksFix":
    "Demana a un administrador que activi els webhooks entrants per a la teva organització o departament.",
  "automation.refusal.privateData":
    "No s’ha enviat res a {name}. La teva organització conserva aquestes dades als seus servidors: {kinds}.",
  "automation.data.kind":
    "{kind, select, messages {missatges} documents {documents} recordings {enregistraments} typed {textos escrits a un assistent} files {fitxers} other {{kind}}}",
  "automation.refusal.personalWriteForbidden":
    "La teva organització no permet que les connexions personals escriguin fora de l’espai de treball. No s’ha enviat res mitjançant «{name}».",
  "automation.refusal.personalWriteApproval":
    "Per enviar dades fora de l’espai de treball mitjançant «{name}» cal la teva aprovació cada vegada.",
  "automation.refusal.personalWriteEnded":
    "No s’ha enviat res mitjançant «{name}». La sol·licitud d’aprovació s’ha rebutjat o ja no està oberta.",
  "automation.request.personalWrite.title": "Vols enviar dades mitjançant «{name}»?",
  "automation.request.personalWrite.message":
    "La teva connexió personal «{name}» enviaria dades fora de l’espai de treball, a {address}.",
};
