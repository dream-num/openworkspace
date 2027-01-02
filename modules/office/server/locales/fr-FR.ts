export default {
  "office.author.agent": "{name} (IA)",
  "office.starter.pending":
    "Une personne autorisée à modifier ce fichier doit d’abord terminer sa création à partir du modèle. Réessayez dans un instant.",
  "office.author.app": "{name} (application)",
  "office.author.delegated": "{person} via {app} (IA)",
  "office.covers.browser": "Le service de couvertures nécessite un navigateur Chromium (`pnpm covers`).",
  "office.covers.missing": "Le service de couvertures est indisponible.",
  "office.covers.page": "Le service de couvertures nécessite une page de rendu compilée (`pnpm build:render`).",
  "office.covers.setup":
    "Pour activer les couvertures de fichiers, définissez WORKSPACE_COVERS_URL ou exécutez `pnpm covers`.",
  "office.generate.audioName": "{name} (audio)",
  "office.review.disabled":
    "Votre organisation ne propose pas d’arbres de travail. Un administrateur peut les activer dans la section Fonctionnalités de la console d’administration.",
  "office.review.service":
    "Le service de collaboration qui conserve les arbres de travail des documents est inactif sur ce serveur. Impossible de stocker les modifications de l’agent séparément pour examen.",
  "office.review.staleDiscardedBody":
    "Un arbre de travail non fusionné de l’agent a été supprimé après {days, number} jours sans confirmation.",
  "office.review.staleDiscardedTitle": "Brouillon obsolète de l’agent supprimé",
  "office.review.staleReminderBody":
    "L’arbre de travail d’un agent attend depuis plus de {days, number} jours. Il a été revérifié par rapport à la dernière version du document.",
  "office.review.staleReminderTitle": "Brouillon d’agent non fusionné en attente de révision",
  "office.refusal.file": "Ce fichier n’existe pas ou n’est pas partagé avec vous.",
  "office.refusal.worktree": "Cet arbre de travail n’existe plus ou vous ne pouvez pas le voir.",
  "office.refusal.worktreeHidden":
    "Seules les personnes autorisées à modifier ce document et ses réviseurs peuvent ouvrir l’arbre de travail d’un agent. Il contient des modifications que personne n’a encore fusionnées.",
  "office.review.staleWaiting":
    "Le brouillon de {agent} attend une confirmation depuis {days, plural, one {# jour} other {# jours}}.",
  "office.review.staleConflict":
    "Le brouillon de {agent} ne correspond plus au document. Quelqu’un d’autre a modifié le même passage.",
  "office.review.staleDiscardRule":
    "Il est supprimé au bout de {days, plural, one {# jour} other {# jours}} si personne ne le confirme.",
  "office.review.staleDiscarded":
    "Le brouillon de {agent} a été supprimé, car personne ne l’a confirmé dans un délai de {days, plural, one {# jour} other {# jours}}. Le document n’a pas été modifié.",
  "office.review.openDraft": "Examiner le brouillon",
};
