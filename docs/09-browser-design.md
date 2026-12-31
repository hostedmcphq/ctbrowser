# 09 · Browser Design

Versi 1.38 · 31 Desember 2026 · berjalan (§11.8: laporkan situs rusak, ringkasan mingguan hemat data; versi 1.37 — §8.5: paket Microsoft Store dan Snap Store; versi 1.36 — §8.4, §8.5: pemangkasan ukuran di ketiga platform, logo mesin pencari; versi 1.35 — §8.4, §8.5, §11.3, §11.8: tangkapan layar halaman penuh; versi 1.34 — §8.4, §8.5: ukuran profil dan hemat data, §11.4, §11.8: hemat data dan profil desktop, §2.3: cache incognito; versi 1.33 — §11.4: profil; versi 1.32 — §8.4, §8.5: ukuran lima fitur, DMG lzma ADR-34; versi 1.31 — §8.5: paket Mac App Store, app universal dan DMG arm64 sesudah paket; versi 1.30 — §8.5, §11.8: desktop P4, tab dan setelan — Undo tutup tab, grup, cari dan pilih tab, tab di memori, Appearance, beranda, tombol toolbar, pinch zoom, Reading list, first run, menu Dock, kunci incognito, diagnostik, pencarian suara, tunggu Wi-Fi; versi 1.29 — §8.5, §11.8: layar desktop didesain ulang seperti halaman setelan Chrome dan Edge; versi 1.28 — §8.5: desktop dipangkas di bawah 4 MB dengan `opt-level` campuran, ADR-33; versi 1.27 — §8.5, §11.8: desktop P3, privasi dan kontrol situs — Site settings, HTTPS-first, DNT, GPC, blokir WebRTC, Gambar, laporan privasi, Block element, Safe Browsing; versi 1.26 — §8.5, §11.7, §11.8: desktop P1, UI seperti Chrome — overlay, ikon situs, strip tab, halaman tab baru, saran dan trending, panel situs, panel unduhan, bar bookmark — dan status setara ponsel P1–P4; versi 1.25 — §8.5, §11.7: desktop minggu 35, menu dan shortcut, tab tertutup, find, print, zoom, Secure DNS, browser default, daftar G4 desktop; versi 1.24 — §6.4, §7, §8.5, §11.6: desktop minggu 34, layar sebagai tab `ctbrowser://`, 13 bahasa, update filter list lewat HTTP OS, Ask before downloading, history, clear on exit; versi 1.23 — §2.6, §5, §6.4, §8.5: desktop minggu 33, banyak jendela, sesi, incognito, unduhan; versi 1.22 — §11.4, §11.5: setelan ala Via, docs/decisions/2026-12-07-setelan-via.md; versi 1.21 — §3: lembar situs dua tingkat, permintaan pemilik; versi 1.20 — rebrand CTBrowser, docs/decisions/2026-12-07-rebrand-ctbrowser.md: nama, crate `ct_core`, token `accent`; versi 1.19 — §3, §11.4: omnibox satu tombol situs dengan lembar situs gabungan, docs/decisions/2026-12-07-omnibox-satu-tombol.md; versi 1.18 — §11.4: laporan privasi dan view source di Android dan iOS, docs/decisions/2026-12-05-laporan-privasi.md; versi 1.17 — §6.2: halaman unduhan seperti halaman Download Chrome, docs/decisions/2026-12-06-halaman-unduhan.md; versi 1.16 — §11.3: halaman status untuk halaman yang tidak tampil, docs/decisions/2026-12-05-halaman-status.md; versi 1.15 — §8.4: APK dipangkas tanpa membuang fitur — Public Suffix List sebagai data, SQLite tanpa bagian yang tidak dipakai, relokasi terpaket; unduhan Play 2,64 MB; `useLegacyPackaging = false`; versi 1.14 — §8.4, §11: UI dalam 13 bahasa listing di Android dan iOS; versi 1.13 — §8.3: latensi gulir terukur, cold start → gulir pertama; versi 1.12 — §8.4, §11: tab dan sistem iOS minggu 25–26 bagian C, ukuran biner iOS; versi 1.11 — §3.8, §10.4, §11: fitur halaman dan Secure DNS iOS minggu 25–26 bagian B; versi 1.10 — §3.8, §11: layar data iOS minggu 25–26 bagian A dan kolom iOS di §11; versi 1.9 — §3.8: browser iOS minggu 23–24; versi 1.8 — §3.8: spike iOS terpasang dan terukur, §8.4: ukuran biner iOS; versi 1.7 — §3.1, §3.7: `removeparam` dan halaman diblokir terpasang minggu 17, §11.4: identitas browser; versi 1.6 — §11: fitur minggu ke-16 terpasang, QR tidak dipasang; versi 1.5 — §11: fitur minggu ke-15 terpasang; versi 1.4 — Secure DNS terpasang dan terukur §10.4; Site settings dan izin situs terpasang §11; ukuran APK native terukur; versi 1.3 — UI native ADR-24, anggaran ukuran dan frame baru, kelengkapan setara Chrome §11; versi 1.2 — Fase 1 selesai; versi 1.1 — Fase 0; versi 1.0 — draf)

Inti produk CTBrowser: bagaimana tab hidup dan mati, bagaimana iklan diblokir, bagaimana address bar memutuskan, bagaimana incognito dan unduhan bekerja, dan anggaran performa serta ukuran yang mengikat semuanya.

---

## 1. Sistem bersama

| Sistem | Ringkas | Bagian |
|---|---|---|
| Tab lifecycle | Hidup, latar, beku, dipulihkan, crash | §2 |
| Pipeline adblock | Jaringan + kosmetik + scriptlet, per situs | §3 |
| Omnibox | URL vs pencarian, saran, autocomplete inline | §4 |
| Incognito | Mode tab, bukan jendela terpisah | §5 |
| Unduhan | Sistem, bukan downloader sendiri | §6 |
| Startup dan update filter | Cepat dulu, filter menyusul | §7 |
| Anggaran | Startup, latensi, memori, frame, ukuran | §8 |
| Kelengkapan setara Chrome | Fitur browser utama Android, status dan jadwalnya | §11 |

---

## 2. Tab

### 2.1 Model

```kotlin
data class TabInfo(
    val id: String,            // UUID v4, disimpan di tab_session
    val runtimeId: Int,        // u32 untuk RequestInfo.tab_id, tidak disimpan
    val incognito: Boolean,
    val desktop: Boolean,      // situs desktop per tab
    val url: String,
    val title: String,
    val liveness: Liveness,    // LIVE | FROZEN | CRASHED
    val parentId: String?,     // tab pembuka (onCreateWindow); Back menutup tab dan kembali ke sini
    val lastActiveAt: Long,
    val scrollY: Int,
    val hasMedia: Boolean,     // sedang memutar audio/video
    val hasDirtyForm: Boolean, // input diubah dan belum dikirim (dari ctMeta)
)
```

### 2.2 Status

```mermaid
stateDiagram-v2
  [*] --> Live: dibuka
  Live --> Background: tab lain aktif
  Background --> Live: diaktifkan
  Background --> Frozen: melebihi batas tab hidup (LRU) / tekanan memori
  Frozen --> Live: diaktifkan (muat ulang URL)
  Live --> Crashed: onRenderProcessGone
  Background --> Crashed: onRenderProcessGone
  Crashed --> Live: pengguna menekan Reload
  Live --> [*]: ditutup
  Background --> [*]: ditutup
  Frozen --> [*]: ditutup
```

### 2.3 Batas tab hidup dan pembekuan (ADR-08)

| RAM total perangkat | Maks WebView hidup |
|---|---|
| ≤ 3 GB | 3 |
| ≤ 6 GB | 5 |
| > 6 GB | 8 |

Pengguna bisa menimpa di Pengaturan (`max_live_tabs`, 03 §6.8). Aturan `TabStore`:

1. Saat tab baru dibuka dan jumlah hidup melebihi batas, bekukan tab latar dengan `lastActiveAt` terlama yang **bukan** `hasMedia` dan bukan `hasDirtyForm`. Bila semua dilindungi, bekukan yang terlama tetap.
2. `ComponentCallbacks2.onTrimMemory` level `TRIM_MEMORY_RUNNING_LOW` atau `TRIM_MEMORY_MODERATE`: bekukan semua tab latar kecuali satu terakhir. `TRIM_MEMORY_RUNNING_CRITICAL`/`COMPLETE` atau `onLowMemory`: bekukan semua tab latar.
3. Sebelum dibekukan: ambil thumbnail (06 §8.5), simpan `scroll_y` lewat `getScrollY`, lalu lepas WebView dari hierarki dan `destroy()`.
4. Tab latar yang hidup dijeda: `WebView.onPause()`; `pauseTimers` hanya saat seluruh app ke latar (global untuk semua WebView). Tab aktif `onResume()`.
5. Memulihkan tab beku: buat WebView baru dengan URL tersimpan, setelah `onPageFinished` gulir ke `scroll_y`.
6. Cache disk WebView (`cacheDir/WebView`: cache HTTP dan kode JavaScript) dibatasi 100 MB (`WebCache.LIMIT`). WebView tidak punya setelan ukuran cache, dan Chromium memperbesarnya mengikuti ruang kosong: di Redmi Note 17 Pro, cache ini mencapai 326 MB (19 Desember 2026). Saat app ke latar, paling sering sekali per 6 jam, utas berprioritas rendah menghitung ukurannya. Bila lewat batas, cache setiap profil dibersihkan, juga cache incognito selama tab incognito terbuka (`Profiles.clearWeb`: `clearCache(true)` per profil). iOS memakai batas yang sama (`WebCache.swift`): cache WKWebView di `Library/Caches/<bundle>/WebKit` dihitung saat app ke latar, paling sering sekali per 6 jam, lalu dibersihkan dengan `removeData` (DiskCache, MemoryCache, FetchCache). Desktop macOS (`web_cache.rs`) menghitung `Library/Caches/<bundle>/WebKit` saat app mulai dan tiap 6 jam, lalu membersihkan cache tab normal lewat `site_data::clear`. Linux dan Windows belum.

### 2.4 Pengalih tab

Grid dua kolom (ponsel) dengan thumbnail, judul, inisial situs, tombol tutup (DESIGN.md §5); geser ke samping untuk menutup dengan Undo (minggu 15); tab normal dan incognito dipisah pil dua opsi di tengah kepala layar. "Close all" meminta konfirmasi. Tab baru membuka halaman awal: kotak pencarian + 8 situs paling sering (`history` frecency) + jumlah iklan diblokir minggu ini. Fitur pengalih tingkat Chrome (grup, cari tab, tab yang baru ditutup) di §11.

### 2.5 Navigasi

| Kontrol | Perilaku |
|---|---|
| Back | `canGoBack` → `goBack`; tidak bisa dan tab dibuka dari tab lain (`onCreateWindow`) → tutup tab dan kembali ke induk; halaman → halaman tab baru; selain itu keluar app (perilaku Chrome) |
| Forward | Di menu (ponsel) |
| Bookmark | Bintang di baris ikon menu (bukan di omnibox: kapsul hanya berisi tombol situs dan host). Belum tersimpan → langsung ke folder Bookmarks + snack bar "Bookmarked" dengan Edit; sudah tersimpan (bintang terisi) → lembar edit: nama, alamat, folder, hapus |
| Refresh / Stop | Satu tombol: stop saat memuat, refresh saat selesai |
| Pull-to-refresh | `PageRefreshLayout` (turunan `SwipeRefreshLayout`) membungkus WebView aktif. Tarikan dihitung hanya bila dimulai di tempat halaman tidak bisa naik lagi, seperti Chrome: `CtWebView` menerima overscroll WebView di puncak (`onOverScrolled`, `scrollY` 0) dalam 96 dp pertama dan dokumen belum bergeser di gestur itu. `scrollY` saja tidak cukup: situs yang menggulir di dalam elemen (`overflow:auto`) membiarkannya tetap 0. Elemen yang sedang digulir tidak memberi overscroll, juga saat mencapai puncaknya di tengah tarikan, jadi tarikan itu tetap menggulir. Spinner mulai dari posisi jari saat tarikan diputuskan, bukan dari titik sentuh. Setelah skrip halaman sendiri menggulir elemen, tarikan berikutnya bisa tidak me-refresh (Chromium tidak memberi overscroll); salahnya ke arah aman. Diuji `PullToRefreshTest` |
| Progress | Garis 2 px di bawah omnibox, hanya `progress` < 100 |
| Toolbar | Satu baris di atas (default) atau bawah (Pengaturan → Appearance, ADR-19); tetap saat scroll (ADR-21) |
| Gestur | Usap toolbar ke kiri/kanan untuk berpindah tab, usap ke bawah dari toolbar untuk membuka pengalih tab (minggu 15, §11) |

### 2.6 Sesi

Tab normal disimpan ke `tab_session` (02 §2.1) saat app ke latar (`Activity.onStop`) dan tiap 10 detik bila berubah. Saat startup tab dipulihkan sebagai beku kecuali tab aktif (yang dimuat). WebView tab aktif baru dibuat setelah frame pertama tampil, jadi bar dan alamat muncul lebih dulu (§8.1); bila app dibuka lewat tautan, hanya tab tautan yang dibuatkan WebView dan tab aktif lama menunggu sampai dipilih. Tab incognito tidak pernah dipulihkan.

Desktop (minggu 33, ADR-31; rencana `docs/superpowers/plans/2026-12-08-desktop-daily.md`):

- **Yang disimpan:** semua jendela beserta tab normal `http`/`https`-nya, ke `tab_session` dengan kolom `window_id` dan tabel `tab_windows` (posisi, ukuran, maximized; 02 §2.3, migrasi 0006). Tab incognito dan tab kosong tidak disimpan; jendela tanpa tab yang layak simpan dilewati.
- **Kapan:** tiap 10 detik bila berubah, saat jendela terakhir ditutup, dan saat app keluar. Di macOS menutup jendela terakhir tidak mengakhiri app. Sesi dibekukan saat itu, jadi Cmd+Q sesudahnya tidak menimpanya dengan sesi kosong, dan start berikutnya memulihkan jendela itu.
- **Pemulihan:** semua jendela dibuka lagi di tempat dan ukurannya. Hanya tab aktif tiap jendela yang langsung dibuatkan webview; tab lain menunggu sampai dipilih. Jendela yang tidak lagi terlihat di monitor mana pun (perlu 100×40 px bagian atasnya di satu monitor, misalnya monitor sudah dicabut) dibuka di tempat bawaan.
- **Jendela:** tiap jendela punya strip tab sendiri. Tab bisa diseret untuk mengubah urutan, atau dipindah ke jendela baru lewat menu konteks tab ("Move to new window") tanpa dimuat ulang. Menutup tab terakhir menutup jendelanya.

---

## 3. Pipeline adblock

### 3.1 Lapisan

```mermaid
flowchart LR
  REQ[Request subresource] --> NET{Network filter<br/>check_request}
  NET -- Block --> EMPTY[Respons kosong]
  NET -- Redirect --> RES[Resource pengganti<br/>noop.js, 1x1.gif]
  NET -- Allow --> LOAD[Dimuat]
  DOC[Dokumen mulai] --> COS[cosmetic_for_url<br/>CSS spesifik host]
  COS --> SCR[Scriptlet +js]
  COS --> GEN[MutationObserver → hidden_selectors<br/>CSS generik]
```

| Lapisan | Apa | Fase |
|---|---|---|
| Network | Blokir script, gambar, XHR, iframe iklan dan pelacak | 2 |
| Kosmetik spesifik | `example.com##.ad` | 2 |
| Kosmetik generik | `##.ad-banner` untuk class/id yang benar-benar ada di halaman | 2 |
| Redirect resource | `$redirect=noopjs` supaya situs anti-adblock tidak rusak | 2 (ADR-15) |
| Scriptlet | `+js(set-constant, ...)`, `+js(abort-on-property-read, ...)` | 2 (ADR-15) |
| Procedural | `:has-text()`, `:upward()` | Backlog (diabaikan dengan aman) |
| `removeparam` | Hapus parameter pelacak (`utm_*`, `fbclid`) dari alamat halaman sebelum dimuat | Ada (minggu 17): navigasi frame utama GET, yaitu alamat yang diketik atau dibuka (`TabWebViews.load`) serta tautan dan redirect (`shouldOverrideUrlLoading`), lewat `CtCore.checkNavigation`. Subresource tidak, karena WebView tidak bisa mengganti URL request. Parameter yang dihapus bergantung pada list aktif: EasyPrivacy membuang antara lain `fbclid`; list `ublock-removeparam` (termasuk `utm_*`) ada di preset Maksimal |

### 3.2 Katalog filter list (ADR-15)

CTBrowser ditujukan untuk pasar global dan memblokir sebanyak mungkin, hanya dengan list open source. Katalog dan URL diambil dari `assets.json` milik uBlock Origin (GPLv3) per 3 November 2026; katalog itu dirawat aktif dan memetakan list regional ke bahasa. Katalog CTBrowser disimpan di Rust (`rust/assets/catalog.json`) dan disalin ulang dari uBO saat rilis.

Dua preset. Pengguna memilih di onboarding dan di Pengaturan → Ad blocking; list satuan tetap bisa diubah.

| Preset | Default untuk | Isi | Biaya terukur (Redmi Note 8, `opt-level = "s"`) |
|---|---|---|---|
| **Standar** | RAM ≤ 4 GB | Grup *Iklan*, *Privasi*, *Gangguan ringan*, *Regional* | 12 list umum + regional (angka diukur dengan ABPindo, total 13), `engine.dat` 11,1 MB, RSS 12,8 MB, build 505 ms |
| **Maksimal** | RAM > 4 GB | Standar + AdGuard Base + semua *Gangguan* + `removeparam` | 24 list umum + regional (diukur total 25), `engine.dat` 19,9 MB, RSS 21,8 MB, build 863 ms |
| Tambahan *Keamanan* | Mati di kedua preset | URLhaus, phishing | + 18 MB `engine.dat`, + ± 38 MB RSS (diukur di host); fungsi utamanya sudah ditutup Safe Browsing WebView (07 §4.2) |

| Id | Nama | Grup | Standar | Maksimal | URL | Lisensi |
|---|---|---|---|---|---|---|
| `ublock-filters` | uBlock filters | Iklan | ✓ | ✓ | `https://ublockorigin.github.io/uAssets/filters/filters.txt` | GPLv3 |
| `ublock-badware` | uBlock badware risks | Iklan | ✓ | ✓ | `https://ublockorigin.github.io/uAssets/filters/badware.txt` | GPLv3 |
| `ublock-privacy` | uBlock privacy | Privasi | ✓ | ✓ | `https://ublockorigin.github.io/uAssets/filters/privacy.txt` | GPLv3 |
| `ublock-unbreak` | uBlock unbreak | Perbaikan | ✓ | ✓ | `https://ublockorigin.github.io/uAssets/filters/unbreak.txt` | GPLv3 |
| `ublock-quick-fixes` | uBlock quick fixes | Perbaikan | ✓ | ✓ | `https://ublockorigin.github.io/uAssets/filters/quick-fixes.txt` | GPLv3 |
| `easylist` | EasyList | Iklan | ✓ | ✓ | `https://ublockorigin.github.io/uAssets/thirdparties/easylist.txt` | GPLv3 / CC BY-SA 3.0 |
| `easyprivacy` | EasyPrivacy | Privasi | ✓ | ✓ | `https://ublockorigin.github.io/uAssets/thirdparties/easyprivacy.txt` | GPLv3 / CC BY-SA 3.0 |
| `adguard-mobile` | AdGuard Mobile Ads | Iklan | ✓ | ✓ | `https://filters.adtidy.org/extension/ublock/filters/11.txt` | GPLv3 |
| `plowe` | Peter Lowe's list | Iklan | ✓ | ✓ | `https://pgl.yoyo.org/adservers/serverlist.php?hostformat=adblockplus&showintro=1&mimetype=plaintext` | Syarat pemakaian situs; **belum diverifikasi** untuk app (07 §11) |
| `easylist-cookies` | EasyList Cookie | Gangguan ringan | ✓ | ✓ | `https://ublockorigin.github.io/uAssets/thirdparties/easylist-cookies.txt` | GPLv3 / CC BY-SA 3.0 |
| `ublock-cookies` | uBlock cookie notices | Gangguan ringan | ✓ | ✓ | `https://ublockorigin.github.io/uAssets/filters/annoyances-cookies.txt` | GPLv3 |
| `adguard-app-banners` | AdGuard mobile app banners | Gangguan ringan | ✓ | ✓ | `https://filters.adtidy.org/extension/ublock/filters/20.txt` | GPLv3 |
| `adguard-generic` | AdGuard Base (tanpa EasyList) | Iklan | | ✓ | `https://filters.adtidy.org/extension/ublock/filters/2_without_easylist.txt` | GPLv3 |
| `adguard-social` | AdGuard Social Media | Gangguan | | ✓ | `https://filters.adtidy.org/extension/ublock/filters/4.txt` | GPLv3 |
| `adguard-popups` | AdGuard Popup Overlays | Gangguan | | ✓ | `https://filters.adtidy.org/extension/ublock/filters/19.txt` | GPLv3 |
| `adguard-other` | AdGuard Other Annoyances | Gangguan | | ✓ | `https://filters.adtidy.org/extension/ublock/filters/21.txt` | GPLv3 |
| `adguard-widgets` | AdGuard Widgets | Gangguan | | ✓ | `https://filters.adtidy.org/extension/ublock/filters/22.txt` | GPLv3 |
| `easylist-annoyances` | EasyList Annoyances | Gangguan | | ✓ | `https://ublockorigin.github.io/uAssets/thirdparties/easylist-annoyances.txt` | GPLv3 / CC BY-SA 3.0 |
| `easylist-social` | EasyList Social | Gangguan | | ✓ | `https://ublockorigin.github.io/uAssets/thirdparties/easylist-social.txt` | GPLv3 / CC BY-SA 3.0 |
| `easylist-newsletters` | EasyList Newsletters | Gangguan | | ✓ | `https://ublockorigin.github.io/uAssets/thirdparties/easylist-newsletters.txt` | GPLv3 / CC BY-SA 3.0 |
| `easylist-notifications` | EasyList Notifications | Gangguan | | ✓ | `https://ublockorigin.github.io/uAssets/thirdparties/easylist-notifications.txt` | GPLv3 / CC BY-SA 3.0 |
| `easylist-chat` | EasyList Chat | Gangguan | | ✓ | `https://ublockorigin.github.io/uAssets/thirdparties/easylist-chat.txt` | GPLv3 / CC BY-SA 3.0 |
| `ublock-annoyances` | uBlock annoyances | Gangguan | | ✓ | `https://ublockorigin.github.io/uAssets/filters/annoyances.txt` | GPLv3 |
| `ublock-removeparam` | uBlock URL tracking params | Privasi | | ✓ | `https://ublockorigin.github.io/uAssets/filters/privacy-removeparam.txt` | GPLv3 |
| `urlhaus` | Online Malicious URL Blocklist | Keamanan | | | `https://malware-filter.gitlab.io/urlhaus-filter/urlhaus-filter-vivaldi-online.txt` | CC0 / MIT |
| `phishing` | Phishing URL Blocklist | Keamanan | | | `https://malware-filter.gitlab.io/phishing-filter/phishing-filter.txt` | CC0 / MIT |
| `exceptions` | Pengecualian CTBrowser (`rust/assets/exceptions.txt`) | Perbaikan | ✓ | ✓ | Bawaan app, dimuat terakhir | Milik sendiri |

**Regional.** 39 list regional dari katalog uBO (mis. ABPindo untuk `id`/`ms`, EasyList Germany untuk `de`, AdGuard Japanese untuk `ja`, RuAdList untuk `ru`, EasyList Spanish + AdGuard Spanish untuk `es`, IndianList untuk `hi`/`bn`/…) diaktifkan otomatis bila bahasa sistem cocok dengan kolom `lang`-nya. Pengguna bisa menambah regional lain. Peta bahasa diambil apa adanya dari `assets.json`.

**`!#include`.** List uBO (`filters.txt`, `privacy.txt`, `annoyances.txt`) memecah isinya ke sub-file dengan `!#include <file>`, dan `adblock` tidak me-resolve-nya: tanpa resolusi, `filters.txt` hanya berisi ± 1 KB header, bukan 43.000 baris. `FilterService` me-resolve include satu tingkat, hanya untuk path relatif di origin yang sama (perilaku uBO), lewat alur `NeedsIncludes` (03 §6.3, 04 §4.3).

### 3.3 Menebak tipe request

Android `WebResourceRequest` tidak membawa tipe resource. `infra::adblock::kind::guess_kind(url, accept)` di Rust (satu sumber untuk semua platform):

| Urutan | Sinyal | Tipe |
|---|---|---|
| 1 | `is_main_frame` | `Document` (tidak diperiksa, 03 §6.2) |
| 2 | `Accept` diawali `text/html` | `Subdocument` |
| 3 | `Accept` diawali `text/css` | `Stylesheet` |
| 4 | `Accept` diawali `image/` | `Image` |
| 5 | Ekstensi path `.js`, `.mjs` | `Script` |
| 6 | `.css` | `Stylesheet` |
| 7 | `.png .jpg .jpeg .gif .webp .svg .ico .avif` | `Image` |
| 8 | `.woff .woff2 .ttf .otf` | `Font` |
| 9 | `.mp4 .webm .m3u8 .mp3 .ts` | `Media` |
| 10 | Skema `ws`/`wss` | `Websocket` |
| 11 | Lainnya | `Xhr` bila `Accept` mengandung `json`, selain itu `Other` |

Aturan `adblock` dengan opsi tipe (`$script`, `$image`) kadang meleset karena tebakan; aturan tanpa opsi tipe (sebagian besar EasyList) tidak terpengaruh. Tingkat salah tebak diukur di Fase 0 dengan HAR nyata (tipe sebenarnya dari Chrome DevTools).

### 3.4 Respons blokir

| Tipe | Respons |
|---|---|
| Semua di MVP | `200 OK`, `text/plain`, body kosong (06 §8.2) |
| Dengan redirect resource (Fase 2) | Body resource (`noop.js` → `(function(){})()`, gambar 1×1 transparan, `noop.json` → `{}`) dengan `contentType` sesuai dan `Access-Control-Allow-Origin: *` (31 Desember 2026), supaya tag skrip dengan `crossorigin` juga menerimanya |
| `Subdocument` (iframe iklan) | Body kosong; ruang iframe disembunyikan oleh aturan kosmetik bila ada |

### 3.5 Kosmetik

Alur di 01 §5.4, kode di 04 §3.3 dan 06 §8.3. Batas: maksimal 1.000 class/id per batch, debounce 120 ms, berhenti mengamati setelah 30 detik tanpa mutasi baru untuk menghemat baterai pada halaman SPA yang terus berubah (diamati ulang saat navigasi `pushState`).

**Filter prosedural** (19 Desember 2026, B2): `adblock` 0.13.5 dibangun tanpa `css-validation`, jadi aturan seperti `##.iklan:has-text(Sponsored)` tiba sebagai teks selektor biasa. `rust/src/app/procedural.rs` memisahkannya dari CSS host (selektor dengan `:has-text`, `:has`, `:upward`, `:matches-css`, `:xpath`, `:remove()`, `:style()`), lalu `host_script()` menaruh `var R=[…]` di depan `procedural.js`. Skrip itu menjalankan aturan saat dokumen siap dan sesudah mutasi DOM, dengan batas yang sama seperti generic hide. Ketiga platform memakai skrip yang sama, tanpa kode per platform. Aturan prosedural ikut sakelar kosmetik dan allowlist situs.

### 3.6 Starter list

`rust/assets/starter.txt`: 124 aturan `||domain^$third-party` (3,6 KB) untuk jaringan iklan dan pelacak besar (doubleclick, googlesyndication, adnxs, criteo, taboola, outbrain, mgid, amazon-adsystem, dll.). Daftar domainnya kurasi sendiri di `tool/make_starter.py`. Skrip hanya memasukkan domain yang juga diblokir EasyList/EasyPrivacy, sehingga starter tidak pernah memblokir sesuatu yang diizinkan list penuh; 14 domain kurasi tertolak dengan alasan itu pada 3 November 2026. Upaya memeringkat aturan langsung dari teks list gagal (CDN bersama dan jaringan dengan ribuan subdomain pelanggan mendominasi). Atribusi EasyList tetap ditulis di Pengaturan → About → Open source lists. Dibangkitkan ulang tiap rilis. Dipakai sampai list penuh terpasang pada first run, dan sebagai fallback bila semua list rusak.

### 3.7 Kontrol pengguna

| Kontrol | Lokasi | Efek |
|---|---|---|
| Tombol situs di omnibox | Ketuk ikon tune (badge = jumlah diblokir) | Lembar situs dua tingkat: ringkasan berisi koneksi, sakelar "Block ads on this site" dengan jumlah diblokir di halaman ini, laporan privasi, Tampilan sederhana bila artikel, izin dan cookie; penjelasan koneksi dengan sertifikat dan rincian blokir di tingkat kedua (docs/decisions/2026-12-07-omnibox-satu-tombol.md §Revisi) |
| Sakelar per situs | Lembar situs | `set_site_enabled(host, false)` → allowlist (domain terdaftar) → muat ulang halaman |
| Sakelar global | Pengaturan → Ad blocking | `adblock`, `cosmetic` |
| List | Pengaturan → Ad blocking → Filter lists | Aktif/nonaktif, update sekarang, status per list |
| Skrip saya | Pengaturan → Ad blocking → My scripts | Ada (19 Desember 2026, B6). User script ditempel atau diimpor dari file `.user.js` (≤ 1 MB); header `@name`, `@match`, `@run-at` dibaca, sakelar per skrip, tidak diunduh dari URL. Disimpan core (migrasi 0007, `UserScriptService`, panggilan `scripts.*`). Tiap skrip dibungkus IIFE, hanya frame utama, dengan penjaga RegExp atas alamat tanpa `#`; badannya di `try`, dan `@run-at document-end` menunggu `DOMContentLoaded`. Tidak pernah jalan di incognito. Android mendaftarkan semua skrip aktif sekali per WebView tab biasa dengan origin `*` (`scripts.allEnabled`), karena skrip yang ditambah saat `shouldOverrideUrlLoading` tidak sampai ke dokumen pertama origin baru. iOS menambah `WKUserScript` per navigasi (`scripts.forUrl`). Desktop menambahkannya di `pagekit::page_scripts` untuk tab biasa |
| Halaman diblokir `$document` | Halaman "This page is blocked by your filters" dengan Go back dan Open anyway | Ada (minggu 17). Navigasi frame utama diperiksa sebagai dokumen (`AdblockService::check_navigation`): aturan host `||situs^` tanpa tipe ("strict blocking" uBO, diikuti `adblock`) dan aturan `$document` memblokir halaman, exception `@@||situs^$document` membebaskannya, situs di allowlist atau adblock mati tidak diperiksa. Diperiksa pada alamat yang diketik atau dibuka dan pada tautan serta redirect GET; back/forward dan muat ulang tidak. Go back (juga tombol back) kembali ke halaman sebelumnya atau halaman tab baru; Open anyway membuka halaman dan membiarkan domain terdaftarnya selama app berjalan. Halaman yang diblokir tidak dimuat dan tidak masuk riwayat |
| Pop-up iklan | Tab yang dibuka halaman (`window.open`, tautan `target=_blank`) | Ada (minggu 17). Tab itu ditutup sendiri, halaman pembuka tetap tampil, catatan "Pop-up ad blocked" muncul sebentar, dan perisai halaman pembuka bertambah satu. Iklan bila alamatnya cocok aturan `||host^$popup` atau halamannya diblokir (baris di atas). `adblock` 0.13.5 membuang semua aturan `$popup`, jadi aturan berbentuk host saja (`||host^$popup`, boleh dengan `third-party`/`3p`/`important`) dikumpulkan sendiri saat engine dibangun, dikurangi exception `@@||host^$popup`, dan disimpan di `engine.meta.json` (`popup_hosts`); aturan dengan `domain=` atau path dilewati. 12 list yang aktif di emulator memberi 2.535 host. Diperiksa pada alamat pertama tab pop-up (`shouldOverrideUrlLoading`, `shouldInterceptRequest` frame utama, dan `onPageStarted` untuk redirect) dan pada navigasi tanpa gestur sesudahnya; situs pembuka di allowlist atau adblock mati: tidak diperiksa. Tab yang dibuka halaman lalu hanya menyerahkan alamatnya ke app lain (`intent:`, `market:`) juga ditutup, dan Go back dari halaman diblokir di tab seperti itu kembali ke pembukanya, bukan ke halaman tab baru. Pop-up tanpa ketukan tetap diblokir kecuali situs diizinkan di Site settings (§11) |

### 3.8 iOS dan desktop WebKit (Fase 8, Fase 9)

Desktop Tauri (ADR-31) memakai JSON yang sama. Di macOS JSON itu dikompilasi ke `WKContentRuleList`, dan di Linux ke content filter WebKitGTK. Windows tidak memakai JSON ini, melainkan memeriksa request WebView2 (`WebResourceRequested`) dengan engine Rust seperti Android.

Pemblokiran desktop minggu 32 (rencana `docs/superpowers/plans/2026-12-08-desktop-blocking.md`):

- **`pagekit`** (`apps/desktop/src-tauri/src/pagekit.rs`) memuat logika halaman yang sama di tiga OS. Isinya:
  - skrip awal dokumen frame utama: prelude `__ctPost`, `Shield.script` iOS (WebKit saja), shim `ctGeneric` dengan `generic_hide.js` Android, skrip host yang dijaga `location.host`, dan cadangan `fallback.js`;
  - keputusan navigasi frame utama (`decide`);
  - jawaban pesan halaman di saluran `ct`: `generic`, `cosmetic`, dan `res`. Batasnya sama dengan iOS: badan 1 MB, 500 baris, URL 4.096 karakter.
- **macOS:** wry menanyakan `on_navigation` untuk setiap frame tanpa menyebut frame mana. Karena itu app membungkus delegate navigasi wry dengan proxy (objc2):
  - frame utama mendapat `decide`, list WebKit, dan skripnya sendiri;
  - frame lain hanya ditolak untuk file: dan skema app, sehingga srcdoc, blob, dan data tetap jalan;
  - pesan `ct` hanya diterima dari frame utama.

  Bila status list berubah, navigasi GET dimulai ulang sekali, seperti iOS.
- **Linux:** aksi navigasi WebKitGTK tidak membawa tanda frame, dan handler Tauri menjawabnya lebih dulu. Tanda frame utama baru ada di keputusan respons (`is_main_frame_main_resource`, WebKitGTK 2.40). Di sanalah `decide`, filter, dan skrip halaman dipasang. Akibatnya:
  - request halaman yang diblokir sudah sampai ke situs, walau halamannya tidak ditampilkan;
  - `removeparam` dilewati;
  - back, forward, dan reload diperiksa seperti tautan;
  - filter diganti tanpa muat ulang;
  - pesan `ct` bisa datang dari frame mana pun.
- **Windows:**
  - `NavigationStarting` (frame utama) diteruskan ke `decide`, dan `FrameNavigationStarting` ke aturan frame.
  - Setiap request, termasuk dokumen iframe, diperiksa lewat `WebResourceRequested` dengan `tab_id` tab. Perisai menghitung request nyata dan diperbarui paling sering tiap 500 ms.
  - Request yang diblokir dijawab `302` ke `data:,` (31 Desember 2026). WebView2 tidak punya panggilan untuk membatalkan request, dan bagi halaman jawaban apa pun, juga `403`, adalah request yang berhasil: `fetch` dengan `no-cors`, cara situs uji pemblokir iklan bertanya, menganggapnya lolos. Pengalihan ke `data:` adalah network error menurut standar Fetch, tanpa menyentuh jaringan. Diukur di WebView2 158: `fetch`, XHR, worker, EventSource, gambar, skrip, CSS dan video semuanya gagal. Dokumen frame tetap `403` kosong, karena kotaknya menampilkan apa yang diberikan mesin.
  - Skrip dengan aturan `$redirect` (`adsbygoogle.js`, `gpt.js`, `analytics.js`, `gtm.js` dan lainnya) dijawab skrip penggantinya dari core, status `200` dengan `Access-Control-Allow-Origin: *` (31 Desember 2026). Sebelumnya, sampai desktop 1.0.0, skrip aslinya dibiarkan dimuat. Situs uji yang menganggap jawaban apa pun sebagai lolos tetap menghitung host itu tidak diblokir, padahal tidak ada request yang keluar.
  - Skrip dipasang sekali per tab dan dibungkus agar hanya berjalan di frame atas. Karena itu CSS dan scriptlet host datang lewat `fallback.js`, sedikit setelah halaman mulai.
  - Pesan halaman juga sampai ke handler IPC Tauri, yang menolaknya karena halaman web tidak punya izin.
- **Halaman diblokir** ditampilkan oleh chrome (`<ct-blocked>`), bukan oleh halaman web. Untuk tab itu chrome mengisi jendela dan menawarkan "Go back" serta "Open anyway". "Open anyway" membuka host tanpa list selama app hidup.
- **Perisai:** tombol situs di omnibox menampilkan jumlah. Menunya berisi kalimat jumlah dan sakelar "Block ads on this site".
- **Pop-up:** setiap jendela baru dari halaman ditolak.
  - Pop-up iklan (`check_popup`) dihitung di perisai pembuka, dan toolbar menulis "Pop-up ad blocked".
  - Pop-up lain dibuka sebagai tab tepat setelah pembukanya; incognito mengikuti pembuka.
  - `window.opener` hilang, jadi login lewat pop-up belum jalan (minggu 33).
  - Aturan `||host^$popup` di My filters belum masuk `popup_hosts` di semua platform (rust/src/app/filters.rs).
- **Pengujian:** e2e macOS lulus (17 mode, di antaranya cosmetic, frames, shield, blocked, site, popup, geometry), dengan jendela tersembunyi tanpa ikon Dock. Linux hanya dicek lewat `cargo check` dan clippy di container; Windows lewat `wincheck`. Keduanya diuji di VM di akhir Fase 9.


`shouldInterceptRequest` tidak ada di WKWebView. Network filter dikonversi ke JSON content blocker (`adblock` fitur `content-blocking`, `CbRuleEquivalent`), dipecah per 50.000 aturan, dikompilasi sekali ke `WKContentRuleList` dan di-cache WebKit (dikompilasi ulang hanya saat list berubah). Aturan yang tidak bisa dikonversi (sebagian regex, `$redirect`) hilang; persentasenya dicatat. Kosmetik tetap lewat skrip dokumen yang sama (`WKUserScript`).

Terpasang di spike minggu 22 (`docs/decisions/2026-12-04-minggu22-ios-spike.md`): metode dispatcher `adblock.contentRules` membaca list aktif seperti `rebuild`, hanya filter jaringan (`RuleTypes::NetworkOnly`), membuang `css-display-none`, dan menulis `rules-<n>.json` (≤ 50.000 aturan blokir per file, lalu semua aturan `ignore-previous-rules`, karena pengecualian WebKit hanya berlaku di list-nya sendiri). Swift mengompilasi ulang hanya bila `key` (sha256 list) berubah. Preset Maksimal di simulator: 95,1% dari 168 876 filter jaringan terkonversi, 185 372 aturan di 4 list, kompilasi WebKit 9,4–12,9 s di CPU Mac, start berikutnya 35 ms dari cache. Kosmetik di iOS: script host dijaga `location.host` (WKUserScript tidak punya batas origin), `generic_hide.js` yang sama dengan Android lewat shim `ctGeneric`, dan cadangan asinkron `ctCosmetic` untuk redirect ke host lain. Negara SIM tidak tersedia di iOS (ADR-30): list regional dipilih dari bahasa dan region perangkat.

Browser minggu 23–24 (`docs/decisions/2026-12-04-minggu23-24-ios-browser.md`):

- File `rules-<n>.json` dihapus setelah WebKit berhasil mengompilasinya. `adblock.contentRules` menjawab `cached` bila `key` sama walau file sudah tidak ada, dan menulis ulang dengan `force: true` hanya bila WebKit kehilangan list-nya. Panggilan bersamaan dikunci satu per satu. Desktop macOS melakukan hal yang sama (`engine/macos`): JSON dihapus setelah semua list masuk ke store (21 MB untuk preset Maximum), dan ditulis ulang sekali per pemuatan bila list hilang dari store. Linux masih menyimpan JSON-nya.
- Tiap tab punya `WKUserContentController` sendiri, termasuk tab anak dari `window.open` (WebKit memberi konfigurasi pembuka; controller-nya diganti). Sakelar per situs melepas list `bi-<n>` dari tab itu sebelum navigasi frame utama; bila status berubah di tengah keputusan navigasi GET, navigasi dibatalkan dan dimuat ulang supaya WebKit memakai list baru. "Open anyway" di halaman diblokir juga melepas list untuk host itu selama app hidup, karena aturan WebKit ikut memblokir dokumennya.
- Hitungan perisai adalah perkiraan: skrip halaman (frame utama, dunia `.page`) mengumpulkan URL `img`, `script`, `iframe`, stylesheet, `fetch`, XHR dan `sendBeacon`, tanpa duplikat, tiap 500 ms ke handler `ctRes`; Swift memeriksanya dengan `adblock.checkRequest` di antrean latar (dihitung ke `stats_daily` seperti Android). Hitungan mulai dari 0 saat dokumen baru commit, bukan saat navigasi diputuskan: halaman lama masih bisa memuat iklan sampai halaman baru tiba, dan link ke `#bagian` di halaman yang sama bukan halaman baru. Kelompok yang diperiksa saat dokumen sudah berganti tidak dihitung. Request dari CSS, font dan iframe pihak ketiga tidak terlihat.
- Saat app dibuka, halaman (termasuk tab dari sesi) menunggu engine dan list WebKit, paling lama 3 s; tanpa itu halaman pertama dimuat tanpa pemblokiran.
- Tab beku menyimpan `WKWebView.interactionState`, jadi riwayat Back/Forward-nya kembali saat dibuka lagi. Sesi di disk tetap URL; tab halaman tab baru tidak disimpan (seperti Android).
- Incognito: satu `WKWebsiteDataStore.nonPersistent()` untuk semua tab incognito, dilepas saat tab incognito terakhir ditutup. Di app switcher halaman incognito ditutupi; iOS tidak punya padanan `FLAG_SECURE`.

Layar data minggu 25–26 bagian A (`docs/decisions/2026-12-05-minggu25-26-ios-layar-data.md`):

- JavaScript dan pop-up per situs diputuskan di `decidePolicyFor` frame utama: `WKWebpagePreferences.allowsContentJavaScript` dan `javaScriptCanOpenWindowsAutomatically` dari `sites.sitePermission`, jadi berlaku sejak skrip pertama halaman. Pop-up diblokir tetap membuka jendela dari ketukan pengguna, seperti `onCreateWindow` Android.
- Iklan mati secara umum melepas list WebKit dari semua tab yang terbuka; mengganti level atau list membangun ulang engine lalu list WebKit di latar.
- Clear browsing data memakai rentang waktu juga untuk data situs dan cache (`removeData(ofTypes:modifiedSince:)`). WebKit mengabaikan tanggal itu untuk cookie (simulator iOS 27.2, diuji): cookie dalam rentang dihapus satu per satu menurut properti `Created` (detik penuh, awal rentang dibulatkan ke bawah); cookie tanpa tanggal tetap.
- Unduhan lewat `WKDownload`: respons yang tidak bisa ditampilkan, `Content-Disposition: attachment`, dan tautan `download`. Nama dari WebKit lalu `downloads.suggestFileName`; bentrok nama menjadi "nama (1).ext". File di `Documents/Downloads` (terlihat di Files: On My iPhone › CTBrowser); `local_uri` hanya nama file karena path kontainer berubah tiap update. Unduhan yang berjalan saat app berakhir ditandai gagal di start berikutnya.

Fitur halaman minggu 25–26 bagian B (`docs/decisions/2026-12-05-minggu25-26-ios-fitur-halaman.md`):

- Skrip milik app (catatan sentuhan untuk menu tekan lama, `SELECTION_JS` untuk Search) berjalan di dunia `.defaultClient`, tidak terlihat oleh skrip halaman. `Cosmetics.install` mengosongkan skrip pengguna tiap navigasi, jadi catatan sentuhan dipasang ulang di sana.
- Copy image dan Share image mengambil gambar lewat `WKDownload` dari web view tab (cookie store tab, proxy Secure DNS, aturan http WebKit; batas 10 MB), bukan `URLSession` app yang terikat ATS.
- Salinan offline (`.webarchive`) dimuat tanpa skrip halaman (`allowsContentJavaScript = false`), juga saat dimuat ulang, dan tidak dicatat di History.
- Menu teks halaman dibangun WebKit di `WKWebView` sendiri, tidak lewat rantai responder ke view controller (diukur, simulator iOS 27.2), jadi Search dipasang di subclass `PageWebView`.

---

## 4. Omnibox

### 4.1 Klasifikasi input (`classify_input`)

Urutan aturan, berhenti di aturan pertama yang cocok:

| # | Input | Hasil |
|---|---|---|
| 1 | Kosong setelah trim | Tidak ada aksi |
| 2 | Diawali skema `http://`, `https://` | URL apa adanya (dinormalisasi) |
| 3 | Diawali `about:`, `data:` | `about:blank` diizinkan; `data:` ditolak dari omnibox → pencarian |
| 4 | Diawali `javascript:`, `file:`, `intent:`, `content:` | Pencarian (tidak pernah dimuat sebagai URL, 07 §4.2) |
| 5 | Mengandung spasi | Pencarian |
| 6 | `localhost` atau `localhost:port` (+ path) | `http://` + input |
| 7 | IPv4 / `[IPv6]` (+ port, path) | `http://` + input |
| 8 | Host dengan titik dan TLD dikenal di Public Suffix List (`rust/assets/psl.txt`, `domain::psl`), mis. `kompas.com`, `detik.com/news` | `https://` + input |
| 9 | Diakhiri `?` atau diawali `?` | Pencarian tanpa `?` |
| 10 | Lainnya (`browser`, `cuaca jakarta`) | Pencarian dengan mesin pilihan |

`https://` dipilih untuk input tanpa skema; bila gagal TLS/koneksi, halaman error menawarkan "Try http://". Target `classify_input` < 50 µs (03 §6.6).

### 4.2 Saran

| Sumber | Kapan | Maks |
|---|---|---|
| Autocomplete inline | Prefiks host dari history (`typed_count` tinggi). Di Android, completion diambil keluar dari field sebelum setiap edit keyboard (`OmniboxField`, seperti Chrome): keyboard yang menyusun kata (Xiaomi di Redmi) mengirim ketikan berikutnya sebelum melihat completion, jadi "bis" + "hare.app" tidak menjadi "bisbishare.app". Backspace di atas completion hanya menghapus completion | 1 |
| History + bookmark (FTS5 + frecency, 02 §4) | Setiap ketikan, tanpa debounce | 5 |
| Mesin pencari | Debounce 150 ms, ≥ 2 karakter, bukan incognito, `suggestions = true` | 4 |
| Clipboard | Omnibox difokuskan dan clipboard berisi URL (Android 12+ menampilkan notifikasi sistem saat isi dibaca; di sana hanya klasifikasi sistem dilihat, isi dibaca saat pengguna mengetuk "Link you copied") | 1 |

Item tidak berpindah posisi saat pengguna sedang menyentuhnya; saran jarak jauh ditambahkan di bawah saran lokal.

**Penelusuran trending** (7 Desember 2026, docs/decisions/2026-12-07-trending.md): saat field kosong, di bawah halaman saat ini dan link yang disalin, bagian "Trending in <negara>" dengan paling banyak 6 kata kunci dari `https://ctbrowser.com/api/trending?geo=XX` (Google Trends per negara, cache 1 jam di server, 3 jam di ponsel). Negara: jaringan seluler, SIM, lalu region (Android); region (iOS); IP sebagai cadangan di server. Ketuk = cari dengan mesin pilihan. Tidak di incognito; Settings › Search › Trending searches.

### 4.3 Mesin pencari

Default DuckDuckGo (selaras privasi); pilihan Google, Bing, Brave Search, Startpage, Ecosia (03 §9.2). Dipilih di onboarding dengan satu layar (default sudah terpilih, bisa dilewati).

---

## 5. Incognito

Incognito adalah **mode per tab**, bukan jendela atau proses terpisah. Detail kontrol di 07 §3 dan ADR-23.

| Hal | Normal | Incognito |
|---|---|---|
| Warna toolbar | Tema | Gelap tetap, ikon topeng |
| History, sesi, thumbnail disk | Ya | Tidak |
| Cache HTTP | Ya | Tidak |
| Cookie, storage, cache | Persisten (profil default) | Profil terpisah `ct_incognito`, dihapus saat incognito terakhir ditutup (ADR-23) |
| Saran mesin pencari | Ya | Tidak |
| Adblock | Ya | Ya (selalu) |
| Bookmark | Bisa ditambah | Bisa ditambah (aksi eksplisit pengguna) |
| Screenshot/recents | Boleh | `FLAG_SECURE` |

Tab incognito baru menampilkan penjelasan singkat dan jujur tentang apa yang tidak disembunyikan (ISP, situs yang dikunjungi, unduhan yang tetap di folder Download). Perangkat tanpa `MULTI_PROFILE` tidak ditawari incognito (ADR-23).

Desktop (minggu 33): incognito juga mode per tab.

- **macOS:** semua tab incognito berbagi satu `WKWebsiteDataStore` non-persisten, jadi login di satu tab incognito berlaku di tab incognito lain. Saat tab incognito terakhir ditutup, datanya dihapus dan store dilepas; tab incognito berikutnya mendapat store baru.
- **Windows:** InPrivate WebView2, satu sesi per profil.
- **Linux:** wry memberi tiap tab incognito konteks WebKitGTK efemeral sendiri, jadi login tidak terbawa antar tab incognito. Diperiksa di VM.
- **Tab incognito kosong:** penjelasannya mengisi jendela, dengan teks yang sama seperti Android.

---

## 6. Unduhan

### 6.1 Alur

```mermaid
sequenceDiagram
  participant WV as WebView
  participant A as App Kotlin (DownloadGateway)
  participant R as Rust
  participant K as DownloadManager sistem
  WV->>A: DownloadListener.onDownloadStart(url, UA, contentDisposition, mime, length)
  A->>R: suggest_file_name(...)
  A->>A: lembar: nama, ukuran, [Download]
  A->>K: enqueue(url, fileName, mime, UA, cookie, referer)
  K-->>A: systemId
  A->>R: create_download(..., systemId, incognito)
  K-->>A: broadcast ACTION_DOWNLOAD_COMPLETE(systemId)
  A->>R: update_download_status(Done, total, localUri)
  A->>A: snack bar "Downloaded" dengan aksi Open
```

### 6.2 Layar unduhan

Seperti halaman Download Chrome (docs/decisions/2026-12-06-halaman-unduhan.md): baris penyimpanan terpakai, tab jenis file (hanya jenis yang ada), file dikelompokkan per hari dengan yang terbaru di atas, gambar dan video sebagai kartu ber-thumbnail, cari nama dan situs. Tiap file: ikon jenis, nama, "ukuran • domain", aksi (buka, batal, hapus dari daftar, hapus file; iOS juga share dan rename). Status berjalan diperbarui tiap 1 detik hanya selama layar terbuka (04 §8).

### 6.3 Batasan

- Unduhan `blob:` dan `data:` (dibuat JS) tidak bisa lewat `DownloadManager`: isinya diambil lewat `evaluateJavascript` (`FileReader` → base64, maks 50 MB) dan ditulis lewat `MediaStore` (API 29+) atau folder Download (API 24–28). Callback WebView membuang atribut `download` tautan untuk URL ini, jadi skrip document-start mencatat namanya (06 §9).
- Unduhan dari tab incognito tetap berada di folder Download sistem; dialog menyebutkannya.

### 6.4 Desktop

Minggu 33, lewat `on_download` wry (`apps/desktop/src-tauri/src/downloads.rs`):

- **Nama:** nama dari engine (mengikuti `Content-Disposition`), tanpa nomor ` (n)` yang ditambahkan engine sendiri terhadap folder Downloads sistem. Lalu `safe_name`: tanpa pemisah folder, karakter yang ditolak OS, titik di depan, atau nama perangkat Windows (`CON`, `COM1`, …), maksimal 200 byte dengan ekstensi tetap, dan `download` bila kosong.
- **Tempat:** folder Downloads sistem, dengan nama unik `nama (1).ext`, `nama (2).ext`. Nama unduhan yang sedang berjalan ikut dihitung terpakai.
- **Catatan core:** `create_download`, lalu Running, lalu Done dengan ukuran file, atau Failed. File setengah jadi dihapus.
- **Kabar:** toolbar jendela tab asal menampilkan "Downloading %1$s", lalu "Downloaded %1$s" dengan tombol Show, atau "%1$s could not be downloaded". Show memilih file di Finder atau Explorer; di Linux membuka foldernya. Path diambil dari catatan core, bukan dari chrome.
- **Ask before downloading (minggu 34):** bila sakelarnya nyala, dan selalu untuk tab incognito seperti Android, nama dan folder ditanyakan lewat panel simpan OS (`save_panel.rs`: `NSSavePanel` macOS, `GtkFileChooserNative` Linux, `IFileSaveDialog` Windows) sebelum unduhan dicatat. Batal berarti tidak ada file, catatan, atau kabar. Panel tidak menampilkan ukuran, jadi baris Settings hanya berisi judulnya.
- **Layar Downloads (minggu 34):** `ctbrowser://downloads`, file per hari, pencarian nama, chip jenis seperti `DownloadKind` Android. Per file: Open dan Show hanya untuk yang selesai, lalu Delete file dan Remove from list. Unduhan yang berjalan tidak bisa dibatalkan karena wry tidak punya pembatalan.
- Unduhan incognito tercatat sebagai incognito dan filenya tetap di folder yang dipilih.
- Tidak ada pause/resume manual; `DownloadManager` melanjutkan sendiri setelah koneksi pulih.

---

## 7. Startup dan update filter

| Tahap | Waktu target | Isi |
|---|---|---|
| Proses → `CtApp.onCreate` | sistem | — |
| `System.loadLibrary` + `initCore` | < 30 ms | dlopen, buka DB, migrasi kosong |
| Frame pertama | < 400 ms sejak proses | Toolbar + tab terakhir (WebView dibuat) |
| `load_engine` | < 150 ms | `deserialize` `engine.dat` di thread Rust |
| Halaman tab terakhir mulai dimuat | setelah engine siap atau 300 ms (01 §5.1) | |
| Cek update filter | frame pertama + 2 detik, bila > 6 jam (04 §4.5) | Latar, tidak menghalangi |

First run: onboarding satu layar (level blokir, mesin pencari) ditampilkan sementara list diunduh; starter list aktif sejak awal. Tidak ada pertanyaan crash report (ADR-27).

Update latar (19 Desember 2026, B7), tanpa pustaka baru:

- **Android:** `adblock/FilterUpdateJob.kt`, `JobService` id 4201 lewat `JobScheduler` bawaan (bukan WorkManager): tiap 24 jam, jaringan apa saja, baterai tidak lemah, tidak bertahan setelah reboot (dijadwalkan ulang saat app dibuka). Job memanggil `FilterUpdateCoordinator.update(force = false)`, jadi list yang belum jatuh tempo tidak diunduh.
- **iOS:** `Adblock/FilterRefresh.swift`, `BGAppRefreshTask` `com.ctbrowser.filters`, paling cepat 12 jam; `UIBackgroundModes` hanya `fetch`. Task memulai core dan `FilterUpdater().run(force: false)`; aturan WebKit dikompilasi ulang saat app dibuka berikutnya, karena `ContentRules.prepare` membandingkan kunci list.
- **Desktop:** selama app berjalan, putaran di `main.rs` memanggil `updater::run(false)` tiap `updater::PERIOD` (6 jam) setelah run pertama di detik ke-10.

Desktop (minggu 34, `apps/desktop/src-tauri/src/updater.rs`, `fetch.rs`):

- **Kapan:** 10 detik setelah jendela pertama, list yang jatuh tempo diunduh, sama seperti `FilterUpdateCoordinator` Android. Update juga berjalan lewat Update lists now, saat level diganti, dan saat halaman Filter lists ditinggalkan setelah ada perubahan. Hanya satu update berjalan; permintaan kedua menunggu hasilnya.
- **HTTP:** memakai HTTP milik OS, tanpa crate HTTP: `NSURLSession` ephemeral (macOS), libsoup bawaan WebKitGTK (Linux), WinHTTP (Windows). Tanpa cookie dan cache, batas 30 detik, dengan `If-None-Match`/`If-Modified-Since`.
- **Kegagalan:** list yang tidak terjangkau dicatat core sebagai `HTTP 0`, dan layar menampilkan "Could not download the lists. Check your connection."
- **Setelah unduhan:** core membangun ulang engine sekali. Engine WebKit memuat set list baru secara utuh. Tiap tab memasangnya di navigasi main-frame berikutnya, lewat hitungan generasi di proxy navigasi macOS dan handler Linux. Windows bertanya ke core per request, jadi engine baru langsung dipakai.

---

## 8. Anggaran performa dan ukuran

Semua angka di bawah adalah **target**; kolom "Asumsi" menjelaskan kondisi pengukuran. Angka terukur ditulis ke `docs/decisions/` per rilis.

### 8.1 Startup

| Metrik | Target | Asumsi |
|---|---|---|
| Cold start → frame pertama | ≤ 400 ms (menengah bawah), ≤ 250 ms (atas) | Release, tanpa debugger, `adb shell am start -W` (`TotalTime`). Era Flutter: Redmi Note 8 486–601 ms (peluncuran pertama setelah instal 1.069–1.345 ms), REDMI Note 17 Pro 906 ms peluncuran pertama setelah instal (2 Desember 2026); belum lulus. App native minggu 18: Note 8 617–809 ms, Note 17 Pro 620–972 ms; belum lulus (`docs/decisions/2026-12-04-minggu18-performa.md` §4). Sesudah itu WebView dibuat setelah frame pertama (`BrowserActivity.watchFirstFrame`): Note 17 Pro 464–652 ms, median 476 (§4.1 catatan itu); belum lulus. Note 8 belum diukur ulang |
| Cold start → engine siap | ≤ 600 ms | `engine.dat` preset Maksimal (09 §3.2). Minggu 18: Note 8 657–792 ms (Standar), Note 17 Pro 611–737 ms (Maksimal); belum lulus. Sesudah perbaikan cold start: Note 17 Pro 420–565 ms, lulus; Note 8 belum diukur ulang |
| Warm start | ≤ 150 ms | |

### 8.2 Adblock

| Metrik | Target | Asumsi |
|---|---|---|
| `check_network_request` di Rust | p50 ≤ 50 µs, p99 ≤ 150 µs (ADR-16) | Kelas Snapdragon 665 (Redmi Note 8). Fase 0, `"s"`: Standar p50 30 / p99 72 µs, Maksimal p50 36 / p99 90 µs (korpus beranda); `Request::new` sendiri 6 / 12 µs |
| `shouldInterceptRequest` end-to-end (JNI) | Informasi, bukan syarat (ADR-28); dulu p95 ≤ 0,3 ms | Timestamp `SystemClock.elapsedRealtimeNanos` di `TabWebViews` dan `FastInterceptor` (build dev, `core/Bench.kt`); gate G5. Minggu 18: p95 0,8–9,6 ms (Note 8), 2,3–3,6 ms (Note 17 Pro); belum lulus. JNI 2–4 µs; selisihnya clock CPU yang turun di antara request dan antrean CPU saat memuat (catatan minggu 18 bagian 3) |
| Waktu muat halaman, adblock ON vs OFF (G5, ADR-28) | Median ON ≤ OFF per situs | 5 situs 09 §8.3, cache HTTP WebView dikosongkan tiap muat, ON dan OFF bergantian; `tool/bench/phone.py --pageload N` (build dev). 4 Desember 2026, Note 17 Pro: ON 2,8–5,6 kali lebih cepat di 5 situs, lulus; tampil pertama ON +113 sampai +265 ms di 4 situs (informasi, catatan minggu 18 bagian 3.4). Note 8 belum |
| Lintas JNI `CtCore.check` | p95 ≤ 25 µs | `bench replay` rapat (build dev). Minggu 18: 2,4 µs (Note 17 Pro), 4,1–4,8 µs core besar / 17,0 µs core kecil (Note 8) |
| Build engine dari teks | ≤ 2 s | Thread latar. Redmi Note 8 `"s"`: 505 ms (Standar), 863 ms (Maksimal); puncak RSS build + 25 / + 43 MB |
| `deserialize` `engine.dat` | ≤ 150 ms | Redmi Note 8: 14 ms (Standar), 26 ms (Maksimal) |
| Memori engine (RSS tambahan) | ≤ 25 MB | Redmi Note 8 (`/proc/self/statm`): 12,8 MB (Standar), 21,8 MB (Maksimal). Minggu 18, Note 17 Pro: 10,9 MB (Standar), 20,1 MB (Maksimal), proses terpisah (`fase0_spike check`) |
| Ukuran `engine.dat` | ≤ 22 MB | Fase 0: 11,1 MB (Standar), 19,9 MB (Maksimal). Hanya disk, bukan unduhan |

### 8.3 UI

| Metrik | Target | Asumsi |
|---|---|---|
| Frame saat menggulir halaman berat dan saat animasi chrome | Frame janky berbasis deadline (`Janky frames` di `gfxinfo`, Android 12+) ≤ 1% dan "Frame deadline missed" ≤ 1%. Percentil durasi frame dan janky legacy dicatat sebagai informasi, bukan syarat (revisi 2 Desember 2026, 08 §5 G-NATIVE) | `adb shell dumpsys gfxinfo <paket> reset` lalu 12 gesekan di detik.com, 3 kali (cara ADR-21). Era Flutter: Redmi Note 8 5,9–6,8% janky, p90 14–15 ms; REDMI Note 17 Pro pemakaian bebas 8,15% janky (legacy), p90 28 ms (ADR-24) |
| Latensi input | Frame "high input latency" ≤ 1% | `gfxinfo` yang sama. Minggu 18: angkanya 0–200% di Redmi Note 8, juga dengan `input swipe` sungguhan (jumlah melebihi frame), jadi tidak bisa dipakai; perlu cara ukur lain. 5 Desember 2026, cara lain: `screenrecord` selama `input swipe`, lalu geser konten antar-frame dihitung dari profil baris. REDMI Note 17 Pro, halaman sudah termuat (Wikipedia, gnu.org, detik.com 1,5 s setelah dibuka): konten bergerak 3–41 ms setelah sentuhan pertama |
| Cold start → gulir pertama ditanggapi | Dicatat, belum jadi syarat | 5 Desember 2026, REDMI Note 17 Pro, `devRelease`, tab terakhir detik.com, `atrace` dari `am start` (bench `securedns` di build dev): halaman tergambar 0,90–0,98 s, sentuhan bebas 1,8–2,4 s (sekali 4,6 s saat sistem `criticalLowMemory`). Secure DNS mati atau quad9 tidak beda berarti. Penyebab: beberapa gambar pertama WebView (`WebViewFunctor::drawVk`, raster GPU halaman) 280–530 ms, dan selama itu UI thread menunggu (`postAndWait`), jadi sentuhan tertahan. Batas WebView di HWUI Vulkan, bukan kode app; Chrome menggambar di proses GPU sendiri. Secure DNS memuat Chromium sebelum frame pertama (+ ± 230 ms ke frame pertama, ADR-22), tidak ke gulir pertama |
| Berpindah ke tab hidup | ≤ 100 ms | |
| Berpindah ke tab beku | Frame pertama ≤ 100 ms (thumbnail), halaman dimuat ulang sesuai jaringan | |
| Ketik di omnibox → saran lokal | ≤ 16 ms | 50k history |

### 8.4 Ukuran

App native (ADR-24). Setelah pemangkasan 5 Desember 2026 (`prodRelease`, `tool/size_report.py`): arm64 2,79 MiB (2.922.345 B) = `libct_core.so` 1,78 + resource 0,58 + DEX 0,34 + aset 0,07; armeabi-v7a 2,65; x86_64 2,88 MiB. Sebelumnya, pada hari yang sama, arm64 3,18 MiB (3.333.385 B). Tidak ada fitur yang dibuang. Tiga langkah memangkas `libct_core.so` arm64 dari 5,48 menjadi 4,34 MB mentah:

1. Public Suffix List sebagai data, −661 KB mentah. `rust/assets/psl.txt` (10.855 aturan, 152 KB, 47 KB gzip) dibuat oleh `tool/make_psl.py`. File itu dibaca `domain::psl` dan dipasang ke `adblock` lewat `set_domain_resolver`. Crate `psl`, yang mengompilasi daftar menjadi ± 790 KB kode mesin, keluar. `rust/tests/psl.rs` memastikan jawabannya sama dengan crate lama untuk ± 54 ribu host, termasuk wildcard yang dibayangi aturan yang lebih dalam (`r.cloud.int.apple`). Uji itu membandingkan dengan daftar di dalam crate `psl` (dev-dependency lewat `addr`). Karena itu, daftar diperbarui bersama crate: naikkan `addr`/`psl`, lalu jalankan `python3 -I tool/make_psl.py <rules.txt crate psl>`.
2. SQLite tanpa bagian yang tidak dipanggil core, −274 KB mentah. Bagian ini diatur `LIBSQLITE3_FLAGS` di `rust/.cargo/config.toml` dan hanya berlaku untuk SQLite bundled (Android/Windows). Yang dibuang: FTS3, R*Tree, dbstat, STAT4, metadata kolom, ekstensi, soundex, JSON, UTF-16, API deprecated dan shared cache, progress callback, serta decltype. FTS5 tetap karena omnibox memakainya. Tidak ada simbol SQLite yang tak terdefinisi di `.so`. SQL yang memakai bagian yang dibuang lulus di host (SQLite sistem) tapi gagal di Android. Karena itu, `tool/check.sh rust-device` menjalankan semua tes Rust di emulator dengan SQLite ini; pada 5 Desember 2026 13 target lulus.
3. Relokasi terpaket (`-Wl,--pack-dyn-relocs=android`, API 23+), −211 KB mentah: `.rela.dyn` 243 → 32 KB.

Pemangkasan kedua, 7 Desember 2026 (permintaan pemilik: "compress semua", target di bawah 2,5 MB), tanpa fitur dibuang. `libct_core.so` arm64 deflate 1.879.430 → 1.700.813 B; unduhan APK arm64 (`tool/size_report.py --download`) 2983 → 2808 KB; bila setiap entri dikompres seperti saat Play mengirimnya, 2.496.535 B.

4. `adblock` 0.13.5 di-vendor (`rust/vendor/adblock-0.13.5`, `[patch.crates-io]`) dengan satu perubahan di `Cargo.toml`-nya: `regex` tanpa fitur bawaan, hanya `std`, `perf-dfa`, `perf-cache`, `perf-inline`, `unicode-perl`, `unicode-case`. Lazy DFA tetap, jadi `is_match` tetap cepat; yang keluar: prefilter literal (`aho-corasick`), mesin one-pass dan backtracking, kelas Unicode selain `\w` dan case folding (tidak ada aturan `\p{…}` di list Maksimal). −158 KB deflate. Preset Maksimal, 4.614 request: 119 diblok sebelum dan sesudah; Redmi Note 17 Pro `check` p50 ± 30 µs, p99 ± 83 µs sebelum dan sesudah (ADR-16 tetap terpenuhi). MPL-2.0: sumber dengan perubahan itu ada di folder vendor.
5. SQLite tanpa fungsi tanggal dan waktu, authorizer, trace, `EXPLAIN`, pragma introspeksi, diagnostik opsi kompilasi, dan batas kedalaman ekspresi (`LIBSQLITE3_FLAGS`), −24 KB deflate. `SQLITE_OMIT_INCRBLOB` dicoba lalu dibuang: FTS5 memanggil `sqlite3_blob_open`, dan simbol yang hilang di `.so` baru ketahuan saat library dimuat; build tes Android (`cargo ndk test --no-run`) yang menangkapnya. Tes core lulus di Redmi dengan SQLite bundled.

Yang dicoba lalu ditolak:

- `--icf=safe` tidak melipat apa pun setelah LTO.
- `--icf=all` hanya menghemat 15 KB terkompresi, dengan risiko pada identitas pointer fungsi.
- `opt-level = "z"` menghemat 16 KB deflate, tetapi brotli naik 10 KB dan `check` melambat (baris `libct_core.so` di bawah).
- `regex` tanpa fitur `perf` sama sekali: −205 KB deflate, tetapi `check` 4–5 kali lebih lambat (desktop p50 ± 8 → ± 37 µs), melewati ADR-16.
- IDN dimatikan (`idna_adapter` 1.0.0): −47 KB, tetapi domain non-Latin (misalnya `.рф`) tidak lagi terbaca sebagai alamat. Backend unicode-rs (1.1.x) justru lebih besar dari ICU4X.
- Mengganti `RecyclerView` (pengalih tab, view source) dan `SwipeRefreshLayout`: ± 12 KB terkompresi, tidak sebanding dengan menulis ulang pengalih tab.

Latensi `check` di desktop (`bench_check`, 4.614 request, 118 diblok sebelum dan sesudah, median 8 putaran berselang-seling): p50 5,55 → 5,5 µs, p90 8,55 → 8,4 µs. Lookup suffix memakai satu tabel flag dengan hash FNV-1a, satu lookup per label.

Minggu 18 (4 Desember 2026, `prodRelease`): arm64 2,82 MiB = `libct_core.so` 2,17 + DEX 0,34 + resource 0,23 + aset 0,07; armeabi-v7a 2,63; x86_64 2,92 MiB. Sebelumnya, build `prodRelease` setelah FRB dihapus (`tool/size_report.py`): arm64 2,52 MB = `libct_core.so` 2,12 + DEX 0,25 + resource 0,14 + lainnya < 0,01; armeabi-v7a 2,33 MB; x86_64 2,62 MB. Kolom estimasi di bawah adalah rencana awal:

| Komponen (arm64-v8a) | Estimasi | Catatan |
|---|---|---|
| `libct_core.so` (Rust: adblock + SQLite + JNI + resource uBO) | 2,30 MB terkompresi dengan FRB (2 Desember 2026); 2,12 MB tanpa FRB (4 Desember 2026); 1,78 MiB setelah pemangkasan (5 Desember 2026, di atas) | `opt-level = "s"` (ADR-14). Dicek ulang Fase 2: `"z"` hanya − 4% gzip tapi p50 `check` 4,6 → 10,1 µs. Dicek ulang minggu 18 di Redmi Note 8: `"3"` p50 `check` 28,3 → 25,5 µs (− 11%) tapi gzip 2,26 → 3,03 MB (+ 34%); tetap `"s"` |
| DEX (Kotlin app + `androidx.webkit` + `recyclerview` + `swiperefreshlayout`, R8) | 0,5–1,5 MB | Diukur di spike; tanpa AppCompat/Material/Compose/coroutines |
| Resource (vector drawable, layout, string 13 bahasa) + font Atkinson 2 × ± 19 KB | 0,5–0,7 MB | `localeFilters`, `shrinkResources`. `resources.arsc` 454 KB tanpa kompresi (5 Desember 2026, 13 bahasa); APK rilis arm64 3254 KB |
| **Total APK split arm64** | **target ≤ 6 MB, ambisius ≤ 5 MB** | Batas atas 8 MB; di atasnya ADR baru. Gate G-NATIVE (08 §5) |
| armeabi-v7a | ± 0,3–0,6 MB lebih kecil dari arm64 | |
| Terpasang di perangkat (tanpa data) | ± 10–14 MB | `useLegacyPackaging = false` sejak 5 Desember 2026: `.so` tidak diekstrak; folder app 5,3 MB di emulator, belum termasuk `oat` (di bawah) |

iOS (Release `iphoneos` arm64, belum ditandatangani): biner app 3,50 MiB setelah strip (Swift + Rust core), gzip 1,41 MiB di spike minggu 22; 4,91 MiB, gzip 2,02 MiB setelah minggu 25–26 bagian C, ditambah extension widget 143 KiB (gzip 28 KiB; `docs/decisions/2026-12-05-minggu25-26-ios-tab-sistem.md` §7). Ukuran unduhan App Store menunggu build pertama di App Store Connect. Anggaran iOS ditulis setelah angka itu ada.

Riwayat era Flutter (arm64, terkompresi di APK): Fase 0 8,46 MB; Fase 2 10,33 MB; minggu 8 (2 Desember 2026) 11,64 MB = `libflutter.so` 5,48 + `libapp.so` 2,67 + `libct_core.so` 2,30 + DEX 0,69 + lainnya 0,50.

Ukuran unduhan di Play (5 Desember 2026): dua AAB yang sama kecuali kompresi `.so` diunggah ke internal testing sebagai draft. `versionCode` 11001 memakai `useLegacyPackaging = false`, 11002 memakai `true`. App bundle explorer di Play Console menunjukkan "Size for new installs" 2,64 MB untuk keduanya, karena Play mengompresi unduhan sendiri. Karena unduhannya sama, yang menentukan adalah ukuran terpasang, jadi dipilih `useLegacyPackaging = false`: `.so` disimpan tanpa kompresi dan dimuat langsung dari APK, tanpa diekstrak. Diukur di emulator dengan build `devRelease` arm64:

| `useLegacyPackaging` | `base.apk` | `.so` diekstrak | Folder app (tanpa `oat`) |
|---|---|---|---|
| `true` | 2.923.433 B | 4.338.208 B | 7.128 KB |
| `false` | 5.411.497 B | tidak ada | 5.304 KB (−1,8 MB) |

Logcat memastikan `libct_core.so` dimuat dari `base.apk!/lib/arm64-v8a/` (`nativeloader: ... ok`). Akibatnya, file APK lokal arm64 kini ± 5,4 MB, padahal unduhannya tetap ± 2,6 MB. Karena itu, anggaran di `tool/check.sh` menghitung unduhan, bukan ukuran file: `tool/size_report.py --download` menghitung `.so` tanpa kompresi pada ukuran deflate `-9`-nya. Estimasi lokal sebelumnya, dengan brotli `-q 11` sebagai proksi, memperkirakan ± 2,56 MB untuk `true` dan ± 2,02 MB untuk `false`. Perbedaan itu tidak muncul di Play. Build AAB mematikan split ABI dengan sendirinya, karena AGP menolak bundle selama split APK menyala. Pemangkasan yang dibawa dari era Flutter: scriptlet terminifikasi, `localeFilters`, dan `META-INF/*.version`/`kotlin/**` tidak dipaket. Setiap rilis menjalankan `tool/size_report.py`; kenaikan > 300 KB dari rilis sebelumnya wajib dijelaskan di catatan rilis.

Lima fitur (bacakan halaman, update filter latar, filter prosedural, geser bilah alamat, Skrip saya; 19 Desember 2026), tanpa dependensi baru:

- unduhan APK arm64 (`tool/size_report.py --download`) 2937 KB, +49 KB dari 2888 KB;
- iOS Release `iphoneos` arm64 tanpa tanda tangan, `CTBrowser.app` di-zip `-9` sebagai `Payload`: 2.575.046 B, +26.226 B (+1,0%) dari archive 1.0.4 yang di-zip dengan cara yang sama (2.548.820 B). IPA App Store 1.0.4 sendiri 4.112.078 B.

Profil dan lembar bawah (19 Desember 2026), lalu hemat data bersama perbaikan cache incognito, dan tangkapan layar halaman penuh (20 Desember 2026). Cara ukur sama, tanpa dependensi, model, atau aset baru:

| | Sebelum | Profil dan lembar bawah | Hemat data | Tangkapan layar |
|---|---|---|---|---|
| Unduhan APK arm64 | 3.019.723 B | 3.056.244 B (+36.521 B, +1,2%) | 3.066.256 B (+10.012 B, +0,3%) | 3.081.204 B (+14.948 B, +0,5%) |
| iOS, `Payload` di-zip | 2.575.046 B | 2.657.777 B (+82.731 B, +3,2%) | 2.669.203 B (+11.426 B, +0,4%) | 2.699.957 B (+30.754 B, +1,2%), dengan `-Osize` **2.561.920 B** (sebelum kilatnya) |

Skrip video (`rust/src/app/video.js`, 13,5 KB tanpa komentarnya, yang dibuang `rust/build.rs`) ada di biner ketiga platform dan menyumbang ± 4,6 KB terkompresi.

Sejak 20 Desember 2026 build rilis iOS memakai `SWIFT_OPTIMIZATION_LEVEL = -Osize` (`apps/ios/project.yml`), sebelumnya `-O`. Pada kode yang sama zip turun 138.037 B (−5,1%), biner 4.970.504 → 4.580.848 B, sehingga app lebih kecil daripada sebelum profil. Pekerjaan berat (cek filter, konversi daftar, basis data) ada di core Rust dan tidak berubah.

Pemangkasan sesudah tangkapan layar (20 Desember 2026, permintaan pemilik), tanpa membuang fitur, teks, atau gambar:

| | Sebelum | Sesudah |
|---|---|---|
| Unduhan APK arm64 | 3.081.204 B | 3.016.113 B (−65.091 B, −2,1%) |
| iOS, `Payload` di-zip | 2.564.047 B | 2.366.915 B (−197.132 B, −7,7%) |

- **Lisensi** (Android, iOS, desktop): tiap paragraf disimpan sekali, teks adalah daftar nomor paragraf. Deflate hanya melihat 32 KB ke belakang, jadi teks yang berulang sebelumnya dibayar penuh.
- **Readability** (Android, iOS, desktop): komentar dibuang kecuali lisensi dan asalnya; kodenya sama token demi token.
- **Gambar Android:** ikon launcher dan splash menjadi WebP tanpa kehilangan (piksel sama, `tool/make_icons.py`). `META-INF/androidx/**/LICENSE.txt` tidak ikut karena teksnya ada di About.
- **Teks iOS:** 106 KB, sebelumnya 268 KB terkompresi (06 §11).
- **Font widget iOS:** hanya huruf yang dipakai widget (4,9 KB, sebelumnya 18,7 KB).

Logo enam mesin pencari (20 Desember 2026, permintaan pemilik) di Welcome dan Settings semua platform: vektor dari `tool/engines/*.svg`, ditulis `tool/make_engine_icons.py` sebagai jalur relatif berbilangan bulat di kisi 512 (2,6 KB gzip untuk keenamnya). Unduhan APK arm64 3.021.459 B (+5.346 B, termasuk baris lisensinya).

Hemat data lanjutan (31 Desember 2026: kotak gambar tertahan, Show everything on this site, laporan situs rusak, hitungan mingguan), 1.0.7 → sesudahnya di mesin CI yang sama: unduhan APK arm64 3.058.922 → 3.073.689 B (+14.767 B, +0,5%); IPA 3.965.243 → 3.999.057 B (+33.814 B, +0,9%), tanpa `Symbols` yang tidak sampai ke pengguna 2.471.891 → 2.491.999 B (+20.108 B, +0,8%).

Ukuran di Google Play (1.0.8, 31 Desember 2026): ponsel pemilik menampilkan 2,2 MB. APK buatan Play untuk arm64 (`generatedApks`, varian 3: master 1.850.359 B + arm64 4.169.951 B) menjadi 2.166.044 B dengan `brotli -q 11` dan 2.707.203 B dengan `gzip -9`. `tool/size_report.py --download` (3.073.689 B) lebih besar karena menghitung `resources.arsc` tanpa kompresi dan sisanya dengan deflate: angka itu untuk membandingkan build, bukan ukuran yang dilihat pengguna.

---

### 8.5 Ukuran desktop (ADR-31)

Anggaran awal dari build pertama `apps/desktop`, 8 Desember 2026, macOS arm64, profil rilis seperti `rust/Cargo.toml` (`opt-level = "s"`, LTO penuh, strip):

- DMG 3,09 MB (3.089.002 B);
- `.app` 7,0 MB;
- biner `ctbrowser` 7,0 MB (7.024.016 B).

Spike tanpa LTO dan strip dulu menghasilkan DMG 4,26 MB.

Minggu 32 (pemblokiran setara ponsel, 8 Desember 2026), build dan mesin yang sama:

- DMG 3,13 MB (3.130.878 B), +41.876 B (+1,4%);
- biner `ctbrowser` 7,14 MB (7.140.128 B), +116.112 B (+1,7%).

Tambahan itu berasal dari `pagekit` dengan skrip halamannya (`generic_hide.js`, `Shield.script`, `fallback.js`), proxy navigasi dan handler pesan WebKit, serta UI halaman diblokir dan tombol situs.

Minggu 33 (banyak jendela, sesi, incognito, unduhan, 8 Desember 2026), build dan mesin yang sama:

- DMG 3,18 MB (3.182.944 B), +52.066 B (+1,7%) dari minggu 32;
- biner `ctbrowser` 7,24 MB (7.239.552 B), +99.424 B (+1,4%).

Tanpa crate baru (incognito hanya menyalakan fitur tambahan `objc2-foundation` dan `objc2-web-kit` yang sudah dipakai): tambahan itu kode jendela, sesi, incognito dan unduhan, serta UI catatan incognito dan tombol Show.

Minggu 34 (layar, 13 bahasa, update list, 9 Desember 2026), build dan mesin yang sama:

- DMG 3,41 MB (3.406.068 B), +223.124 B (+7,0%) dari minggu 33;
- biner `ctbrowser` 7,55 MB (7.554.544 B), +314.992 B (+4,4%).

Tidak ada crate baru di pohon build. Yang dipakai hanya crate yang sudah terbawa Tauri: `objc2-app-kit` (panel simpan), `soup3` dan `gtk` di Linux, serta fitur tambahan `objc2-foundation` dan `windows`. Sebagian besar tambahan adalah aset, yang ikut terkompresi di dalam biner. Ukuran gzip -9 sebagai pembanding:

- lisensi `ui/licences.js`: 658 KB mentah, 94 KB gzip, 289 komponen tiga OS;
- teks 13 bahasa `ui/i18n`: 171 KB mentah, 57 KB gzip;
- kode layar: 32 KB gzip untuk seluruh `ui/dist`.

Sisanya kode Rust untuk HTTP list, updater, panel simpan, data situs, i18n, dan clear on exit. DMG masih di bawah anggaran 4 MB.

Minggu 35 (menu dan shortcut, find, print, zoom, Secure DNS, browser default, 9 Desember 2026), build dan mesin yang sama:

- DMG 3,51 MB (3.512.922 B), +106.854 B (+3,1%) dari minggu 34;
- biner `ctbrowser` 7,79 MB (7.787.232 B), +232.688 B (+3,1%).

Tidak ada crate baru di pohon build. `getrandom` dan `base64` menjadi dependency langsung, tapi keduanya sudah terbawa Tauri dan core. `objc2-app-kit` dan `objc2-foundation` mendapat fitur tambahan (`NSWorkspace`, `NSBundle`). Tambahan itu kode proxy Secure DNS dan DoH, skrip find, menu, tab tertutup, zoom, dan teks baru dalam 13 bahasa.

Desktop P1 (UI seperti Chrome, §11.8, 9 Desember 2026), build dan mesin yang sama:

- DMG 3,68 MB (3.675.653 B), +162.731 B (+4,6%) dari minggu 35;
- biner `ctbrowser` 8,19 MB (8.185.296 B), +398.064 B (+5,1%).

Tidak ada crate baru; `objc2-foundation`, `objc2-app-kit`, `objc2-web-kit` dan `windows` mendapat fitur tambahan (autentikasi proxy NSURLSession, NSPasteboard, `WKHTTPCookieStore`, clipboard Win32). Tambahan itu webview overlay dan halamannya, ikon situs, saran dan trending, panel situs dengan sertifikat dan cookie, panel unduhan, bar bookmark, dan halaman tab baru. Sisa anggaran 4 MB: sekitar 324 KB untuk P2–P4.

Desktop P2 (halaman, §11.8, 9 Desember 2026), build dan mesin yang sama:

- DMG 3,88 MB (3.882.039 B), +206.386 B (+5,6%) dari P1;
- biner `ctbrowser` 8,62 MB (8.615.248 B), +429.952 B (+5,3%).

Tidak ada crate baru; `windows` mendapat fitur `Win32_UI_WindowsAndMessaging` (`ShellExecuteW`). Bagian terbesar yang bisa diukur sendiri adalah Readability dari aset Android (`Readability.js` 89.980 B mentah, 24.912 B gzip -9; `Readability-readerable.js` 4.271 B, 1.936 B gzip). Sisanya kode Rust dan UI untuk Share, menu halaman, halaman status dan sertifikat, lembar login, izin dan app lain, Download page, Simplified view dan View page source (`ui/dist` kini 66 KB gzip). Sisa anggaran 4 MB: sekitar 118 KB untuk P3–P4, jadi P3–P4 perlu pemangkasan atau ADR baru bila melewatinya.

Desktop P3 (privasi dan kontrol situs, §11.8, 12 Desember 2026), build dan mesin yang sama:

- DMG 4,02 MB (4.021.995 B), +139.956 B (+3,6%) dari P2: **21.995 B di atas anggaran 4 MB**;
- biner `ctbrowser` 8,93 MB (8.930.192 B), +314.944 B (+3,7%).

Tidak ada crate baru; `objc2-web-kit` mendapat fitur `WKWebpagePreferences`, `objc2-foundation` `NSProcessInfo`, dan `windows` `Networking_Connectivity`. Aset dari Android: `picker.js`, `no_webrtc.js` dan skrip GPC. UI `ui/dist` kini 75 KB gzip (+9 KB: Site settings, laporan privasi, panel pemilih, empat ikon). Sisanya kode Rust Site settings per mesin, HTTPS-first, header privasi, laporan privasi dan pemilih elemen. Anggaran terlampaui sebelum P4: pemangkasan atau ADR baru diputuskan pemilik sebelum P4 dan paket.

Pemangkasan sesudah P3 (ADR-33, 12 Desember 2026, permintaan pemilik "Ukuran kalo bisa tetap kecil"), build dan mesin yang sama, fitur sama:

- DMG 3,79 MB (3.792.959 B), −229.036 B (−5,7%) dari P3: 207.041 B di bawah anggaran 4 MB;
- biner `ctbrowser` 7,11 MB (7.110.016 B), −1.820.176 B (−20,4%).

`apps/desktop/src-tauri/Cargo.toml` kini memakai `opt-level = "z"` untuk app dan Tauri, dan `"s"` untuk crate jalur cek (`ct_core`, `adblock`, regex dan kawan-kawannya, `url`) serta `libsqlite3-sys`. `check` (p50 5,8 µs di `corpus.tsv`), build engine, dan konversi content rules terukur sama dengan semua `"s"`; semua `"z"` membuat `check` dua kali lebih lambat. Pengukuran di `docs/decisions/2026-12-12-ukuran-desktop.md`. `rust/Cargo.toml` untuk Android dan iOS tetap `"s"` (ADR-14). Sisa anggaran untuk P4: sekitar 207 KB.

Desain ulang layar desktop (§11.8, 12 Desember 2026), build dan mesin yang sama, `opt-level` ADR-33:

- DMG 3,82 MB (3.819.896 B), +26.937 B (+0,7%) dari pemangkasan ADR-33: 180.104 B di bawah anggaran 4 MB;
- biner `ctbrowser` 7,14 MB (7.143.120 B), +33.104 B (+0,5%).

Hanya TypeScript dan CSS: `ui/dist` kini 81.882 B gzip (+± 7 KB dari P3: shell, cari Pengaturan, menu baris), ditambah command `screen_menu` di Rust. Sisa anggaran untuk P4: sekitar 180 KB.

Desktop P4 (tab dan setelan, §11.8, 14 Desember 2026), build dan mesin yang sama, `opt-level` ADR-33:

- DMG 3,97 MB (3.973.139 B), +153.243 B (+4,0%) dari desain ulang layar: 26.861 B di bawah anggaran 4 MB;
- biner `ctbrowser` 7,43 MB (7.425.392 B), +282.272 B (+4,0%).

Diukur setelah tiap kelompok, karena rencana menghentikan ekor di batas 4.000.000 B (fitur yang membuat DMG lewat batas ditunda):

| Sesudah | DMG | Tambahan |
|---|---|---|
| Grup 1: Undo tutup tab, tutup semua, cari tab, pilih tab, grup tab, tab di memori | 3.890.352 B | +70.456 B |
| Grup 2: Appearance, beranda, tombol toolbar, pinch zoom, Reading list, first run, menu Dock | 3.920.454 B | +30.102 B |
| Kunci incognito | 3.934.054 B | +13.600 B |
| Diagnostik | 3.949.271 B | +15.217 B |
| Pencarian suara | 3.957.512 B | +8.241 B |
| Tunggu Wi-Fi | 3.966.210 B | +8.698 B |
| Perbaikan first run saat list belum terunduh (dari e2e penuh) | 3.967.457 B | +1.247 B |
| Perbaikan dari tinjauan akhir: tab aktif dibangunkan, unduhan menahan tab, Wi-Fi mulai di tab asal, kunci saat minimise dan saat dipindah, judul tersembunyi saat terkunci, Close all incognito tabs | 3.973.139 B | +5.682 B |

Semua ekor masuk; tidak ada yang ditunda karena ukuran. Tidak ada crate baru: `objc2-foundation` mendapat `NSNotification` dan `NSDistributedNotificationCenter` (kunci incognito), `objc2-app-kit` `NSMenu` dan `NSMenuItem` (menu Dock). LocalAuthentication, Speech dan AVFAudio dipanggil lewat `objc2` dengan nama kelas, tanpa crate pembungkus. Sisa anggaran untuk paket: 26.861 B.

Paket Mac App Store (minggu 36, 14 Desember 2026, `docs/decisions/2026-12-14-mac-app-store.md`). App universal, arm64 dan x86_64, build bertanda tangan 1.0.0 (1) dari `tool/build_mas.sh`:

- biner universal `ctbrowser` 16.125.328 B, slice x86_64 8.683.160 B;
- `.pkg` bertanda tangan 7.704.495 B. Mac App Store tidak memangkas app Mac: setiap pembeli mengunduh dua slice. Paket ini tidak punya batas keras; anggaran 4 MB hanya untuk DMG arm64.

DMG arm64 sesudah paket, build dan mesin yang sama, `opt-level` ADR-33:

- DMG 3,98 MB (3.975.833 B), +2.694 B (+0,07%) dari P4: 24.167 B di bawah anggaran 4 MB;
- biner `ctbrowser` 7,43 MB (7.425.392 B), tidak berubah.

Tambahannya: kunci `NSAppTransportSecurity` di Info.plist, salinan offline lewat `loadData`, `NSWorkspace` dan `sysctlbyname` di dalam proses. Mode e2e `shots` (screenshot store) hanya ada di build e2e. Rate card ditunda sampai listing Mac tayang.

Lima fitur (19 Desember 2026), build dan mesin yang sama, `opt-level` ADR-33:

- DMG 4,04 MB (4.038.591 B), +50.729 B (+1,3%) dari 1b58c3c sebelum lima fitur (3.987.862 B): **38.591 B di atas anggaran 4 MB**;
- biner `ctbrowser` 7,52 MB (7.524.720 B), +82.768 B (+1,1%).

Tidak ada crate baru. Selisih simbol terbesar: `user_scripts` 7,4 KB, `procedural` 7,3 KB, `api::scripts` 4,1 KB, `speech` 3,7 KB, `InvokeResolver` Tauri untuk perintah baru 2,9 KB, `api::reader` 2,2 KB. `opt-level = "z"` untuk `ct_core` menurunkan DMG ke 3.983.405 B tetapi `check` p50 naik 6,0–6,1 → 6,8–7,1 µs (+15%, pemicu ADR-33 10%), jadi ditolak. Format DMG pada image yang sama (4.037.555 B UDZO): ULMO (lzma) 3.044.829 B, ULFO (lzfse) 3.961.650 B, UDBZ (bzip2) 3.867.013 B. Pemilik memilih lzma (ADR-34, `docs/decisions/2026-12-19-dmg-lzma.md`): `tool/build_dmg.sh` menghasilkan DMG ULMO 3.046.037 B dari UDZO 4.038.595 B, 953.963 B di bawah anggaran.

Profil dan dialog bergaya lembar (19 Desember 2026), lalu hemat data dan tangkapan layar halaman penuh (20 Desember 2026), build dan mesin yang sama, tanpa crate baru (hanya fitur tambahan milik crate `objc2` yang sudah ada):

- DMG ULMO 3.044.829 → 3.120.885 B dengan profil (+76.056 B, +2,5%) → 3.129.501 B dengan hemat data (+8.616 B, +0,3%) → 3.147.001 B dengan tangkapan layar (+17.500 B, +0,6%): 852.999 B di bawah anggaran. UDZO 4.168.520 B;
- biner `ctbrowser` 7,76 MB (7.757.104 B), +232.384 B (+3,1%) dari lima fitur untuk ketiganya bersama; tangkapan layar +33.344 B.

Pemangkasan (20 Desember 2026, §8.4): lisensi dan Readability yang sama, dan `frontendDist` kini `build/ui`, yang dibuat `ui/ship.mjs` dari berkas yang memang dipakai. Sebelumnya Tauri menanam seluruh folder `ui`, termasuk 57 sumber TypeScript dan 43 tes. Teks 13 bahasa menjadi daftar di samping satu `keys.json`. Berkas yang ditanam turun dari ± 490 KB ke 266 KB (brotli): DMG ULMO 3.147.001 → 2.909.753 B (−237.248 B, −7,5%), UDZO 4.168.520 → 3.928.123 B, biner 7.757.104 → 7.509.440 B.

Hemat data lanjutan (31 Desember 2026, §8.4), mesin CI yang sama, tanpa crate baru: DMG ULMO 2.942.777 → 2.951.133 B (+8.356 B, +0,3%), 1.048.867 B di bawah anggaran; biner 7.575.760 → 7.592.320 B (+16.560 B).

- **Anggaran:** DMG macOS ≤ 4 MB, diukur pada DMG ULMO dari `tool/build_dmg.sh` sejak 19 Desember 2026 (ADR-34; sebelumnya UDZO). Bila terlampaui, perlu ADR baru atau pemangkasan. Biner `ctbrowser` dan DMG UDZO tetap dicatat per fitur.
- **Linux dan Windows:** `.deb` dan MSI diukur saat pengujian di VM, setelah fitur macOS lengkap (urutan pemilik, 8 Desember 2026). Acuan spike: `.deb` 6,1 MB tanpa LTO.

## 9. Tabel perbandingan fitur MVP

| Fitur | CTBrowser | Browser lite WebView umum | Browser adblock berbasis Chromium sendiri |
|---|---|---|---|
| Ukuran APK | ≤ 6 MB (target, ADR-24) | 1–5 MB | 130 MB+ |
| Engine render | WebView sistem | WebView sistem | Chromium bawaan |
| Network adblock (katalog uBO: uBlock, EasyList, AdGuard, Peter Lowe) | Ya, 12–24 list umum + regional | Biasanya daftar host sederhana | Ya |
| Kosmetik + scriptlet | Ya (scriptlet Fase 2, ADR-15) | Jarang | Ya |
| List regional otomatis per bahasa (39 list) | Ya | Jarang | Sebagian |
| Incognito dengan isolasi cookie penuh | Ya, di WebView dengan `MULTI_PROFILE` (ADR-23) | Bervariasi | Ya |
| Sinkronisasi | Tidak (B4) | Jarang | Ya |

Kolom pembanding adalah gambaran kategori, bukan klaim tentang produk tertentu.

## 10. Akses terbuka (ADR-22)


Paket Microsoft Store dan Snap Store, 26 Desember 2026 (`docs/decisions/2026-12-26-msstore-snap.md`). Biner di dalamnya sama dengan biner MSI dan `.deb`:

- snap rilis arm64 4.931.584 B (kompresi lzo, core24, extension `gnome`; WebKitGTK berasal dari `gnome-46-2404`, tidak ikut di dalam snap). `.deb` arm64 dari tree yang sama 4.752.148 B, dari HEAD sebelumnya 4.744.706 B;
- MSIX x64: diukur di run CI pertama (`windows`). MSI x64 4.993.024 B, dari HEAD sebelumnya 4.972.544 B.

### 10.1 Bentuk

```mermaid
flowchart LR
  WV[WebView] -- ProxyController --> P[Proxy lokal 127.0.0.1<br/>Kotlin, CONNECT]
  P -- nama host --> D[DoH resolver<br/>HTTPS bawaan Android]
  P -- TCP ke IP hasil DoH --> S[(Situs)]
  P -. Tahap 2: ClientHello dipecah .-> S
```

### 10.2 Tahap

| Tahap | Isi | Fase | Syarat |
|---|---|---|---|
| 1 · Secure DNS | Resolver DoH pilihan pengguna (Cloudflare, Quad9, Google, AdGuard, kustom `https://`), cache TTL di memori, fallback ke DNS sistem bila DoH gagal (bisa dimatikan: "strict") | 4 | Tes di 3 jaringan seluler + 1 Wi-Fi |
| 2 · Anti-DPI | Pecah ClientHello TLS ke 2+ segmen TCP, opsi per situs | 5 | Gate G-AKSES: tinjauan hukum per pasar dan kebijakan Play |

### 10.3 Batasan yang dijelaskan ke pengguna

Tidak menyembunyikan alamat IP (bukan VPN), tidak menembus blokir berbasis IP, tidak berlaku untuk app lain, dan halaman `http://` tetap memakai DNS jaringan (proxy hanya untuk `https`). Teks UI di Settings → Privacy: "Looks up sites over an encrypted connection, so your network cannot see or change where you go".

### 10.4 Implementasi tahap 1 (minggu 14, 4 Desember 2026)

| Bagian | Isi |
|---|---|
| Kode | `net/SecureDns.kt`: `DohClient` (RFC 8484, POST `application/dns-message`, A lalu AAAA, cache TTL 30 s–1 jam per mode, maks 2000 nama), `SecureDnsProxy` (CONNECT di `127.0.0.1` port acak, thread daemon 128 KB), `SecureDns` (pasang/lepas `ProxyController`, sekali per proses di `AppGraph`) |
| Resolver | Cloudflare `1.1.1.1`/`1.0.0.1`, Quad9 `9.9.9.9`/`149.112.112.112`, AdGuard `94.140.14.14`/`94.140.15.15` lewat IP (tanpa DNS sistem lebih dulu); Google lewat `dns.google` (butuh DNS sistem untuk nama resolver); kustom `https://` yang diketik pengguna |
| Aturan proxy | `ProxyConfig.MATCH_HTTPS` ke proxy, sisanya langsung; diganti resolver tanpa memulai ulang proxy, jadi kredensial yang di-cache WebView tetap berlaku |
| Token | 18 byte acak per proses; WebView menjawab 407 (realm `CTBrowser Secure DNS`) lewat `onReceivedHttpAuthRequest` dengan user `tab` atau `incognito` (memilih cache) dan token sebagai sandi |
| Sambungan ke situs | Paling banyak 4 alamat, IPv4 dulu. Seperti RFC 8305: alamat berikutnya dimulai 1 s setelah yang sebelumnya, atau langsung bila yang sebelumnya gagal; yang pertama tersambung dipakai, sisanya ditutup. Tidak ada yang tersambung dalam 10 s → 504. Dulu 8 s per alamat, jadi satu alamat mati menahan 8 s dan empat alamat mati 32 s (review akhir 25–26 B, 5 Desember 2026; iOS sama) |
| Kegagalan | Resolver gagal ditandai mati 30 detik (situs berikutnya tidak menunggu timeout 4 detik). Strict: CONNECT dijawab 502, halaman status berkata "Secure DNS couldn't look up this site…". Tidak strict: jatuh ke DNS sistem |
| Start | Bila Secure DNS hidup, halaman pertama menunggu `setProxyOverride` selesai (`SecureDns.whenReady`), jadi tidak ada nama yang bocor ke DNS jaringan saat start. Bila mati, `ProxyController` tidak disentuh sama sekali |
| Permintaan app sendiri | `Http` (saran pencarian, filter list, favicon) mengirim `https://` lewat proxy yang sama selama Secure DNS aktif. Token dijawab lewat `java.net.Authenticator` hanya untuk 407 dari proxy ini (tipe PROXY, alamat loopback, port proxy, realm di atas), tidak pernah sebagai header request. Proxy membiarkan koneksi terbuka setelah 407 (maks 3 kali per koneksi) karena `HttpURLConnection` Android mengirim jawabannya di soket yang sama |
| Tawaran di halaman error | Selama Secure DNS mati, halaman `https` yang gagal dengan `ERR_NAME_NOT_RESOLVED`, `ERR_CONNECTION_REFUSED/RESET/CLOSED/TIMED_OUT` atau `ERR_ADDRESS_UNREACHABLE` menampilkan "Turn on Secure DNS": menyalakan Cloudflare lalu memuat ulang (ADR-20) |

Terukur di emulator (API 36) pada jaringan uji yang DNS-nya mengarahkan `duckduckgo.com` ke IP yang menolak koneksi:

| Kasus | Hasil |
|---|---|
| Secure DNS mati | `ERR_CONNECTION_REFUSED`, tombol "Turn on Secure DNS" tampil |
| Cloudflare | DuckDuckGo memuat 10 hasil dengan sertifikat valid; satu ketuk dari halaman error memberi hasil yang sama |
| Cloudflare, tab incognito | 10 hasil |
| Cold start dengan Secure DNS hidup | Halaman yang dipulihkan memuat tanpa error |
| Resolver kustom mati + strict | `ERR_TUNNEL_CONNECTION_FAILED` dengan pesan Secure DNS |
| Resolver kustom mati, tidak strict | `example.com` memuat lewat DNS sistem; situs berikutnya (Wikipedia) < 5 detik berkat penanda mati 30 detik |
| Saran pencarian DuckDuckGo, Cloudflare (4 Desember 2026) | "kompas" memberi 3 saran (`/ac/` 200, 120 byte); sebelum perbaikan saran kosong karena `Http` memakai DNS sistem |
| Resolver Google di jaringan uji | `8.8.8.8:443`, `8.8.4.4:443` dan `dns.google` timeout dari jaringan ini, jadi proxy jatuh ke DNS sistem dan CONNECT ke DuckDuckGo dijawab 504; resolver lain tidak terdampak |

Belum: uji di 3 jaringan seluler + 1 Wi-Fi (syarat §10.2) menunggu ponsel; pemilik meminta uji emulator saja untuk fase ini.

**iOS (minggu 25–26 bagian B, 5 Desember 2026).** Port langsung ke `apps/ios/CTBrowser/Net/` (`docs/decisions/2026-12-05-minggu25-26-ios-fitur-halaman.md` §3.15). Bedanya dengan Android:

| Bagian | iOS |
|---|---|
| Proxy | `NWListener` dengan `requiredLocalEndpoint` 127.0.0.1, port acak. `acceptLocalOnly` tidak dipakai karena mereset koneksi loopback |
| Pemasangan | `WKWebsiteDataStore.proxyConfigurations` (iOS 17, `httpCONNECTProxy`) di store default dan store incognito, kredensial `tab`/`incognito` lewat `applyCredential`; `localhost`, `127.0.0.1`, `::1` dikecualikan |
| Permintaan app sendiri | Satu `URLSession` ephemeral (`SecureDns.appSession`) untuk saran pencarian, filter list dan gambar, memakai proxy yang sama selama Secure DNS aktif |
| `http://` | Lewat proxy juga (CONNECT ke port 80 oleh WebKit); kegagalan spike tidak terulang dan situs http nyata termuat (tabel di bawah) |
| Nama tanpa alamat | Proxy menjawab 502, dan WebKit melaporkan `NSURLErrorNetworkConnectionLost` (-1005) untuk setiap tunnel yang gagal, juga untuk situs mati (504). Karena itu proxy mengingat alasannya per nama (32 terbaru, hanya di memori): strict tanpa jawaban → "Secure DNS couldn't look up this site…"; tidak strict dan DNS sistem juga tidak mengenalnya → situs tidak ditemukan. Situs mati bukan kegagalan Secure DNS (31 Desember 2026; desktop sama, alasan diingat 30 detik) |
| Siklus hidup | Listener yang ditutup iOS dibuat ulang saat app kembali ke depan, dan konfigurasi dipasang lagi dengan port baru (diuji dengan menutup listener paksa; perangkat nyata belum) |

Terukur di simulator iPhone 17 (iOS 27.2) di Mac, jaringan uji yang sama (DNS jaringan menjawab `duckduckgo.com` dengan alias `trustpositif.moratelindo.io`). Tiap muatan di store incognito baru (cache HTTP dingin), tanpa pemblokiran iklan, waktu sampai halaman selesai dimuat, median 3 kali (`MeasureTests`, `TEST_RUNNER_BI_MEASURE=1`):

| Situs | Secure DNS mati | Cloudflare |
|---|---|---|
| example.com | 0,52 s | 0,54 s |
| wikipedia.org | 0,73 s | 0,70 s |
| kompas.com | 2,76 s | 3,33 s |
| github.com | 0,90 s | 1,04 s |
| duckduckgo.com | gagal (-1004, tidak bisa tersambung), 3 dari 3 | 0,84 s |
| `http://httpforever.com` (Secure DNS strict, HTTPS-first mati) | — | 2,30 s |

Selisih −0,04 sampai +0,57 s; kompas.com memuat dari banyak host, jadi tiap nama baru menambah satu permintaan DoH. Di jaringan ini DuckDuckGo, mesin pencari default, hanya terjangkau lewat Secure DNS, seperti di Android.

## 11. Kelengkapan setara Chrome

Permintaan pemilik 2 Desember 2026: UI profesional dan fungsi selengkap Chrome Android. Patokannya adalah fitur, bukan tampilan: identitas visual tetap DESIGN.md, tanpa merek atau aset Chrome. Tabel ini adalah daftar periksa G4 (08 §5). Status: **ada** = sudah jalan di implementasi Flutter dan masuk daftar paritas native (06 §19.2); angka = minggu jadwal (08 §4); **backlog** = 08 §8; **tidak** = di luar produk, dengan alasan. Kolom iOS (Fase 8): **ada** = sudah jalan di iOS, dengan minggunya; **A**, **B**, **C** = bagian minggu 25–26 yang membawanya (`docs/decisions/2026-12-05-minggu25-26-ios-layar-data.md` §1); **belum diperiksa** = mungkin jalan lewat sistem, belum dicek; **tidak** = tidak ada di iOS, dengan alasan.

### 11.1 Tab

| Fitur | Perilaku | Status | iOS |
|---|---|---|---|
| Pengalih tab grid + thumbnail, normal/incognito | DESIGN.md §5 | ada | ada (23–24) |
| Tutup tab dengan usap di pengalih, Undo | Snack bar "Tab closed" + Undo 4 detik, di tempat tombol New tab. Ada (Undo memulihkan riwayat back) | 15 | ada (23–24) |
| Tab yang baru ditutup | Menu → Recent tabs; tekan lama tombol tab → "Reopen closed tab"; 25 terakhir di memori dengan riwayat back, sesi menyimpan 10 (migrasi `0003`). Ada (minggu 15) | 15 | ada (25–26 C): Recent tabs di ⋮ dan menu pengalih (sisi normal), Reopen closed tab di menu tombol tab dan ⌘⇧T |
| Usap toolbar kiri/kanan pindah tab, usap bawah buka pengalih | Ambang 48 dp, animasi 200 ms. Ada | 15 | ada (25–26 C): ambang 48 pt dan gerak 2× arah lain; usap ke arah halaman membuka pengalih (ke atas bila bar di bawah); halaman bergeser 200 ms, tanpa animasi dengan Reduce Motion |
| Tekan lama tombol tab | Menu popup di atas tombol (minggu 17; sebelumnya lembar bawah): New tab, New incognito tab, Reopen closed tab, Close tab. Ada | 15 | ada (25–26 C): menu sistem tombol tab |
| Grup tab | "Open in new tab in group" dari menu tautan; grup sebagai satu kartu di pengalih (pratinjau 2×2) dengan strip tab di bawah toolbar; nama dan warna dari 6 tint DESIGN.md; tekan lama kartu tab → tambah ke grup; Ungroup, Close group (konfirmasi); grup ikut sesi. Ada (minggu 16) | 16 | ada (25–26 C): kartu grup pratinjau 2×2, lembar grup (nama, 6 warna, anggota, New tab in group, Ungroup, Close group dengan konfirmasi), strip 44 pt di bawah bar (di atas bar bila bar di bawah), tekan lama kartu → Add to group |
| Cari tab | Kolom "Search your tabs" selalu tampil di bawah kepala pengalih (minggu 17; sebelumnya ikon di kepala), mencocokkan judul dan domain; × mengosongkan, Back mengosongkan dulu sebelum keluar. Ada (minggu 16) | 16 | ada (23–24) |
| Menu pengalih | ⋮ membuka menu popup di atas tombolnya (DESIGN.md §5): New tab, New incognito tab, New tab group, Select tabs, Recent tabs, Close all tabs, Clear browsing data, Settings; sisi incognito lebih pendek. Ada (minggu 17) | 17 | ada (23–24); New tab group, Select tabs, Recent tabs (25–26 C) |
| Pilih tab | Menu pengalih → Select tabs: ketuk kartu untuk memilih, lalu Add to group (grup baru atau yang ada, satu jenis tab), Bookmark (di folder teratas, yang sudah tersimpan dilewati, Snack "n tabs bookmarked"), Close (Snack "n tabs closed" + satu Undo untuk semua, `TabStore.closeTabs`). Back atau × keluar dari mode pilih. Ada (minggu 17) | 17 | ada (25–26 C): tab satu per satu (grup terurai), bar bawah Add to group, Bookmark, Close dengan Undo bersama |
| Grup tab baru | Menu pengalih → New tab group: tab baru dalam grup sendiri (warna bebas pertama), lalu lembar nama dan warna dengan keyboard terbuka. Ada (minggu 17) | 17 | ada (25–26 C) |
| Tutup semua tab | Menu pengalih → "Close all tabs" dengan konfirmasi | ada | ada (23–24) |

### 11.2 Omnibox

| Fitur | Perilaku | Status | iOS |
|---|---|---|---|
| Saran lokal + mesin pencari, autocomplete inline, kartu "halaman ini" (Copy link, Share, Edit) | 09 §4 | ada | ada (23–24) |
| Paste and go | Baris "Link you copied" saat clipboard berisi URL (09 §4.2). Ada (minggu 15) | 15 | ada (25–26 C): baris pertama saran dengan tombol Paste sistem (`UIPasteControl`, tanpa pertanyaan izin); Paste and go juga di menu edit kolom |
| Pencarian suara | `RecognizerIntent.ACTION_RECOGNIZE_SPEECH` (layanan sistem, 0 KB); ikon mikrofon di omnibox kosong, disembunyikan bila tidak ada pengenal suara. Ada (minggu 15) | 15 | ada (25–26 C): `SFSpeechRecognizer` di perangkat bila didukung, lembar Listening, berhenti 2 s setelah kata terakhir; mikrofon disembunyikan bila izin ditolak atau tak ada pengenal |
| Pindai kode QR | Pemindai Google Play services code scanner bila biaya ukurannya ≤ 100 KB (diukur), selain itu tidak ada. Diukur 4 Desember 2026: `play-services-code-scanner` 16.1.0 menambah 173 852 B ke APK release tiap ABI (R8 aktif), di atas batas; tidak dipasang (`docs/decisions/2026-12-04-minggu16.md`) | tidak | ada (25–26 C): VisionKit `DataScannerViewController`; alamat dibuka, teks lain dicari, skrip dan skema lokal dicari sebagai kata, `tel:`/`mailto:`/`sms:` ke app sistem |
| Mesin telusur sendiri | Setelan › Search engine › Custom address: alamat http(s) apa pun dengan `%s` (atau `{searchTerms}`) sesudah host; tersimpan sebagai nilai `search_engine` itu sendiri, tampil dengan host-nya, tanpa saran jarak jauh; aturan di `engines::own_address` | ada | ada |
| Pintasan mesin pencari | Ketik kata kunci + spasi (`g`, `ddg`, `b`, `w` untuk Wikipedia bahasa Inggris) mengganti mesin untuk satu pencarian; aturan di `classify_input`. Ada (minggu 16) | 16 | ada (core) |

### 11.3 Halaman

| Fitur | Perilaku | Status | iOS |
|---|---|---|---|
| Menu tekan lama tautan | Open in new tab, Open in new tab in group (minggu 16), Open in incognito tab, Copy link address, Copy link text, Download link, Share link (`WebView.getHitTestResult` + `requestFocusNodeHref`). Ada (minggu 15) | 15 | ada (25–26 B): menu sendiri dari `contextMenuConfigurationForElement`; teks tautan dari catatan sentuhan (≤ 3 s); Open in new tab in group (25–26 C) |
| Menu tekan lama gambar | Open image in new tab, Download image, Copy image, Share image, Search image with <mesin> bila mesin mendukung (Google Lens, Bing). Ada (minggu 15) | 15 | ada (25–26 B) untuk gambar bertautan. Gambar tanpa tautan: di simulator iOS 27.2 WebKit tidak memanggil delegate menu dan tidak menampilkan menu sendiri; diperiksa ulang di perangkat |
| Video layar penuh | `WebChromeClient.onShowCustomView`/`onHideCustomView`, orientasi mengikuti video, bar sistem disembunyikan. Ada (orientasi sejak minggu 15) | 15 | ada (pemutar WebKit) |
| Picture-in-picture video | `enterPictureInPictureMode` saat video layar penuh dan pengguna keluar app (API 26+). Ada (minggu 16) | 16 | ada (25–26 B): `allowsPictureInPictureMediaPlayback`, background mode `audio` dan `AVAudioSession` `.playback` (risiko App Review 2.5.4) |
| Unggah file | `onShowFileChooser` → pemilih dokumen sistem (`GET_CONTENT`, beberapa file bila `multiple`), kamera bila halaman menerima gambar (langsung bila `capture`) | ada | ada (pemilih WebKit) |
| Login situs (HTTP Basic/Digest) | Lembar "Sign in" untuk tab aktif, peringatan untuk `http://`, tidak disimpan (07 §13) | ada | ada (25–26 B): hanya tab aktif; Cancel dan percobaan ke-3 menampilkan halaman 401 server |
| Izin situs | Kamera, mikrofon (`onPermissionRequest`), lokasi (`onGeolocationPermissionsShowPrompt`): lembar Allow/Block per situs, diingat di `site_settings` (migrasi `0002`, 02 §2); incognito mewarisi Block dan tidak menyimpan. Ada (minggu 14). Konten terlindungi (DRM, `RESOURCE_PROTECTED_MEDIA_ID`) lewat lembar yang sama dengan penjelasan bahwa layanan lisensi dapat mengenali perangkat; tanpa izin Android (migrasi `0004`, minggu 19; belum diuji di situs DRM) | 14, 19 | ada (25–26 B): kamera dan mikrofon (`requestMediaCapturePermissionFor`), tab latar ditolak tanpa ditanya; lokasi ditanya WebKit; DRM tidak |
| Find in page | Menu → Find in page: `findAllAsync`, naik/turun, jumlah cocok. Ada (minggu 15) | 15 | ada (25–26 B): bar find sistem (`UIFindInteraction`) |
| Add to Home screen | `ShortcutManager.requestPinShortcut` (API 26+), broadcast `INSTALL_SHORTCUT` di API 24–25; ikon dari favicon atau huruf. Ada (minggu 15) | 15 | tidak: iOS tidak memberi app API pintasan layar utama |
| Print / simpan PDF | `PrintManager` + `WebView.createPrintDocumentAdapter`. Ada (minggu 15) | 15 | ada (25–26 B): `UIPrintInteractionController` dengan `viewPrintFormatter` |
| Share, Copy link | Lembar share sistem (menu); salin URL (kartu "halaman ini" di omnibox); alamat yang disalin atau dibagikan kehilangan parameter pelacaknya (`utm_…`, `fbclid`, `gclid`, `si` di YouTube dan Spotify; `omnibox.cleanLink`), sisanya tetap sama | ada | ada (23–24) |
| Situs desktop per tab | Menu → Desktop site | ada | ada (23–24) |
| Simpan halaman untuk offline | Menu → Download page: `WebView.saveWebArchive` (MHTML) ke folder Download sebagai `<judul>.mht` (MediaStore menambah `.mht` pada nama lain), ≤ 50 MB, tercatat di Downloads; dibuka di tab baru dari salinan `cache/offline/` (akses file hanya untuk folder itu), omnibox menulis "Offline copy". Ada (minggu 16) | 16 | ada (25–26 B): `createWebArchiveData` ke `<judul>.webarchive` (≤ 50 MB) di Downloads |
| Mode baca (simplified view) | Mozilla Readability 0.6.0 (Apache 2.0; `Readability.js` 89 980 B mentah, 25 037 B di APK, diukur); `isProbablyReaderable` setelah tiap halaman, ikon di omnibox untuk halaman artikel, juga Menu → Simplified view; layar sendiri tanpa JavaScript dengan CSP, warna DESIGN.md, A−/A+. Ada (minggu 16) | 16 | ada (25–26 B): skrip yang sama di dunia `.defaultClient` |
| Ukuran teks halaman, paksa zoom | Settings → Accessibility: `WebSettings.textZoom` 50–300%, abaikan `user-scalable=no`. Ada (minggu 16) | 16 | ada (25–26 B): `pageZoom` memperbesar seluruh tata letak seperti aA Safari, bukan teks saja, dan langsung berlaku di tab terbuka; paksa zoom (`ignoresViewportScaleLimits`) untuk web view yang dibuat sesudahnya |
| Mode gelap untuk situs | Settings → Appearance: `WebSettingsCompat.setAlgorithmicDarkeningAllowed` saat tema gelap. Ada (minggu 16) | 16 | tidak: WKWebView tanpa API penggelapan |
| Cari teks terpilih | Aksi pilihan teks "Search" lewat `ActionMode` WebView. Ada (minggu 16) | 16 | ada (25–26 B): item Search di menu teks, tab baru dengan mesin dari Settings; item "Search Web" milik sistem tetap ada |
| Info halaman | Koneksi, sertifikat, izin situs yang disimpan, sakelar iklan, "Cookies and site data" (jumlah cookie, hapus dengan konfirmasi: cookie ditimpa kedaluwarsa untuk host, domain induk dan path; localStorage, sessionStorage, IndexedDB, Cache Storage dan service worker dibersihkan dari dalam halaman; `WebStorage.deleteOrigin`). Ada (minggu 16) | 16 | ada (25–26 B): sama dengan Android, per origin. Cookie host dan domain induk dihapus lewat `WKHTTPCookieStore`; penyimpanan dibersihkan dari dalam halaman (dunia `.defaultClient`); lalu halaman dimuat ulang. Record `WKWebsiteDataStore` tidak dipakai karena dicatat per domain terdaftar, sehingga subdomain dan port lain ikut terhapus |
| Tangkapan layar halaman penuh | Menu → Full-page screenshot: seluruh halaman, seperti di layar, sebagai satu JPEG `<judul>.jpg` di Downloads (06 §8.10). Bar yang diam tampil sekali. Halaman sangat panjang mengecil sampai setengah tajam, lalu dipotong dan pesannya menyebut itu. Mati di incognito. Halaman yang menggulir di kotaknya sendiri hanya memberi yang terlihat; feed tanpa ujung memberi yang sudah termuat | 20 Des 2026 | ada (20 Des 2026) |
| Halaman status | Halaman yang tidak tampil mendapat halaman sendiri dengan ikon, judul yang menyebut kejadiannya, kode teknis kecil, dan tombol di bawah: offline (dimuat ulang sendiri saat online), situs tidak ditemukan, terlalu lama, ditolak, redirect berulang (Clear cookies and try again), Secure DNS gagal, 404/5xx yang kosong (404 milik situs tetap tampil), renderer mati, sertifikat, tanpa HTTPS, diblokir filter (docs/decisions/2026-12-05-halaman-status.md) | ada | ada: tanpa jenis renderer mati, WebKit memuat ulang seperti Safari |
| Bacakan halaman | Di mode baca: tombol putar/jeda dan kecepatan (1×, 1,5×, 0,75×), suara bawaan OS mengikuti bahasa artikel, teks dipotong core (`reader::speech_chunks`). Berhenti saat keluar dari mode baca atau app ke latar; tidak ada mode audio latar. Android `TextToSpeech`. Desktop `speechSynthesis` di chrome (perintah `reader_speech`), berhenti saat ganti tab dan jendela tersembunyi. Ada (19 Desember 2026) | ada | ada: `AVSpeechSynthesizer`, sesi audio `.spokenAudio` hanya selama bicara |
| Terjemahkan halaman | Butuh layanan terjemahan pihak ketiga | backlog B9 | backlog B9 |

### 11.4 Data, privasi, keamanan

| Fitur | Perilaku | Status | iOS |
|---|---|---|---|
| Bookmarks, History, Clear browsing data | 06 §3 | ada | ada (25–26 A); rentang waktu juga untuk cookie dan cache |
| Downloads, impor/ekspor bookmark | 09 §6, Netscape HTML | ada | ada (25–26 A) |
| Reading list | Folder khusus "Reading list" dengan tanda belum dibaca (kolom `bookmarks.unread` dari migrasi `0003`, 02 §2.3); Menu → Add to reading list, menu tautan → Read later; layar dari Bookmarks, belum dibaca di atas; membuka halaman menandainya dibaca. Ada (minggu 16) | 16 | ada (25–26 A) |
| Kata sandi, alamat, kartu | Autofill framework Android (API 26+) dengan penyedia sistem pilihan pengguna; app tidak menyimpan rahasia sendiri. Ada (minggu 16): sesi autofill penyedia sistem terbentuk untuk kolom login halaman (`dumpsys autofill`, emulator); di REDMI Note 17 Pro 4 Desember 2026 kolom login diisi dari Google Password Manager (`dumpsys autofill`: 3 dataset ditawarkan, `DATASET_AUTHENTICATED`, `AUTOFILLED`). Tawaran simpan sandi baru dan isian di 5 situs login diperiksa di ponsel sebelum rilis (07 §11) | 16 | AutoFill iOS; belum diperiksa |
| Identitas browser dan login akun | User-Agent WebView tanpa penanda app (`; wv`, `Version/4.0`) dan client hints tanpa brand "Android WebView" (`WebSettingsCompat.setUserAgentMetadata`; situs desktop memakai platform `Linux`, bukan mobile). Google menolak login OAuth di WebView yang tertanam di app (kebijakan Google sejak 2021) dan mengenalinya dari penanda itu. `X-Requested-With` (nama paket app) tetap terkirim: allow-list untuk menghapusnya tidak didukung WebView 158 dan di androidx.webkit 1.18 bertanda `RestrictedApi`. Login yang berhasil tersimpan sebagai cookie WebView: tab normal tetap masuk setelah app ditutup, incognito hilang saat tab incognito terakhir ditutup. Diperiksa di emulator 4 Desember 2026: header di httpbin.org bersih kecuali `X-Requested-With`, halaman login Google menerima email. Di REDMI Note 17 Pro (CT Dev, 4 Desember 2026, laporan pemilik) login akun Google asli berhasil tanpa pesan "This browser or app may not be secure" | 16 | belum diperiksa |
| Safe Browsing | `safeBrowsingEnabled` | ada | ada (25–26 B): `isFraudulentWebsiteWarningEnabled`, halaman peringatan WebKit |
| HTTPS-first | Input tanpa skema → `https://` (ada); tautan `http://` dicoba `https://` dulu, gagal → halaman peringatan "Continue to http"; izin http diingat per domain terdaftar selama app berjalan. Ada (minggu 16) | 16 | ada (25–26 B): percobaan https di `decidePolicyFor`, host lokal dan IP privat tidak diubah |
| Do Not Track | Header `DNT: 1` pada navigasi frame utama (`loadUrl` dengan header); subresource tidak bisa diberi header di WebView, dijelaskan di teks pengaturan. Ada (minggu 16) | 16 | ada (25–26 B): muatan dari omnibox dan tab beku yang dibuka lagi |
| Site settings | Per situs: iklan, JavaScript, pop-up, izin, cookie pihak ketiga, suara. Ada (minggu 14; suara butuh fitur WebView `MUTE_AUDIO`) | 14 | ada (25–26 A): iklan, JavaScript, pop-up; kamera dan mikrofon (25–26 B); cookie pihak ketiga dan suara tidak |
| Secure DNS | ADR-22 tahap 1, §10.4 | ada | ada (25–26 B), §10.4 |
| Kunci incognito | Buka ulang tab incognito setelah app ke latar butuh `BiometricPrompt`/kunci layar (API 28+, 0 KB); opsi di Privacy. Ada (minggu 16) | 16 | ada (25–26 C): `LAContext` `.deviceOwnerAuthentication`; penutup di seluruh layar saat tab incognito tampil dan di sisi incognito pengalih; `ctbrowser://incognito` menunggu Unlock |
| Laporan privasi | Dari lembar situs (baris Privacy report, dan baris cookie langsung ke bagian Cookies). Ringkasan "Blocked · Other sites", lalu yang diblokir dan situs lain yang dihubungi halaman per domain terdaftar (log request per tab di core, memori saja, 500 host lalu `overflow`; `adblock.tabRequests`, 03 §6.2). Cookie situs satu per satu (nilai, masa berlaku, `Secure`/`HttpOnly`) dengan hapus per cookie tanpa konfirmasi dan Delete all cookies dengan konfirmasi; cookie situs pihak ketiga per situs bila Site settings mengizinkannya, selain itu catatan dan tautan Site settings. Storage per jenis (local, session, IndexedDB, Cache Storage, service worker) dengan hapus per item, dan Delete all site data (menutup laporan, halaman dimuat ulang). Tab incognito memakai cookie dan storage incognito. Laporan adalah snapshot saat dibuka dan tertutup sendiri saat tab pindah halaman (fragmen diabaikan). docs/decisions/2026-12-05-laporan-privasi.md §5.3 | ada | ada: dari shield panel dan page info; daftar request berupa perkiraan (`Shield` hanya melihat request dari skrip dan elemen halaman), dikatakan di bawah judul |
| View source | Menu → View page source dan `view-source:` di omnibox (tab tetap di halamannya). Halaman diambil lagi dengan cookie tab (incognito memakai cookie incognito, cookie dihitung ulang tiap redirect), User-Agent dan bahasa, lewat jalur Secure DNS; baris bernomor monospace 12 dengan warna tag, atribut, string dan komentar (isi `<script>`/`<style>` polos), wrap bawaan dan bisa dimatikan, cari dengan hitungan "n/m" dan langkah naik/turun, Copy all sampai 200 000 karakter; dipotong di 2 MB dengan catatan; gambar, video dan halaman error tanpa sumber. 1 MB terbuka 145 ms (emulator `bibrowser-test`). docs/decisions/2026-12-05-laporan-privasi.md §5.4 | ada | ada: `URLSession` dari `SecureDns`, dibaca bertahap sampai 2 MB; 1 MB terbuka 214 ms (simulator, build debug) |
| Filter saya, pemilih elemen, blokir dari tekan lama | Setelan ala Via §5.1: editor Filter saya di Ad blocking (sintaks ABP, baris tidak sah ditandai), Menu → Block element memilih elemen di halaman lalu menyimpan `##selektor` untuk situs itu, tekan lama pada link atau gambar pihak ketiga → Blokir domain (`||host^`). Engine kecil di core dicek sebelum engine utama; `@@` pengguna menang | 7 Des 2026 | ada (7 Des 2026): pemilih di `WKContentWorld` sendiri, aturan jaringan menjadi daftar WebKit `ct-user` |
| User agent per situs | Site settings → User agent: Bawaan, Situs desktop, iPhone, Android, Kustom; halaman situs itu dimuat ulang dengan string dan client hints baru; toggle Situs desktop di tab menang setelah diketuk | 7 Des 2026 | ada (7 Des 2026): `customUserAgent`, batal lalu muat ulang sekali |
| Hapus data saat keluar | Privacy → Clear data on exit (mati bawaan) dengan pilihan tab, riwayat, cookie dan data situs, cache; Menu → Exit menghapus seketika, setiap cold start menghapus sebelum tab kembali | 7 Des 2026 | ada (7 Des 2026): tanpa tombol Exit, dihapus saat app dibuka lagi |
| Global Privacy Control, blokir WebRTC | GPC nyala bawaan (`Sec-GPC: 1` dan `navigator.globalPrivacyControl` di semua frame); blokir WebRTC mati bawaan, dengan peringatan panggilan video | 7 Des 2026 | ada (7 Des 2026): skrip semua frame lewat `WKUserScript` |
| Gambar | Site settings → Images: Always / Only on Wi-Fi / Never, plus izin situs Images; `blockNetworkImage`, mengikuti jaringan berbayar tanpa memuat ulang halaman | 7 Des 2026 | ada (7 Des 2026): satu daftar WebKit `images-v1` per tab, `NWPathMonitor` |
| Hemat data | Settings → Hemat data: Mati (bawaan), Saat memakai data seluler, Selalu (ADR-36, 06 §8.9). Gambar dari jaringan, video yang mulai atau memuat sendiri, dan update list yang tidak diminta ditahan; ketukan memutar video seperti biasa; situs dengan Images › Izinkan tetap bergambar. Terukur di 16 situs: Android 163,6 → 38,8 MB (−76%), iOS 177,1 → 39,7 MB (−78%), macOS 217,9 → 85,4 MB (−61%); tanpa Reddit, halaman terberat, −62%, −65% dan −52%. Yang tidak tertahan: film yang diunduh skrip halaman sendiri (TikTok di semua platform, Twitch di desktop) | 19 Des 2026 | ada (19 Des 2026) |
| Profil | Seperti Chrome (ADR-35, 06 §8.8): avatar di halaman tab baru membuka lembar profil; maksimal 5, nama dan satu dari enam warna; pindah menyimpan tab lama dan membuka tab profil tujuan; tautan dari app lain terbuka di profil aktif; tab incognito ditutup setelah ditanya | 19 Des 2026 | ada (19 Des 2026) |
| Sinkronisasi dan akun | Butuh backend dan akun | backlog B4 | backlog B4 |

### 11.5 Sistem dan pengaturan

| Fitur | Perilaku | Status | iOS |
|---|---|---|---|
| Toolbar sembunyi saat menggulir | Appearance → Hide the toolbar when scrolling (nyala bawaan): bar dan halaman digeser `translationY` selama menggulir, satu layout saat berhenti; bar tetap tampil di puncak halaman, saat mulai memuat, di halaman error, saat mengetik atau cari di halaman, di halaman pendek, dengan TalkBack. Menggantikan ADR-21 (chrome tetap) | 7 Des 2026 | ada (7 Des 2026): `transform` lalu satu perubahan constraint, hanya jari dan fling-nya yang menggerakkan bar, VoiceOver menahan bar |
| Browser default | Intent VIEW + `RoleManager` | ada | ada (25–26 C): `CFBundleURLTypes` http/https, kartu Settings ke halaman app di Settings iOS (disembunyikan bila `isDefault(.webBrowser)`); entitlement `com.apple.developer.web-browser` menunggu Apple |
| Tautan ke app lain | `intent:`, `market:`, `tel:`, `mailto:` dan skema app ke sistem: langsung setelah ketukan; tanpa ketukan ditanya dulu (snack) atau `browser_fallback_url` dimuat; app tidak ada → halaman cadangan atau halaman Play paketnya (07 §4.2). Tautan `https` biasa tetap di browser | 19 | ada (25–26 C): skema selain http/https/about/data/blob/file/javascript dibatalkan; setelah ketukan langsung `UIApplication.open`, tanpa ketukan snack "This page wants to open another app" (hanya tab aktif), frame tanpa ketukan diabaikan; tidak ada app → snack |
| Pintasan launcher | Tekan lama ikon app: New tab, New incognito tab (`shortcuts.xml` statis per flavor). Ada (minggu 15) | 15 | ada (25–26 C): quick action dinamis New tab, New incognito tab, Scan QR code dan Search by voice bila tersedia |
| Widget pencarian | `AppWidgetProvider` 4×1 (`browser/SearchWidget.kt`, `RemoteViews`): kolom cari membuka tab baru dengan keyboard, ikon suara membuka pengenal suara (disembunyikan bila tidak ada). Ada (minggu 16) | 16 | ada (25–26 C): target `CTBrowserWidget` (WidgetKit), kecil, sedang (mikrofon, QR, incognito), layar kunci bulat dan persegi; tautan `ctbrowser://` |
| Shortcut keyboard fisik | Ctrl+T, Ctrl+W, Ctrl+Shift+T, Ctrl+L, Ctrl+Tab, Ctrl+F, Ctrl+R, Alt+Kiri/Kanan; fokus terlihat (ada). Ada (minggu 16) | 16 | ada (25–26 C): ⌘T, ⌘⇧N, ⌘W, ⌘⇧T, ⌘L, ⌃Tab/⌃⇧Tab dan ⌘⇧]/⌘⇧[ (berputar), ⌘F, ⌘R, ⌘[/⌘], Esc; daftar saat ⌘ ditahan |
| Beranda dan tombol bar | Settings → Homepage (halaman tab baru atau URL); tombol bar yang bisa diatur (Share, Bookmark, Voice, New tab). Ada (minggu 16) | 16 | ada: beranda (25–26 A); tombol bar New tab, Share, Bookmark, Voice, None (25–26 C) |
| Cadangkan dan pulihkan | Setelan › Backup and restore: satu file `.ctbackup` berkata sandi lewat pemilih file sistem (desktop: folder unduhan). Pemulihan menambah: setelan dan setelan situs diganti, sisanya digabung, sehingga memulihkan dua kali tidak mengubah apa pun; yang ditolak versi ini dilewati (`rust/src/app/backup.rs`, 07 §9) | ada | ada |
| Bahasa app | Settings → Language (`LocaleManager` API 33+ dan App languages sistem; API 24–32 lewat `attachBaseContext`); 13 bahasa listing (`tool/locales.json`, 06 §11), selain en dan id menunggu dibaca penutur asli | ada | ada: 13 bahasa yang sama, plural CLDR lewat `LP`; baris Settings → Language ke halaman app di Settings iOS (25–26 C); tata letak cermin untuk ar diperiksa di simulator |
| Tentang | Versi, lisensi open source, atribusi list, "Rate CTBrowser", "Share diagnostics" (06 §18.1). Ada (minggu 18) | 18 | ada (25–26 A); Rate disembunyikan sampai ada halaman App Store |
| Notifikasi push situs | WebView Android tidak mendukung Web Push | tidak | tidak: WKWebView tanpa Web Push untuk app |
| Feed konten / berita | Bertentangan dengan produk (halaman tab baru tanpa konten kurasi) | tidak | tidak |
| Layanan khusus Google (Lens, pelacakan harga, Google Pay) | Butuh layanan Google atau akun | tidak | tidak |

### 11.6 Desktop: layar (minggu 34)

Rencana `docs/superpowers/plans/2026-12-09-desktop-screens.md`.

- **Layar sebagai tab:** layar dibuka sebagai tab dengan alamat `ctbrowser://<layar>[/<bagian>]`, yaitu `settings`, `adblock`, `history`, `bookmarks`, `downloads`, dan `about`.
  - Chrome yang menggambar layar dan mengisi jendela (`layout::chrome_fills`). Webview halaman tab itu diam di `about:blank` dan tidak pernah memuat `ctbrowser://`.
  - Menu ⋮ dan ⌘, membuka layar dengan urutan ini: tab yang sudah menampilkannya, lalu tab aktif yang kosong, lalu tab normal baru.
  - Layar ikut tersimpan di sesi. Alamat `ctbrowser://` yang tidak dikenal tidak mengubah apa pun.
- **Settings:** halaman utama hanya berisi grup (docs/10 §5): Ad blocking, Search, Privacy and security, Tabs and browsing, Downloads, About. Hanya pengaturan yang benar-benar dijalankan desktop yang tampil (R-26).
  - Search: mesin pencari.
  - Privacy and security: Clear browsing data, serta Clear data on exit dengan empat jenisnya.
  - Tabs and browsing: Reopen tabs on start.
  - Downloads: Downloads dan Ask before downloading.
  - Appearance dan Accessibility menunggu tema, bahasa, dan zoom.
  - Setiap perubahan membaca ulang pengaturan sebelum menyimpan, jadi dua jendela tidak saling menimpa.
- **Ad blocking:** jumlah minggu ini, status engine dengan Update lists now, sakelar utama dan kosmetik, level Standard/Maximum.
  - Filter lists: per grup dan bisa dilipat. Perubahan berlaku saat halaman ditinggalkan.
  - My filters: disimpan dengan Save dan saat kolom ditinggalkan. Engine memuat set baru untuk halaman berikutnya.
- **History:** halaman yang selesai dimuat di tab normal dicatat sebagai kunjungan. Kunjungan berstatus Typed bila berasal dari omnibox, dan judulnya mengikuti halaman. Tab incognito, layar, dan alamat non-http(s) tidak pernah dicatat.
  - Layar: kunjungan per hari, pencarian, Remove from history.
  - Clear browsing data: rentang waktu untuk history (core) serta cookie, penyimpanan situs, dan cache (`site_data.rs`, data store tiap OS) pada rentang yang sama.
- **Bookmarks:** Bookmark this page di menu ⋮, tercentang bila sudah ada. Layar: folder, Open in new tab, Open in incognito tab, Edit (nama dan alamat), Move to, Delete dengan Undo, New folder.
  - Import membaca file HTML dari chrome.
  - Export menulis `bookmarks.html` ke folder unduhan.
  - Reading list belum ada.
- **Clear data on exit:**
  - Saat keluar: history dan tab tersimpan dihapus.
  - Saat start: semua jenis yang dipilih dihapus sebelum sesi kembali, sehingga crash pun tidak meninggalkan apa-apa.
  - Bila Reopen tabs on start mati, start membuka satu tab kosong.
- **About:** versi (diklik untuk menyalin), lisensi open source semua bagian yang dikirim untuk tiga OS (`ui/licences.js` dari `tool/make_licenses.py --desktop`), dan penulis filter list. Rate dan Share diagnostics menunggu halaman toko dan lembar berbagi.
- **13 bahasa:** `tool/make_desktop_strings.py` menulis `ui/i18n/<locale>.json` dari `strings.xml` Android. Isinya hanya kunci yang dipakai sumber desktop, ditambah `apps/desktop/strings` untuk teks khusus desktop yang diterjemahkan ke 13 bahasa.
  - Plural memakai kategori CLDR milik tiap bahasa.
  - Kunci harus literal; generator menolak kunci dinamis.
  - Menu native diambil dari peta yang sama (`i18n.rs`). Bahasa Arab memakai `dir="rtl"`.


### 11.7 Desktop: fitur (minggu 35)

Rencana `docs/superpowers/plans/2026-12-09-desktop-features.md`.

- **Menu dan shortcut:** setiap aksi punya item menu native beserta tombolnya. Tombol yang diketik saat halaman punya fokus tidak sampai ke chrome, jadi menu native adalah satu-satunya jalan. Setiap id item dipetakan ke satu `menu::Action`, sehingga menu dan pelaksananya tidak bisa berbeda.
  - Menu app: File, Edit, View, History, Bookmarks, Tab, Window (macOS ditambah menu CTBrowser).
  - Menu ⋮ menambah Recent tabs, Find in page, dan Print. Menu tab (klik kanan) menambah Reopen closed tab.
- **Tab yang baru ditutup:** 25 terakhir di memori dan 10 di sesi, seperti Android. Tab incognito dan tab kosong tidak pernah dicatat; layar dicatat seperti di sesi.
  - Reopen closed tab mengembalikan yang terbaru ke jendela dan posisinya bila jendela itu masih ada, lalu ke jendela yang fokus, lalu ke jendela baru.
  - Tab dari jendela yang ditutup dicatat dari kanan ke kiri, jadi membuka ulang satu per satu menyusun urutannya kembali.
  - Layar `ctbrowser://recent` mendaftar yang terbaru dulu; satu baris membuka halamannya di tab layar itu.
  - Clear browsing data dengan History ikut menghapus tab tertutup dalam rentang yang sama.
- **Find in page:** bar find mengambil baris toolbar, seperti bar find Android: kolom, hitungan `x/y`, Previous match, Next match, Close.
  - Skrip `pagekit/find.js` dijalankan di halaman lewat `eval`. Ia mencari di teks yang terlihat, juga melintasi elemen (`al<b>pha</b>`), tanpa beda huruf besar-kecil, paling banyak 1000 cocokan. Cocokan diwarnai dengan CSS Custom Highlight API (kuning, yang aktif oranye); tanpa API itu cocokan aktif dipilih.
  - Jawaban halaman dibaca sebagai angka dan dibatasi, karena halaman bisa menjawab apa saja.
  - Bar tertutup dan sorotan hilang saat tab berganti, halaman berpindah, atau tab menampilkan layar.
  - Frame lain (iframe) tidak ikut dicari.
- **Print:** panel cetak OS untuk halaman aktif (`Webview::print`: operasi cetak WebKit di macOS, `PrintOperation` di Linux, `window.print()` di Windows).
- **Zoom:** Zoom in dan Zoom out melangkah lewat pilihan Text size Android (50–300%) untuk satu tab, dengan catatan "115%". Actual size kembali ke ukuran bawaan.
  - Settings → Accessibility → Text size (`text_zoom`) adalah ukuran bawaan tab baru dan semua tab yang belum di-zoom, langsung berlaku. Seperti iOS, seluruh halaman yang membesar, bukan teks saja.
  - Zoom per tab hanya di memori, tidak per situs.
- **Secure DNS:** port Rust dari `net/SecureDns.kt` (§10.4): DoH lewat HTTP milik OS (GET `dns=`, A dan AAAA bersamaan, cache TTL per jenis tab, resolver yang gagal dilewati 30 s) dan proxy CONNECT di `127.0.0.1` dengan token per proses (07 §12).
  - macOS: data store bawaan dan incognito diarahkan ke proxy dengan kredensialnya (`proxyConfigurations`, Network.framework, macOS 14). WebKit juga menerowongkan `http://`.
  - Linux: data manager tiap webview halaman mengirim `https://` lewat proxy, dan webview menjawab 407 proxy.
  - Windows: argumen `--proxy-server` dipasang saat webview pertama dibuat, karena semua webview satu folder data harus memakai argumen yang sama. Menyalakan Secure DNS berlaku saat CTBrowser dibuka lagi (catatan "Secure DNS changes take effect…"); mematikannya langsung berlaku.
  - Dipasang saat start sebelum halaman pertama, dan setiap kali pengaturan disimpan.
  - Privacy and security: Secure DNS (Off, Cloudflare, Quad9, AdGuard, Google, Custom) dan Only use Secure DNS.
  - Permintaan app sendiri (filter list) di desktop belum lewat proxy.
- **Browser default:** `Info.plist` mendeklarasikan http, https dan HTML. Settings menampilkan "Make CTBrowser your default" di atas sampai CTBrowser menjadi default (NSWorkspace; macOS yang bertanya).
  - Tautan dari app lain (`RunEvent::Opened`) dan alamat di baris perintah dibuka sebagai tab baru setelah sesi kembali.
  - Linux dan Windows didaftarkan sebagai handler oleh paketnya di minggu 36; sampai saat itu baris Settings tidak tampil.

Tombol:

| Aksi | macOS | Windows, Linux |
|---|---|---|
| Back / Forward | ⌘[ / ⌘] | Alt+← / Alt+→ |
| Stop loading | ⌘. | — (Escape milik halaman) |
| Reopen closed tab | ⌘⇧T | Ctrl+Shift+T |
| Find in page / Next match / Previous match | ⌘F / ⌘G / ⌘⇧G | Ctrl+F / Ctrl+G / Ctrl+Shift+G |
| Print | ⌘P | Ctrl+P |
| Zoom in / Zoom out / Actual size | ⌘= / ⌘- / ⌘0 | Ctrl+= / Ctrl+- / Ctrl+0 |
| History / Bookmarks / Downloads | ⌘Y / ⌥⌘B / ⌥⌘L | Ctrl+H / Ctrl+Shift+O / Ctrl+J |
| Bookmark this page | ⌘D | Ctrl+D |
| Move tab left / right | ⌃⇧PageUp / ⌃⇧PageDown | Ctrl+Shift+PageUp / PageDown |

Yang sudah ada sejak minggu 31–34: New tab, New window, New incognito tab, Open location, Close tab, Close window, Reload, Next/Previous tab, Tab 1–8, Last tab, Settings (⌘,).

Daftar G4 versi desktop setelah minggu 35 digantikan oleh audit paritas pemilik (9 Desember 2026): statusnya di §11.8.

### 11.8 Desktop: UI seperti Chrome (P1)

Setelah mencoba app rilis Mac, pemilik minta UI yang lebih mirip Chrome dan fitur desktop yang lengkap seperti ponsel. Desain `docs/superpowers/specs/2026-12-09-desktop-chrome-ui-design.md` (disetujui 9 Desember 2026) membaginya menjadi P1–P4 sebelum paket minggu 36. P1 (UI) selesai di macOS, rencana `docs/superpowers/plans/2026-12-09-desktop-p1-ui.md`.

- **Overlay:** webview ketiga per jendela (`overlay-w<n>`, `overlay.html`) untuk panel yang harus menutupi halaman: saran omnibox, panel situs, lembar bookmark, panel unduhan, kartu hover tab.
  - macOS menaruhnya di atas halaman setiap kali tampil (`addSubview:positioned:NSWindowAbove`) dan membulatkan sudutnya lewat CALayer. Panel bergaris 1 px tanpa bayangan, karena webview opak dan transparansi butuh API privat (tidak boleh di Mac App Store).
  - Tertutup saat jendela berubah ukuran, tab berganti, Escape, dan saat kehilangan fokus (kecuali saran dan kartu hover).
- **Jendela:** jendela pertama 90% area kerja. Di macOS judul disembunyikan dan tombol jendela ada di tengah strip tab 36 px; strip tab menyeret jendela. Window → Zoom.
- **Ikon situs:** skrip halaman membaca ikon situs; app menerimanya hanya bila byte awalnya gambar dan paling besar 64 KB. 500 host di memori, disk `<data>/favicons/<host>`. Ikon incognito tidak disimpan. Ikon ikut terhapus bersama History dan saat clear on exit. Dipakai di strip tab, saran, kartu hover, halaman tab baru, dan bar bookmark.
- **Strip tab:** lebar tab 240 sampai 40 px, di bawah 72 px hanya ikon. Ikon suara saat elemen media frame utama berbunyi (WebAudio dan iframe tidak terlihat). Kartu hover (judul dan alamat) setelah 500 ms.
- **Halaman tab baru** untuk tab kosong biasa: kotak cari besar, situs yang sering dikunjungi sebagai ubin, dan blokir minggu ini. Tanpa feed. Mengetik pindah ke omnibox.
- **Saran omnibox:**
  - Lokal dari core (history, bookmark), dan saran DuckDuckGo (`/ac/`) saat Search suggestions nyala.
  - Trending ctbrowser.com saat omnibox kosong (setelan Trending searches, cache 6 jam).
  - "Link you copied" dari clipboard OS (paste and go), dan baris "This page" (Copy link, Edit address; Share di P2).
  - Permintaan app sendiri (saran, trending, filter list) lewat Secure DNS: proxy dengan kredensialnya per OS (`fetch::get_via`).
- **Toolbar:**
  - Bintang: menyimpan halaman; pada halaman yang sudah tersimpan membuka lembar edit, begitu juga ⌘D.
  - Ikon zoom saat tab tidak di ukuran bawaan; diklik kembali ke bawaan.
  - Tombol perisai dengan hitungan, dan tombol Downloads yang tampil setelah unduhan pertama.
- **Panel situs:**
  - Koneksi: http tidak aman; https dengan sertifikat (penerbit dan berlaku sampai, dari Security framework di macOS dan gio di Linux; Windows tanpa).
  - Jumlah iklan dan pelacak, dan sakelar per situs dengan Reload page ditawarkan.
  - Cookie dan data situs dengan Delete (cookie plus storage halaman), serta tautan ke Ad blocking.
- **Panel unduhan:** lima unduhan terbaru. Yang berjalan menampilkan "x of y" dari ukuran file di disk, dibaca tiap detik; yang selesai punya Open dan Show; Show all membuka layar Downloads. Tanpa Cancel: Tauri dan wry tidak memberi pegangan unduhan.
- **Bar bookmark:** 28 px di bawah toolbar, berisi bookmark dan folder tingkat atas dalam urutan tersimpan (ikon dan judul, paling lebar 160 px).
  - Folder dan » (yang tidak muat) membuka menu native. Bookmark terbuka di tab itu, atau di tab baru dengan ⌘/Ctrl-klik atau tombol tengah.
  - Seret untuk mengurutkan ulang; dilepas di tengah folder (25–75 %) masuk ke folder itu. Indeks pindah di core menghitung yang tampil saja (Reading list dilewati).
  - Klik kanan membuka menu native: bookmark punya Open in new tab, Open in incognito tab, Edit, Delete (dengan Undo); folder punya Edit dan Bookmarks.
  - Tampil di halaman tab baru bila ada bookmark, dan di semua halaman saat View → Show bookmarks bar (⌘⇧B / Ctrl+Shift+B, setelan core `bookmarks_bar`, ponsel mengabaikannya). Halaman lalu mulai di 116 px, bukan 88.
- Teks baru khusus desktop, dalam 13 bahasa: `zoom_window`, `zoom_reset_to_default`, `show_bookmarks_bar`, `delete_site_data_explained_desktop`.

**P2 (halaman)** selesai di macOS 9 Desember 2026, rencana `docs/superpowers/plans/2026-12-09-desktop-p2-page.md`. Semua teks dari `strings.xml` Android dalam 13 bahasa; yang dicatat dikirim ke sistem (clipboard, Share, membuka app atau alamat) direkam saat e2e, tidak sungguh terjadi.

- **Share:** ⋮ dan baris "This page". macOS `NSSharingServicePicker`, Windows `DataTransferManager` (alamat saja; Share image juga mengirim alamat karena share sheet Windows hanya menerima `StorageFile`), Linux menyalin tautan dan memberi catatan.
- **Menu halaman milik app** (`menu::page_context_menu`): tautan (buka di tab baru atau incognito, salin tautan dan teks, unduh, Share), gambar (buka, cari dengan Lens, unduh, salin, Share), teks terpilih (salin, cari, Share). Gambar diambil lagi lewat `fetch::image` (paling besar 10 MB, jenis dari byte awal, bukan Content-Type). Salin gambar WebP di Windows tidak berbuat apa-apa (tidak ada format clipboard WebP).
- **Halaman status** (`problem.rs`) untuk gagal muat, server tanpa halaman sendiri (404 dan 5xx kosong), sertifikat gagal, halaman yang diblokir filter, dan proses halaman yang mati. Kode ditulis sebagai domain dan angka mesin ("NSURLErrorDomain -1003", "HTTP 404"). Clear cookies and retry menghapus cookie situs itu saja. Turn on Secure DNS ditawarkan selama Secure DNS mati. Gagal dalam 3 detik setelah unduhan mulai di tab yang sama diabaikan (WebView2 mengakhiri navigasi itu sebagai CONNECTION_ABORTED).
- **Sertifikat:** peringatan dengan alasannya (pemetaan per mesin) dan Continue per host untuk sesi itu. Di macOS host yang tidak cocok tetap terbaca "not from a trusted authority" (−1202). Tombol situs tetap menampilkan gembok untuk host yang dilewati; hanya panel situs yang bilang Certificate not valid.
- **Login HTTP:** lembar Sign in di bawah omnibox (Android: judul, "x asks you to sign in", catatan http). Tetap terbuka saat overlay kehilangan fokus; pindah tab berarti tidak. Linux menjawab lewat `webkit2gtk_sys`, dan lembar yang ditutup meneruskan tanpa kredensial sehingga isi 401 server tampil.
- **Kamera, mikrofon, lokasi:** lembar Allow/Block per situs, disimpan di core (`SitePermission`). Permintaan dari tab dan situs yang sama selagi lembar menunggu bergabung ke lembar itu. Block memegang fokus. http hanya untuk `localhost` dan `127.0.0.1` persis. macOS meminta izin sistem (TCC) dulu, seperti Safari. Lokasi tidak ada di macOS (WebKit tidak punya hook publik). Windows `SavesInProfile(false)`. Mac App Store butuh entitlement `device.camera` dan `device.audio-input` saat paket.
- **Tautan ke app lain** (`apps.rs`): lembar "Open in another app" untuk skema di luar web; satu lembar per tab. Linux selalu bertanya (wry menjawab keputusan navigasi lebih dulu, jadi gestur tidak terbaca). Windows juga menangani `LaunchingExternalUriScheme`.
- **Download page** (⌘S / Ctrl+S, File dan ⋮): webarchive di macOS, MHTML di Linux dan Windows (CDP `Page.captureSnapshot`), ke folder Downloads tanpa panel simpan (seperti Android), nama `judul (1).ext`. Catatan dengan Open yang membuka salinan di tab dengan chip offline. Hanya salinan yang dibuka lewat Open yang dimuat sebagai file; tab offline kembali kosong setelah restart.
- **Full-page screenshot** (⋮, setelah Download page; `page_shot.rs`): seluruh halaman sebagai satu JPEG di folder Downloads, catatan dengan Cancel lalu Open. macOS dan Linux menggabung layar demi layar (`takeSnapshot`, `snapshot`), Windows mengambil semuanya sekaligus (CDP `Page.captureScreenshot`, sisi terpanjang 16.000 px). Di macOS gambar diam menutup halaman selama itu; di Linux dan Windows gulirannya terlihat. Tidak ada di menu File, karena baris di sana tidak pernah mati. Batas 80 juta piksel dan 40 detik.
- **Simplified view:** Readability dari aset Android (`include_str!`, +92 KB biner), dicek tiap halaman (`isProbablyReaderable`). Ikon di omnibox dan item di ⋮ (tanpa menu bar). Dokumen sendiri di webview halaman dengan CSP `default-src 'none'`, gaya `reader.css` Android dengan warna terang dan gelap. Ukuran teks 50–300 % per langkah 10, di atas zoom tab. Alamat tetap alamat halaman, tanpa kunjungan baru.
- **View page source** (⋮ setelah Find in page, View, ⌥⌘U / Ctrl+U): tab baru `ctbrowser://source/<alamat>` di sebelahnya, incognito bila asalnya incognito. Halaman diambil lagi dengan cookie, User-Agent dan bahasa webview asal; redirect diikuti sendiri (paling banyak 10) dengan cookie per hop, klien OS tidak mengikuti dan tidak menyimpan cookie. 2 MB, UTF-8 atau Latin-1. Baris bernomor dengan warna (port `SourceHighlighter` Android), semuanya node teks; Find dengan hitungan, Wrap lines, Copy all, catatan dan Try again bila tidak tersedia. Cookie dicocokkan sendiri karena `cookies_for_url` wry di macOS hanya mencocokkan domain persis; cookie host-only ikut ke subdomain.
- **Picture-in-picture:** milik WebKit, tanpa kode app (e2e `pip`). **Unggah file:** panel buka wry tetap menjawab (e2e Task 7); Linux dan Windows dicek di VM.
- **DRM:** tidak di macOS dan tidak di Windows. WebView2 tidak punya jenis izin untuk konten terlindungi (`CoreWebView2PermissionKind` 0x0–0xd), jadi app tidak pernah tahu situs memintanya; pemutaran mengikuti runtime WebView2 sendiri.
- Teks baru khusus desktop: tidak ada; semua dari Android.

**P3 (privasi dan kontrol situs)** selesai di macOS 12 Desember 2026, rencana `docs/superpowers/plans/2026-12-09-desktop-p3-privacy.md`. Semua teks dari `strings.xml` Android, kecuali satu teks khusus desktop `safe_browsing_not_on_linux` dalam 13 bahasa. Kode Linux Task 4–8 belum dikompilasi dan belum dites (pemilik, 9 Desember 2026: tanpa Docker, Linux dan Windows nanti); Windows hanya dicek tipe lewat `wincheck`.

- **Site settings** (`site_policy.rs`, layar `ctbrowser://site-settings`, baris Site settings di panel situs): semua situs dan situs yang diubah; per situs Ad blocking, JavaScript, Pop-ups and redirects, Sound, Camera, Microphone, Location (Linux dan Windows), Images, User agent; Reset site, Reset all sites. Kebijakan dipasang sebelum skrip pertama halaman. JavaScript: macOS `WKWebpagePreferences` per navigasi; Linux saat jawaban dokumen tiba (satu-satunya tempat WebKitGTK menyebut frame utama; User-Agent yang berubah memuat ulang permintaan sekali); Windows membatalkan dan memulai lagi navigasi (form POST terkirim ulang sebagai GET sekali). Sound diblokir dengan membisukan, bukan menjeda (seperti Android): macOS skrip di setiap frame, Linux `set_is_muted`, Windows `IsMuted`. Images: macOS satu `WKContentRuleList` lagi (`images-v1`), Linux `auto-load-images`, Windows menolak permintaan gambar; "Only on Wi-Fi" dan Hemat data membaca tanda jaringan mahal dari sistem (`network_cost.rs`). Tanpa baris Third-party cookies: tidak ada mesin yang mengaturnya per situs (WebKit macOS memblokir sendiri, Linux `NoThirdParty`, Windows bawaan WebView2). Pilihan User-Agent Desktop site tidak ada (string desktop memang milik desktop).
- **Always use secure connections** (`https_first.rs`): alamat http situs publik dicoba lewat https dulu, baik saat app memuat sendiri (`Tabs::navigate`) maupun di keputusan frame utama (`Decision::Upgrade`). Bila gagal, halaman status memperingatkan sebelum memuat tanpa enkripsi. Nama yang tidak ditemukan tidak dihitung sebagai situs tanpa https. Perbaikan P2 ikut di sini: macOS 27 hanya mengisi `NSErrorFailingURLKey`, jadi alamat yang gagal kini dibaca dari kunci itu dulu.
- **Do Not Track, Global Privacy Control, Block WebRTC** (`privacy.rs`): header `DNT` dan `Sec-GPC` pada muatan yang dimulai app (seperti Android; Reload dan Back milik mesin tidak); skrip GPC dan `no_webrtc.js` dari aset Android di setiap frame. Alamat pengganti (`removeparam`, upgrade https) membawa header permintaan yang digantikannya. Windows tanpa `NavigateWithWebResourceRequest` memuat tanpa header.
- **Laporan privasi** (`report.rs`, tab `ctbrowser://privacy/<alamat>` di sebelah tabnya, dari panel situs): yang diblokir dan situs lain yang dihubungi (potret saat dibuka), cookie satu per satu, penyimpanan per jenis, hapus satu atau semua. Cookie dibaca dan dihapus lewat `Webview::cookies` dan `delete_cookie` Tauri dengan aturan `source::goes_with`. Di macOS proses halaman WebKit menyimpan salinan cookie sendiri: setelah dihapus dari jar, halaman yang terbuka diminta menghapus salinannya lewat `document.cookie` (`report::forget_js`); cookie httpOnly tidak terlihat halaman dan tidak perlu. Tab laporan tidak disimpan di sesi dan tidak masuk Recent tabs. Setelah Delete all site data laporan tetap terbuka dan halamannya dimuat ulang.
- **Block element** (`picker.rs`, ⋮ setelah garis, sebelum Ad blocking, seperti Android): `picker.js` dari aset Android di halaman dengan token 128 bit baru, panel di bawah halaman dengan selector, jumlah yang cocok, Smaller, Larger, Cancel, Block. Pilihan hanya dihitung dengan token sesi dari tab sesi. Block menyimpan `<host>##<selector>` (host tanpa `www.`) ke My filters, menyegarkan daftar mesin, menyembunyikan yang cocok seketika, lalu catatan Element blocked dengan Undo. Escape, Cancel, panel lain, pindah tab, navigasi dan menutup tab mengakhiri sesi. Satu sesi untuk seluruh app. Block link sudah ada sejak P2.
- **Safe Browsing**: selalu menyala tanpa sakelar, seperti Android. macOS `fraudulentWebsiteWarningEnabled` dipasang di setiap webview halaman; Windows SmartScreen (`IsReputationCheckingRequired`); WebKitGTK tidak punya, jadi Settings › Privacy and security di Linux menyebutnya.
- **Perbaikan pemilik selama P3:** tombol tab baru mengikuti tab terakhir; User-Agent macOS sendiri memakai bagian `Version/… Safari/605.1.15` Safari (Google menyajikan hasil biasa tanpanya); panel menunggu bahasa siap sebelum menggambar (teks kunci mentah di panel situs).

**Layar desktop didesain ulang** (12 Desember 2026, permintaan pemilik: "UI settings dll masih buruk sekali tidak professional, harusnya UI mobile dan desktop harus berbeda"). Desain `docs/superpowers/specs/2026-12-12-desktop-screens-redesign-design.md`, rencana `docs/superpowers/plans/2026-12-12-desktop-screens-redesign.md`, ukuran dan aturan di DESIGN.md §5 "Layar desktop". Layar `ctbrowser://` tidak lagi memakai tata letak Android, tetapi mengikuti halaman setelan Chrome dan Edge:

- **Shell** (`ui/src/screens/shell.ts`): kepala 56 px dengan nama layar, kolom cari, dan aksi layar. Sidebar 240 px untuk Settings (Ad blocking, grup, About), History (History, Recent tabs, Clear browsing data), dan Bookmarks (pohon folder); Downloads dan Laporan privasi tanpa sidebar. Di bawah 860 px sidebar menjadi laci. Semua alamat lama tetap; `ctbrowser://settings` membuka Ad blocking.
- **Baris:** kartu bergaris, baris 40 atau 52 px, tanpa ikon di Settings. Pilihan satu dari beberapa memakai `<select>` asli: mesin pencari, Secure DNS (alamat sendiri diisi di baris yang sama), ukuran teks, Gambar, izin dan User agent per situs, rentang waktu Clear browsing data.
- **Menu baris native** (command `screen_menu`, `menu.rs`): ⋮ dan klik kanan pada bookmark dan unduhan membuka menu sistem; hanya menu yang terakhir dibuka yang menjawab.
- **Cari Pengaturan** di kepala: mencari judul baris di semua grup dan Ad blocking, menandai kata yang cocok, dan menulis "No settings match" bila kosong. Dua teks khusus desktop baru dalam 13 bahasa: `search_settings` dan `no_settings_match`.
- **Downloads:** cari di kepala; unduhan yang sedang berjalan dari sesi ini ikut tampil dengan progress 2 px dan "x of y" yang diperbarui tiap detik.
- **History:** satu baris per kunjungan (jam, huruf situs, judul, domain); Clear browsing data pindah ke sidebar.
- **Tes:** e2e baru `shell` dan `settingsrows`; mode yang mengklik baris layar ikut markup baru. Lulus e2e penuh 72 mode dengan jendela tersembunyi (`cache` pertama sebagai pengisi). Tanpa crate baru. Linux belum dikompilasi (tanpa Docker, menunggu pemilik); Windows lolos `wincheck`.

**P4 (tab dan setelan)** selesai di macOS 14 Desember 2026. Desain `docs/superpowers/specs/2026-12-14-desktop-p4-design.md`, rencana `docs/superpowers/plans/2026-12-14-desktop-p4.md`, ukuran tampilan di DESIGN.md §5 "Layar desktop", ukuran app di §8.5. Semua teks dari `strings.xml` Android, kecuali satu teks khusus desktop `lock_incognito_tabs_explained_mac` dalam 13 bahasa.

- **Undo tutup tab dan Close all tabs:** menutup tab (satu, pilihan, grup, atau semua) memberi catatan dengan Undo yang mengembalikan tab di tempatnya, grupnya, dan tab aktifnya. Close all tabs ada di ⋮ dan menu tab, seperti Android, tanpa shortcut. Menutup semua tab sebuah jendela menutup jendelanya.
- **Cari tab:** tombol di ujung strip membuka panel overlay: tab terbuka di semua jendela, lalu tab yang baru ditutup; Enter atau klik pindah ke tab itu dan jendelanya.
- **Pilih tab:** ⌘-klik (Ctrl-klik) dan Shift-klik di strip. Menu tab lalu berlaku untuk pilihan: tutup, Add to group, Bookmark.
- **Grup tab:** chip sebelum tab pertama grup; klik melipat atau membuka, ⋮ atau klik kanan membuka panel grup (nama, enam warna, New tab in group, Ungroup, Close group). Tab ditarik keluar dari tepi grup keluar dari grup. Grup disimpan di sesi. Undo menutup grup mengembalikan grupnya.
- **Tabs kept in memory** (Settings › Tabs): Automatic (3, 5 atau 8 menurut RAM perangkat) atau 2–20. Lewat batas, tab latar yang paling lama tidak dilihat kehilangan webview-nya dan dimuat ulang saat dipilih. Tidak pernah tab aktif sebuah jendela, tab incognito, tab yang berbunyi, tab dengan lembar terbuka, atau halaman yang bertanya sebelum ditinggalkan.
- **Appearance** (grup Settings baru): tema System, Light, Dark, dan bahasa app (System atau salah satu dari 13). Bahasa berganti seketika, termasuk menu app.
- **Beranda dan tombol Home:** baris Homepage di Settings › Tabs; tombol Home di toolbar dan item menu. Tanpa beranda, Home membuka halaman tab baru di tab itu, dan Back kembali ke halaman sebelumnya.
- **Tombol toolbar:** Share, Voice search (macOS), atau tanpa tombol. Share mati di tab yang bukan halaman http(s).
- **Pinch zoom:** trackpad di macOS (`allowsMagnification`, juga di halaman yang melarang zoom); Windows `IsPinchZoomEnabled`; Linux bawaan WebKitGTK (belum dites).
- **Reading list:** di sidebar Bookmarks (`ctbrowser://bookmarks/reading`). Add to reading list di ⋮ dan menu Bookmarks, Read later di menu tautan. Titik `accent` untuk yang belum dibaca; Delete dengan Undo. Halaman yang sudah dibookmark di folder menjawab "Already bookmarked", seperti Android.
- **First run:** pada start pertama tab pertama membuka halaman sambutan: level blokir (Standard, Maximum) dan mesin pencari, lalu Start memasang level dan memperbarui filter, kemudian halaman tab baru. Bila belum ada list level itu yang terunduh (start pertama tanpa jaringan, atau Start sebelum unduhan pertama selesai), Start tetap jalan dengan pemblokiran yang sedang berjalan; engine dibangun ulang saat list datang.
- **Menu Dock** (macOS): New tab dan New incognito tab, di jendela depan atau jendela baru.
- **Kunci incognito** (macOS, Settings › Privacy and security, mati bawaan): saat layar terkunci, Mac tidur, app disembunyikan, atau jendela diperkecil, jendela dengan tab incognito tertutup sampai Touch ID atau kata sandi login (LAContext). Pindah ke app lain tidak mengunci. Penutup hanya tampil selama tab incognito yang aktif; satu buka kunci membuka semua jendela.
- **Diagnostik** (About › Feedback › Share diagnostics): versi app, sistem, arsitektur, RAM, mesin web dan versinya, bahasa, setelan, filter list dan error log 100 baris terakhir; alamat di log dipotong sampai situsnya. Share di macOS dan Windows, Copy all di semua OS.
- **Laporkan situs rusak** (⋮, 31 Desember 2026, docs/superpowers/specs/2026-12-31-site-report-and-week-design.md): layar diagnostik di `ctbrowser://about/report/<nomor>` dengan situs halaman itu di atas; sakelar menaruh alamat lengkapnya. Halamannya ada di memori saja, jadi alamat layar hanya nomor dan sesi tidak menyimpannya.
- **Ringkasan mingguan:** Ad blocking menulis "Images and videos held back this week" di bawah hitungan iklan, begitu ada yang ditahan hemat data; hanya jumlah, tanpa MB.
- **Pencarian suara** (macOS): SFSpeechRecognizer di perangkat, dalam bahasa app dan wilayah sistem. Dari mikrofon omnibox, halaman tab baru, dan tombol toolbar. Berhenti setelah 6 detik tanpa suara, 1,5 detik hening sesudah kata, atau 30 detik. Izin ditolak berarti berhenti tanpa catatan. Linux dan Windows tanpa pencarian suara.
- **Tunggu Wi-Fi untuk file besar** (Settings › Downloads, mati bawaan, 20, 100 atau 500 MB): unduhan di atas batas di jaringan mahal (`network_cost.rs`) ditahan sebagai baris Paused dan dimulai sendiri setelah jaringan tidak mahal (dicek tiap 30 detik). Ukuran dari permintaan HEAD tanpa cookie tab, jadi file di balik login yang tidak menyebut ukurannya langsung diunduh. Baris yang menunggu bisa dibatalkan dari layar Downloads.
- **Ditunda ke paket (minggu 36):** kartu Rate (menunggu listing toko), jump list Windows, entitlement Mac App Store `com.apple.security.device.audio-input` untuk pencarian suara, teks izin `Info.plist` dalam 13 bahasa (kini Inggris saja).
- **Belum dites otomatis:** jalur LAContext sungguhan (e2e menjawab lewat jalur uji supaya pemilik tidak ditanya) dan jalur suara sungguhan (izin, mikrofon, pengenalan; hanya tes asap pemanggilan kelas).
- **Tes:** e2e baru `undo`, `tabsearch`, `selection`, `groups`, `groupeditor`, `memory`, `appearance`, `home`, `shortcut`, `pinch`, `reading`, `welcome`, `dock`, `lock`, `diagnostics`, `voice`, `wifiwait`. Lulus e2e penuh 89 mode dengan jendela tersembunyi (`cache` pertama sebagai pengisi). Tanpa crate baru. Linux belum dikompilasi (tanpa Docker, menunggu pemilik); Windows lolos `wincheck`.

**Profil** (19 Desember 2026, ADR-35, `profiles.rs`): avatar di toolbar membuka lembar profil. Satu penyimpanan web per profil (macOS `WKWebsiteDataStore(forIdentifier:)`, Windows profil WebView2, Linux folder sendiri); ikon situs di folder profil. Webview yang masih mengunduh saat pindah profil disembunyikan dan menyelesaikan unduhannya. Clear data on exit menghapus data semua profil, Clear browsing data hanya profil aktif. E2e `profiles`.

**Hemat data** (19 Desember 2026, ADR-36): Settings › Tabs and browsing, pilihan kedua bernama "Di koneksi terukur" (hotspot ponsel, Low Data Mode, Wi-Fi berbayar). Gambar lewat aturan Images yang ada; skrip video bersama skrip privasi (`privacy.rs`), berlaku mulai halaman berikutnya; di Windows skrip melekat pada tab, jadi skrip hemat data punya tempat sendiri (`engine/frame_scripts.rs`), diganti saat setelan atau jaringan berubah (`NetworkStatusChanged`) dan diperiksa lagi di setiap navigasi. Gambar yang ditahan tampil sebagai kotak; klik di kotak atau menu klik kanan › Muat gambar memuat gambar itu saja (`Engine::show_image`, 31 Desember 2026). Linux menahan gambar dengan filter konten seperti macOS, bukan lagi dengan `auto-load-images`. Site settings menulis "Ditahan oleh Hemat data" (command `data_saver_holds`). Menu ⋮ › Tampilkan semua di situs ini (31 Desember 2026, `menu.rs` `show_everything`) hanya ada selama halaman ditahan, menyimpan Images = Allow untuk situs itu, dan pesannya punya Undo; di Windows muat ulangnya menunggu skrip baru terpasang. Tampilan sederhana mengikuti aturan gambar halamannya. E2e `datasaver` dan `savertaps` (klik mouse asli).

**Status setara ponsel** (tabel bagian 2 desain, menggantikan daftar G4 desktop §11.7):

- **Ada** setelah P4: semua baris "ada" minggu 31–35, P1 dan P2 (menu tautan, gambar dan teks milik app; halaman status; login HTTP; izin kamera dan mikrofon, lokasi di Linux dan Windows; Share; simpan offline; mode baca; View source; tautan ke app lain; picture-in-picture; unggah file di macOS), P3 (laporan privasi, Site settings, HTTPS-first, DNT, GPC, blokir WebRTC, Gambar, pemilih elemen, Safe Browsing di macOS dan Windows), ditambah P4: Undo tutup tab, grup tab, cari tab, pilih tab, tutup semua, tab di memori, Appearance (tema, bahasa), beranda dan tombol Home, tombol toolbar, pinch zoom, tunggu Wi-Fi untuk file besar, Reading list, first run, serta kunci incognito, diagnostik, menu Dock dan pencarian suara di macOS. Sejak 19 Desember 2026 juga profil dan Hemat data, di ketiga sistem (Linux dan Windows baru lolos cek tipe).
- **Paket (minggu 36):** browser default di Linux dan Windows, jump list Windows, kartu Rate (menunggu listing toko).
- **Tidak**, dengan alasan di desain: grid tab, usap toolbar, QR, Add to Home screen, widget, bar alamat bawah dan sembunyi saat menggulir, haptik, situs desktop per tab, mode gelap situs, DRM di macOS dan Windows, lokasi di macOS, Safe Browsing di Linux, baris Third-party cookies per situs.

G4 versi desktop: semua fitur P1–P4 ada di macOS (14 Desember 2026); Linux dan Windows diuji di VM sebelum paket, menunggu pemilik.
