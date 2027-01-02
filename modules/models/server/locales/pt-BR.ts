export default {
  "models.learning.proposal.accept": "Aceitar",
  "models.learning.proposal.enable": "Aceitar e ativar",
  "models.learning.proposal.decline": "Recusar",
  "models.learning.proposal.weekly":
    "Sugerimos executar semanalmente ({weekday}) às 09:00 ({zone}). Você pode alterar o horário nas propostas de trabalho antes de ativar. “Aceitar e ativar” usa o horário escolhido. “Aceitar” salva um rascunho inativo em Fluxos de trabalho. “Recusar” não cria nenhum fluxo.",
  "models.learning.proposal.weeklyTime": "Toda semana · {weekday}, {time} ({zone}).",
  "models.learning.proposal.saveDraft": "Salvar rascunho",
  "models.learning.proposal.enableWeekly": "Ativar semanalmente",
  "models.learning.proposal.varying": "Os horários variam. Salve um rascunho ou escolha um horário antes de ativar.",
  "models.learning.proposal.manual":
    "A prévia não altera nada. Cada execução manual pode enviar uma solicitação e notificar aprovadores e destinatários em cópia. Quem decide são as pessoas.\n{paths}",
  "models.learning.proposal.preview": "Prévia",
  "models.learning.proposal.saved": "Abrir fluxo salvo",
  "models.learning.proposal.inactive": "Salvo sem ativação. Confira as etapas e a programação em Fluxos de trabalho.",
  "models.learning.proposal.active": "Fluxo ativado. Confira o gatilho e as etapas em Fluxos de trabalho.",
  "models.learning.proposal.route": "Revise os caminhos de aprovação aprendidos em {count} solicitações",
  "models.learning.proposal.pair": "Escolha uma habilidade manual, um agendamento ou ambos. Confirme cada opção.",
  "models.connect.key": "O provedor recusou a chave (401). Nada foi salvo. Confira a chave de API e tente novamente.",
  "models.connect.denied": "O provedor negou o acesso (403). Nada foi salvo. Confira se a chave permite usar o modelo.",
  "models.connect.limit":
    "O provedor está limitando a frequência das solicitações (429). Nada foi salvo. Tente novamente mais tarde.",
  "models.connect.status":
    "O provedor retornou o código HTTP {status}. Nada foi salvo. Confira o endereço da API e o acesso ao modelo.",
  "models.connect.failed":
    "Não foi possível verificar a conexão com o modelo. Nada foi salvo. Confira o endereço da API e a rede e tente novamente.",
  "models.connect.noChat":
    "{provider} não oferece modelos de chat. Nada foi salvo. Escolha outro provedor ou adicione a conexão manualmente.",
  "models.connect.noAnswer":
    "{model} retornou uma resposta vazia. Nada foi salvo. Tente outro provedor ou adicione a conexão manualmente.",
  "models.feature.allOff": "Todos os usos de {name} estão desativados.",
  "models.feature.changed": "As recomendações mudaram. Revise os recursos de IA disponíveis.",
  "models.feature.noModel":
    "Nenhum modelo compatível com {name} foi selecionado. Um administrador pode escolher um em Administração › Apps › Modelos e políticas de IA › Recursos.",
  "models.feature.off":
    "O recurso {name} está desativado na sua organização. Um administrador pode ativá-lo em Administração › Apps › Modelos e políticas de IA › Recursos.",
  "models.feature.queues":
    "Este servidor não processa as filas (WORKSPACE_WORKER está desativado). As chamadas aos modelos partem das filas.",
  "models.feature.withheld":
    "Esta implantação não oferece {name}. Os administradores podem disponibilizar o recurso removendo {id} de {setting}.",
  "models.learning.erasure.notify.body":
    "Um colaborador solicitou a exclusão dos dados de aprendizado incluídos em {count, plural, one {# versão exportada} other {# versões exportadas}} ({releases}). As próximas versões excluirão esses dados; modelos treinados externamente precisam ser retreinados.",
  "models.learning.erasure.notify.title":
    "A exclusão de dados de aprendizado afeta versões exportadas dos conjuntos de dados",
  "models.learning.proposal.flow.body":
    "Você executou “{label}” por {count, number} semanas consecutivas no mesmo dia ({weekday}). Revise e aceite a proposta em “Seus dados de aprendizado” para criar o rascunho de um fluxo agendado.",
  "models.learning.proposal.flow.friday": "sexta-feira",
  "models.learning.proposal.flow.monday": "segunda-feira",
  "models.learning.proposal.flow.saturday": "sábado",
  "models.learning.proposal.flow.sunday": "domingo",
  "models.learning.proposal.flow.thursday": "quinta-feira",
  "models.learning.proposal.flow.title": "Você prepara “{label}” toda semana ({weekday}). Criar um fluxo?",
  "models.learning.proposal.flow.tuesday": "terça-feira",
  "models.learning.proposal.flow.wednesday": "quarta-feira",
  "models.member.denied":
    "O acesso ao modelo pessoal está indisponível. Confira a política da organização ou reabra as configurações.",
  "models.member.failed": "Não foi possível verificar ou acessar o modelo pessoal. Confira a chave e o modelo.",
  "models.provider.degraded.body":
    "Os provedores de modelos para {use} estão temporariamente indisponíveis. As regras de rotina continuam em execução sem modelos de IA.",
  "models.provider.degraded.title": "Modelo de IA indisponível. Apenas as regras estão ativas",
  "models.provider.limited.body":
    "O provedor está limitando as solicitações aos modelos usados em {use} (429). Tente novamente mais tarde. As automações baseadas em regras continuam funcionando.",
  "models.provider.limited.title": "Limite temporário de solicitações ao modelo de IA",
  "models.release.guardrail.breach.body":
    "Um limite de processo ou atenção foi ultrapassado e toda a implantação do departamento foi revertida de uma só vez. Veja os detalhes no histórico de versões de IA.",
  "models.release.guardrail.breach.title": "P0: a versão de IA {release} foi revertida automaticamente",
  "models.refusal.choice": "Você não pode mais escolher {model}. Selecione outro modelo.",
  "models.refusal.evaluateFirst": "Avalie este modelo antes de promovê-lo.",
  "models.refusal.tidy": "Sua organização não ativou o ajuste do texto ditado para nenhuma entrada de voz.",
  "models.learning.proposal.open": "Abrir seus dados de aprendizado",
  "models.learning.erasure.open": "Abrir os dados de aprendizado",
  "models.release.open": "Abrir as versões de IA",
  "models.provider.open": "Abrir as conexões de IA",
  "models.release.guardrail.breach.share":
    "{measure, select, firstPassYield {Taxa de aprovação na primeira tentativa} overdueShare {Proporção de atrasos} discardRate {Taxa de descarte} cardConfirmRate {Taxa de confirmação de cartões} escalationRate {Taxa de escalonamento P0} detailOpenRate {Taxa de abertura de detalhes} badFeedbackRate {Percentual de “Ruim”} other {{measure}}}{scope, select, process { · {process}} other {}}: {value, number, ::percent .#} (limite {limit, number, ::percent .#})",
  "models.release.guardrail.breach.number":
    "{measure, select, cycleTime {Tempo do ciclo em minutos} costPerCase {Custo por caso em USD} satisfaction {Pontuação de satisfação} throughput {Casos por pessoa por semana} p0Alerts {Alertas P0 por pessoa por dia} timeToDecision {Tempo até a decisão em minutos} other {{measure}}}{scope, select, process { · {process}} other {}}: {value, number} (limite {limit, number})",
  "models.refusal.replayBudget":
    "Esta reprodução custaria cerca de {cost}, e restam {left} do orçamento de reproduções deste mês. Um administrador pode aumentar o orçamento.",
};
