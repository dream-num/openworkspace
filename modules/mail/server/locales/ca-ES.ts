export default {
  "mail.ability.unsupported": "Aquest servei de correu no admet aquesta funció.",
  "mail.ability.offline": "El servidor de correu de la teva organització no està configurat o no respon.",
  "mail.ability.noHosting": "Aquesta instal·lació no permet allotjar un servidor de correu propi.",
  "mail.ability.retained": "Aquesta bústia conservada és només de lectura.",
  "mail.access.blocked": "L’administrador de la teva organització ha desactivat l’accés extern mitjançant {protocol}.",
  "mail.access.guidance":
    "Utilitza {protocol} amb TLS (port {port}), l’adreça electrònica completa i una contrasenya d’aplicació.",
  "mail.ai.enableAssistant": "Instal·la els models d’IA i activa l’assistent d’IA del Correu.",
  "mail.ai.enableWriting": "Instal·la els models d’IA i activa la redacció al Correu.",
  "mail.gmail.sendAs": "Configura altres adreces d’enviament a Gmail.",
  "mail.gmail.push":
    "Mentre el Correu és obert, comprova periòdicament si hi ha missatges nous a Gmail en lloc d’utilitzar Cloud Pub/Sub.",
  "mail.gmail.manageAccounts": "Gestiona els comptes de Gmail a Google.",
  "mail.gmail.body":
    "Gmail no permet cercar només al cos del missatge. Utilitza «Conté les paraules» per cercar a tot el missatge.",
  "mail.imap.sharedMailboxes": "L’espai de treball no pot detectar bústies compartides mitjançant IMAP.",
  "mail.imap.sendAs": "El servidor SMTP determina quines adreces d’enviament pots utilitzar.",
  "mail.imap.threadHistory":
    "IMAP llegeix els missatges d’un en un i no pot comprovar si la conversa ja té una resposta.",
  "mail.imap.push": "Aquest servidor no admet IMAP IDLE. Es comprova periòdicament si hi ha missatges nous.",
  "mail.imap.manageAccounts": "L’administrador del servidor gestiona aquests comptes.",
  "mail.imap.drafts": "El servidor IMAP no té cap carpeta d’esborranys.",
  "mail.imap.labels": "IMAP desa cada missatge en una sola carpeta i no admet etiquetes.",
  "mail.imap.archive": "Per arxivar calen IMAP MOVE i una carpeta d’arxiu.",
  "mail.imap.trash": "Per suprimir calen IMAP MOVE i una paperera.",
  "mail.imap.hasAttachment": "IMAP no permet filtrar els missatges segons si tenen fitxers adjunts.",
  "mail.imap.reconnect":
    "Selecciona «Afegeix una altra bústia» i després «Altres serveis de correu (IMAP)» per tornar-te a connectar i comprovar les funcions del servidor.",
  "mail.microsoft.push":
    "Mentre el Correu és obert, comprova periòdicament si hi ha missatges nous en lloc d’utilitzar les notificacions de Microsoft Graph.",
  "mail.microsoft.manageAccounts": "Gestiona les bústies i la compartició a Microsoft 365.",
  "mail.microsoft.labels":
    "Microsoft 365 utilitza carpetes i categories. Aquí no pots fer servir les categories com a etiquetes.",
  "mail.accounts.application":
    "L’organització no ha configurat l’aplicació a {provider}. Un administrador pot fer-ho a Administració › Aplicacions › Correu.",
  "mail.accounts.disabled": "L’administrador de l’organització ha desactivat els comptes de correu externs.",
  "mail.accounts.imap":
    "L’organització encara no permet cap servidor IMAP. Un administrador pot indicar-los a Administració › Aplicacions › Correu.",
  "mail.accounts.providerDisabled": "L’organització no permet connectar bústies aquí.",
  "mail.accounts.secrets": "Aquest servidor no desa secrets xifrats.",
  "mail.delivery.gmail": "Gmail no informa de què passa amb el missatge després d’acceptar-lo.",
  "mail.delivery.imap": "SMTP només confirma que el servidor ha acceptat el missatge. No indica què ha passat després.",
  "mail.delivery.microsoft": "Microsoft Graph no informa de què passa amb el missatge després d’acceptar-lo.",
  "mail.delivery.missingRecord":
    "L’espai de treball no té registre de lliurament d’aquest missatge. Es va enviar per una altra via o ja ha passat el termini de conservació dels registres de l’organització.",
  "mail.gateway.connected": "Connexió establerta amb {host}:{port} ({security}).",
  "mail.gateway.disabled": "La passarel·la de correu sortint està desactivada.",
  "mail.gateway.failed": "No s’ha pogut establir una connexió SMTP amb la passarel·la configurada.",
  "mail.gateway.host": "Configura el nom de l’amfitrió de la passarel·la de correu sortint.",
  "mail.gateway.hostedOnly": "Tria un domini allotjat al servidor de correu d’aquesta organització.",
  "mail.gateway.loopback": "L’SMTP sense xifrar només es permet amb adreces de bucle local en mode de prova.",
  "mail.gateway.refused": "La passarel·la ha rebutjat les credencials SMTP configurades.",
  "mail.gateway.signedIn": "Connexió i inici de sessió a {host}:{port} ({security}) correctes.",
  "mail.import.disabled": "L’administrador de l’organització ha desactivat la importació de correu personal.",
  "mail.import.notify.ended": "{actor} ha finalitzat la migració de la teva bústia.",
  "mail.import.notify.started": "{actor} ha començat a copiar la teva bústia.",
  "mail.outbound.problem.credentials": "L’adreça del servidor de correu natiu no pot contenir credencials.",
  "mail.outbound.problem.empty": "L’adreça del servidor de correu natiu no pot quedar buida.",
  "mail.outbound.problem.local":
    "La prova local només escolta en aquest equip. Utilitza 127.0.0.1, localhost o un sòcol unix://.",
  "mail.outbound.problem.noAnswer": "El servidor de correu natiu de l’organització no respon: {detail}",
  "mail.outbound.problem.noServer":
    "L’organització no té servidor de correu. Un administrador pot configurar el servei natiu a Administració › Aplicacions › Correu.",
  "mail.outbound.problem.notReady": "El servidor de correu natiu indica que encara no està a punt.",
  "mail.outbound.problem.protocol": "El servidor de correu natiu admet unix://, HTTP o HTTPS.",
  "mail.outbound.problem.remote": "Utilitza HTTPS o un sòcol unix:// per a una altra màquina.",
  "mail.outbound.problem.socket":
    "L’adreça unix:// ha d’indicar un camí absolut de sòcol com unix:///var/run/open-workspace-mail.sock.",
  "mail.outbound.problem.space": "L’adreça del servidor de correu natiu no pot contenir espais.",
  "mail.outbound.problem.syntax": "L’adreça del servidor de correu natiu no és vàlida.",
  "mail.outbound.problem.unset":
    "Falta l’adreça del servidor de correu. Un administrador la pot configurar a Administració › Aplicacions › Correu.",
  "mail.sync.arrival": "Tens correu nou.",
  "mail.welcome.guide": "Llegeix la guia d’inici",
  "mail.welcome.hello": "Soc el teu agent de l’espai de treball.",
  "mail.welcome.invite": "Convida un company",
  "mail.welcome.people": "Cerca els companys",
  "mail.welcome.phone": "Obre l’espai de treball al mòbil",
  "mail.welcome.subject": "Et donem la benvinguda a Open Workspace",
  "mail.welcome.work":
    "Quan l’administrador connecti un model, obre l’Agent per llegir un fitxer que pugis, organitzar la setmana o redactar una invitació per a l’equip.",
  "mail.refusal.notConnected": "No has connectat la bústia {address}.",
  "mail.refusal.gmailShared": "Gmail no mostra les bústies compartides amb tu. Escriu l’adreça de la bústia.",
  "mail.refusal.mailbox": "No tens accés a la bústia {address}.",
  "mail.refusal.draft": "Aquest missatge no és un esborrany.",
  "mail.refusal.shared": "No hi ha cap bústia compartida {address}.",
  "mail.refusal.noMailbox":
    "Aquesta persona encara no té bústia al servidor de correu de l’organització. Assigna-n’hi una primer.",
};
