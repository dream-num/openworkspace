export default {
  "rtc.invite.meeting": "Volať môžete iba počas prebiehajúceho stretnutia.",
  "rtc.invite.present": "Táto osoba už je na stretnutí alebo čaká na vstup.",
  "rtc.hearing.media": "V pracovnom priestore chýba mediálna služba. Zvuk hovorov nepočuť.",
  "rtc.hearing.transcription":
    "Živé titulky a počúvanie v miestnosti vyžadujú modul prepisu, ktorý v tomto pracovnom priestore nie je spustený.",
  "rtc.hearing.voice":
    "V pracovnom priestore chýba hlasová služba pre hovory. Zvuk hovorov nepočuť. Správca musí nastaviť jej adresu a tajný kľúč.",
  "rtc.media.forbidden":
    "Vaša organizácia nepovoľuje spracovanie údajov v regióne {region}. Hovory pokračujú bez zvuku a obrazu.",
  "rtc.media.incomplete":
    "Nastavenie mediálnej služby nie je dokončené. Správca môže chýbajúce nastavenia skontrolovať v časti Správa › Aplikácie › Hovory.",
  "rtc.media.missing":
    "Mediálna služba nie je nastavená. Hovory zvonia a dá sa k nim pripojiť, ale bez zvuku a obrazu.",
  "rtc.media.restricted":
    "Aktuálne pravidlá oblastí údajov neumožňujú spracovanie médií. Hovory pokračujú bez zvuku a obrazu.",
  "rtc.media.unavailable": "Pre nový hovor nie je dostupný žiadny aktívny mediálny server.",
  "rtc.media.undeclared":
    "Región mediálnej služby nie je uvedený a vaša organizácia obmedzuje miesta spracovania údajov. Kým správca nasadenia nenastaví WORKSPACE_RTC_MEDIA_REGION, hovory budú bez zvuku a obrazu.",
  "rtc.probe.admin": "Relé TURN môžu testovať iba správcovia nasadenia.",
  "rtc.probe.allocation":
    "Pridelenie odmietnuté pred vyžiadaním prihlasovacích údajov{coded, select, yes { ({status})} other {}}.",
  "rtc.probe.answers":
    "Odpovedá cez {way}{mapped, select, yes { a vidí server pracovného priestoru na adrese {address}} other {}}.",
  "rtc.probe.binding": "Odpoveď na požiadavku Binding obsahovala chybu.",
  "rtc.probe.blocked":
    "Adresy relé nemôžu smerovať na adresy lokálnej linky, metadát cloudu, neurčené adresy ani na adresy spätnej slučky.",
  "rtc.probe.certificate": "Certifikát TLS nie je platný pre tento názov hostiteľa.",
  "rtc.probe.configure": "Relé hovorov môžu nastaviť iba správcovia nasadenia.",
  "rtc.probe.distinct": "Použite rôzne URL adresy STUN alebo TURN.",
  "rtc.probe.dns": "Názov hostiteľa sa nedá preložiť.",
  "rtc.probe.failed": "Požiadavku cez {way} sa nepodarilo odoslať.",
  "rtc.probe.format":
    "Použite platnú adresu URL STUN alebo TURN podľa RFC 7064/7065 (stun:, stuns:, turn: alebo turns:).",
  "rtc.probe.host": "Relé nemôže smerovať na adresy lokálnej linky, metadát cloudu ani na neurčené adresy.",
  "rtc.probe.invalid": "Nie je to adresa STUN ani TURN.",
  "rtc.probe.loopback": "Relé nemôže smerovať na hostiteľa spätnej slučky.",
  "rtc.probe.mismatch":
    "Prihlasovacie údaje odmietnuté. Tajný kľúč servera (coturn: static-auth-secret) sa líši od kľúča pracovného priestoru (WORKSPACE_RTC_TURN_SECRET).",
  "rtc.probe.newKey": "Pri nastavovaní nového hostiteľa TURN zadajte zdieľaný tajný kľúč.",
  "rtc.probe.open":
    "Relé môže použiť ktokoľvek bez prihlasovacích údajov. Zapnite overovanie (coturn: use-auth-secret).",
  "rtc.probe.quota":
    "Prenos bol odmietnutý{coded, select, yes { ({status})} other {}}. Možno sa vyčerpala kvóta alebo kapacita.",
  "rtc.probe.refused": "Spojenie cez {way} bolo odmietnuté.",
  "rtc.probe.relays":
    "Prenáša cez {way} s prihlasovacími údajmi pracovného priestoru{mapped, select, yes { z adresy {address}} other {}}.",
  "rtc.probe.required": "Zadajte adresy relé a platnosť alebo prevezmite nastavenia hostiteľa.",
  "rtc.probe.secret":
    "Vyžadujú sa prihlasovacie údaje, ale chýba tajný kľúč TURN na ich vytvorenie (WORKSPACE_RTC_TURN_SECRET).",
  "rtc.probe.silent":
    "Žiadna odpoveď cez {way} do {seconds, number} s. Pripojenie môže blokovať brána firewall alebo tam nič nepočúva.",
  "rtc.probe.timeout": "Pripojenie cez {way} sa nepodarilo do {seconds, number} s.",
  "rtc.status.allAddresses":
    "Služba počúva na všetkých adresách, ale žiadnu neoznamuje (WORKSPACE_RTC_ANNOUNCED_ADDRESS). Prehliadače dostanú adresy služby, ktoré môžu byť zvonka nedostupné. Otvorte {open}.",
  "rtc.status.and": " a ",
  "rtc.status.clients": "Povolené externé klienty: {clients}.",
  "rtc.status.connected":
    "Mediálna služba odpovedá s podpisom tajného kľúča: {engine} {version}, aktívne miestnosti: {rooms}, pracovné procesy: {workers}, príjemcovia na proces: {consumers}.",
  "rtc.status.connection": "{protocols} {ports}, jeden port na pripojenie",
  "rtc.status.grant":
    "Oprávnenia na pripojenie sa podpisujú rovnakým kľúčom nasadenia na všetkých serveroch pracovného priestoru.",
  "rtc.status.hours": "{count} h",
  "rtc.status.invalid": "Neplatné adresy STUN alebo TURN: {addresses}.",
  "rtc.status.lease":
    "Ak pracovný priestor neobnoví oprávnenie do {seconds} s, mediálna služba zastaví médiá zariadenia. Odstránený účastník do tohto času stratí zvuk aj obraz, aj keď sa pracovný priestor so službou nedokáže spojiť.",
  "rtc.status.mediaMissing":
    "Mediálna služba nie je nastavená (WORKSPACE_RTC_MEDIA_URL, WORKSPACE_RTC_MEDIA_SECRET). Hovory zvonia a dá sa k nim pripojiť, ale bez zvuku a obrazu.",
  "rtc.status.minutes": "{count} min",
  "rtc.status.missingRegion":
    "Región mediálnej služby nie je uvedený (WORKSPACE_RTC_MEDIA_REGION). Organizácie, ktoré obmedzujú miesto spracovania údajov, majú hovory bez zvuku a obrazu.",
  "rtc.status.network":
    "Mediálna služba neuvádza adresu mediálnych portov pre prehliadače, preto to nemožno skontrolovať. Porty musia byť otvorené pre účastníkov hovorov, prednostne UDP a ako záloha TCP.",
  "rtc.status.noClients": "Externí klienti sa k hovorom nemôžu pripojiť ani cez Matrix, SIP či telefónnu sieť.",
  "rtc.status.noGrant":
    "Nie je nastavený kľúč oprávnenia na pripojenie s dĺžkou najmenej 32 bajtov (WORKSPACE_RTC_GRANT_KEY). Žiadne zariadenie nezíska prístup k médiám hovoru.",
  "rtc.status.noLease":
    "Mediálna služba nepotvrdzuje vynucovanie platnosti oprávnenia na médiá. Ak sa s ňou pracovný priestor nedokáže spojiť, odstráneným účastníkom zostane zvuk aj obraz až do obnovenia spojenia.",
  "rtc.status.noTurn":
    "Nie je nastavený žiadny server STUN ani TURN (WORKSPACE_RTC_TURN_URLS). Zariadenia v sieťach blokujúcich UDP nemajú prístup k médiám.",
  "rtc.status.port": "port {port}",
  "rtc.status.ports": "porty od {first} do {last}",
  "rtc.status.private":
    "Mediálna služba oznamuje adresu {addresses}, ktorá je dostupná iba v jej sieti. Používatelia mimo nej nebudú mať zvuk ani obraz bez prenosu cez TURN. Oznámte jej verejnú adresu (WORKSPACE_RTC_ANNOUNCED_ADDRESS) a otvorte {open}.",
  "rtc.status.protocol": "Mediálna služba používa protokol {media} a pracovný priestor {workspace}.",
  "rtc.status.provider":
    "Hovory zabezpečuje {name} so signalizačným protokolom {signaling} a mediálnym protokolom {media} pracovného priestoru. {clients}",
  "rtc.status.reachable":
    "Prehliadače pristupujú k médiám na {addresses} cez {open}. Otvorte tieto porty v bráne firewall.",
  "rtc.status.refused":
    "Mediálna služba odmietla tajný kľúč pracovného priestoru. Na oboch stranách nastavte rovnaký kľúč.",
  "rtc.status.region": "Mediálna služba má uvedený región {region}, kde vaša organizácia povoľuje spracovanie údajov.",
  "rtc.status.secretMissing":
    "Tajný kľúč mediálnej služby (WORKSPACE_RTC_MEDIA_SECRET) chýba alebo má menej ako {length} bajtov. Všetky hovory sú bez zvuku a obrazu.",
  "rtc.status.stun":
    "Sú nastavené iba servery STUN. STUN zistí adresu zariadenia, ale neprenáša dáta ďalej. Zariadenia v sieťach blokujúcich UDP nemajú prístup k médiám. Pridajte server TURN cez TCP alebo TLS.",
  "rtc.status.timeout":
    "Mediálna služba neodpovedala včas alebo použila iný kľúč. Do obnovenia služby hovory pokračujú bez zvuku a obrazu.",
  "rtc.status.tls":
    "Zariadenia dostanú servery STUN a TURN a vlastné poverenia TURN s platnosťou {lifetime}, ktoré sa pri reštarte pripojenia vytvoria znova. TURN je dostupný cez TCP alebo TLS (vrátane TLS na porte 443 pre prísne servery proxy).",
  "rtc.status.turn":
    "Zariadenia dostanú servery STUN a TURN a vlastné poverenia TURN s platnosťou {lifetime}, ktoré sa pri reštarte pripojenia vytvoria znova. TURN je dostupný aj cez TCP alebo TLS.",
  "rtc.status.turnSecret":
    "Serverom TURN chýba tajný kľúč na vytváranie krátkodobých poverení (WORKSPACE_RTC_TURN_SECRET).",
  "rtc.status.udp":
    "TURN používa iba UDP. Siete povoľujúce odchádzajúce spojenia len cez TCP alebo TLS nemajú prístup k médiám. Pridajte turn:…?transport=tcp alebo turns:…. Zariadenia dostanú poverenia s platnosťou {lifetime}.",
  "rtc.status.worker": "{protocols} {ports}, jeden port na pracovný proces",
  "rtc.voice.media": "V pracovnom priestore chýba mediálna služba. Agent nemôže počas hovoru hovoriť.",
  "rtc.voice.missing":
    "V pracovnom priestore chýba hlasová služba pre hovory. Agent nemôže počas hovoru hovoriť. Správca musí nastaviť jej adresu a tajný kľúč.",
};
