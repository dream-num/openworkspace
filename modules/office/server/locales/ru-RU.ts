export default {
  "office.author.agent": "{name} (ИИ)",
  "office.starter.pending": "Редактор должен завершить создание файла из шаблона. Повторите попытку чуть позже.",
  "office.author.app": "{name} (приложение)",
  "office.author.delegated": "{person} через {app} (ИИ)",
  "office.covers.browser": "Для службы обложек нужен браузер Chromium (`pnpm covers`).",
  "office.covers.missing": "Служба обложек недоступна.",
  "office.covers.page": "Для службы обложек нужна собранная страница рендеринга (`pnpm build:render`).",
  "office.covers.setup": "Чтобы включить обложки файлов, задайте WORKSPACE_COVERS_URL или выполните `pnpm covers`.",
  "office.generate.audioName": "{name} (аудио)",
  "office.review.disabled":
    "В вашей организации недоступны рабочие деревья. Администратор может включить их в разделе «Функции» консоли администратора.",
  "office.review.service":
    "На этом сервере не запущена служба совместной работы, которая хранит рабочие деревья документов. Изменения агента нельзя сохранить отдельно для проверки.",
  "office.review.staleDiscardedBody":
    "Необъединённое рабочее дерево агента удалено, так как подтверждение не поступало {days, plural, one {# день} few {# дня} many {# дней} other {# дня}}.",
  "office.review.staleDiscardedTitle": "Устаревший черновик агента удалён",
  "office.review.staleReminderBody":
    "Рабочее дерево агента ожидает проверки уже более {days, plural, one {# дня} few {# дней} many {# дней} other {# дня}}. Его повторно проверили на совместимость с последней версией документа.",
  "office.review.staleReminderTitle": "Черновик агента ожидает проверки перед объединением",
  "office.refusal.file": "Такого файла нет, или у вас нет к нему доступа.",
  "office.refusal.worktree": "Этого рабочего дерева больше нет, или у вас нет к нему доступа.",
  "office.refusal.worktreeHidden":
    "Рабочее дерево агента могут открывать только редакторы этого документа и его рецензенты. В нём хранятся изменения, которые ещё не объединили.",
  "office.review.staleWaiting":
    "Черновик ({agent}) ожидает подтверждения {days, plural, one {# день} few {# дня} many {# дней} other {# дня}}.",
  "office.review.staleConflict":
    "Черновик ({agent}) больше не соответствует документу. Кто-то другой изменил тот же фрагмент.",
  "office.review.staleDiscardRule":
    "Если его никто не подтвердит, он будет удалён через {days, plural, one {# день} few {# дня} many {# дней} other {# дня}}.",
  "office.review.staleDiscarded":
    "Черновик ({agent}) удалён, потому что его никто не подтвердил в течение {days, plural, one {# дня} few {# дней} many {# дней} other {# дня}}. Документ не изменился.",
  "office.review.openDraft": "Проверить черновик",
};
