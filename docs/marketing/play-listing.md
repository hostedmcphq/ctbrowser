# Listing Google Play · CTBrowser

Versi 1.5 · 31 Desember 2026 · butir hemat data di 13 bahasa (§1), belum diunggah. Versi 1.4 (7 Desember 2026): nama CTBrowser untuk app baru `com.ctbrowser` (docs/decisions/2026-12-07-rebrand-ctbrowser.md §6): judul dan deskripsi 13 bahasa, grafis dibuat ulang. Diunggah ke Play Console 7 Desember 2026 atas kata pemilik ("lengkapi data listing di play console"): teks 13 bahasa, ikon, 5 screenshot, feature graphic (`tool/play.py images web/store --with-listing --commit`), email kontak dan situs (`tool/play.py details`). AAB 1.0.0 (versionCode 110000, commit c80872c) diunggah ke jalur Production sebagai rilis draft dengan catatan rilis 13 bahasa pada 7 Desember 2026 (pemilik: "jika semua ok submit play console"); app baru hanya menerima rilis draft lewat API, jadi "Kirim untuk review" ditekan pemilik di Console. Belum diisi lewat API: kategori, App content (kebijakan privasi, iklan, akses app, rating konten, target audiens, Data safety), yang hanya bisa di Console. Versi 1.3 (6 Desember 2026) adalah revisi ASO §2.1 dari riset `docs/marketing/research/2026-12-04/`

Bahasa sumber: English. Teks setiap bahasa ada di `docs/marketing/play/<locale>/` dengan susunan metadata fastlane `supply` (`title.txt`, `short_description.txt`, `full_description.txt`), jadi folder itu bisa dipakai langsung sebagai `metadata_path` saat unggah. Batas Play: judul 30 karakter, deskripsi pendek 80, deskripsi penuh 4 000. Diperiksa oleh `tool/check_listing.py` (bagian `docs` di `tool/check.sh`). Frasa pencarian dan volumenya: 08 §1.1 dan `docs/marketing/research/2026-12-04/keywords.csv`.

## 1. Dasar setiap klaim

Listing hanya memuat hal yang ada di app dan sudah diperiksa. Diperiksa lagi sebelum unggah.

| Klaim | Dasar | Periksa ulang sebelum unggah |
|---|---|---|
| "About 3 MB" dan terjemahannya | `prodRelease` arm64 2,82 MiB (2,96 MB), `tool/size_report.py`, minggu 18 (catatan minggu 18 bagian 7) | Ukuran unduhan di Play Console (App bundle explorer) untuk versi yang diunggah; bila ≥ 3,5 MB, ubah angkanya di 13 bahasa |
| Iklan, pelacak, pop-up iklan diblokir | 09 §3.1, §3.7; tes `AdblockPageTest` | |
| EasyList, EasyPrivacy, list regional otomatis | Katalog 09 §3.2 preset Standar. List regional dinyalakan menurut bahasa ponsel atau negara SIM (`FilterService::sync_catalog`, `country_language` di `rust/src/app/filters.rs`). Nama list per bahasa di §2 | Syarat pemakaian list (07 §11) |
| Pemberitahuan cookie disembunyikan | EasyList Cookie dan uBlock cookie notices di preset Standar | |
| Maksimal: widget sosial, pop-up newsletter, gangguan lain | Grup *Gangguan* di preset Maksimal (09 §3.2) | |
| Parameter pelacak seperti `fbclid` dibuang | Minggu 17, diuji dengan list Standar di emulator (08, status minggu 17) | |
| Perisai menghitung request diblokir | 09 §3.7 | |
| Blokir mati per situs | 09 §3.7, Site settings | |
| Incognito tanpa history, cookie terhapus saat tab terakhir ditutup | 09 §5, §11.4 | |
| Kunci incognito dengan sidik jari, wajah, atau kunci layar | 09 §11 baris "Kunci incognito"; string `lock_incognito_tabs_explained` | |
| Secure DNS | 09 §10, `SecureDns.kt` | |
| DuckDuckGo bawaan | `SettingsStore.searchEngine` default `duckduckgo` | |
| Tanpa akun, tanpa analitik, data tetap di ponsel | 07 §6: tanpa telemetri, tanpa SDK, `allowBackup="false"`. Saran pencarian dan Secure DNS mengirim ke layanan pilihan pengguna, bukan ke kami (Data safety B, 07 §6.1) | |
| Request diblokir tidak diunduh | Request digagalkan di `shouldInterceptRequest` sebelum jaringan (01 §5.3) | |
| Fitur harian | 09 §11 (grup tab, Reading list, mode baca, Download page, print, Add to Home screen, situs desktop, ukuran teks, mode gelap situs, impor/ekspor bookmark, address bar atas/bawah) | |
| Bahasa app | 13 bahasa listing (06 §11, `tool/locales.json`) | |
| Hemat data: "68 MB menjadi 2 MB" untuk halaman forum penuh video (31 Desember 2026) | Terukur 19 Desember 2026, 68,4 → 2,1 MB di Android, blokir iklan menyala di kedua angka (docs/superpowers/specs/2026-12-19-data-saver-design.md, "Measured"). Itu halaman dengan selisih terbesar dari 16 halaman; halaman tengahnya −53%, jadi butirnya menyebut jenis halaman dan "di uji kami". Fiturnya mati secara bawaan, dan butirnya bilang begitu. Situsnya tidak disebut namanya | Belum diunggah. Unggah bersama versi yang sudah memuat gambar per ketukan (setelah 1.0.7) |

Tidak diklaim: kecepatan muat (G5 hanya menjamin ON tidak lebih lambat dari OFF, ADR-28; belum diukur di Redmi Note 8), hemat baterai, jumlah kuota yang dihemat secara umum (hanya satu halaman terukur di atas), perlindungan malware (list Keamanan tidak aktif di preset).

Tidak disebut: nama browser atau app pemblokir iklan lain (kebijakan metadata Play), merek AdBlock/Adblock Plus, kata peringkat ("best", "#1", dan padanannya) dan "free" di judul. Nama layanan DNS tidak disebut supaya tidak terbaca sebagai rujukan ke app lain. Semua dicek oleh `tool/check_listing.py`.

## 2. Bahasa dan judul

13 bahasa, satu per bahasa yang punya list regional di katalog. Judul memakai pola "<frasa pencarian>: CTBrowser" (blueprint §5). Volume = pencarian Google bulanan di database Semrush yang disebut (proksi, bukan pencarian Play). KD = Keyword Difficulty Semrush; "-" = tidak diperiksa. Pemilik memilih judul en dan id (sesi 4 Desember 2026); judul lain dipilih dari data yang sama.

| Locale Play | Judul | Kar. | Frasa judul (database) | Volume | KD | List regional yang disebut | Catatan |
|---|---|---|---|---|---|---|---|
| `en-US` | Ad Blocker Browser: CTBrowser | 29 | ad blocker browser (`us`) | 1 300 | - | | "ad blocker for android" 22 200 (KD 55) 34 karakter dengan merek; ada di deskripsi |
| `id` | Browser Anti Iklan: CTBrowser | 29 | browser anti iklan (`id`) | 480 | - | ABPindo | "browser tanpa iklan" 720 lewat batas (31); "adblock" 40 500 merek pihak ketiga |
| `es-419` | Bloquear anuncios: CTBrowser | 28 | bloquear anuncios (`mx`) | 720 | 60 | EasyList Spanish, AdGuard Spanish/Portuguese | "bloqueador de anuncios" 4 400 (KD 38) 34 karakter dengan merek; jadi kata pertama deskripsi pendek |
| `pt-BR` | Bloquear anúncios: CTBrowser | 28 | bloquear anúncios (`br`) | 8 100 | 43 | AdGuard Spanish/Portuguese | "bloqueador de anúncios" 6 600 di deskripsi pendek |
| `de-DE` | Werbeblocker: CTBrowser | 23 | werbeblocker (`de`) | 3 600 | - | EasyList Germany | "werbung blockieren" 2 900 |
| `fr-FR` | Bloqueur de pub: CTBrowser | 26 | bloqueur de pub (`fr`) | 8 100 | - | AdGuard Français | |
| `ru-RU` | Блокировка рекламы: CTBrowser | 29 | блокировка рекламы (`ru`) | 2 900 | 42 | RU AdList | "блокировщик рекламы" 4 400 lewat batas (31) |
| `tr-TR` | Reklam Engelleyici: CTBrowser | 29 | reklam engelleyici (`tr`) | 40 500 | - | AdGuard Turkish | |
| `ja-JP` | 広告ブロック ブラウザ: CTBrowser | 22 | 広告ブロック ブラウザ (`jp`) | 2 900 | - | AdGuard Japanese | Memuat "広告ブロック" 33 100 |
| `ko-KR` | 광고 차단 브라우저: CTBrowser | 21 | 광고 차단 브라우저 (`kr`) | 720 | - | List Korea (katalog: "한국어 (Korean)") | Memuat "광고 차단" 8 100 |
| `hi-IN` | Ad Blocker Browser: CTBrowser | 29 | ad blocker browser (`in`) | 6 600 | - | IndianList | Data India hanya frasa English; pencarian berhuruf Devanagari belum diriset. Deskripsi berbahasa Hindi |
| `vi` | Chặn quảng cáo: CTBrowser | 25 | chặn quảng cáo (`vn`) | 6 600 | - | ABPVN | |
| `ar` | مانع الإعلانات: CTBrowser | 25 | مانع الاعلانات (`eg`) | 2 400 | - | Liste AR | Judul memakai ejaan baku (hamzah); data dicari tanpa hamzah |

Isi setiap bahasa sama dengan sumber English: dua paragraf pembuka, tiga bagian dengan 18 butir, baris kontak. Bedanya:

- Butir list regional menyebut list untuk bahasa itu (kolom di atas).
- Nama preset ditulis seperti di app: Standard dan Maximum (Standar dan Maksimal di `id`, karena UI-nya berbahasa Indonesia).
- Kalimat "app saat ini berbahasa English dan Indonesia" di 11 bahasa dihapus 6 Desember 2026: UI app sudah 13 bahasa sejak 5 Desember (06 §11). Kalimat itu sempat ikut terunggah ke Play di hari yang sama, lalu teksnya diunggah ulang.

### 2.1 Revisi ASO (6 Desember 2026)

Permintaan pemilik: "terapkan agar bagus untuk ASO yang dapat organic install", "kita ada data riset nya jadi gunakan". Judul tetap (pilihan pemilik). Yang berubah, di 13 bahasa, semuanya dari file riset `phrase_these_<db>.csv` dan `phrase_questions_*.csv`:

- Deskripsi singkat memuat frasa bervolume tertinggi yang belum ada di judul (en "ad blocker and private browser", id "blokir iklan" dan "browser ringan", dst.).
- Paragraf pembuka memuat frasa itu secara wajar (en "private browser with a built-in ad blocker for Android", id "browser tanpa iklan", "ad blocker", "menghilangkan iklan di HP").
- Kalimat ukuran menjadi "browser ringan" dan padanannya (en "lightweight browser", ru "легкий браузер", pt "navegador leve").
- Dua judul bagian memakai frasa pencarian (en "Ad blocker and popup blocker", "Private browser").
- Satu paragraf baru menjawab pertanyaan pencarian (en "How to block ads on Android while you browse", id "Cara menghilangkan iklan di HP saat browsing") dan menyebut batasnya: iklan di dalam app lain tidak terpengaruh. Kalimat itu mencegah janji pemblokiran di seluruh ponsel.

Cakupan volume delapan frasa teratas tiap pasar (tanpa frasa merek "adblock" dan "best", yang dilarang) setelah revisi: en 81%, id 97%, es-419 83%, pt-BR 96%, de-DE 76%, fr-FR 91%, ru-RU 90%, tr-TR 99%, ja-JP 84%, ko-KR 92%, hi-IN 99%, vi 90%, ar 77%. Sisanya sebagian besar variasi ejaan atau spasi yang dicocokkan Play per kata.

Release notes menyebut "daftar filter komunitas seperti EasyList", bukan nama app pemblokir lain; `tool/check_listing.py` kini memeriksa `release_notes.txt` dengan aturan kata yang sama.

Terjemahan dibuat tanpa penutur asli. Sebelum unggah, tiap bahasa selain en dan id dibaca penutur asli, terutama `hi-IN`, `ar`, `ja-JP`, `ko-KR`.

## 3. Isian lain di Play Console

Rilis: app dengan nama lama dihapus pemilik dari Play Console; CTBrowser diajukan sebagai app baru `com.ctbrowser` (docs/decisions/2026-12-07-rebrand-ctbrowser.md §6). Belum ada rilis. Riwayat rilis sebelumnya tercatat di git (versi 1.3 dokumen ini).

Release notes ("What's new") 13 bahasa ada di `docs/marketing/play/<locale>/release_notes.txt` (paling banyak 500 karakter, istilah sesuai UI app) dan dipasang lewat `tool/play.py notes` saat rilis pertama. Bahasa selain en dan id menunggu dibaca penutur asli.

| Isian | Nilai | Catatan |
|---|---|---|
| Kategori | Communication | Kategori browser di Play |
| Email kontak | support@billiongroup.net | 00-index; tetap (pemilik, 7 Desember 2026). Diisi lewat `tool/play.py details` |
| Situs | `https://ctbrowser.com` | Landing en dan id, live sejak 7 Desember 2026 (docs/decisions/2026-12-07-situs-ctbrowser.md) |
| Ketentuan layanan | `https://ctbrowser.com/terms` | Untuk konfirmasi trader status per app (opsional di Play). Teks: `docs/marketing/terms.md`. Live sejak 7 Desember 2026; tiga pilihan hukum di `terms.md` menunggu ahli hukum |
| Kebijakan privasi | `https://ctbrowser.com/privacy` | Teks: `docs/marketing/privacy-policy.md` (en dan id), halaman dibuat `web/ctbrowser` dari dokumen itu. Live sejak 7 Desember 2026 |
| Iklan | "No, my app does not contain ads" | 00 §1 |
| Data safety | Lembar jawaban 07 §6.1 | |
| Grafis | Ikon 512, feature graphic 1024×500, 5 screenshot ponsel | Dibuat ulang dengan ikon lubang kunci, wordmark, dan palet baru; belum diunggah (docs/marketing/store-shots.md) |
