export default {
  "models.learning.proposal.accept": "Akceptuj",
  "models.learning.proposal.enable": "Akceptuj i włącz",
  "models.learning.proposal.decline": "Odrzuć",
  "models.learning.proposal.weekly":
    "Proponowany termin: co tydzień ({weekday}) o 09:00 ({zone}). Możesz zmienić godzinę przed włączeniem. Opcja „Akceptuj i włącz” użyje wybranej godziny. „Akceptuj” zapisuje nieaktywną wersję roboczą w aplikacji Przepływy. „Odrzuć” nie tworzy przepływu.",
  "models.learning.proposal.weeklyTime": "Co tydzień · {weekday}, {time} ({zone}).",
  "models.learning.proposal.saveDraft": "Zapisz wersję roboczą",
  "models.learning.proposal.enableWeekly": "Włącz co tydzień",
  "models.learning.proposal.varying": "Godziny są zmienne. Zapisz wersję roboczą lub wybierz godzinę przed włączeniem.",
  "models.learning.proposal.manual":
    "Podgląd nie wprowadza zmian. Każde ręczne uruchomienie pozwala złożyć jeden wniosek i powiadomić osoby zatwierdzające oraz odbiorców kopii. Decyzje podejmują ludzie.\n{paths}",
  "models.learning.proposal.preview": "Podgląd",
  "models.learning.proposal.saved": "Otwórz zapisany przepływ",
  "models.learning.proposal.inactive": "Zapisano bez włączania. Sprawdź kroki i harmonogram w aplikacji Przepływy.",
  "models.learning.proposal.active": "Przepływ włączony. Sprawdź wyzwalacz i kroki w aplikacji Przepływy.",
  "models.learning.proposal.route": "Sprawdź ścieżki zatwierdzania na podstawie {count} wniosków",
  "models.learning.proposal.pair": "Wybierz umiejętność ręczną, harmonogram lub obie opcje. Potwierdź każdy wybór.",
  "models.connect.key": "Dostawca odrzucił klucz (401). Nic nie zapisano. Sprawdź klucz API i spróbuj ponownie.",
  "models.connect.denied":
    "Dostawca odmówił dostępu (403). Nic nie zapisano. Sprawdź, czy klucz pozwala korzystać z modelu.",
  "models.connect.limit": "Dostawca ogranicza częstotliwość żądań (429). Nic nie zapisano. Spróbuj ponownie później.",
  "models.connect.status":
    "Dostawca zwrócił kod HTTP {status}. Nic nie zapisano. Sprawdź adres API i dostęp do modelu.",
  "models.connect.failed":
    "Nie udało się zweryfikować połączenia z modelem. Nic nie zapisano. Sprawdź adres API i sieć, a następnie spróbuj ponownie.",
  "models.connect.noChat":
    "Dostawca {provider} nie udostępnia modelu czatu. Nic nie zapisano. Wybierz innego dostawcę lub dodaj połączenie ręcznie.",
  "models.connect.noAnswer":
    "Model {model} zwrócił pustą odpowiedź. Nic nie zapisano. Wypróbuj innego dostawcę lub dodaj połączenie ręcznie.",
  "models.feature.allOff": "Wszystkie zastosowania funkcji „{name}” są wyłączone.",
  "models.feature.changed": "Zalecenia się zmieniły. Ponownie sprawdź dostępne funkcje AI.",
  "models.feature.noModel":
    "Nie wybrano modelu obsługującego funkcję „{name}”. Administrator może go wybrać w sekcji Administracja › Aplikacje › Modele i zasady AI › Funkcje.",
  "models.feature.off":
    "Funkcja „{name}” jest wyłączona w organizacji. Administrator może ją włączyć w sekcji Administracja › Aplikacje › Modele i zasady AI › Funkcje.",
  "models.feature.queues":
    "Serwer nie obsługuje kolejek (WORKSPACE_WORKER jest wyłączony), a to z nich wywoływane są modele.",
  "models.feature.withheld":
    "To wdrożenie nie udostępnia funkcji „{name}”. Administratorzy mogą ją udostępnić, usuwając {id} z {setting}.",
  "models.learning.erasure.notify.body":
    "Uczestnik poprosił o usunięcie danych treningowych uwzględnionych w {count, plural, one {# wyeksportowanym wydaniu} few {# wyeksportowanych wydaniach} many {# wyeksportowanych wydaniach} other {# wyeksportowanych wydaniach}} ({releases}). Przyszłe wydania je pominą, a zewnętrzne modele wytrenowane na tych danych wymagają ponownego treningu.",
  "models.learning.erasure.notify.title":
    "Usunięcie danych treningowych wpływa na wyeksportowane wydania zbiorów danych",
  "models.learning.proposal.flow.body":
    "Zadanie „{label}” powtarzało się co tydzień w ten sam dzień ({weekday}; liczba kolejnych tygodni: {count}). Sprawdź i zaakceptuj propozycję w sekcji „Twoje dane treningowe”, aby utworzyć wersję roboczą zaplanowanego przepływu.",
  "models.learning.proposal.flow.friday": "piątek",
  "models.learning.proposal.flow.monday": "poniedziałek",
  "models.learning.proposal.flow.saturday": "sobota",
  "models.learning.proposal.flow.sunday": "niedziela",
  "models.learning.proposal.flow.thursday": "czwartek",
  "models.learning.proposal.flow.title":
    "Co tydzień przygotowujesz „{label}” w ten sam dzień ({weekday}). Utworzyć przepływ?",
  "models.learning.proposal.flow.tuesday": "wtorek",
  "models.learning.proposal.flow.wednesday": "środa",
  "models.member.denied":
    "Dostęp do modelu osobistego jest niedostępny. Sprawdź zasady organizacji lub ponownie otwórz ustawienia.",
  "models.member.failed":
    "Nie udało się zweryfikować modelu osobistego lub nawiązać z nim połączenia. Sprawdź klucz i model.",
  "models.provider.degraded.body":
    "Dostawcy modeli dla {use} są obecnie niedostępni. Standardowe reguły nadal działają bez modeli AI.",
  "models.provider.degraded.title": "Model AI jest niedostępny. Działają tylko reguły",
  "models.provider.limited.body":
    "Dostawca ogranicza liczbę żądań do modeli używanych przez {use} (429). Spróbuj ponownie później. Automatyzacje oparte na regułach nadal działają.",
  "models.provider.limited.title": "Tymczasowe ograniczenie liczby żądań do modelu AI",
  "models.release.guardrail.breach.body":
    "Przekroczono próg bezpieczeństwa procesu lub uwagi. Wdrożenie w dziale wycofano w jednym kroku. Szczegóły znajdziesz w historii wydań AI.",
  "models.release.guardrail.breach.title": "P0: automatycznie wycofano wydanie AI {release}",
  "models.refusal.choice": "Nie można już wybrać modelu {model}. Wybierz inny model.",
  "models.refusal.evaluateFirst": "Oceń ten model, zanim go wdrożysz.",
  "models.refusal.tidy":
    "Twoja organizacja nie włączyła porządkowania dyktowanego tekstu dla żadnego wprowadzania głosowego.",
  "models.learning.proposal.open": "Otwórz swoje dane treningowe",
  "models.learning.erasure.open": "Otwórz dane treningowe",
  "models.release.open": "Otwórz wydania AI",
  "models.provider.open": "Otwórz połączenia AI",
  "models.release.guardrail.breach.share":
    "{measure, select, firstPassYield {Odsetek powodzeń za pierwszym razem} overdueShare {Udział opóźnień} discardRate {Wskaźnik odrzuceń} cardConfirmRate {Wskaźnik potwierdzeń kart} escalationRate {Wskaźnik eskalacji P0} detailOpenRate {Wskaźnik otwarć szczegółów} badFeedbackRate {Odsetek ocen „Źle”} other {{measure}}}{scope, select, process { · {process}} other {}}: {value, number, ::percent .#} (limit {limit, number, ::percent .#})",
  "models.release.guardrail.breach.number":
    "{measure, select, cycleTime {Czas cyklu w minutach} costPerCase {Koszt na przypadek w USD} satisfaction {Ocena zadowolenia} throughput {Przypadki na osobę tygodniowo} p0Alerts {Alerty P0 na osobę dziennie} timeToDecision {Czas podjęcia decyzji w minutach} other {{measure}}}{scope, select, process { · {process}} other {}}: {value, number} (limit {limit, number})",
  "models.refusal.replayBudget":
    "To odtworzenie kosztowałoby około {cost}, a z budżetu odtworzeń na ten miesiąc zostało {left}. Administrator może zwiększyć budżet.",
};
