export default {
  "automation.breaker.openedBody":
    "Le disjoncteur de {connection} s’est déclenché après {failures, number} échecs consécutifs. Les exécutions concernées sont suspendues jusqu’au rétablissement de la connexion. Contact externe (à joindre manuellement) : {contact}.",
  "automation.breaker.openedNoContact":
    "Le disjoncteur de {connection} s’est déclenché après {failures, number} échecs consécutifs. Les exécutions concernées sont suspendues jusqu’au rétablissement de la connexion.",
  "automation.breaker.openedTitle": "Disjoncteur de la connexion externe déclenché ({connection})",
  "automation.connector.poisoningAcknowledged":
    "Outil MCP signalé approuvé après prise en compte du risque ({connector})",
  "automation.connector.poisoningAcknowledgedBody":
    "Un administrateur a pris connaissance des signes d’injection de prompt ({rules}) et autorisé {tools} sur {connector}.",
  "automation.connector.poisoningDetected": "Risque d’injection de prompt signalé pour un outil MCP ({connector})",
  "automation.connector.poisoningDetectedBody":
    "Des signes d’injection de prompt ont été détectés ({rules}). Les outils {tools} de {connector} sont suspendus dans l’attente d’un examen.",
  "automation.datasync.schemadrift": "Flux suspendu après modification du schéma",
  "automation.datasync.schemadriftBody":
    "Le schéma source a changé, ce qui a suspendu « {flow} ». Vérifiez et confirmez le nouveau schéma avant de reprendre.",
  "automation.notify.announcement": "Une annonce de votre organisation attend votre validation",
  "automation.notify.answerKept": "{app} vous a répondu en privé",
  "automation.notify.answerKeptBody":
    "Certaines personnes de la discussion pourraient ne pas avoir accès à cette réponse. Elle se trouve donc sur la page de la tâche.",
  "automation.notify.review": "Votre flux personnel attend votre validation",
  "automation.review.announcement":
    "Publier au nom de {service} dans {space} ({id}) pour {count, plural, one {# membre actuel} other {# membres actuels}} ?",
  "flows.missingEvent": "L’événement {event} n’est pas publié ici.",
  "flows.missingStep": "{step} n’est pas installé ou proposé aux flux ici.",
  "flows.restart": "La connexion a expiré ou ses données sont illisibles. Recommencez dans Paramètres › Connexions.",
  "flows.timeout": "Le délai de connexion a expiré. Reconnectez-vous.",
  "flows.untitled": "Flux sans titre",
  "automation.refusal.privateOnly":
    "Votre organisation n’autorise les flux et les agents à utiliser que les services de ses propres machines, et {name} n’en fait pas partie.",
  "automation.refusal.region": "Rien n’a été envoyé à {name}. {reason}",
  "automation.refusal.ownServers":
    "Votre organisation n’autorise pas l’ajout ou la modification de serveurs MCP personnels.",
  "automation.refusal.webhooksDepartment": "Les webhooks entrants sont désactivés pour ce service.",
  "automation.refusal.webhooksOrganization": "Les webhooks entrants sont désactivés pour votre organisation.",
  "automation.refusal.webhooksFix":
    "Demandez à un administrateur d’activer les webhooks entrants pour votre organisation ou votre service.",
  "automation.refusal.privateData":
    "Rien n’a été envoyé à {name}. Votre organisation conserve ces données sur ses propres serveurs : {kinds}.",
  "automation.data.kind":
    "{kind, select, messages {messages} documents {documents} recordings {enregistrements} typed {textes saisis pour un assistant} files {fichiers} other {{kind}}}",
  "automation.refusal.personalWriteForbidden":
    "Votre organisation n’autorise pas les connexions personnelles à écrire en dehors de l’espace de travail. Rien n’a été envoyé via « {name} ».",
  "automation.refusal.personalWriteApproval":
    "L’envoi de données hors de l’espace de travail via « {name} » requiert votre approbation à chaque fois.",
  "automation.refusal.personalWriteEnded":
    "Rien n’a été envoyé via « {name} ». La demande d’approbation a été refusée ou n’est plus ouverte.",
  "automation.request.personalWrite.title": "Envoyer des données via « {name} » ?",
  "automation.request.personalWrite.message":
    "Votre connexion personnelle « {name} » enverrait des données hors de l’espace de travail, à {address}.",
};
