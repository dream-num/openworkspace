export default {
  "automation.breaker.openedBody":
    "La protección de {connection} se ha activado tras {failures, number} fallos consecutivos. Las ejecuciones afectadas quedan en espera hasta que se restablezca la conexión. Contacto externo (solo manual): {contact}.",
  "automation.breaker.openedNoContact":
    "La protección de {connection} se ha activado tras {failures, number} fallos consecutivos. Las ejecuciones afectadas quedan en espera hasta que se restablezca la conexión.",
  "automation.breaker.openedTitle": "Se ha activado el interruptor de protección de la conexión externa ({connection})",
  "automation.connector.poisoningAcknowledged":
    "Herramienta MCP marcada y aprobada tras aceptar el riesgo ({connector})",
  "automation.connector.poisoningAcknowledgedBody":
    "Un administrador ha reconocido los indicios de inyección de instrucciones ({rules}) y ha permitido usar {tools} en {connector}.",
  "automation.connector.poisoningDetected":
    "Herramienta MCP marcada por riesgo de inyección de instrucciones ({connector})",
  "automation.connector.poisoningDetectedBody":
    "Se han detectado patrones de inyección de instrucciones ({rules}). Se ha suspendido el uso de {tools} en {connector} hasta que se revisen.",
  "automation.datasync.schemadrift": "Flujo en pausa por un cambio de esquema",
  "automation.datasync.schemadriftBody":
    "Se ha pausado «{flow}» porque ha cambiado el esquema de origen. Revisa y confirma el nuevo esquema antes de continuar.",
  "automation.notify.announcement": "Hay un anuncio de tu organización pendiente de tu revisión",
  "automation.notify.answerKept": "{app} te ha respondido en privado",
  "automation.notify.answerKeptBody":
    "Es posible que alguien de la conversación no pueda ver esta respuesta, así que se ha guardado en la página de la tarea.",
  "automation.notify.review": "Tu flujo personal está pendiente de revisión",
  "automation.review.announcement":
    "¿Publicar como {service} en {space} ({id}) para {count, plural, one {# miembro actual} other {# miembros actuales}}?",
  "flows.missingEvent": "El evento {event} no se publica aquí.",
  "flows.missingStep": "{step} no está instalado o no está disponible para los flujos aquí.",
  "flows.restart": "La sesión ha caducado o no se puede leer. Vuelve a iniciarla en Configuración › Conexiones.",
  "flows.timeout": "Se ha agotado el tiempo de espera. Vuelve a iniciar sesión.",
  "flows.untitled": "Flujo sin título",
  "automation.refusal.privateOnly":
    "Tu organización solo permite que los flujos y los agentes usen servicios de sus propias máquinas, y {name} no es uno de ellos.",
  "automation.refusal.region": "No se envió nada a {name}. {reason}",
  "automation.refusal.ownServers": "Tu organización no permite añadir ni cambiar servidores MCP propios.",
  "automation.refusal.webhooksDepartment": "Los webhooks entrantes están desactivados para este departamento.",
  "automation.refusal.webhooksOrganization": "Los webhooks entrantes están desactivados para tu organización.",
  "automation.refusal.webhooksFix":
    "Pide a un administrador que active los webhooks entrantes para tu organización o departamento.",
  "automation.refusal.privateData":
    "No se envió nada a {name}. Tu organización conserva estos datos en sus propios servidores: {kinds}.",
  "automation.data.kind":
    "{kind, select, messages {mensajes} documents {documentos} recordings {grabaciones} typed {textos escritos a un asistente} files {archivos} other {{kind}}}",
  "automation.refusal.personalWriteForbidden":
    "Tu organización no permite que las conexiones personales escriban fuera del espacio de trabajo. No se envió nada mediante «{name}».",
  "automation.refusal.personalWriteApproval":
    "Enviar datos fuera del espacio de trabajo mediante «{name}» requiere tu aprobación cada vez.",
  "automation.refusal.personalWriteEnded":
    "No se envió nada mediante «{name}». La solicitud de aprobación se rechazó o ya no está abierta.",
  "automation.request.personalWrite.title": "¿Enviar datos mediante «{name}»?",
  "automation.request.personalWrite.message":
    "Tu conexión personal «{name}» enviaría datos fuera del espacio de trabajo, a {address}.",
};
