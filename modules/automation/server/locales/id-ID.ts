export default {
  "automation.breaker.openedBody":
    "Pemutus {connection} aktif setelah {failures, number} kegagalan berturut-turut. Proses alur yang terdampak ditahan hingga koneksi pulih. Kontak eksternal (hanya manual): {contact}.",
  "automation.breaker.openedNoContact":
    "Pemutus {connection} aktif setelah {failures, number} kegagalan berturut-turut. Proses alur yang terdampak ditahan hingga koneksi pulih.",
  "automation.breaker.openedTitle": "Pemutus koneksi eksternal aktif ({connection})",
  "automation.connector.poisoningAcknowledged": "Alat MCP yang ditandai disetujui setelah risiko diakui ({connector})",
  "automation.connector.poisoningAcknowledgedBody":
    "Administrator mengakui temuan injeksi perintah ({rules}) dan mengizinkan {tools} di {connector}.",
  "automation.connector.poisoningDetected": "Alat MCP ditandai karena risiko injeksi perintah ({connector})",
  "automation.connector.poisoningDetectedBody":
    "Pola injeksi perintah terdeteksi ({rules}). Penggunaan {tools} di {connector} ditangguhkan hingga peninjauan selesai.",
  "automation.datasync.schemadrift": "Alur dijeda karena perubahan skema",
  "automation.datasync.schemadriftBody":
    "Alur {flow} dijeda karena skema sumber berubah. Tinjau dan konfirmasi skema baru sebelum melanjutkan.",
  "automation.notify.announcement": "Pengumuman organisasi menunggu peninjauan Anda",
  "automation.notify.answerKept": "{app} menjawab Anda secara pribadi",
  "automation.notify.answerKeptBody":
    "Sebagian peserta percakapan mungkin tidak dapat melihat jawaban ini. Karena itu, jawaban disimpan di halaman tugas.",
  "automation.notify.review": "Alur pribadi menunggu peninjauan Anda",
  "automation.review.announcement":
    "Posting sebagai {service} di {space} ({id}) untuk {count, number} anggota saat ini?",
  "flows.missingEvent": "Peristiwa {event} tidak dipublikasikan di sini.",
  "flows.missingStep": "{step} belum diinstal atau tidak tersedia untuk alur di sini.",
  "flows.restart": "Waktu masuk habis atau datanya tidak terbaca. Masuk lagi melalui Setelan › Koneksi.",
  "flows.timeout": "Waktu masuk habis. Silakan masuk lagi.",
  "flows.untitled": "Alur tanpa judul",
  "automation.refusal.privateOnly":
    "Organisasi Anda hanya mengizinkan alur dan agen memakai layanan di mesinnya sendiri, dan {name} bukan salah satunya.",
  "automation.refusal.region": "Tidak ada yang dikirim ke {name}. {reason}",
  "automation.refusal.ownServers":
    "Organisasi Anda tidak mengizinkan orang menambah atau mengubah server MCP milik sendiri.",
  "automation.refusal.webhooksDepartment": "Webhook masuk dinonaktifkan untuk departemen ini.",
  "automation.refusal.webhooksOrganization": "Webhook masuk dinonaktifkan untuk organisasi Anda.",
  "automation.refusal.webhooksFix":
    "Minta administrator menyalakan webhook masuk untuk organisasi atau departemen Anda.",
  "automation.refusal.privateData":
    "Tidak ada yang dikirim ke {name}. Organisasi Anda menyimpan data ini di servernya sendiri: {kinds}.",
  "automation.data.kind":
    "{kind, select, messages {pesan} documents {dokumen} recordings {rekaman} typed {teks yang diketik untuk asisten} files {file} other {{kind}}}",
  "automation.refusal.personalWriteForbidden":
    "Organisasi Anda tidak mengizinkan koneksi pribadi menulis ke luar ruang kerja. Tidak ada yang dikirim melalui “{name}”.",
  "automation.refusal.personalWriteApproval":
    "Pengiriman data ke luar ruang kerja melalui “{name}” memerlukan persetujuan Anda setiap kali.",
  "automation.refusal.personalWriteEnded":
    "Tidak ada yang dikirim melalui “{name}”. Permintaan persetujuannya ditolak atau sudah tidak terbuka.",
  "automation.request.personalWrite.title": "Kirim data melalui “{name}”?",
  "automation.request.personalWrite.message":
    "Koneksi pribadi Anda “{name}” akan mengirim data ke luar ruang kerja, ke {address}.",
};
