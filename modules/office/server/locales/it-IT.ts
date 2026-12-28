export default {
  "office.author.agent": "{name} (IA)",
  "office.starter.pending": "Un editor deve completare la creazione del file dal modello. Riprova tra poco.",
  "office.author.app": "{name} (app)",
  "office.author.delegated": "{person} tramite {app} (IA)",
  "office.covers.browser": "Il servizio di copertine richiede un browser Chromium (`pnpm covers`).",
  "office.covers.missing": "Il servizio di copertine non è disponibile.",
  "office.covers.page": "Il servizio di copertine richiede la pagina di rendering compilata (`pnpm build:render`).",
  "office.covers.setup": "Per attivare le copertine dei file, imposta WORKSPACE_COVERS_URL o esegui `pnpm covers`.",
  "office.generate.audioName": "{name} (audio)",
  "office.review.disabled":
    "La tua organizzazione non offre alberi di lavoro. Un amministratore può attivarli nella sezione Funzionalità della console di amministrazione.",
  "office.review.service":
    "Su questo server non è attivo il servizio di collaborazione che conserva gli alberi di lavoro dei documenti. Non è possibile salvare separatamente le modifiche dell’agente per la revisione.",
  "office.review.staleDiscardedBody":
    "Un albero di lavoro non unito dell’agente è stato scartato dopo {days, number} giorni senza conferma.",
  "office.review.staleDiscardedTitle": "Bozza obsoleta dell’agente scartata",
  "office.review.staleReminderBody":
    "Un albero di lavoro dell’agente è in attesa da oltre {days, number} giorni. È stato confrontato di nuovo con il documento più recente.",
  "office.review.staleReminderTitle": "Bozza dell’agente non unita in attesa di revisione",
  "office.refusal.file": "Questo file non esiste o non è condiviso con te.",
  "office.refusal.worktree": "Questo albero di lavoro non esiste più o non puoi vederlo.",
  "office.refusal.worktreeHidden":
    "Solo chi può modificare questo documento e i suoi revisori possono aprire l’albero di lavoro di un agente. Contiene modifiche che nessuno ha ancora unito.",
  "office.review.staleWaiting":
    "La bozza di {agent} attende conferma da {days, plural, one {# giorno} other {# giorni}}.",
  "office.review.staleConflict":
    "La bozza di {agent} non corrisponde più al documento. Qualcun altro ha modificato la stessa parte.",
  "office.review.staleDiscardRule":
    "Viene scartata dopo {days, plural, one {# giorno} other {# giorni}} se nessuno la conferma.",
  "office.review.staleDiscarded":
    "La bozza di {agent} è stata scartata perché nessuno l’ha confermata entro {days, plural, one {# giorno} other {# giorni}}. Il documento non è cambiato.",
  "office.review.openDraft": "Rivedi la bozza",
};
