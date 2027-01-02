export default {
  "automation.breaker.openedBody":
    "Zadziałało zabezpieczenie połączenia {connection}. Liczba kolejnych niepowodzeń: {failures, number}. Powiązane uruchomienia wstrzymano do przywrócenia połączenia. Kontakt zewnętrzny (tylko ręcznie): {contact}.",
  "automation.breaker.openedNoContact":
    "Zadziałało zabezpieczenie połączenia {connection}. Liczba kolejnych niepowodzeń: {failures, number}. Powiązane uruchomienia wstrzymano do przywrócenia połączenia.",
  "automation.breaker.openedTitle": "Zadziałało zabezpieczenie połączenia zewnętrznego ({connection})",
  "automation.connector.poisoningAcknowledged":
    "Oznaczone narzędzie MCP zatwierdzone po potwierdzeniu ryzyka ({connector})",
  "automation.connector.poisoningAcknowledgedBody":
    "Administrator potwierdził wykrycie wstrzyknięcia polecenia ({rules}) i zezwolił na używanie {tools} w {connector}.",
  "automation.connector.poisoningDetected":
    "Oznaczono narzędzie MCP z powodu ryzyka wstrzyknięcia polecenia ({connector})",
  "automation.connector.poisoningDetectedBody":
    "Wykryto wzorce wstrzyknięcia polecenia ({rules}). Użycie narzędzi {tools} w {connector} wstrzymano do czasu sprawdzenia.",
  "automation.datasync.schemadrift": "Przepływ wstrzymano z powodu zmiany schematu",
  "automation.datasync.schemadriftBody":
    "Wstrzymano przepływ „{flow}”, ponieważ zmienił się schemat źródłowy. Przed wznowieniem sprawdź i zatwierdź nowy schemat.",
  "automation.notify.announcement": "Ogłoszenie organizacji czeka na Twoje sprawdzenie",
  "automation.notify.answerKept": "Prywatna odpowiedź od {app}",
  "automation.notify.answerKeptBody":
    "Nie wszyscy uczestnicy rozmowy mogą mieć dostęp do odpowiedzi, dlatego zapisano ją na stronie zadania.",
  "automation.notify.review": "Twój osobisty przepływ czeka na sprawdzenie",
  "automation.review.announcement":
    "Opublikować jako {service} w pokoju „{space}” ({id}) dla {count, plural, one {# obecnego członka} few {# obecnych członków} many {# obecnych członków} other {# obecnego członka}}?",
  "flows.missingEvent": "Zdarzenie {event} nie jest tu publikowane.",
  "flows.missingStep": "{step} nie jest tu zainstalowany ani dostępny dla przepływów.",
  "flows.restart":
    "Upłynął czas logowania lub nie można odczytać danych. Zaloguj się ponownie w sekcji Ustawienia › Połączenia.",
  "flows.timeout": "Upłynął limit czasu logowania. Zaloguj się ponownie.",
  "flows.untitled": "Przepływ bez tytułu",
  "automation.refusal.privateOnly":
    "Twoja organizacja pozwala przepływom i agentom korzystać tylko z usług na własnych maszynach, a {name} do nich nie należy.",
  "automation.refusal.region": "Do {name} niczego nie wysłano. {reason}",
  "automation.refusal.ownServers": "Twoja organizacja nie pozwala dodawać ani zmieniać własnych serwerów MCP.",
  "automation.refusal.webhooksDepartment": "Przychodzące webhooki są wyłączone dla tego działu.",
  "automation.refusal.webhooksOrganization": "Przychodzące webhooki są wyłączone dla Twojej organizacji.",
  "automation.refusal.webhooksFix":
    "Poproś administratora o włączenie przychodzących webhooków dla Twojej organizacji lub działu.",
  "automation.refusal.privateData":
    "Do {name} niczego nie wysłano. Twoja organizacja przechowuje te dane na własnych serwerach: {kinds}.",
  "automation.data.kind":
    "{kind, select, messages {wiadomości} documents {dokumenty} recordings {nagrania} typed {teksty wpisywane do asystenta} files {pliki} other {{kind}}}",
  "automation.refusal.personalWriteForbidden":
    "Twoja organizacja nie pozwala połączeniom osobistym na zapis poza obszarem roboczym. Przez „{name}” niczego nie wysłano.",
  "automation.refusal.personalWriteApproval":
    "Wysłanie danych poza obszar roboczy przez „{name}” wymaga za każdym razem Twojej zgody.",
  "automation.refusal.personalWriteEnded":
    "Przez „{name}” niczego nie wysłano. Prośba o zgodę została odrzucona lub nie jest już otwarta.",
  "automation.request.personalWrite.title": "Wysłać dane przez „{name}”?",
  "automation.request.personalWrite.message":
    "Twoje połączenie osobiste „{name}” wyśle dane poza obszar roboczy, pod adres {address}.",
};
