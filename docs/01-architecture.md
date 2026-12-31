# 01 · Architecture

Versi 1.18 · 19 Desember 2026 · berjalan (ADR-36: hemat data, ADR-23: kapan profil incognito dihapus; versi 1.17 — ADR-35: profil; versi 1.16 — ADR-34: DMG macOS lzma; versi 1.15 — rebrand CTBrowser, docs/decisions/2026-12-07-rebrand-ctbrowser.md: paket `com.ctbrowser`, crate `ct_core`, Pages `ctbrowser`; versi 1.14 — biaya: Cloudflare Pages untuk kebijakan privasi; versi 1.13 — halaman status: `StatusPage`/`ProblemPage`/`OnlineWatch` Android, `StatusPageView`/`OnlineWatch` iOS; versi 1.12 — ADR-04: domain dari `domain::psl`, tanpa `embedded-domain-resolver`; `tool/check.sh rust-device`; ADR-14: library tidak diekstrak; versi 1.11 — UI 13 bahasa: `tool/locales.json`, folder `values-*` dan `apps/ios/strings`; versi 1.10 — struktur `apps/ios` tab dan sistem minggu 25–26 bagian C, target widget; versi 1.9 — struktur `apps/ios` fitur halaman minggu 25–26 bagian B; versi 1.8 — struktur `apps/ios` layar data minggu 25–26 bagian A; versi 1.7 — struktur `apps/ios` browser minggu 23–24; versi 1.6 — ADR-30, C ABI Apple dan `apps/ios` di struktur repo; versi 1.5 — struktur paket app sesuai kode minggu 16; versi 1.4 — kode Flutter dihapus setelah G-PARITY; versi 1.3 — UI native di atas Rust core: ADR-24 sampai ADR-27; versi 1.2 — Fase 1 selesai; versi 1.1 — Fase 0; versi 1.0 — draf)

Dokumen ini menjelaskan bentuk CTBrowser: komponen, lapisan, struktur folder, alur utama, bridge Kotlin ↔ Rust, pola DI, konfigurasi, biaya, observabilitas, dan keputusan arsitektur (ADR).

Sejak versi 1.3 UI ditulis native per platform (ADR-24). Fase 0–3 dan minggu 8 dibangun dengan Flutter; kode itu menjadi acuan migrasi dan dihapus di minggu 13 (4 Desember 2026) setelah G-PARITY (08 §5). Isinya tetap ada di riwayat git (commit `8ad575a`). Rust core (`rust/`) tidak berubah oleh migrasi kecuali lapisan bridge (ADR-25): `flutter_rust_bridge`, `frb_generated.rs` dan simbol JNI host Flutter ikut dihapus.

---

## 1. Prinsip arsitektur

1. **Dua dunia, satu kontrak.** UI native (Kotlin di Android) dan Rust (domain + infrastruktur data) hanya bertemu lewat fungsi di `rust/src/api/`, yang diekspos ke Kotlin oleh `rust/src/platform/android/` (JNI, ADR-25). Tidak ada logika bisnis yang diduplikasi di Kotlin.
2. **Rust tidak tahu UI, UI tidak tahu SQLite.** Rust tidak mengimpor apa pun dari Android di luar `platform/`. Kotlin tidak pernah menulis SQL.
3. **Hot path sinkron dan lokal.** Pemeriksaan adblock adalah fungsi sync murni di atas engine di memori, dipanggil langsung dari thread IO WebView. Tidak ada I/O, tidak ada lock tulis, tidak ada lompatan ke UI thread.
4. **Kerja berat di luar UI thread.** Parsing filter list, build engine, query history, serialisasi: semua di `CoreExecutor` (thread latar Kotlin yang memanggil Rust) atau thread Rust sendiri. UI thread hanya menerima hasil lewat `Handler` main looper.
5. **Platform di pinggir.** Semua yang spesifik Android/iOS (WebView, interceptor, download, content rule list) ada di app platform (`apps/<platform>/`) dan `rust/src/platform/`. Domain identik di semua platform.
6. **Startup malas.** Yang tidak dibutuhkan untuk frame pertama dimuat sesudahnya (engine adblock, history, saran).
7. **Tanpa pustaka UI berat.** Android: View platform + `androidx.webkit` + `androidx.recyclerview`; tanpa AppCompat, Material Components, Compose, Fragment, coroutines (ADR-24). Setiap tambahan menyebut biaya ukurannya (00 §1.3).

---

## 2. Diagram sistem

```mermaid
flowchart TB
  subgraph Device["Perangkat Android"]
    subgraph App["App Kotlin (apps/android)"]
      UI[Layar dan View<br/>BrowserActivity, TopBar, TabSwitcher, Settings]
      ST[Store per fitur<br/>TabStore, BookmarksStore, HistoryStore]
      PL[Adapter platform<br/>FastInterceptor, HostScripts, DownloadGateway,<br/>FilterFetcher, ThumbnailStore]
      CORE[Core.kt<br/>pembungkus JNI + CoreExecutor]
    end
    subgraph WV["Android System WebView (proses renderer)"]
      W1[Tab 1]
      W2[Tab 2]
    end
    subgraph Rust["libct_core.so (Rust)"]
      JNI[platform/android — fungsi JNI]
      API[api/ — permukaan publik]
      APP[app/ — services]
      DOM[domain/ — entity, port trait]
      INF[infra/ — sqlite, adblock, fs]
    end
    DB[(ct.db SQLite)]
    DAT[(engine.dat + lists/*.txt)]
  end
  NET[(Internet:<br/>situs, filter list OSS,<br/>saran pencarian)]

  UI --> ST --> CORE --> JNI --> API --> APP --> DOM
  APP --> INF --> DB
  INF --> DAT
  UI --> PL
  PL <--> WV
  WV -- shouldInterceptRequest<br/>(thread IO) --> PL
  PL -- check sync --> JNI
  PL -- unduh filter --> NET
  WV <--> NET
```

---

## 3. Komponen

| Komponen | Bahasa | Memiliki | Tidak boleh |
|---|---|---|---|
| Layar dan View | Kotlin | `Activity`, View kustom, navigasi antar layar, animasi | Memanggil `Core` langsung (kecuali hot path di adapter) |
| Store | Kotlin | State satu fitur dan aksi (`TabStore`, `OmniboxStore`, `BookmarksStore`, `HistoryStore`, `SettingsStore`, `AdblockStatusStore`); memberi tahu View lewat listener | Mengimpor `android.view` |
| Adapter platform | Kotlin | `FastInterceptor`, `HostScripts`, `DownloadGateway`, `FilterFetcher`, `ThumbnailStore`, `DeviceInfo` | Mengambil keputusan blokir |
| `Core` | Kotlin | Satu pintu ke Rust: fungsi `external` JNI, dekode JSON ke data class, eksekusi di `CoreExecutor` | Logika selain konversi |
| `platform/android` (Rust) | Rust | Fungsi `Java_...` (JNI): hot path bertipe, sisanya dispatcher JSON (ADR-25); `catch_unwind` di setiap pintu | Dipakai di luar `cfg(target_os = "android")` |
| `api/` (Rust) | Rust | Fungsi publik, DTO, konversi error | Logika selain validasi dan delegasi |
| `app/` (Rust) | Rust | `AdblockService`, `FilterService`, `HistoryService`, `BookmarkService`, `OmniboxService`, `DownloadService`, `SettingsService`, `StatsService` | Mengetahui platform |
| `domain/` (Rust) | Rust | Entity, value object (`NormalizedUrl`), trait port (`HistoryRepo`, `FilterStore`) | Dependensi crate eksternal selain `thiserror` |
| `infra/` (Rust) | Rust | `SqliteHistoryRepo`, `AdblockEngineHolder`, `FsFilterStore`, migrasi | Mengetahui UI |

---

## 4. Struktur repositori (lengkap)

Bentuk sejak minggu 13 (4 Desember 2026), setelah kode Flutter dihapus. Pohon ini juga memuat yang direncanakan (misalnya `net/`, `system/`, `page/`); paket yang belum ada dibuat pada minggu fiturnya (08 §4). Folder bertanda `(gen)` dibangkitkan dan tidak diedit tangan.

```
./
├── docs/                             # dokumen rencana 00–11, decisions/, marketing/ (listing Play 13 bahasa di play/<locale>/, riset kata kunci di research/, kebijakan privasi)
├── DESIGN.md                         # arah visual (sumber token)
├── rust/
│   ├── Cargo.toml                    # crate ct_core + [profile.release] (04 §2)
│   ├── assets/                       # catalog.json, starter.txt, exceptions.txt, resources.json (04 §2)
│   ├── src/
│   │   ├── lib.rs                    # mod api; mod app; mod domain; mod infra; mod platform;
│   │   ├── api/                      # permukaan publik: init, adblock, filters, history, bookmarks, omnibox, downloads, settings, dto
│   │   ├── app/                      # services (use case)
│   │   ├── domain/                   # entity, port trait, error, model.rs (DTO bersama, serde)
│   │   ├── infra/
│   │   │   ├── sqlite/               # pool, migrations/0001_init.sql, repos
│   │   │   ├── adblock/              # kind.rs, cosmetic_cache.rs, resources.rs, content_rules.rs (Apple: aturan WebKit)
│   │   │   └── fs/                   # filter store, atomic write
│   │   └── platform/
│   │       ├── dispatch.rs           # dispatcher JSON murni (ADR-25), dites tanpa JVM
│   │       ├── android/              # (cfg android) hot.rs: JNI bertipe + pintu call ke dispatch.rs
│   │       └── apple.rs              # (cfg ios/macos) C ABI untuk Swift + pintu call ke dispatch.rs; header apps/ios/CtCore/include
│   ├── examples/                     # fase0_spike.rs, bench_check.rs, cosmetic_probe.rs
│   └── tests/                        # integrasi per service + fixtures/
├── apps/
│   └── android/                      # proyek Gradle Android (Kotlin)
│       ├── settings.gradle.kts
│       ├── build.gradle.kts
│       ├── gradle/                   # wrapper 9.3.1, libs.versions.toml
│       └── app/
│           ├── build.gradle.kts      # flavor dev/staging/prod, task buildRust (cargo-ndk), R8
│           ├── proguard-rules.pro    # keep JNI dan @JavascriptInterface
│           └── src/
│               ├── main/
│               │   ├── AndroidManifest.xml
│               │   ├── kotlin/com/ctbrowser/
│               │   │   ├── CtApp.kt              # Application: loadLibrary, initCore; AppGraph (DI manual, ADR-24)
│               │   │   ├── core/                 # Core.kt (JNI), CoreExecutor, Json, DeviceInfo, Http
│               │   │   ├── browser/              # BrowserActivity, TopBar, OmniboxView, SuggestionsView, ProgressLine,
│               │   │   │                         # TabWebView, FastInterceptor, HostScripts, NewTabView, SiteInfoSheet,
│               │   │   │                         # ShieldSheet, StatusPage/ProblemPage/PageProblem (halaman status), OnlineWatch, OmniboxStore, PermissionBroker, KeyboardFocus,
│               │   │   │                         # PageActions/FindBar, DownloadFlow (juga simpan offline), Reader/ReaderScreen,
│               │   │   │                         # IncognitoLock, SearchWidget (fitur halaman 06 §8.7, tanpa subpaket)
│               │   │   ├── tabs/                 # TabStore (Tab, TabGroup, ClosedTab, sesi, thumbnail), TabSwitcherScreen, TabGroups.kt (GroupStrip)
│               │   │   ├── adblock/              # FilterFetcher, FilterUpdateCoordinator, AdblockStatusStore,
│               │   │   │                         # AdblockSettingsScreen, FilterListsScreen
│               │   │   ├── bookmarks/            # Bookmarks.kt (BookmarksStore, BookmarksScreen, editor, pemilih folder), ReadingList.kt
│               │   │   ├── history/              # HistoryStore, HistoryScreen, ClearDataScreen
│               │   │   ├── downloads/            # DownloadGateway, DownloadsStore, DownloadsScreen
│               │   │   ├── settings/             # SettingsStore, SettingsScreen, SiteSettingsScreen, pemilih
│               │   │   ├── net/                  # SecureDns.kt: DohClient, SecureDnsProxy, SecureDns (ADR-22)
│               │   │   ├── onboarding/           # WelcomeScreen
│               │   │   └── ui/                   # Theme (token DESIGN.md), Navigator, Sheet, SettingsList, SiteIconView, Motion
│               │   ├── assets/js/                # generic_hide.js; readability/ (Mozilla Readability 0.6.0 + LICENSE.md, minggu 16)
│               │   └── res/                      # drawable (ikon Material Symbols vektor yang dipakai saja), font/, values/ (en, sumber), values-in/ (Indonesia, kode lama Android) dan 11 values-* lain menurut tool/locales.json (values-es = es-419, values-pt = pt-BR), xml/ (locales_config, capture_paths)
│               ├── test/                         # JUnit: Store dengan Core palsu
│               └── androidTest/                  # instrumented: bridge, halaman fixture adblock (G2), incognito, 30 tab (G3), grup tab,
│                                                 # page actions, unduhan, site settings, mode baca/data situs/offline, FixtureServer
├── apps/ios/                         # Fase 8 (ADR-24, ADR-30): spike minggu 22, browser minggu 23–24, layar data 25–26 A,
│   │                                 # fitur halaman 25–26 B, tab dan sistem 25–26 C
│   ├── project.yml                   # xcodegen; CTBrowser.xcodeproj dan CTBrowser/Info.plist dibangkitkan, di-.gitignore
│   ├── CtCore/include/               # ct_core.h (C ABI) + module.modulemap (modul Swift CtCoreFFI)
│   ├── Frameworks/                   # ct_core.xcframework dari tool/build_apple.sh (di-.gitignore)
│   ├── strings/values*/              # teks khusus iOS (strings.xml) dan teks izin (infoplist.xml) per bahasa, dibaca tool/make_ios_strings.py
│   ├── CTBrowser/
│   │   ├── App/                      # AppDelegate, SceneDelegate (tautan masuk, quick action), AppNavigationController (akar:
│   │   │                             # browser + layar didorong), AppLink (http(s) dan ctbrowser://, app lain, browser default),
│   │   │                             # QuickActions (menu ikon app)
│   │   ├── Core/                     # CtCore (C ABI → Swift), Core (buka core sekali)
│   │   ├── Adblock/                  # AdblockService, FilterUpdater, ContentRules (WKContentRuleList), Cosmetics, Shield
│   │   ├── Tabs/                     # Tab, TabGroup, TabStore (logika tab murni, grup, tab yang baru ditutup), Thumbnails
│   │   ├── Browser/                  # Browser (tab + web view tanpa layar), TabWebViews (WKWebView per tab, PageWebView dengan
│   │   │                             # Search di menu teks), BrowserViewController, PageActions (menu tekan lama),
│   │   │                             # Reader (Readability), PermissionBroker (kamera, mikrofon), VoiceSearch (Speech),
│   │   │                             # QrScanner (VisionKit), IncognitoLock (LocalAuthentication)
│   │   ├── Net/                      # Secure DNS: DnsMessage, DohClient (Resolver), SecureDnsProxy (CONNECT di 127.0.0.1),
│   │   │                             # SecureDns (ProxyConfiguration WebKit + URLSession app); Certificates (info halaman)
│   │   ├── Downloads/                # DownloadManager (WKDownload → Documents/Downloads, terlihat di Files)
│   │   ├── Screens/                  # Settings, Ad blocking + Filter lists, Site settings, Bookmarks + Reading list,
│   │   │                             # History + Clear browsing data, Downloads, About (lisensi, penulis list, diagnostik),
│   │   │                             # Page info, Reader (layar baca tanpa JavaScript), Recent tabs, Welcome (first run)
│   │   ├── UI/                       # Theme, Strings (L, LP), ListScreen, ChoiceSheet, AppSettings, Screens (rute), TopBar,
│   │   │                             # ShieldCounterView, ShieldPanel, SuggestionsView, NewTabView, StatusPageView (halaman status) dengan BlockedPageView
│   │   │                             # dan PageErrorView (PageError, PageProblem), TabSwitcherView, GroupSheet, GroupStrip,
│   │   │                             # BarSwipe (usap bar), VoiceSheet
│   │   ├── Assets.xcassets/          # AppIcon (terang, gelap, tinted) dari tool/make_icons.py --ios
│   │   ├── Strings/                  # teks app: strings-keys.txt (nama) dan strings-<tag>.txt (satu baris per nama, 13 bahasa), dari tool/make_ios_strings.py
│   │   ├── InfoPlist.xcstrings       # teks izin kamera, mikrofon, lokasi, simpan foto, pengenal suara, Face ID (13 bahasa, dari apps/ios/strings/*/infoplist.xml)
│   │   └── licenses.json             # About › Open source licences, dari tool/make_licenses.py --ios
│   ├── CTBrowserTests/               # XCTest di simulator dengan LocalServer (http, https dengan Fixtures/localhost.p12, Basic
│   │                                 # auth) dan FakeResolver: jembatan, aturan, kosmetik, tab, incognito, pop-up, halaman
│   │                                 # diblokir, perisai, bar, pengalih, sesi, teks, layar data, unduhan, fitur halaman,
│   │                                 # Secure DNS, grup tab, tautan masuk, kunci incognito, shortcut keyboard, layar sambutan;
│   │                                 # MeasureTests hanya dengan TEST_RUNNER_BI_MEASURE=1 (internet)
│   ├── CTBrowserUITests/             # XCUITest: menu tekan lama dan menu teks lewat sentuhan nyata
│   └── CTBrowserWidget/              # extension WidgetKit: widget pencarian (layar utama dan layar kunci) yang membuka
│                                     # ctbrowser://; ikon Mark dari tool/make_icons.py --ios, teks dari make_ios_strings.py
├── apps/desktop/                    # Tauri 2: macOS, Windows, Linux (ADR-31), Fase 9
└── tool/
    ├── check.sh                      # CI lokal: rust, rust-device (tes core di emulator, SQLite bundled), android (unit, lint, anggaran ukuran), android-device (emulator), ios (XCTest di simulator), docs (07 §8)
    ├── build_apple.sh                # ct_core.xcframework (ios-arm64 + simulator) dari rust/, debug atau release
    ├── check_l10n.py                 # kunci, placeholder dan kategori plural values-*/strings.xml; bahasa sama di semua konfigurasi
    ├── locales.json                  # 13 bahasa UI: tag BCP 47, folder values-*, kategori plural CLDR
    ├── check_listing.py              # listing Play: batas karakter, jumlah butir sama per bahasa, kata terlarang
    ├── play.py                       # Play Developer API: check, listing 13 bahasa, bundle ke track (dry run tanpa --commit)
    ├── build_release.sh              # build APK/AAB release + laporan ukuran
    ├── size_report.py                # rincian ukuran per ABI (libct_core, dex, resource, font)
    ├── make_catalog.py               # rust/assets/catalog.json dari assets.json uBO (ADR-15)
    ├── make_starter.py               # rust/assets/starter.txt
    ├── make_licenses.py              # licenses.json Android (assets) dan iOS (--ios) untuk Settings → About
    ├── make_resources.mjs            # rust/assets/resources.json (ADR-18)
    ├── make_icons.py                 # ikon launcher Android, ikon app dan ikon widget iOS (--ios)
    ├── make_ios_strings.py           # iOS: Strings/strings-*.txt app, Localizable.xcstrings widget dan InfoPlist.xcstrings dari strings.xml Android + apps/ios/strings
    ├── make_engine_icons.py          # logo mesin pencari dari engines/*.svg: drawable Android, EngineMarks.swift, engines.ts (butuh fonttools)
    ├── make_widget_font.py           # atkinson_widget.ttf: hanya huruf yang dipakai widget iOS (butuh fonttools)
    ├── bench/                        # extract_urls.py, ad_urls.tsv (korpus benchmark), phone.py (anggaran 09 §8 di ponsel, build dev)
    └── fixtures/                     # halaman HTML uji
```

---

## 5. Alur utama

### 5.1 Startup (cold start)

```mermaid
sequenceDiagram
  participant A as CtApp (Application)
  participant C as Core (JNI)
  participant R as api::init
  participant UI as BrowserActivity
  participant E as AdblockService
  A->>C: System.loadLibrary("ct_core")
  A->>R: initCore(config JSON) [sync, < 15 ms]
  R->>R: buka ct.db (WAL), migrasi bila perlu
  UI->>UI: onCreate → setContentView → frame pertama (tab terakhir dari sesi)
  UI->>E: loadEngine() di CoreExecutor
  E->>E: baca engine.dat → Engine::deserialize → ArcSwap::store
  E-->>UI: EngineStatus::Ready(rules) lewat main Handler → shield aktif
  Note over UI,E: Sampai Ready, request diperiksa terhadap engine kosong<br/>(tidak diblokir). Halaman tab terakhir dimuat setelah Ready<br/>atau 300 ms, mana yang lebih dulu.
```

Halaman pertama sengaja ditahan maksimal 300 ms menunggu engine supaya iklan di halaman pertama ikut terblokir; lewat batas itu halaman dimuat tanpa menunggu (09 §8.1).

### 5.2 Pertama kali dibuka (belum ada filter)

```mermaid
sequenceDiagram
  participant UI as FilterUpdateCoordinator (Kotlin)
  participant F as FilterFetcher (HttpURLConnection)
  participant R as api::filters (Rust)
  UI->>R: plan_update() → daftar list + header kondisional
  R-->>UI: list preset + regional (09 §3.2) tanpa ETag
  par per list (maks 3)
    UI->>F: GET url (gzip)
    F-->>UI: bytes, ETag, Last-Modified
    UI->>R: apply_list(id, bytes, etag) [CoreExecutor]
    R->>R: validasi (header, ukuran, rasio aturan) → simpan lists/<id>.txt
    opt list uBO dengan !#include
      R-->>UI: NeedsIncludes [urls]
      UI->>F: GET tiap sub-file
      UI->>R: apply_include(id, url, bytes)
    end
  end
  UI->>R: rebuild_engine() [CoreExecutor]
  R->>R: FilterSet::add_filter_list × n (+ exceptions.txt terakhir) → Engine → serialize → engine.dat (atomik)
  R->>R: ArcSwap::store(engine baru)
  R-->>UI: EngineStatus::Ready { rules, built_ms }
```

Sementara list pertama diunduh, engine bawaan kecil dipakai: `rust/assets/starter.txt` (disematkan dengan `include_str!`, 124 domain jaringan iklan/pelacak besar, 3,6 KB) supaya browsing pertama tidak telanjang (09 §3.6).

### 5.3 Pemeriksaan request (hot path)

```mermaid
sequenceDiagram
  participant WV as WebView (thread IO Chromium)
  participant K as FastInterceptor.kt
  participant J as Rust JNI (platform/android/hot.rs)
  WV->>K: shouldInterceptRequest(view, request)
  K->>J: CtCore.check(url, pageUrl, isMainFrame, accept, tabId) — JNI, thread yang sama
  J-->>K: null izinkan / "" blokir / data URL redirect
  K-->>WV: null / request gagal (bingkai: respons kosong) / respons redirect
  Note over K: Penghitung blokir per tab tetap di Rust.<br/>TopBar membaca tab_stats(tabId) tab aktif tiap 500 ms selama halaman dimuat,<br/>dan paling sering tiap 500 ms saat ada yang diblokir sesudahnya.
```

Satu-satunya jalur di Android. Jalur lewat UI thread (tahap 1 ADR-05 di era Flutter) tidak ada lagi.

### 5.4 Cosmetic filtering per navigasi

```mermaid
sequenceDiagram
  participant N as Navigasi (loadUrl / shouldOverrideUrlLoading)
  participant H as HostScripts.kt
  participant R as Rust (JNI)
  participant WV as WebView
  N->>H: beforeNavigate(view, url)
  H->>R: hostScript(url) [sync]
  R-->>H: sumber JS (CSS host + scriptlet) atau null
  H->>WV: WebViewCompat.addDocumentStartJavaScript(script, {origin})
  WV->>WV: dokumen mulai → script host jalan sebelum script halaman
  WV->>WV: generic_hide.js kumpulkan class/id (debounce 120 ms)
  WV->>H: pesan ctGeneric (WebMessageListener)
  H->>R: hidden_selectors(url, classes, ids) [CoreExecutor]
  R-->>WV: CSS tambahan (evaluateJavascript)
```

Redirect server ke origin baru tiba tanpa script host (script yang ditambahkan saat navigasi berjalan tidak sampai ke dokumen itu). Satu script cadangan untuk semua origin, didaftarkan paling akhir, meminta payload lewat `@JavascriptInterface` `__ctNative.cosmetic(url)` (sinkron, hanya baca) bila tidak ada script host yang jalan (06 §8.3, 07 §4.1).

Sumber skrip host juga membawa filter prosedural (`var R=[…]` + `procedural.js`, 09 §3.5). User script dari Skrip saya punya jalurnya sendiri: Android mendaftarkannya sekali per WebView tab biasa untuk semua origin (`scripts.allEnabled`), iOS dan desktop per navigasi (`scripts.forUrl`). Tiap skrip membawa penjaga alamat dari core, dan incognito tidak pernah mendapatkannya (09 §3.7).

### 5.5 Kunjungan halaman → history

`onPageFinished` tab normal tanpa error frame utama → `HistoryStore.recordVisit(url, title, transition)` → `api::history::record_visit` (di `CoreExecutor`, batched: Rust menulis dalam satu transaksi per 1 detik). Tab incognito tidak memanggilnya; Rust juga menolak tulis bila `incognito = true` (pertahanan ganda, 07 §3).

---

## 6. Pola dependency injection

### 6.1 Kotlin

Tanpa framework DI (Hilt/Dagger/Koin menambah ukuran dan waktu build untuk grafik yang kecil). `CtApp` membangun `AppGraph` sekali di `onCreate`; layar mengambil yang dibutuhkan dari `(application as CtApp).graph`.

| Isi `AppGraph` | Scope | Contoh |
|---|---|---|
| Adapter platform | Satu per proses | `FilterFetcher`, `DownloadGateway`, `ThumbnailStore`, `DeviceInfo` |
| `Core` + `CoreExecutor` | Satu per proses | Pembungkus JNI |
| Store global | Satu per proses | `TabStore`, `SettingsStore`, `AdblockStatusStore` |
| Store layar | Dibuat saat layar dibuka, dibuang saat ditutup | `BookmarksStore`, `HistoryStore`, `DownloadsStore` |

Store menerima interface (`BookmarkSource`, `HistorySource`) yang di app diisi `Core` dan di tes diisi implementasi palsu.

### 6.2 Rust

Tanpa framework DI. `api::init::init_core` membangun `AppContext` satu kali dan menyimpannya di `static CTX: OnceLock<AppContext>`.

```rust
pub struct AppContext {
    pub adblock: AdblockService,     // memegang ArcSwap<Engine>
    pub filters: FilterService,      // Arc<dyn FilterStore>
    pub history: HistoryService,     // Arc<dyn HistoryRepo>
    pub bookmarks: BookmarkService,
    pub omnibox: OmniboxService,     // butuh HistoryRepo + BookmarkRepo
    pub downloads: DownloadService,
    pub settings: SettingsService,
}
```

Service menerima trait object (`Arc<dyn HistoryRepo>`) sehingga tes memakai repo in-memory (`rusqlite` `:memory:`).

---

## 7. Bridge Kotlin ↔ Rust (ADR-25)

### 7.1 Bentuk

| Jenis fungsi | Pintu | Contoh |
|---|---|---|
| Hot path dan pembacaan yang dipakai saat menggambar | Fungsi JNI bertipe di `platform/android/hot.rs`; argumen dan hasil `String`/`Int`/`Long`/`Boolean` | `check`, `hostScript`, `cosmeticJson`, `resetTab`, `tabStats`, `displayUrl`, `classifyInput`, `isBookmarked`, `isSiteEnabled`, `applyList`/`applyInclude` (body filter dalam `byte[]`), `sitePermission` (minggu 14), plus `initCore` (03 §10.2) |
| Lainnya | Satu fungsi JNI `call(method: String, argsJson: String): String` di `platform/android/hot.rs` yang meneruskan ke `platform/dispatch.rs`; argumen dan hasil JSON (serde), error sebagai `{"err": {...}}` | `history.list`, `bookmarks.add`, `filters.planUpdate` |

Kotlin: `object CtCore` berisi deklarasi `external`; `Core` (kelas biasa) membungkusnya dengan fungsi bertipe yang men-decode JSON ke data class Kotlin (`org.json` bawaan Android, tanpa pustaka JSON tambahan) dan menjalankannya di `CoreExecutor`. Daftar method dispatcher = fungsi `api::*` di 03 §6, nama `modul.fungsiCamelCase`.

### 7.2 Aturan

- Hanya `platform/android` yang tahu JNI. `api/` tetap fungsi Rust biasa yang dipakai juga oleh `rust/tests` dan, di Fase 8, oleh C ABI untuk Swift.
- Setiap fungsi JNI dibungkus `catch_unwind`; panic → hot path `Allow`/null, dispatcher `{"err":{"kind":"Panic"}}`, dicatat ke `logs/panic.log`.
- Fungsi dispatcher tidak pernah dipanggil dari UI thread (`CoreExecutor` menegakkannya dengan `check(Looper.myLooper() != Looper.getMainLooper())` di build dev).
- Versi kontrak: `app::API_VERSION` dikembalikan `initCore`; `Core` membandingkannya dengan konstanta Kotlin dan gagal keras di build dev bila berbeda.
- Tes kontrak `rust/tests/dispatch.rs`: setiap method di daftar 03 §6 punya kasus sukses dan error lewat `dispatch::call` (tanpa JVM).

### 7.3 Build Rust untuk Android

Task Gradle `buildRustRelease`/`buildRustDebug` di `apps/android/app/build.gradle.kts` menjalankan `cargo ndk -t arm64-v8a -t armeabi-v7a -t x86_64 --platform 24 -o build/rustJniLibs/<debug|release> build [--release]` sebelum `merge*JniLibFolders`; source set `debug` dan `release` masing-masing menunjuk foldernya sendiri. Dulu keduanya menulis ke `src/main/jniLibs`: satu perintah Gradle yang membangun keduanya (tes + lint + release, seperti `tool/check.sh android`) bisa mengemas library debug 13 MB ke APK release (terukur 4 Desember 2026: 4301 KB alih-alih 2803 KB). Pakai `--release`, bukan `--profile release`: dengan `--profile`, cargo-ndk 4.1.2 menyalin library debug lama (terukur di spike). Profil `release` dari `rust/Cargo.toml` (ADR-11, ADR-14); build debug memakai `[profile.dev]` dengan `debug = false` dan `strip = "debuginfo"` supaya `.so` debug kecil (± 14 MB → di emulator). Tanpa codegen: tidak ada file binding yang dibangkitkan.

---

## 8. Lingkungan dan konfigurasi

| Hal | Dev | Staging | Prod |
|---|---|---|---|
| Flavor Android | `dev` (`.dev` suffix id, label "CT Dev") | belum ada flavor `staging` | `prod` |
| Filter list | URL asli (tes instrumented memakai `FixtureServer` lokal) | URL asli | URL asli |
| Pengukuran (`BuildConfig.MEASURE`, `core/Bench.kt`, log `CT_BENCH`) | aktif, dijalankan `tool/bench/phone.py` (09 §8) | — | mati; R8 membuang `Bench` |
| WebView debugging | aktif di build type debug (`BuildConfig.DEBUG`), di flavor mana pun | | mati di release |
| Log Rust | `debug` ke logcat | `info` | `warn` |
| Log Kotlin | `Log.d` | `Log.i` | hanya `Log.w`/`Log.e`, tanpa URL |

Rahasia, semua di `apps/android/` (keputusan pemilik 4 Desember 2026), masing-masing di-`.gitignore` dan bermode 0600, tidak pernah dicetak di log atau chat: keystore upload Android `upload.jks` (dibuat 4 Desember 2026, RSA 4096, alias `upload`) dengan passwordnya di `key.properties` (`storeFile` relatif ke `apps/android/`); kunci service account Play Developer API `play-service-account.json` (akun `bishare-play-upload`, dipakai bersama app pemilik lain) untuk `tool/play.py`. Karena ada di dalam folder repo, file ini ikut bila folder disalin atau diarsipkan utuh; jangan `git add -f`. Flavor `prod` release ditandatangani upload key; flavor `dev` selalu kunci debug, supaya app dev di ponsel uji tetap bisa diperbarui.

---

## 9. Skalabilitas dan biaya

Tidak ada backend di MVP, jadi biaya server nol. Biaya yang ada:

| Pos | Biaya | Asumsi |
|---|---|---|
| Google Play Developer | USD 25 sekali | Akun Billion Group sudah ada atau dibuat Fase 6 |
| Apple Developer | USD 99/tahun | Mulai Fase 8 |
| Cloudflare Workers `ctbrowser-site` (`ctbrowser.com`) | 0 | Situs Next.js statis di `web/ctbrowser`: landing, kebijakan privasi, ketentuan (en, id); hanya aset statis, request ke aset statis gratis tanpa batas (dibaca 7 Desember 2026, docs/decisions/2026-12-07-situs-ctbrowser.md) |
| Domain `ctbrowser.com` | dibeli pemilik (7 Desember 2026), biaya di akun pemilik | Kebijakan privasi sekarang, landing page nanti, di proyek Pages yang sama |
| Unduhan filter list | 0 bagi kita | Ditanggung penyedia list (easylist.to, GitHub). Risiko: penyedia memblokir user agent atau membatasi; mitigasi mirror (08 §8) |
| Mirror filter (opsional) | ± 0 sampai 100k pengguna | Asumsi: 3 list × 1,5 MB gzip × 1 unduhan/4 hari × 100k pengguna ≈ 3,4 TB/bulan; egress R2 gratis, Workers request ≈ 0,75 juta/bulan (masih gratis/dalam paket $5). Harga dicek ulang sebelum B3 dimulai |

Skala di sisi klien: jumlah tab dan memori (09 §2.3), ukuran DB history (02 §12).

---

## 10. Observabilitas

| Sinyal | Mekanisme | Catatan |
|---|---|---|
| Crash dan ANR | Android vitals di Play Console (tanpa SDK di app, ADR-27) | Angka G6 dan G7 diambil dari sini |
| Panic Rust | `catch_unwind` di pintu JNI → `logs/panic.log` (tanpa URL lengkap) | `panic = "unwind"` di release (ADR-11) supaya bisa ditangkap |
| Statistik adblock | Lokal di SQLite (`stats_daily`) | Ditampilkan ke pengguna; tidak dikirim |
| Performa | `tool/bench` (Rust), `adb shell dumpsys gfxinfo <pkg>` + `FrameMetrics` di build dev, `am start -W` | Dijalankan sebelum tiap rilis, hasil dicatat di `docs/decisions/` |
| Log | `log` crate → `android_logger`; Kotlin `android.util.Log` | Tidak ada URL lengkap di log prod (07 §6) |

---

## 11. Architecture Decision Records

### ADR-01 · WebView sistem lewat flutter_inappwebview
- Tanggal: 3 November 2026 · Status: diterima; bagian `flutter_inappwebview` digantikan ADR-24 (WebView platform dipakai langsung). WebView sistem, bukan engine sendiri, tetap berlaku
- Konteks: target ukuran 10–15 MB per ABI. GeckoView menambah ± 50 MB, Chromium sendiri ± 80 MB+.
- Keputusan: render dengan WebView sistem melalui `flutter_inappwebview` 6.1.5, yang mendukung `shouldInterceptRequest` (Android), `contentBlockers`/user script (iOS/macOS), dan WebView2 (Windows).
- Konsekuensi: kemampuan dan perilaku mengikuti versi WebView di perangkat; tidak bisa menambal engine render; isolasi cookie Android terbatas (ADR-13). Fitur yang tidak didukung plugin diselesaikan dengan fork tipis (ADR-05), bukan mengganti plugin.

### ADR-02 · Logika inti di Rust lewat flutter_rust_bridge
- Tanggal: 3 November 2026 · Status: diterima; bagian `flutter_rust_bridge` dan Cargokit digantikan ADR-25. Logika inti di Rust tetap berlaku
- Konteks: adblock-rust adalah engine pemblokir paling matang yang bisa dibawa (dipakai Brave), dan logika yang sama ingin dipakai di empat platform.
- Keputusan: crate `ct_core` dengan FRB 2.13.0 (dikunci `=2.13.0`), backend build Cargokit (default template). Native Assets dievaluasi ulang saat FRB menjadikannya default.
- Konsekuensi: build butuh toolchain Rust + NDK; `.so` menambah ± 2–3 MB per ABI (estimasi, diukur Fase 0). Codegen wajib dijalankan setelah perubahan `api/`.

### ADR-03 · SQLite dikelola Rust
- Tanggal: 3 November 2026 · Status: diterima
- Konteks: bookmark, history, statistik, dan saran omnibox dibaca oleh logika Rust (omnibox ranking). Dua lapis akses DB (Dart + Rust) berarti dua skema dan dua migrasi.
- Keputusan: `rusqlite` dengan `bundled` di Android/Windows, SQLite sistem di iOS/macOS. Satu file `ct.db`, mode WAL.
- Konsekuensi: + ± 0,9 MB per ABI di Android (estimasi). `drift` dan `sqflite` tidak dipakai.

### ADR-04 · Engine adblock dibagi antar thread dan diserialisasi
- Tanggal: 3 November 2026 · Status: diterima; `Engine: Send + Sync` terverifikasi 3 November 2026 (`rust/tests/engine_sync.rs`)
- Konteks: fitur default `single-thread` membuat `Engine` tidak `Sync`. Request datang dari thread WebView, rebuild terjadi di thread lain.
- Keputusan: `adblock` dengan `default-features = false` + `full-regex-handling`. Sejak 5 Desember 2026 tanpa `embedded-domain-resolver`: domain untuk aturan pihak ketiga datang dari `domain::psl` lewat `adblock::url_parser::set_domain_resolver` (09 §8.4). Engine disimpan di `ArcSwap<Engine>`; pembaca memanggil `load()` tanpa lock, rebuild membangun engine baru lalu `store()`. Engine diserialisasi ke `engine.dat` setelah build dan dimuat dengan `Engine::deserialize` saat startup.
- Konsekuensi: format `engine.dat` terikat versi crate; saat versi `adblock` naik, file lama ditolak dan dibangun ulang dari `lists/*.txt` (04 §3.4). Fase 0 memverifikasi `Engine: Send + Sync` dengan `static_assertions`.

### ADR-05 · Jalur pemeriksaan request Android
- Tanggal: 3 November 2026 · Status: digantikan ADR-24 (dengan UI native hanya ada jalur JNI langsung, 01 §5.3; fork plugin tidak diperlukan lagi)
- Konteks: `flutter_inappwebview` meneruskan `shouldInterceptRequest` ke Dart lewat MethodChannel dan menunggu jawaban. Setiap request membayar lompatan ke UI isolate; saat UI sibuk (animasi tab), pemuatan halaman bisa tertahan.
- Keputusan: Tahap 1 (MVP, Fase 2): jalur Dart dengan `check_request` Rust `#[frb(sync)]`. Tahap 2 (Fase 5, bila gate 08 §5 G5 gagal: p95 > 3 ms per request atau ada frame jank > 5% saat memuat halaman berat): fork tipis `flutter_inappwebview_android` lewat `dependency_overrides` yang memanggil hook statis `BiRequestHook` sebelum jalur Dart; hook memanggil Rust lewat JNI (`platform/android.rs`), engine yang sama.
- Konsekuensi: Tahap 2 menambah beban merge fork saat plugin naik versi (patch ± 40 baris, dicatat di `docs/decisions/`).
- Pembaruan 3 November 2026: fork sudah dibuat di Fase 2 karena alasan lain. `flutter_inappwebview_android` 1.1.3 memakai `proguard-android.txt` yang ditolak AGP 9.1, sehingga build release gagal. Fork tipis ada di `third_party/flutter_inappwebview_android` (patch tercatat di `third_party/flutter_inappwebview_android/BI_PATCHES.md`), dipasang lewat `dependency_overrides`.

### ADR-06 · Cosmetic filtering dengan user script dan handler JS
- Tanggal: 3 November 2026 · Status: diterima; mekanisme Android sejak Fase 2 dan dalam UI native: script per host lewat `WebViewCompat.addDocumentStartJavaScript` tanpa round-trip, selector generik lewat `WebViewCompat.addWebMessageListener` (01 §5.4)
- Keputusan: satu `UserScript` di `DOCUMENT_START` (semua frame utama) yang meminta CSS spesifik host dari Rust lewat `callHandler`, menyisipkan `<style>`, menjalankan scriptlet, lalu mengirim class/id baru (debounce 120 ms, maksimal 500 per batch) untuk selector generik.
- Konsekuensi: ada jeda satu round-trip sebelum CSS spesifik terpasang (estimasi 2–8 ms); elemen bisa berkedip sesaat di halaman yang sangat cepat. Diterima di MVP.

### ADR-07 · Transport HTTP di Dart
- Tanggal: 3 November 2026 · Status: digantikan ADR-26
- Konteks: `reqwest`/`ureq` + `rustls` menambah 1,5–3 MB per ABI. Dart VM sudah membawa `HttpClient` + TLS.
- Keputusan: Rust memutuskan apa yang diunduh dan kapan (`plan_update`), memvalidasi, dan menyimpan; Dart hanya melakukan GET kondisional dan menyerahkan bytes.
- Konsekuensi: update filter hanya berjalan saat app hidup (Android `WorkManager` tidak dipakai di MVP).

### ADR-08 · Batas tab hidup dan pembekuan tab
- Tanggal: 3 November 2026 · Status: diterima
- Keputusan: maksimal WebView hidup = 3 (RAM ≤ 3 GB), 5 (≤ 6 GB), 8 (lainnya). Tab lain dibekukan: WebView di-dispose, disimpan URL, judul, favicon, thumbnail, dan posisi scroll. Lihat 09 §2.3.
- Konsekuensi: kembali ke tab beku memuat ulang halaman (state form hilang). Tab yang sedang memutar media atau punya form terisi diprioritaskan tetap hidup.

### ADR-09 · Download memakai DownloadManager Android
- Tanggal: 3 November 2026 · Status: diterima; sejak ADR-24 `DownloadListener` WebView memanggil `DownloadGateway` Kotlin langsung, tanpa MethodChannel
- Keputusan: `onDownloadStartRequest` → `DownloadGateway` (MethodChannel) → `DownloadManager.enqueue` dengan cookie dan user agent halaman. Rust menyimpan catatan unduhan; status diambil dari `DownloadManager` saat layar unduhan dibuka.
- Konsekuensi: notifikasi, resume, dan unduhan latar ditangani sistem tanpa kode kita. Unduhan incognito tetap tercatat di folder Download sistem (diberi tahu ke pengguna, 09 §6.3).

### ADR-10 · Crash report opt-in dengan paket Dart murni
- Tanggal: 3 November 2026 · Status: digantikan ADR-27
- Keputusan: paket `sentry` (bukan `sentry_flutter`), hanya aktif setelah pengguna setuju di onboarding atau pengaturan.
- Konsekuensi: crash native (SIGSEGV di WebView atau Rust) tidak tertangkap; panic Rust tertangkap lewat FRB.

### ADR-11 · Profil build release
- Tanggal: 3 November 2026 · Status: diterima; bagian `opt-level` digantikan ADR-14; bagian Flutter (`--obfuscate`, `--split-per-abi`) digantikan ADR-24 (R8 untuk Kotlin, APK split per ABI lewat `splits.abi` Gradle)
- Keputusan: `[profile.release]` `opt-level = "z"`, `lto = "fat"`, `codegen-units = 1`, `strip = true`, `panic = "unwind"`. Flutter: `--obfuscate --split-debug-info`, APK `--split-per-abi`, AAB untuk Play.
- Alasan `panic = "unwind"`: panic ditangkap di pintu bridge (dulu FRB, sejak ADR-25 `catch_unwind` di fungsi JNI); `abort` menghemat ± 5–10% ukuran tapi panic menutup app.
- Konsekuensi: Fase 0 membandingkan `opt-level` `"z"` vs `"s"` (ukuran dan latensi `check_request`). Bila `"s"` lebih cepat > 25% dengan selisih ukuran < 300 KB, ADR baru menggantikan ini.

### ADR-12 · Tanpa monetisasi di MVP
- Tanggal: 3 November 2026 · Status: diterima
- Keputusan: tanpa iklan, tanpa IAP di MVP. Opsi pasca rilis (08 §8): kemitraan mesin pencari, CTBrowser Pro sekali beli (tema, sinkronisasi), donasi.

### ADR-13 · Incognito Android
- Tanggal: 3 November 2026 · Status: digantikan ADR-23
- Konteks: cookie Android WebView dibagi satu proses (`CookieManager` global). Isolasi penuh butuh `androidx.webkit` Multi-Profile (WebView 123+, fitur `MULTI_PROFILE`), yang belum diekspos `flutter_inappwebview` 6.1.5.
- Keputusan: MVP: tab incognito tidak menulis history, `cacheMode = LOAD_NO_CACHE`, `incognito: true` di plugin, cookie dan storage dibersihkan saat tab incognito terakhir ditutup, dan pengguna diberi tahu bahwa login di tab normal terlihat di incognito. Fase 3 mengevaluasi profile terpisah lewat fork ADR-05; bila berhasil, ADR baru menggantikan ini.

### ADR-14 · `opt-level = "s"` untuk ct_core
- Tanggal: 3 November 2026 · Status: diterima · Menggantikan: bagian `opt-level` ADR-11
- Konteks: spesifikasi awal meminta `opt-level = "z"`. Pengukuran Fase 0 di emulator arm64 (`docs/decisions/2026-11-03-fase0-baseline.md`): `"s"` dua kali lebih cepat di hot path (p50 `check_network_request` 4,5 vs 9,1 µs, build engine 98 vs 195 ms, CSS kosmetik 346 vs 586 µs) dengan ukuran `libct_core.so` gzip hampir sama (1,872 vs 1,877 MB; mentah 4,42 vs 4,02 MB). Varian hybrid (`"z"` + `opt-level = 3` hanya untuk `adblock`, `regex-automata`, `memchr`) lebih lambat dari `"s"` dan +36 KB gzip.
- Keputusan: `[profile.release]` `opt-level = "s"`; sisa ADR-11 tetap (LTO fat, `codegen-units = 1`, strip, `panic = "unwind"`).
- Konsekuensi: + ± 0,4 MB ukuran mentah `libct_core.so` (sejak 5 Desember 2026 library tidak diekstrak lagi, tapi disimpan mentah di APK; 09 §8.4), ukuran unduhan tidak berubah. Syarat ADR-11 ("`"s"` lebih cepat > 25%, selisih < 300 KB") terpenuhi untuk ukuran terkompresi, yang menentukan unduhan.

### ADR-15 · Katalog filter list global, dua preset, scriptlet dimajukan
- Tanggal: 3 November 2026 · Status: diterima
- Konteks: pemilik menetapkan CTBrowser untuk pasar global, memblokir semaksimal mungkin, dan hanya memakai list open source. Pengukuran Fase 0: semua list uBO yang relevan + URLhaus + phishing = `engine.dat` 37,9 MB dan RSS ± 77 MB di host. URLhaus sendiri 14,7 MB / 30 MB, padahal fungsinya sudah ditutup Safe Browsing WebView.
- Keputusan: katalog dan URL mengikuti `assets.json` uBlock Origin (09 §3.2). Preset **Standar** (RAM ≤ 4 GB) dan **Maksimal** (RAM > 4 GB, termasuk semua list gangguan), list regional otomatis menurut bahasa sistem, grup Keamanan (URLhaus, phishing) opt-in. `FilterService` me-resolve `!#include`. Redirect resource dan scriptlet dimajukan dari Fase 5 ke Fase 2, karena list uBO bergantung padanya untuk situs anti-adblock. `starter.txt` diturunkan dari EasyList/EasyPrivacy dengan atribusi (09 §3.6).
- Konsekuensi: RSS engine 12–22 MB (dalam anggaran 25 MB), `engine.dat` 11–20 MB di disk, unduhan first run 2,7–5,2 MB. List gangguan bisa merusak situs; ditangani sakelar per situs dan "Site broken?" (09 §3.7). Syarat pemakaian Peter Lowe's list diperiksa sebelum rilis (07 §11).

### ADR-16 · Target latensi adblock untuk perangkat fisik kelas bawah
- Tanggal: 3 November 2026 · Status: diterima · Menggantikan: target p99 ≤ 50 µs di 09 §8.2 dan gate G0
- Konteks: di Redmi Note 8 (Snapdragon 665, Android 11), `check_network_request` dengan `"s"` mencapai p50 30–36 µs dan p99 72–90 µs pada korpus beranda; URL iklan p99 40–42 µs. Parsing URL (`Request::new`) hanya 6 µs, sisanya matching di dalam `adblock`. `opt-level = 3` hanya 11% lebih cepat dengan + 385 KB gzip; profil hybrid tidak lebih cepat dari `"s"`. Angka 50 µs ditulis sebelum ada pengukuran.
- Keputusan: target di kelas Snapdragon 665: p50 ≤ 50 µs, p99 ≤ 150 µs. Alasan batas: anggaran end-to-end per request 3 ms (G5); 150 µs = 5% darinya, dan halaman dengan 200 subresource menambah ± 7 ms CPU yang tersebar di thread IO WebView, sejajar dengan jaringan.
- Konsekuensi: tidak ada perubahan kode. Cache keputusan per `(url, source host)` (LRU) dicatat sebagai optimasi Fase 5 bila G5 menunjukkan matching ikut menentukan.

### ADR-17 · Renderer Skia di Android
- Tanggal: 3 November 2026 · Status: gugur 4 Desember 2026 bersama kode Flutter (ADR-24)
- Konteks: di Redmi Note 8 (Adreno 610, driver 2020), Impeller mencoba Vulkan, jatuh ke GLES, dan frame pertama scaffold tampil 1.853–2.472 ms setelah proses dimulai (`am start -W`). `RustLib.init` hanya 6 ms. Dengan Impeller dimatikan (Skia), hasilnya 379–463 ms. Flutter 3.47.7 menandai opt-out ini deprecated dan akan menghapusnya.
- Keputusan: `io.flutter.embedding.android.EnableImpeller = false` di `AndroidManifest.xml`; Flutter dikunci di 3.47.x. Setiap kandidat upgrade diukur di Redmi Note 8: Impeller boleh dipakai bila cold start ≤ 1,2× Skia. Laporan bug ke `flutter/flutter` dengan angka ini dikirim setelah pemilik setuju.
- Konsekuensi: risiko bila opt-out dihapus Flutter (skenario itu dikeluarkan dari 08 §7 sejak ADR-24, karena Flutter dihapus di minggu 13).

### ADR-18 · Resource uBO dirakit dari rilis uBlock Origin
- Tanggal: 3 November 2026 · Status: diterima
- Konteks: `resources.json` Brave hanya berisi 17 resource khusus Brave; scriptlet dan redirect uBO tidak ada. Perakit bawaan `adblock` (`resource-assembler`) hanya memahami format `scriptlets.js` uBO lama.
- Keputusan: `tool/make_resources.mjs` mengimpor modul scriptlet uBO dari tarball rilis yang di-pin (1.75.2) dan menulis `rust/assets/resources.json`: scriptlet yang dipanggil filter (`*.js`) sebagai `application/javascript`, fungsi pembantu (`*.fn`) sebagai `fn/javascript`, `requiresTrust` sebagai izin bit 1 yang hanya diberikan ke list `ublock-*`; redirect dari `web_accessible_resources`. Resource dipasang di setiap engine lewat `AdblockService::install`.
- Konsekuensi: 198 resource. Sumber scriptlet diminifikasi dengan terser (nama fungsi/kelas tingkat atas tetap) dan disimpan sebagai teks polos, bukan base64; `resources.rs` meng-encode saat dimuat: 271 KB mentah, ± 65 KB gzip di `.so` (sebelumnya 469 KB / 104 KB). Scriptlet yang uBO jalankan di isolated world berjalan di main world di sini. Diperbarui saat uBO rilis dengan menjalankan ulang skrip (07 §10).

### ADR-19 · Pengaturan lengkap dan posisi address bar
- Tanggal: 3 November 2026 · Status: diterima
- Konteks: pemilik meminta pengaturan selengkap browser utama (contoh: Brave), termasuk address bar di atas atau di bawah.
- Keputusan: struktur Pengaturan di 10 §5. Address bar bisa di atas atau di bawah. Rencana awal (bar bawah sebagai default dengan baris aksi terpisah di bawah) diganti pemilik 3 November 2026: satu baris di atas sebagai default, mengikuti contoh Chrome (DESIGN.md §5); pilihan bawah tetap ada di Settings → Appearance. Pengaturan dibangun bersama fitur yang dikendalikannya (08 §4), bukan sebagai kerangka kosong lebih dulu.
- Konsekuensi: `Settings` (03 §6.8) bertambah field per fase lewat migrasi nilai default; tidak ada sakelar yang tampil sebelum fiturnya bekerja.

### ADR-20 · Mesin pencari default tetap DuckDuckGo
- Tanggal: 3 November 2026 · Status: diterima (keputusan pemilik)
- Konteks: `duckduckgo.com` tidak bisa dihubungi dari jaringan uji di Indonesia (diblokir), sehingga pencarian dan saran default gagal di jaringan itu. Sempat diganti ke Brave Search; pemilik menolak karena Brave adalah pesaing langsung.
- Keputusan: default `duckduckgo`, juga sebagai fallback mesin tak dikenal. Penanganan jaringan yang memblokirnya: Secure DNS (ADR-22, Fase 4) dan halaman error yang menawarkan ganti mesin pencari. Pilihan lain: Google, Bing, Startpage, Ecosia, Brave Search.
- Konsekuensi: Secure DNS ada sejak minggu 14 (default mati, 03 §6.8). Di jaringan yang memblokir DuckDuckGo lewat DNS, halaman error menawarkan "Turn on Secure DNS" (Cloudflare, satu ketuk, 09 §10.4); pilihan ganti mesin pencari tetap ada di Settings.

### ADR-21 · Rendering WebView: texture layer, chrome tetap, pemeriksaan request native
- Tanggal: 3 November 2026 · Status: bagian texture layer dan hybrid composition gugur dengan ADR-24 (WebView langsung di hierarki View); chrome tetap saat menggulir dan pemeriksaan request native tetap berlaku
- Konteks: pemilik melaporkan gulir patah-patah di Redmi Note 8. Pengukuran `dumpsys gfxinfo` (gulir detik.com, 12 gesekan, 3 kali): awal 25,7% frame jank.
- Keputusan: `useHybridComposition: false` (texture layer) ditambah `offscreenPreRaster: true`; chrome tidak lagi bersembunyi saat menggulir (mengubah tinggi WebView tiap frame); rebuild WebView dipisah dari progress/statistik; pemeriksaan request lewat jalur native JNI (ADR-05 tahap 2, dimajukan dari Fase 5); plugin tidak lagi mengirim event gulir ke Dart (patch 3). Sheet tanpa bayangan besar, animasi 200/150 ms, ripple biasa.
- Hasil: 5,9–6,8% frame jank, p90 14–15 ms, GPU p50 9–10 ms. Hybrid composition dengan semua perbaikan lain: 57–70% (ditolak).
- Konsekuensi: animasi yang hanya digambar Flutter (sheet) tidak terukur oleh `gfxinfo`; diukur dengan logger `FrameTiming` di build dev (Fase 2, sisa pekerjaan).

### ADR-22 · Akses terbuka: Secure DNS dan anti-DPI lewat proxy lokal
- Tanggal: 3 November 2026 · Status: diterima, anti-DPI menunggu tinjauan hukum
- Konteks: CTBrowser untuk pasar global; banyak negara memblokir situs lewat DNS atau SNI (contoh terukur: DuckDuckGo di jaringan uji Indonesia). Pemilik ingin "seperti VPN tapi bukan VPN".
- Keputusan: proxy HTTP CONNECT lokal di Kotlin (`127.0.0.1`, hanya dari dalam app), dipasang ke WebView lewat `androidx.webkit.ProxyController`. Tahap 1 **Secure DNS**: nama di-resolve lewat DNS-over-HTTPS (resolver pilihan: Cloudflare, Quad9, Google, AdGuard, NextDNS kustom) memakai `HttpsURLConnection` bawaan Android. Tahap 2 **Anti-DPI**: ClientHello TLS dipecah ke beberapa segmen TCP agar pemblokir berbasis SNI tidak mengenali domain. Tanpa server kita, tanpa `VpnService`, tanpa membuka isi HTTPS.
- Konsekuensi: + 0 KB pustaka (API bawaan Android). Tidak menembus blokir berbasis IP. Tahap 2 hanya aktif setelah tinjauan hukum per pasar dan kebijakan Google Play (gate G-AKSES, 08 §5); disajikan sebagai fitur privasi dan keandalan koneksi, bukan "buka situs terblokir". Ancaman dan kontrol di 07 §12.

### ADR-23 · Incognito dengan profil WebView terpisah
- Tanggal: 3 November 2026 · Status: diterima · Menggantikan: ADR-13. Sejak ADR-24 `WebViewCompat.setProfile` dipanggil langsung setelah `WebView` dibuat dan sebelum dipakai; penanda user script dan patch fork #5 tidak diperlukan lagi
- Konteks: Fase 3 mengevaluasi Multi-Profile. WebView di Redmi Note 8 (156) mendukung `MULTI_PROFILE`; `androidx.webkit` 1.18 menyediakan `WebViewCompat.setProfile` dan `ProfileStore`. `setProfile` harus dipanggil sebelum WebView dipakai, sedangkan plugin langsung memakainya saat dibuat.
- Keputusan: tab incognito memakai profil `ct_incognito`. Dart menandainya lewat user script awal dengan grup `ct_profile`; fork plugin (patch #5 di `BI_PATCHES.md`) mengambil penanda itu dan memanggil `setProfile` tepat setelah WebView dibuat. Tab incognito terakhir ditutup → profil dikosongkan (cookie, storage, service worker, cache disk), lalu `ProfileStore.deleteProfile` pada start berikutnya (koreksi 19 Desember 2026: WebView menolak menghapus profil yang sudah dipakai di proses yang sama; 07 §3). Tanpa `MULTI_PROFILE`, menu tidak menawarkan incognito (tidak ada incognito setengah jadi). Tetap: tanpa history, tanpa sesi, `cacheEnabled: false`, `FLAG_SECURE`, tanpa saran jarak jauh.
- Konsekuensi: cookie, storage, dan cache incognito terpisah dari tab normal, jadi login di tab normal tidak terlihat di incognito dan sebaliknya. Satu profil untuk semua tab incognito yang terbuka bersamaan (sama seperti Chrome).

### ADR-24 · UI native per platform di atas Rust core
- Tanggal: 2 Desember 2026 · Status: diterima, dengan gate G-NATIVE (08 §5) · Menggantikan: bagian Flutter di ADR-01, ADR-02, ADR-05, ADR-11, ADR-17, ADR-21
- Konteks: pemilik melaporkan app tetap terasa lag di ponsel kelas atas (REDMI Note 17 Pro 5G, Android 16, layar 120 Hz) dan meminta ukuran lebih kecil. `dumpsys gfxinfo` build prod 2 Desember 2026 setelah pemakaian bebas (bukan uji gulir terkontrol): 2.441 frame, p50 15 ms, p90 28 ms, p99 48 ms (anggaran frame 120 Hz 8,3 ms), 8,15% frame janky (legacy), 873 frame "high input latency". APK arm64 release 2 Desember 2026 (minggu 8 selesai): 11,64 MB; terkompresi di dalam APK `libflutter.so` 5,48 MB, `libapp.so` (Dart) 2,67 MB, `libct_core.so` 2,30 MB, DEX 0,69 MB, sisanya resource, font, dan aset ± 0,5 MB. Di Flutter, WebView Android ditampilkan sebagai tekstur di dalam scene Flutter (texture layer, ADR-21) atau lewat hybrid composition (57–70% jank, ditolak); keduanya menambah lapisan komposisi di atas WebView. Framework UI Rust (Slint, egui, Iced, Makepad, Dioxus native) menggambar UI di satu permukaan sendiri dan juga butuh komposisi platform view untuk WebView; Tauri/Dioxus mobile membuat UI dari WebView sendiri. Fakta framework Rust ini dari pengetahuan per Juni 2026, belum diuji di proyek ini.
- Keputusan: UI ditulis native per platform di atas Rust core yang sama. Android: Kotlin dengan View platform (WebView langsung di hierarki View), `androidx.webkit` dan `androidx.recyclerview` saja; tanpa AppCompat, Material Components, Compose, Fragment, dan kotlinx.coroutines. Satu `Activity`, layar sebagai View yang ditukar oleh `Navigator` kecil, tema dari token DESIGN.md. iOS/macOS (Fase 8): Swift dengan UIKit/AppKit dan WKWebView. Windows (Fase 9): ditentukan dengan ADR baru di awal Fase 9; kandidat pertama Rust penuh dengan WebView2 (`webview2-com`), karena di Windows WebView2 berupa jendela anak dan tidak butuh komposisi tekstur.
- Gate: spike minggu 9 (G-NATIVE, 08 §5) mengukur APK arm64 dan frame gulir. Gagal → ADR ini ditolak, UI Flutter dilanjutkan dari kode yang masih ada.
- Konsekuensi: estimasi APK arm64 3,5–5 MB (tanpa `libflutter.so` dan `libapp.so`, DEX naik), belum diukur. UI ditulis ulang di Android (± 4 minggu, 08 §4) dan ditulis lagi di Swift untuk iOS/macOS; Rust core, skema DB, katalog filter, resource uBO, dan DESIGN.md dipakai ulang tanpa perubahan. Kode Flutter (`lib/`, `third_party/` fork, `rust_builder/`) dihapus setelah paritas di minggu 13.

### ADR-25 · Bridge Kotlin ↔ Rust: JNI bertipe untuk hot path, dispatcher JSON untuk sisanya
- Tanggal: 2 Desember 2026 · Status: diterima · Menggantikan: bagian `flutter_rust_bridge` di ADR-02
- Konteks: tanpa Flutter, FRB tidak berguna. Pilihan: (a) JNI tulisan tangan untuk semua ± 60 fungsi `api`, (b) UniFFI (binding Kotlin dan Swift dibangkitkan; Kotlin memakai JNA, pustaka native tambahan per ABI), (c) JNI bertipe untuk hot path + satu dispatcher JSON. Hot path sudah JNI sejak Fase 2 (`check`, `hostScript`, `cosmeticJson`, `resetTab`) dan `serde`/`serde_json` sudah ada di crate.
- Keputusan: (c). Fungsi per request/per navigasi tetap JNI bertipe; fungsi lain lewat `CtCore.call(method, argsJson)` yang men-dispatch ke `api::*` dan mengembalikan JSON. Kotlin men-decode dengan `org.json` bawaan. iOS/macOS memakai C ABI dengan dispatcher yang sama (Fase 8).
- Runner-up: UniFFI, menang bila jumlah fungsi tumbuh jauh atau biaya serialisasi JSON terukur di jalur non-hot (tidak ada fungsi non-hot yang dipanggil per frame).
- Konsekuensi: tanpa codegen dan tanpa pustaka tambahan (0 KB). Kesalahan nama method atau bentuk JSON baru ketahuan saat jalan, jadi tes kontrak `rust/tests/dispatch.rs` (Rust) dan tes `Core` (JUnit) wajib untuk setiap method. Build `.so` lewat `cargo-ndk` dari Gradle, menggantikan Cargokit.

### ADR-26 · Transport HTTP lewat API platform
- Tanggal: 2 Desember 2026 · Status: diterima · Menggantikan: ADR-07
- Konteks: ADR-07 menaruh transport di Dart supaya Rust tanpa klien HTTP/TLS (`reqwest`/`ureq` + `rustls` menambah 1,5–3 MB per ABI). Alasan ukuran itu tetap berlaku.
- Keputusan: Rust memutuskan apa yang diunduh, kapan, memvalidasi, dan menyimpan; transport memakai API platform: Android `HttpURLConnection` (TLS sistem, gzip, timeout 20 s untuk filter, 1,5 s untuk saran, maks 3 unduhan paralel), iOS/macOS `URLSession`. Favicon diambil dengan transport yang sama tanpa cookie.
- Konsekuensi: + 0 KB. Update filter tetap hanya saat app hidup (`WorkManager` tidak dipakai di MVP, backlog B7).

### ADR-27 · Crash dan ANR dari Android vitals, tanpa SDK di app
- Tanggal: 2 Desember 2026 · Status: diterima · Menggantikan: ADR-10
- Konteks: ADR-10 memakai paket `sentry` Dart murni. Tanpa Dart, pilihan Android adalah SDK Sentry Android (pustaka native dan Java tambahan) atau tanpa SDK. Play Console sudah mengumpulkan crash dan ANR (Android vitals) untuk semua pengguna yang mengizinkan diagnostik perangkat.
- Keputusan: tanpa SDK crash di MVP. G6 dan G7 memakai Android vitals. Panic Rust ditulis ke `logs/panic.log` lokal; pengguna bisa membagikannya dari Settings → About ("Share diagnostics") bila meminta bantuan. Onboarding tidak lagi menanyakan persetujuan crash report.
- Konsekuensi: + 0 KB, tidak ada data yang dikirim app sendiri. Stack trace Kotlin di vitals dide-obfuscate dengan `mapping.txt` R8 yang diunggah ke Play bersama AAB. Ditinjau bila vitals tidak cukup untuk mendiagnosis crash di closed testing.

### ADR-28 · G5 diukur dari waktu muat halaman, bukan latensi intercept
- Tanggal: 4 Desember 2026 · Status: diterima (keputusan pemilik) · Menggantikan: bagian latensi G5 di 08 §5 dan baris `shouldInterceptRequest` sebagai syarat di 09 §8.2
- Konteks: p95 `shouldInterceptRequest` ≤ 0,3 ms gagal di Redmi Note 8 (0,8–9,6 ms) dan REDMI Note 17 Pro (2,3–3,6 ms). Lintas JNI 2–4 µs dan `check` Rust 25–30 µs saat CPU penuh; selisihnya clock CPU yang turun ke lantai di antara request (terbaca 691 MHz) dan antrean CPU saat halaman dimuat. WebView memanggil intercept paralel di thread pool, sampai 6 sekaligus. Kode tidak mengendalikan clock maupun penjadwal (`docs/decisions/2026-12-04-minggu18-performa.md` §3).
- Keputusan: G5 = waktu muat 5 situs berat (09 §8.3) dengan adblock ON tidak lebih lambat dari OFF: per situs, median waktu sampai `onPageFinished` dengan cache HTTP WebView dikosongkan tiap muat, ON ≤ OFF, ON dan OFF bergantian. Diukur dengan `tool/bench/phone.py --pageload N` (build dev, `Bench`), di emulator `bibrowser-test` atau ponsel. Target frame 09 §8.3 tetap bagian G5. Penangkal regresi kode: `check` Rust p50 ≤ 50 / p99 ≤ 150 µs (ADR-16) dan lintas JNI p95 ≤ 25 µs (`bench replay`, rapat). Latensi intercept live dicatat sebagai informasi.
- Konsekuensi: gate mengukur yang dirasakan pengguna dan bisa lulus di ponsel kelas menengah bawah. Waktu muat bergantung jaringan, jadi ON dan OFF diukur bergantian pada sesi yang sama dan dibandingkan per situs. Ditinjau bila hasil antarsesi berbalik tanpa perubahan kode (jaringan terlalu bising): tambah putaran atau pindah ke situs lokal yang direkam.

### ADR-29 · Kotlin Multiplatform tidak dipakai; ADR-24 tetap
- Tanggal: 4 Desember 2026 · Status: diterima (keputusan pemilik: "tetap seperti sekarang") · Menggantikan: tidak ada
- Konteks: pemilik bertanya apakah app dipindah ke Kotlin Multiplatform (KMP) supaya semua platform berbagi kode. ADR-24 hanya membandingkan Flutter, framework UI Rust dan UI native; KMP belum pernah dinilai. Kode `apps/android` saat ini: 10 248 baris Kotlin terikat View, widget dan WebView Android, 1 549 baris tanpa UI (sebagian besar tetap khusus Android: JNI `CtCore`, DoH `SecureDns`, `Bench`, `DeviceInfo`). Logika yang dipakai bersama sudah ada di Rust core (6 441 baris, belum termasuk crate `adblock`). Fakta per 4 Desember 2026: Compose Multiplatform untuk iOS stabil sejak 1.8.0 (Mei 2025), rilis yang terlihat terakhir 1.11.0 (Mei 2026); WebView untuk Compose belum ada dari JetBrains, hanya library pihak ketiga yang memakai WKWebView di iOS dan CEF/JCEF (membundel Chromium) atau JxBrowser (berbayar) di desktop.
- Keputusan: ADR-24 tetap. Rust core dipakai bersama; UI native per platform (Android Views, Swift UIKit/AppKit dengan WKWebView di Fase 8, Rust dengan WebView2 di Fase 9). Compose Multiplatform ditolak: UI digambar di kanvasnya sendiri dengan WebView lewat interop (pola yang ditinggalkan bersama Flutter, ADR-24), UI Android yang sudah selesai dan terukur harus ditulis ulang, dan WebView desktopnya bertentangan dengan WebView2 serta app yang ringan. KMP untuk logika saja (UI tetap native) ditolak untuk sekarang: yang bisa dibagi ≤ 1 549 baris, sementara di iOS KMP menambah runtime Kotlin/Native dan jembatan kedua ke Rust (cinterop) di samping UI Swift.
- Konsekuensi: logika baru yang dipakai lebih dari satu platform masuk ke Rust core, bukan ke Kotlin. Tanpa spike: keputusan tidak bergantung pada angka yang belum diukur. Ditinjau bila kode Kotlin tanpa UI yang tidak bisa dipindah ke Rust melewati ± 5 000 baris, bila minggu kerja UI iOS di Fase 8 melewati 2 kali estimasi 08 §4, atau bila JetBrains merilis WebView Compose yang memakai mesin sistem (WKWebView, WebView2).

### ADR-30 · Versi minimum iOS 17 dan macOS 14
- Tanggal: 4 Desember 2026 · Status: diterima (pemilik menyetujui desain spike iOS: "ok setuju kerjakan") · Menggantikan: baris iOS 15+ dan macOS 12+ di 00 §3.4
- Konteks: Secure DNS di Android memakai proxy CONNECT lokal yang dipasang ke WebView (09 §10). WKWebView hanya bisa diarahkan ke proxy lewat `WKWebsiteDataStore.proxyConfigurations`, dan penyimpanan data terpisah per profil lewat `dataStoreForIdentifier:`; keduanya `API_AVAILABLE(ios(17.0), macos(14.0))` (header WebKit SDK iOS 27.2, diperiksa 4 Desember 2026). Negara SIM (`CTCarrier.isoCountryCode`) tidak berlaku sejak iOS 16. iOS 17 berjalan di iPhone XS/XR (2018) dan sesudahnya.
- Keputusan: target minimum iOS 17.0 dan macOS 14.0. Region perangkat (`Locale.current.region`) menggantikan negara SIM untuk list regional di iOS/macOS.
- Konsekuensi: iPhone 8/X dan iPad yang berhenti di iOS 16 tidak didukung. Secure DNS dan pemisahan data bisa memakai pola Android tanpa cabang versi. Ditinjau bila porsi pengguna iOS 16 di negara listing (08 §1.1) ternyata besar saat review App Store.

### ADR-31 · Desktop dengan Tauri 2 (macOS, Windows, Linux)
- Tanggal: 7 Desember 2026 · Status: diterima pemilik ("jadi kita update dlu docs plannya dan buat rencana tauri"), dengan gate G-DESKTOP (08 §5) · Menggantikan: baris macOS (AppKit) dan Windows (Rust penuh + WebView2) di ADR-24 dan ADR-29; Linux baru masuk rencana
- Konteks: pemilik ingin app desktop di macOS, Windows, dan Linux. UI native per OS berarti tiga UI dalam tiga bahasa (Swift/AppKit, C#/WinUI atau Win32, GTK), padahal tim hanya pemilik dan Claude. UI ponsel tidak cocok untuk desktop (strip tab, banyak jendela, menu, shortcut). Lag Flutter yang memicu ADR-24 datang dari halaman yang dikomposisi sebagai tekstur di kanvas sendiri. Di Tauri, halaman tetap view atau jendela anak native milik sistem.
- Keputusan: Tauri 2 (2.13.0, wry 0.58.2) dengan satu UI desktop HTML/TypeScript di webview `chrome`, ditambah satu webview halaman per tab (`Window::add_child`, feature `unstable`). `ct_core` dipakai sebagai dependency Rust langsung lewat command `ct_call`, dengan kontrak JSON dispatcher ADR-25. Adapter mesin per OS memakai `Webview::with_webview`:
  - macOS dan Linux memakai JSON content blocker yang sama dengan iOS.
  - Windows memakai `WebResourceRequested` dengan engine Rust.

  Hanya webview `chrome` yang punya capability IPC. Detail di `docs/decisions/2026-12-07-desktop-tauri.md`.
- Konsekuensi: satu UI desktop untuk tiga OS, dan kode per OS terbatas pada adapter mesin, paket, dan tanda tangan. Bergantung pada API multiwebview Tauri yang masih `unstable`; versi Tauri dikunci per minor karena `with_webview` mengikuti `webview2-com`, `webkit2gtk`, dan `objc2-web-kit`. Gate G-DESKTOP mengukur pemblokiran sebelum halaman pertama, 20 tab tanpa deadlock, RAM per tab ≤ 110% wry polos, cold start ≤ 1 s, dan ukuran paket. OS yang gagal memakai runner-up native untuk OS itu. Ditinjau bila salah satu angka itu dilanggar setelah rilis, atau bila Tauri 3 mengubah API multiwebview.

### ADR-32 · Engine halaman: tetap engine sistem
- Tanggal: 12 Desember 2026 · Status: diterima pemilik ("ok jadi tetap engine sekarang saja") · Menggantikan: tidak ada
- Konteks: pemilik bertanya apakah CTBrowser bisa memakai engine sendiri, bukan WebView Android, WKWebView, WebView2, dan WebKitGTK, dengan alasan kontrol dan fitur, tampilan sama di semua OS, dan lepas dari Google/Apple. Batas ukuran dari pemilik: tetap kecil. Ukuran rilis upstream per 12 Desember 2026: GeckoView 162 ≈ 94 MB per ABI Android; CEF 156 minimal 105,6 MB (macOS arm64) sampai 262,4 MB (Linux); Servo 0.9.0 40,3 MB (AAR Android arm64) sampai 111,8 MB (DMG macOS). iOS hanya mengizinkan engine non-WebKit di EU dan Jepang, dan belum ada browser non-WebKit yang rilis di sana.
- Keputusan: tetap engine sistem di semua platform. Runner-up Servo (satu engine independen untuk Android dan desktop, crate Rust) bila aturan ukuran dilonggarkan dan Servo mencapai 1.0; untuk Android saja, GeckoView. Detail di `docs/decisions/2026-12-12-engine-halaman.md`.
- Konsekuensi: ukuran app tetap kecil dan patch keamanan engine tetap dari vendor. Tampilan situs tetap berbeda antara keluarga WebKit (iOS, macOS, Linux) dan Chromium (Android, Windows). Ekstensi browser tidak ada. Ditinjau bila crate `servo` mencapai 1.0, AAR Android arm64 Servo ≤ 10 MB, ada browser non-WebKit yang rilis di iOS, atau engine sistem mencabut pencegatan request atau content rule list yang dipakai ct_core.

### ADR-33 · `opt-level` campuran untuk desktop
- Tanggal: 12 Desember 2026 · Status: diterima (permintaan pemilik "Ukuran kalo bisa tetap kecil") · Menggantikan: tidak ada; ADR-14 tetap untuk `rust/Cargo.toml`
- Konteks: desktop P3 menghasilkan DMG 4.021.995 B, 21.995 B di atas anggaran 4 MB (09 §8.5), sebelum P4. Semua `"z"` menurunkan DMG ke 3.657.033 B, tapi `check` jadi dua kali lebih lambat (p50 12,0 vs 5,8 µs), seperti temuan ADR-14. Dengan LTO fat, kode generik Tauri, wry, serde, dan objc2 diinstansiasi di crate app, jadi `opt-level` crate app paling menentukan ukuran.
- Keputusan: `apps/desktop/src-tauri/Cargo.toml` memakai `opt-level = "z"`, dengan `"s"` per paket untuk jalur cek (`ct_core`, `adblock`, `regex`, `regex-automata`, `memchr`, `aho-corasick`, `seahash`, `flatbuffers`, `smallvec`, `rustc-hash`, `idna`, `url`, `percent-encoding`) dan `libsqlite3-sys`. Detail dan pengukuran di `docs/decisions/2026-12-12-ukuran-desktop.md`.
- Konsekuensi: DMG 3.792.959 B (−229.036 B), biner 7.110.016 B (−1.820.176 B). `check`, build engine, dan konversi content rules terukur sama dengan semua `"s"`. Crate baru di jalur cek harus masuk daftar `"s"`. Ditinjau bila p50 `check` desktop lebih dari 10% di atas semua `"s"`, cold start desktop melewati 1 s, atau DMG kembali melewati 4 MB.

### ADR-34 · DMG macOS dengan kompresi lzma
- Tanggal: 19 Desember 2026 · Status: diterima (pilihan pemilik "DMG kompresi lzma") · Menggantikan: tidak ada; ADR-33 tetap untuk `opt-level`
- Konteks: lima fitur (docs/superpowers/specs/2026-12-19-five-features-design.md) membuat DMG UDZO 4.038.591 B, 38.591 B di atas anggaran 4 MB (09 §8.5), pemicu "DMG kembali melewati 4 MB" di ADR-33. `opt-level = "z"` untuk `ct_core` memperlambat `check` p50 15%, melewati pemicu 10% ADR-33. Pada image yang sama, ULMO (lzma) 3.044.829 B, ULFO 3.961.650 B, UDBZ 3.867.013 B (`docs/decisions/2026-12-19-dmg-lzma.md`).
- Keputusan: DMG dibangun dengan `tool/build_dmg.sh`: `cargo tauri build --bundles dmg` dengan `CI=true`, lalu `hdiutil convert -format ULMO`, `hdiutil verify`, dan gagal di atas 4.000.000 B. ULMO terbaca sejak macOS 10.15; app butuh macOS 14.
- Konsekuensi: DMG ULMO 3.046.037 B (UDZO 4.038.595 B), isi app sama. `.pkg` Mac App Store tidak berubah. Ruang anggaran datang dari kompresi, jadi biner `ctbrowser` dan DMG UDZO tetap dicatat per fitur. Ditinjau bila DMG ULMO melewati 4 MB atau biner `ctbrowser` arm64 melewati 9 MB.

### ADR-35 · Profil seperti Chrome: satu database dan satu penyimpanan web per profil
- Tanggal: 19 Desember 2026 · Status: diterima pemilik ("ok sesuai") · Menggantikan: tidak ada; ADR-23 (incognito) tetap
- Konteks: pemilik ingin profil seperti di Chrome, terpisah untuk kerja dan pribadi, tanpa menambah ukuran app. Pilihan lain: kolom `profile_id` di semua tabel (semua kueri dan indeks berubah, satu kueri yang lupa menyaring membocorkan data antarprofil) dan satu `ct_core` per profil (engine adblock dimuat dua kali).
- Keputusan: daftar profil di `ct.db` utama (migrasi 8) dan satu file `ct.db` berskema sama per profil. Utama memakai file dan penyimpanan WebView yang sudah ada, jadi tidak ada migrasi data. Hanya satu profil aktif per proses. Engine, filter list, pengaturan, statistik, dan skrip pengguna bersama. Data web memakai isolasi bawaan platform: `ProfileStore` (Android), `WKWebsiteDataStore(forIdentifier:)` (iOS 17, macOS 14). Maksimal 5 profil, tanpa PIN.
- Konsekuensi: menghapus profil cukup menghapus satu folder dan satu penyimpanan web. Migrasi skema berjalan sekali per database saat profil itu dibuka. Panggilan unduhan membawa `profile`, karena unduhan dapat selesai setelah pindah. Perangkat Android tanpa `MULTI_PROFILE` tidak ditawari profil. Ditinjau bila pengguna meminta dua profil terbuka bersamaan di desktop, atau bila sinkronisasi (B4) membutuhkan satu id lintas perangkat.
- Desktop (pemilik, 19 Desember 2026: "profile harusnya semua platform"): satu penyimpanan web per profil juga di sana — macOS `WKWebsiteDataStore(forIdentifier:)`, Windows profil WebView2 `WV2Profile_<id heksadesimal>` di folder `EBWebView` yang sama, Linux folder `profiles/<id>/web` dengan `WebContext` sendiri. Windows dan Linux baru lolos cek tipe; pemilik yang mengujinya.

### ADR-36 · Hemat data menahan di perangkat, tanpa server perantara
- Tanggal: 19 Desember 2026 · Status: diterima pemilik ("ok tambah fitur hemat data") · Menggantikan: tidak ada
- Konteks: pengguna dengan internet berkuota meminta browser yang lebih hemat. Dua jalan: server perantara yang memadatkan halaman, atau tidak mengambil yang belum tentu dipakai. Server perantara berarti backend, biaya per pengguna, dan halaman yang lewat pihak lain, padahal CTBrowser tidak punya backend dan berjanji halaman hanya berjalan dari situs ke perangkat.
- Keputusan: yang ditahan adalah gambar dari jaringan, video yang mulai atau memuat sendiri, dan update filter list yang tidak diminta. Core memutuskan kapan (`Settings::saves_data(metered)`) dan apa; platform hanya menyebut apakah jaringannya berbayar. Video ditahan satu skrip core (`rust/src/app/video.js`) untuk semua platform, karena izin autoplay bawaan mesin tetap meloloskan video tanpa suara dan muatan awal.
- Konsekuensi: tanpa server, dependency, atau model baru. Yang diambil skrip atau worker halaman sendiri dengan `fetch` tidak ditahan (daftar dan hasil ukur: docs/superpowers/specs/2026-12-19-data-saver-design.md). Situs dapat melihat videonya ditahan, seperti di browser yang meminta ketukan sebelum memutar. Ditinjau bila mesin menyediakan cara resmi untuk menahan muatan media, atau bila situs besar rusak karena skrip itu.
