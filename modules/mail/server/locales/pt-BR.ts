export default {
  "mail.ability.unsupported": "Este provedor de e-mail não oferece esse recurso.",
  "mail.ability.offline": "O servidor de e-mail da organização não está configurado ou não responde.",
  "mail.ability.noHosting": "Esta instalação não permite hospedar um servidor de e-mail próprio.",
  "mail.ability.retained": "Esta caixa de correio preservada é somente leitura.",
  "mail.access.blocked": "O administrador da organização desativou o acesso externo por {protocol}.",
  "mail.access.guidance": "Use {protocol} com TLS (porta {port}), seu endereço de e-mail completo e uma senha de app.",
  "mail.ai.enableAssistant": "Instale os modelos de IA e ative o assistente de IA do E-mail.",
  "mail.ai.enableWriting": "Instale os modelos de IA e ative a ajuda para escrever no E-mail.",
  "mail.gmail.sendAs": "Configure outros endereços de remetente no Gmail.",
  "mail.gmail.push":
    "Enquanto o app E-mail está aberto, ele verifica periodicamente se há novas mensagens no Gmail em vez de usar o Cloud Pub/Sub.",
  "mail.gmail.manageAccounts": "Gerencie as contas do Gmail no Google.",
  "mail.gmail.body":
    "O Gmail não permite pesquisar apenas no corpo da mensagem. Use “Contém as palavras” para pesquisar na mensagem inteira.",
  "mail.imap.sharedMailboxes": "O espaço de trabalho não consegue localizar caixas de correio compartilhadas por IMAP.",
  "mail.imap.sendAs": "O servidor SMTP determina quais endereços de remetente você pode usar.",
  "mail.imap.threadHistory":
    "O IMAP lê as mensagens individualmente e não consegue verificar se a conversa já tem uma resposta.",
  "mail.imap.push": "Este servidor não oferece suporte a IMAP IDLE. A verificação de novas mensagens é periódica.",
  "mail.imap.manageAccounts": "O administrador do servidor gerencia essas contas.",
  "mail.imap.drafts": "O servidor IMAP não tem uma pasta de rascunhos.",
  "mail.imap.labels": "O IMAP armazena cada mensagem em apenas uma pasta por vez e não oferece suporte a marcadores.",
  "mail.imap.archive": "Para arquivar, é preciso ter IMAP MOVE e uma pasta Arquivo.",
  "mail.imap.trash": "Para excluir, é preciso ter IMAP MOVE e uma lixeira.",
  "mail.imap.hasAttachment": "O IMAP não permite filtrar mensagens pela presença de anexos.",
  "mail.imap.reconnect":
    "Selecione “Adicionar outra caixa de correio” e depois “Outro e-mail (IMAP)” para se reconectar e verificar os recursos do servidor.",
  "mail.microsoft.push":
    "Enquanto o app E-mail está aberto, ele verifica periodicamente se há novas mensagens em vez de usar notificações do Microsoft Graph.",
  "mail.microsoft.manageAccounts": "Gerencie as caixas de correio e o compartilhamento no Microsoft 365.",
  "mail.microsoft.labels":
    "O Microsoft 365 usa pastas e categorias. Aqui, as categorias não podem ser usadas como marcadores.",
  "mail.accounts.application":
    "A organização ainda não configurou o aplicativo em {provider}. Um administrador pode fazer isso em Administração › Apps › E-mail.",
  "mail.accounts.disabled": "O administrador da organização desativou as contas de e-mail externas.",
  "mail.accounts.imap":
    "A organização ainda não permite servidores IMAP. Um administrador pode especificá-los em Administração › Apps › E-mail.",
  "mail.accounts.providerDisabled": "A organização não permite conectar caixas de e-mail aqui.",
  "mail.accounts.secrets": "Este servidor não armazena segredos criptografados.",
  "mail.delivery.gmail": "O Gmail não informa o que acontece com a mensagem depois de aceitá-la.",
  "mail.delivery.imap": "O SMTP só confirma que o servidor aceitou a mensagem. O que aconteceu depois é desconhecido.",
  "mail.delivery.microsoft": "O Microsoft Graph não informa o que acontece com a mensagem depois de aceitá-la.",
  "mail.delivery.missingRecord":
    "Não há registro de entrega desta mensagem no espaço de trabalho. Ela foi enviada por outro meio ou o prazo de retenção de registros da organização expirou.",
  "mail.gateway.connected": "Conexão estabelecida com {host}:{port} ({security}).",
  "mail.gateway.disabled": "O gateway de e-mail de saída está desativado.",
  "mail.gateway.failed": "Não foi possível estabelecer uma conexão SMTP com o gateway configurado.",
  "mail.gateway.host": "Defina o nome do host do gateway de e-mail de saída.",
  "mail.gateway.hostedOnly": "Escolha um domínio hospedado no servidor de e-mail desta organização.",
  "mail.gateway.loopback": "O SMTP sem criptografia só é permitido em endereços de loopback no modo de teste.",
  "mail.gateway.refused": "O gateway recusou as credenciais SMTP configuradas.",
  "mail.gateway.signedIn": "Conexão e login em {host}:{port} ({security}) concluídos.",
  "mail.import.disabled": "O administrador da sua organização desativou a importação de e-mails pessoais.",
  "mail.import.notify.ended": "{actor} encerrou a migração da sua caixa de correio.",
  "mail.import.notify.started": "{actor} começou a copiar sua caixa de correio.",
  "mail.outbound.problem.credentials": "O endereço do servidor de e-mail nativo não pode incluir credenciais.",
  "mail.outbound.problem.empty": "O endereço do servidor de e-mail nativo não pode ficar vazio.",
  "mail.outbound.problem.local":
    "O teste local escuta apenas nesta máquina. Use 127.0.0.1, localhost ou um socket unix://.",
  "mail.outbound.problem.noAnswer": "O servidor de e-mail nativo da organização não responde: {detail}",
  "mail.outbound.problem.noServer":
    "A organização não tem servidor de e-mail. Um administrador configura o serviço nativo em Administração › Apps › E-mail.",
  "mail.outbound.problem.notReady": "O servidor de e-mail nativo informou que não está pronto.",
  "mail.outbound.problem.protocol": "Acesse o servidor de e-mail nativo via unix://, HTTP ou HTTPS.",
  "mail.outbound.problem.remote": "Para outra máquina, use HTTPS ou um socket unix://.",
  "mail.outbound.problem.socket":
    "O endereço unix:// deve indicar um caminho absoluto de socket como unix:///var/run/open-workspace-mail.sock.",
  "mail.outbound.problem.space": "O endereço do servidor de e-mail nativo não pode conter espaços.",
  "mail.outbound.problem.syntax": "O endereço do servidor de e-mail nativo é inválido.",
  "mail.outbound.problem.unset":
    "O endereço do servidor de e-mail não foi definido. Um administrador pode defini-lo em Administração › Apps › E-mail.",
  "mail.sync.arrival": "Você tem um novo e-mail.",
  "mail.welcome.guide": "Ler o guia de primeiros passos",
  "mail.welcome.hello": "Sou seu agente do espaço de trabalho.",
  "mail.welcome.invite": "Convidar um colega",
  "mail.welcome.people": "Encontrar colegas",
  "mail.welcome.phone": "Abrir o espaço de trabalho no celular",
  "mail.welcome.subject": "Boas-vindas ao seu Open Workspace",
  "mail.welcome.work":
    "Quando o administrador conectar um modelo, abra o Agente para ler um arquivo que você enviar, planejar a agenda da semana ou preparar um convite para a equipe.",
  "mail.refusal.notConnected": "Você não conectou a caixa de correio {address}.",
  "mail.refusal.gmailShared":
    "O Gmail não lista as caixas de correio compartilhadas com você. Digite o endereço da caixa.",
  "mail.refusal.mailbox": "Você não tem acesso à caixa de correio {address}.",
  "mail.refusal.draft": "Esta mensagem não é um rascunho.",
  "mail.refusal.shared": "Não há nenhuma caixa de correio compartilhada {address}.",
  "mail.refusal.noMailbox":
    "Esta pessoa ainda não tem caixa de correio no servidor de e-mail da organização. Atribua uma primeiro.",
};
