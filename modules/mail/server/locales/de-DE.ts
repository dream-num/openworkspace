export default {
  "mail.ability.unsupported": "Dieser E-Mail-Anbieter unterstützt diese Funktion nicht.",
  "mail.ability.offline": "Der Mailserver Ihrer Organisation ist nicht eingerichtet oder antwortet nicht.",
  "mail.ability.noHosting": "Diese Installation unterstützt keinen eigenen Mailserver.",
  "mail.ability.retained": "Dieses aufbewahrte Postfach ist schreibgeschützt.",
  "mail.access.blocked": "Der Administrator Ihrer Organisation hat den externen Zugriff über {protocol} deaktiviert.",
  "mail.access.guidance":
    "Verwenden Sie {protocol} über TLS (Port {port}) mit Ihrer vollständigen E-Mail-Adresse und einem App-Passwort.",
  "mail.ai.enableAssistant": "Installieren Sie KI-Modelle und aktivieren Sie den KI-Assistenten in E-Mail.",
  "mail.ai.enableWriting": "Installieren Sie KI-Modelle und aktivieren Sie die Schreibhilfe in E-Mail.",
  "mail.gmail.sendAs": "Richten Sie weitere Absenderadressen in Gmail ein.",
  "mail.gmail.push":
    "Solange E-Mail geöffnet ist, werden neue Gmail-Nachrichten regelmäßig abgerufen. Cloud Pub/Sub wird nicht verwendet.",
  "mail.gmail.manageAccounts": "Verwalten Sie Gmail-Konten bei Google.",
  "mail.gmail.body":
    "Gmail kann nicht allein den Nachrichtentext durchsuchen. Mit „Enthält die Wörter“ durchsuchen Sie die gesamte Nachricht.",
  "mail.imap.sharedMailboxes": "Über IMAP lassen sich keine freigegebenen Postfächer ermitteln.",
  "mail.imap.sendAs": "Der SMTP-Server bestimmt, welche Absenderadressen Sie verwenden können.",
  "mail.imap.threadHistory":
    "IMAP liest einzelne Nachrichten und kann nicht feststellen, ob es schon eine Antwort in der Unterhaltung gibt.",
  "mail.imap.push": "Dieser Server unterstützt IMAP IDLE nicht. Neue Nachrichten werden regelmäßig abgerufen.",
  "mail.imap.manageAccounts": "Der Serveradministrator verwaltet diese Konten.",
  "mail.imap.drafts": "Auf dem IMAP-Server fehlt der Ordner für Entwürfe.",
  "mail.imap.labels": "IMAP verwendet Ordner und unterstützt keine Labels.",
  "mail.imap.archive": "Zum Archivieren sind IMAP MOVE und ein Archivordner erforderlich.",
  "mail.imap.trash": "Zum Löschen sind IMAP MOVE und ein Papierkorbordner erforderlich.",
  "mail.imap.hasAttachment": "IMAP kann Nachrichten nicht nach dem Vorhandensein von Anhängen filtern.",
  "mail.imap.reconnect":
    "Wählen Sie „Weiteres Postfach hinzufügen“ und dann „Anderer E-Mail-Dienst (IMAP)“, um die Verbindung zu erneuern und die Serverfunktionen zu prüfen.",
  "mail.microsoft.push":
    "Solange E-Mail geöffnet ist, werden neue Nachrichten regelmäßig abgerufen. Microsoft-Graph-Benachrichtigungen werden nicht verwendet.",
  "mail.microsoft.manageAccounts": "Verwalten Sie Postfächer und Freigaben in Microsoft 365.",
  "mail.microsoft.labels":
    "Microsoft 365 verwendet Ordner und Kategorien. Kategorien lassen sich hier nicht als Labels verwenden.",
  "mail.accounts.application":
    "Die Organisation hat ihre App bei {provider} noch nicht eingerichtet. Die Administration kann dies unter Verwaltung › Apps › E-Mail tun.",
  "mail.accounts.disabled": "Die Administration Ihrer Organisation hat externe E-Mail-Konten deaktiviert.",
  "mail.accounts.imap":
    "Die Organisation lässt noch keine IMAP-Server zu. Die Administration legt sie unter Verwaltung › Apps › E-Mail fest.",
  "mail.accounts.providerDisabled": "Die Organisation erlaubt hier keine Verbindung mit Postfächern.",
  "mail.accounts.secrets": "Dieser Server speichert keine verschlüsselten Geheimnisse.",
  "mail.delivery.gmail": "Gmail teilt nicht mit, was nach der Annahme mit einer Nachricht geschieht.",
  "mail.delivery.imap": "SMTP bestätigt nur die Annahme durch den Server. Der weitere Verlauf bleibt unbekannt.",
  "mail.delivery.microsoft": "Microsoft Graph teilt nicht mit, was nach der Annahme mit einer Nachricht geschieht.",
  "mail.delivery.missingRecord":
    "Im Arbeitsbereich gibt es keinen Zustelleintrag für diese Nachricht. Sie wurde außerhalb gesendet oder die Aufbewahrungsfrist der Organisation für Zustelleinträge ist abgelaufen.",
  "mail.gateway.connected": "Verbindung zu {host}:{port} ({security}) hergestellt.",
  "mail.gateway.disabled": "Das ausgehende E-Mail-Gateway ist deaktiviert.",
  "mail.gateway.failed": "Die SMTP-Verbindung zum konfigurierten Gateway konnte nicht hergestellt werden.",
  "mail.gateway.host": "Geben Sie den Hostnamen des ausgehenden E-Mail-Gateways an.",
  "mail.gateway.hostedOnly": "Wählen Sie eine Domain aus, die auf dem Mailserver dieser Organisation gehostet wird.",
  "mail.gateway.loopback":
    "Unverschlüsseltes SMTP ist im Testmodus nur für Loopback-Adressen zulässig und sonst gesperrt.",
  "mail.gateway.refused": "Das Gateway hat die konfigurierten SMTP-Zugangsdaten abgelehnt.",
  "mail.gateway.signedIn": "Verbindung zu {host}:{port} ({security}) und Anmeldung erfolgreich.",
  "mail.import.disabled": "Der Administrator Ihrer Organisation hat den Import persönlicher E-Mails deaktiviert.",
  "mail.import.notify.ended": "{actor} hat die Migration Ihres Postfachs beendet.",
  "mail.import.notify.started": "{actor} hat mit dem Kopieren Ihres Postfachs begonnen.",
  "mail.outbound.problem.credentials": "Die Adresse des integrierten Mailservers darf keine Zugangsdaten enthalten.",
  "mail.outbound.problem.empty": "Die Adresse des integrierten Mailservers darf nicht leer sein.",
  "mail.outbound.problem.local":
    "Der lokale Test lauscht nur auf diesem Rechner. Verwenden Sie 127.0.0.1, localhost oder einen unix://-Socket.",
  "mail.outbound.problem.noAnswer": "Der integrierte Mailserver der Organisation antwortet nicht: {detail}",
  "mail.outbound.problem.noServer":
    "Die Organisation hat keinen Mailserver. Administratoren richten den integrierten Maildienst unter Verwaltung › Apps › E-Mail ein.",
  "mail.outbound.problem.notReady": "Der integrierte Mailserver meldet, dass er noch nicht bereit ist.",
  "mail.outbound.problem.protocol": "Der integrierte Mailserver ist über unix://, HTTP oder HTTPS erreichbar.",
  "mail.outbound.problem.remote":
    "Nutzen Sie für eine Instanz auf einem anderen Rechner HTTPS oder einen unix://-Socket.",
  "mail.outbound.problem.socket":
    "Eine unix://-Adresse muss einen absoluten Socket-Pfad wie unix:///var/run/open-workspace-mail.sock angeben.",
  "mail.outbound.problem.space": "Die Adresse des integrierten Mailservers darf keine Leerzeichen enthalten.",
  "mail.outbound.problem.syntax": "Die Adresse des integrierten Mailservers ist ungültig.",
  "mail.outbound.problem.unset":
    "Die Mailserveradresse fehlt. Administratoren legen sie unter Verwaltung › Apps › E-Mail fest.",
  "mail.sync.arrival": "Sie haben neue E-Mails.",
  "mail.welcome.guide": "Einführungsleitfaden lesen",
  "mail.welcome.hello": "Ich bin Ihr Arbeitsbereich-Agent.",
  "mail.welcome.invite": "Kollegen einladen",
  "mail.welcome.people": "Kollegen finden",
  "mail.welcome.phone": "Arbeitsbereich auf dem Smartphone öffnen",
  "mail.welcome.subject": "Willkommen in Ihrem Open Workspace",
  "mail.welcome.work":
    "Sobald die Administration ein Modell verbunden hat, öffnen Sie „Agent“. Ich kann eine hochgeladene Datei lesen, Ihre Woche planen oder eine Einladung für Ihr Team entwerfen.",
  "mail.refusal.notConnected": "Sie haben das Postfach {address} nicht verbunden.",
  "mail.refusal.gmailShared":
    "Gmail listet die für Sie freigegebenen Postfächer nicht auf. Geben Sie stattdessen die Adresse des Postfachs ein.",
  "mail.refusal.mailbox": "Sie haben keinen Zugriff auf das Postfach {address}.",
  "mail.refusal.draft": "Diese Nachricht ist kein Entwurf.",
  "mail.refusal.shared": "Es gibt kein freigegebenes Postfach {address}.",
  "mail.refusal.noMailbox":
    "Diese Person hat noch kein Postfach auf dem Mailserver der Organisation. Weisen Sie ihr zuerst eines zu.",
};
