export default {
  "models.learning.proposal.accept": "Accepta",
  "models.learning.proposal.enable": "Accepta i activa",
  "models.learning.proposal.decline": "Rebutja",
  "models.learning.proposal.weekly":
    "Proposta d’execució cada {weekday} a les 09:00 ({zone}). Pots canviar l’hora a les propostes de treball abans d’activar-la. «Accepta i activa» fa servir l’hora triada; «Accepta» desa un esborrany inactiu a Fluxos de treball; «Rebutja» no crea cap flux.",
  "models.learning.proposal.weeklyTime": "Cada {weekday} a les {time} ({zone}).",
  "models.learning.proposal.saveDraft": "Desa l’esborrany",
  "models.learning.proposal.enableWeekly": "Activa cada setmana",
  "models.learning.proposal.varying": "L’horari varia. Desa ara un esborrany o tria una hora abans d’activar-lo.",
  "models.learning.proposal.manual":
    "La previsualització no modifica res. Cada execució manual pot enviar una sol·licitud i avisar els revisors i destinataris en còpia. Les persones decideixen.\n{paths}",
  "models.learning.proposal.preview": "Previsualitza",
  "models.learning.proposal.saved": "Obre el flux desat",
  "models.learning.proposal.inactive": "Desat sense activar. Revisa els passos i la programació a Fluxos de treball.",
  "models.learning.proposal.active": "Flux activat. Revisa el desencadenant i els passos a Fluxos de treball.",
  "models.learning.proposal.route": "Revisa les rutes d’aprovació apreses de {count} sol·licituds",
  "models.learning.proposal.pair": "Tria una habilitat manual, una programació o totes dues. Confirma cada opció.",
  "models.connect.key":
    "El proveïdor ha rebutjat la clau (401). No s’ha desat res. Comprova la clau d’API i torna-ho a provar.",
  "models.connect.denied":
    "El proveïdor ha denegat l’accés (403). No s’ha desat res. Comprova si la clau permet fer servir aquest model.",
  "models.connect.limit":
    "El proveïdor limita la freqüència de les sol·licituds (429). No s’ha desat res. Torna-ho a provar més tard.",
  "models.connect.status":
    "El proveïdor ha retornat el codi HTTP {status}. No s’ha desat res. Comprova l’adreça de l’API i l’accés al model.",
  "models.connect.failed":
    "No s’ha pogut verificar la connexió al model. No s’ha desat res. Comprova l’adreça de l’API i la xarxa i torna-ho a provar.",
  "models.connect.noChat":
    "{provider} no ofereix cap model de xat. No s’ha desat res. Tria un altre proveïdor o afegeix la connexió manualment.",
  "models.connect.noAnswer":
    "{model} ha retornat una resposta buida. No s’ha desat res. Prova un altre proveïdor o afegeix la connexió manualment.",
  "models.feature.allOff": "Tots els usos de {name} estan desactivats.",
  "models.feature.changed": "Les recomanacions han canviat. Revisa de nou les funcions d’IA disponibles.",
  "models.feature.noModel":
    "No s’ha triat cap model compatible amb {name}. Un administrador pot triar-ne un a Administració › Aplicacions › Models i polítiques d’IA › Funcions.",
  "models.feature.off":
    "{name} està desactivat a la teva organització. Un administrador pot activar-ho a Administració › Aplicacions › Models i polítiques d’IA › Funcions.",
  "models.feature.queues":
    "Aquest servidor no processa les cues (WORKSPACE_WORKER està desactivat). Els models es criden des d’aquestes cues.",
  "models.feature.withheld":
    "Aquest desplegament no ofereix {name}. Els administradors poden oferir-ho traient {id} de {setting}.",
  "models.learning.erasure.notify.body":
    "Una persona ha demanat que se suprimeixin les seves dades d’aprenentatge incloses en {count, plural, one {# versió exportada} other {# versions exportades}} ({releases}). Les versions futures les exclouran; cal tornar a entrenar els models externs que les han utilitzat.",
  "models.learning.erasure.notify.title":
    "La supressió de dades d’aprenentatge afecta les versions exportades de conjunts de dades",
  "models.learning.proposal.flow.body":
    "Has executat «{label}» cada {weekday} durant {count, number} setmanes seguides. Revisa i accepta la proposta a «Les teves dades d’aprenentatge» per crear l’esborrany d’un flux programat.",
  "models.learning.proposal.flow.friday": "divendres",
  "models.learning.proposal.flow.monday": "dilluns",
  "models.learning.proposal.flow.saturday": "dissabte",
  "models.learning.proposal.flow.sunday": "diumenge",
  "models.learning.proposal.flow.thursday": "dijous",
  "models.learning.proposal.flow.title": "Prepares «{label}» cada {weekday}. Vols crear un flux?",
  "models.learning.proposal.flow.tuesday": "dimarts",
  "models.learning.proposal.flow.wednesday": "dimecres",
  "models.member.denied":
    "No es pot accedir al model personal. Revisa la política de l’organització o torna a obrir la configuració.",
  "models.member.failed": "No s’ha pogut verificar el model personal o connectar-hi. Comprova la clau i el model.",
  "models.provider.degraded.body":
    "Els proveïdors de models per a {use} no estan disponibles ara mateix. Les regles habituals es continuen executant sense models d’IA.",
  "models.provider.degraded.title": "Model d’IA no disponible. Només s’apliquen les regles",
  "models.provider.limited.body":
    "El proveïdor limita les sol·licituds als models de {use} (429). Torna-ho a provar més tard. Les automatitzacions basades en regles continuen funcionant.",
  "models.provider.limited.title": "Límit temporal de sol·licituds al model d’IA",
  "models.release.guardrail.breach.body":
    "S’ha superat un límit de procés o d’atenció i s’ha revertit tot el desplegament del departament. Consulta l’historial de versions d’IA per veure’n els detalls.",
  "models.release.guardrail.breach.title": "P0: S’ha revertit automàticament la versió d’IA {release}",
  "models.refusal.choice": "Ja no pots triar {model}. Selecciona un altre model.",
  "models.refusal.evaluateFirst": "Avalua aquest model abans de promoure’l.",
  "models.refusal.tidy": "La teva organització no té activada la revisió del text dictat en cap entrada de veu.",
  "models.learning.proposal.open": "Obre les teves dades d’aprenentatge",
  "models.learning.erasure.open": "Obre les dades d’aprenentatge",
  "models.release.open": "Obre les versions d’IA",
  "models.provider.open": "Obre les connexions d’IA",
  "models.release.guardrail.breach.share":
    "{measure, select, firstPassYield {Taxa d’èxit al primer intent} overdueShare {Proporció de retards} discardRate {Taxa de descart} cardConfirmRate {Taxa de confirmació de targetes} escalationRate {Taxa d’escalat P0} detailOpenRate {Taxa d’obertura de detalls} badFeedbackRate {Taxa de valoracions negatives} other {{measure}}}{scope, select, process { · {process}} other {}}: {value, number, ::percent .#} (límit {limit, number, ::percent .#})",
  "models.release.guardrail.breach.number":
    "{measure, select, cycleTime {Durada del cicle en minuts} costPerCase {Cost per cas en USD} satisfaction {Puntuació de satisfacció} throughput {Casos per persona i setmana} p0Alerts {Alertes P0 per persona i dia} timeToDecision {Temps fins a la decisió en minuts} other {{measure}}}{scope, select, process { · {process}} other {}}: {value, number} (límit {limit, number})",
  "models.refusal.replayBudget":
    "Aquesta reproducció costaria aproximadament {cost} i queden {left} del pressupost de reproduccions d’aquest mes. Un administrador pot augmentar-lo.",
};
