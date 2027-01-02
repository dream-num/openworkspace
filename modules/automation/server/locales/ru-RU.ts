export default {
  "automation.breaker.openedBody":
    "Сработала защита подключения {connection}. Ошибок подряд: {failures, number}. Выполнение затронутых потоков приостановлено до восстановления подключения. Внешний контакт (только вручную): {contact}.",
  "automation.breaker.openedNoContact":
    "Сработала защита подключения {connection}. Ошибок подряд: {failures, number}. Выполнение затронутых потоков приостановлено до восстановления подключения.",
  "automation.breaker.openedTitle": "Сработала защита внешнего подключения ({connection})",
  "automation.connector.poisoningAcknowledged":
    "Отмеченный инструмент MCP одобрен после подтверждения риска ({connector})",
  "automation.connector.poisoningAcknowledgedBody":
    "Администратор подтвердил признаки внедрения инструкций ({rules}) и разрешил использовать {tools} в {connector}.",
  "automation.connector.poisoningDetected": "Обнаружен риск внедрения инструкций в инструменте MCP ({connector})",
  "automation.connector.poisoningDetectedBody":
    "Из-за признаков внедрения инструкций ({rules}) использование инструментов {tools} в {connector} приостановлено до проверки.",
  "automation.datasync.schemadrift": "Поток приостановлен из-за изменения схемы",
  "automation.datasync.schemadriftBody":
    "Поток «{flow}» приостановлен из-за изменения схемы источника. Перед возобновлением проверьте и подтвердите новую схему.",
  "automation.notify.announcement": "Объявление организации ожидает вашей проверки",
  "automation.notify.answerKept": "Личный ответ от {app}",
  "automation.notify.answerKeptBody":
    "Возможно, не у всех участников беседы есть доступ к ответу, поэтому он сохранён на странице задачи.",
  "automation.notify.review": "Личный поток ожидает вашей проверки",
  "automation.review.announcement":
    "Опубликовать от имени {service} в пространстве «{space}» ({id}) для {count, plural, one {# текущего участника} few {# текущих участников} many {# текущих участников} other {# текущего участника}}?",
  "flows.missingEvent": "Событие {event} здесь не публикуется.",
  "flows.missingStep": "Здесь {step} не установлен или недоступен для потоков.",
  "flows.restart":
    "Время входа истекло или данные входа не читаются. Повторите вход в разделе «Настройки › Подключения».",
  "flows.timeout": "Время входа истекло. Войдите снова.",
  "flows.untitled": "Поток без названия",
  "automation.refusal.privateOnly":
    "Ваша организация разрешает потокам и агентам использовать только сервисы на собственных машинах, и {name} к ним не относится.",
  "automation.refusal.region": "В {name} ничего не отправлено. {reason}",
  "automation.refusal.ownServers": "Ваша организация не разрешает добавлять или изменять собственные серверы MCP.",
  "automation.refusal.webhooksDepartment": "Входящие вебхуки отключены для этого отдела.",
  "automation.refusal.webhooksOrganization": "Входящие вебхуки отключены для вашей организации.",
  "automation.refusal.webhooksFix":
    "Попросите администратора включить входящие вебхуки для вашей организации или отдела.",
  "automation.refusal.privateData":
    "В {name} ничего не отправлено. Ваша организация хранит эти данные на собственных серверах: {kinds}.",
  "automation.data.kind":
    "{kind, select, messages {сообщения} documents {документы} recordings {записи} typed {тексты, введённые для ассистента} files {файлы} other {{kind}}}",
  "automation.refusal.personalWriteForbidden":
    "Ваша организация не разрешает личным подключениям запись за пределами рабочего пространства. Через «{name}» ничего не отправлено.",
  "automation.refusal.personalWriteApproval":
    "Отправка данных за пределы рабочего пространства через «{name}» каждый раз требует вашего одобрения.",
  "automation.refusal.personalWriteEnded":
    "Через «{name}» ничего не отправлено. Запрос на одобрение отклонён или больше не открыт.",
  "automation.request.personalWrite.title": "Отправить данные через «{name}»?",
  "automation.request.personalWrite.message":
    "Ваше личное подключение «{name}» отправит данные за пределы рабочего пространства, по адресу {address}.",
};
