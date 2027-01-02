export default {
  "models.learning.proposal.accept": "Terima",
  "models.learning.proposal.enable": "Terima dan aktifkan",
  "models.learning.proposal.decline": "Tolak",
  "models.learning.proposal.weekly":
    "Kami menyarankan jadwal setiap {weekday} pukul 09:00 ({zone}). Anda dapat mengubah waktunya di usulan kerja Anda sebelum mengaktifkan. “Terima dan aktifkan” menggunakan waktu pilihan Anda. “Terima” menyimpan draf nonaktif untuk nanti di Alur. “Tolak” tidak membuat alur.",
  "models.learning.proposal.weeklyTime": "Setiap {weekday} pukul {time} ({zone}).",
  "models.learning.proposal.saveDraft": "Simpan draf",
  "models.learning.proposal.enableWeekly": "Aktifkan setiap minggu",
  "models.learning.proposal.varying":
    "Waktunya bervariasi. Simpan draf sekarang atau pilih waktu sebelum mengaktifkan.",
  "models.learning.proposal.manual":
    "Pratinjau tidak membuat perubahan. Setiap eksekusi manual dapat mengajukan satu permintaan serta memberi tahu peninjau dan penerima salinan. Keputusan tetap di tangan manusia.\n{paths}",
  "models.learning.proposal.preview": "Pratinjau",
  "models.learning.proposal.saved": "Buka alur tersimpan",
  "models.learning.proposal.inactive": "Disimpan tanpa diaktifkan. Periksa langkah dan jadwal di Alur.",
  "models.learning.proposal.active": "Alur diaktifkan. Periksa pemicu dan langkah di Alur.",
  "models.learning.proposal.route": "Tinjau alur persetujuan dari {count} permintaan",
  "models.learning.proposal.pair":
    "Pilih keterampilan manual, jadwal, atau keduanya. Setiap pilihan memerlukan persetujuan Anda.",
  "models.connect.key": "Penyedia menolak kunci (401). Tidak ada data yang disimpan. Periksa kunci API lalu coba lagi.",
  "models.connect.denied":
    "Penyedia menolak akses (403). Tidak ada data yang disimpan. Periksa apakah kunci memiliki izin untuk menggunakan model ini.",
  "models.connect.limit":
    "Penyedia membatasi frekuensi permintaan (429). Tidak ada data yang disimpan. Coba lagi nanti.",
  "models.connect.status":
    "Penyedia mengembalikan kode HTTP {status}. Tidak ada data yang disimpan. Periksa alamat API dan akses ke model.",
  "models.connect.failed":
    "Koneksi ke model tidak dapat diverifikasi. Tidak ada data yang disimpan. Periksa alamat API dan jaringan, lalu coba lagi.",
  "models.connect.noChat":
    "{provider} tidak menawarkan model chat. Tidak ada data yang disimpan. Pilih penyedia lain atau tambahkan koneksi secara manual.",
  "models.connect.noAnswer":
    "{model} mengembalikan jawaban kosong. Tidak ada data yang disimpan. Coba penyedia lain atau tambahkan koneksi secara manual.",
  "models.feature.allOff": "Semua penggunaan {name} dinonaktifkan.",
  "models.feature.changed": "Rekomendasi berubah. Tinjau kembali fitur AI yang tersedia.",
  "models.feature.noModel":
    "Belum ada model yang dipilih untuk mendukung {name}. Administrator dapat memilihnya di Konsol admin › Aplikasi › Model dan kebijakan AI › Fitur.",
  "models.feature.off":
    "{name} dinonaktifkan untuk organisasi Anda. Administrator dapat mengaktifkannya di Konsol admin › Aplikasi › Model dan kebijakan AI › Fitur.",
  "models.feature.queues":
    "Server ini tidak menjalankan antrean (WORKSPACE_WORKER nonaktif), padahal model dipanggil melalui antrean.",
  "models.feature.withheld":
    "Penerapan ini tidak menawarkan {name}. Administrator dapat menyediakannya dengan menghapus {id} dari {setting}.",
  "models.learning.erasure.notify.body":
    "Seorang kontributor meminta penghapusan data pembelajaran yang termasuk dalam {count, plural, other {# rilis yang diekspor}} ({releases}). Rilis mendatang akan mengecualikan data tersebut; model eksternal yang sudah terlatih perlu dilatih ulang.",
  "models.learning.erasure.notify.title": "Penghapusan data pembelajaran memengaruhi rilis set data yang diekspor",
  "models.learning.proposal.flow.body":
    "Anda menjalankan {label} setiap {weekday} selama {count, number} minggu berturut-turut. Tinjau dan terima usulan di Data pembelajaran Anda untuk membuat draf alur terjadwal.",
  "models.learning.proposal.flow.friday": "Jumat",
  "models.learning.proposal.flow.monday": "Senin",
  "models.learning.proposal.flow.saturday": "Sabtu",
  "models.learning.proposal.flow.sunday": "Minggu",
  "models.learning.proposal.flow.thursday": "Kamis",
  "models.learning.proposal.flow.title": "Anda menyusun {label} setiap {weekday}. Buat alur?",
  "models.learning.proposal.flow.tuesday": "Selasa",
  "models.learning.proposal.flow.wednesday": "Rabu",
  "models.member.denied": "Model pribadi tidak dapat diakses. Periksa kebijakan organisasi atau buka kembali setelan.",
  "models.member.failed": "Model pribadi tidak dapat diverifikasi atau dijangkau. Periksa kunci dan model.",
  "models.provider.degraded.body":
    "Penyedia model untuk {use} saat ini tidak tersedia. Aturan rutin tetap berjalan tanpa model AI.",
  "models.provider.degraded.title": "Model AI tidak tersedia, hanya aturan yang aktif",
  "models.provider.limited.body":
    "Penyedia membatasi frekuensi permintaan ke model untuk {use} (429). Coba lagi nanti. Otomatisasi berbasis aturan tetap berjalan.",
  "models.provider.limited.title": "Frekuensi permintaan ke model AI dibatasi sementara",
  "models.release.guardrail.breach.body":
    "Batas proses atau perhatian terlampaui dan peluncuran di departemen dibatalkan sekaligus. Lihat riwayat rilis AI untuk detailnya.",
  "models.release.guardrail.breach.title": "P0: Rilis AI {release} dibatalkan secara otomatis",
  "models.refusal.choice": "Anda tidak dapat lagi memilih {model}. Pilih model lain.",
  "models.refusal.evaluateFirst": "Evaluasi model ini sebelum mempromosikannya.",
  "models.refusal.tidy": "Organisasi Anda tidak mengaktifkan perapian teks dikte untuk input suara apa pun.",
  "models.learning.proposal.open": "Buka data pembelajaran Anda",
  "models.learning.erasure.open": "Buka data pembelajaran",
  "models.release.open": "Buka rilis AI",
  "models.provider.open": "Buka koneksi AI",
  "models.release.guardrail.breach.share":
    "{measure, select, firstPassYield {Rasio keberhasilan pada upaya pertama} overdueShare {Proporsi keterlambatan} discardRate {Tingkat pembuangan} cardConfirmRate {Tingkat konfirmasi kartu} escalationRate {Tingkat eskalasi P0} detailOpenRate {Tingkat pembukaan detail} badFeedbackRate {Persentase penilaian “Buruk”} other {{measure}}}{scope, select, process { · {process}} other {}}: {value, number, ::percent .#} (batas {limit, number, ::percent .#})",
  "models.release.guardrail.breach.number":
    "{measure, select, cycleTime {Waktu siklus dalam menit} costPerCase {Biaya per kasus dalam USD} satisfaction {Skor kepuasan} throughput {Kasus per orang per minggu} p0Alerts {Peringatan P0 per orang per hari} timeToDecision {Waktu hingga keputusan dalam menit} other {{measure}}}{scope, select, process { · {process}} other {}}: {value, number} (batas {limit, number})",
  "models.refusal.replayBudget":
    "Pemutaran ulang ini akan memakan biaya sekitar {cost}, dan sisa anggaran pemutaran ulang bulan ini {left}. Administrator dapat menaikkan anggarannya.",
};
