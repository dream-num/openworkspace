export default {
  "models.learning.proposal.accept": "Accepter",
  "models.learning.proposal.enable": "Accepter et activer",
  "models.learning.proposal.decline": "Refuser",
  "models.learning.proposal.weekly":
    "Exécution hebdomadaire proposée chaque {weekday} à 09:00 ({zone}). Vous pouvez modifier l’heure dans vos propositions avant l’activation. « Accepter et activer » utilise l’heure choisie. « Accepter » enregistre un brouillon inactif dans Flux de travail. « Refuser » ne crée aucun flux.",
  "models.learning.proposal.weeklyTime": "Chaque {weekday} à {time} ({zone}).",
  "models.learning.proposal.saveDraft": "Enregistrer le brouillon",
  "models.learning.proposal.enableWeekly": "Activer chaque semaine",
  "models.learning.proposal.varying":
    "Les horaires varient. Enregistrez un brouillon ou choisissez une heure avant d’activer.",
  "models.learning.proposal.manual":
    "L’aperçu ne modifie rien. Chaque exécution manuelle peut soumettre une demande et avertir les approbateurs et destinataires en copie. Les décisions restent humaines.\n{paths}",
  "models.learning.proposal.preview": "Aperçu",
  "models.learning.proposal.saved": "Ouvrir le flux enregistré",
  "models.learning.proposal.inactive":
    "Enregistré sans activation. Vérifiez les étapes et la planification dans Flux de travail.",
  "models.learning.proposal.active": "Flux activé. Vérifiez le déclencheur et les étapes dans Flux de travail.",
  "models.learning.proposal.route": "Vérifier les circuits d’approbation issus de {count} demandes",
  "models.learning.proposal.pair":
    "Choisissez une compétence manuelle, une planification ou les deux. Confirmez chaque choix.",
  "models.connect.key":
    "Le fournisseur a refusé la clé (401). Rien n’a été enregistré. Vérifiez la clé API et réessayez.",
  "models.connect.denied":
    "Le fournisseur a refusé l’accès (403). Rien n’a été enregistré. Vérifiez que la clé permet d’utiliser ce modèle.",
  "models.connect.limit":
    "Le fournisseur limite la fréquence des requêtes (429). Rien n’a été enregistré. Réessayez plus tard.",
  "models.connect.status":
    "Le fournisseur a renvoyé le code HTTP {status}. Rien n’a été enregistré. Vérifiez l’adresse de l’API et les droits d’accès au modèle.",
  "models.connect.failed":
    "Impossible de vérifier la connexion au modèle. Rien n’a été enregistré. Vérifiez l’adresse de l’API et le réseau, puis réessayez.",
  "models.connect.noChat":
    "{provider} ne propose aucun modèle de discussion. Rien n’a été enregistré. Choisissez un autre fournisseur ou ajoutez la connexion manuellement.",
  "models.connect.noAnswer":
    "{model} a renvoyé une réponse vide. Rien n’a été enregistré. Essayez un autre fournisseur ou ajoutez la connexion manuellement.",
  "models.feature.allOff": "Tous les usages de {name} sont désactivés.",
  "models.feature.changed": "Les recommandations ont changé. Vérifiez à nouveau les fonctionnalités d’IA disponibles.",
  "models.feature.noModel":
    "Aucun modèle adapté à {name} n’est sélectionné. Un administrateur peut en choisir un dans Administration › Applications › Modèles et règles d’IA › Fonctionnalités.",
  "models.feature.off":
    "{name} est désactivé pour votre organisation. Un administrateur peut l’activer dans Administration › Applications › Modèles et règles d’IA › Fonctionnalités.",
  "models.feature.queues":
    "Ce serveur n’exécute pas les files d’attente (WORKSPACE_WORKER est désactivé). Les modèles sont appelés depuis ces files.",
  "models.feature.withheld":
    "{name} n’est pas proposé dans ce déploiement. Ses administrateurs peuvent le proposer en retirant {id} de {setting}.",
  "models.learning.erasure.notify.body":
    "Une personne demande la suppression de données d’apprentissage incluses dans {count, plural, one {# version exportée} other {# versions exportées}} ({releases}). Les prochaines versions les excluront ; les modèles externes déjà entraînés doivent être réentraînés.",
  "models.learning.erasure.notify.title":
    "La suppression de données d’apprentissage affecte des versions de jeux de données exportées",
  "models.learning.proposal.flow.body":
    "Vous avez exécuté « {label} » le {weekday} pendant {count, number} semaines de suite. Examinez et acceptez la proposition dans « Vos données d’apprentissage » pour préparer un flux planifié.",
  "models.learning.proposal.flow.friday": "vendredi",
  "models.learning.proposal.flow.monday": "lundi",
  "models.learning.proposal.flow.saturday": "samedi",
  "models.learning.proposal.flow.sunday": "dimanche",
  "models.learning.proposal.flow.thursday": "jeudi",
  "models.learning.proposal.flow.title": "Vous préparez « {label} » chaque {weekday}. Créer un flux ?",
  "models.learning.proposal.flow.tuesday": "mardi",
  "models.learning.proposal.flow.wednesday": "mercredi",
  "models.member.denied":
    "Accès au modèle personnel indisponible. Vérifiez les règles de votre organisation ou rouvrez les paramètres.",
  "models.member.failed": "Impossible de vérifier ou de joindre le modèle personnel. Vérifiez la clé et le modèle.",
  "models.provider.degraded.body":
    "Les fournisseurs de modèles pour {use} sont momentanément indisponibles. Les règles habituelles continuent de s’appliquer sans modèles d’IA.",
  "models.provider.degraded.title": "Modèle d’IA indisponible, seules les règles s’appliquent",
  "models.provider.limited.body":
    "Le fournisseur limite le débit des modèles utilisés pour {use} (429). Réessayez plus tard. Les automatisations basées sur des règles continuent de fonctionner.",
  "models.provider.limited.title": "Débit du modèle d’IA temporairement limité",
  "models.release.guardrail.breach.body":
    "Une limite de processus ou d’attention a été franchie. Le déploiement du service a été annulé en une seule opération. Consultez l’historique des versions IA pour en savoir plus.",
  "models.release.guardrail.breach.title": "P0 : annulation automatique de la version IA {release}",
  "models.refusal.choice": "Vous ne pouvez plus choisir {model}. Sélectionnez un autre modèle.",
  "models.refusal.evaluateFirst": "Évaluez ce modèle avant de le promouvoir.",
  "models.refusal.tidy": "Votre organisation n’a activé la mise au propre du texte dicté pour aucune saisie vocale.",
  "models.learning.proposal.open": "Ouvrir vos données d’apprentissage",
  "models.learning.erasure.open": "Ouvrir les données d’apprentissage",
  "models.release.open": "Ouvrir les versions IA",
  "models.provider.open": "Ouvrir les connexions d’IA",
  "models.release.guardrail.breach.share":
    "{measure, select, firstPassYield {Taux de réussite au premier passage} overdueShare {Part en retard} discardRate {Taux de rejet} cardConfirmRate {Taux de confirmation des fiches} escalationRate {Taux d’escalade P0} detailOpenRate {Taux d’ouverture des détails} badFeedbackRate {Taux d’avis « Mauvais »} other {{measure}}}{scope, select, process { · {process}} other {}} : {value, number, ::percent .#} (limite {limit, number, ::percent .#})",
  "models.release.guardrail.breach.number":
    "{measure, select, cycleTime {Durée du cycle en minutes} costPerCase {Coût par cas en USD} satisfaction {Score de satisfaction} throughput {Cas par personne et par semaine} p0Alerts {Alertes P0 par personne et par jour} timeToDecision {Délai de décision en minutes} other {{measure}}}{scope, select, process { · {process}} other {}} : {value, number} (limite {limit, number})",
  "models.refusal.replayBudget":
    "Cette réexécution coûterait environ {cost}, et il reste {left} sur le budget de réexécution de ce mois. Un administrateur peut augmenter ce budget.",
};
