# 07 · Security

Versi 1.16 · 31 Desember 2026 · berjalan (§6: laporan situs rusak, §13: kanal skrip hemat data; versi 1.15 — §3: cache disk incognito, §13: hemat data; versi 1.14 — §3.1: isolasi profil; versi 1.13 — §12: Secure DNS desktop; versi 1.12 — §13: setelan ala Via, docs/decisions/2026-12-07-setelan-via.md; versi 1.11 — rebrand CTBrowser, docs/decisions/2026-12-07-rebrand-ctbrowser.md: nama, paket, mapping R8 di `~/.config/ctbrowser`; versi 1.10 — §13: laporan privasi dan view source; versi 1.9 — §6: kebijakan privasi di `ctbrowser.com`; versi 1.8 — `tool/check.sh rust-device` §8; versi 1.7 — halaman diblokir filter §13, identitas ke situs §6; versi 1.6 — minggu 16: halaman offline dengan path di-resolve, mode baca, hapus data situs, widget §13; versi 1.5 — menu tekan lama, paste and go, pintasan §13; versi 1.4 — izin situs terpasang §6, §13; versi 1.3 — cleartext untuk konten web, CI tanpa Dart; versi 1.2 — UI native, kanal JS lewat androidx.webkit, tanpa SDK crash: ADR-24, ADR-27; ancaman fitur halaman §13; versi 1.1 — Fase 0 selesai; versi 1.0 — 3 November 2026, draf)

Browser adalah app dengan permukaan serangan terbesar di ponsel pengguna: ia memuat kode dari siapa saja. Dokumen ini memetakan ancaman yang relevan untuk CTBrowser dan kontrol yang kita pasang. Render dan sandbox halaman adalah tanggung jawab WebView sistem (Chromium/WebKit) yang diperbarui lewat Play/App Store; kita tidak menambal engine (ADR-01).

---

## 1. Model ancaman

| Aset | Ancaman | Pelaku | Kontrol | Bagian |
|---|---|---|---|---|
| History, bookmark, cookie | Dibaca app lain atau backup | Malware, orang dengan akses fisik | Sandbox app, `allowBackup="false"` | §6 |
| Sesi incognito | Bocor ke history, cache, atau tab normal | Pengguna lain di perangkat yang sama | Tanpa tulis, tanpa cache, bersih saat ditutup | §3 |
| Kanal JS ↔ app | Halaman jahat mengirim pesan dengan data aneh atau memanggil antarmuka app | Situs web | Validasi argumen, kanal minimal, satu antarmuka hanya baca | §4 |
| Filter list | List dimanipulasi (MITM, akun upstream dibobol) untuk memblokir situs sah atau menyuntik scriptlet | Penyerang jaringan, upstream | HTTPS saja, validasi, scriptlet hanya dari resource bawaan | §5 |
| Hot path adblock | Request yang dibuat khusus membuat Rust panic atau regex lambat (ReDoS) | Situs web | `Allow` saat gagal, `catch_unwind`, regex engine linear | §5.3 |
| Unduhan | File berbahaya, nama file traversal | Situs web | `DownloadManager` sistem, sanitasi nama | §4.3 |
| Fitur halaman (izin, unggah file, layar penuh, autofill, offline, pintasan) | Situs meminta akses berlebihan atau meniru UI sistem | Situs web | Izin per situs dengan konfirmasi, pemilih file sistem, petunjuk keluar layar penuh | §13 |
| Keystore upload | Bocor → app palsu bisa diperbarui | Siapa saja yang mendapat file | Di `apps/android/`, di-`.gitignore`, 0600 | §8 |
| Reputasi | Phishing di dalam browser | Situs web | Safe Browsing WebView, indikator HTTPS | §4.2 |

Di luar lingkup: eksploit engine render (diperbaiki vendor WebView), perangkat yang sudah di-root.

---

## 2. Autentikasi pengguna — tidak berlaku (tanpa akun)

## 3. Isolasi incognito

| Kontrol | Mekanisme | Status |
|---|---|---|
| Tanpa history | `TabWebView` tidak memanggil `recordVisit` untuk tab incognito; Rust `HistoryService` tetap menolak bila diberi flag incognito (pertahanan ganda) | MVP |
| Tanpa sesi | Tab incognito tidak pernah masuk `tab_session` | MVP |
| Tanpa thumbnail di disk | Thumbnail incognito disimpan di memori saja | MVP |
| Tanpa cache | `cacheMode = LOAD_NO_CACHE` di WebView tab incognito. Itu hanya melarang membaca: selama tab incognito terbuka, WebView tetap menulis cache HTTP ke disk di dalam profil `ct_incognito`. Cache itu dibuang saat tab incognito terakhir ditutup (baris berikut). iOS dan desktop memakai penyimpanan di memori | MVP |
| Bersih saat ditutup | Tab incognito terakhir ditutup → profil `ct_incognito` dikosongkan seketika (`Profiles.endIncognito`): cookie, storage, service worker, Cache Storage, login HTTP (`WebStorageCompat.deleteBrowsingData`), dan berkas cache disk (`clearCache(true)`, karena penghapusan yang pertama hanya membuat cache tidak terbaca). Profil yang sudah kosong ditandai berkas `emptied.<nama>` dan foldernya dihapus tak lama sesudah start berikutnya (`Profiles.sweep`): `ProfileStore.deleteProfile` hanya berhasil sebelum profil itu dipakai di proses yang sama. Bila app dibunuh saat incognito terbuka, start berikutnya mengosongkannya dan start sesudahnya menghapus foldernya. WebView baru mencatat nama profil baru beberapa detik sesudah berkasnya ada; bila app dibunuh di antaranya, profil itu tidak terdaftar, dan WebView memberikan foldernya ke profil baru berikutnya. Karena itu app menandai sendiri profil yang dipakai dengan berkas `used.<nama>`, dan start berikutnya juga mengosongkan yang hanya dikenal dari tanda itu. Sampai versi 1.0.4 cache disk itu tertinggal, karena kegagalan `deleteProfile` tidak diperiksa (63 MB di ponsel uji). Diperbaiki 19 Desember 2026; tes `IncognitoTest.closingTheLastIncognitoTabTakesItsPagesOffTheDisk` mencari isi halaman di semua berkas WebView, `WebDataTest` memeriksa service worker, Cache Storage, login HTTP, dan profil yang dilupakan WebView | Fase 3 (ADR-23) |
| Saran pencarian mati | `OmniboxStore` tidak meminta saran jarak jauh di incognito | MVP |
| Screenshot | `FLAG_SECURE` pada window saat tab incognito aktif (pengalih tab dan recents tidak menampilkan isi) | MVP |
| Isolasi cookie penuh | Profil WebView `ct_incognito` lewat `WebViewCompat.setProfile` sebelum WebView dipakai (ADR-23); di era Flutter lewat patch fork #5 | Fase 3 (ADR-23) |
| Unduhan | Tetap masuk folder Download sistem; dialog memberi tahu sebelum mulai | MVP (09 §6.3) |

### 3.1 Isolasi profil (ADR-35)

Profil memisahkan akun dan data, bukan kunci: siapa pun yang memegang perangkat dapat membuka semua profil. Tidak ada PIN.

| Kontrol | Mekanisme |
|---|---|
| Cookie, storage, cache | Satu penyimpanan WebView per profil (Android `ProfileStore`, Apple `WKWebsiteDataStore(forIdentifier:)`). Kegagalan membuka penyimpanan profil tidak pernah jatuh ke penyimpanan Utama |
| Riwayat, bookmark, unduhan, izin situs, sesi | Satu database per profil (02 §1); sesi yang terlambat disimpan untuk profil lain ditolak core |
| Sertifikat dan halaman http yang disetujui | Diingat per proses dan dilupakan saat pindah profil |
| Id profil | Hanya UUID huruf kecil yang diterima, karena id menjadi nama folder |
| Hapus profil | Konfirmasi dulu; database, thumbnail, dan data web terhapus, sisa dibersihkan saat start |
| Clear browsing data | Hanya profil aktif; "Clear data on exit" berlaku untuk semua profil |

## 4. Keamanan WebView dan bridge

### 4.1 Kanal JavaScript

- Empat kanal (03 §10.3): skrip dokumen per host (app → halaman), `ctGeneric` dan `ctMeta` (`WebViewCompat.addWebMessageListener`, halaman → app), dan satu `@JavascriptInterface` `__ctNative` dengan satu metode `cosmetic(url)`.
- `__ctNative` adalah satu-satunya `addJavascriptInterface`, dipakai karena skrip cadangan redirect butuh jawaban sinkron sebelum skrip halaman jalan (06 §8.3). Metodenya hanya membaca: mengembalikan CSS dan scriptlet untuk URL yang diberikan, tanpa menulis data, membuka URL, atau mengakses file. Hanya metode bertanda `@JavascriptInterface` yang terlihat (API 17+). Dilepas saat engine baru dipasang.
- Tidak ada kanal yang menulis data, membuka URL, atau mengakses file.
- Semua argumen divalidasi tipe dan panjangnya di Kotlin sebelum ke Rust (URL ≤ 2.048, ≤ 500 item per daftar, nama ≤ 256); selebihnya diabaikan diam-diam.
- `addWebMessageListener` hanya menerima origin `http`/`https` dan hanya frame utama.

### 4.2 Navigasi

| Kontrol | Nilai |
|---|---|
| Skema yang dimuat di WebView | `http`, `https`, `about:blank`, `data:` (hanya dari navigasi halaman, bukan dari omnibox) |
| Skema lain (`intent:`, `market:`, `tel:`, `mailto:`, skema app) | Diserahkan ke sistem lewat `shouldOverrideUrlLoading` (`TabWebViews.externalApp`): langsung hanya bila navigasi berasal dari ketukan; tanpa ketukan (redirect, skrip, iklan ke Play Store) pengguna ditanya lewat snack, atau `browser_fallback_url` milik `intent:` dimuat di tab. `intent:` dibersihkan (`CATEGORY_BROWSABLE`, tanpa `component`/`selector`). App tujuan tidak ada: halaman cadangan, else halaman Play paketnya |
| `file://` | `settings.allowFileAccess = false`, `allowContentAccess = false`; `allowFileAccessFromFileURLs` dan `allowUniversalAccessFromFileURLs` tetap `false` (default) |
| `javascript:` dari omnibox | Ditolak (`classify_input` tidak pernah mengembalikan URL `javascript:`, 09 §4.1) |
| Indikator keamanan | Gembok hanya untuk `https` tanpa error; `onReceivedSslError` → halaman peringatan, pengguna bisa lanjut sekali per host per sesi (`handler.proceed()` hanya setelah pilihan pengguna) |
| Mixed content | `settings.mixedContentMode = MIXED_CONTENT_NEVER_ALLOW` |
| Safe Browsing | `settings.safeBrowsingEnabled = true` |
| Pop-up | `settings.javaScriptCanOpenWindowsAutomatically = false` |
| Izin situs (kamera, mikrofon, lokasi) | Lembar Allow/Block per domain terdaftar, hanya `https` atau `localhost`; incognito mewarisi Block, bertanya ulang untuk yang lain, dan tidak menyimpan jawaban |
| Debugging | `setWebContentsDebuggingEnabled(false)` di prod |

### 4.3 Unduhan

- Nama file disanitasi di Rust (`suggest_file_name`, 04 §8): tanpa pemisah path, tanpa karakter kontrol, panjang terbatas.
- File disimpan oleh `DownloadManager` sistem; app tidak pernah mengeksekusi file. Membuka file memakai `Intent.ACTION_VIEW` dengan `FLAG_GRANT_READ_URI_PERMISSION`.
- APK yang diunduh tidak dipasang oleh app (tanpa izin `REQUEST_INSTALL_PACKAGES`).

---

## 5. Integritas filter list dan engine

### 5.1 Sumber

- Hanya URL `https` (03 §9.1). List kustom pengguna (Fase 5) juga wajib `https`.
- Validasi `apply_list` (04 §4.3): ukuran, format, rasio jumlah aturan, penulisan atomik.

### 5.2 Scriptlet dan redirect

Aturan `+js(...)` hanya bisa menjalankan scriptlet yang ada di resource bawaan app (`rust/assets/resources.json` yang dibundel dan diperbarui hanya lewat rilis app; dirakit dari rilis uBlock Origin 1.75.2 (GPLv3) oleh `tool/make_resources.mjs`, ADR-18). List yang diunduh tidak bisa membawa kode JS baru. Ini membatasi dampak list yang dibobol menjadi "memblokir atau menyembunyikan terlalu banyak", bukan eksekusi kode.

### 5.3 Ketahanan hot path

- `check_request` tidak pernah gagal: parse error → `Allow` (03 §6.2).
- Regex di `adblock` memakai crate `regex` (waktu linear, tanpa backtracking) sehingga ReDoS tidak berlaku.
- Jalur JNI membungkus pemanggilan dalam `std::panic::catch_unwind`; panic → `Allow` + catat ke `logs/panic.log`.
- `engine.dat` diverifikasi oleh checksum bawaan `adblock` dan `sha256` di `engine.meta.json`; gagal → bangun ulang (04 §3.4).

---

## 6. Data dan privasi

| Hal | Kebijakan |
|---|---|
| Telemetri | Tidak ada secara default |
| Crash report | Tidak ada SDK di app (ADR-27); crash dan ANR hanya lewat Android vitals Play untuk pengguna yang mengizinkan diagnostik perangkat. `logs/panic.log` lokal tanpa URL lengkap, hanya dibagikan bila pengguna memilih "Share diagnostics" |
| Laporan situs rusak | Tidak ada server: teks diagnostik dengan nama situsnya, hanya keluar bila pengguna membagikannya ke app pilihannya. Alamat lengkap hanya bila sakelarnya dinyalakan. Di desktop halaman yang dilaporkan ada di memori saja, tidak di alamat layar atau sesi |
| Statistik adblock | Hanya di perangkat (`stats_daily`) |
| Identitas ke situs | User-Agent dan client hints WebView tanpa penanda app (09 §11.4). Batas yang diketahui: WebView 158 tetap mengirim `X-Requested-With` dengan nama paket app ke setiap situs, termasuk dari tab incognito; allow-list untuk menghapusnya tidak didukung WebView 158 dan bertanda `RestrictedApi` di androidx.webkit 1.18 |
| Saran pencarian | Teks yang diketik dikirim ke mesin pencari pilihan pengguna setelah ≥ 2 karakter; bisa dimatikan; mati di incognito |
| Filter list | Request unduhan memuat User-Agent app (versi) saja |
| Backup Android | `android:allowBackup="false"` di manifest (diperiksa 4 Desember 2026): tidak ada data app di backup cloud maupun transfer perangkat. Data dipindah lewat file cadangan berkata sandi (§9) atau ekspor/impor bookmark HTML |
| Log | Tidak ada URL lengkap di log prod; host saja di level `debug` |
| Hapus data | Pengaturan → Privacy → Clear browsing data (02 §12) |
| Kebijakan privasi | `https://ctbrowser.com/privacy` (en) dan `/id/privacy` (id), Cloudflare Pages (docs/decisions/2026-12-06-kebijakan-privasi-pages.md), wajib untuk Play. Halaman tanpa skrip, analitik, maupun permintaan ke pihak ketiga; CSP `default-src 'none'` |
| Play Data safety | Jawaban B di §6.1 (keputusan pemilik 4 Desember 2026): App activity → In-app search history (saran pencarian) dan Web browsing history (Secure DNS) dideklarasikan collected, optional, tidak di-share. Bukan "No data collected", karena kode app sendiri mengirim keduanya. Android vitals dikumpulkan oleh Google Play, bukan oleh app. Kamera, mikrofon dan lokasi diteruskan WebView langsung ke situs yang diizinkan pengguna; app tidak menyimpan atau mengirimnya, jadi tidak dideklarasikan sebagai data yang dikumpulkan (dijelaskan di kebijakan privasi) |
| Izin Android | `INTERNET`, `ACCESS_NETWORK_STATE`, `POST_NOTIFICATIONS` (unduhan, Android 13+), `USE_BIOMETRIC` (kunci incognito), `MODIFY_AUDIO_SETTINGS` (WebRTC), `INSTALL_SHORTCUT` launcher (API 24–25); `CAMERA`, `RECORD_AUDIO`, lokasi hanya diminta runtime saat situs meminta dan pengguna mengizinkan situs itu (§13). Tidak ada `READ_EXTERNAL_STORAGE`/`WRITE_EXTERNAL_STORAGE` (DownloadManager tidak membutuhkannya di API 29+; API 24–28 butuh `WRITE_EXTERNAL_STORAGE` dengan `maxSdkVersion="28"`) |

### 6.1 Lembar jawaban Data safety Play (draf 4 Desember 2026)

Dasar: Play Console Help "Provide information for Google Play's Data safety section" (answer 10787469, perubahan terakhir di log 5 Desember 2023, dibaca 4 Desember 2026). Definisi di sana: *collect* = data dikirim dari app keluar dari perangkat pengguna. Pengecualian yang tertulis: data yang hanya diproses di perangkat, data terenkripsi end-to-end, dan "data collection from a webview in which users are navigating the open web". *Sharing* tidak mencakup transfer ke pihak ketiga karena tindakan spesifik pengguna. Tentang mesin pencari dan saran pencarian, halaman itu tidak menyebut apa pun.

Aliran data keluar dan kaitannya dengan formulir:

| Aliran | Data | Tercakup pengecualian? |
|---|---|---|
| Halaman web di tab | Semua yang dikirim browser ke situs | Ya: webview yang menjelajah web terbuka |
| Favicon dari situsnya sendiri, unduhan lewat `DownloadManager` | Sama dengan memuat situs itu | Ya, bagian dari menjelajah situs yang sama |
| Unduhan filter list | IP dan User-Agent versi app; tanpa data pengguna | Tidak ada tipe data pengguna yang terkirim |
| Saran pencarian (≥ 2 karakter, bisa dimatikan, mati di incognito) | Teks yang diketik, ke mesin pencari pilihan | **Tidak jelas**: kode app yang mengirim; tipe data "In-app search history" |
| Secure DNS (aktif bawaan dengan Cloudflare; bisa dimatikan) | Nama host situs yang dibuka, ke penyedia DoH pilihan | **Tidak jelas**: kode app yang mengirim; tipe data "Web browsing history" |
| Penelusuran trending (nyala bawaan, bisa dimatikan, mati di incognito; docs/decisions/2026-12-07-trending.md) | Kode negara dua huruf ke ctbrowser.com, paling sering sekali per 3 jam; IP sampai ke Cloudflare, tanpa log | Kode negara dari ponsel = "Approximate location"? Diproses sesaat dan tidak disimpan, jadi kemungkinan tidak perlu dideklarasikan; pemilik memastikan di Play Console |
| Cari gambar (Lens/Bing), pencarian suara | Alamat gambar; suara diproses layanan sistem | Tindakan spesifik pengguna (bukan *sharing*); suara tidak lewat app |
| Android vitals | Crash/ANR | Dikumpulkan Google Play, bukan app |

Dua jawaban yang ditimbang. **Dipakai: B** (keputusan pemilik 4 Desember 2026):

| | A. "No data collected" (rencana awal §6) | B. Deklarasi konservatif |
|---|---|---|
| Does your app collect or share any of the required user data types? | No | Yes |
| Tipe data | | App activity → In-app search history (saran pencarian); Web browsing history (Secure DNS) |
| Collected / shared | | Collected; tidak shared (tindakan pengguna, langsung ke layanan pilihannya) |
| Ephemeral | | No (pihak ketiga bisa menyimpan; app tidak bisa menjamin) |
| Required / optional | | Optional (bisa dimatikan; Secure DNS aktif bawaan dengan Cloudflare) |
| Tujuan | | App functionality |
| Encrypted in transit | | Yes (semua `https`) |
| Permintaan hapus data | | Tidak ada data di pihak kami; hapus di perangkat lewat Clear browsing data |
| Untung | Lencana "No data collected" di listing | Tidak bisa dianggap kurang deklarasi |
| Risiko | Bila Google menilai saran pencarian/Secure DNS sebagai *collection*, app melanggar kebijakan User Data dan akun developer terancam | Listing menampilkan "This app may collect App activity, Web browsing" untuk browser privasi |

Isian lain yang sama untuk A dan B: Account creation "My app does not allow users to create an account"; Ads "No"; target audience 13+ (bukan untuk anak); app berisi akses internet tak terbatas (kuesioner rating konten).

## 7. Hardening klien

- Kotlin/Java: R8 (minify, obfuscate, shrink resource) dengan aturan keep minimal: kelas JNI dan metode `@JavascriptInterface` (06 §13.2). `mapping.txt` disimpan per versi.
- Rust: simbol di-strip (`strip = true`); tidak ada rahasia di binary.
- Tidak ada kunci API di app (DuckDuckGo/Google suggest tidak membutuhkannya).
- Cleartext: `android:usesCleartextTraffic="true"` di manifest, karena WebView menolak semua halaman `http` tanpanya (targetSdk ≥ 28; regresi ini tertangkap tes `AdblockPageTest` 4 Desember 2026). App sendiri hanya memanggil `https`: list kustom wajib `https` (`add_custom`), katalog bawaan `https`, saran pencarian `https`.

## 8. CI/CD dan rahasia

- Tidak ada CI berbayar. `tool/check.sh <parts>` menjalankan `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test` (bagian `rust`), tes Rust yang sama di emulator dengan SQLite bundled Android (bagian `rust-device`, hanya `emulator-*`), `tool/check_l10n.py`, `tool/make_licenses.py --check`, `./gradlew :app:testDevDebugUnitTest :app:lintProdRelease :app:assembleProdRelease` dengan anggaran ukuran APK arm64 ≤ 6 MB (bagian `android`), tes instrumented di emulator saja (bagian `android-device`, menolak serial selain `emulator-*`), dan audit dokumen (bagian `docs`) sebelum push. Bagian `dart` dihapus bersama kode Flutter 4 Desember 2026.
- Rahasia: keystore upload (`upload.jks`), passwordnya (`key.properties`) dan kunci service account Play Developer API (`play-service-account.json`) di `apps/android/`, di-`.gitignore`, 0600 (01 §8). Tidak pernah dicetak.
- Play App Signing aktif: kunci penandatanganan app dipegang Google; yang kita simpan hanya upload key (bisa di-reset lewat Play bila bocor).
- `cargo audit` dan pemeriksaan advisori dependensi Gradle (OSV, lewat skrip pemeriksa paket) dijalankan sebelum tiap rilis; temuan kritis memblokir rilis.

## 9. Backup dan pemulihan

| Hal | Cara |
|---|---|
| Kode dan dokumen | Git remote (GitHub private) |
| Upload keystore | Salinan terenkripsi di luar perangkat kerja (pengelola sandi pemilik) |
| Kunci service account Play | Bisa dicabut dan dibuat ulang di Google Cloud (proyek `bishare`); akses per app diatur di Play Console |
| `mapping.txt` R8 per versi | `~/.config/ctbrowser/mapping/<versi>/` dan diunggah ke Play bersama AAB |
| Data pengguna | Ekspor/impor bookmark HTML, dan Setelan › Backup and restore: satu file milik pengguna yang dikunci kata sandi (tanpa backup Android, §6). Isi: setelan, My filters, list filter dan list tambahan, skrip, serta bookmark, Reading list dan setelan situs profil yang aktif; tanpa riwayat, tab, cookie dan unduhan. Kunci (`rust/src/domain/seal.rs`): PBKDF2-HMAC-SHA256 600.000 putaran dengan salt 16 byte per file, lalu dua kunci terpisah untuk keystream HMAC-SHA256 mode counter dan untuk tag HMAC-SHA256 atas seluruh isi (encrypt-then-MAC). Disusun dari `sha2` yang sudah ada di inti, sebab crate cipher menambah ukuran setiap app; diuji dengan vektor RFC 4231 dan RFC 7914. Skrip di file itu ikut berjalan sesudah dipulihkan, jadi hanya file sendiri yang patut dipulihkan |

## 10. Respons insiden

| Kejadian | Langkah |
|---|---|
| Filter upstream merusak situs populer | Tambah pengecualian di `rust/assets/exceptions.txt` (dimuat setelah list lain), rilis patch; panduan pengguna: matikan shield untuk situs itu |
| Crash massal setelah rilis | Hentikan staged rollout di Play Console (atas keputusan pemilik), perbaiki, rilis patch |
| Upload key bocor | Reset upload key lewat Play Console |
| Kerentanan di `androidx.webkit` atau pustaka app | Naikkan versi; rilis prioritas. Kerentanan WebView sistem diperbaiki vendor lewat Play |

Setiap insiden dicatat di `docs/incidents/<tanggal>-<slug>.md` (apa, dampak, sebab, perbaikan, apa yang berubah).

## 11. Checklist keamanan pra-rilis

- [ ] `setWebContentsDebuggingEnabled(false)` di build prod
- [ ] `allowFileAccess` `false`, kecuali selama tab menampilkan salinan halaman offline di `cache/offline/` (path didekode dan di-resolve dulu, §13); `allowContentAccess` `false` di WebView mode baca
- [ ] `mixedContentMode` NEVER_ALLOW
- [ ] Incognito: tidak ada baris baru di `history`/`tab_session` setelah sesi uji incognito (tes integrasi)
- [ ] `FLAG_SECURE` aktif saat tab incognito
- [ ] Kanal JS menolak argumen tidak valid (tes instrumented)
- [ ] `cargo audit` bersih dari temuan kritis
- [ ] Izin situs: tidak ada izin kamera/mikrofon/lokasi tanpa lembar konfirmasi; incognito tidak menyimpan pilihan (diuji manual di emulator 4 Desember 2026: Allow kamera → dialog Android → diingat; Block lokasi → error 1; tes instrumented menyusul)
- [ ] `FileProvider` hanya membuka `cacheDir/share` dan `cacheDir/capture`
- [x] Login akun Google asli di tab normal berhasil (REDMI Note 17 Pro, CT Dev, 4 Desember 2026, laporan pemilik; 09 §11.4)
- [ ] Isian sandi dari penyedia autofill sistem di 5 situs login dan tawaran simpan sandi baru, diperiksa di ponsel (Google: terisi dari Google Password Manager 4 Desember 2026)
- [ ] Data safety form sesuai §6.1 (jawaban B)
- [ ] Kebijakan privasi online (`https://ctbrowser.com/privacy`, 6 Desember 2026) dan tertaut di listing
- [ ] Syarat pemakaian setiap list di katalog 09 §3.2 sudah diperiksa (Peter Lowe's list belum diverifikasi per 3 November 2026); atribusi CC BY-SA untuk `starter.txt` ada di About
- [ ] `mapping.txt` R8 tersimpan dan terunggah untuk versi ini
- [ ] Audit dokumen bersih (`docs in sync`)

## 12. Proxy lokal akses terbuka (ADR-22)

| Ancaman | Kontrol |
|---|---|
| App lain memakai proxy kita | Bind hanya `127.0.0.1` pada port acak; tanpa `Proxy-Authorization: Basic` berisi token acak per proses, CONNECT dijawab 407. Hanya app ini yang tahu token: WebView menjawab 407 lewat `onReceivedHttpAuthRequest` bila realm `CTBrowser Secure DNS` dan host `127.0.0.1`; `Http` app menjawabnya lewat `java.net.Authenticator` dengan syarat yang sama plus port proxy, jadi token tidak pernah ikut sebagai header ke situs |
| Proxy membuka isi HTTPS | Tidak: hanya `CONNECT` (terowongan byte), tanpa sertifikat CA sendiri, tanpa MITM |
| Resolver DoH berbohong | Resolver hanya dari daftar tepercaya atau URL `https://` yang diketik pengguna; sertifikat diverifikasi oleh Android |
| Kebocoran DNS saat DoH gagal | Mode "strict" tidak jatuh ke DNS sistem; halaman error menjelaskan. Saat start, halaman pertama menunggu proxy terpasang |
| Proxy dipakai sebagai terowongan ke mana saja | Hanya `CONNECT host:port` dengan nama host atau IP yang valid; kepala permintaan maks 8 KB; selain `CONNECT` dijawab 405 |
| Incognito | Cache DoH incognito terpisah (user `incognito`) dan dibuang saat tab incognito terakhir ditutup. Di WebView tanpa multi-profil (ADR-23) cache kredensial proxy dipakai bersama, jadi lookup tab incognito bisa masuk cache normal; keduanya hanya di memori dan hilang saat proses berakhir |
| Desktop (minggu 35, 09 §11.7) | Proxy, token, dan aturan yang sama (port Rust, `apps/desktop/src-tauri/src/secure_dns/`). Kredensial hanya diberikan ke 407 dengan realm di atas: macOS memasangnya di konfigurasi proxy data store (`nw_proxy_config_set_username_and_password`), Linux menjawab `authenticate` WebKitGTK hanya untuk permintaan proxy, Windows menjawab `BasicAuthenticationRequested` hanya bila tantangannya menyebut realm itu. Permintaan app sendiri (filter list) belum lewat proxy, jadi jaringan masih melihat nama host filter list saat Secure DNS hidup. Cache DoH incognito dibuang saat tab incognito terakhir ditutup |

## 13. Fitur halaman setara Chrome (09 §11)

| Fitur | Ancaman | Kontrol |
|---|---|---|
| Izin kamera, mikrofon, lokasi | Situs merekam atau melacak tanpa sadar | Lembar Allow/Block menampilkan domain terdaftar (domain-dulu); izin runtime Android hanya diminta setelah pengguna mengizinkan situs; pilihan per domain terdaftar bisa dicabut di Site settings dan info halaman; incognito mewarisi Block, bertanya ulang untuk yang diizinkan di tab normal, dan tidak menyimpan; izin hanya untuk origin `https` atau `localhost`/`127.0.0.1` (WebView menolak `getUserMedia` di `http` lain); hanya tab yang sedang tampil boleh bertanya, tab latar ditolak; lembar hilang bila halaman membatalkan permintaan |
| Unggah file | Situs membaca file sembarang | Hanya file yang dipilih pengguna lewat pemilih dokumen sistem (Storage Access Framework); app tidak memberi akses folder; foto kamera ditulis ke `cacheDir/capture` dan dihapus setelah dikirim |
| Login situs (HTTP Basic/Digest) | Sandi bocor atau tersimpan | Lembar "Sign in" hanya untuk tab yang sedang dilihat (tab latar ditolak), nama situs tampil, peringatan merah untuk `http://`; tidak disimpan app (`WebViewDatabase` tidak dipakai); tutup lembar = tolak |
| Layar penuh | Halaman meniru UI sistem atau dialog sandi | Saat masuk layar penuh, petunjuk "Swipe to exit full screen" 2 detik; Back selalu keluar layar penuh; tidak ada layar penuh di luar `onShowCustomView` |
| PiP | Video tetap jalan setelah tab ditutup | PiP berakhir saat tab ditutup atau dibekukan |
| Halaman diblokir filter (09 §3.7) | Pengguna membuka situs yang ada di list keamanan atau pelacak | Halaman penuh "This page is blocked by your filters" sebelum apa pun dimuat; Go back adalah tombol utama; Open anyway harus diketuk sendiri dan hanya berlaku untuk domain terdaftar itu selama app berjalan |
| Autofill | Isian sandi bocor ke situs lain | Ditangani penyedia autofill sistem per origin; app tidak menyimpan, membaca, atau mencatat isian; `FLAG_SECURE` di incognito |
| Kunci incognito | Orang lain membuka tab incognito di perangkat yang tidak terkunci | `BiometricPrompt` dengan kredensial perangkat; lapisan menutupi isi sebelum frame pertama setelah kembali dari latar; snapshot recents sudah kosong oleh `FLAG_SECURE` |
| Simpan offline (MHTML) | File halaman berisi skrip; URL `file:` membaca file privat app | Dibuka di tab dari salinan privat `cache/offline/<id>.mht`; Chromium memuat MHTML tersandbox tanpa skrip (diamati 4 Desember 2026: dokumen tanpa konteks JavaScript). `allowFileAccess` hanya hidup selama tab menampilkan file langsung di folder itu: path URL didekode dan di-resolve (`canonicalFile`) sebelum dibandingkan, sehingga `%2e%2e` atau tautan simbolik tidak keluar folder (diuji dengan intent `VIEW` eksplisit `…/offline/%2e%2e/%2e%2e/shared_prefs/`: halaman kosong, tidak dimuat); URL `file:` lain ditolak seperti skema non-web lain |
| Add to Home screen | Pintasan palsu meniru app lain | Pintasan hanya membuka URL `http(s)` di CTBrowser (intent eksplisit, selalu tab normal); label dari judul halaman bisa diubah pengguna di lembar sebelum dialog launcher, label pendek dipotong 25 karakter; ikon dari ikon situs yang tersimpan atau huruf, ditambah lencana app oleh launcher |
| Menu tekan lama, salin gambar | Gambar besar atau berbahaya | Unduhan lewat alur unduhan biasa (lembar konfirmasi, `DownloadManager`); salin dan bagikan gambar mengunduh ulang tanpa cookie, dibatasi 10 MB dan hanya byte yang terbaca sebagai gambar (`BitmapFactory` bounds); file di `cacheDir/share` lewat URI `FileProvider` (tidak diekspor, izin baca sementara), yang lebih tua dari sehari dihapus saat browser dibuka sehingga app penerima sempat membacanya; tautan `javascript:` tidak mendapat menu |
| Paste and go | Isi clipboard terbaca diam-diam | Android 12+: app hanya membaca `ClipDescription` (klasifikasi sistem) dan membaca isi klip hanya saat pengguna mengetuk "Link you copied", sehingga notifikasi sistem selalu karena tindakan pengguna; klip bertanda sensitif dilewati; isi tidak disimpan |
| Pintasan launcher | App lain memicu aksi | Aksi `NEW_TAB`/`NEW_INCOGNITO_TAB` hanya membuka tab kosong; tidak membawa URL atau data |
| Mode baca | Skrip halaman ikut di tampilan baca | Readability berjalan di halaman dalam fungsi tertutup (tanpa global, `module` halaman tidak menangkap ekspornya) pada salinan `document`; HTML hasilnya dirender di WebView terpisah dengan JavaScript, akses file dan konten mati, dan CSP `default-src 'none'` yang hanya mengizinkan gambar/media `http(s)`/`data:` dan gaya inline; tautan menutup mode baca dan dibuka di tab |
| HTTPS-first | Downgrade diam-diam ke `http` | Lanjut ke `http` hanya setelah pengguna memilih di halaman peringatan; diingat per domain terdaftar selama proses app berjalan, tidak disimpan |
| Pencarian suara | Data suara | Ditangani layanan sistem (`RecognizerIntent`) di luar app; hasil berupa teks ke omnibox, tidak disimpan app. Pemindai QR tidak dipasang (09 §11.2) |
| Laporan privasi (09 §11.4) | Daftar situs yang dihubungi, cookie atau storage keluar dari ponsel; laporan tab incognito membuka data tab normal | Log request per tab hanya di memori core, tidak ditulis ke disk, tidak dikirim, hilang saat navigasi utama baru atau tab ditutup; nilai cookie dan storage dibaca saat laporan dibuka dan hanya ditampilkan; tab incognito membaca store incognito (Android: profil incognito; iOS: `WKWebsiteDataStore` non-persisten tab); storage dibaca dan dihapus hanya bila tab masih menampilkan halaman itu: di iOS dalam dunia skrip app (`.defaultClient`), di Android dalam dunia halaman (WebView tidak punya dunia terpisah) dengan hasil di slot `window` yang dihapus setelah dibaca; halaman hanya bisa melihat storage miliknya sendiri |
| View source (09 §11.4) | Cookie tab bocor ke situs lain lewat redirect; jawaban mengubah cookie tab; pengambilan tanpa sepengetahuan pengguna | Hanya diambil saat pengguna memilih View page source atau mengetik `view-source:`; cookie dihitung ulang untuk tiap alamat redirect dari store tab (incognito memakai store incognito); `Set-Cookie` di jawaban tidak disimpan (Android tidak menulis ke `CookieManager`, iOS `httpShouldHandleCookies = false` di sesi ephemeral); lewat jalur Secure DNS seperti halaman; sumber hanya ditampilkan sebagai teks, tidak pernah dirender; dibatasi 2 MB |
| Hapus data situs (info halaman) | Data situs tersisa setelah pengguna menghapus | Setiap cookie yang terlihat untuk URL ditimpa kedaluwarsa (`Max-Age=0`) untuk host, domain induk dan prefix path, dengan `Secure` di https; localStorage, sessionStorage, IndexedDB, Cache Storage dan service worker dibersihkan dari dalam halaman bila tab menampilkan origin itu; `WebStorage.deleteOrigin`; dengan konfirmasi, lalu halaman dimuat ulang (tes instrumented `ReadingTest`) |
| Widget pencarian | App lain memicu aksi | `PendingIntent` eksplisit dan `FLAG_IMMUTABLE`; aksi hanya membuka tab kosong atau pengenal suara, tanpa URL atau data |
| Filter saya dan pemilih elemen (setelan ala Via §5.1) | Halaman memanggil pemilih atau menyuntik aturan; aturan buatan pengguna memperlambat atau membuka blokir diam-diam | Pemilih hanya dimulai dari menu halaman; pesan halaman dicek dengan token sesi (Android tidak punya dunia skrip terpisah) dan di iOS berjalan di `WKContentWorld` "ctPicker" yang tidak terjangkau halaman; selektor dibangun di app, hanya selektor CSS yang disimpan; aturan disimpan lokal di `filters/my-filters.txt`, tidak dikirim; engine kecil terpisah di hot path tetap dalam anggaran ADR-16; "Blokir domain" tidak ditawarkan untuk situs halaman itu sendiri |
| User agent per situs (§5.2) | String kustom dipakai untuk menyamar atau menyuntik header | Nilai dibatasi `""`, `desktop`, `iphone`, `android`, `custom:<teks>` (teks kustom 1 sampai 512 karakter tanpa karakter kontrol, jadi tanpa baris baru; selain itu ditolak `InvalidInput`); hanya untuk situs itu; client hints mengikuti platform yang disebut string |
| Hapus data saat keluar (§5.3) | Data tersisa setelah pengguna memilih hapus; data hilang tanpa dipilih | Mati secara bawaan; jenis yang dicentang dihapus saat Keluar (Android) dan di setiap cold start sebelum tab kembali dan sebelum halaman dimuat (iOS menahan muatan sampai penghapusan selesai); tab, riwayat, ikon, sesi, cache, cookie dan storage lewat API yang sama dengan Clear browsing data |
| Global Privacy Control, blokir WebRTC (§5.4) | Situs menjual data; IP lokal atau publik bocor lewat WebRTC | `Sec-GPC: 1` pada muatan dari browser dan `navigator.globalPrivacyControl` di setiap frame (nyala bawaan); blokir WebRTC (mati bawaan, teks setelan memperingatkan panggilan video) menghapus `RTCPeerConnection` dan kerabatnya dari halaman dan frame sama-origin buatan halaman. `X-Requested-With` tidak bisa dihapus: WebView mengirimnya lagi sejak penghapusannya dibatalkan, dan API allowlist sudah deprecated (androidx.webkit 1.18) |
| Gambar (§5.5) | Gambar terunduh lewat data seluler | "Hanya di Wi-Fi" memblokir di jaringan berbayar (`NET_CAPABILITY_NOT_METERED` Android, `isExpensive`/`isConstrained` iOS); izin situs menang; gambar `data:` tetap tampil |
| Hemat data (ADR-36) | Halaman lewat server pemadat; skrip app membuka jalan bagi halaman; situs mengenali pengguna dari setelannya | Tidak ada server: halaman tetap dari situs ke perangkat. Skrip video berjalan di dunia halaman tanpa rahasia. Kanalnya ke app hanya menerima alamat http(s) gambar yang diketuk (app memuat gambar itu saja) dan jumlah yang ditahan (paling banyak 1000 per pesan, satu angka di layar Ad blocking), jadi halaman tidak mendapat kemampuan baru. Situs dapat melihat bahwa video menunggu ketukan (`play()` ditolak `NotAllowedError`, sama seperti browser yang melarang autoplay); itu satu ciri kecil tambahan, hanya selama Hemat data menahan |
| Toolbar sembunyi saat menggulir (§5.6) | Halaman meniru bar browser saat bar asli tersembunyi | Bar selalu tampil di puncak halaman, saat halaman mulai dimuat, di halaman error dan peringatan, saat mengetik di omnibox atau cari di halaman, di halaman pendek, dan saat TalkBack/VoiceOver aktif; menggulir ke atas sedikit memunculkannya |

