export default {
  "models.learning.proposal.accept": "Accetta",
  "models.learning.proposal.enable": "Accetta e attiva",
  "models.learning.proposal.decline": "Rifiuta",
  "models.learning.proposal.weekly":
    "Ti proponiamo l’esecuzione ogni {weekday} alle 09:00 ({zone}). Prima di attivare il flusso, puoi cambiare l’orario nelle tue proposte di lavoro. «Accetta e attiva» usa l’orario scelto. «Accetta» salva una bozza inattiva da usare in seguito in Flussi di lavoro. «Rifiuta» non crea alcun flusso.",
  "models.learning.proposal.weeklyTime": "Ogni {weekday} alle {time} ({zone}).",
  "models.learning.proposal.saveDraft": "Salva bozza",
  "models.learning.proposal.enableWeekly": "Attiva ogni settimana",
  "models.learning.proposal.varying": "Gli orari variano. Salva una bozza o scegli un orario prima di attivare.",
  "models.learning.proposal.manual":
    "L’anteprima non modifica nulla. Ogni esecuzione manuale può inviare una richiesta e avvisare approvatori e destinatari in copia. Le persone decidono.\n{paths}",
  "models.learning.proposal.preview": "Anteprima",
  "models.learning.proposal.saved": "Apri il flusso salvato",
  "models.learning.proposal.inactive":
    "Salvato senza attivazione. Controlla i passaggi e la pianificazione in Flussi di lavoro.",
  "models.learning.proposal.active": "Flusso attivato. Controlla il trigger e i passaggi in Flussi di lavoro.",
  "models.learning.proposal.route": "Verifica i percorsi di approvazione appresi da {count} richieste",
  "models.learning.proposal.pair":
    "Scegli una competenza manuale, una pianificazione o entrambe. Ogni scelta richiede la tua conferma.",
  "models.connect.key":
    "Il fornitore ha rifiutato la chiave (401). Non è stato salvato nulla. Verifica la chiave API e riprova.",
  "models.connect.denied":
    "Il fornitore ha negato l’accesso (403). Non è stato salvato nulla. Verifica che la chiave consenta di usare il modello.",
  "models.connect.limit":
    "Il fornitore limita la frequenza delle richieste (429). Non è stato salvato nulla. Riprova più tardi.",
  "models.connect.status":
    "Il fornitore ha restituito il codice HTTP {status}. Non è stato salvato nulla. Verifica l’indirizzo dell’API e l’accesso al modello.",
  "models.connect.failed":
    "Impossibile verificare la connessione al modello. Non è stato salvato nulla. Verifica l’indirizzo dell’API e la rete, quindi riprova.",
  "models.connect.noChat":
    "{provider} non offre modelli di chat. Non è stato salvato nulla. Scegli un altro fornitore o aggiungi la connessione manualmente.",
  "models.connect.noAnswer":
    "{model} ha restituito una risposta vuota. Non è stato salvato nulla. Prova un altro fornitore o aggiungi la connessione manualmente.",
  "models.feature.allOff": "Tutti gli utilizzi di {name} sono disattivati.",
  "models.feature.changed": "I consigli sono cambiati. Controlla di nuovo le funzionalità di IA disponibili.",
  "models.feature.noModel":
    "Per {name} non è stato selezionato alcun modello adatto. Un amministratore può sceglierlo in Amministrazione › App › Modelli e criteri di IA › Funzionalità.",
  "models.feature.off":
    "La funzione {name} è disattivata per la tua organizzazione. Un amministratore può attivarla in Amministrazione › App › Modelli e criteri di IA › Funzionalità.",
  "models.feature.queues":
    "Questo server non gestisce le code (WORKSPACE_WORKER è disattivato). I modelli vengono chiamati dalle code.",
  "models.feature.withheld":
    "Questa installazione non offre {name}. Gli amministratori possono renderla disponibile rimuovendo {id} da {setting}.",
  "models.learning.erasure.notify.body":
    "Un collaboratore ha chiesto di eliminare i propri dati di apprendimento inclusi in {count, plural, one {# versione esportata} other {# versioni esportate}} ({releases}). Le prossime versioni li escluderanno; i modelli esterni già addestrati dovranno essere riaddestrati.",
  "models.learning.erasure.notify.title":
    "L’eliminazione dei dati di apprendimento riguarda le versioni esportate dei set di dati",
  "models.learning.proposal.flow.body":
    "Hai eseguito «{label}» ogni {weekday} per {count, number} settimane consecutive. Controlla e accetta la proposta in «I tuoi dati di apprendimento» per creare una bozza del flusso pianificato.",
  "models.learning.proposal.flow.friday": "venerdì",
  "models.learning.proposal.flow.monday": "lunedì",
  "models.learning.proposal.flow.saturday": "sabato",
  "models.learning.proposal.flow.sunday": "domenica",
  "models.learning.proposal.flow.thursday": "giovedì",
  "models.learning.proposal.flow.title": "Prepari «{label}» ogni {weekday}. Vuoi creare un flusso?",
  "models.learning.proposal.flow.tuesday": "martedì",
  "models.learning.proposal.flow.wednesday": "mercoledì",
  "models.member.denied":
    "Accesso al modello personale non disponibile. Verifica i criteri dell’organizzazione o riapri le impostazioni.",
  "models.member.failed":
    "Impossibile verificare o raggiungere il modello personale. Controlla la chiave e il modello.",
  "models.provider.degraded.body":
    "I fornitori di modelli per {use} non sono al momento disponibili. Le regole standard continuano a funzionare senza modelli IA.",
  "models.provider.degraded.title": "Modello IA non disponibile — modalità solo regole",
  "models.provider.limited.body":
    "I modelli per {use} sono limitati dal fornitore (429). Riprova più tardi. Le regole standard continuano a funzionare senza modelli IA.",
  "models.provider.limited.title": "Richieste al modello di IA temporaneamente limitate",
  "models.release.guardrail.breach.body":
    "È stata superata una soglia di sicurezza di processo o di attenzione e il rilascio per il reparto è stato annullato in un’unica operazione. Consulta la cronologia dei rilasci IA per i dettagli.",
  "models.release.guardrail.breach.title": "P0: rilascio IA {release} annullato automaticamente",
  "models.refusal.choice": "Non puoi più scegliere {model}. Seleziona un altro modello.",
  "models.refusal.evaluateFirst": "Valuta questo modello prima di promuoverlo.",
  "models.refusal.tidy":
    "La tua organizzazione non ha attivato la revisione del testo dettato per nessun input vocale.",
  "models.learning.proposal.open": "Apri i tuoi dati di apprendimento",
  "models.learning.erasure.open": "Apri i dati di apprendimento",
  "models.release.open": "Apri i rilasci IA",
  "models.provider.open": "Apri le connessioni IA",
  "models.release.guardrail.breach.share":
    "{measure, select, firstPassYield {Tasso di successo al primo tentativo} overdueShare {Quota di ritardi} discardRate {Tasso di scarto} cardConfirmRate {Tasso di conferma delle schede} escalationRate {Tasso di escalation P0} detailOpenRate {Tasso di apertura dei dettagli} badFeedbackRate {Percentuale di «Scarso»} other {{measure}}}{scope, select, process { · {process}} other {}}: {value, number, ::percent .#} (limite {limit, number, ::percent .#})",
  "models.release.guardrail.breach.number":
    "{measure, select, cycleTime {Durata del ciclo in minuti} costPerCase {Costo per caso in USD} satisfaction {Punteggio di soddisfazione} throughput {Casi per persona a settimana} p0Alerts {Avvisi P0 per persona al giorno} timeToDecision {Tempo per decidere in minuti} other {{measure}}}{scope, select, process { · {process}} other {}}: {value, number} (limite {limit, number})",
  "models.refusal.replayBudget":
    "Questa riesecuzione costerebbe circa {cost} e restano {left} del budget mensile per le riesecuzioni. Un amministratore può aumentarlo.",
};
