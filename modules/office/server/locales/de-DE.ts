export default {
  "office.author.agent": "{name} (KI)",
  "office.starter.pending":
    "Eine Person mit Bearbeitungsrechten muss die Datei erst aus der Vorlage erstellen. Versuchen Sie es gleich noch einmal.",
  "office.author.app": "{name} (App)",
  "office.author.delegated": "{person} über {app} (KI)",
  "office.covers.browser": "Der Deckblattdienst benötigt einen Chromium-Browser (`pnpm covers`).",
  "office.covers.missing": "Der Deckblattdienst ist nicht verfügbar.",
  "office.covers.page": "Der Deckblattdienst benötigt die erstellte Rendering-Seite (`pnpm build:render`).",
  "office.covers.setup":
    "Legen Sie WORKSPACE_COVERS_URL fest oder führen Sie `pnpm covers` aus, um Dateideckblätter zu aktivieren.",
  "office.generate.audioName": "{name} (Audio)",
  "office.review.disabled":
    "Für Ihre Organisation sind keine Arbeitsbäume aktiviert. Ein Administrator kann sie in der Admin-Konsole unter „Funktionen“ aktivieren.",
  "office.review.service":
    "Auf diesem Server läuft kein Zusammenarbeitsdienst, der die Arbeitsbäume von Dokumenten verwaltet. Änderungen eines Agenten können daher nicht separat zur Prüfung gespeichert werden.",
  "office.review.staleDiscardedBody":
    "Ein nicht zusammengeführter Arbeitsbaum eines Agenten wurde nach {days, number} Tagen ohne Bestätigung verworfen.",
  "office.review.staleDiscardedTitle": "Veralteter Agentenentwurf verworfen",
  "office.review.staleReminderBody":
    "Ein Arbeitsbaum eines Agenten wartet seit mehr als {days, number} Tagen. Er wurde erneut mit dem aktuellen Dokument abgeglichen.",
  "office.review.staleReminderTitle": "Nicht zusammengeführter Agentenentwurf wartet auf Prüfung",
  "office.refusal.file": "Diese Datei gibt es nicht, oder sie ist nicht für Sie freigegeben.",
  "office.refusal.worktree": "Diesen Arbeitsbaum gibt es nicht mehr, oder Sie können ihn nicht sehen.",
  "office.refusal.worktreeHidden":
    "Nur Personen, die dieses Dokument bearbeiten dürfen, sowie dessen Prüfer können den Arbeitsbaum eines Agenten öffnen. Er enthält Änderungen, die noch nicht zusammengeführt wurden.",
  "office.review.staleWaiting":
    "Der Entwurf von {agent} wartet seit {days, plural, one {# Tag} other {# Tagen}} auf Bestätigung.",
  "office.review.staleConflict":
    "Der Entwurf von {agent} passt nicht mehr zum Dokument. Jemand anderes hat dieselbe Stelle geändert.",
  "office.review.staleDiscardRule":
    "Er wird nach {days, plural, one {# Tag} other {# Tagen}} verworfen, wenn ihn niemand bestätigt.",
  "office.review.staleDiscarded":
    "Der Entwurf von {agent} wurde verworfen, weil ihn innerhalb von {days, plural, one {# Tag} other {# Tagen}} niemand bestätigt hat. Das Dokument ist unverändert.",
  "office.review.openDraft": "Entwurf prüfen",
};
