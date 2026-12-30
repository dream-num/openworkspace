export default {
  "models.learning.proposal.accept": "Принять",
  "models.learning.proposal.enable": "Принять и включить",
  "models.learning.proposal.decline": "Отклонить",
  "models.learning.proposal.weekly":
    "Предлагаемое время каждую неделю — {weekday}, 09:00 ({zone}). Перед включением можно изменить время. При принятии без включения сохранится неактивный черновик. При отказе процесс не создаётся.",
  "models.learning.proposal.weeklyTime": "Еженедельно · {weekday}, {time} ({zone}).",
  "models.learning.proposal.saveDraft": "Сохранить черновик",
  "models.learning.proposal.enableWeekly": "Запускать еженедельно",
  "models.learning.proposal.varying": "Время работы меняется. Сохраните черновик или выберите время перед включением.",
  "models.learning.proposal.manual":
    "Предпросмотр ничего не меняет. При каждом ручном запуске можно подать одну заявку и уведомить согласующих и получателей копии. Решения принимают люди.\n{paths}",
  "models.learning.proposal.preview": "Предпросмотр",
  "models.learning.proposal.saved": "Открыть сохранённый процесс",
  "models.learning.proposal.inactive": "Сохранено без включения. Проверьте шаги и расписание в приложении «Процессы».",
  "models.learning.proposal.active": "Процесс включён. Проверьте условие запуска и шаги в приложении «Процессы».",
  "models.learning.proposal.route": "Проверьте маршруты согласования по заявкам ({count})",
  "models.learning.proposal.pair":
    "Выберите навык с ручным запуском, расписание или оба варианта. Подтвердите каждый выбор.",
  "models.connect.key": "Поставщик отклонил ключ (401). Данные не сохранены. Проверьте ключ API и повторите попытку.",
  "models.connect.denied":
    "Поставщик отказал в доступе (403). Данные не сохранены. Проверьте, даёт ли ключ доступ к модели.",
  "models.connect.limit":
    "Поставщик ограничивает частоту запросов (429). Данные не сохранены. Повторите попытку позже.",
  "models.connect.status":
    "Поставщик вернул код HTTP {status}. Данные не сохранены. Проверьте адрес API и права доступа к модели.",
  "models.connect.failed":
    "Не удалось проверить подключение к модели. Данные не сохранены. Проверьте адрес API и сетевое подключение, затем повторите попытку.",
  "models.connect.noChat":
    "У поставщика {provider} нет доступных моделей для чата. Данные не сохранены. Выберите другого поставщика или добавьте подключение вручную.",
  "models.connect.noAnswer":
    "Модель {model} вернула пустой ответ. Данные не сохранены. Попробуйте другого поставщика или добавьте подключение вручную.",
  "models.feature.allOff": "Все варианты использования {name} отключены.",
  "models.feature.changed": "Рекомендации изменились. Ещё раз проверьте доступные функции ИИ.",
  "models.feature.noModel":
    "Для функции «{name}» не выбрана подходящая модель. Администратор может выбрать её в разделе «Администрирование › Приложения › Модели и политики ИИ › Функции».",
  "models.feature.off":
    "Функция «{name}» отключена для вашей организации. Администратор может включить её в разделе «Администрирование › Приложения › Модели и политики ИИ › Функции».",
  "models.feature.queues":
    "Этот сервер не обрабатывает очереди (WORKSPACE_WORKER отключён), из которых вызываются модели.",
  "models.feature.withheld":
    "В этой установке нет функции «{name}». Администраторы могут включить её, удалив {id} из {setting}.",
  "models.learning.erasure.notify.body":
    "Участник запросил удаление своих данных обучения. Затронуто экспортированных версий: {count, number} ({releases}). В будущих версиях этих данных не будет. Внешние модели, обученные на них, нужно обучить заново.",
  "models.learning.erasure.notify.title": "Удаление данных обучения затрагивает экспортированные версии наборов данных",
  "models.learning.proposal.flow.body":
    "Задача «{label}» выполнялась еженедельно в один и тот же день ({weekday}). Недель подряд: {count, number}. Проверьте и примите предложение в разделе «Ваши данные обучения», чтобы создать черновик процесса с расписанием.",
  "models.learning.proposal.flow.friday": "пятница",
  "models.learning.proposal.flow.monday": "понедельник",
  "models.learning.proposal.flow.saturday": "суббота",
  "models.learning.proposal.flow.sunday": "воскресенье",
  "models.learning.proposal.flow.thursday": "четверг",
  "models.learning.proposal.flow.title":
    "Вы собираете «{label}» каждую неделю в один и тот же день ({weekday}). Создать процесс?",
  "models.learning.proposal.flow.tuesday": "вторник",
  "models.learning.proposal.flow.wednesday": "среда",
  "models.member.denied": "Личная модель недоступна. Проверьте правила организации или заново откройте настройки.",
  "models.member.failed": "Не удалось проверить личную модель или подключиться к ней. Проверьте ключ и модель.",
  "models.provider.degraded.body":
    "Поставщики моделей для {use} сейчас недоступны. Обычные правила продолжают действовать без моделей ИИ.",
  "models.provider.degraded.title": "Модель ИИ недоступна. Действуют только правила",
  "models.provider.limited.body":
    "Поставщик ограничил частоту запросов к моделям для {use} (429). Повторите попытку позже. Автоматизация на основе правил продолжает работать.",
  "models.provider.limited.title": "Запросы к модели ИИ временно ограничены",
  "models.release.guardrail.breach.body":
    "Из-за нарушения ограничения по процессам или вниманию развёртывание в отделе отменено за один шаг. Подробности доступны в истории выпусков ИИ.",
  "models.release.guardrail.breach.title": "P0: автоматический откат версии ИИ {release}",
  "models.refusal.choice": "Модель {model} больше нельзя выбрать. Выберите другую.",
  "models.refusal.evaluateFirst": "Оцените эту модель, прежде чем продвигать её.",
  "models.refusal.tidy":
    "В вашей организации обработка надиктованного текста не включена ни для одного голосового ввода.",
  "models.learning.proposal.open": "Открыть ваши данные обучения",
  "models.learning.erasure.open": "Открыть данные обучения",
  "models.release.open": "Открыть версии ИИ",
  "models.provider.open": "Открыть подключения ИИ",
  "models.release.guardrail.breach.share":
    "{measure, select, firstPassYield {Доля успеха с первого раза} overdueShare {Доля просрочек} discardRate {Доля отклонений} cardConfirmRate {Доля подтверждений карточек} escalationRate {Доля эскалаций P0} detailOpenRate {Доля открытий подробностей} badFeedbackRate {Доля оценок «Плохо»} other {{measure}}}{scope, select, process { · {process}} other {}}: {value, number, ::percent .#} (предел {limit, number, ::percent .#})",
  "models.release.guardrail.breach.number":
    "{measure, select, cycleTime {Длительность цикла в минутах} costPerCase {Стоимость случая в USD} satisfaction {Оценка удовлетворённости} throughput {Случаев на человека в неделю} p0Alerts {Оповещений P0 на человека в день} timeToDecision {Время принятия решения в минутах} other {{measure}}}{scope, select, process { · {process}} other {}}: {value, number} (предел {limit, number})",
  "models.refusal.replayBudget":
    "Этот повторный прогон обойдётся примерно в {cost}, а в бюджете прогонов на этот месяц осталось {left}. Администратор может увеличить бюджет.",
};
