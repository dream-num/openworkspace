export default {
  "mail.ability.unsupported": "Ce service de messagerie ne prend pas en charge cette fonctionnalité.",
  "mail.ability.offline": "Le serveur de messagerie de votre organisation n’est pas configuré ou ne répond pas.",
  "mail.ability.noHosting": "Cette installation ne permet pas d’héberger votre propre messagerie.",
  "mail.ability.retained": "Cette boîte aux lettres conservée est en lecture seule.",
  "mail.access.blocked": "L’administrateur de votre organisation a désactivé l’accès externe via {protocol}.",
  "mail.access.guidance":
    "Utilisez {protocol} avec TLS (port {port}), votre adresse e-mail complète et un mot de passe d’application.",
  "mail.ai.enableAssistant": "Installez les modèles d’IA et activez l’assistant IA de la messagerie.",
  "mail.ai.enableWriting": "Installez les modèles d’IA et activez l’aide à la rédaction des e-mails.",
  "mail.gmail.sendAs": "Configurez les autres adresses d’expédition dans Gmail.",
  "mail.gmail.push":
    "Tant que la Messagerie est ouverte, elle relève régulièrement les nouveaux messages Gmail au lieu d’utiliser Cloud Pub/Sub.",
  "mail.gmail.manageAccounts": "Gérez les comptes Gmail auprès de Google.",
  "mail.gmail.body":
    "Gmail ne permet pas de rechercher uniquement dans le corps du message. Utilisez « Contient les mots » pour rechercher dans tout le message.",
  "mail.imap.sharedMailboxes": "L’espace de travail ne peut pas détecter les boîtes aux lettres partagées via IMAP.",
  "mail.imap.sendAs": "Le serveur SMTP détermine les adresses d’expédition autorisées.",
  "mail.imap.threadHistory":
    "IMAP lit les messages un par un et ne peut pas vérifier si la conversation contient déjà une réponse.",
  "mail.imap.push": "Ce serveur ne prend pas en charge IMAP IDLE. Les nouveaux messages sont relevés régulièrement.",
  "mail.imap.manageAccounts": "L’administrateur du serveur gère ces comptes.",
  "mail.imap.drafts": "Le serveur IMAP ne dispose pas de dossier Brouillons.",
  "mail.imap.labels":
    "IMAP classe chaque message dans un seul dossier à la fois et ne prend pas en charge les libellés.",
  "mail.imap.archive": "L’archivage nécessite IMAP MOVE et un dossier Archive.",
  "mail.imap.trash": "La suppression nécessite IMAP MOVE et un dossier Corbeille.",
  "mail.imap.hasAttachment": "IMAP ne permet pas de filtrer les messages selon la présence de pièces jointes.",
  "mail.imap.reconnect":
    "Sélectionnez « Ajouter une autre boîte aux lettres » puis « Autre messagerie (IMAP) » pour vous reconnecter et vérifier les fonctionnalités du serveur.",
  "mail.microsoft.push":
    "Tant que la Messagerie est ouverte, elle relève régulièrement les nouveaux messages au lieu d’utiliser les notifications Microsoft Graph.",
  "mail.microsoft.manageAccounts": "Gérez les boîtes aux lettres et leur partage dans Microsoft 365.",
  "mail.microsoft.labels":
    "Microsoft 365 utilise des dossiers et des catégories. Ici, les catégories ne peuvent pas servir de libellés.",
  "mail.accounts.application":
    "L’organisation n’a pas configuré son application chez {provider}. Un administrateur peut le faire dans Administration › Applications › Messagerie.",
  "mail.accounts.disabled": "L’administrateur de votre organisation a désactivé les comptes de messagerie externes.",
  "mail.accounts.imap":
    "L’organisation n’autorise encore aucun serveur IMAP. Un administrateur peut en définir dans Administration › Applications › Messagerie.",
  "mail.accounts.providerDisabled": "L’organisation ne permet pas de connecter des boîtes aux lettres ici.",
  "mail.accounts.secrets": "Ce serveur ne conserve aucun secret chiffré.",
  "mail.delivery.gmail": "Gmail n’indique pas ce qu’il advient du message après l’avoir accepté.",
  "mail.delivery.imap": "SMTP confirme uniquement que le serveur a accepté le message, sans indiquer la suite.",
  "mail.delivery.microsoft": "Microsoft Graph n’indique pas ce qu’il advient du message après l’avoir accepté.",
  "mail.delivery.missingRecord":
    "L’espace de travail n’a aucune trace de cet envoi. Le message a été envoyé ailleurs ou le délai de conservation des journaux d’envoi de l’organisation est dépassé.",
  "mail.gateway.connected": "Connexion établie avec {host}:{port} ({security}).",
  "mail.gateway.disabled": "La passerelle de messagerie sortante est désactivée.",
  "mail.gateway.failed": "Impossible d’établir une connexion SMTP à la passerelle configurée.",
  "mail.gateway.host": "Définissez le nom d’hôte de la passerelle de messagerie sortante.",
  "mail.gateway.hostedOnly": "Choisissez un domaine hébergé sur le serveur de messagerie de cette organisation.",
  "mail.gateway.loopback":
    "Le protocole SMTP non chiffré est autorisé uniquement en mode test sur les adresses de bouclage.",
  "mail.gateway.refused": "La passerelle a refusé les identifiants SMTP configurés.",
  "mail.gateway.signedIn": "Connexion et authentification réussies sur {host}:{port} ({security}).",
  "mail.import.disabled": "L’administrateur de votre organisation a désactivé l’importation des e-mails personnels.",
  "mail.import.notify.ended": "{actor} a mis fin à la migration de votre boîte aux lettres.",
  "mail.import.notify.started": "{actor} a commencé la copie de votre boîte aux lettres.",
  "mail.outbound.problem.credentials": "L’adresse du serveur de messagerie natif ne doit pas contenir d’identifiants.",
  "mail.outbound.problem.empty": "L’adresse du serveur de messagerie natif ne peut pas être vide.",
  "mail.outbound.problem.local":
    "Le test local écoute uniquement sur cette machine. Utilisez 127.0.0.1, localhost ou un socket unix://.",
  "mail.outbound.problem.noAnswer": "Le serveur de messagerie natif de l’organisation ne répond pas : {detail}",
  "mail.outbound.problem.noServer":
    "L’organisation n’a pas de serveur de messagerie. Un administrateur peut configurer le service natif dans Administration › Applications › Messagerie.",
  "mail.outbound.problem.notReady": "Le serveur de messagerie natif indique qu’il n’est pas prêt.",
  "mail.outbound.problem.protocol": "Accédez au serveur de messagerie natif via unix://, HTTP ou HTTPS.",
  "mail.outbound.problem.remote": "Pour une autre machine, utilisez HTTPS ou un socket unix://.",
  "mail.outbound.problem.socket":
    "Une adresse unix:// doit indiquer un chemin de socket absolu comme unix:///var/run/open-workspace-mail.sock.",
  "mail.outbound.problem.space": "L’adresse du serveur de messagerie natif ne doit contenir aucun espace.",
  "mail.outbound.problem.syntax": "L’adresse du serveur de messagerie natif est incorrecte.",
  "mail.outbound.problem.unset":
    "L’adresse du serveur de messagerie n’est pas définie. Un administrateur peut la définir dans Administration › Applications › Messagerie.",
  "mail.sync.arrival": "Vous avez reçu un e-mail.",
  "mail.welcome.guide": "Lire le guide de démarrage",
  "mail.welcome.hello": "Je suis votre agent de l’espace de travail.",
  "mail.welcome.invite": "Inviter un collègue",
  "mail.welcome.people": "Retrouver vos collègues",
  "mail.welcome.phone": "Ouvrir votre espace de travail sur votre téléphone",
  "mail.welcome.subject": "Bienvenue dans votre Open Workspace",
  "mail.welcome.work":
    "Une fois que votre administrateur a connecté un modèle, ouvrez Agent pour lire un fichier que vous importez, planifier votre agenda de la semaine ou rédiger une invitation pour votre équipe.",
  "mail.refusal.notConnected": "Vous n’avez pas connecté la boîte aux lettres {address}.",
  "mail.refusal.gmailShared":
    "Gmail ne répertorie pas les boîtes aux lettres partagées avec vous. Saisissez plutôt l’adresse de la boîte aux lettres.",
  "mail.refusal.mailbox": "Vous n’avez pas accès à la boîte aux lettres {address}.",
  "mail.refusal.draft": "Ce message n’est pas un brouillon.",
  "mail.refusal.shared": "Il n’existe pas de boîte aux lettres partagée {address}.",
  "mail.refusal.noMailbox":
    "Cette personne n’a pas encore de boîte aux lettres sur le serveur de messagerie de l’organisation. Attribuez-lui-en une d’abord.",
};
