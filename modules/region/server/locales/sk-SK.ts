export default {
  "region.finding.blocked": "Plán sa nedá spustiť: {findings}",
  "region.finding.elsewhere":
    "Údaje tejto organizácie sú v regióne {source} a toto nasadenie je v regióne {home}. O presun požiadajte v nasadení, ktoré údaje uchováva.",
  "region.finding.idle": "V organizácii neprebiehajú žiadne úlohy.",
  "region.finding.missing": "V regióne {target} nie je registrované potrebné úložisko: {storage}.",
  "region.finding.none": "Žiadny poskytovateľ neuviedol miesto uloženia ani spracovania údajov.",
  "region.finding.outside": "Po presune by pravidlá umiestnenia nepovoľovali týchto poskytovateľov: {providers}.",
  "region.finding.policy": "Pravidlá umiestnenia povoľujú ukladanie údajov v regióne {target}.",
  "region.finding.providers": "Všetci poskytovatelia budú aj po presune spĺňať pravidlá umiestnenia.",
  "region.finding.same": "Organizácia už patrí do regiónu {target}.",
  "region.finding.source": "Údaje organizácie sú tu, v regióne {source}.",
  "region.finding.target": "Úložiská v regióne {target}: {storage}.",
  "region.finding.tasks":
    "{count, plural, one {V organizácii prebieha # úloha. Počas prepnutia sa pozastaví a po ňom bude pokračovať.} few {V organizácii prebiehajú # úlohy. Počas prepnutia sa pozastavia a po ňom budú pokračovať.} many {V organizácii prebieha # úlohy. Počas prepnutia sa pozastaví a po ňom bude pokračovať.} other {V organizácii prebieha # úloh. Počas prepnutia sa pozastavia a po ňom budú pokračovať.}}",
  "region.finding.transport":
    "Toto nasadenie má jeden región a nepodporuje prenos medzi regiónmi. Každý región vyžaduje samostatnú bunku s vlastným úložiskom.",
  "region.finding.unregistered":
    "Región {target} nie je zaregistrovaný. Správca nasadenia ho musí najprv zaregistrovať.",
  "region.operations.complete": "Každý jazyk rozhrania má vlastné texty.",
  "region.operations.fallback":
    "Prostredie nepodporuje formáty {tags}. Čísla a dátumy používajú náhradné formáty. Spustite Node.js s úplným ICU.",
  "region.operations.fonts":
    "Na tomto serveri nie je zaregistrovaná súprava písiem. Server nespravuje písma ani ich verzie pre čínštinu, japončinu, kórejčinu ani arabčinu.",
  "region.operations.icu":
    "Prostredie podporuje formáty všetkých jazykov rozhrania ({count, number}) pomocou ICU {version}.",
  "region.operations.languages":
    "Preklady pre {missing, number} z {count, number} jazykov rozhrania čakajú na kontrolu.",
  "region.operations.moves": "Organizácie možno presunúť do iného regiónu.",
  "region.operations.noMoves":
    "Toto nasadenie používa iba jeden región. Presun možno naplánovať, ale nemožno ho spustiť.",
  "region.operations.none": "Žiadny modul neuviedol poskytovateľov mimo vlastných úložísk pracovného priestoru.",
  "region.operations.providerFailure":
    "{modules}: nepodarilo sa zistiť, kde poskytovatelia ukladajú a spracúvajú údaje. {reason}",
  "region.operations.providers":
    "{count, plural, one {# poskytovateľ oznámil} few {# poskytovatelia oznámili} many {# poskytovateľa oznámilo} other {# poskytovateľov oznámilo}} miesto ukladania a spracovania údajov.",
  "region.operations.residency": "Kontrola umiestnenia údajov odpovedá. Pravidlá sa načítavajú z {keys}.",
  "region.operations.residencyFailure":
    "Umiestnenie údajov sa nedá overiť. Operácie, ktoré ukladajú, spracúvajú alebo odosielajú údaje organizácie, sa zastavia. {reason}",
  "region.operations.timeZones": "Databáza časových pásiem IANA, verzia {version}. Počet pásiem: {count, number}.",
  "region.operations.unknown": "neznáme",
  "region.operations.unknownZone": "Verzia databázy časových pásiem je neznáma, preto sa nepoužíva na plánovanie.",
  "region.operations.zoneFailure":
    "Časové pásma nie sú spoľahlivé ({reason}). Spracovanie závislých plánov a termínov sa zastaví.",
  "region.policy.home":
    "Údaje organizácie sú v regióne {region} a toto nasadenie je v regióne {home}. Tu nemožno údaje {action, select, store {ukladať} other {spracúvať}}.",
  "region.policy.moving":
    "Organizácia sa presúva do regiónu {region}. Do dokončenia prepnutia sa údaje neukladajú, nespracúvajú ani neodosielajú.",
  "region.policy.restricted":
    "V regióne {region} nemožno {action, select, store {ukladať} other {spracúvať}} údaje organizácie. Pravidlá umiestnenia povoľujú vlastný región ({own}){otherRegions, select, yes { a {permitted}} other { a žiadny iný}}.",
  "region.policy.send":
    "Zakázaný cieľ odosielania údajov organizácie: {kind, select, region {región {target}} other {{target}}}. Povolené externé ciele: {outside, select, yes {{permitted}} other {žiadne}}.",
  "region.policy.unavailable":
    "Nepodarilo sa overiť, kde je povolené {action, select, store {ukladanie} process {spracovanie} other {odosielanie}} údajov. Operácia bola zastavená. {reason}",
  "region.policy.unknown":
    "Organizácia patrí do regiónu {region}, ktorý toto nasadenie nepozná. S jej údajmi sa nebude pracovať, kým prevádzkovateľ región nezaregistruje.",
  "region.policy.unspecified": "Pravidlá umiestnenia údajov obmedzujú ciele odosielania, no cieľ nie je uvedený.",
  "region.refusal.region": "Región {region} neexistuje.",
  "region.refusal.move": "Taký presun v tejto organizácii neexistuje.",
};
