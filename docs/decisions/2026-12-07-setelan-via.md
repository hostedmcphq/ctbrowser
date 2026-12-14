# 2026-12-07 · Setelan ala Via: filter sendiri, user agent, privasi, gambar, toolbar, desain

Versi 1.2 · 7 Desember 2026 · dibangun (§8: keputusan saat membangun, ukuran); versi 1.1 disetujui pemilik beserta keputusan §7 ("ya setuju semua"). Semua pilihan dibuat Claude atas permintaan pemilik ("pilih mana yang terbaik"). Dikerjakan **setelah rebrand CTBrowser**; nama paket di kode nanti `com.ctbrowser`.

## 1. Tujuan

Pemilik meminta setelan Via Browser dibandingkan dengan milik kita memakai REA. APK `mark.via.gp` ditarik dari HP dan dibaca statis. Via punya beberapa kontrol yang tidak kita punya. Pemilik menjawab "ya rencanakan" untuk lima prioritas yang Claude usulkan:

1. Filter milik pengguna, "tandai iklan" (memilih elemen di halaman), dan blokir domain atau link dari tekan lama.
2. User agent per situs, dengan preset.
3. Hapus data saat keluar, blokir WebRTC, Global Privacy Control (GPC).
4. Blokir gambar dan hemat data.
5. Toolbar yang sembunyi saat menggulir.

Bacaan Claude atas alasannya: pengguna browser ringan seperti Via memakai kontrol ini setiap hari. CTBrowser harus tidak kalah di sana, dan tetap lebih unggul di privasi (Secure DNS, laporan privasi, HTTPS-first, kunci incognito).

Sukses berarti:
- Elemen iklan bisa disembunyikan dari menu halaman dalam tiga tap, dan tetap tersembunyi di kunjungan berikutnya.
- Domain iklan bisa diblokir dari tekan lama pada link atau gambar dalam dua tap.
- User agent satu situs bisa diganti dari setelan situs, dan halaman langsung memuat ulang dengan user agent itu.
- Hapus data saat keluar bekerja di Android dan iOS. Batas iOS dijelaskan di §3.
- Dengan "Gambar: hanya di Wi-Fi", tidak ada gambar yang diunduh lewat data seluler.
- Toolbar sembunyi saat menggulir tanpa membuat isi halaman melompat.
- Ukuran APK arm64 release naik paling banyak 30 KB.

## 2. Sasaran, bukan sasaran, anti-sasaran

**Sasaran.** Lima kelompok di §1, di Android dan iOS. Logika filter dan setelan berada di core Rust.

**Bukan sasaran (dimiliki Via, tidak sekarang):**
- Userscript, pengelola kata sandi, sinkronisasi (WebDAV), ekspor terenkripsi.
- Terjemahan, baca keras (TTS), AI, QR, cari dengan gambar, mode game.
- Log jaringan dan sniffer media.
- Kustomisasi menu dan toolbar, skin, font, CSS sendiri.
- Gestur volume untuk menggulir dan gestur video.
- Gestur geser untuk maju dan mundur di Android. Gestur ini bentrok dengan gestur Back sistem (§3). iOS sudah punya gestur ini (`allowsBackForwardNavigationGestures`).
- Pengecualian WebRTC per situs, dan "muat gambar halaman ini sekali".
- Impor dan ekspor "Filter saya" sebagai file. Teksnya bisa disalin dari editor.

**Anti-sasaran (gagal walau jalan):**
- Mematikan keamanan. Via punya "Abaikan peringatan sertifikat SSL" dan "Matikan safe browsing"; CTBrowser **tidak akan pernah** punya keduanya.
- Filter pengguna yang memperlambat halaman. Pengecekan tambahan ada di hot path `check` dan harus masuk anggaran ADR-16.
- Data pengguna hilang tanpa dia memilihnya. Hapus data saat keluar mati secara bawaan.
- Toolbar yang membuat isi halaman melompat, atau yang hilang bagi pengguna pembaca layar.
- Blokir WebRTC yang diam-diam merusak panggilan video. Mati secara bawaan, dengan peringatan di teks setelan.
- Filter atau setelan yang keluar dari HP. Semuanya lokal.
- Dependency baru atau aset baru.

## 3. Batas platform

- **Header di WebView.** Android WebView dan WKWebView hanya bisa menambah header pada muatan yang dimulai aplikasi (`loadUrl`, `load(request)`), seperti `DNT` sekarang (`TabWebViews.kt:308`, `Browser.swift:238`). Klik link dan subresource tidak bisa diberi header. Karena itu `Sec-GPC: 1` ikut pada muatan yang sama dengan `DNT`. Properti `navigator.globalPrivacyControl` dipasang di semua halaman dan frame.
- **Gestur Back Android.** Sejak Android 10, geser dari tepi layar adalah Back sistem. Gestur geser maju dan mundur di halaman akan bentrok, jadi tidak dibuat.
- **iOS tidak boleh keluar sendiri.** Apple tidak mengizinkan aplikasi menutup dirinya. Karena itu iOS tidak punya tombol Keluar, dan "hapus saat keluar" di iOS berarti hapus saat aplikasi mulai lagi setelah ditutup. Teks setelan iOS mengatakan begitu.
- **Daftar aturan WebKit.** WebKit menerapkan `ignore-previous-rules` hanya di dalam daftarnya sendiri (`rust/src/infra/adblock/content_rules.rs:9`). Karena itu aturan `@@` milik pengguna harus ikut di setiap chunk daftar utama. Mengubah pengecualian pengguna berarti mengompilasi ulang daftar utama di iOS, yang makan beberapa detik. Aturan blokir dan aturan sembunyi milik pengguna cukup masuk satu daftar kecil sendiri.
- **WebRTC.** WebView dan WKWebView tidak punya saklar WebRTC. Pemblokiran dilakukan dengan skrip document-start yang menghapus API-nya di semua frame. Iframe kosong (`about:blank`) yang dibuat halaman juga harus tertutup.
- **Gambar.** Android punya `WebSettings.blockNetworkImage`. iOS tidak punya, jadi pakai daftar aturan WebKit untuk `resource-type: image`. Di kedua platform, gambar `data:` tetap tampil karena tidak memakai jaringan.
- **Toolbar dinamis.** WKWebView punya `setMinimumViewportInset(_:maximumViewportInset:)` (iOS 15.5+) untuk bar yang muncul dan hilang. Android WebView tidak punya padanannya.

## 4. Pendekatan

**(1) Filter sendiri.**
- **A, dipilih:** lapisan engine kecil khusus aturan pengguna di core, dicek sebelum engine utama. Membangunnya hanya makan milidetik.
- **B, ditolak:** menambahkan `my-filters.txt` sebagai daftar ke rebuild penuh. Setiap aturan baru akan membangun ulang semua daftar, yang makan beberapa detik.
- **C, ditolak:** sembunyi elemen lewat CSS di platform saja. Tidak bisa memblokir domain di jaringan.

**(2) User agent.**
- **Dipilih:** field per situs, ditambah toggle "Situs desktop" per tab yang sudah ada.
- **Ditolak:** user agent global selain bawaan. User agent global yang tidak standar merusak banyak situs, dan "Situs desktop secara bawaan" sudah ada.

**(3) Hapus saat keluar.**
- **A, ditolak:** hanya lewat tombol Keluar. Data tertinggal kalau aplikasi diusap dari daftar recent.
- **B, ditolak:** hapus saat diusap dari recent (`onTaskRemoved`). Tidak andal dan tidak ada di iOS.
- **C, dipilih:** tombol Keluar di Android menghapus seketika, dan setiap cold start menghapus sebelum tab dipulihkan. Kedua platform tertutup.

**(4) Gambar.**
- **Dipilih:** setelan global Selalu / Hanya di Wi-Fi / Jangan, ditambah izin situs `images` (Default/Allow/Block) di setelan situs, sama seperti izin situs lain.

**(5) Toolbar.**
- **Dipilih:** sembunyi saat menggulir. Gestur geser ditolak karena alasan di §3.

## 5. Desain

### 5.1 Filter saya (core)

**Penyimpanan.** `my-filters.txt` disimpan di `FilterStore`, di direktori yang sama dengan daftar. Ia bukan baris di tabel `filter_lists`, jadi tidak dihitung sebagai daftar dan tidak ikut preset. Batasnya 10 000 baris; teks yang lebih panjang ditolak dengan pesan.

**API dispatcher:**

| Method | Argumen | Hasil |
|---|---|---|
| `adblock.myFilters` | | `{ text, rules }` |
| `adblock.setMyFilters` | `{ text }` | `{ rules, invalid: [{ line, text }] }` |
| `adblock.addMyFilter` | `{ rule }` | sama dengan `setMyFilters` |
| `adblock.removeMyFilter` | `{ rule }` | sama; untuk Undo |

`addMyFilter` tidak menambah baris yang sudah ada. Baris yang tidak valid tetap disimpan apa adanya (pengguna mungkin masih mengetiknya), tetapi tidak ikut dibangun, dan dilaporkan di `invalid`.

**Engine pengguna.** `AdblockService` punya engine kedua, `user: ArcSwapOption<Engine>`, yang dibangun dari `my-filters.txt`. Resource (scriptlet dan redirect) sama dengan engine utama. Engine ini dibangun saat start dan setiap kali teks berubah. Engine utama tidak disentuh.

**Urutan di `check`:**
1. Main frame: allow.
2. Situs dimatikan: allow.
3. Pengecualian halaman di salah satu engine: allow.
4. Engine pengguna: kalau `@@` cocok, allow (dicatat sebagai allowed). Kalau aturan blokir cocok, blokir.
5. Kalau tidak, engine utama seperti sekarang.

`check_navigation` mengikuti urutan yang sama, jadi aturan pengguna bisa menampilkan halaman diblokir. Pencatatan laporan privasi (`stats.request`) tidak berubah. Kosmetik (`cosmetic`, `hidden_selectors`, `hostScript`) adalah gabungan hasil kedua engine.

**iOS.** `content_rules` menulis `rules-user.json` dengan kunci sendiri, berisi aturan blokir dan `css-display-none` milik pengguna. Baris `@@` pengguna ditambahkan ke setiap chunk utama, jadi kunci utama ikut berubah dan daftar utama dikompilasi ulang (§3). Saat kompilasi, setelan Filter saya menunjukkan catatan "Menerapkan…".

**Tandai iklan (pemilih elemen).**
- Menu halaman mendapat item "Blokir elemen", aktif untuk halaman http(s).
- Overlay JS (sekitar 3 KB) disuntikkan saat dibutuhkan, tidak di setiap halaman. Di iOS overlay berjalan di `WKContentWorld` tersendiri. Di Android ia berjalan di dunia halaman, karena WebView tidak punya dunia terpisah.
- Pengguna mengetuk sebuah elemen, dan elemen itu disorot.
- Panel bawah native berisi selector yang terbaca, jumlah elemen yang cocok, serta tombol Lebih besar (naik ke induk), Lebih kecil (kembali ke anak), Blokir, dan Batal.
- Back dan Batal menutup panel tanpa menyimpan.
- Blokir menyimpan `host##selector`, dengan host halaman tanpa `www.`, lalu elemen langsung hilang. Snack bar "Elemen diblokir · Urungkan" muncul.

**Tekan lama.**
- Pada link atau gambar yang host-nya bukan situs halaman (beda registrable domain), menu mendapat "Blokir domain <host>". Setelah itu, permintaan ke host itu dan membuka link ke host itu sama-sama diblokir.
- Pada link, menu juga mendapat "Blokir link", yang memblokir alamat persis itu.
- Situs halaman itu sendiri tidak ditawarkan, supaya pengguna tidak merusak situs yang sedang dibuka.
- Snack bar: "Ditambahkan ke Filter saya · Urungkan".

**Editor.**
- Setelan › Pemblokir iklan › "Filter saya" membuka editor teks monospace dengan jumlah aturan dan tombol Simpan.
- Baris yang tidak valid didaftar di bawah editor dengan nomor barisnya.
- Tautan "Cara menulis aturan" membuka halaman sintaks uBlock/AdGuard di tab baru.

### 5.2 User agent per situs

**Data.** `SiteSettings.user_agent: String`, dengan nilai `""` (bawaan), `desktop`, `iphone`, `android`, atau `custom:<teks>`. Migrasi `0005_site_ua_images.sql` menambah kolom `user_agent TEXT NOT NULL DEFAULT ''` dan `images` (izin situs, §5.5).

**UI.**
- Setelan situs mendapat baris "User agent". Barisnya membuka pilihan Bawaan, Desktop, iPhone, Android, atau Kustom… (kolom teks).
- Setelah dipilih, halaman situs itu dimuat ulang.

**String preset.**
- `desktop` adalah user agent yang dipakai mode desktop sekarang.
- `iphone` dan `android` adalah string Safari iOS dan Chrome Android terbaru. Di platformnya sendiri, string diturunkan dari user agent bawaan perangkat.
- Builder menaruh preset di satu tempat yang diperbarui bersama rilis.

**Penerapan.**
- Android: `applySite` (`TabWebViews.kt:375`) mengatur `userAgentString` sebelum memuat, di tempat yang sama dengan mode desktop. Kalau `WebViewFeature.USER_AGENT_METADATA` didukung, metadata client hints ikut diatur supaya `Sec-CH-UA-*` sesuai dengan user agent.
- iOS: `customUserAgent` diatur sebelum navigasi main frame. Kalau nilainya harus berubah saat navigasi sudah berjalan, navigasi itu dibatalkan lalu dimuat ulang dengan user agent baru. Ini hanya terjadi saat pindah ke situs dengan user agent berbeda.

**Prioritas.** Toggle "Situs desktop" pada tab menang atas user agent situs, karena itu tindakan langsung pengguna di tab itu. User agent situs menang atas "Situs desktop secara bawaan".

### 5.3 Hapus data saat keluar

**Setelan.**
- Setelan › Privasi › "Hapus data saat keluar", mati secara bawaan.
- Kalau dinyalakan, pengguna memilih jenisnya: Tab terbuka, Riwayat, Cookie dan data situs, Gambar dan file cache. Semuanya tercentang secara bawaan.
- Ketiga jenis terakhir memakai kode yang sudah ada di layar Hapus data penjelajahan, dengan rentang "Semua waktu".
- Field `Settings`: `clear_on_exit: bool` dan `clear_on_exit_types: String` (daftar dengan koma: `tabs,history,cookies,cache`).

**Android.**
- Kalau setelan ini nyala, menu utama mendapat "Keluar".
- Keluar menampilkan "Menghapus…", menghapus jenis terpilih, lalu `finishAndRemoveTask()`.
- Setiap cold start, kalau setelan ini nyala, data dihapus sebelum tab dipulihkan dan sebelum WebView mana pun memuat.

**iOS.**
- Tidak ada Keluar (§3); penghapusan terjadi di cold start saja.
- Subjudul setelan: "Dihapus saat CTBrowser dibuka lagi setelah ditutup."

"Tab terbuka" juga mengosongkan daftar tab yang baru ditutup dan melewati pemulihan sesi.

### 5.4 Privasi: GPC, WebRTC, X-Requested-With

**GPC.**
- `Settings.gpc: bool`, nyala secara bawaan.
- Teks setelan: "Minta situs tidak menjual atau membagikan data saya (Global Privacy Control)".
- `Sec-GPC: 1` dikirim pada muatan yang sama dengan `DNT` (§3).
- `navigator.globalPrivacyControl` bernilai `true` di semua frame lewat skrip document-start: `HostScripts` di Android, dan `WKUserScript` dengan `forMainFrameOnly: false` di dunia halaman di iOS.

**WebRTC.**
- `Settings.block_webrtc: bool`, mati secara bawaan.
- Judul setelan: "Blokir WebRTC". Subjudul: "Menyembunyikan alamat IP Anda dari situs. Panggilan video di browser tidak akan bisa dipakai."
- Skrip document-start di semua frame menghapus `RTCPeerConnection`, `webkitRTCPeerConnection`, dan `RTCDataChannel`.
- Iframe kosong buatan halaman juga tertutup (§3).
- Izin kamera dan mikrofon tidak berubah.

**X-Requested-With, Android saja.**
- Setelah rebrand, WebView bisa mengirim `X-Requested-With: com.ctbrowser`, yang memberi tahu setiap situs aplikasi apa yang dipakai.
- Kalau `WebViewFeature.REQUESTED_WITH_HEADER_ALLOW_LIST` didukung, daftar izinnya dikosongkan, sehingga header tidak dikirim ke situs mana pun.
- Ini selalu nyala, tanpa saklar.

### 5.5 Gambar

**Setelan global.** `Settings.images: String` dengan nilai `always`, `wifi`, atau `never`; bawaannya `always`. Teks pilihan: Selalu / Hanya di Wi-Fi / Jangan. Letaknya di Setelan › Setelan situs, di samping bawaan Pop-up dan Suara (`SiteSettings.kt:79`), sebagai baris pilihan.

**Izin situs.** Izin `images` (Default/Allow/Block) di setelan situs.

**Aturan efektif.**
1. Izin situs Allow atau Block menang.
2. Kalau tidak ada: `never` berarti blokir.
3. `wifi` berarti blokir saat jaringan berbayar. Android memakai `ConnectivityManager.isActiveNetworkMetered`. iOS memakai `NWPath.isExpensive || isConstrained`. Hotspot dari HP lain dihitung sebagai data seluler, karena memang biasanya data seluler.

**Penerapan.**
- Android: `blockNetworkImage` di `applySite`. Saat jaringan berganti, nilainya diperbarui untuk WebView yang hidup.
- iOS: daftar aturan `images` (`resource-type: image`), dengan `if-domain` untuk Block per situs atau `unless-domain` untuk Allow per situs. Daftar ini dipasang dan dilepas saat jaringan berganti.
- Halaman yang sudah terbuka tidak dimuat ulang. Gambar berikutnya mengikuti setelan baru.

### 5.6 Toolbar sembunyi saat menggulir

**Setelan.** `Settings.hide_toolbar_on_scroll: bool`, nyala secara bawaan. Letaknya di Setelan › Tampilan.

**Perilaku.**
- Menggulir ke bawah lebih dari 8 dp menyembunyikan bar browser (atas atau bawah, sesuai `address_bar_bottom`).
- Menggulir ke atas memunculkannya lagi.
- Ruang yang dilepas bar dipakai halaman.

**Bar selalu tampil:**
- Di puncak halaman.
- Saat halaman mulai dimuat, dan di halaman error.
- Saat ganti tab.
- Saat omnibox atau cari di halaman dibuka, atau keyboard terbuka.
- Di halaman yang lebih pendek dari layar ditambah tinggi bar.
- Saat TalkBack atau VoiceOver aktif.

**Syarat cara kerja:**
- WebView tidak di-layout ulang di setiap frame.
- Isi di bawah jari tidak melompat saat bar selesai bergerak.
- Elemen `position: fixed` di bawah halaman tidak tertutup bar yang tampil.

**iOS.** WebView mengisi layar di belakang bar, dengan `setMinimumViewportInset(_:maximumViewportInset:)` dan `scrollView.contentInset` mengikuti posisi bar.

**Android.**
- Bar dan WebView digeser (`translationY`) bersama selama menggulir.
- Saat gulir berhenti, WebView di-layout ulang sekali.
- Celah sementara diwarnai dengan warna latar halaman.
- Builder mengukur frame yang tersendat di emulator dengan cara yang sama dengan pengukuran sebelumnya.
- Kalau celahnya terlihat mengganggu, builder memilih cara lain yang memenuhi syarat di atas, lalu mencatat keputusannya.

### 5.7 Teks, dokumen, ukuran

- **Teks.** Semua teks UI baru masuk semua bahasa aplikasi dengan pola kunci yang ada. Tidak ada em dash. Terjemahan menunggu tinjauan penutur asli, seperti teks sebelumnya.
- **Dokumen yang diperbarui:**
  - 02: migrasi 0005.
  - 03: method dispatcher baru dan field `Settings`/`SiteSettings`.
  - 06: baris implementasi.
  - 07 §13: filter pengguna, skrip di semua frame, X-Requested-With.
  - 09 §11.4: baris fitur.
  - 10: komponen panel pemilih dan editor.
- **Ukuran.** Target paling banyak +30 KB pada APK arm64 release, diukur dan dilaporkan.

## 6. Diserahkan ke builder

- **Selector pemilih elemen.** `#id` kalau id-nya tidak tampak acak. Kalau tidak, tag ditambah kelas yang stabil. Jalur `nth-of-type` paling banyak empat tingkat.
- **Sintaks filter.** Builder memilih sintaks untuk "Blokir domain" yang ikut memblokir navigasi dokumen di adblock 0.13.5, dibuktikan dengan test.
- **String preset user agent** dan tempat menyimpannya.
- **iOS: pergantian user agent.** Cara membatalkan dan memuat ulang navigasi saat user agent harus berganti.
- **Android: cara toolbar,** dalam batas syarat §5.6.
- **Kunci teks dan fixture test.**
- **Pembagian task.** Saran Claude, satu task per kelompok:
  1. Core: Filter saya, `SiteSettings`, dan `Settings`.
  2. Filter Android.
  3. Filter iOS.
  4. User agent.
  5. Hapus saat keluar.
  6. Privasi.
  7. Gambar.
  8. Toolbar Android.
  9. Toolbar iOS.
  10. Dokumen.

## 7. Keputusan Claude yang perlu dicek pemilik

1. Hapus saat keluar memakai cara C: Keluar di Android menghapus seketika, dan setiap cold start menghapus. Mati secara bawaan.
2. iOS tidak punya tombol Keluar; data dihapus saat aplikasi dibuka lagi.
3. GPC nyala secara bawaan.
4. Blokir WebRTC mati secara bawaan, dengan peringatan bahwa panggilan video berhenti bekerja.
5. Toolbar sembunyi saat menggulir nyala secara bawaan, seperti Chrome.
6. Aturan pengguna menang atas daftar bawaan: `@@` milik pengguna membuka blokir, dan blokir milik pengguna tetap memblokir.
7. User agent hanya per situs; tidak ada user agent global. Toggle Situs desktop di tab menang.
8. "Hanya di Wi-Fi" berarti jaringan tidak berbayar. Hotspot HP dihitung data seluler.
9. Semua jenis hapus saat keluar tercentang secara bawaan.
10. X-Requested-With selalu dihapus di Android, tanpa saklar.
11. "Blokir domain" tidak ditawarkan untuk situs halaman itu sendiri.
12. Tidak ada gestur geser maju dan mundur di Android.

## 8. Hasil pembangunan (7 Desember 2026)

Dibangun di Android dan iOS, satu task per kelompok seperti §6, dengan tes yang gagal dulu lalu lulus (ledger `.superpowers/sdd/2026-12-07-setelan-via/progress.md`). Keputusan yang diambil builder:

- **Keputusan §7 nomor 10 tidak bisa dipenuhi.** Chromium membatalkan penghapusan `X-Requested-With`, dan header itu kini dikirim lagi di semua request. `setRequestedWithHeaderOriginAllowList` sudah deprecated dan dibatasi di androidx.webkit 1.18 (lint `RestrictedApi` menggagalkan build release), jadi panggilannya dibuang. Situs tetap melihat `X-Requested-With: com.ctbrowser`, seperti di browser WebView lain.
- **Header GPC** hanya ikut muatan yang dimulai browser, seperti `DNT`; subresource dan request halaman membawa sinyal JavaScript.
- **Blokir WebRTC** juga membersihkan frame sama-origin yang dibuat halaman (iframe kosong tidak mendapat skrip sendiri di Android) lewat kait penyisipan DOM, `innerHTML`/`outerHTML`, dan getter `contentWindow`/`contentDocument`.
- **Gambar di iOS** memakai satu daftar WebKit tetap (`images-v1`, `resource-type: image`, `^https?://`) yang dipasang atau dilepas per tab saat navigasi, seperti daftar adblock, bukan daftar `if-domain`/`unless-domain` yang dibangun ulang per situs. Efeknya sama karena `if-domain` juga mencocokkan situs halaman. Pilihan global yang berubah berlaku tanpa memuat ulang halaman; izin per situs tetap memuat ulang saat layar ditutup.
- **Toolbar di iOS** memakai cara yang sama dengan Android (geser selama menggulir, satu perubahan layout saat berhenti, bar memudar), bukan `setMinimumViewportInset` dengan `contentInset` per frame. Satu aturan teruji di dua platform; elemen `position: fixed` tetap di atas bar yang tampil karena halaman di-layout di sampingnya. Di iOS hanya jari dan fling-nya yang menggerakkan bar.
- **Celah sementara** saat bar atas bergerak memakai warna `paper` browser, bukan warna latar halaman (WebView tidak memberi warna halaman yang andal).
- **Ikon** memakai yang sudah ada (Exit `ic_delete_sweep`, WebRTC `ic_wifi_off`, toolbar `ic_expand_more`; SF Symbols di iOS); tidak ada aset baru.

Ukuran unduhan APK arm64 `prodRelease` (`tool/size_report.py --download`): 2.996.526 B sebelum Task 1, 2983 KB (± 3.054.600 B) sesudah Task 9, naik ± 58 KB. Anggaran §1 (+30 KB) terlewati; kenaikan terbesar dari string 13 bahasa di `resources.arsc` (disimpan tanpa kompresi di APK) dan kode Kotlin. Pemilik meminta app dikecilkan lagi sesudah fitur ini (target di bawah 2,5 MB, lebih baik di bawah 2 MB). Pemangkasan kedua (09 §8.4, langkah 4 dan 5) menurunkannya ke 2808 KB, di bawah dasar sebelum Task 1.

Belum diuji di perangkat: alur Exit, user agent di Android, sakelar jaringan berbayar, dan rasa toolbar saat menggulir (tersendat, lompatan, elemen tetap). Semuanya menunggu Redmi pemilik.

