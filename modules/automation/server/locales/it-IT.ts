export default {
  "automation.breaker.openedBody":
    "Dopo {failures, number} errori consecutivi è scattata la protezione di {connection}. Le esecuzioni interessate restano sospese fino al ripristino della connessione. Contatto esterno (solo manuale): {contact}.",
  "automation.breaker.openedNoContact":
    "Dopo {failures, number} errori consecutivi è scattata la protezione di {connection}. Le esecuzioni interessate restano sospese fino al ripristino della connessione.",
  "automation.breaker.openedTitle": "È scattato l’interruttore di protezione della connessione esterna ({connection})",
  "automation.connector.poisoningAcknowledged":
    "Strumento MCP segnalato approvato dopo la presa d’atto del rischio ({connector})",
  "automation.connector.poisoningAcknowledgedBody":
    "Un amministratore ha preso atto dei rilevamenti di prompt injection ({rules}) e ha consentito l’uso di {tools} su {connector}.",
  "automation.connector.poisoningDetected": "Strumento MCP segnalato per rischio di prompt injection ({connector})",
  "automation.connector.poisoningDetectedBody":
    "Sono stati rilevati schemi di prompt injection ({rules}). L’uso di {tools} su {connector} è sospeso in attesa di verifica.",
  "automation.datasync.schemadrift": "Flusso sospeso per modifica dello schema",
  "automation.datasync.schemadriftBody":
    "«{flow}» è stato sospeso perché lo schema di origine è cambiato. Controlla e conferma il nuovo schema prima di riprendere.",
  "automation.notify.announcement": "Un annuncio della tua organizzazione attende la tua revisione",
  "automation.notify.answerKept": "{app} ti ha risposto in privato",
  "automation.notify.answerKeptBody":
    "Alcuni partecipanti alla conversazione potrebbero non poter vedere la risposta. Per questo è stata salvata nella pagina dell’attività.",
  "automation.notify.review": "Il tuo flusso personale attende la tua revisione",
  "automation.review.announcement":
    "Pubblicare come {service} in {space} ({id}) per {count, plural, one {# membro attuale} other {# membri attuali}}?",
  "flows.missingEvent": "L’evento {event} non viene pubblicato qui.",
  "flows.missingStep": "{step} non è installato o non è disponibile per i flussi qui.",
  "flows.restart": "L’accesso è scaduto o i dati sono illeggibili. Riprova in Impostazioni › Connessioni.",
  "flows.timeout": "Il tempo per l’accesso è scaduto. Accedi di nuovo.",
  "flows.untitled": "Flusso senza titolo",
  "automation.refusal.privateOnly":
    "La tua organizzazione consente a flussi e agenti di usare solo servizi sulle proprie macchine, e {name} non è tra questi.",
  "automation.refusal.region": "Non è stato inviato nulla a {name}. {reason}",
  "automation.refusal.ownServers":
    "La tua organizzazione non consente di aggiungere o modificare server MCP personali.",
  "automation.refusal.webhooksDepartment": "I webhook in ingresso sono disattivati per questo reparto.",
  "automation.refusal.webhooksOrganization": "I webhook in ingresso sono disattivati per la tua organizzazione.",
  "automation.refusal.webhooksFix":
    "Chiedi a un amministratore di attivare i webhook in ingresso per la tua organizzazione o il tuo reparto.",
  "automation.refusal.privateData":
    "Non è stato inviato nulla a {name}. La tua organizzazione conserva questi dati sui propri server: {kinds}.",
  "automation.data.kind":
    "{kind, select, messages {messaggi} documents {documenti} recordings {registrazioni} typed {testi scritti a un assistente} files {file} other {{kind}}}",
  "automation.refusal.personalWriteForbidden":
    "La tua organizzazione non consente alle connessioni personali di scrivere al di fuori dello spazio di lavoro. Non è stato inviato nulla tramite «{name}».",
  "automation.refusal.personalWriteApproval":
    "L’invio di dati fuori dallo spazio di lavoro tramite «{name}» richiede ogni volta la tua approvazione.",
  "automation.refusal.personalWriteEnded":
    "Non è stato inviato nulla tramite «{name}». La richiesta di approvazione è stata rifiutata o non è più aperta.",
  "automation.request.personalWrite.title": "Inviare dati tramite «{name}»?",
  "automation.request.personalWrite.message":
    "La tua connessione personale «{name}» invierebbe dati fuori dallo spazio di lavoro, a {address}.",
};
