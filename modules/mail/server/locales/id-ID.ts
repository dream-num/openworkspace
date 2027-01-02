export default {
  "mail.ability.unsupported": "Penyedia email ini tidak mendukung fitur ini.",
  "mail.ability.offline": "Server email organisasi Anda belum disiapkan atau tidak merespons.",
  "mail.ability.noHosting": "Instalasi ini tidak mendukung server email yang dihosting sendiri.",
  "mail.ability.retained": "Kotak surat yang dipertahankan ini hanya dapat dibaca.",
  "mail.access.blocked": "Administrator organisasi Anda menonaktifkan akses {protocol} eksternal.",
  "mail.access.guidance":
    "Gunakan {protocol} melalui TLS (port {port}) dengan alamat email lengkap dan sandi aplikasi.",
  "mail.ai.enableAssistant": "Instal model AI dan aktifkan asisten AI di Email.",
  "mail.ai.enableWriting": "Instal model AI dan aktifkan bantuan penulisan di Email.",
  "mail.gmail.sendAs": "Siapkan alamat pengirim lain di Gmail.",
  "mail.gmail.push":
    "Saat Email terbuka, sistem memeriksa pesan baru di Gmail secara berkala tanpa menggunakan Cloud Pub/Sub.",
  "mail.gmail.manageAccounts": "Kelola akun Gmail di Google.",
  "mail.gmail.body":
    "Gmail tidak dapat mencari isi pesan saja. Gunakan “Memuat kata-kata” untuk mencari di seluruh pesan.",
  "mail.imap.sharedMailboxes": "Ruang kerja tidak dapat menemukan kotak surat bersama melalui IMAP.",
  "mail.imap.sendAs": "Server SMTP menentukan alamat pengirim yang dapat Anda gunakan.",
  "mail.imap.threadHistory":
    "IMAP membaca pesan satu per satu dan tidak dapat memastikan apakah percakapan sudah memiliki balasan.",
  "mail.imap.push": "Server ini tidak mendukung IMAP IDLE. Pesan baru diperiksa secara berkala.",
  "mail.imap.manageAccounts": "Administrator server mengelola akun ini.",
  "mail.imap.drafts": "Server IMAP tidak memiliki folder Draf.",
  "mail.imap.labels": "IMAP menyimpan setiap pesan dalam satu folder pada satu waktu dan tidak mendukung label.",
  "mail.imap.archive": "Pengarsipan memerlukan IMAP MOVE dan folder Arsip.",
  "mail.imap.trash": "Penghapusan memerlukan IMAP MOVE dan folder Sampah.",
  "mail.imap.hasAttachment": "IMAP tidak dapat memfilter pesan berdasarkan ada tidaknya lampiran.",
  "mail.imap.reconnect":
    "Pilih “Tambahkan kotak surat lain”, lalu “Email lain (IMAP)” untuk menghubungkan kembali dan memeriksa fitur server.",
  "mail.microsoft.push":
    "Saat Email terbuka, sistem memeriksa pesan baru secara berkala tanpa menggunakan notifikasi Microsoft Graph.",
  "mail.microsoft.manageAccounts": "Kelola kotak surat dan pengaturan berbagi di Microsoft 365.",
  "mail.microsoft.labels":
    "Microsoft 365 menggunakan folder dan kategori. Kategori tidak dapat digunakan sebagai label di sini.",
  "mail.accounts.application":
    "Organisasi belum menyiapkan aplikasi di {provider}. Administrator dapat menyiapkannya di Administrasi › Aplikasi › Email.",
  "mail.accounts.disabled": "Administrator organisasi Anda menonaktifkan akun email eksternal.",
  "mail.accounts.imap":
    "Organisasi belum mengizinkan server IMAP apa pun. Administrator dapat menentukannya di Administrasi › Aplikasi › Email.",
  "mail.accounts.providerDisabled": "Organisasi tidak mengizinkan koneksi kotak surat di sini.",
  "mail.accounts.secrets": "Server ini tidak menyimpan rahasia terenkripsi.",
  "mail.delivery.gmail": "Gmail tidak memberi tahu apa yang terjadi pada pesan setelah menerimanya.",
  "mail.delivery.imap": "SMTP hanya mengonfirmasi server menerima pesan, tanpa melaporkan apa yang terjadi setelahnya.",
  "mail.delivery.microsoft": "Microsoft Graph tidak memberi tahu apa yang terjadi pada pesan setelah menerimanya.",
  "mail.delivery.missingRecord":
    "Ruang kerja tidak memiliki catatan pengiriman pesan ini. Pesan tidak dikirim melalui ruang kerja atau masa penyimpanan catatan pengiriman organisasi telah berakhir.",
  "mail.gateway.connected": "Terhubung ke {host}:{port} ({security}).",
  "mail.gateway.disabled": "Gateway email keluar dinonaktifkan.",
  "mail.gateway.failed": "Tidak dapat membuat koneksi SMTP ke gateway yang dikonfigurasi.",
  "mail.gateway.host": "Tetapkan nama host gateway email keluar.",
  "mail.gateway.hostedOnly": "Pilih domain yang dihosting di server email organisasi ini.",
  "mail.gateway.loopback": "SMTP tanpa enkripsi hanya diizinkan untuk alamat loopback dalam mode pengujian.",
  "mail.gateway.refused": "Gateway menolak kredensial SMTP yang dikonfigurasi.",
  "mail.gateway.signedIn": "Terhubung dan login ke {host}:{port} ({security}).",
  "mail.import.disabled": "Administrator organisasi Anda menonaktifkan impor email pribadi.",
  "mail.import.notify.ended": "{actor} mengakhiri migrasi kotak surat Anda.",
  "mail.import.notify.started": "{actor} mulai menyalin kotak surat Anda.",
  "mail.outbound.problem.credentials": "Alamat server email bawaan tidak boleh memuat kredensial.",
  "mail.outbound.problem.empty": "Alamat server email bawaan tidak boleh kosong.",
  "mail.outbound.problem.local":
    "Pengujian lokal hanya berjalan di mesin ini. Gunakan 127.0.0.1, localhost, atau soket unix://.",
  "mail.outbound.problem.noAnswer": "Server email bawaan organisasi tidak merespons: {detail}",
  "mail.outbound.problem.noServer":
    "Organisasi tidak memiliki server email. Administrator dapat mengatur layanan bawaan di Administrasi › Aplikasi › Email.",
  "mail.outbound.problem.notReady": "Server email bawaan melaporkan bahwa layanan belum siap.",
  "mail.outbound.problem.protocol": "Server email bawaan diakses melalui unix://, HTTP, atau HTTPS.",
  "mail.outbound.problem.remote": "Gunakan HTTPS atau soket unix:// untuk mesin lain.",
  "mail.outbound.problem.socket":
    "Alamat unix:// harus memuat jalur soket absolut seperti unix:///var/run/open-workspace-mail.sock.",
  "mail.outbound.problem.space": "Alamat server email bawaan tidak boleh berisi spasi.",
  "mail.outbound.problem.syntax": "Alamat server email bawaan tidak valid.",
  "mail.outbound.problem.unset":
    "Alamat server email belum diatur. Administrator dapat mengaturnya di Administrasi › Aplikasi › Email.",
  "mail.sync.arrival": "Anda menerima email baru.",
  "mail.welcome.guide": "Baca panduan memulai",
  "mail.welcome.hello": "Saya Agen ruang kerja Anda.",
  "mail.welcome.invite": "Undang rekan kerja",
  "mail.welcome.people": "Cari rekan kerja",
  "mail.welcome.phone": "Buka ruang kerja di ponsel",
  "mail.welcome.subject": "Selamat datang di Open Workspace Anda",
  "mail.welcome.work":
    "Setelah administrator menghubungkan model, buka Agen untuk membaca file yang Anda unggah, menyusun agenda minggu ini, atau menulis draf undangan untuk tim.",
  "mail.refusal.notConnected": "Anda belum menghubungkan kotak surat {address}.",
  "mail.refusal.gmailShared":
    "Gmail tidak menampilkan daftar kotak surat yang dibagikan kepada Anda. Masukkan alamat kotak suratnya.",
  "mail.refusal.mailbox": "Anda tidak memiliki akses ke kotak surat {address}.",
  "mail.refusal.draft": "Pesan ini bukan draf.",
  "mail.refusal.shared": "Tidak ada kotak surat bersama {address}.",
  "mail.refusal.noMailbox":
    "Orang ini belum memiliki kotak surat di server email organisasi. Berikan kotak surat terlebih dahulu.",
};
