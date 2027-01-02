export default {
  "rtc.invite.meeting": "Dzwonić można tylko podczas trwającego spotkania.",
  "rtc.invite.present": "Ta osoba już uczestniczy w spotkaniu lub czeka na dołączenie.",
  "rtc.hearing.media": "W obszarze roboczym brakuje usługi multimediów. Nie słychać rozmów.",
  "rtc.hearing.transcription":
    "Napisy na żywo i słuchanie rozmów w pokoju wymagają modułu transkrypcji, który nie działa w tym obszarze roboczym.",
  "rtc.hearing.voice":
    "W obszarze roboczym brakuje usługi głosowej do połączeń. Nie słychać rozmów. Administrator musi ustawić jej adres i klucz tajny.",
  "rtc.media.forbidden":
    "Organizacja nie zezwala na przetwarzanie danych w regionie {region}. Rozmowy trwają bez dźwięku i obrazu.",
  "rtc.media.incomplete":
    "Konfiguracja usługi multimediów jest niepełna. Administrator może sprawdzić braki w sekcji Administracja › Aplikacje › Połączenia.",
  "rtc.media.missing":
    "Nie skonfigurowano usługi multimediów. Połączenia dzwonią i można do nich dołączać, ale bez dźwięku i obrazu.",
  "rtc.media.restricted":
    "Obecne zasady regionów danych uniemożliwiają przetwarzanie multimediów. Rozmowy trwają bez dźwięku i obrazu.",
  "rtc.media.unavailable": "Brak aktywnego serwera multimediów dostępnego dla nowego połączenia.",
  "rtc.media.undeclared":
    "Nie określono regionu usługi multimediów, a organizacja ogranicza miejsca przetwarzania danych. Dopóki administrator wdrożenia nie ustawi WORKSPACE_RTC_MEDIA_REGION, połączenia będą bez dźwięku i obrazu.",
  "rtc.probe.admin": "Tylko administratorzy wdrożenia mogą testować przekaźniki TURN.",
  "rtc.probe.allocation":
    "Odmowa przydziału przed żądaniem danych logowania{coded, select, yes { ({status})} other {}}.",
  "rtc.probe.answers":
    "Odpowiada przez {way}{mapped, select, yes { i widzi serwer obszaru roboczego pod adresem {address}} other {}}.",
  "rtc.probe.binding": "Błąd w odpowiedzi na żądanie Binding.",
  "rtc.probe.blocked":
    "Przekaźnik nie obsługuje adresów łącza lokalnego, metadanych chmury, nieokreślonych ani pętli zwrotnej.",
  "rtc.probe.certificate": "Certyfikat TLS nie jest ważny dla tej nazwy hosta.",
  "rtc.probe.configure": "Tylko administratorzy wdrożenia mogą konfigurować przekaźniki połączeń.",
  "rtc.probe.distinct": "Użyj różnych adresów URL STUN lub TURN.",
  "rtc.probe.dns": "Nie można rozpoznać nazwy hosta.",
  "rtc.probe.failed": "Nie udało się wysłać żądania przez {way}.",
  "rtc.probe.format": "Użyj adresu URL STUN lub TURN zgodnego z RFC 7064/7065 (stun:, stuns:, turn:, turns:).",
  "rtc.probe.host":
    "Przekaźnik nie może wskazywać adresów łącza lokalnego, metadanych chmury ani adresów nieokreślonych.",
  "rtc.probe.invalid": "To nie jest adres STUN ani TURN.",
  "rtc.probe.loopback": "Przekaźnik nie może wskazywać hosta pętli zwrotnej.",
  "rtc.probe.mismatch":
    "Dane logowania odrzucone. Sekret serwera (coturn: static-auth-secret) różni się od sekretu obszaru roboczego (WORKSPACE_RTC_TURN_SECRET).",
  "rtc.probe.newKey": "Przy konfigurowaniu nowego hosta TURN podaj wspólny sekret.",
  "rtc.probe.open":
    "Każdy może korzystać z przekaźnika bez danych logowania. Włącz uwierzytelnianie (coturn: use-auth-secret).",
  "rtc.probe.quota":
    "Odrzucono przekazywanie{coded, select, yes { ({status})} other {}}. Być może wyczerpano limit lub pojemność.",
  "rtc.probe.refused": "Odrzucono połączenie przez {way}.",
  "rtc.probe.relays":
    "Przekazywanie przez {way} z danymi logowania obszaru roboczego{mapped, select, yes { ({address})} other {}}.",
  "rtc.probe.required": "Podaj adresy przekaźników i okres ważności lub odziedzicz ustawienia hosta.",
  "rtc.probe.secret":
    "Wymagane są dane logowania, ale brakuje sekretu TURN do ich wygenerowania (WORKSPACE_RTC_TURN_SECRET).",
  "rtc.probe.silent":
    "Brak odpowiedzi przez {way} w ciągu {seconds, number} s. Ruch może blokować zapora lub żadna usługa nie nasłuchuje.",
  "rtc.probe.timeout": "Nie udało się połączyć przez {way} w ciągu {seconds, number} s.",
  "rtc.status.allAddresses":
    "Usługa multimediów nasłuchuje na wszystkich adresach, ale żadnego nie ogłasza (WORKSPACE_RTC_ANNOUNCED_ADDRESS). Przeglądarki otrzymują adresy usługi, które mogą być niedostępne spoza jej sieci. Otwórz {open}.",
  "rtc.status.and": " i ",
  "rtc.status.clients": "Dozwoleni klienci zewnętrzni: {clients}.",
  "rtc.status.connected":
    "Usługa multimediów podpisała odpowiedź kluczem tajnym. {engine} {version}, aktywne pokoje: {rooms}, procesy robocze: {workers}, odbiorcy na proces: {consumers}.",
  "rtc.status.connection": "{protocols} {ports}, jeden port na połączenie",
  "rtc.status.grant":
    "Uprawnienia do dołączenia są podpisywane tym samym kluczem wdrożenia na wszystkich serwerach obszaru roboczego.",
  "rtc.status.hours": "{count} godz.",
  "rtc.status.invalid": "Nieprawidłowe adresy STUN lub TURN: {addresses}.",
  "rtc.status.lease":
    "Jeśli obszar roboczy nie odnowi dostępu w ciągu {seconds} s, usługa multimediów odłączy multimedia urządzenia. W tym czasie usunięta osoba straci dźwięk i obraz nawet przy braku łączności z usługą.",
  "rtc.status.mediaMissing":
    "Nie skonfigurowano usługi multimediów (WORKSPACE_RTC_MEDIA_URL, WORKSPACE_RTC_MEDIA_SECRET). Połączenia dzwonią i można do nich dołączać, ale bez dźwięku i obrazu.",
  "rtc.status.minutes": "{count} min",
  "rtc.status.missingRegion":
    "Nie określono regionu usługi multimediów (WORKSPACE_RTC_MEDIA_REGION). W organizacjach, których zasady ograniczają miejsce przetwarzania danych, połączenia nie mają dźwięku ani obrazu.",
  "rtc.status.network":
    "Usługa multimediów nie podaje adresu, pod którym przeglądarki łączą się z jej portami multimediów, więc nie można tego sprawdzić. Otwórz porty dla uczestników rozmów – najpierw UDP, a awaryjnie TCP.",
  "rtc.status.noClients":
    "Żaden klient zewnętrzny nie może dołączać do rozmów: ani klienci Matrix, ani SIP, ani sieć telefoniczna.",
  "rtc.status.noGrant":
    "Brak klucza dostępu o długości co najmniej 32 bajtów (WORKSPACE_RTC_GRANT_KEY). Żadne urządzenie nie ma dostępu do multimediów połączenia.",
  "rtc.status.noLease":
    "Usługa multimediów nie potwierdza egzekwowania ważności autoryzacji multimediów: jeśli obszar roboczy utraci z nią połączenie, osoba usunięta z rozmowy zachowa dźwięk i obraz do czasu jego przywrócenia.",
  "rtc.status.noTurn":
    "Nie skonfigurowano serwerów STUN ani TURN (WORKSPACE_RTC_TURN_URLS). Urządzenia w sieci blokującej UDP nie mają dostępu do multimediów.",
  "rtc.status.port": "port {port}",
  "rtc.status.ports": "porty od {first} do {last}",
  "rtc.status.private":
    "Usługa multimediów ogłasza adres {addresses}, osiągalny tylko z jej własnej sieci: osoby spoza niej nie otrzymają dźwięku ani obrazu, jeśli nie przekaże ich TURN. Ogłoś adres publiczny (WORKSPACE_RTC_ANNOUNCED_ADDRESS) i otwórz {open}.",
  "rtc.status.protocol": "Usługa multimediów używa protokołu {media}, a obszar roboczy – {workspace}.",
  "rtc.status.provider":
    "Połączenia obsługuje {name} za pomocą protokołów sygnalizacji {signaling} i multimediów {media} obszaru roboczego. {clients}",
  "rtc.status.reachable":
    "Przeglądarki mają dostęp do multimediów pod adresem {addresses} przez {open}. Otwórz te porty w zaporze.",
  "rtc.status.refused":
    "Usługa multimediów odrzuciła klucz tajny obszaru roboczego. Ustaw ten sam klucz po obu stronach.",
  "rtc.status.region":
    "Usługa multimediów działa w regionie {region}, w którym organizacja zezwala na przetwarzanie danych.",
  "rtc.status.secretMissing":
    "Brak klucza tajnego usługi multimediów (WORKSPACE_RTC_MEDIA_SECRET) lub ma on mniej niż {length} bajtów. Żadne połączenie nie ma dźwięku ani obrazu.",
  "rtc.status.stun":
    "Skonfigurowano tylko serwery STUN. STUN wykrywa adres urządzenia, lecz nie przekazuje ruchu. Urządzenia w sieci blokującej UDP nie mają dostępu do multimediów. Dodaj serwer TURN przez TCP lub TLS.",
  "rtc.status.timeout":
    "Usługa multimediów nie odpowiedziała na czas lub użyła innego klucza. Do przywrócenia usługi rozmowy trwają bez dźwięku i obrazu.",
  "rtc.status.tls":
    "Urządzenia otrzymują serwery STUN i TURN oraz własne poświadczenia TURN ważne przez {lifetime}, odnawiane przy ponownym połączeniu. TURN działa też przez TCP lub TLS, w tym TLS na porcie 443 dla restrykcyjnych serwerów proxy.",
  "rtc.status.turn":
    "Urządzenia otrzymują serwery STUN i TURN oraz własne poświadczenia TURN ważne przez {lifetime}, odnawiane przy ponownym połączeniu. TURN działa też przez TCP lub TLS.",
  "rtc.status.turnSecret":
    "Brak klucza do tworzenia tymczasowych poświadczeń skonfigurowanych serwerów TURN (WORKSPACE_RTC_TURN_SECRET).",
  "rtc.status.udp":
    "TURN używa tylko UDP. Sieci zezwalające tylko na ruch wychodzący TCP lub TLS nie mają dostępu do multimediów. Dodaj turn:…?transport=tcp lub turns:…. Ważność poświadczeń urządzeń: {lifetime}.",
  "rtc.status.worker": "{protocols} {ports}, jeden port na proces roboczy",
  "rtc.voice.media": "Ten obszar roboczy nie ma usługi multimediów, więc agent nie może mówić podczas rozmowy.",
  "rtc.voice.missing":
    "Ten obszar roboczy nie ma usługi głosowej połączeń, więc agent nie może mówić podczas rozmowy. Jej adres i klucz tajny ustawia administrator.",
};
