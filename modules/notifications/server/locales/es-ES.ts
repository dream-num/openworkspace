export default {
  "notifications.digest.account":
    "{count, plural, one {Se ha recopilado # elemento informativo o contraído} other {Se han recopilado # elementos informativos o contraídos}}.",
  "notifications.notice.delivery.upgrade":
    "El envío se detuvo durante una actualización porque no se pudo verificar la lista original de destinatarios. Comprueba quién ya ha recibido el aviso antes de volver a enviarlo.",
  "notifications.notice.delivery.audience": "Los destinatarios han cambiado. Vuelve a revisar el aviso.",
  "notifications.notice.delivery.author": "El autor ya no tiene permiso para enviar avisos.",
  "notifications.notice.delivery.cancelled": "Se canceló el envío.",
  "notifications.notice.delivery.stopped":
    "Envío detenido. Revisa los permisos y el aviso antes de volver a intentarlo.",
  "notifications.request.fileReview": "{who} te ha pedido que apruebes «{name}» (versión {version})",
  "notifications.request.review": "{who} ha solicitado una revisión de «{name}»",
  "notifications.attention.custom": "{text}",
  "notifications.attention.handover.title": "Transferido: {title}",
  "notifications.call.missed": "Llamada perdida de {actor}",
  "notifications.call.missedAt": "{time}",
  "notifications.call.ringing": "{actor} te está llamando",
  "notifications.chat.title":
    "{reason, select, direct {{actor} te ha enviado un mensaje} mention {{actor} te ha mencionado en Chat} thread {{actor} ha respondido en un hilo que sigues} other {{actor} ha publicado un mensaje}}",
  "notifications.chat.unnamed":
    "{reason, select, direct {Nuevo mensaje directo} mention {Te han mencionado en Chat} thread {Nueva respuesta en un hilo que sigues} other {Nuevo mensaje en Chat}}",
  "notifications.commentAdded": "{actor} ha añadido un comentario a un archivo que sigues",
  "notifications.commentReply": "{actor} ha respondido a tu comentario",
  "notifications.delegateNeedsAccess": "Elige a un compañero con permiso para gestionar este elemento.",
  "notifications.digest.body": "{summary}",
  "notifications.digest.title": "Resumen de asuntos pendientes ({count})",
  "notifications.documentEdited": "{actor} ha editado un archivo que sigues",
  "notifications.fileShared": "{actor} ha compartido un archivo o una carpeta contigo",
  "notifications.labelCount": "{label} ({count, number})",
  "notifications.mail.footer":
    "Recibes este correo según la configuración del espacio de trabajo. Puedes cambiar tus preferencias en Notificaciones.",
  "notifications.mail.open": "Abrir: {link}",
  "notifications.mention.hidden":
    "Aún no puedes abrir el contenido donde se te menciona. Pide a {actor} que lo comparta contigo.",
  "notifications.mention.title":
    "{where, select, comment {{actor} te ha mencionado en un comentario} message {{actor} te ha mencionado en un mensaje} todo {{actor} te ha mencionado en una tarea} other {{actor} te ha mencionado}}",
  "notifications.notice.body": "{text}",
  "notifications.notice.title": "{organization}: {title}",
  "notifications.outbound.problem.address":
    "Falta la dirección del remitente. Verifica un dominio de la organización o configura el remitente.",
  "notifications.outbound.problem.host": "No se ha configurado el host del relay SMTP.",
  "notifications.outbound.problem.notReady": "El servidor de correo de la organización no está listo.",
  "notifications.outbound.problem.off":
    "No se ha elegido cómo enviar. Elige el servidor de correo de tu organización o un relay SMTP.",
  "notifications.outbound.problem.password": "No se ha configurado la contraseña del relay SMTP.",
  "notifications.outbound.problem.tls": "Sin TLS solo se admite un relay local. Elige STARTTLS o TLS.",
  "notifications.outbound.problem.unavailable":
    "Ninguna aplicación ofrece todavía un servidor de correo propio para el espacio de trabajo. Elige un relay SMTP.",
  "notifications.outbound.test.subject": "Mensaje de prueba de {organization}",
  "notifications.outbound.test.text":
    "Este mensaje comprueba cómo envía su correo el espacio de trabajo de {organization}. Se ha enviado desde {from} {route, select, server {a través del servidor de correo de la organización} other {a través del relay SMTP {host}}}.\n\nSi lo has recibido, las invitaciones, los correos de notificación y los avisos del espacio de trabajo llegarán del mismo modo. No tienes que hacer nada más.",
  "notifications.request.about": "{text}",
  "notifications.request.asked":
    "{kind, select, confirmation {{who} te pide que confirmes una acción} access {{named, select, yes {{who} solicita acceso a {name}} other {{who} solicita acceso a un archivo}}} grant {{who} te solicita un permiso} exception {{who} solicita una excepción a una regla} other {{who} te pide que tomes una decisión}}",
  "notifications.request.ended":
    "{state, select, approved {{kind, select, access {{named, select, yes {Ya tienes acceso a {name}} other {Se ha aprobado tu solicitud de acceso}}} other {Se ha aprobado tu solicitud}}} declined {Se ha rechazado tu solicitud} lapsed {Tu solicitud ha caducado porque nadie tomó una decisión a tiempo} cancelled {Se ha retirado tu solicitud} other {Tu solicitud ha finalizado}}",
  "notifications.request.reason": "Motivo: {text}",
  "notifications.someone": "Alguien",
  "notifications.test.body": "Enviada a las {time}. Si ves esta notificación, tu dispositivo ya está configurado.",
  "notifications.test.title": "Notificación de prueba",
  "notifications.time.origin": "{time} ({origin})",
  "notifications.unavailable": "Los detalles de la notificación no están disponibles.",
  "notifications.attention.reason.delegated": "Sustituyes a una persona que está ausente.",
  "notifications.attention.reason.delegatedWith": "Sustituyes a una persona que está ausente. {reason}",
  "notifications.attention.reason.handedOver": "Transferido por {person}.",
  "notifications.attention.reason.handedOverNote": "Transferido por {person}: {note}",
  "notifications.attention.reason.escalated":
    "Nadie se ha ocupado de esto en {minutes, plural, one {# minuto} other {# minutos}}.",
};
