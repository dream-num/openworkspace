export default {
  "notifications.digest.account": "{count, plural, other {# item informasi atau yang diciutkan dikumpulkan}}.",
  "notifications.notice.delivery.upgrade":
    "Pengiriman dihentikan selama pembaruan sistem karena daftar penerima awal tidak dapat diverifikasi. Periksa siapa saja yang sudah menerima pengumuman sebelum mengirim ulang.",
  "notifications.notice.delivery.audience": "Daftar penerima berubah. Tinjau kembali pengumuman ini.",
  "notifications.notice.delivery.author": "Pengirim tidak lagi dapat mengirim pengumuman.",
  "notifications.notice.delivery.cancelled": "Pengiriman dibatalkan.",
  "notifications.notice.delivery.stopped":
    "Pengiriman dihentikan. Periksa akses dan tinjau pengumuman sebelum mencoba lagi.",
  "notifications.request.fileReview": "{who} meminta persetujuan Anda untuk {name} (versi {version})",
  "notifications.request.review": "{who} meminta peninjauan untuk {name}",
  "notifications.attention.custom": "{text}",
  "notifications.attention.handover.title": "Dialihkan: {title}",
  "notifications.call.missed": "Panggilan tak terjawab dari {actor}",
  "notifications.call.missedAt": "{time}",
  "notifications.call.ringing": "{actor} menelepon Anda",
  "notifications.chat.title":
    "{reason, select, direct {{actor} mengirimi Anda pesan} mention {{actor} menyebut Anda di Chat} thread {{actor} membalas utas yang Anda ikuti} other {{actor} mengirim pesan}}",
  "notifications.chat.unnamed":
    "{reason, select, direct {Pesan langsung baru} mention {Anda disebut di Chat} thread {Balasan baru di utas yang Anda ikuti} other {Pesan baru di Chat}}",
  "notifications.commentAdded": "{actor} menambahkan komentar ke file yang Anda ikuti",
  "notifications.commentReply": "{actor} membalas komentar Anda",
  "notifications.delegateNeedsAccess": "Pilih rekan kerja yang berwenang menangani item ini.",
  "notifications.digest.body": "{summary}",
  "notifications.digest.title": "Ringkasan perhatian ({count} item)",
  "notifications.documentEdited": "{actor} mengedit file yang Anda ikuti",
  "notifications.fileShared": "{actor} membagikan file atau folder kepada Anda",
  "notifications.labelCount": "{label} ({count, number})",
  "notifications.mail.footer":
    "Anda menerima email ini sesuai setelan ruang kerja. Ubah notifikasi yang Anda terima di bagian Notifikasi pada ruang kerja.",
  "notifications.mail.open": "Buka: {link}",
  "notifications.mention.hidden":
    "Anda belum dapat membuka konten yang menyebut Anda. Minta {actor} untuk membagikannya.",
  "notifications.mention.title":
    "{where, select, comment {{actor} menyebut Anda dalam komentar} message {{actor} menyebut Anda dalam pesan} todo {{actor} menyebut Anda dalam tugas} other {{actor} menyebut Anda}}",
  "notifications.notice.body": "{text}",
  "notifications.notice.title": "{organization}: {title}",
  "notifications.outbound.problem.address":
    "Alamat pengirim belum diatur. Verifikasi domain organisasi atau tetapkan alamat pengirim.",
  "notifications.outbound.problem.host": "Host relai SMTP belum diatur.",
  "notifications.outbound.problem.notReady": "Server email organisasi belum siap.",
  "notifications.outbound.problem.off":
    "Metode pengiriman belum dipilih. Pilih server email milik organisasi atau relai SMTP.",
  "notifications.outbound.problem.password": "Sandi relai SMTP belum diatur.",
  "notifications.outbound.problem.tls": "Tanpa TLS, hanya relai lokal yang dapat diakses. Pilih STARTTLS atau TLS.",
  "notifications.outbound.problem.unavailable":
    "Belum ada aplikasi yang menyediakan server email milik organisasi untuk email ruang kerja. Pilih relai SMTP sebagai gantinya.",
  "notifications.outbound.test.subject": "Pesan uji coba dari {organization}",
  "notifications.outbound.test.text":
    "Pesan ini menguji pengiriman email dari ruang kerja {organization}. Pesan dikirim dari {from} {route, select, server {melalui server email milik organisasi} other {melalui relai SMTP {host}}}.\n\nJika Anda menerimanya, undangan, email notifikasi, dan pengumuman akan dikirim dengan cara yang sama. Anda tidak perlu melakukan apa pun lagi.",
  "notifications.request.about": "{text}",
  "notifications.request.asked":
    "{kind, select, confirmation {{who} meminta Anda mengonfirmasi tindakan} access {{named, select, yes {{who} meminta akses ke {name}} other {{who} meminta akses ke file}}} grant {{who} meminta izin kepada Anda} exception {{who} meminta pengecualian terhadap aturan} other {{who} meminta keputusan Anda}}",
  "notifications.request.ended":
    "{state, select, approved {{kind, select, access {{named, select, yes {Sekarang Anda memiliki akses ke {name}} other {Permintaan akses Anda disetujui}}} other {Permintaan Anda disetujui}}} declined {Permintaan Anda ditolak} lapsed {Permintaan Anda kedaluwarsa karena tidak ada keputusan tepat waktu} cancelled {Permintaan Anda ditarik kembali} other {Permintaan Anda berakhir}}",
  "notifications.request.reason": "Alasan: {text}",
  "notifications.someone": "Seseorang",
  "notifications.test.body": "Dikirim pukul {time}. Jika notifikasi ini muncul, perangkat sudah siap.",
  "notifications.test.title": "Notifikasi uji coba",
  "notifications.time.origin": "{time} ({origin})",
  "notifications.unavailable": "Detail notifikasi tidak tersedia.",
  "notifications.attention.reason.delegated": "Anda menggantikan rekan yang sedang tidak di kantor.",
  "notifications.attention.reason.delegatedWith": "Anda menggantikan rekan yang sedang tidak di kantor. {reason}",
  "notifications.attention.reason.handedOver": "Dialihkan oleh {person}.",
  "notifications.attention.reason.handedOverNote": "Dialihkan oleh {person}: {note}",
  "notifications.attention.reason.escalated": "Tidak ada yang menanganinya dalam {minutes, plural, other {# menit}}.",
};
