export default {
  "identity.mail.activate": "Aktivieren Sie Ihr Open Workspace-Konto",
  "identity.mail.instructions":
    "Ihre Organisation hat Ihr Open Workspace-Konto ({email}) eingerichtet.\n\nÖffnen Sie innerhalb von {hours} Stunden diesen einmalig gültigen Aktivierungslink:\n{link}\n\nOder öffnen Sie {origin}, wählen Sie „Neues Konto aktivieren“ und geben Sie Ihre E-Mail-Adresse sowie diesen einmalig gültigen Aktivierungscode ein:\n{code}\n\nFalls Sie diese Nachricht nicht erwartet haben, wenden Sie sich an die Administration Ihrer Organisation.",
  "identity.mail.recover": "Zugriff auf Ihr Open Workspace-Konto wiederherstellen",
  "identity.mail.link":
    "Jemand hat die Wiederherstellung des Open Workspace-Kontos für {email} angefordert. Falls Sie das waren, öffnen Sie diesen einmalig gültigen Link innerhalb von {minutes} Minuten:\n{link}\n\nAndernfalls ignorieren Sie diese Nachricht. Es ändert sich nichts.",
  "identity.shared.forbidden": "Sie dürfen diesen freigegebenen Agenten nicht verwalten.",
  "identity.shared.missing": "Dieser freigegebene Agent ist nicht verfügbar.",
  "identity.shared.invalid": "Wählen Sie ein aktives internes Mitglied dieser Organisation.",
  "identity.shared.conflict":
    "Dieses Dienstkonto wurde nach dem Öffnen von jemand anderem geändert. Laden Sie es neu, um die Änderung zu sehen.",
  "identity.shared.handover":
    "Übertragen Sie die Dienstkonten dieses Mitglieds, bevor Sie es zum Gast machen oder aus der Organisation entfernen.",
  "identity.shared.input":
    "Geben Sie einen Namen und Zweck ein oder ändern Sie jeweils nur eine Verwaltungseinstellung.",
  "identity.shared.unavailable": "Die Verwaltung freigegebener Agenten ist nicht verfügbar.",
  "identity.shared.inactive":
    "Weisen Sie vor der Aktivierung dieses Agenten eine verantwortliche Person mit aktivem Konto zu.",
  "identity.platform.revoked":
    "Das Bot-Token für {installation} auf {platform} wurde widerrufen. Die Chat-Integration ist deaktiviert.",
  "identity.platformSchedule.summary":
    "Wochenbericht, {start}–{end}. Hinzugefügte Dateien: {added}. Geänderte Dateien: {changed}.",
  "identity.platformSchedule.quiet":
    "Wochenbericht, {start}–{end}. Keine der hier noch vorhandenen Dateien wurde in dieser Woche hinzugefügt oder geändert.",
  "identity.platformSchedule.more": "und {count} weitere",
  "identity.platformSchedule.stillPresent":
    "Dieser Bericht listet noch vorhandene Dateien auf, die in der Woche hinzugefügt oder geändert wurden.",
  "identity.platformSchedule.refused": "Das Berichtskonto hat keinen Zugriff auf den Wochenbericht.",
  "identity.platformLink.invitation":
    "Melden Sie sich bei Open Workspace an, prüfen Sie beide Konten und verknüpfen Sie Ihr Chatkonto. Senden Sie Ihre Nachricht anschließend erneut. {url}",
  "identity.platformLink.privateRefused":
    "Der Bot konnte Ihnen zur Kontoverknüpfung nicht privat schreiben. Erlauben Sie ihm private Nachrichten (fügen Sie in Teams seine App für sich hinzu) und erwähnen Sie ihn erneut.",
  "identity.platformLink.privateRefused.googlechat":
    "Die App konnte Ihnen zur Kontoverknüpfung nicht privat schreiben. Senden Sie ihr eine Direktnachricht und erwähnen Sie sie erneut.",
  "identity.platformLink.privateRefused.dingtalk":
    "Der Bot konnte Ihnen zur Kontoverknüpfung nicht privat schreiben. Lassen Sie Ihren Zugriff auf die DingTalk-App von der Administration prüfen und erwähnen Sie den Bot erneut.",
  "identity.platformLink.privateRefused.wecom":
    "Die App konnte Ihnen zur Kontoverknüpfung nicht privat schreiben. Lassen Sie von der Administration prüfen, ob Sie im Sichtbarkeitsbereich der WeCom-App liegen, und erwähnen Sie sie erneut.",
  "identity.platformAgent.defaultName": "Ihr Arbeitsbereich-Agent",
  "identity.platformAgent.queued": "{agent} ist in der Warteschlange.",
  "identity.platformAgent.running": "{agent} arbeitet.",
  "identity.platformAgent.waiting": "{agent} wartet in Open Workspace auf Ihre Eingabe. {url}",
  "identity.platformAgent.done": "{agent} hat die Aufgabe abgeschlossen.",
  "identity.platformAgent.failed": "{agent} konnte die Aufgabe nicht abschließen.",
  "identity.platformAgent.cancelled":
    "{named, select, yes {Die Aufgabe für {agent} wurde abgebrochen.} other {Die Aufgabe Ihres Arbeitsbereich-Agenten wurde abgebrochen.}}",
  "identity.platformAgent.replyEnded":
    "Ihre Erlaubnis für diese Antwort ist abgelaufen. Erwähnen Sie den Bot erneut, um die Erlaubnis für eine neue Aufgabe zu erteilen.",
  "identity.platformAgent.no_model": "{agent} ist nicht verfügbar.",
  "identity.platformAgent.private": "{agent} hat privat geantwortet.",
  "identity.platformAgent.privateAnswer":
    "{answer}\n\n{named, select, yes {Nur Sie sehen diese Antwort von {agent}.} other {Nur Sie sehen diese Antwort.}} Um sie in der Unterhaltung zu posten, öffnen Sie {url}",
  "identity.platformTarget.test":
    "Testnachricht von Open Workspace. Nachrichten aus dem Arbeitsbereich an {target} kommen hier an.",
};
