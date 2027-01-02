export default {
  "notifications.digest.account":
    "{count, plural, one {S’ha recollit # element informatiu o replegat} other {S’han recollit # elements informatius o replegats}}.",
  "notifications.notice.delivery.upgrade":
    "S’ha aturat l’enviament durant una actualització perquè no es pot verificar la llista original de destinataris. Comprova qui ja ha rebut l’avís abans de tornar-lo a enviar.",
  "notifications.notice.delivery.audience": "Els destinataris han canviat. Torna a revisar l’avís.",
  "notifications.notice.delivery.author": "L’autor ja no pot enviar avisos.",
  "notifications.notice.delivery.cancelled": "S’ha cancel·lat l’enviament.",
  "notifications.notice.delivery.stopped":
    "S’ha aturat l’enviament. Comprova l’accés i revisa l’avís abans de tornar-ho a provar.",
  "notifications.request.fileReview": "{who} et demana que aprovis «{name}» (versió {version})",
  "notifications.request.review": "{who} ha sol·licitat una revisió de «{name}»",
  "notifications.attention.custom": "{text}",
  "notifications.attention.handover.title": "Transferit: {title}",
  "notifications.call.missed": "Trucada perduda de {actor}",
  "notifications.call.missedAt": "{time}",
  "notifications.call.ringing": "{actor} t’està trucant",
  "notifications.chat.title":
    "{reason, select, direct {{actor} t’ha enviat un missatge} mention {{actor} t’ha mencionat al Xat} thread {{actor} ha respost en un fil que segueixes} other {{actor} ha publicat un missatge}}",
  "notifications.chat.unnamed":
    "{reason, select, direct {Missatge directe nou} mention {T’han mencionat al Xat} thread {Resposta nova en un fil que segueixes} other {Missatge nou al Xat}}",
  "notifications.commentAdded": "{actor} ha afegit un comentari a un fitxer que segueixes",
  "notifications.commentReply": "{actor} ha respost al teu comentari",
  "notifications.delegateNeedsAccess": "Tria un company amb permís per gestionar aquest element.",
  "notifications.digest.body": "{summary}",
  "notifications.digest.title": "Resum d’assumptes pendents ({count})",
  "notifications.documentEdited": "{actor} ha editat un fitxer que segueixes",
  "notifications.fileShared": "{actor} ha compartit un fitxer o una carpeta amb tu",
  "notifications.labelCount": "{label} ({count, number})",
  "notifications.mail.footer":
    "Reps aquest correu segons la configuració de l’espai de treball. Pots canviar les preferències a Notificacions.",
  "notifications.mail.open": "Obre: {link}",
  "notifications.mention.hidden":
    "Encara no pots obrir el contingut on se’t menciona. Demana a {actor} que el comparteixi amb tu.",
  "notifications.mention.title":
    "{where, select, comment {{actor} t’ha mencionat en un comentari} message {{actor} t’ha mencionat en un missatge} todo {{actor} t’ha mencionat en una tasca} other {{actor} t’ha mencionat}}",
  "notifications.notice.body": "{text}",
  "notifications.notice.title": "{organization}: {title}",
  "notifications.outbound.problem.address":
    "Falta l’adreça del remitent. Verifica un domini de l’organització o configura el remitent.",
  "notifications.outbound.problem.host": "No s’ha configurat l’amfitrió del retransmissor SMTP.",
  "notifications.outbound.problem.notReady": "El servidor de correu de l’organització no està a punt.",
  "notifications.outbound.problem.off":
    "No s’ha triat cap mètode d’enviament. Tria el servidor de correu de l’organització o un retransmissor SMTP.",
  "notifications.outbound.problem.password": "No s’ha configurat la contrasenya del retransmissor SMTP.",
  "notifications.outbound.problem.tls": "Sense TLS només es pot accedir a un retransmissor local. Tria STARTTLS o TLS.",
  "notifications.outbound.problem.unavailable":
    "Cap aplicació ofereix encara un servidor de correu propi per al correu de l’espai de treball. Tria un retransmissor SMTP.",
  "notifications.outbound.test.subject": "Missatge de prova de {organization}",
  "notifications.outbound.test.text":
    "Aquest missatge s’ha enviat per comprovar com envia el correu l’espai de treball de {organization}. S’ha enviat des de {from} {route, select, server {a través del servidor de correu de l’organització} other {a través del retransmissor SMTP {host}}}.\n\nSi l’has rebut, les invitacions, les notificacions per correu i els avisos arribaran de la mateixa manera. No cal que facis res més.",
  "notifications.request.about": "{text}",
  "notifications.request.asked":
    "{kind, select, confirmation {{who} et demana que confirmis una acció} access {{named, select, yes {{who} sol·licita accés a {name}} other {{who} sol·licita accés a un fitxer}}} grant {{who} et demana un permís} exception {{who} demana una excepció a una regla} other {{who} et demana que prenguis una decisió}}",
  "notifications.request.ended":
    "{state, select, approved {{kind, select, access {{named, select, yes {Ja tens accés a {name}} other {S’ha aprovat la teva sol·licitud d’accés}}} other {S’ha aprovat la teva sol·licitud}}} declined {S’ha rebutjat la teva sol·licitud} lapsed {La sol·licitud ha caducat perquè ningú no ha pres cap decisió a temps} cancelled {S’ha retirat la teva sol·licitud} other {La teva sol·licitud ha finalitzat}}",
  "notifications.request.reason": "Motiu: {text}",
  "notifications.someone": "Algú",
  "notifications.test.body": "Enviada: {time}. Si veus aquesta notificació, el dispositiu ja està configurat.",
  "notifications.test.title": "Notificació de prova",
  "notifications.time.origin": "{time} ({origin})",
  "notifications.unavailable": "Els detalls de la notificació no estan disponibles.",
  "notifications.attention.reason.delegated": "Substitueixes una persona que és absent.",
  "notifications.attention.reason.delegatedWith": "Substitueixes una persona que és absent. {reason}",
  "notifications.attention.reason.handedOver": "Transferit per {person}.",
  "notifications.attention.reason.handedOverNote": "Transferit per {person}: {note}",
  "notifications.attention.reason.escalated":
    "Ningú no se n’ha ocupat en {minutes, plural, one {# minut} other {# minuts}}.",
};
