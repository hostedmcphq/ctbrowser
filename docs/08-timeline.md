# 08 · Timeline

Versi 1.21 · 26 Desember 2026 · berjalan (minggu 36: Microsoft Store dan Snap Store dibangun, menunggu billing CI dan akun store; versi 1.20 — minggu 36: paket Mac App Store siap, menunggu pemilik untuk listing dan tag pertama; berikutnya Microsoft Store dan Snap Store; versi 1.19 — desktop P2, P3, desain ulang layar, dan P4 selesai di macOS; berikutnya paket minggu 36; versi 1.18 — desktop P1–P4 sebelum paket, keputusan pemilik setelah mencoba app rilis; P1 selesai di macOS; versi 1.17 — minggu 35 desktop selesai di macOS, G4 desktop belum lulus; versi 1.16 — minggu 34 desktop selesai di macOS; versi 1.15 — Fase 9 menjadi desktop Tauri 2 untuk macOS, Windows dan Linux, ADR-31; versi 1.14 — rebrand CTBrowser, docs/decisions/2026-12-07-rebrand-ctbrowser.md: nama dan crate di status; build dan tes rebrand ditunda ke satu batch atas permintaan pemilik; versi 1.13 — laporan privasi dan view source di Android dan iOS, di luar jadwal minggu; versi 1.12 — UI dalam 13 bahasa listing di Android dan iOS, B1 ditarik ke depan; versi 1.11 — minggu 25–26 bagian C: tab dan sistem iOS selesai di simulator; versi 1.10 — minggu 25–26 bagian B: fitur halaman dan Secure DNS iOS selesai di simulator; versi 1.9 — minggu 25–26 bagian A: layar data iOS selesai di simulator; versi 1.8 — minggu 23–24: browser iOS selesai di simulator; versi 1.7 — minggu 22: spike iOS selesai di simulator; versi 1.6 — minggu 16 selesai; versi 1.5 — minggu 14 dan 15 selesai; versi 1.4 — minggu 13 selesai: G-NATIVE dan G-PARITY lulus, kode Flutter dihapus; versi 1.3 — UI native minggu 9–13, fitur setara Chrome minggu 14–16, jadwal sesudahnya bergeser 7 minggu; versi 1.2 — Fase 1 selesai; versi 1.1 — Fase 0; versi 1.0 — draf)

Roadmap 37 minggu: Android rilis di minggu 21, iOS di minggu 29, desktop (macOS, Windows, Linux dengan Tauri 2, ADR-31) di minggu 37. Minggu adalah minggu kerja rencana, bukan kalender; minggu 1–8 selesai antara 3 dan 10 November 2026. Bagian 1 riset pasar. Bagian 2 asumsi. Bagian 3 fase. Bagian 4 tabel per minggu. Bagian 5 gate. Bagian 6 template porting platform. Bagian 7 skenario alternatif. Bagian 8 backlog pasca rilis.

---

## 1. Ringkasan riset pasar (3 November 2026)

Sumber: listing APKMirror untuk Brave 2026, artikel "10 best lite browsers for Android in 2026" (cloudspress.com), Android Headlines (2023, hanya rujukan kasar), blog Brave tentang performa Android, dokumentasi `androidShouldInterceptRequest` di pub.dev. Riset ini singkat; riset kata kunci untuk listing ada di §1.1 (Fase 6).

| Temuan | Angka / fakta | Implikasi |
|---|---|---|
| Browser dengan adblock bawaan paling dikenal (Brave) berukuran besar | APK Brave 2026 ± 134–140 MB (varian standar), sebagian varian > 200 MB | Ruang untuk browser adblock yang < 15 MB, terutama di perangkat penyimpanan kecil |
| Brave sendiri menyebut adblock bawaannya penyumbang besar memori | Blog Brave: blocker native bagian besar dari selisih memori dibanding Chrome; sedang dikurangi | Anggaran memori engine harus diukur (09 §8.2), bukan diasumsikan |
| Browser "lite" berbasis WebView sistem populer karena kecil | Via Browser sering disebut paling kecil, tanpa angka terverifikasi 2026; tanpa adblock jaringan bawaan setara EasyList | Posisi CTBrowser: sekecil browser lite, seampuh blocker berbasis EasyList |
| DuckDuckGo browser | ± 16 MB (data 2023, kasar) | Pesaing langsung di segmen privasi + ringan; pembeda kita: katalog list OSS lengkap (uBlock, EasyList, AdGuard) + 39 list regional otomatis, kosmetik filter + scriptlet, kontrol per situs |
| `shouldInterceptRequest` Android | Dipanggil untuk banyak skema, tidak untuk redirect lanjutan; iOS tidak bisa mencegat dengan cara ini | Mendasari pemeriksaan JNI di thread IO WebView (01 §5.3) dan rencana `WKContentRuleList` untuk iOS |

Keluhan umum pengguna browser adblock (dari ulasan Play yang dibaca secara manual di Fase 6, belum dikumpulkan): situs rusak karena filter, login pihak ketiga gagal, video tidak jalan, boros baterai. Ditanggapi di 09 §3.7 (sakelar per situs) dan 06 §8.4 (cookie pihak ketiga per situs).

### 1.1 Riset kata kunci (4 Desember 2026)

Sumber: Semrush, 4 Desember 2026: `phrase_these` (volume pencarian Google bulanan) di 13 database (`us`, `id`, `mx`, `br`, `de`, `fr`, `ru`, `tr`, `jp`, `kr`, `in`, `vn`, `eg`), `phrase_kdi` (Keyword Difficulty) untuk 28 frasa, dan `phrase_questions` untuk iklan di HP (`us`, `id`). Volume web, bukan pencarian Play Store (Semrush tidak punya data Play); dipakai sebagai perbandingan antar frasa, bukan perkiraan jumlah unduhan. Biaya ± 3 710 unit API. Data mentah dan tabel gabungan 150 baris ada di `docs/marketing/research/2026-12-04/` (`keywords.csv`); keputusan berikutnya diambil dari data itu, dan Semrush dipanggil lagi hanya atas izin pemilik.

en dan id:

| Pasar | Frasa | Volume/bulan | Catatan |
|---|---|---|---|
| en (US) | private browser | 33 100 | Luas: banyak pencari mencari mode incognito, bukan app |
| | ad blocker for android | 22 200 | Frasa app paling besar; terlalu panjang untuk judul (34 karakter dengan merek) |
| | popup blocker | 8 100 | Fitur yang ada (09 §3.7) |
| | privacy browser | 3 600 | |
| | adblock browser, block ads on android | 2 400 masing-masing | "Adblock Browser" juga nama app pihak ketiga |
| | best ad blocker for android | 1 900 | |
| | ad blocker browser | 1 300 | Dipakai di judul |
| | ad blocker app | 880 | |
| | lightweight browser, browser for android | 590 masing-masing | |
| | ad free browser | 390 | |
| | ad blocker browser for android | 320 | |
| | browser with adblock, private browser android | 210 masing-masing | |
| | browser without ads, browser that blocks ads, adblock browser for android | 140–170 | |
| | lite browser, browser with ad blocker, fast browser for android, popup blocker for android, ad free browser for android | 10–70 | |
| id | cara menghilangkan iklan di hp | 165 000 | Pencarian panduan, bukan nama app: bahan halaman panduan di situs produk (blueprint §8) |
| | adblock | 40 500 | Nama merek pihak ketiga (AdBlock); tidak dipakai di judul |
| | cara memblokir iklan di hp, ad blocker | 3 600 masing-masing | |
| | browser adblock | 2 400 | |
| | blokir iklan | 1 600 | |
| | browser tanpa iklan | 720 | 31 karakter dengan merek, lewat batas judul 30 |
| | pemblokir iklan, browser ringan | 590 masing-masing | |
| | browser anti iklan, adblock android, aplikasi pemblokir iklan | 480 masing-masing | "Browser anti iklan" dipakai di judul |
| | browser cepat | 320 | |
| | browser android | 260 | |
| | browser ringan android | 140 | |
| | browser privasi, aplikasi adblock | 70 masing-masing | |
| | aplikasi browser tanpa iklan, pemblokir iklan android, browser hemat kuota, browser tanpa iklan android | 10–20 | |

Tanpa data: "ad block browser android" (0), "browser pemblokir iklan" dan "browser anti iklan android" (tidak ada baris).

Pasar lain, frasa bervolume terbesar (KD bila diperiksa):

| Database (bahasa listing) | Frasa | Volume/bulan | KD |
|---|---|---|---|
| `mx` (es-419) | bloqueador de anuncios | 4 400 | 38 |
| | navegador privado, bloquear anuncios, navegador sin anuncios | 1 600, 720, 480 | -, 60, - |
| `br` (pt-BR) | bloquear anúncios, bloqueador de anúncios | 8 100, 6 600 | 43, - |
| | como tirar propaganda do celular | 5 400 | 33 |
| `de` (de-DE) | werbeblocker, werbung blockieren | 3 600, 2 900 | - |
| | werbeblocker android, werbung blockieren android | 1 300, 720 | 31, 22 |
| `fr` (fr-FR) | bloqueur de pub, navigateur privé, bloqueur de publicité | 8 100, 3 600, 1 900 | - |
| | bloqueur de pub android | 1 000 | 31 |
| `ru` (ru-RU) | блокировщик рекламы, блокировка рекламы | 4 400, 2 900 | -, 42 |
| | антиреклама | 880 | 28 |
| `tr` (tr-TR) | reklam engelleyici, reklam engelleme | 40 500 masing-masing | -, 36 |
| | reklam engelleyici android | 320 | 21 |
| `jp` (ja-JP) | 広告ブロック | 33 100 | - |
| | 広告ブロック アプリ, プライベートブラウザ | 12 100 masing-masing | - |
| | 広告ブロック android, 広告ブロック ブラウザ | 9 900, 2 900 | 33, - |
| | 広告 消す | 590 | 20 |
| `kr` (ko-KR) | 광고 차단, 팝업 차단, 광고 제거 | 8 100, 2 400, 1 900 | -, 38, 39 |
| | 광고 차단 브라우저 | 720 | - |
| `in` (hi-IN, frasa English) | ad blocker | 368 000 | - |
| | adblock browser, ad blocker browser | 6 600 masing-masing | - |
| | ad blocker for android, ad free browser | 1 600, 1 300 | 29, 70 |
| `vn` (vi) | chặn quảng cáo | 6 600 | - |
| | chặn quảng cáo trên điện thoại, cách chặn quảng cáo | 1 900, 1 300 | 22, 28 |
| `eg` (ar) | مانع الاعلانات, حظر الاعلانات, منع الاعلانات | 2 400, 1 300, 1 000 | -, 39, - |
| | ازالة الاعلانات من الهاتف | 720 | 29 |

KD frasa app di `us` tinggi: "block ads on android" 54, "ad blocker for android" 55, "popup blocker" 74. Pertanyaan bervolume: `us` "how to stop pop up ads on android phone" 3 600, "how to block ads on android" 1 900; `id` "bagaimana cara menghilangkan iklan di hp" 2 900, "kenapa iklan muncul terus di hp" 1 900.

Implikasi:

- Judul mengikuti pola "<frasa pencarian>: <Merek>" tanpa merek pihak ketiga, satu per bahasa listing (13 bahasa, `docs/marketing/play-listing.md` §2): en "Ad Blocker Browser: CTBrowser", id "Browser Anti Iklan: CTBrowser", dan frasa pasar masing-masing untuk 11 bahasa lain. Frasa yang lebih besar tetapi lewat 30 karakter dengan merek ("bloqueador de anuncios", "блокировщик рекламы") masuk deskripsi pendek atau penuh. "Adblock" tidak masuk judul karena dekat dengan merek AdBlock dan Adblock Browser.
- Deskripsi memuat frasa yang menggambarkan fitur sungguhan (pemblokir iklan, pop-up, incognito, ukuran kecil); frasa untuk hal yang tidak ada di app tidak dipakai. Teks: `docs/marketing/play/<locale>/`, diperiksa `tool/check_listing.py`.
- Pengguna organik datang terutama dari pencarian panduan, bukan nama app. Halaman panduan di `ctbrowser.com` (blueprint §8, satu halaman per bahasa dengan hreflang) menjawab pertanyaannya dengan langkah di pengaturan Android dan di CTBrowser. Urutan dari volume dan KD; dijadwalkan bersama situs, belum dibuat:

| Bahasa | Kueri | Volume/bulan | KD |
|---|---|---|---|
| id | cara menghilangkan iklan di hp (dan pertanyaan "kenapa iklan muncul terus di hp") | 165 000 | 42 |
| ja | 広告ブロック android; 広告 消す | 9 900; 590 | 33; 20 |
| pt-BR | como tirar propaganda do celular | 5 400 | 33 |
| es | bloqueador de anuncios | 4 400 | 38 |
| en (US) | how to stop pop up ads on android phone | 3 600 | - (frasa app US 54–74) |
| ko | 팝업 차단 | 2 400 | 38 |
| vi | chặn quảng cáo trên điện thoại | 1 900 | 22 |
| en (India) | ad blocker for android | 1 600 | 29 |
| fr | bloqueur de pub android | 1 000 | 31 |
| ru | антиреклама | 880 | 28 |
| de | werbung blockieren android | 720 | 22 |
| ar | ازالة الاعلانات من الهاتف | 720 | 29 |
| tr | reklam engelleyici android | 320 | 21 |

---

## 2. Asumsi

- Satu developer penuh waktu (± 40 jam/minggu) dengan Kotlin/Android View dan Rust tingkat menengah, Swift mulai Fase 8, dibantu AI coding agent. Minggu 1–8 selesai dalam 8 hari kalender; jadwal tetap memakai angka konservatif.
- Perangkat uji: Redmi Note 8 (3,7 GB, Android 11, 60 Hz, kelas bawah) dan REDMI Note 17 Pro 5G (Android 16, 120 Hz, kelas atas), keduanya ponsel pemilik dan hanya dipakai dengan izin per tugas; emulator `bibrowser-test` (API 36, arm64) untuk uji fungsional dan instrumented; emulator API 24 untuk batas bawah.
- Anggaran berbayar: USD 25 Play (sekali), USD 99/tahun Apple mulai Fase 8. Tanpa layanan berbayar lain.
- Tidak ada backend sampai butir B3 (§8).

---

## 3. Fase

| Fase | Minggu | Tujuan | Output utama |
|---|---|---|---|
| 0 · Setup & spike | 1 | Toolchain jalan, angka dasar terukur | Selesai. Benchmark adblock, ukuran dasar, ADR-04, ADR-14, ADR-15, ADR-16, ADR-17 |
| 1 · Rust core | 2–3 | Semua service Rust dengan tes | Selesai. `ct_core` lengkap (03 §6) |
| 2 · Browser satu tab + adblock (Flutter) | 4–5 | Bisa browsing dengan iklan terblokir | Selesai; kode Flutter menjadi acuan migrasi |
| 3 · Multi-tab + incognito (Flutter) | 6–7 | Tab seperti browser sungguhan | Selesai; acuan migrasi |
| 4a · Bookmark dan history (Flutter) | 8 | Bookmark, history, hapus data | Selesai; acuan migrasi |
| N · UI native Android | 9–13 | Paritas dengan app Flutter di Kotlin, lalu Flutter dihapus (ADR-24) | Selesai 4 Desember 2026: app `apps/android`, 18 tes JUnit, 7 tes instrumented, G-NATIVE dan G-PARITY lulus, kode Flutter dihapus |
| 4b · Fitur MVP dan setara Chrome | 14–16 | Semua fitur MVP 00 §1.1 dan 09 §11 | Unduhan, impor/ekspor, l10n `id`, Secure DNS, Site settings, fitur tab/halaman/sistem setara Chrome |
| 5 · Performa, ukuran, adblock lanjut | 17–18 | Lulus anggaran 09 §8 | `removeparam`, `$document`, profil ukuran dan frame |
| 6 · Beta & persiapan store | 19–20 | Siap rilis | Closed testing, kebijakan privasi, listing, aset store |
| 7 · Rilis Android | 21 | Produksi | Rollout bertahap 10% → 50% → 100% (atas perintah pemilik) |
| 8 · iOS | 22–29 | Porting dengan UI Swift | C ABI, content rule list, UIKit, App Store. Build 1.0.0 (1) dan listing 14 locale diunggah ke App Store Connect 7 Desember 2026 (docs/decisions/2026-12-07-ios-rilis.md) |
| 9 · Desktop (Tauri 2) | 30–37 | macOS, Windows, Linux dengan satu UI desktop (ADR-31) | Spike G-DESKTOP, `apps/desktop`, adapter mesin per OS, paket dan tanda tangan per OS (docs/decisions/2026-12-07-desktop-tauri.md) |

---

Status 4 Desember 2026 (minggu 17 berjalan): `removeparam` dan halaman diblokir terpasang (09 §3.1, §3.7) lewat `AdblockService::check_navigation` dan JNI `CtCore.checkNavigation`, diperiksa pada alamat yang diketik serta tautan dan redirect GET. Diuji: tes Rust `navigations_are_blocked_or_cleaned` dan kontrak dispatcher; instrumented `AdblockPageTest.blockedSitesWaitBehindTheirPageAndTrackingParametersGo` (parameter hilang, halaman diblokir dari alamat dan dari tautan, Go back, Open anyway); di emulator dengan list Standard, `doubleclick.net` tertahan di halaman blokir dan `fbclid` terbuang. Pop-up iklan (09 §3.7) ditutup sendiri dan halaman pembuka tetap tampil, dari aturan `||host^$popup` yang dibuang `adblock` dan kini dikumpulkan sendiri; diuji dengan tes Rust `popup_ads_are_closed`, `popup_rules_survive_the_engine_cache` dan instrumented `AdblockPageTest.popUpAdsCloseAndOtherNewTabsOpen` (ketukan sungguhan: tab iklan hilang dan terhitung di perisai, tautan biasa tetap membuka tab baru). Saran pencarian lewat Secure DNS diperbaiki (09 §10.4). Pull-to-refresh tidak lagi memuat ulang halaman yang menggulir di dalam elemen saat pengguna menggulir ke atas (09 §2.5, laporan pemilik 4 Desember); diuji instrumented `PullToRefreshTest`. Pengalih tab didesain ulang atas permintaan pemilik (DESIGN.md §5, 09 §11.1): menu popup ⋮ (`PopupMenu`), kolom cari yang selalu tampil, mode pilih tab (Close dengan satu Undo, Add to group, Bookmark) dan New tab group. Menu ⋮ halaman dan tekan lama tombol tab kini dropdown `PopupMenu`, bukan lembar bawah (revisi pemilik); diuji tes JVM `TabStoreTest.selectedTabsCloseTogetherAndOneUndoBringsThemAllBack` dan instrumented `TabSwitcherTest`, `PageMenuTest`. Cookie pihak ketiga per situs sudah ada sejak minggu 14 (Site settings). Anti-DPI tetap mati sampai G-AKSES. G5 (latensi `shouldInterceptRequest` p95 ≤ 0,3 ms dan frame di 5 situs berat) diukur di ponsel pada minggu 18, dengan izin pemilik.

Status 4 Desember 2026 (minggu 18 dimulai): Settings → About ada (06 §18.1): versi, Rate CTBrowser, Share diagnostics, lisensi open source dari `tool/make_licenses.py` (diperiksa `tool/check.sh android`) dan penulis filter list; kartu rating di halaman tab baru (06 §18). `logs/panic.log` kini benar-benar ditulis oleh hook panic Rust (`infra::panic_log`, 02 §1). Diuji: tes Rust `infra::panic_log` dan instrumented `AboutTest`. Pengukuran di dua ponsel (Redmi Note 8 dan REDMI Note 17 Pro, izin pemilik) ada di `docs/decisions/2026-12-04-minggu18-performa.md`, lewat `core/Bench.kt` (build dev, `BuildConfig.MEASURE`) dan `tool/bench/phone.py`. Lulus: warm start (Note 8), `check` Rust, build/deserialize/memori/ukuran engine, frame janky ≤ 1%, pindah tab, ukuran APK. Gagal: cold start (617–972 ms, target ≤ 400), engine siap (611–792 ms, target ≤ 600) dan G5 (`shouldInterceptRequest` p95 0,8–9,6 ms, target ≤ 0,3 ms; biayanya dari clock CPU yang turun di antara request dan antrean CPU saat memuat, bukan dari JNI atau engine). G5 kini diukur dari waktu muat halaman, adblock ON terhadap OFF (ADR-28, keputusan pemilik; `phone.py --pageload`, belum diukur). Cold start diperbaiki: WebView dibuat sesudah frame pertama dan `HostScripts` tidak memuat WebView di `onCreate` (catatan minggu 18 bagian 4; di emulator median `TotalTime` 1 534 → 1 016 ms); ponsel belum diukur ulang. Laporan pemilik: tautan `target=_blank` menampilkan halaman tab baru sebelum halamannya; diperbaiki (`Tab.openedByPage`, 06 §8.7), diuji instrumented `AdblockPageTest.aLinkThatOpensATabShowsThePageNotTheNewTabPage`.

Status 4 Desember 2026 (minggu 19 dimulai): riset kata kunci en dan id (Semrush, §1.1); riset 11 pasar lain dan ekspor data Semrush ke `docs/marketing/research/2026-12-04/` (§1.1); listing Play 13 bahasa di `docs/marketing/play/<locale>/`, dasar klaim dan alasan judul di `docs/marketing/play-listing.md`, diperiksa `tool/check_listing.py` (bagian `docs` di `tool/check.sh`), terjemahan selain en dan id menunggu dibaca penutur asli; ADR-29 (Kotlin Multiplatform tidak dipakai, keputusan pemilik); app `com.ctbrowser` dibuat pemilik di Play Console, listing 13 bahasa disimpan lewat `tool/play.py listing --commit` (app masih draf, belum ada rilis); upload keystore dibuat dan flavor `prod` release ditandatangani dengannya (01 §8); teks kebijakan privasi en + id di `docs/marketing/privacy-policy.md`; lembar jawaban Data safety di 07 §6.1: pemilik memilih jawaban B (saran pencarian dan Secure DNS dideklarasikan, karena dikirim oleh kode app). 07 §6 diperbaiki: manifest memakai `allowBackup="false"`, bukan backup terbatas. Situs `ctbrowser.com`: Next.js static export (pilihan pemilik), deploy production atas perintah pemilik. Diukur ulang di REDMI Note 17 Pro (izin pemilik): G5 lulus, `onPageFinished` dengan adblock ON 2,8–5,6 kali lebih cepat dari OFF di 5 situs, frame janky 0–0,04%; engine siap 420–565 ms (lulus); cold start 464–652 ms, median 476 (target ≤ 400 belum lulus). Tampil pertama ON lebih lambat 113–265 ms di 4 situs, belum diselidiki (catatan minggu 18 bagian 3.4 dan 4.1). Belum: aset store (ditunda atas keputusan pemilik), ukur ulang Redmi Note 8.

Status 4 Desember 2026 (minggu 16 selesai, `docs/decisions/2026-12-04-minggu16.md`): diuji di emulator — grup tab (strip, lembar grup, kartu 2×2 di pengalih, tambah ke grup, sesi setelah restart, tutup grup), Reading list (menu, "Read later" di menu tautan, tanda belum dibaca, tandai dibaca), Download page (`.mht` di Downloads, dibuka offline di tab), mode baca (Readability 0.6.0, ikon di omnibox), Cookies and site data di info halaman, widget pencarian 4×1 (tab baru dan suara), sesi autofill sistem untuk kolom login. Fitur minggu 16 lain (cari tab, pintasan mesin `g`/`ddg`/`b`/`w`, PiP, ukuran teks dan paksa zoom, mode gelap situs, cari teks terpilih, HTTPS-first, DNT, kunci incognito, beranda dan tombol bar, shortcut keyboard) terpasang lebih dulu minggu ini. Pemindai QR tidak dipasang: +173 852 B per APK, di atas batas 100 KB. Diperbaiki: `allowFileAccess` halaman offline kini memeriksa path yang didekode dan di-resolve (intent `VIEW` dengan `%2e%2e` sempat lolos pemeriksaan string, 07 §13); 20 ikon Outlined diganti Rounded (DESIGN.md §7); ketuk ruang kosong di panel saran tidak menutup omnibox saat bar di atas (laporan pemilik dari REDMI Note 17 Pro). Tes: `tool/check.sh rust android android-device docs` lulus — 17 instrumented (baru `ReadingTest`, grup tab di `TabsTest`), 30 JUnit (baru `ReadingListStoreTest`, grup tab di `TabStoreTest`), tes Rust reading list; APK release arm64 2803 KB (prod). G4: semua baris 09 §11 minggu ≤ 16 bekerja di emulator; isi sandi autofill di 5 situs login menunggu pemeriksaan di ponsel. Tambahan 4 Desember 2026 setelah status ini: pengalih tab dibuka dan ditutup dengan zoom halaman ↔ kartu, bukan geser (permintaan pemilik); User-Agent dan client hints tanpa penanda WebView supaya login Google tidak ditolak (09 §11.4; login akun Google asli berhasil di REDMI Note 17 Pro dan sandi terisi dari Google Password Manager, laporan pemilik; isian di 5 situs dan simpan sandi baru masih diperiksa, 07 §11); keyboard kolom halaman tertutup saat tab berganti; `libct_core.so` debug sempat masuk APK release bila debug dan release dibangun bersama, kini tiap build type punya folder sendiri (01 §7.3) dan `tool/check.sh` menolak APK release yang `libct_core.so`-nya lebih dari 8 MiB (ukuran mentah; build release 5,2 MiB, debug 13 MiB).

Status 4 Desember 2026 (minggu 15 selesai): diuji di emulator — menu tekan lama tautan dan gambar (tab di belakang dengan "Switch", salin/bagikan gambar, Google Lens bila Google dipilih), find in page, print ke layar print sistem, Add to Home screen (ikon tersemat membuka halaman), pintasan launcher New tab dan New incognito tab, paste and go, pencarian suara (pengenal Google terbuka), video layar penuh mengikuti orientasi video, tab tertutup tersimpan di sesi (migrasi `0003`) dan dibuka ulang dengan riwayat back. Tes: 13 instrumented (baru `PageActionsTest`) dan 24 JUnit lulus, tes Rust sesi baru; APK release arm64 2717 KB.

Status 4 Desember 2026 (minggu 14 selesai): selesai dan diuji di emulator — unduhan (http, `blob:`/`data:` dengan nama dari halaman, duplikat, batal, hapus), impor/ekspor bookmark HTML, unggah file + kamera, l10n `id` dengan pemilih bahasa, Secure DNS (09 §10.4: DuckDuckGo yang diblokir DNS jaringan uji termuat lewat Cloudflare), login situs HTTP, Settings → Downloads (tanya sebelum mengunduh, file besar menunggu Wi-Fi). Site settings (migrasi `0002`, `SiteService`, layar Settings → Site settings dan per situs; JavaScript, pop-up, cookie pihak ketiga, suara per WebView) dan izin situs `PermissionBroker` (kamera, mikrofon, lokasi; ditarik dari minggu 15). Tes: 11 instrumented dan 23 JUnit lulus, tes Rust `tests/sites.rs`; APK release arm64 2681 KB. Minggu 14 selesai.

Status 4 Desember 2026 (minggu 13, `docs/decisions/2026-12-04-g-parity.md`): fase N selesai. Tes instrumented di emulator (`tool/check.sh android-device`): bridge, halaman fixture adblock G2, incognito, 30 tab G3 (pindah ke tab hidup 11 ms), semua lulus; 18 tes JUnit Store lulus. G2 diulang di app native: fixture lulus, first run 12 list siap 4,9 s, 19 dari 20 situs berita tanpa iframe/slot iklan terlihat (thestreet.com memasang dinding verifikasi bot untuk jaringan uji). Data build Flutter terbaca setelah `adb install -r` di emulator. Pemilik melepas syarat uji ponsel G-PARITY ("untuk test jalankan emulator saja", 3 Desember 2026). Kode Flutter, `flutter_rust_bridge` dan simbol JNI host Flutter dihapus; APK release arm64 2,52 MB (`libct_core.so` 2,12 MB). Diperbaiki minggu ini: halaman `http` ditolak WebView (cleartext), panggilan API 26 tanpa pemeriksaan versi (crash Android 7), log Rust tidak sampai ke logcat, fokus keyboard tidak terlihat. Berikutnya minggu 14.

Status 2 Desember 2026 (spike minggu 9, `docs/decisions/2026-12-02-native-spike.md`): app native di REDMI Note 17 Pro: APK arm64 2,52 MB (Flutter 11,64 MB); saat menggulir detik.com 99% frame tampil di 120 Hz dengan janky SurfaceFlinger 0,4–0,7%, Flutter 59–65% dan 36–44%; cold start 543–587 ms; first run 25 list dalam 5,0 s. Redmi Note 8 (PixelOS Android 17, 60 Hz): native 94–95% frame tepat 60 Hz dan 1% ≥ 24 ms, Flutter 89–91% dan 7–8%; cold start native 570–740 ms vs Flutter 772–1.070 ms (target ≤ 400 ms belum tercapai, Fase 5). G-NATIVE menunggu fixture adblock instrumented (lulus 4 Desember 2026).

Status 2 Desember 2026: pemilik meminta UI native (lag tetap terasa di REDMI Note 17 Pro, ukuran harus lebih kecil) dan UI profesional selengkap Chrome. Keputusan ADR-24 sampai ADR-27; dokumen 00–11 dan DESIGN.md diperbarui ke arsitektur native. Pengukuran build prod Flutter minggu 8 di REDMI Note 17 Pro (pemakaian bebas, bukan uji gulir terkontrol): 8,15% frame janky (legacy), p90 28 ms, p99 48 ms pada layar 120 Hz; peluncuran pertama setelah instal 906 ms; APK arm64 11,64 MB. Kode Flutter tetap di repo sampai minggu 13 sebagai acuan dan cadangan bila G-NATIVE gagal.

Status 10 November 2026: minggu 8 selesai. Bookmark: bintang di baris ikon menu (09 §2.5), layar Bookmarks (folder, pindah, edit, hapus dengan Undo), lembar edit bersama; history: layar per hari, cari FTS, hapus halaman, halaman gagal dimuat tidak lagi dicatat; Clear browsing data (rentang waktu; history, cookie dan data situs, cache) di Settings → Privacy dan History. API Rust baru `find_bookmark`, `list_folders` (03 §6.5). Gate: 10 bloc test (`BookmarksCubit`, `HistoryCubit`) dan 5 golden (`test/goldens/`) lulus; alur diuji di emulator `bibrowser-test` (jaringan emulator menolak koneksi TCP saat itu, jadi halaman uji adalah halaman error; alur tidak bergantung pada jaringan). Belum diuji di Redmi Note 8.

Status 3 November 2026: Fase 3 di Redmi Note 8 (3,7 GB): 31 tab terbuka tanpa OOM (PSS 344 MB, proses sama; tekanan memori membekukan tab latar sampai 2–3 hidup), pindah ke tab hidup 28–37 ms sampai frame pertama, tab beku 100 ms + muat ulang; incognito: profil terpisah tersedia (`MULTI_PROFILE`), FLAG_SECURE terbukti (screencap kosong), tidak dipulihkan setelah force-stop; sesi 31 tab + thumbnail pulih, start 738 ms. G3 lulus kecuali tes integrasi incognito otomatis (07 §11) yang belum ditulis. Pengalih tab dirombak atas permintaan pemilik ("kurang modern"). Isi Fase 3: multi-tab (`TabsCubit`, `TabWebView` per tab, pengalih tab dengan thumbnail, `onCreateWindow` → tab baru, batas tab hidup per RAM dan pembekuan LRU, sesi tab), incognito dengan profil WebView terpisah (ADR-23), situs desktop per tab, browser default (intent VIEW + role), Pengaturan Appearance (bar atas/bawah, desktop default) dan Tabs; tes unit `TabsCubit` lulus. Fase 2 berjalan di Redmi Note 8 (APK release arm64 10,33 MB setelah pemangkasan, 09 §8.4): omnibox, navigasi, interceptor, kosmetik per host, scriptlet uBO (ADR-18), unduh dan update list, shield, info situs dan peringatan sertifikat, halaman tab baru, Pengaturan dan Ad blocking. Tes integrasi halaman fixture G2 (`integration_test/adblock_page_test.dart`) lulus di perangkat; onboarding dengan list regional dari negara SIM selesai. First run dari instal bersih di Wi-Fi: engine filter siap 7,0 s setelah start (log `BI_FILTERS`, target < 15 s). Uji 20 situs (10 ID + 10 global) di Redmi Note 8: tanpa crash; iklan display tidak terlihat; tribunnews (redirect `www` → `m.`) memperlihatkan kotak iklan sampai script cadangan redirect ditambahkan (06 §8.3); cnnindonesia dan sindonews menyisakan ruang kosong megabillboard (iklannya terblokir, ruangnya tidak; diterima pemilik: "asalkan iklan hilang sudah cukup"). Anti-adblock: forbes, businessinsider, wired, livemint, thestreet, kompasiana tanpa dinding anti-adblock. G2 lulus. Lembar (shield, info situs) dengan `BI_FRAME_LOG`: build p90 2–3 ms; steady state 4–11% jank, p90 15,5–17 ms; pembukaan pertama sampai 37% jank (kompilasi shader Skia, Impeller mati ADR-17). Delivery Gate antislop: `docs/decisions/2026-11-03-fase2-delivery-gate.md`. Fase 1 selesai, G1 lulus (§5). Rust core lengkap (04 §2), API bridge 03 §6, `tool/make_catalog.py`, `tool/make_starter.py`; temuan: exception `$document` butuh pemeriksaan tingkat halaman (04 §3.2). Fase 0 selesai, G0 lulus di Redmi Note 8 dengan ADR-16 dan ADR-17. Selesai: `applicationId` dan bundle id `com.ctbrowser`, dependensi Rust dikunci (00 §3.3), `tool/check.sh`, `tool/gen.sh`, `tool/build_release.sh`, `tool/size_report.py`, spike `rust/examples/fase0_spike.rs`, baseline `docs/decisions/2026-11-03-fase0-baseline.md`, ADR-14, ADR-15. Belum: versi paket Dart yang belum dipakai dikunci saat fasenya; laporan bug Impeller ke `flutter/flutter` menunggu izin pemilik (ADR-17).

---

## 4. Tabel per minggu

| Mg | Pekerjaan | Output | Selesai bila |
|---|---|---|---|
| 1 | Ganti `applicationId` ke `com.ctbrowser`; kunci versi dependensi; `tool/check.sh`, `tool/gen.sh`, `tool/build_release.sh`, `tool/size_report.py`; spike: muat EasyList+EasyPrivacy, ukur build, `serialize`/`deserialize`, `check_network_request` di perangkat; bandingkan `opt-level` z vs s | `docs/decisions/<tanggal>-fase0-baseline.md` dengan angka | G0 |
| 2 | Domain + infra SQLite (migrasi 0001, repo history/bookmark/settings/stats), `HistoryService` batch writer, `BookmarkService` | Tes repo dan service | `cargo test` hijau, 02 cocok dengan migrasi |
| 3 | `AdblockService`, `FilterService` (katalog 09 §3.2, preset, regional, `!#include`, plan/apply/rebuild/load), `OmniboxService` (classify, FTS, frecency), `DownloadService`, `api/*` + codegen | Bridge lengkap | Tes fixture adblock 200 kasus lulus; benchmark tercatat |
| 4 | Shell Flutter: DI, router, `BrowserPage`, `BrowserWebView`, omnibox + saran, toolbar, progress, pull-to-refresh | Browsing satu tab | Bisa membuka 20 situs uji tanpa crash |
| 5 | `RequestInterceptor`, `CosmeticInjector` + JS, `resources.json` + scriptlet + redirect (ADR-15), `FilterUpdateCoordinator`, starter list, onboarding preset, shield + `ShieldCubit`, Pengaturan → Ad blocking | Iklan terblokir | G2 |
| 6 | `TabsBloc`, tab grid + thumbnail, `onCreateWindow` → tab baru, `TabMemoryManager` (batas, beku, pulih), sesi tab | Multi-tab | Buka 30 tab di perangkat 3 GB tanpa OOM |
| 7 | Incognito (setelan, `FLAG_SECURE`, pembersihan), evaluasi Multi-Profile (ADR-13), mode desktop, deep link default browser, Pengaturan: Appearance (address bar atas/bawah), Tabs (ADR-19) | Incognito | G3 |
| 8 | Layar bookmark (folder, pindah, edit), bintang di menu, layar history (hari, cari, hapus), hapus data penjelajahan | Bookmark + history (Flutter) | Selesai 10 November 2026: golden + bloc test lulus |
| 9 | Spike native: `apps/android` dengan `CtApp`, `BrowserActivity`, satu `TabWebView`, omnibox sederhana, `FastInterceptor` dan `HostScripts` dipindah dari host Flutter, `platform/android` (hot + dispatcher, ADR-25) dengan `cargo-ndk`; kunci versi Gradle/AndroidX/`android_logger`; bagian `android` di `tool/check.sh`; ukur APK, cold start, frame gulir | `docs/decisions/<tanggal>-native-spike.md` | G-NATIVE |
| 10 | Shell: `TopBar` (atas/bawah), `OmniboxView` + saran + kartu "halaman ini", `ProgressLine`, pull-to-refresh, `NewTabView`, `SiteInfoSheet`, `ShieldSheet`, `CertificateView`, `ErrorView`, `MenuSheet`, onboarding, `FilterUpdateCoordinator`, `AdblockStatusStore`, ikon launcher dan splash | Satu tab setara Flutter | G2 diulang pada app native (fixture + 20 situs) |
| 11 | `TabStore`, `TabSwitcherView` (kartu, pil normal/incognito, New tab), thumbnail, pembekuan LRU + `onTrimMemory`, sesi, `onCreateWindow`, incognito (profil, `FLAG_SECURE`, toolbar gelap, pembersihan), situs desktop, browser default, deep link, fokus keyboard | Multi-tab setara Flutter | G3 diulang pada app native |
| 12 | `SettingsScreen` (default browser, Ad blocking, Search, Privacy, Appearance, Tabs), `AdblockSettingsScreen`, `FilterListsScreen`, `BookmarksScreen` + editor + pemilih folder, `HistoryScreen`, `ClearDataScreen`, favicon, tes JUnit Store | Semua layar setara Flutter | Tes JUnit lulus |
| 13 | Tes instrumented (fixture adblock, incognito, bridge, screenshot), ukur frame dan cold start di dua ponsel (izin pemilik), hapus Flutter (06 §19.3), `tool/check.sh` tanpa `dart` | App native menggantikan Flutter | G-PARITY |
| 14 | `DownloadGateway` + layar unduhan + `blob:`, impor/ekspor bookmark HTML, l10n `id` + pemilih bahasa, Secure DNS (09 §10, ADR-22), Settings: Privacy, Downloads, Site settings (ADR-19) dengan migrasi `0002` (02 §2) | Fitur MVP lengkap | Daftar 00 §1.1 |
| 15 | Setara Chrome tahap 1 (09 §11): menu tekan lama tautan/gambar, video layar penuh, find in page, Add to Home screen, print, gestur toolbar, tab yang baru ditutup (migrasi `0003`, `save_session`), tutup dengan usap + Undo, tekan lama tombol tab, paste and go, pintasan launcher (unggah file, izin situs dan suara sudah selesai di minggu 14) | Fitur inti browser | Instrumented per fitur |
| 16 | Setara Chrome tahap 2 (09 §11): grup tab, cari tab, reading list (kolom dari `0003`), mode baca, simpan offline, PiP, ukuran teks/paksa zoom, mode gelap situs, cari teks terpilih, info halaman lengkap, HTTPS-first, DNT, kunci incognito, autofill, beranda dan tombol bar, widget, shortcut keyboard, pintasan mesin pencari, QR bersyarat | Selengkap Chrome di luar layanan Google | G4 |
| 17 | `removeparam`, `$document` (interstitial), cookie pihak ketiga per situs, anti-DPI bila G-AKSES lulus (09 §10) | Adblock lanjut | G5 |
| 18 | Profil ukuran (`size_report.py`), startup trace, memori engine, frame di dua ponsel, Settings → About (lisensi, atribusi, Rate, Share diagnostics) | Laporan performa | Semua anggaran 09 §8 terpenuhi atau ADR baru |
| 19 | Kebijakan privasi + halaman produk `ctbrowser.com`, Data safety, aset store (11), listing en + id, riset kata kunci | Listing siap | Checklist 07 §11 |
| 20 | Closed testing (≥ 12 penguji, 14 hari bila akun personal baru; akun organisasi tidak wajib), perbaiki bug | Build kandidat | G6 |
| 21 | Rilis produksi bertahap (atas perintah pemilik) | CTBrowser di Play | G7 |
| 22 | C ABI `platform/apple.rs` + dispatcher, `ct_core.xcframework`, proyek `apps/ios` (UIKit) dengan WKWebView satu tab | Spike iOS | Ukuran dan frame tercatat. Selesai 4 Desember 2026 di simulator (catatan `docs/decisions/2026-12-04-minggu22-ios-spike.md`): biner arm64 3,50 MiB setelah strip, 95,1% filter jaringan terkonversi, kompilasi WebKit preset Maksimal 9,4–12,9 s (CPU Mac); frame menunggu perangkat |
| 23–24 | iOS: `content-blocking` → `WKContentRuleList` (pecah per 50k), kosmetik via `WKUserScript`, tab, incognito `WKWebsiteDataStore.nonPersistent()` | Browser iOS | Tes XCTest lulus. Selesai 4 Desember 2026 di simulator (catatan `docs/decisions/2026-12-04-minggu23-24-ios-browser.md`): bar atas seperti Android, tab dan pengalih, sesi, incognito dengan satu data store non-persisten, penghitung perisai (perkiraan, lewat skrip halaman), sakelar per situs, pop-up, halaman diblokir; 50 tes XCTest lulus |
| 25–26 | iOS: semua layar (Settings, Ad blocking, Bookmarks, History, Downloads) dan fitur 09 §11 yang tersedia di WKWebView | Paritas iOS | Daftar 09 §11 versi iOS (kolom iOS). Tiga bagian (`docs/decisions/2026-12-05-minggu25-26-ios-layar-data.md`). Bagian A selesai 5 Desember 2026 di simulator: Settings, Ad blocking dan Filter lists, Site settings, Bookmarks dan Reading list (impor-ekspor lewat Files), History, Clear browsing data dengan rentang waktu, Downloads (`WKDownload`, Files app), About dengan lisensi dan diagnostik, teks en/id dari `strings.xml` Android, ikon app iOS; 94 tes XCTest lulus. Bagian B selesai 5 Desember 2026 di simulator (`docs/decisions/2026-12-05-minggu25-26-ios-fitur-halaman.md` §7): halaman error (koneksi, sertifikat, tanpa https), menu tekan lama tautan dan gambar, Find in page, Print, mode baca, simpan offline (`.webarchive`), info halaman, login HTTP, izin kamera dan mikrofon, HTTPS-first, Do Not Track, Safe Browsing, ukuran teks dan paksa zoom, PiP, Search untuk teks terpilih, Secure DNS (09 §10.4: DuckDuckGo yang diblokir DNS jaringan uji termuat lewat Cloudflare); 164 tes XCTest dan 3 UI test lulus (2 tes ukur internet dilewati di suite biasa). Bagian C selesai 5 Desember 2026 di simulator (`docs/decisions/2026-12-05-minggu25-26-ios-tab-sistem.md` §7): tab yang baru ditutup, grup tab dan strip grup, Select tabs, usap bar, bar di bawah, tombol bar, Paste and go, pencarian suara, pindai QR (VisionKit), kunci incognito, tautan masuk dan ke app lain, kartu browser default, quick action, widget pencarian, shortcut keyboard fisik, layar sambutan, Settings › Language; 241 tes XCTest unit (239 lulus, 2 tes ukur internet dilewati) dan 3 UI test lulus. Teks UI 13 bahasa listing selesai 5 Desember 2026 di Android dan iOS (06 §11, `tool/locales.json`): `check_l10n` 486 kunci × 13 bahasa, lint dan unit test Android lulus, APK rilis arm64 3254 KB (klaim listing "About 3 MB" tetap); iOS plural CLDR lewat `LP`, StringsTests 8 tes, suite simulator lulus, tata letak cermin ar diperiksa di simulator. Belum: dibaca penutur asli (selain en dan id, terutama hi, ar, ja, ko), cek ar RTL di ponsel Android |
| 27 | (semula macOS AppKit; pindah ke Fase 9 dengan Tauri, ADR-31) persiapan rilis iOS: bundle ID, signing, privacy manifest | Build App Store | Selesai 7 Desember 2026: IPA 4,06 MB ditandatangani Apple Distribution PT Billion Jaya Group |
| 28–29 | Review App Store, listing 14 locale, screenshot 6.9" dan 6.1" | iOS rilis | Atas perintah pemilik. Build, teks, dan screenshot diunggah 7 Desember 2026; kirim ke review oleh pemilik |
| 30 | Spike G-DESKTOP di macOS, Linux (container), Windows (mesin pemilik atau CI) | Keputusan per OS | G-DESKTOP. macOS dan Linux lulus 8 Desember 2026 (docs/decisions/2026-12-08-g-desktop.md); Windows menunggu mesin |
| 31 | `apps/desktop`: jendela, webview `chrome`, `ct_call`, strip tab, omnibox, satu tab dengan pemblokiran | Bisa browsing di macOS | Selesai 8 Desember 2026 (rencana `docs/superpowers/plans/2026-12-08-desktop-app.md`): e2e block, tabs, last-tab, schemes, omnibox, ui, clicks, hardening, quit lulus di macOS (sebagian juga di container Linux); DMG 3,09 MB (09 §8.5). Urutan pemilik: macOS lengkap dulu, Linux/Windows ditulis bersamaan dan diuji di VM di akhir |
| 32 | Adapter mesin tiga OS, kosmetik, perisai, halaman diblokir, pop-up | Pemblokiran setara ponsel | G2 diulang di desktop. Selesai di macOS 8 Desember 2026 (rencana `docs/superpowers/plans/2026-12-08-desktop-blocking.md`, ringkasan 09 §3.8). Lulus e2e cosmetic, frames, shield, blocked, geometry, site, popup, dan semua mode minggu 31, dengan jendela tersembunyi. Linux dan Windows ditulis di atas `pagekit`; dicek lewat `cargo check` dan clippy (container, `wincheck`), belum diuji (VM di akhir Fase 9). DMG 3,13 MB (+1,4%, 09 §8.5). Bug minggu 31 ikut diperbaiki: title bar macOS menutupi 32 px atas chrome |
| 33 | Multi-tab, banyak jendela, sesi, incognito, unduhan | Browser harian | G3 versi desktop. Selesai di macOS 8 Desember 2026 (rencana `docs/superpowers/plans/2026-12-08-desktop-daily.md`, ringkasan 09 §2.6, §5, §6.4). Lulus e2e windows, session-save, session-restore, session-last, incognito, download, g3, dan semua mode minggu 31–32, dengan jendela tersembunyi. G3 desktop: 30 tab terbuka tanpa crash dan tanpa muat ulang, pindah ke tab hidup sampai halaman menjawab p50 3 ms, p90 5 ms; RSS app 117 MB, 30 proses WebKit 756 MB. Frame pertama tidak terukur karena WebKit tidak menggambar jendela tersembunyi; diukur di jendela terlihat bersama VM. Linux dan Windows dicek lewat `cargo check` dan clippy (container, `wincheck`), belum diuji. DMG 3,18 MB (+1,7%, 09 §8.5) |
| 34 | Layar: Settings (grup), Ad blocking, Filter lists, Bookmarks, History, Downloads, About | Paritas layar | Selesai di macOS 9 Desember 2026 (rencana `docs/superpowers/plans/2026-12-09-desktop-screens.md`, ringkasan 09 §11.6). Layar dibuka sebagai tab `ctbrowser://` yang digambar chrome. Teks tampil dalam 13 bahasa dari `strings.xml`. Daftar filter diunduh lewat HTTP milik OS. Fitur lain minggu ini: rekaman history, Clear browsing data, Ask before downloading lewat panel simpan OS, clear on exit, dan Reopen tabs on start. Lulus e2e i18n, screens, adblock, filters, history, bookmarks, downloads, about, session-clear/cleared, session-off/norestore, dan semua mode minggu 31–33, dengan jendela tersembunyi. Linux lolos clippy di Docker, termasuk tes `fetch` libsoup. Windows lolos `wincheck`. DMG 3,41 MB (09 §8.5). |
| 35 | Menu dan shortcut, find in page, print, zoom, Secure DNS (`proxy_url`), browser default | Paritas fitur 09 §11 versi desktop | G4 versi desktop. Selesai di macOS 9 Desember 2026 (rencana `docs/superpowers/plans/2026-12-09-desktop-features.md`, ringkasan 09 §11.7). Menu native untuk setiap aksi dengan shortcut per OS, Reopen closed tab dan Recent tabs (tunda dari minggu 33), Find in page, Print, zoom per tab dengan Text size bawaan, Secure DNS (proxy CONNECT dan DoH, port Rust dari Android; dipasang native per OS, bukan `proxy_url`, karena `proxy_url` tidak membawa kredensial), browser default di macOS. Lulus e2e menus, recent, find, zoom, securedns, opened dan semua mode minggu 31–34 (43 mode), dengan jendela tersembunyi. Linux lolos clippy di Docker, dengan tes `secure_dns`, `fetch` (libsoup), dan `opened`. Windows lolos `wincheck`. DMG 3,51 MB (09 §8.5). G4 desktop belum lulus; pemilik memutuskan paritas penuh dengan ponsel lewat P1–P4 (09 §11.8) |
| P1 | UI seperti Chrome: overlay di atas halaman, jendela penuh dan tombol jendela di strip tab, ikon situs, strip tab (lebar, suara, kartu hover), halaman tab baru, saran omnibox dan trending, paste and go, bintang dengan lembar edit, panel situs, panel unduhan, bar bookmark | UI desktop setara Chrome | Selesai di macOS 9 Desember 2026 (desain `docs/superpowers/specs/2026-12-09-desktop-chrome-ui-design.md`, rencana `docs/superpowers/plans/2026-12-09-desktop-p1-ui.md`, ringkasan 09 §11.8). Lulus e2e penuh 53 mode dengan jendela tersembunyi. Linux lolos clippy dan tes unit di Docker; Windows lolos `wincheck`. DMG 3,68 MB (09 §8.5). Tanpa Cancel unduhan (Tauri tidak memberi pegangan unduhan) |
| P2 | Halaman: menu tautan, gambar dan teks milik app, halaman status, login HTTP, izin situs, Share, simpan offline, mode baca, View source, tautan ke app lain, cek PiP dan unggah file, DRM di Windows | Paritas halaman | Selesai di macOS 9 Desember 2026 (rencana `docs/superpowers/plans/2026-12-09-desktop-p2-page.md`, ringkasan 09 §11.8). Lulus e2e penuh 62 mode dengan jendela tersembunyi. Linux lolos clippy dan tes unit di Docker; Windows lolos `wincheck`. Ukuran di 09 §8.5. DRM di Windows tidak: WebView2 tidak memberi tahu app saat situs meminta konten terlindungi. Lokasi di macOS tidak: WebKit tidak punya hook publik |
| P3 | Privasi dan kontrol situs: laporan privasi, Site settings, HTTPS-first, DNT, GPC, blokir WebRTC, Gambar, pemilih elemen, Safe Browsing | Paritas privasi | Selesai di macOS 12 Desember 2026 (rencana `docs/superpowers/plans/2026-12-09-desktop-p3-privacy.md`, ringkasan 09 §11.8). Lulus e2e penuh 71 mode dengan jendela tersembunyi (`cache` pertama sebagai pengisi). Linux belum dikompilasi untuk Task 4–8 (tanpa Docker, menunggu pemilik); Windows lolos `wincheck`. Ukuran di 09 §8.5: DMG P3 4.021.995 B melewati anggaran, dipangkas ke 3.792.959 B tanpa membuang fitur (ADR-33). Safe Browsing tidak ada di Linux (WebKitGTK tidak punya) |
| Desain ulang | Layar desktop seperti halaman setelan Chrome dan Edge: shell dengan kepala dan sidebar, baris desktop tanpa ikon, `<select>` dan menu baris native, cari Pengaturan, Downloads dan History baru (permintaan pemilik 12 Desember 2026: UI mobile dan desktop harus berbeda) | Layar desktop yang terasa desktop | Selesai di macOS 12 Desember 2026 (desain `docs/superpowers/specs/2026-12-12-desktop-screens-redesign-design.md`, rencana `docs/superpowers/plans/2026-12-12-desktop-screens-redesign.md`, ringkasan 09 §11.8, aturan DESIGN.md §5 "Layar desktop"). Lulus e2e penuh 72 mode dengan jendela tersembunyi. Windows lolos `wincheck`; Linux menunggu pemilik. Ukuran di 09 §8.5: DMG 3.819.896 B, di bawah anggaran 4 MB |
| P4 | Tab dan setelan: Undo tutup tab, grup tab, cari dan pilih tab, tutup semua, tab di memori, Appearance, beranda, tombol toolbar, pinch zoom, tunggu Wi-Fi, Reading list, kunci incognito, diagnostik, first run, menu Dock, pencarian suara di macOS | Paritas tab dan setelan; G4 versi desktop | Selesai di macOS 14 Desember 2026 (desain `docs/superpowers/specs/2026-12-14-desktop-p4-design.md`, rencana `docs/superpowers/plans/2026-12-14-desktop-p4.md`, ringkasan 09 §11.8). Lulus e2e penuh 89 mode dengan jendela tersembunyi (`cache` pertama sebagai pengisi). Windows lolos `wincheck`; Linux menunggu pemilik. Ukuran di 09 §8.5: DMG 3.973.139 B, 26.861 B di bawah anggaran 4 MB; semua fitur ekor masuk. Ke paket: kartu Rate, jump list Windows, entitlement `device.audio-input` Mac App Store |
| 36 | Paket per OS: Mac App Store (universal), Microsoft Store (MSIX), `.deb` dan AppImage; tanpa updater (keputusan pemilik 9 Desember 2026), anggaran ukuran 09 §8 | Paket siap | Mac App Store siap 14 Desember 2026 (desain `docs/superpowers/specs/2026-12-14-desktop-mas-design.md`, rencana `docs/superpowers/plans/2026-12-14-desktop-mas.md`, catatan `docs/decisions/2026-12-14-mac-app-store.md`): app universal di App Sandbox, `.pkg` bertanda tangan 7.704.495 B, e2e penuh 89 mode di dalam sandbox untuk arm64 dan x86_64, listing Mac dalam 14 locale dengan screenshot, workflow `desktop-release.yml` (tag `desktop-v*` mengunggah dan mengirim ke review). DMG arm64 3.975.833 B, 24.167 B di bawah anggaran. Menunggu pemilik: billing GitHub Actions (run pertama tidak mulai), `listing --platform mac --commit`, dan tag pertama sesudah jawaban Guideline 2.1 iOS. Ditunda: kartu Rate (sampai listing Mac tayang). Microsoft Store dan Snap Store dibangun 26 Desember 2026 (desain `docs/superpowers/specs/2026-12-26-desktop-msstore-snap-design.md`, rencana `docs/superpowers/plans/2026-12-26-desktop-msstore-snap.md`, catatan `docs/decisions/2026-12-26-msstore-snap.md`): satu app per folder data di Windows dan Linux; MSIX x64 (`tool/build_msix.ps1`, `tool/msix_smoke.ps1`, `tool/msstore_submit.py`, listing 13 bahasa); snap core24 dengan extension `gnome` (tes pasang 9 dari 9 di Ubuntu arm64 dengan portal desktop, snap rilis arm64 4.931.584 B); job `windows`, `msstore`, `snap`, `snapstore` di `desktop-release.yml`. Menunggu pemilik: billing GitHub Actions (tes pasang MSIX dan run amd64 pertama), reservasi nama dan kredensial di Partner Center dan Snapcraft, submission pertama. Jump list Windows: nanti |
| 37 | Rilis desktop | CTBrowser desktop | Atas perintah pemilik |

---

## 5. Gate

| Gate | Akhir fase | Syarat lulus |
|---|---|---|
| G0 | 0 | FRB memanggil Rust di perangkat ARM64; engine preset Maksimal dibangun dan `deserialize` < 150 ms; `check_network_request` p50 ≤ 50 µs dan p99 ≤ 150 µs (ADR-16; semula p99 < 50 µs); APK scaffold + `ct_core` (arm64) ≤ 10 MB; `Engine: Send + Sync` terverifikasi. **Lulus 3 November 2026 di Redmi Note 8** (deserialize 26 ms, p50 36 µs, p99 90 µs, APK 8,46 MB) setelah target latensi direvisi lewat ADR-16; cold start scaffold 379–463 ms dengan Skia (ADR-17) (`docs/decisions/2026-11-03-fase0-baseline.md`) |
| G1 | 1 | Semua fungsi 03 §6 (kecuali JNI) ada dan dites; migrasi teruji. **Lulus 3 November 2026**: 42 tes Rust (14 unit, 28 integrasi), `integration_test/core_bridge_test.dart` lulus di Redmi Note 8, benchmark `AdblockService::check` Maksimal p50 38,5 µs / p99 89,4 µs |
| G2 | 2 | Halaman uji fixture: 100% request iklan fixture terblokir, elemen `.ad-banner` tersembunyi; 10 situs berita Indonesia dan 10 situs global tanpa iklan display terlihat; uji anti-adblock (scriptlet) di 5 situs; first run mengunduh dan memasang filter < 15 detik di Wi-Fi. Lulus 3 November 2026 (Flutter); diulang untuk app native di minggu 10 dengan tes instrumented |
| G3 | 3 | 30 tab terbuka di perangkat 3 GB tanpa OOM; berpindah ke tab hidup < 100 ms; tes integrasi incognito (07 §11) lulus. Lulus November 2026 (Flutter); diulang untuk app native di minggu 11. Desktop macOS 8 Desember 2026 (minggu 33): 30 tab, pindah sampai halaman menjawab p90 5 ms, e2e incognito lulus; frame pertama di jendela terlihat belum diukur. Sejak P4 (tab di memori) e2e `g3` menaikkan `max_live_tabs` ke 31 selama pengukuran: dengan setelan bawaan (Otomatis, 3–8 tab menurut RAM) tab yang dilepas dimuat ulang saat dibuka |
| G-NATIVE | N (minggu 9) | Spike native di dua ponsel (izin pemilik): APK release arm64 ≤ 6 MB dengan `libct_core.so` penuh; gulir detik.com (12 gesekan, 3 kali) di REDMI Note 17 Pro dan Redmi Note 8: frame janky berbasis deadline (`Janky frames` di `gfxinfo`) ≤ 1% dan "Frame deadline missed" ≤ 1%, dan tidak lebih buruk dari app Flutter yang diuji dengan cara sama (revisi 2 Desember 2026: kriteria awal p90 ≤ 8,3 ms dan janky legacy ditulis sebelum pengukuran; keduanya mengukur durasi frame, bukan frame yang terlambat tampil, sehingga salah di layar 120 Hz dengan pipeline bertumpuk); cold start di Redmi Note 8 lebih cepat dari app Flutter (target absolut ≤ 400 ms di 09 §8.1 tetap, dikejar Fase 5; revisi 3 Desember 2026 setelah pengukuran); adblock fixture lulus. Gagal → ADR-24 ditolak atau direvisi, UI Flutter dilanjutkan **Lulus 4 Desember 2026**: APK arm64 2,52 MB, frame dan cold start di dua ponsel (2 Desember 2026, `docs/decisions/2026-12-02-native-spike.md`), fixture adblock instrumented lulus |
| G-PARITY | N (minggu 13) | Semua butir 06 §19.2 bekerja di app native (emulator + satu ponsel); tes instrumented adblock, incognito, bridge lulus; G2 dan G3 diulang dan lulus; data build Flutter terbaca setelah `adb install -r` di emulator; baru setelah itu kode Flutter dihapus **Lulus 4 Desember 2026 di emulator**; uji ponsel dilepas pemilik (`docs/decisions/2026-12-04-g-parity.md`) |
| G4 | 4b | Semua fitur MVP 00 §1.1 dan semua baris 09 §11 berstatus "ada" atau minggu ≤ 16 bekerja; tidak ada bug P0/P1 terbuka |
| G5 | 5 | Waktu muat 5 situs berat dengan adblock ON tidak lebih lambat dari OFF (median per situs, cache kosong, `phone.py --pageload`; ADR-28) dan target frame 09 §8.3 terpenuhi saat memuat dan menggulir situs yang sama. `check` Rust (ADR-16) dan lintas JNI p95 ≤ 25 µs tetap dijaga **Lulus 4 Desember 2026 di REDMI Note 17 Pro** (waktu muat 5 situs, frame 0–0,04%, lintas JNI p95 4,3 µs; catatan minggu 18 bagian 3.4) |
| G6 | 6 | Crash-free sesi ≥ 99,5% di closed testing (Android vitals, ADR-27); anggaran 09 §8 terpenuhi; checklist 07 §11 lengkap |
| G7 | 7 | Rollout 100% setelah 3 hari di 50% tanpa lonjakan crash/ANR (ANR < 0,47%, crash < 1,09%: ambang "bad behavior" Play) |
| G-DESKTOP | 9 (minggu 30) | Per OS (docs/decisions/2026-12-07-desktop-tauri.md §4): pemblokiran aktif sebelum halaman pertama di halaman demo; 20 tab dibuka, dipindah, ditutup 3 kali tanpa crash atau deadlock; RAM per tab ≤ 110% wry polos; cold start sampai halaman pertama ≤ 1 s (median 5); ukuran paket tercatat. Gagal di satu OS: OS itu memakai runner-up native (ADR-31) |
| G-AKSES | 5 | Anti-DPI (ADR-22 tahap 2) hanya aktif bila: tinjauan hukum tertulis untuk tiap pasar target, cara penyajian lolos kebijakan Google Play, dan pemilik menyetujui. Tanpa itu, tahap 2 tetap dimatikan di build rilis |

Gagal gate = berhenti, catat di `docs/decisions/`, pilih: perbaiki dalam fase (maks +1 minggu) atau ubah rencana dengan ADR.

---

## 6. Template per platform (porting)

Dipakai untuk Fase 8 dan platform ponsel berikutnya. Desktop (Fase 9) memakai satu app Tauri untuk tiga OS; butir 2–7 berlaku per adapter mesin (ADR-31).

1. Proyek app native di `apps/<platform>/` (ADR-24); Rust core dibangun untuk target itu (`cargo build --target`, xcframework untuk Apple).
2. Pintu ke Rust: JNI (Android), C ABI + dispatcher yang sama (iOS), panggilan langsung lewat command `ct_call` (desktop Tauri). Tes kontrak dispatcher dijalankan untuk pintu baru.
3. Tentukan mekanisme blokir jaringan platform (tabel 00 §3.4) dan tulis adapternya.
4. Kosmetik: skrip dokumen di awal dokumen (`WKUserScript` di iOS; `initialization_script` Tauri di desktop).
5. Incognito: mekanisme isolasi data platform.
6. Download: mekanisme sistem (iOS: `URLSession` + share sheet; desktop: `on_download` Tauri ke folder Downloads).
7. SQLite: sistem atau `bundled` (04 §2).
8. Layout: toolbar ponsel atau tab bar atas (desktop/tablet ≥ 840 dp); token dari DESIGN.md.
9. Daftar 09 §11 diperiksa ulang untuk platform itu (fitur yang tidak tersedia di WebView platform ditandai dengan alasan).
10. Anggaran ukuran dan performa platform ditulis di 09 §8.
11. ADR baru bila ada penyimpangan dari arsitektur.

---

## 7. Skenario alternatif

| Skenario | Dampak | Rencana |
|---|---|---|
| G-NATIVE gagal (ukuran atau frame) | ADR-24 ditolak atau direvisi | Catat angka di `docs/decisions/`; bila hanya frame yang gagal, ukur ulang dengan `offscreenPreRaster` dan tanpa `SwipeRefreshLayout` sebelum memutuskan; bila tetap gagal, lanjutkan UI Flutter (kode masih ada sampai minggu 13) |
| Migrasi native lebih lama dari 5 minggu | Rilis mundur | Fitur 09 §11 tahap 2 (minggu 16) dipindah ke rilis 1.1 sesudah rilis Android; paritas (06 §19.2) tidak dikurangi |
| API `androidx.webkit` berubah atau fitur `MULTI_PROFILE`/`DOCUMENT_START_SCRIPT` tidak ada di WebView perangkat | Incognito atau kosmetik tanpa round-trip tidak tersedia | Incognito tidak ditawarkan (ADR-23); kosmetik jatuh ke skrip cadangan `evaluateJavascript` di `onPageStarted` (CSS saja) |
| Ukuran > 8 MB per ABI | Gagal target | Urutan pangkas: buang `swiperefreshlayout` (View sendiri), opt-level z (− 0,4 MB terpasang, 2× lebih lambat, ADR-14), SQLite dengan `SQLITE_OMIT_*`, fitur `adblock` minimal; lalu ADR baru |
| Dua developer | ± 4 minggu lebih cepat ke rilis Android | Satu di app Kotlin, satu di Rust core (dispatcher, `removeparam`, `$document`) dan tes instrumented |
| Upstream filter memblokir UA app / rate limit | Filter tidak terbarui | Majukan butir B3 (mirror) |

---

## 8. Backlog pasca rilis (berurutan)

| Butir | Isi | Alasan urutan |
|---|---|---|
| B1 | Selesai lebih awal (5 Desember 2026): UI dalam 13 bahasa listing (06 §11); sisa: penutur asli membaca 11 bahasa selain en dan id. List regional sudah di MVP (ADR-15) | Jangkauan global murah |
| B2 | Selesai (19 Desember 2026): mode pembaca, mode data hemat (blok gambar), filter prosedural (`:has-text`, 09 §3.5) | Fitur yang paling diminta browser ringan |
| B3 | Mirror filter `filters.ctbrowser.com` (Cloudflare Worker + R2) + remote config + panel admin minimal (05 §10) | Kendali ketersediaan list dan pengecualian darurat |
| B4 | Sinkronisasi bookmark terenkripsi end-to-end | Butuh akun dan backend; dipertimbangkan setelah retensi diketahui |
| B5 | Monetisasi: kemitraan mesin pencari atau CTBrowser Pro sekali beli (ADR-12 ditinjau ulang) | Setelah ada data retensi D30 |
| B6 | Selesai (19 Desember 2026): Skrip saya, user script per situs di Android, iOS dan desktop (09 §3.7) | Pengguna mahir |
| B7 | Selesai (19 Desember 2026): update filter latar tanpa WorkManager, lewat `JobScheduler` Android, `BGAppRefreshTask` iOS, dan putaran 6 jam di desktop (09 §7) | Bila data menunjukkan app jarang dibuka > 4 hari |
| B8 | Layout tablet dan lipat, beberapa jendela (multi-window) | Setelah layout desktop Fase 8 ada |
| B9 | Terjemahan halaman lewat layanan pihak ketiga yang dipilih pengguna | Butuh penyedia dan kebijakan privasinya |
