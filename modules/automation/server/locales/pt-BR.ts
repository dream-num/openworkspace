export default {
  "automation.breaker.openedBody":
    "O disjuntor de {connection} foi acionado após {failures, number} falhas consecutivas. As execuções afetadas ficam suspensas até a conexão ser restabelecida. Contato externo (apenas manual): {contact}.",
  "automation.breaker.openedNoContact":
    "O disjuntor de {connection} foi acionado após {failures, number} falhas consecutivas. As execuções afetadas ficam suspensas até a conexão ser restabelecida.",
  "automation.breaker.openedTitle": "Disjuntor da conexão externa acionado ({connection})",
  "automation.connector.poisoningAcknowledged":
    "Ferramenta MCP sinalizada e aprovada após ciência do risco ({connector})",
  "automation.connector.poisoningAcknowledgedBody":
    "Um administrador reconheceu os indícios de injeção de prompt ({rules}) e permitiu o uso de {tools} em {connector}.",
  "automation.connector.poisoningDetected": "Ferramenta MCP sinalizada por risco de injeção de prompt ({connector})",
  "automation.connector.poisoningDetectedBody":
    "Foram detectados padrões de injeção de prompt ({rules}). O uso de {tools} em {connector} foi suspenso até a revisão.",
  "automation.datasync.schemadrift": "Fluxo pausado por alteração no esquema",
  "automation.datasync.schemadriftBody":
    "O fluxo “{flow}” foi pausado porque o esquema de origem mudou. Revise e confirme o novo esquema antes de retomar.",
  "automation.notify.announcement": "Um comunicado da sua organização aguarda sua revisão",
  "automation.notify.answerKept": "{app} respondeu a você em particular",
  "automation.notify.answerKeptBody":
    "Talvez nem todos na conversa possam ver esta resposta. Por isso, ela foi salva na página da tarefa.",
  "automation.notify.review": "Seu fluxo pessoal aguarda sua revisão",
  "automation.review.announcement":
    "Publicar como {service} em {space} ({id}) para {count, plural, =0 {# membros atuais} one {# membro atual} other {# membros atuais}}?",
  "flows.missingEvent": "O evento {event} não é publicado aqui.",
  "flows.missingStep": "{step} não está instalado ou não está disponível para os fluxos aqui.",
  "flows.restart": "O login expirou ou os dados não puderam ser lidos. Tente de novo em Configurações › Conexões.",
  "flows.timeout": "O tempo de login expirou. Faça login novamente.",
  "flows.untitled": "Fluxo sem título",
  "automation.refusal.privateOnly":
    "Sua organização só permite que fluxos e agentes usem serviços em máquinas próprias, e {name} não é um deles.",
  "automation.refusal.region": "Nada foi enviado para {name}. {reason}",
  "automation.refusal.ownServers": "Sua organização não permite adicionar nem alterar servidores MCP próprios.",
  "automation.refusal.webhooksDepartment": "Os webhooks de entrada estão desativados para este departamento.",
  "automation.refusal.webhooksOrganization": "Os webhooks de entrada estão desativados para sua organização.",
  "automation.refusal.webhooksFix":
    "Peça a um administrador que ative os webhooks de entrada para sua organização ou departamento.",
  "automation.refusal.privateData":
    "Nada foi enviado para {name}. Sua organização mantém estes dados em servidores próprios: {kinds}.",
  "automation.data.kind":
    "{kind, select, messages {mensagens} documents {documentos} recordings {gravações} typed {textos digitados para um assistente} files {arquivos} other {{kind}}}",
  "automation.refusal.personalWriteForbidden":
    "Sua organização não permite que conexões pessoais gravem fora do espaço de trabalho. Nada foi enviado por “{name}”.",
  "automation.refusal.personalWriteApproval":
    "Enviar dados para fora do espaço de trabalho por “{name}” exige sua aprovação a cada vez.",
  "automation.refusal.personalWriteEnded":
    "Nada foi enviado por “{name}”. A solicitação de aprovação foi recusada ou não está mais aberta.",
  "automation.request.personalWrite.title": "Enviar dados por “{name}”?",
  "automation.request.personalWrite.message":
    "Sua conexão pessoal “{name}” enviaria dados para fora do espaço de trabalho, para {address}.",
};
