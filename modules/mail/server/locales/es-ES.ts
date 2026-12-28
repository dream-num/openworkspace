export default {
  "mail.ability.unsupported": "Este servicio de correo no admite esta función.",
  "mail.ability.offline": "El servidor de correo de tu organización no está configurado o no responde.",
  "mail.ability.noHosting": "Esta instalación no permite alojar un servidor de correo propio.",
  "mail.ability.retained": "Este buzón conservado es de solo lectura.",
  "mail.access.blocked": "El administrador de tu organización ha desactivado el acceso externo mediante {protocol}.",
  "mail.access.guidance":
    "Usa {protocol} con TLS (puerto {port}), tu dirección de correo completa y una contraseña de aplicación.",
  "mail.ai.enableAssistant": "Instala los modelos de IA y activa el asistente de IA de Correo.",
  "mail.ai.enableWriting": "Instala los modelos de IA y activa la ayuda de redacción en Correo.",
  "mail.gmail.sendAs": "Configura otras direcciones de envío en Gmail.",
  "mail.gmail.push": "Mientras Correo está abierto, consulta Gmail periódicamente sin usar Cloud Pub/Sub.",
  "mail.gmail.manageAccounts": "Gestiona las cuentas de Gmail en Google.",
  "mail.gmail.body":
    "Gmail no permite buscar solo en el cuerpo del mensaje. Usa «Contiene las palabras» para buscar en todo el mensaje.",
  "mail.imap.sharedMailboxes": "El espacio de trabajo no puede detectar buzones compartidos mediante IMAP.",
  "mail.imap.sendAs": "El servidor SMTP determina qué direcciones de envío puedes usar.",
  "mail.imap.threadHistory":
    "IMAP lee los mensajes de uno en uno y no puede comprobar si la conversación ya tiene una respuesta.",
  "mail.imap.push": "Este servidor no admite IMAP IDLE. Se comprueba periódicamente si hay mensajes nuevos.",
  "mail.imap.manageAccounts": "El administrador del servidor gestiona estas cuentas.",
  "mail.imap.drafts": "El servidor IMAP no tiene carpeta de borradores.",
  "mail.imap.labels": "IMAP organiza el correo en carpetas y no admite etiquetas.",
  "mail.imap.archive": "Para archivar se necesitan IMAP MOVE y una carpeta de archivo.",
  "mail.imap.trash": "Para eliminar se necesitan IMAP MOVE y una papelera.",
  "mail.imap.hasAttachment": "IMAP no permite filtrar mensajes según tengan o no archivos adjuntos.",
  "mail.imap.reconnect":
    "Selecciona «Añadir otro buzón» y luego «Otro correo (IMAP)» para volver a conectarte y comprobar las funciones del servidor.",
  "mail.microsoft.push":
    "Mientras Correo está abierto, busca mensajes nuevos periódicamente sin usar las notificaciones de Microsoft Graph.",
  "mail.microsoft.manageAccounts": "Gestiona los buzones y su uso compartido en Microsoft 365.",
  "mail.microsoft.labels":
    "Microsoft 365 usa carpetas y categorías. Aquí no se pueden usar las categorías como etiquetas.",
  "mail.accounts.application":
    "La organización no ha configurado su aplicación en {provider}. Un administrador puede hacerlo en Administración › Aplicaciones › Correo.",
  "mail.accounts.disabled": "El administrador de tu organización ha desactivado las cuentas de correo externas.",
  "mail.accounts.imap":
    "La organización aún no permite ningún servidor IMAP. Un administrador puede indicarlos en Administración › Aplicaciones › Correo.",
  "mail.accounts.providerDisabled": "La organización no permite conectar buzones aquí.",
  "mail.accounts.secrets": "Este servidor no almacena secretos cifrados.",
  "mail.delivery.gmail": "Gmail no informa de lo que ocurre con un mensaje después de aceptarlo.",
  "mail.delivery.imap": "SMTP solo confirma que el servidor aceptó el mensaje. No indica qué ocurrió después.",
  "mail.delivery.microsoft": "Microsoft Graph no informa de lo que ocurre con un mensaje después de aceptarlo.",
  "mail.delivery.missingRecord":
    "El espacio de trabajo no tiene registro de entrega de este mensaje. Se envió por otro medio o ha superado el plazo de conservación de los registros de la organización.",
  "mail.gateway.connected": "Conexión establecida con {host}:{port} ({security}).",
  "mail.gateway.disabled": "La pasarela de correo saliente está desactivada.",
  "mail.gateway.failed": "No se ha podido establecer una conexión SMTP con la puerta de enlace configurada.",
  "mail.gateway.host": "Indica el nombre de host de la pasarela de correo saliente.",
  "mail.gateway.hostedOnly": "Elige un dominio alojado en el servidor de correo de esta organización.",
  "mail.gateway.loopback": "Solo se permite SMTP sin cifrar con direcciones de bucle invertido en modo de prueba.",
  "mail.gateway.refused": "La puerta de enlace ha rechazado las credenciales SMTP configuradas.",
  "mail.gateway.signedIn": "Conexión e inicio de sesión en {host}:{port} ({security}) correctos.",
  "mail.import.disabled": "El administrador de tu organización ha desactivado la importación de correo personal.",
  "mail.import.notify.ended": "{actor} ha finalizado la migración de tu buzón.",
  "mail.import.notify.started": "{actor} ha empezado a copiar tu buzón.",
  "mail.outbound.problem.credentials": "La dirección del servidor de correo nativo no puede incluir credenciales.",
  "mail.outbound.problem.empty": "La dirección del servidor de correo nativo no puede estar vacía.",
  "mail.outbound.problem.local":
    "La prueba local solo escucha en este equipo. Usa 127.0.0.1, localhost o un socket unix://.",
  "mail.outbound.problem.noAnswer": "El servidor de correo nativo de la organización no responde: {detail}",
  "mail.outbound.problem.noServer":
    "La organización no tiene servidor de correo. Un administrador puede configurar el servicio nativo en Administración › Aplicaciones › Correo.",
  "mail.outbound.problem.notReady": "El servidor de correo nativo indica que aún no está listo.",
  "mail.outbound.problem.protocol": "El servidor de correo nativo admite unix://, HTTP o HTTPS.",
  "mail.outbound.problem.remote": "Usa HTTPS o un socket unix:// para otra máquina.",
  "mail.outbound.problem.socket":
    "La dirección unix:// debe indicar una ruta absoluta de socket como unix:///var/run/open-workspace-mail.sock.",
  "mail.outbound.problem.space": "La dirección del servidor de correo nativo no puede contener espacios.",
  "mail.outbound.problem.syntax": "La dirección del servidor de correo nativo no es válida.",
  "mail.outbound.problem.unset":
    "Falta la dirección del servidor de correo. Un administrador puede configurarla en Administración › Aplicaciones › Correo.",
  "mail.sync.arrival": "Tienes correo nuevo.",
  "mail.welcome.guide": "Leer la guía de inicio",
  "mail.welcome.hello": "Soy tu agente del espacio de trabajo.",
  "mail.welcome.invite": "Invitar a un compañero",
  "mail.welcome.people": "Buscar a tus compañeros",
  "mail.welcome.phone": "Abrir tu espacio de trabajo en el móvil",
  "mail.welcome.subject": "Te damos la bienvenida a Open Workspace",
  "mail.welcome.work":
    "Cuando el administrador conecte un modelo, abre Agente para leer un archivo que subas, organizar la semana o redactar una invitación para tu equipo.",
  "mail.refusal.notConnected": "No has conectado el buzón {address}.",
  "mail.refusal.gmailShared": "Gmail no muestra los buzones compartidos contigo. Escribe la dirección del buzón.",
  "mail.refusal.mailbox": "No tienes acceso al buzón {address}.",
  "mail.refusal.draft": "Este mensaje no es un borrador.",
  "mail.refusal.shared": "No hay ningún buzón compartido {address}.",
  "mail.refusal.noMailbox":
    "Esta persona aún no tiene buzón en el servidor de correo de la organización. Asígnale uno primero.",
};
