export default {
  "office.author.agent": "{name} (IA)",
  "office.starter.pending":
    "Um editor precisa concluir a criação do arquivo com base no modelo. Tente novamente em instantes.",
  "office.author.app": "{name} (app)",
  "office.author.delegated": "{person} via {app} (IA)",
  "office.covers.browser": "O serviço de capas precisa de um navegador Chromium (`pnpm covers`).",
  "office.covers.missing": "O serviço de capas está indisponível.",
  "office.covers.page": "O serviço de capas precisa da página de renderização compilada (`pnpm build:render`).",
  "office.covers.setup": "Defina WORKSPACE_COVERS_URL ou execute `pnpm covers` para ativar as capas dos arquivos.",
  "office.generate.audioName": "{name} (áudio)",
  "office.review.disabled":
    "Sua organização não oferece árvores de trabalho. Um administrador pode ativá-las em Recursos no console de administração.",
  "office.review.service":
    "O serviço de colaboração que mantém as árvores de trabalho dos documentos não está ativo neste servidor. Não é possível salvar as alterações do agente separadamente para revisão.",
  "office.review.staleDiscardedBody":
    "Uma árvore de trabalho não mesclada do agente foi descartada após {days, number} dias sem confirmação.",
  "office.review.staleDiscardedTitle": "Rascunho desatualizado do agente descartado",
  "office.review.staleReminderBody":
    "A árvore de trabalho de um agente está aguardando há mais de {days, number} dias. Ela foi comparada novamente com o documento mais recente.",
  "office.review.staleReminderTitle": "Rascunho do agente não mesclado aguarda revisão",
  "office.refusal.file": "Este arquivo não existe ou não foi compartilhado com você.",
  "office.refusal.worktree": "Esta árvore de trabalho não existe mais ou você não pode vê-la.",
  "office.refusal.worktreeHidden":
    "Somente quem pode editar este documento e seus revisores podem abrir a árvore de trabalho de um agente. Ela contém alterações que ninguém mesclou ainda.",
  "office.review.staleWaiting":
    "O rascunho de {agent} aguarda confirmação há {days, plural, one {# dia} other {# dias}}.",
  "office.review.staleConflict":
    "O rascunho de {agent} não corresponde mais ao documento. Outra pessoa alterou o mesmo trecho.",
  "office.review.staleDiscardRule":
    "Ele será descartado após {days, plural, one {# dia} other {# dias}} se ninguém o confirmar.",
  "office.review.staleDiscarded":
    "O rascunho de {agent} foi descartado porque ninguém o confirmou em {days, plural, one {# dia} other {# dias}}. O documento não mudou.",
  "office.review.openDraft": "Revisar rascunho",
};
