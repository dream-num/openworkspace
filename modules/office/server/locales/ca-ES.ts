export default {
  "office.author.agent": "{name} (IA)",
  "office.starter.pending":
    "Un editor ha d’acabar de crear aquest fitxer a partir de la plantilla. Torna-ho a provar d’aquí a un moment.",
  "office.author.app": "{name} (aplicació)",
  "office.author.delegated": "{person} mitjançant {app} (IA)",
  "office.covers.browser": "El servei de portades requereix un navegador Chromium (`pnpm covers`).",
  "office.covers.missing": "El servei de portades no està disponible.",
  "office.covers.page": "El servei de portades requereix la pàgina de renderització compilada (`pnpm build:render`).",
  "office.covers.setup":
    "Per activar les portades dels fitxers, configura WORKSPACE_COVERS_URL o executa `pnpm covers`.",
  "office.generate.audioName": "{name} (àudio)",
  "office.review.disabled":
    "La teva organització no ofereix arbres de treball. Un administrador els pot activar a Funcions, a la consola d’administració.",
  "office.review.service":
    "Aquest servidor no executa el servei de col·laboració que manté els arbres de treball dels documents; per això no es poden desar els canvis de l’agent per separat per revisar-los.",
  "office.review.staleDiscardedBody":
    "S’ha descartat un arbre de treball de l’agent sense fusionar després de {days, number} dies sense confirmació.",
  "office.review.staleDiscardedTitle": "S’ha descartat l’esborrany obsolet de l’agent",
  "office.review.staleReminderBody":
    "Un arbre de treball de l’agent fa més de {days, number} dies que espera. S’ha tornat a comparar amb el document més recent.",
  "office.review.staleReminderTitle": "Esborrany de l’agent sense fusionar pendent de revisió",
  "office.refusal.file": "Aquest fitxer no existeix o no s’ha compartit amb tu.",
  "office.refusal.worktree": "Aquest arbre de treball ja no existeix o no el pots veure.",
  "office.refusal.worktreeHidden":
    "Només les persones que poden editar aquest document i els seus revisors poden obrir l’arbre de treball d’un agent. Conté canvis que encara ningú no ha fusionat.",
  "office.review.staleWaiting":
    "L’esborrany de {agent} fa {days, plural, one {# dia} other {# dies}} que espera confirmació.",
  "office.review.staleConflict":
    "L’esborrany de {agent} ja no encaixa amb el document. Algú altre ha canviat la mateixa part.",
  "office.review.staleDiscardRule":
    "Es descarta al cap de {days, plural, one {# dia} other {# dies}} si ningú no el confirma.",
  "office.review.staleDiscarded":
    "L’esborrany de {agent} s’ha descartat perquè ningú no l’ha confirmat en {days, plural, one {# dia} other {# dies}}. El document no ha canviat.",
  "office.review.openDraft": "Revisa l’esborrany",
};
