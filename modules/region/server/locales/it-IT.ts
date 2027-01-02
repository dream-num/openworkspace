export default {
  "region.finding.blocked": "Impossibile avviare il piano: {findings}",
  "region.finding.elsewhere":
    "I dati si trovano in {source} e questa distribuzione in {home}. Richiedi il trasferimento dalla distribuzione che conserva i dati.",
  "region.finding.idle": "Nessuna attività in corso nell’organizzazione.",
  "region.finding.missing": "Archiviazione richiesta non registrata nella regione {target}: {storage}.",
  "region.finding.none": "Nessun fornitore ha indicato dove archivia o elabora i dati.",
  "region.finding.outside":
    "Dopo il trasferimento il criterio di residenza escluderebbe i seguenti fornitori: {providers}.",
  "region.finding.policy": "Il criterio di residenza consente l’archiviazione dei dati nella regione {target}.",
  "region.finding.providers": "Dopo il trasferimento tutti i fornitori rispetteranno ancora il criterio di residenza.",
  "region.finding.same": "L’organizzazione appartiene già alla regione {target}.",
  "region.finding.source": "I dati dell’organizzazione si trovano qui, in {source}.",
  "region.finding.target": "Archiviazione nella regione {target}: {storage}.",
  "region.finding.tasks":
    "{count, plural, one {# attività dell’organizzazione è in corso. Verrà sospesa durante il passaggio e riprenderà subito dopo.} other {# attività dell’organizzazione sono in corso. Verranno sospese durante il passaggio e riprenderanno subito dopo.}}",
  "region.finding.transport":
    "Questa distribuzione gestisce una sola regione e non consente trasferimenti verso altre regioni. Più regioni richiedono celle separate, ciascuna con i propri archivi.",
  "region.finding.unregistered":
    "La regione {target} non è registrata. Deve prima registrarla un amministratore della distribuzione.",
  "region.operations.complete": "Ogni lingua dell’interfaccia dispone di testi propri.",
  "region.operations.fallback":
    "L’ambiente non gestisce i formati di {tags}. Numeri e date usano formati alternativi. Esegui Node.js con ICU completo.",
  "region.operations.fonts":
    "Nessun set di caratteri è registrato su questo server. Non gestisce caratteri o versioni per cinese, giapponese, coreano o arabo.",
  "region.operations.icu":
    "L’ambiente di esecuzione gestisce i formati di tutte le {count, number} lingue dell’interfaccia (ICU {version}).",
  "region.operations.languages":
    "Le traduzioni di {missing, number} delle {count, number} lingue dell’interfaccia sono in attesa di revisione.",
  "region.operations.moves": "È possibile spostare le organizzazioni in un’altra regione.",
  "region.operations.noMoves":
    "Questa installazione usa una sola regione. È possibile pianificare uno spostamento ma non avviarlo.",
  "region.operations.none": "Nessun modulo ha dichiarato fornitori esterni agli archivi dello spazio di lavoro.",
  "region.operations.providerFailure":
    "{modules} non ha potuto indicare dove i fornitori archiviano ed elaborano i dati. {reason}",
  "region.operations.providers":
    "{count, plural, one {# fornitore ha dichiarato dove archivia ed elabora i dati.} other {# fornitori hanno dichiarato dove archiviano ed elaborano i dati.}}",
  "region.operations.residency": "Il controllo della residenza dei dati risponde. I criteri vengono letti da {keys}.",
  "region.operations.residencyFailure":
    "Non è possibile verificare la residenza dei dati. Le attività che archiviano, elaborano o inviano dati dell’organizzazione sono sospese. {reason}",
  "region.operations.timeZones": "Database dei fusi orari IANA, versione {version}, con {count, number} fusi.",
  "region.operations.unknown": "sconosciuto",
  "region.operations.unknownZone":
    "La versione del database dei fusi orari è sconosciuta, quindi non viene usato per la pianificazione.",
  "region.operations.zoneFailure":
    "I fusi orari non sono affidabili qui ({reason}). Le pianificazioni e le scadenze che ne dipendono vengono sospese.",
  "region.policy.home":
    "I dati si trovano in {region} e questa distribuzione in {home}. Qui non è possibile {action, select, store {archiviare} other {elaborare}} i dati.",
  "region.policy.moving":
    "Trasferimento dell’organizzazione nella regione {region} in corso. Archiviazione, elaborazione e invio dei dati sono sospesi fino alla fine del passaggio.",
  "region.policy.restricted":
    "Non è consentito {action, select, store {archiviare} other {elaborare}} i dati dell’organizzazione nella regione {region}. Il criterio consente {own}{otherRegions, select, yes { e {permitted}} other { e nessun’altra regione}}.",
  "region.policy.send":
    "Destinazione vietata per i dati dell’organizzazione: {kind, select, region {la regione {target}} other {{target}}}. Destinazioni esterne consentite dal criterio: {outside, select, yes {{permitted}} other {nessuna}}.",
  "region.policy.unavailable":
    "Impossibile verificare dove è consentito {action, select, store {archiviare} process {elaborare} other {inviare}} i dati. Operazione interrotta. {reason}",
  "region.policy.unknown":
    "La distribuzione non riconosce la regione {region} dell’organizzazione. I dati non saranno utilizzati finché un operatore non registrerà la regione.",
  "region.policy.unspecified":
    "Il criterio di residenza dei dati limita le destinazioni, ma non ne è stata indicata alcuna.",
  "region.refusal.region": "Non esiste nessuna regione {region}.",
  "region.refusal.move": "Questo trasferimento non esiste in questa organizzazione.",
};
