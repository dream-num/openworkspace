export default {
  "region.finding.blocked": "Nie można uruchomić planu: {findings}",
  "region.finding.elsewhere":
    "Dane tej organizacji znajdują się w regionie {source}, a to wdrożenie działa w regionie {home}. Przeniesienie należy zlecić we wdrożeniu przechowującym dane.",
  "region.finding.idle": "W organizacji nie ma zadań w toku.",
  "region.finding.missing": "W regionie {target} nie zarejestrowano wymaganego magazynu: {storage}.",
  "region.finding.none": "Żaden dostawca nie określił miejsca przechowywania ani przetwarzania danych.",
  "region.finding.outside":
    "Po przeniesieniu zasady lokalizacji danych nie zezwolą na korzystanie z następujących dostawców: {providers}.",
  "region.finding.policy": "Zasady lokalizacji zezwalają na przechowywanie danych w regionie {target}.",
  "region.finding.providers": "Po przeniesieniu wszyscy dostawcy nadal będą zgodni z zasadami lokalizacji danych.",
  "region.finding.same": "Organizacja już należy do regionu {target}.",
  "region.finding.source": "Dane organizacji są tutaj, w regionie {source}.",
  "region.finding.target": "Magazyny w regionie {target}: {storage}.",
  "region.finding.tasks":
    "{count, plural, one {# zadanie organizacji jest w toku. Zostanie wstrzymane na czas przełączenia, a potem wznowione.} few {# zadania organizacji są w toku. Zostaną wstrzymane na czas przełączenia, a potem wznowione.} many {# zadań organizacji jest w toku. Zostaną wstrzymane na czas przełączenia, a potem wznowione.} other {# zadania organizacji jest w toku. Zostanie wstrzymane na czas przełączenia, a potem wznowione.}}",
  "region.finding.transport":
    "To wdrożenie ma jeden region i nie obsługuje transferu między regionami. Każdy region wymaga osobnej komórki z własnym magazynem.",
  "region.finding.unregistered":
    "Region {target} nie jest zarejestrowany. Administrator wdrożenia musi go najpierw zarejestrować.",
  "region.operations.complete": "Każdy język interfejsu ma własne teksty.",
  "region.operations.fallback":
    "Środowisko nie obsługuje formatów {tags}. Liczby i daty używają formatów zastępczych. Uruchom Node.js z pełnym ICU.",
  "region.operations.fonts":
    "Na tym serwerze nie zarejestrowano zestawu czcionek. Serwer nie zarządza czcionkami ani ich wersjami dla języka chińskiego, japońskiego, koreańskiego i arabskiego.",
  "region.operations.icu":
    "Środowisko uruchomieniowe obsługuje formaty wszystkich języków interfejsu ({count, number}) za pomocą ICU {version}.",
  "region.operations.languages":
    "Tłumaczenia dla {missing, number} z {count, number} języków interfejsu czekają na weryfikację.",
  "region.operations.moves": "Organizacje można przenosić do innego regionu.",
  "region.operations.noMoves":
    "To wdrożenie działa w jednym regionie. Można zaplanować przeniesienie, ale nie można go rozpocząć.",
  "region.operations.none": "Żaden moduł nie zadeklarował dostawców spoza magazynów danych obszaru roboczego.",
  "region.operations.providerFailure":
    "Nie udało się uzyskać od {modules} informacji o miejscu przechowywania i przetwarzania danych przez dostawców. {reason}",
  "region.operations.providers":
    "{count, plural, one {# dostawca wskazał miejsce przechowywania i przetwarzania danych.} few {# dostawców wskazało miejsce przechowywania i przetwarzania danych.} many {# dostawców wskazało miejsce przechowywania i przetwarzania danych.} other {# dostawcy wskazało miejsce przechowywania i przetwarzania danych.}}",
  "region.operations.residency": "Kontrola lokalizacji danych odpowiada. Zasady są odczytywane z {keys}.",
  "region.operations.residencyFailure":
    "Nie można sprawdzić lokalizacji danych. Zadania zapisujące, przetwarzające lub wysyłające dane organizacji zostają wstrzymane. {reason}",
  "region.operations.timeZones": "Baza stref czasowych IANA w wersji {version}. Liczba stref: {count, number}.",
  "region.operations.unknown": "nieznane",
  "region.operations.unknownZone":
    "Nieznana wersja bazy stref czasowych. Nie jest ona używana do planowania harmonogramów.",
  "region.operations.zoneFailure":
    "Dane stref czasowych są niewiarygodne ({reason}). Obsługa zależnych od nich harmonogramów i terminów zostaje wstrzymana.",
  "region.policy.home":
    "Dane tej organizacji znajdują się w regionie {region}, a to wdrożenie działa w regionie {home}. Tutaj nie można {action, select, store {przechowywać} other {przetwarzać}} jej danych.",
  "region.policy.moving":
    "Trwa przenoszenie organizacji do regionu {region}. Do zakończenia przełączenia dane nie będą zapisywane, przetwarzane ani wysyłane.",
  "region.policy.restricted":
    "Nie można {action, select, store {przechowywać} other {przetwarzać}} danych organizacji w regionie {region}. Zasady lokalizacji zezwalają na własny region ({own}){otherRegions, select, yes { oraz {permitted}} other { i na żaden inny}}.",
  "region.policy.send":
    "Niedozwolone miejsce docelowe dla danych organizacji: {kind, select, region {region {target}} other {{target}}}. Dozwolone cele zewnętrzne: {outside, select, yes {{permitted}} other {brak}}.",
  "region.policy.unavailable":
    "Nie można sprawdzić, gdzie dozwolone jest {action, select, store {przechowywanie} process {przetwarzanie} other {wysyłanie}} danych. Operacja wstrzymana. {reason}",
  "region.policy.unknown":
    "Wdrożenie nie zna regionu organizacji {region}. Operacje na danych są wstrzymane do czasu zarejestrowania regionu przez operatora.",
  "region.policy.unspecified": "Zasady lokalizacji danych ograniczają miejsca docelowe, ale żadnego nie wskazano.",
  "region.refusal.region": "Nie ma regionu {region}.",
  "region.refusal.move": "W tej organizacji nie ma takiego przeniesienia.",
};
