export default {
  "models.learning.proposal.accept": "Annehmen",
  "models.learning.proposal.enable": "Annehmen und aktivieren",
  "models.learning.proposal.decline": "Ablehnen",
  "models.learning.proposal.weekly":
    "Wir schlagen eine Ausführung jeden {weekday} um 09:00 Uhr ({zone}) vor. Sie können die Uhrzeit vor dem Aktivieren in Ihren Arbeitsvorschlägen ändern. „Annehmen und aktivieren“ verwendet Ihre gewählte Uhrzeit. „Annehmen“ speichert einen inaktiven Entwurf für später in „Abläufe“. „Ablehnen“ erstellt keinen Ablauf.",
  "models.learning.proposal.weeklyTime": "Jeden {weekday} um {time} ({zone}).",
  "models.learning.proposal.saveDraft": "Entwurf speichern",
  "models.learning.proposal.enableWeekly": "Wöchentlich aktivieren",
  "models.learning.proposal.varying":
    "Die Uhrzeiten variieren. Als Entwurf speichern oder vor der Aktivierung eine Uhrzeit wählen.",
  "models.learning.proposal.manual":
    "Die Vorschau ändert nichts. Jede manuelle Ausführung kann einen Antrag stellen sowie Prüfer und Kopieempfänger benachrichtigen. Menschen entscheiden.\n{paths}",
  "models.learning.proposal.preview": "Vorschau",
  "models.learning.proposal.saved": "Gespeicherten Ablauf öffnen",
  "models.learning.proposal.inactive": "Inaktiv gespeichert. Prüfen Sie die Schritte und den Zeitplan in „Abläufe“.",
  "models.learning.proposal.active": "Ablauf aktiviert. Prüfen Sie Auslöser und Schritte in „Abläufe“.",
  "models.learning.proposal.route": "Genehmigungswege aus {count} Anfragen prüfen",
  "models.learning.proposal.pair":
    "Wählen Sie eine manuelle Fähigkeit, einen Zeitplan oder beides. Jede Auswahl erfordert Ihre Bestätigung.",
  "models.connect.key":
    "Der Anbieter hat den Schlüssel abgelehnt (401). Es wurde nichts gespeichert. Prüfen Sie den API-Schlüssel und versuchen Sie es erneut.",
  "models.connect.denied":
    "Der Anbieter hat den Zugriff verweigert (403). Es wurde nichts gespeichert. Prüfen Sie, ob der Schlüssel Zugriff auf das Modell gewährt.",
  "models.connect.limit":
    "Der Anbieter begrenzt die Anfragerate (429). Es wurde nichts gespeichert. Versuchen Sie es später erneut.",
  "models.connect.status":
    "Der Anbieter hat HTTP {status} zurückgegeben. Es wurde nichts gespeichert. Prüfen Sie die API-Adresse und den Modellzugriff.",
  "models.connect.failed":
    "Die Verbindung zum Modell konnte nicht überprüft werden. Es wurde nichts gespeichert. Prüfen Sie die API-Adresse und das Netzwerk und versuchen Sie es erneut.",
  "models.connect.noChat":
    "{provider} hat kein Chatmodell angeboten. Es wurde nichts gespeichert. Wählen Sie einen anderen Anbieter oder fügen Sie die Verbindung manuell hinzu.",
  "models.connect.noAnswer":
    "{model} hat eine leere Antwort zurückgegeben. Es wurde nichts gespeichert. Versuchen Sie es mit einem anderen Anbieter oder fügen Sie die Verbindung manuell hinzu.",
  "models.feature.allOff": "Alle Verwendungszwecke für {name} sind deaktiviert.",
  "models.feature.changed": "Die Empfehlungen haben sich geändert. Prüfen Sie die verfügbaren KI-Funktionen erneut.",
  "models.feature.noModel":
    "Für „{name}“ ist kein geeignetes Modell ausgewählt. Die Administration wählt eines unter Admin-Konsole › Apps › KI-Modelle und Richtlinien › Funktionen aus.",
  "models.feature.off":
    "„{name}“ ist für Ihre Organisation deaktiviert. Die Administration kann die Funktion unter Admin-Konsole › Apps › KI-Modelle und Richtlinien › Funktionen aktivieren.",
  "models.feature.queues":
    "Dieser Server verarbeitet keine Warteschlangen (WORKSPACE_WORKER ist aus). Modellaufrufe erfolgen über diese Warteschlangen.",
  "models.feature.withheld":
    "„{name}“ wird in dieser Bereitstellung nicht angeboten. Die Administration kann die Funktion durch Entfernen von {id} aus {setting} bereitstellen.",
  "models.learning.erasure.notify.body":
    "Eine beteiligte Person hat die Löschung von Lerndaten beantragt, die in {count, plural, one {# exportierten Version} other {# exportierten Versionen}} ({releases}) enthalten sind. Künftige Versionen schließen diese Daten aus; extern trainierte Modelle müssen neu trainiert werden.",
  "models.learning.erasure.notify.title": "Das Löschen von Lerndaten betrifft exportierte Datensatzversionen",
  "models.learning.proposal.flow.body":
    "„{label}“ wurde {count, number} Wochen in Folge am {weekday} ausgeführt. Prüfen und akzeptieren Sie den Vorschlag unter „Ihre Lerndaten“, um einen geplanten Ablauf zu entwerfen.",
  "models.learning.proposal.flow.friday": "Freitag",
  "models.learning.proposal.flow.monday": "Montag",
  "models.learning.proposal.flow.saturday": "Samstag",
  "models.learning.proposal.flow.sunday": "Sonntag",
  "models.learning.proposal.flow.thursday": "Donnerstag",
  "models.learning.proposal.flow.title":
    "Sie stellen jeden {weekday} „{label}“ zusammen. Einen Ablauf dafür erstellen?",
  "models.learning.proposal.flow.tuesday": "Dienstag",
  "models.learning.proposal.flow.wednesday": "Mittwoch",
  "models.member.denied":
    "Kein Zugriff auf das persönliche Modell. Prüfen Sie die Richtlinien Ihrer Organisation oder öffnen Sie die Einstellungen erneut.",
  "models.member.failed":
    "Das persönliche Modell konnte nicht geprüft oder erreicht werden. Prüfen Sie Schlüssel und Modell.",
  "models.provider.degraded.body":
    "Die Modellanbieter für {use} sind derzeit nicht verfügbar. Die üblichen Regeln werden ohne KI-Modelle weiter ausgeführt.",
  "models.provider.degraded.title": "KI-Modell nicht verfügbar – nur Regeln aktiv",
  "models.provider.limited.body":
    "Der Anbieter begrenzt die Anfragen an die Modelle für {use} (429). Versuchen Sie es später erneut. Regelbasierte Abläufe werden weiterhin ausgeführt.",
  "models.provider.limited.title": "Anfragen an das KI-Modell vorübergehend begrenzt",
  "models.release.guardrail.breach.body":
    "Ein Grenzwert für Prozesse oder Aufmerksamkeit wurde überschritten. Die Einführung in der Abteilung wurde in einem Schritt zurückgenommen. Details finden Sie im KI-Versionsverlauf.",
  "models.release.guardrail.breach.title": "P0: KI-Version {release} automatisch zurückgesetzt",
  "models.refusal.choice": "{model} kann nicht mehr gewählt werden. Wählen Sie ein anderes Modell.",
  "models.refusal.evaluateFirst": "Bewerten Sie dieses Modell, bevor Sie es freigeben.",
  "models.refusal.tidy": "Ihre Organisation bereinigt bei keiner Spracheingabe diktierten Text.",
  "models.learning.proposal.open": "Ihre Lerndaten öffnen",
  "models.learning.erasure.open": "Lerndaten öffnen",
  "models.release.open": "KI-Versionen öffnen",
  "models.provider.open": "KI-Verbindungen öffnen",
  "models.release.guardrail.breach.share":
    "{measure, select, firstPassYield {Erstdurchlaufquote} overdueShare {Anteil überfälliger Fälle} discardRate {Verwerfungsquote} cardConfirmRate {Kartenbestätigungsquote} escalationRate {P0-Eskalationsquote} detailOpenRate {Öffnungsquote der Details} badFeedbackRate {Anteil „Schlecht“} other {{measure}}}{scope, select, process { · {process}} other {}}: {value, number, ::percent .#} (Grenzwert {limit, number, ::percent .#})",
  "models.release.guardrail.breach.number":
    "{measure, select, cycleTime {Zykluszeit in Minuten} costPerCase {Kosten pro Fall in USD} satisfaction {Zufriedenheitswert} throughput {Fälle pro Person und Woche} p0Alerts {P0-Warnungen pro Person und Tag} timeToDecision {Entscheidungszeit in Minuten} other {{measure}}}{scope, select, process { · {process}} other {}}: {value, number} (Grenzwert {limit, number})",
  "models.refusal.replayBudget":
    "Diese Wiederholung würde etwa {cost} kosten; vom Wiederholungsbudget dieses Monats sind noch {left} übrig. Ein Administrator kann das Budget erhöhen.",
};
