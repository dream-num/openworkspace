export default {
  "notifications.digest.account":
    "{count, plural, one {Zhromaždená # informačná alebo zbalená položka} few {Zhromaždené # informačné alebo zbalené položky} many {Zhromaždených # informačnej alebo zbalenej položky} other {Zhromaždených # informačných alebo zbalených položiek}}.",
  "notifications.notice.delivery.upgrade":
    "Odosielanie sa počas aktualizácie zastavilo, pretože pôvodný zoznam príjemcov sa nedá overiť. Pred opätovným odoslaním skontrolujte, kto už oznam dostal.",
  "notifications.notice.delivery.audience": "Príjemcovia sa zmenili. Znova skontrolujte oznam.",
  "notifications.notice.delivery.author": "Autor už nemôže odosielať oznamy.",
  "notifications.notice.delivery.cancelled": "Odosielanie bolo zrušené.",
  "notifications.notice.delivery.stopped":
    "Odosielanie sa zastavilo. Pred ďalším pokusom skontrolujte prístup a oznam.",
  "notifications.request.fileReview": "{who} vás žiada o schválenie súboru „{name}“ (verzia {version})",
  "notifications.request.review": "{who} vás žiada o posúdenie položky „{name}“",
  "notifications.attention.custom": "{text}",
  "notifications.attention.handover.title": "Odovzdané: {title}",
  "notifications.call.missed": "Zmeškaný hovor od používateľa {actor}",
  "notifications.call.missedAt": "{time}",
  "notifications.call.ringing": "Volá vám {actor}",
  "notifications.chat.title":
    "{reason, select, direct {Používateľ {actor} vám poslal správu} mention {Používateľ {actor} vás spomenul v čete} thread {Používateľ {actor} odpovedal vo vlákne, ktoré sledujete} other {Používateľ {actor} zverejnil správu}}",
  "notifications.chat.unnamed":
    "{reason, select, direct {Nová súkromná správa} mention {Niekto vás spomenul v čete} thread {Nová odpoveď vo vlákne, ktoré sledujete} other {Nová správa v čete}}",
  "notifications.commentAdded": "Používateľ {actor} pridal komentár k súboru, ktorý sledujete",
  "notifications.commentReply": "Používateľ {actor} odpovedal na váš komentár",
  "notifications.delegateNeedsAccess": "Vyberte kolegu s oprávnením spracovať túto položku.",
  "notifications.digest.body": "{summary}",
  "notifications.digest.title": "Prehľad položiek na riešenie ({count})",
  "notifications.documentEdited": "Používateľ {actor} upravil súbor, ktorý sledujete",
  "notifications.fileShared": "Používateľ {actor} s vami zdieľa súbor alebo priečinok",
  "notifications.labelCount": "{label} ({count, number})",
  "notifications.mail.footer":
    "Tento e-mail dostávate podľa nastavení pracovného priestoru. Predvoľby môžete zmeniť v časti Upozornenia.",
  "notifications.mail.open": "Otvoriť: {link}",
  "notifications.mention.hidden":
    "Zatiaľ nemôžete otvoriť obsah so zmienkou. Požiadajte používateľa {actor} o zdieľanie.",
  "notifications.mention.title":
    "{where, select, comment {Používateľ {actor} vás spomenul v komentári} message {Používateľ {actor} vás spomenul v správe} todo {Používateľ {actor} vás spomenul v úlohe} other {Používateľ {actor} vás spomenul}}",
  "notifications.notice.body": "{text}",
  "notifications.notice.title": "{organization}: {title}",
  "notifications.outbound.problem.address":
    "Chýba adresa odosielateľa. Overte doménu organizácie alebo nastavte adresu odosielateľa.",
  "notifications.outbound.problem.host": "Hostiteľ prenosového servera SMTP nie je nastavený.",
  "notifications.outbound.problem.notReady": "Poštový server organizácie nie je pripravený.",
  "notifications.outbound.problem.off":
    "Nie je vybraný spôsob odosielania. Vyberte poštový server organizácie alebo prenosový server SMTP.",
  "notifications.outbound.problem.password": "Heslo prenosového servera SMTP nie je nastavené.",
  "notifications.outbound.problem.tls": "Bez TLS je dostupný iba miestny prenosový server. Vyberte STARTTLS alebo TLS.",
  "notifications.outbound.problem.unavailable":
    "Žiadna aplikácia zatiaľ neposkytuje vlastný poštový server organizácie. Vyberte namiesto toho prenosový server SMTP.",
  "notifications.outbound.test.subject": "Skúšobná správa od organizácie {organization}",
  "notifications.outbound.test.text":
    "Táto správa overuje odosielanie pošty z pracovného priestoru organizácie {organization}. Bola odoslaná z adresy {from} {route, select, server {cez vlastný poštový server organizácie} other {cez prenosový server SMTP {host}}}.\n\nAk ste ju dostali, pozvánky, e-mailové upozornenia aj oznamy sa doručia rovnako. Nič ďalšie nemusíte robiť.",
  "notifications.request.about": "{text}",
  "notifications.request.asked":
    "{kind, select, confirmation {Používateľ {who} žiada o potvrdenie akcie} access {{named, select, yes {Používateľ {who} žiada o prístup k položke {name}} other {Používateľ {who} žiada o prístup k súboru}}} grant {Používateľ {who} žiada o oprávnenie} exception {Používateľ {who} žiada o výnimku z pravidla} other {Používateľ {who} vás žiada o rozhodnutie}}",
  "notifications.request.ended":
    "{state, select, approved {{kind, select, access {{named, select, yes {Teraz máte prístup k položke {name}} other {Vaša žiadosť o prístup bola schválená}}} other {Vaša žiadosť bola schválená}}} declined {Vaša žiadosť bola zamietnutá} lapsed {Platnosť žiadosti vypršala, pretože nikto nerozhodol včas} cancelled {Vaša žiadosť bola stiahnutá} other {Vaša žiadosť bola uzavretá}}",
  "notifications.request.reason": "Dôvod: {text}",
  "notifications.someone": "Niekto",
  "notifications.test.body": "Odoslané: {time}. Ak toto upozornenie vidíte tu, zariadenie je nastavené.",
  "notifications.test.title": "Skúšobné upozornenie",
  "notifications.time.origin": "{time} ({origin})",
  "notifications.unavailable": "Podrobnosti upozornenia nie sú dostupné.",
  "notifications.attention.reason.delegated": "Zastupujete neprítomného kolegu.",
  "notifications.attention.reason.delegatedWith": "Zastupujete neprítomného kolegu. {reason}",
  "notifications.attention.reason.handedOver": "Odovzdal/a: {person}.",
  "notifications.attention.reason.handedOverNote": "Odovzdal/a {person}: {note}",
  "notifications.attention.reason.escalated":
    "Nikto sa tomu nevenoval {minutes, plural, one {# minútu} few {# minúty} many {# minúty} other {# minút}}.",
};
