export default {
  "models.learning.proposal.accept": "Prijať",
  "models.learning.proposal.enable": "Prijať a zapnúť",
  "models.learning.proposal.decline": "Odmietnuť",
  "models.learning.proposal.weekly":
    "Odporúčame spúšťanie každý týždeň ({weekday} o 09:00, {zone}). Pred zapnutím môžete čas zmeniť v návrhoch práce. Možnosť „Prijať a zapnúť“ použije zvolený čas. Možnosť „Prijať“ uloží neaktívny koncept na neskôr v aplikácii Toky práce. Možnosť „Odmietnuť“ nevytvorí žiadny tok.",
  "models.learning.proposal.weeklyTime": "Každý týždeň · {weekday}, {time} ({zone}).",
  "models.learning.proposal.saveDraft": "Uložiť koncept",
  "models.learning.proposal.enableWeekly": "Zapnúť týždenne",
  "models.learning.proposal.varying": "Hodiny sa líšia. Uložte koncept alebo pred zapnutím vyberte čas.",
  "models.learning.proposal.manual":
    "Ukážka nič nemení. Každé ručné spustenie môže podať jednu žiadosť a upozorniť schvaľovateľov a príjemcov kópie. Rozhodujú ľudia.\n{paths}",
  "models.learning.proposal.preview": "Náhľad",
  "models.learning.proposal.saved": "Otvoriť uložený tok",
  "models.learning.proposal.inactive": "Uložené bez zapnutia. Skontrolujte kroky a plán v aplikácii Toky práce.",
  "models.learning.proposal.active": "Tok zapnutý. Skontrolujte spúšťač a kroky v aplikácii Toky práce.",
  "models.learning.proposal.route": "Skontrolujte schvaľovacie postupy podľa žiadostí ({count})",
  "models.learning.proposal.pair": "Vyberte manuálnu zručnosť, plán alebo oboje. Každú možnosť potvrďte.",
  "models.connect.key": "Poskytovateľ odmietol kľúč (401). Nič sa neuložilo. Skontrolujte kľúč API a skúste to znova.",
  "models.connect.denied":
    "Poskytovateľ zamietol prístup (403). Nič sa neuložilo. Skontrolujte, či kľúč umožňuje používať model.",
  "models.connect.limit": "Poskytovateľ obmedzuje frekvenciu požiadaviek (429). Nič sa neuložilo. Skúste to neskôr.",
  "models.connect.status":
    "Poskytovateľ vrátil kód HTTP {status}. Nič sa neuložilo. Skontrolujte adresu API a prístup k modelu.",
  "models.connect.failed":
    "Pripojenie k modelu sa nepodarilo overiť. Nič sa neuložilo. Skontrolujte adresu API a sieť a skúste to znova.",
  "models.connect.noChat":
    "Poskytovateľ {provider} neponúka žiadny model na čet. Nič sa neuložilo. Vyberte iného poskytovateľa alebo pridajte pripojenie manuálne.",
  "models.connect.noAnswer":
    "Model {model} vrátil prázdnu odpoveď. Nič sa neuložilo. Skúste iného poskytovateľa alebo pridajte pripojenie manuálne.",
  "models.feature.allOff": "Všetky použitia pre {name} sú vypnuté.",
  "models.feature.changed": "Odporúčania sa zmenili. Znova skontrolujte dostupné funkcie AI.",
  "models.feature.noModel":
    "Pre funkciu {name} nie je vybraný žiadny vhodný model. Správca ho vyberie v časti Správa › Aplikácie › Modely a pravidlá AI › Funkcie.",
  "models.feature.off":
    "Funkcia {name} je vo vašej organizácii vypnutá. Správca ju môže zapnúť v časti Správa › Aplikácie › Modely a pravidlá AI › Funkcie.",
  "models.feature.queues": "Tento server nespracúva fronty (WORKSPACE_WORKER je vypnutý), z ktorých sa volajú modely.",
  "models.feature.withheld":
    "Toto nasadenie neponúka funkciu {name}. Správcovia ju môžu sprístupniť odstránením {id} z {setting}.",
  "models.learning.erasure.notify.body":
    "Prispievateľ požiadal o vymazanie údajov na učenie zahrnutých v {count, plural, one {# exportovanom vydaní} few {# exportovaných vydaniach} other {# exportovaných vydaniach}} ({releases}). Budúce vydania ich vynechajú; externé natrénované modely treba znova natrénovať.",
  "models.learning.erasure.notify.title": "Vymazanie údajov na učenie ovplyvní exportované vydania množín údajov",
  "models.learning.proposal.flow.body":
    "Úloha „{label}“ sa opakovala každý týždeň v rovnaký deň ({weekday}). Počet týždňov za sebou: {count}. Skontrolujte a prijmite návrh v časti Vaše údaje na učenie a vytvorte koncept naplánovaného toku.",
  "models.learning.proposal.flow.friday": "piatok",
  "models.learning.proposal.flow.monday": "pondelok",
  "models.learning.proposal.flow.saturday": "sobota",
  "models.learning.proposal.flow.sunday": "nedeľa",
  "models.learning.proposal.flow.thursday": "štvrtok",
  "models.learning.proposal.flow.title": "Každý týždeň pripravujete „{label}“ v rovnaký deň ({weekday}). Vytvoriť tok?",
  "models.learning.proposal.flow.tuesday": "utorok",
  "models.learning.proposal.flow.wednesday": "streda",
  "models.member.denied":
    "Prístup k osobnému modelu nie je dostupný. Skontrolujte pravidlá organizácie alebo znova otvorte nastavenia.",
  "models.member.failed": "Osobný model sa nepodarilo overiť alebo kontaktovať. Skontrolujte kľúč a model.",
  "models.provider.degraded.body":
    "Poskytovatelia modelov pre {use} sú momentálne nedostupní. Bežné pravidlá naďalej fungujú bez modelov AI.",
  "models.provider.degraded.title": "Model AI nie je dostupný. Aktívne sú len pravidlá",
  "models.provider.limited.body":
    "Poskytovateľ obmedzuje počet požiadaviek na modely pre {use} (429). Skúste to znova neskôr. Automatizácie založené na pravidlách naďalej fungujú.",
  "models.provider.limited.title": "Počet požiadaviek na model AI je dočasne obmedzený",
  "models.release.guardrail.breach.body":
    "Bol prekročený limit procesu alebo pozornosti. Nasadenie v oddelení sa vrátilo späť v jednom kroku. Podrobnosti nájdete v histórii vydaní AI.",
  "models.release.guardrail.breach.title": "P0: Vydanie AI {release} bolo automaticky vrátené späť",
  "models.refusal.choice": "Model {model} už nemožno vybrať. Vyberte iný model.",
  "models.refusal.evaluateFirst": "Pred nasadením tento model vyhodnoťte.",
  "models.refusal.tidy": "Vaša organizácia nemá zapnutú úpravu nadiktovaného textu pre žiadny hlasový vstup.",
  "models.learning.proposal.open": "Otvoriť vaše tréningové údaje",
  "models.learning.erasure.open": "Otvoriť tréningové údaje",
  "models.release.open": "Otvoriť vydania AI",
  "models.provider.open": "Otvoriť pripojenia AI",
  "models.release.guardrail.breach.share":
    "{measure, select, firstPassYield {Úspešnosť na prvý pokus} overdueShare {Podiel oneskorení} discardRate {Miera zahodení} cardConfirmRate {Miera potvrdení kariet} escalationRate {Miera eskalácie P0} detailOpenRate {Miera otvorenia podrobností} badFeedbackRate {Podiel hodnotení „Zlé“} other {{measure}}}{scope, select, process { · {process}} other {}}: {value, number, ::percent .#} (limit {limit, number, ::percent .#})",
  "models.release.guardrail.breach.number":
    "{measure, select, cycleTime {Čas cyklu v minútach} costPerCase {Náklady na prípad v USD} satisfaction {Skóre spokojnosti} throughput {Prípady na osobu za týždeň} p0Alerts {Upozornenia P0 na osobu denne} timeToDecision {Čas na rozhodnutie v minútach} other {{measure}}}{scope, select, process { · {process}} other {}}: {value, number} (limit {limit, number})",
  "models.refusal.replayBudget":
    "Toto prehratie by stálo približne {cost} a z tohtomesačného rozpočtu na prehratia zostáva {left}. Správca môže rozpočet zvýšiť.",
};
