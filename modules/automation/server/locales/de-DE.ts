export default {
  "automation.breaker.openedBody":
    "Nach {failures, number} Fehlern in Folge wurde der Schutzschalter von {connection} ausgelöst. Betroffene Abläufe warten, bis die Verbindung wiederhergestellt ist. Externer Kontakt (nur manuell): {contact}.",
  "automation.breaker.openedNoContact":
    "Nach {failures, number} Fehlern in Folge wurde der Schutzschalter von {connection} ausgelöst. Betroffene Abläufe warten, bis die Verbindung wiederhergestellt ist.",
  "automation.breaker.openedTitle": "Schutzschalter der externen Verbindung ausgelöst ({connection})",
  "automation.connector.poisoningAcknowledged": "Markiertes MCP-Tool nach Risikobestätigung freigegeben ({connector})",
  "automation.connector.poisoningAcknowledgedBody":
    "Ein Administrator hat die Hinweise auf Prompt-Injection ({rules}) bestätigt und {tools} für {connector} freigegeben.",
  "automation.connector.poisoningDetected": "Risiko einer Prompt-Injection bei MCP-Tool erkannt ({connector})",
  "automation.connector.poisoningDetectedBody":
    "Bei {connector} wurden Muster einer Prompt-Injection erkannt ({rules}). Die Tools {tools} sind bis zur Prüfung gesperrt.",
  "automation.datasync.schemadrift": "Ablauf wegen Schemaänderung pausiert",
  "automation.datasync.schemadriftBody":
    "„{flow}“ wurde wegen einer Änderung des Quellschemas pausiert. Prüfen und bestätigen Sie das neue Schema, bevor Sie fortfahren.",
  "automation.notify.announcement": "Eine Ankündigung Ihrer Organisation wartet auf Ihre Prüfung",
  "automation.notify.answerKept": "{app} hat Ihnen privat geantwortet",
  "automation.notify.answerKeptBody":
    "Möglicherweise dürfen nicht alle in der Unterhaltung diese Antwort lesen. Sie finden sie daher auf der Aufgabenseite.",
  "automation.notify.review": "Ihr persönlicher Ablauf wartet auf Ihre Prüfung",
  "automation.review.announcement":
    "Als {service} in {space} ({id}) für {count, plural, one {# aktuelles Mitglied} other {# aktuelle Mitglieder}} posten?",
  "flows.missingEvent": "Das Ereignis {event} wird hier nicht veröffentlicht.",
  "flows.missingStep": "{step} ist hier nicht installiert oder für Abläufe nicht verfügbar.",
  "flows.restart":
    "Die Anmeldung ist abgelaufen oder nicht lesbar. Starten Sie sie unter Einstellungen › Verbindungen erneut.",
  "flows.timeout": "Die Anmeldung hat zu lange gedauert. Melden Sie sich erneut an.",
  "flows.untitled": "Unbenannter Ablauf",
  "automation.refusal.privateOnly":
    "Ihre Organisation lässt Abläufe und Agenten nur Dienste auf eigenen Rechnern nutzen, und {name} gehört nicht dazu.",
  "automation.refusal.region": "An {name} wurde nichts gesendet. {reason}",
  "automation.refusal.ownServers":
    "Ihre Organisation lässt nicht zu, dass Personen eigene MCP-Server hinzufügen oder ändern.",
  "automation.refusal.webhooksDepartment": "Eingehende Webhooks sind für diese Abteilung ausgeschaltet.",
  "automation.refusal.webhooksOrganization": "Eingehende Webhooks sind für Ihre Organisation ausgeschaltet.",
  "automation.refusal.webhooksFix":
    "Bitten Sie einen Administrator, eingehende Webhooks für Ihre Organisation oder Abteilung einzuschalten.",
  "automation.refusal.privateData":
    "An {name} wurde nichts gesendet. Ihre Organisation behält diese Daten auf eigenen Servern: {kinds}.",
  "automation.data.kind":
    "{kind, select, messages {Nachrichten} documents {Dokumente} recordings {Aufzeichnungen} typed {Eingaben an einen Assistenten} files {Dateien} other {{kind}}}",
  "automation.refusal.personalWriteForbidden":
    "Ihre Organisation erlaubt persönlichen Verbindungen keine Schreibzugriffe außerhalb des Arbeitsbereichs. Über „{name}“ wurde nichts gesendet.",
  "automation.refusal.personalWriteApproval":
    "Das Senden von Daten aus dem Arbeitsbereich über „{name}“ erfordert jedes Mal Ihre Genehmigung.",
  "automation.refusal.personalWriteEnded":
    "Über „{name}“ wurde nichts gesendet. Die Genehmigungsanfrage wurde abgelehnt oder ist nicht mehr offen.",
  "automation.request.personalWrite.title": "Daten über „{name}“ senden?",
  "automation.request.personalWrite.message":
    "Ihre persönliche Verbindung „{name}“ würde Daten aus dem Arbeitsbereich an {address} senden.",
};
