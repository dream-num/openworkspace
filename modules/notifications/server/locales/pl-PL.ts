export default {
  "notifications.digest.account":
    "{count, plural, one {Zebrano # element informacyjny lub zwinięty} few {Zebrano # elementy informacyjne lub zwinięte} many {Zebrano # elementów informacyjnych lub zwiniętych} other {Zebrano # elementu informacyjnego lub zwiniętego}}.",
  "notifications.notice.delivery.upgrade":
    "Wysyłka została wstrzymana podczas aktualizacji, ponieważ nie można zweryfikować pierwotnej listy odbiorców. Przed ponowną wysyłką sprawdź, kto już otrzymał ogłoszenie.",
  "notifications.notice.delivery.audience": "Lista odbiorców się zmieniła. Sprawdź ogłoszenie ponownie.",
  "notifications.notice.delivery.author": "Autor nie może już wysyłać ogłoszeń.",
  "notifications.notice.delivery.cancelled": "Anulowano wysyłkę.",
  "notifications.notice.delivery.stopped": "Wysyłka zatrzymana. Przed ponowną próbą sprawdź uprawnienia i ogłoszenie.",
  "notifications.request.fileReview": "{who} prosi o zatwierdzenie pliku „{name}” (wersja {version})",
  "notifications.request.review": "{who} prosi o sprawdzenie „{name}”",
  "notifications.attention.custom": "{text}",
  "notifications.attention.handover.title": "Przekazano: {title}",
  "notifications.call.missed": "Nieodebrane połączenie od użytkownika {actor}",
  "notifications.call.missedAt": "{time}",
  "notifications.call.ringing": "Dzwoni do Ciebie {actor}",
  "notifications.chat.title":
    "{reason, select, direct {Użytkownik {actor} wysłał Ci wiadomość} mention {Użytkownik {actor} wspomniał o Tobie na czacie} thread {Użytkownik {actor} odpowiedział w obserwowanym przez Ciebie wątku} other {Użytkownik {actor} opublikował wiadomość}}",
  "notifications.chat.unnamed":
    "{reason, select, direct {Nowa wiadomość prywatna} mention {Ktoś wspomniał o Tobie na czacie} thread {Nowa odpowiedź w obserwowanym wątku} other {Nowa wiadomość na czacie}}",
  "notifications.commentAdded": "Użytkownik {actor} dodał komentarz do obserwowanego przez Ciebie pliku",
  "notifications.commentReply": "Użytkownik {actor} odpowiedział na Twój komentarz",
  "notifications.delegateNeedsAccess": "Wybierz współpracownika z uprawnieniami do obsługi tego elementu.",
  "notifications.digest.body": "{summary}",
  "notifications.digest.title": "Podsumowanie spraw wymagających uwagi ({count})",
  "notifications.documentEdited": "Użytkownik {actor} edytował obserwowany przez Ciebie plik",
  "notifications.fileShared": "Użytkownik {actor} udostępnił Ci plik lub folder",
  "notifications.labelCount": "{label} ({count, number})",
  "notifications.mail.footer":
    "Otrzymujesz tę wiadomość zgodnie z ustawieniami obszaru roboczego. Możesz je zmienić w sekcji Powiadomienia.",
  "notifications.mail.open": "Otwórz: {link}",
  "notifications.mention.hidden":
    "Nie masz jeszcze dostępu do miejsca wzmianki. Poproś użytkownika {actor} o udostępnienie.",
  "notifications.mention.title":
    "{where, select, comment {Użytkownik {actor} wspomniał o Tobie w komentarzu} message {Użytkownik {actor} wspomniał o Tobie w wiadomości} todo {Użytkownik {actor} wspomniał o Tobie w zadaniu} other {Użytkownik {actor} wspomniał o Tobie}}",
  "notifications.notice.body": "{text}",
  "notifications.notice.title": "{organization}: {title}",
  "notifications.outbound.problem.address":
    "Brak adresu nadawcy. Zweryfikuj domenę organizacji lub ustaw adres nadawcy.",
  "notifications.outbound.problem.host": "Nie ustawiono hosta przekaźnika SMTP.",
  "notifications.outbound.problem.notReady": "Serwer poczty organizacji nie jest gotowy.",
  "notifications.outbound.problem.off":
    "Nie wybrano sposobu wysyłki. Wybierz serwer poczty organizacji lub przekaźnik SMTP.",
  "notifications.outbound.problem.password": "Nie ustawiono hasła przekaźnika SMTP.",
  "notifications.outbound.problem.tls": "Bez TLS dostępny jest tylko lokalny przekaźnik. Wybierz STARTTLS lub TLS.",
  "notifications.outbound.problem.unavailable":
    "Żadna aplikacja nie zapewnia organizacji własnego serwera poczty. Wybierz przekaźnik SMTP.",
  "notifications.outbound.test.subject": "Wiadomość testowa z organizacji {organization}",
  "notifications.outbound.test.text":
    "Tę wiadomość wysłano, aby sprawdzić wysyłkę poczty z obszaru roboczego organizacji {organization}. Nadano ją z adresu {from} {route, select, server {przez własny serwer poczty organizacji} other {przez przekaźnik SMTP {host}}}.\n\nJeśli dotarła, zaproszenia, powiadomienia e-mail i ogłoszenia z obszaru roboczego dotrą w ten sam sposób. Nie trzeba robić nic więcej.",
  "notifications.request.about": "{text}",
  "notifications.request.asked":
    "{kind, select, confirmation {Użytkownik {who} prosi o potwierdzenie działania} access {{named, select, yes {Użytkownik {who} prosi o dostęp do „{name}”} other {Użytkownik {who} prosi o dostęp do pliku}}} grant {Użytkownik {who} prosi o nadanie uprawnienia} exception {Użytkownik {who} prosi o wyjątek od reguły} other {Użytkownik {who} prosi o podjęcie decyzji}}",
  "notifications.request.ended":
    "{state, select, approved {{kind, select, access {{named, select, yes {Masz już dostęp do „{name}”} other {Twoja prośba o dostęp została zatwierdzona}}} other {Twoja prośba została zatwierdzona}}} declined {Twoja prośba została odrzucona} lapsed {Prośba wygasła, ponieważ nikt nie podjął decyzji na czas} cancelled {Twoja prośba została wycofana} other {Twoja prośba została zamknięta}}",
  "notifications.request.reason": "Powód: {text}",
  "notifications.someone": "Ktoś",
  "notifications.test.body": "Wysłano: {time}. Jeśli widzisz to powiadomienie, urządzenie jest skonfigurowane.",
  "notifications.test.title": "Powiadomienie testowe",
  "notifications.time.origin": "{time} ({origin})",
  "notifications.unavailable": "Szczegóły powiadomienia są niedostępne.",
  "notifications.attention.reason.delegated": "Zastępujesz nieobecną osobę.",
  "notifications.attention.reason.delegatedWith": "Zastępujesz nieobecną osobę. {reason}",
  "notifications.attention.reason.handedOver": "Przekazane przez: {person}.",
  "notifications.attention.reason.handedOverNote": "Przekazane przez: {person}. {note}",
  "notifications.attention.reason.escalated":
    "Nikt nie zajął się tym przez {minutes, plural, one {# minutę} few {# minuty} many {# minut} other {# minuty}}.",
};
