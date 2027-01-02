export default {
  "models.learning.proposal.accept": "Aceptar",
  "models.learning.proposal.enable": "Aceptar y activar",
  "models.learning.proposal.decline": "Rechazar",
  "models.learning.proposal.weekly":
    "Sugerimos ejecutarlo cada {weekday} a las 09:00 ({zone}). Puedes cambiar la hora en tus propuestas de trabajo antes de activarlo. «Aceptar y activar» usa la hora elegida. «Aceptar» guarda un borrador inactivo para más adelante en Flujos de trabajo. «Rechazar» no crea ningún flujo.",
  "models.learning.proposal.weeklyTime": "Cada {weekday} a las {time} ({zone}).",
  "models.learning.proposal.saveDraft": "Guardar borrador",
  "models.learning.proposal.enableWeekly": "Activar cada semana",
  "models.learning.proposal.varying": "El horario varía. Guarda un borrador ahora o elige una hora antes de activarlo.",
  "models.learning.proposal.manual":
    "La vista previa no modifica nada. Cada ejecución manual puede presentar una solicitud y avisar a revisores y destinatarios en copia. Las personas deciden.\n{paths}",
  "models.learning.proposal.preview": "Vista previa",
  "models.learning.proposal.saved": "Abrir flujo guardado",
  "models.learning.proposal.inactive": "Guardado sin activar. Revisa los pasos y el horario en Flujos de trabajo.",
  "models.learning.proposal.active": "Flujo activado. Revisa el activador y los pasos en Flujos de trabajo.",
  "models.learning.proposal.route": "Revisa las rutas de aprobación aprendidas de {count} solicitudes",
  "models.learning.proposal.pair":
    "Elige una habilidad manual, un horario o ambos. Cada opción requiere tu aprobación.",
  "models.connect.key":
    "El proveedor ha rechazado la clave (401). No se ha guardado nada. Comprueba la clave de API y vuelve a intentarlo.",
  "models.connect.denied":
    "El proveedor ha denegado el acceso (403). No se ha guardado nada. Comprueba si la clave permite usar este modelo.",
  "models.connect.limit":
    "El proveedor limita la frecuencia de las solicitudes (429). No se ha guardado nada. Vuelve a intentarlo más tarde.",
  "models.connect.status":
    "El proveedor ha devuelto el código HTTP {status}. No se ha guardado nada. Comprueba la dirección de la API y el acceso al modelo.",
  "models.connect.failed":
    "No se ha podido verificar la conexión al modelo. No se ha guardado nada. Comprueba la dirección de la API y la red y vuelve a intentarlo.",
  "models.connect.noChat":
    "{provider} no ofrece ningún modelo de chat. No se ha guardado nada. Elige otro proveedor o añade la conexión manualmente.",
  "models.connect.noAnswer":
    "{model} ha devuelto una respuesta vacía. No se ha guardado nada. Prueba con otro proveedor o añade la conexión manualmente.",
  "models.feature.allOff": "Todos los usos de {name} están desactivados.",
  "models.feature.changed": "Las recomendaciones han cambiado. Revisa de nuevo las funciones de IA disponibles.",
  "models.feature.noModel":
    "No se ha elegido un modelo compatible con {name}. Un administrador puede elegirlo en Administración › Aplicaciones › Modelos y políticas de IA › Funciones.",
  "models.feature.off":
    "{name} está desactivado en tu organización. Un administrador puede activarlo en Administración › Aplicaciones › Modelos y políticas de IA › Funciones.",
  "models.feature.queues":
    "Este servidor no procesa las colas (WORKSPACE_WORKER está desactivado). Los modelos se invocan desde esas colas.",
  "models.feature.withheld":
    "Este despliegue no ofrece {name}. Sus administradores pueden ofrecerlo quitando {id} de {setting}.",
  "models.learning.erasure.notify.body":
    "Una persona ha solicitado borrar los datos de aprendizaje incluidos en {count, plural, one {# versión exportada} other {# versiones exportadas}} ({releases}). Las próximas versiones los excluirán; es necesario volver a entrenar los modelos externos que los usaron.",
  "models.learning.erasure.notify.title":
    "La eliminación de datos de aprendizaje afecta a las versiones exportadas de conjuntos de datos",
  "models.learning.proposal.flow.body":
    "Has ejecutado «{label}» cada {weekday} durante {count, number} semanas seguidas. Revisa y acepta la propuesta en «Tus datos de aprendizaje» para crear el borrador de un flujo programado.",
  "models.learning.proposal.flow.friday": "viernes",
  "models.learning.proposal.flow.monday": "lunes",
  "models.learning.proposal.flow.saturday": "sábado",
  "models.learning.proposal.flow.sunday": "domingo",
  "models.learning.proposal.flow.thursday": "jueves",
  "models.learning.proposal.flow.title": "Preparas «{label}» cada {weekday}. ¿Quieres crear un flujo?",
  "models.learning.proposal.flow.tuesday": "martes",
  "models.learning.proposal.flow.wednesday": "miércoles",
  "models.member.denied":
    "No se puede acceder al modelo personal. Revisa la política de tu organización o vuelve a abrir Configuración.",
  "models.member.failed":
    "No se ha podido verificar el modelo personal o conectar con él. Comprueba la clave y el modelo.",
  "models.provider.degraded.body":
    "Los proveedores de modelos para {use} no están disponibles en este momento. Las reglas habituales siguen ejecutándose sin modelos de IA.",
  "models.provider.degraded.title": "Modelo de IA no disponible. Solo se aplican las reglas",
  "models.provider.limited.body":
    "El proveedor limita las solicitudes a los modelos de {use} (429). Vuelve a intentarlo más tarde. Las automatizaciones basadas en reglas siguen funcionando.",
  "models.provider.limited.title": "Límite temporal de solicitudes al modelo de IA",
  "models.release.guardrail.breach.body":
    "Se ha superado un límite de proceso o atención y se ha revertido todo el despliegue del departamento. Consulta el historial de versiones de IA para ver los detalles.",
  "models.release.guardrail.breach.title": "P0: Se ha revertido automáticamente la versión de IA {release}",
  "models.refusal.choice": "Ya no puedes elegir {model}. Elige otro modelo.",
  "models.refusal.evaluateFirst": "Evalúa este modelo antes de promoverlo.",
  "models.refusal.tidy": "Tu organización no tiene activado el pulido del texto dictado en ninguna entrada de voz.",
  "models.learning.proposal.open": "Abrir tus datos de aprendizaje",
  "models.learning.erasure.open": "Abrir los datos de aprendizaje",
  "models.release.open": "Abrir las versiones de IA",
  "models.provider.open": "Abrir las conexiones de IA",
  "models.release.guardrail.breach.share":
    "{measure, select, firstPassYield {Tasa de éxito al primer intento} overdueShare {Proporción de retrasos} discardRate {Tasa de descarte} cardConfirmRate {Tasa de confirmación de tarjetas} escalationRate {Tasa de escalado P0} detailOpenRate {Tasa de apertura de detalles} badFeedbackRate {Porcentaje de «Malo»} other {{measure}}}{scope, select, process { · {process}} other {}}: {value, number, ::percent .#} (límite {limit, number, ::percent .#})",
  "models.release.guardrail.breach.number":
    "{measure, select, cycleTime {Duración del ciclo en minutos} costPerCase {Coste por caso en USD} satisfaction {Puntuación de satisfacción} throughput {Casos por persona y semana} p0Alerts {Alertas P0 por persona y día} timeToDecision {Tiempo hasta la decisión en minutos} other {{measure}}}{scope, select, process { · {process}} other {}}: {value, number} (límite {limit, number})",
  "models.refusal.replayBudget":
    "Esta reproducción costaría aproximadamente {cost}, y quedan {left} del presupuesto de reproducciones de este mes. Un administrador puede aumentarlo.",
};
