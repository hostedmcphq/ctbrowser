# 03 · API Spec

Versi 1.17 · 31 Desember 2026 · berjalan (§5: `count_held`, `DailyStat.held`; versi 1.16 — §6.8 hemat data per situs: `saves_data(metered, url)`, `video_script` menamai situs yang diloloskan; versi 1.15 — §6.13 `api::capture`; versi 1.14 — §6.8 hemat data: `Settings.data_saver`, `saves_data`, `video_script`, `plan_update(force, metered)`; versi 1.13 — §6.12 `api::profiles`, `profile` opsional di panggilan unduhan dan `saveSession`; versi 1.12 — jendela desktop di sesi tab: `TabSnapshot.window`, `WindowState`, `TabSession.windows`; versi 1.11 — setelan ala Via, docs/decisions/2026-12-07-setelan-via.md: Filter saya `adblock.*MyFilter*`, `SiteSettings.user_agent`/`images`, `SitePermission::Images`, field `Settings` baru; versi 1.10 — rebrand CTBrowser, docs/decisions/2026-12-07-rebrand-ctbrowser.md: `CtCore`, `CtError`, C ABI `ct_*`, kanal halaman `ct*`; versi 1.9 — `tab_requests` untuk laporan privasi, log request per tab di `check_request`; versi 1.8 — `check_navigation` minggu 17; versi 1.7 — Reading list dan `search_url` terpasang minggu 16; versi 1.6 — `save_session`/`load_session` terpasang, Reading list dibuat saat pertama dipakai; versi 1.5 — `api::sites` terpasang dengan `reset_all_site_settings` dan JNI `sitePermission`; versi 1.4 — history satu baris per halaman per hari, FRB dihapus; versi 1.3 — bridge JNI + dispatcher JSON menggantikan FRB, ADR-25; `api::sites`, reading list, sesi dengan grup dan tab tertutup, field `Settings` minggu 14–16; versi 1.2 — Fase 1 selesai; versi 1.1 — Fase 0; versi 1.0 — draf)

CTBrowser tidak punya backend. "API" di dokumen ini adalah tiga kontrak:

1. **Kontrak Rust core** (`rust/src/api/**`) dan pintunya ke UI native: fungsi JNI bertipe untuk hot path dan dispatcher JSON untuk sisanya (ADR-25). Bagian 1–8 dan 10.2.
2. **Endpoint eksternal** yang dipanggil app (filter list, saran pencarian, favicon). Bagian 9.
3. **Kanal WebView ↔ app** (skrip dokumen, WebMessageListener, satu `@JavascriptInterface`). Bagian 10.3.

---

## 1. Dasar

| Hal | Aturan |
|---|---|
| Lokasi | `rust/src/api/<modul>.rs`; satu modul per area fitur |
| Penamaan | Fungsi Rust `snake_case`. Method dispatcher = `<modul>.<fungsiCamelCase>` (contoh `history.listHistory`); fungsi JNI bertipe = `CtCore.<nama>` (10.2) |
| Pintu | Fungsi bertanda `// JNI` di bawah punya pintu JNI bertipe (sync, dipanggil dari thread pemanggil, dijamin < 1 ms tanpa I/O). Fungsi lain dipanggil lewat `CtCore.call(method, argsJson)` di `CoreExecutor`, tidak pernah dari UI thread |
| Argumen dispatcher | Objek JSON dengan nama argumen Rust (`{"before_ms": null, "limit": 100}`); hasil `{"ok": <nilai>}` atau `{"err": {"kind": "...", "message": "..."}}` |
| Versi kontrak | Konstanta `app::API_VERSION: u32`, dikembalikan `InitResult.api_version`; `Core` di Kotlin membandingkannya dengan konstantanya sendiri saat init dan gagal keras di build dev bila berbeda |
| State | Global di `AppContext` (`OnceLock`). Semua fungsi selain `init_core` mengembalikan `CtError::NotInitialized` sebelum init |

## 2. Header — tidak berlaku (tidak ada HTTP API sendiri)

## 3. Format error

```rust
// rust/src/api/dto.rs
#[derive(Debug, thiserror::Error)]
pub enum CtError {
    #[error("core not initialized")]
    NotInitialized,
    #[error("storage: {0}")]
    Storage(String),          // SQLite, I/O
    #[error("invalid input: {0}")]
    InvalidInput(String),     // URL tidak valid, id tidak ada
    #[error("filter list rejected: {0}")]
    FilterRejected(String),   // bukan format ABP, terlalu besar, checksum salah
    #[error("engine: {0}")]
    Engine(String),           // gagal deserialize/build
}
```

Dispatcher mengirim `CtError` sebagai `{"err": {"kind": "<varian>", "message": "..."}}`; panic yang tertangkap `catch_unwind` dikirim sebagai `kind: "Panic"`. `Core` di Kotlin melemparnya sebagai `CoreException(kind, message)`, dan Store memetakannya:

| `kind` | Ditampilkan |
|---|---|
| `NotInitialized`, `Panic` | "Something went wrong. Restart the app." |
| `Storage` | "Couldn't save. Check free space." |
| `InvalidInput` | Pesan spesifik per layar |
| `FilterRejected` | Status list di Pengaturan → Ad blocking |
| `Engine` | Shield abu-abu + "Ad blocking is rebuilding" |

## 4. Rate limit — tidak berlaku

Pembatasan internal: `apply_list` menolak bytes > 15 MB; `hidden_selectors` memotong input ke 500 class + 500 id.

## 5. Autentikasi — tidak berlaku (tanpa akun)

---

## 6. Fungsi bridge

Signature di bawah sesuai `rust/src/api/*.rs` per 4 Desember 2026 (atribut `#[frb]` sudah dihapus bersama FRB). Fungsi bertanda `// JNI` punya pintu JNI bertipe (10.2); sisanya lewat dispatcher. Tipe data ada di `rust/src/domain/model.rs` (§8).

### 6.1 `api::init`

```rust
pub struct CoreConfig {
    pub data_dir: String,         // Context.getFilesDir()
    pub flavor: Flavor,           // Dev | Staging | Prod
    pub locale: String,           // "id-ID", "de", "pt-BR" — memilih list regional (09 §3.2)
    pub country: String,          // ISO 3166 SIM/jaringan ("id"), huruf kecil; kosong bila tidak diketahui
    pub total_ram_mb: u32,        // max_live_tabs dan preset filter default (09 §3.2); 0 = Standar
    pub utc_offset_minutes: i32,  // batas hari stats_daily menurut jam perangkat
}
pub struct InitResult { pub api_version: u32, pub schema_version: u32, pub engine_cached: bool, pub first_run: bool }

pub fn init_core(config: CoreConfig) -> Result<InitResult, CtError>;   // JNI (dipanggil sekali dari CtApp.onCreate)
pub fn flush() -> Result<(), CtError>;   // tulis antrean history + statistik; panggil saat app ke latar
```

`init_core` membuka DB, menjalankan migrasi, menyinkronkan katalog list, dan idempoten (panggilan kedua mendapat konteks yang sama). Tidak memuat engine. Terukur era Flutter: `RustLib.init` 6 ms di Redmi Note 8; waktu `System.loadLibrary` + `init_core` di app native diukur di spike minggu 9.

### 6.2 `api::adblock`

```rust
pub struct RequestInfo {
    pub url: String,
    pub source_url: String,     // URL dokumen tingkat atas pemilik tab
    pub is_main_frame: bool,    // WebResourceRequest.isForMainFrame
    pub accept: Option<String>, // header Accept, bahan tebakan tipe (09 §3.3, di Rust)
    pub tab_id: u32,            // indeks runtime tab, bukan UUID
}
pub enum Verdict { Allow, Block, Redirect { data_url: String }, Rewrite { url: String } }
pub struct CosmeticPayload { pub css: String, pub script: String, pub generichide: bool }
pub enum EngineStatus { Empty, Starter { rules: u32 }, Loading, Ready { rules: u32, lists: u32, built_at_ms: i64 }, Failed { message: String } }
pub struct TabStats { pub blocked: u32, pub trackers: u32 }
pub struct TabRequests { pub page_site: String, pub sites: Vec<SiteRequests>, pub overflow: u32 }
pub struct SiteRequests { pub site: String, pub allowed: u32, pub blocked: u32, pub tracker_like: u32, pub third_party: bool }
pub struct DailyStat { pub day: u32, pub requests_blocked: u32, pub trackers_blocked: u32, pub bytes_saved_est: u64, pub held: u32 }

pub fn load_engine() -> Result<EngineStatus, CtError>;          // engine.dat → memori; rebuild dari list; fallback starter
pub fn engine_status() -> EngineStatus;
pub fn check_request(req: RequestInfo) -> Verdict;               // JNI — HOT PATH (CtCore.check)
pub fn check_navigation(url: String) -> Verdict;                 // JNI (CtCore.checkNavigation), tiap navigasi frame utama, minggu 17
pub fn check_popup(url: String, opener: String, tab_id: u32) -> bool; // JNI (CtCore.checkPopup), alamat tab yang dibuka halaman, minggu 17
pub fn cosmetic_for_url(url: String) -> CosmeticPayload;         // JNI (CtCore.cosmeticJson, jalur cadangan 06 §8.3)
pub fn host_script(url: String) -> String;                       // JNI (CtCore.hostScript); "" bila tidak ada yang disuntik
pub fn hidden_selectors(url: String, classes: Vec<String>, ids: Vec<String>) -> String;
pub fn tab_stats(tab_id: u32) -> TabStats;                       // JNI (CtCore.tabStats, dibaca tiap 500 ms saat memuat)
pub fn tab_requests(tab_id: u32, page_url: String) -> TabRequests; // dispatcher `adblock.tabRequests`: laporan privasi (09 §11.4)
pub fn reset_tab_stats(tab_id: u32);                             // JNI (CtCore.resetTab), saat navigasi utama baru
pub fn set_site_enabled(url_or_host: String, enabled: bool) -> Result<(), CtError>;
pub fn is_site_enabled(url_or_host: String) -> bool;               // JNI (CtCore.isSiteEnabled), sebelum lembar shield/info situs terbuka
pub fn stats_summary(days: u32) -> Result<Vec<DailyStat>, CtError>;
pub fn count_held(count: u32);                                    // dispatcher `adblock.countHeld {count}`: hitungan skrip hemat data, paling banyak 1000 per pesan
// Filter saya (7 Desember 2026, docs/decisions/2026-12-07-setelan-via.md §5.1); dispatcher
// adblock.myFilters, adblock.setMyFilters {text}, adblock.addMyFilter {rule}, adblock.removeMyFilter {rule}.
pub struct MyFilters { pub text: String, pub rules: u32 }
pub struct InvalidLine { pub line: u32, pub text: String }        // nomor baris dari 1
pub struct MyFiltersResult { pub rules: u32, pub invalid: Vec<InvalidLine> }
pub fn my_filters() -> Result<MyFilters, CtError>;
pub fn set_my_filters(text: String) -> Result<MyFiltersResult, CtError>;   // simpan filters/my-filters.txt, bangun engine kecil
pub fn add_my_filter(rule: String) -> Result<MyFiltersResult, CtError>;    // satu baris; dari pemilih elemen dan tekan lama
pub fn remove_my_filter(rule: String) -> Result<MyFiltersResult, CtError>;
```

Kontrak Filter saya: aturan pengguna dibangun menjadi engine kecil sendiri (milidetik, tanpa membangun ulang list) dan dicek sebelum engine utama di `check_request`, `check_navigation` dan skrip host. `@@` milik pengguna membuka blokir list bawaan; blokir milik pengguna tetap memblokir walau ada exception di list bawaan. Baris yang bukan aturan dan bukan komentar dikembalikan di `invalid` dan tidak dipakai. Di iOS aturan jaringan pengguna juga menjadi daftar WebKit sendiri (`ct-user`) lewat `adblock.contentRules` (`user_file`, `user_key`).

Log request per tab (laporan privasi): `check_request` mencatat host tiap request untuk `tab_id` beserta diblokir atau tidak dan jenisnya, dengan satu kunci dan tanpa alokasi untuk host yang sudah tercatat (HOT PATH, ADR-16). Paling banyak 500 host per tab; request ke host sesudahnya hanya menambah `overflow`. Hanya di memori, hilang saat `reset_tab_stats` (navigasi utama baru, tab ditutup atau dibekukan). `tab_requests` menggabungkan host per domain terdaftar dilihat dari `page_url`: `third_party` bila bukan situs halaman, `tracker_like` untuk yang diblokir berjenis beacon, XHR, websocket atau lainnya; urut paling banyak diblokir, lalu paling banyak diizinkan, lalu nama.

Kontrak `check_request`:

- Tidak pernah gagal: input yang tidak bisa diparse atau core yang belum di-init → `Allow`.
- `Allow` bila: engine kosong, domain terdaftar `source_url` ada di allowlist, adblock dimatikan global, `is_main_frame == true` (frame utama tidak pernah diblokir oleh network filter; halaman `$document` ditangani 09 §3.7), atau halaman dibebaskan oleh exception yang cocok dengan dokumennya (`@@||situs^$document`, semantik uBO; diperiksa sekali per URL halaman lalu di-cache, 04 §3.2).
- Saat memblokir: menambah penghitung tab (`Mutex<HashMap<u32, TabStats>>`, kunci sangat singkat) dan total harian (atomik); total di-flush ke `stats_daily` tiap 5 detik di thread latar (04 §9).
- `trackers` = request terblokir yang tidak tampil (XHR, websocket, ping, lainnya). Ini perkiraan, karena engine tidak memberi tahu list mana yang cocok tanpa mode debug.
- Terukur di Redmi Note 8, preset Maksimal, lewat `AdblockService::check`: p50 38,5 µs, p99 89,4 µs (ADR-16).

Kontrak `check_navigation` (09 §3.7): URL halaman diperiksa sebagai request `document` dengan dirinya sendiri sebagai sumber. `Block` bila aturan memblokir dokumen itu (`||situs^` tanpa tipe, `$document`) dan tidak ada exception; `Rewrite { url }` bila aturan `removeparam` menghapus parameter; selain itu `Allow` (juga saat adblock mati, situs di allowlist, engine kosong, atau URL tidak bisa diparse). Tidak pernah `Redirect`. Tidak menambah penghitung blokir. JNI menjawab null (`Allow`), `""` (`Block`), atau URL baru (`Rewrite`).

Kontrak `check_popup` (09 §3.7): `true` bila `url`, dibuka halaman `opener` di tab baru, adalah iklan yang ditutup: host-nya (atau domain di atasnya) ada di `popup_hosts` dari aturan `||host^$popup`, atau `check_navigation(url)` memberi `Block`. `false` bila adblock mati atau situs `opener` di allowlist, dan tanpa konteks. `true` menambah satu ke penghitung blokir `tab_id` (tab pembuka). Tidak pernah gagal.

`set_site_enabled` dan `is_site_enabled` menerima URL atau host dan bekerja pada domain terdaftar (`m.news.example` → `news.example`).

### 6.3 `api::filters`

```rust
pub struct FilterListInfo {
    pub id: String, pub title: String, pub url: String,
    pub group: String,   // ads | privacy | fixes | annoyances_light | annoyances | security | regional | custom
    pub enabled: bool, pub builtin: bool,
    pub rule_count: Option<u32>, pub last_updated_at: Option<i64>, pub last_error: Option<String>,
}
pub struct FetchPlan { pub id: String, pub url: String, pub if_none_match: Option<String>, pub if_modified_since: Option<String> }
pub enum ApplyOutcome {
    Updated { rules: u32 },
    NotModified,
    NeedsIncludes { urls: Vec<String> },   // list uBO dengan !#include (09 §3.2)
    Rejected { reason: String },
}
pub enum FilterPreset { Standar, Maksimal }

pub fn list_filters() -> Result<Vec<FilterListInfo>, CtError>;
pub fn plan_update(force: bool, metered: bool) -> Result<Vec<FetchPlan>, CtError>; // list aktif yang jatuh tempo; force mengabaikan backoff;
                                                                            // metered: bila hemat data menahan, hanya list yang belum pernah diambil
pub fn apply_list(id: String, status: u16, body: Vec<u8>,
                  etag: Option<String>, last_modified: Option<String>) -> Result<ApplyOutcome, CtError>;
pub fn apply_include(id: String, url: String, body: Vec<u8>) -> Result<ApplyOutcome, CtError>; // Updated bila semua include lengkap
pub fn rebuild_engine() -> Result<EngineStatus, CtError>;                   // sekali setelah ada Updated
pub fn set_preset(preset: FilterPreset) -> Result<(), CtError>;             // juga menyimpan Settings.filter_preset
pub fn set_list_enabled(id: String, enabled: bool) -> Result<(), CtError>;   // preset menjadi "kustom"
pub fn add_custom_list(url: String) -> Result<FilterListInfo, CtError>;     // wajib https
```

### 6.4 `api::history`

```rust
pub enum Transition { Link, Typed, Bookmark, Reload, Redirect }
pub struct HistoryEntry { pub id: i64, pub url: String, pub title: String, pub visited_at: i64 }
pub enum ClearRange { LastHour, LastDay, LastWeek, All }

pub fn record_visit(url: String, title: String, transition: Transition, incognito: bool) -> Result<(), CtError>; // dibatch; incognito dibuang
pub fn update_title(url: String, title: String) -> Result<(), CtError>;
pub fn list_history(before_ms: Option<i64>, limit: u32) -> Result<Vec<HistoryEntry>, CtError>; // terbaru dulu, maks 500; satu baris per halaman per hari lokal (kunjungan terbaru hari itu; hari = (t + utc_offset) / 86 400 000, `CoreConfig.utc_offset_minutes`), seperti Chrome
pub fn search_history(query: String, limit: u32) -> Result<Vec<HistoryEntry>, CtError>;
pub fn top_sites(limit: u32) -> Result<Vec<TopSite>, CtError>;                  // satu baris per host, 90 hari, untuk halaman tab baru
pub fn delete_history(ids: Vec<i64>) -> Result<(), CtError>;
pub fn clear_history(range: ClearRange) -> Result<u32, CtError>;                // jumlah baris history yang hilang
```

### 6.5 `api::bookmarks`

```rust
pub struct BookmarkNode {
    pub id: i64, pub parent_id: Option<i64>, pub is_folder: bool,
    pub url: Option<String>, pub title: String, pub position: i64,
    pub unread: bool,                 // kolom dari migrasi 0003 (minggu 15), dipakai minggu 16; hanya bermakna di Reading list
}
pub fn list_children(parent_id: Option<i64>) -> Result<Vec<BookmarkNode>, CtError>;  // None = folder root (tanpa folder Reading list)
pub fn add_bookmark(parent_id: Option<i64>, url: String, title: String) -> Result<BookmarkNode, CtError>; // satu bookmark per URL
pub fn add_folder(parent_id: Option<i64>, title: String) -> Result<BookmarkNode, CtError>;
pub fn update_bookmark(id: i64, title: String, url: Option<String>) -> Result<(), CtError>;
pub fn move_bookmark(id: i64, new_parent: Option<i64>, new_index: u32) -> Result<(), CtError>;
pub fn delete_bookmark(id: i64) -> Result<(), CtError>;                               // folder: beserta isinya
pub fn is_bookmarked(url: String) -> bool;                                            // JNI (CtCore.isBookmarked); cache HashSet di memori
pub fn find_bookmark(url: String) -> Result<Option<BookmarkNode>, CtError>;           // bintang menu → edit
pub fn list_folders() -> Result<Vec<BookmarkNode>, CtError>;                          // semua folder, root dulu (pemilih "Move to")
pub fn export_html() -> Result<String, CtError>;                                      // Netscape Bookmark File
pub fn backup::create(password: String) -> Result<String, CtError>;                   // isi file cadangan terkunci (09 §11.5, 07 §9)
pub fn backup::restore(file: String, password: String) -> Result<(), CtError>;       // kata sandi atau file lain: InvalidInput, tanpa perubahan
pub fn import_html(html: String) -> Result<u32, CtError>;                             // jumlah link baru

// Reading list (terpasang minggu 16, 09 §11.4): folder khusus di bawah root, dibuat saat pertama dipakai
// (folder + schema_meta `reading_list_folder` dalam satu transaksi, 02 §2.3). Dispatcher:
// bookmarks.addToReadingList {url, title}, bookmarks.listReadingList, bookmarks.setRead {id, read}.
pub fn add_to_reading_list(url: String, title: String) -> Result<BookmarkNode, CtError>; // unread = true, posisi teratas; URL yang sudah di Reading list → dipindah ke atas
pub fn list_reading_list() -> Result<Vec<BookmarkNode>, CtError>;                    // belum dibaca dulu, lalu terbaru (urutan stabil)
pub fn set_read(id: i64, read: bool) -> Result<(), CtError>;
```

Satu URL tetap satu bookmark: menambahkan ke Reading list URL yang sudah ada di folder lain mengembalikan `InvalidInput("already bookmarked")`; layar menampilkan "Already bookmarked". Folder Reading list tidak muncul di `list_children(None)`, `list_folders()`, `export_html()`, `is_bookmarked` (bintang menu) dan `find_bookmark`; `add_bookmark` menolaknya sebagai folder tujuan. `add_bookmark` untuk URL yang sedang menunggu di Reading list memindahkannya ke folder tujuan sebagai bookmark biasa (tidak lagi di Reading list).

### 6.6 `api::omnibox`

```rust
pub enum InputKind { Empty, Url { url: String }, Search { url: String } }
pub enum SuggestionSource { History, Bookmark, Search, Clipboard }
pub struct Suggestion {
    pub title: String, pub url: String, pub source: SuggestionSource,
    pub inline_completion: Option<String>,      // teks sisa untuk autocomplete inline
}

pub fn classify_input(text: String) -> InputKind;                 // JNI (CtCore.classifyInput); mesin pencari dari Settings; kata kunci g/ddg/b/w + spasi (minggu 16)
pub fn search_url(text: String) -> String;                        // minggu 16, dispatcher omnibox.searchUrl {text}: pencarian dengan mesin pengguna tanpa aturan URL dan kata kunci (cari teks terpilih, 09 §11.3); spasi dirapikan, ≤ 500 karakter
pub fn local_suggestions(text: String, limit: u32) -> Result<Vec<Suggestion>, CtError>;
pub fn suggest_request_url(text: String) -> Option<String>;       // None bila mati, < 2 karakter, atau mesin tanpa saran
pub fn engine_address(text: String) -> Option<String>;           // alamat mesin sendiri untuk setelan search_engine, dengan `%s` sesudah host (09 §11.2)
pub fn clean_link(link: String) -> String;                       // tautan yang disalin/dibagikan, tanpa parameter pelacak (09 §11.3)
pub fn parse_remote_suggestions(body: String) -> Vec<String>;     // format OpenSearch JSON semua mesin
pub fn display_url(url: String) -> DisplayUrl;                    // JNI (CtCore.displayUrl, dipakai saat menggambar daftar); { sub, domain, rest, secure } (DESIGN.md §2)
```

`classify_input` aturannya di 09 §4.1. `OmniboxStore` tidak memanggil `suggest_request_url` untuk tab incognito.

### 6.7 `api::downloads`

```rust
pub enum DownloadStatus { Pending, Running, Paused, Done, Failed, Cancelled } // = kolom downloads.status 0..5
pub struct DownloadRecord {
    pub id: i64, pub system_id: Option<i64>, pub url: String, pub file_name: String,
    pub mime_type: Option<String>, pub total_bytes: Option<i64>,
    pub status: DownloadStatus, pub local_uri: Option<String>, pub created_at: i64, pub incognito: bool,
}
pub fn suggest_file_name(url: String, content_disposition: Option<String>, mime: Option<String>) -> String;
pub fn create_download(url: String, file_name: String, mime: Option<String>,
                       system_id: Option<i64>, incognito: bool, profile: Option<String>) -> Result<DownloadRecord, CtError>; // nama disanitasi lagi
pub fn update_download_status(id: i64, status: DownloadStatus, total: Option<i64>, local_uri: Option<String>, profile: Option<String>) -> Result<(), CtError>;
pub fn list_downloads(profile: Option<String>) -> Result<Vec<DownloadRecord>, CtError>;
pub fn rename_download(id: i64, file_name: String, profile: Option<String>) -> Result<(), CtError>; // nama akhir dari sistem ("-1" bila nama terpakai)
pub fn delete_download(id: i64) -> Result<(), CtError>;
```

`profile` (dispatcher: `"profile"`, boleh tidak ada) menunjuk profil pemilik unduhan; tanpa itu profil aktif. `delete_download` selalu untuk profil aktif, karena hanya dipanggil dari daftarnya (juga di desktop). Unduhan bisa selesai setelah pengguna pindah profil, dan `id` berulang antarprofil karena databasenya terpisah.

### 6.8 `api::settings`

```rust
pub struct Settings {
    pub search_engine: String,      // duckduckgo | google | bing | brave | startpage | ecosia
    pub suggestions: bool,
    pub adblock: bool,
    pub cosmetic: bool,
    pub filter_preset: String,      // standar | maksimal | kustom
    pub max_live_tabs: u32,         // 0 = otomatis dari RAM
    pub crash_reports: bool,        // tidak dipakai sejak ADR-27; dihapus di migrasi nilai berikutnya
    pub theme: String,              // system | light | dark
    pub desktop_mode_default: bool,
    pub javascript: bool,
    pub onboarding_done: bool,      // layar selamat datang sudah dilewati
    pub address_bar_bottom: bool,   // false = bar di atas (default, DESIGN.md §5)
    pub restore_tabs: bool,         // buka lagi tab normal saat start (default true)
    // Minggu 14
    pub secure_dns: String,         // cloudflare | off | quad9 | google | adguard | https://… (kustom); default cloudflare
    pub secure_dns_strict: bool,    // true = tidak jatuh ke DNS sistem bila DoH gagal (07 §12); default false
    pub popups: bool,               // default situs: false = blokir pop-up tanpa gestur
    pub third_party_cookies: bool,  // default situs: false
    pub sound: bool,                // default situs: true
    pub download_ask: bool,         // tanya nama sebelum mengunduh (incognito selalu tanya); default true
    pub download_wifi_only_mb: u32, // tunda unduhan ≥ N MB sampai Wi-Fi; 0 = mati (default)
    // Minggu 16
    pub https_first: bool,          // default true
    pub do_not_track: bool,         // default false
    pub text_zoom: u32,             // persen, 50..300, default 100
    pub force_zoom: bool,           // abaikan user-scalable=no; default false
    pub dark_sites: bool,           // gelap algoritmik saat tema gelap; default false
    pub incognito_lock: bool,       // kunci tab incognito saat app ke latar; default false
    pub homepage: String,           // "" = halaman tab baru, selain itu URL http(s)
    pub toolbar_shortcut: String,   // new_tab (default) | share | bookmark | voice | none
    pub rate_card_done: bool,       // kartu "Rate CTBrowser" di halaman tab baru sudah diketuk atau ditutup (06 §18)
    // Setelan ala Via (7 Desember 2026, docs/decisions/2026-12-07-setelan-via.md)
    pub clear_on_exit: bool,           // hapus data saat Keluar (Android) dan tiap cold start; default false
    pub clear_on_exit_types: String,   // daftar koma dari tabs, history, cookies, cache; default semuanya
    pub gpc: bool,                     // Sec-GPC: 1 dan navigator.globalPrivacyControl; default true
    pub block_webrtc: bool,            // RTCPeerConnection dihapus dari halaman dan frame; default false
    pub images: String,                // always | wifi (bukan jaringan berbayar) | never; default always
    pub data_saver: String,            // off | mobile (jaringan berbayar) | always; default off (docs/superpowers/specs/2026-12-19-data-saver-design.md)
    pub hide_toolbar_on_scroll: bool,  // bar sembunyi saat menggulir ke bawah; default true
    pub haptics: bool,                 // getaran saat menyentuh tombol dan saklar; default true (docs/decisions/2026-12-07-settings-kategori.md)
    pub trending: bool,                // penelusuran trending negara di omnibox kosong; default true (docs/decisions/2026-12-07-trending.md)
}
pub struct TabSnapshot {              // = baris tab_session (02 §2.1, kolom tambahan 0003)
    pub tab_id: String,               // UUID v4 (desktop: nomor tab runtime sebagai teks; core hanya meminta tidak kosong dan unik); tab_id u32 di RequestInfo adalah indeks runtime, tidak disimpan
    pub position: u32, pub url: String, pub title: String,
    pub scroll_y: i32, pub is_active: bool,
    pub group_id: Option<String>,     // kolom dari 0003 (minggu 15), dipakai minggu 16
    pub closed_at: Option<i64>,       // minggu 15: Some = tab yang baru ditutup (10 terakhir disimpan)
    pub window: u32,                  // desktop (0006, minggu 33): jendela tab; 0 di ponsel dan tidak ada di JSON saat 0
}
pub struct WindowState {              // = baris tab_windows (0006, desktop)
    pub window: u32,
    pub x: i32, pub y: i32, pub width: u32, pub height: u32,   // px logis
    pub maximized: bool,
}
pub struct TabGroup {                 // = baris tab_groups (tabel dari 0003, dipakai minggu 16)
    pub group_id: String, pub title: String,
    pub color: u8,                    // indeks 0..5 ke tint DESIGN.md
    pub collapsed: bool,
}
pub struct TabSession { pub tabs: Vec<TabSnapshot>, pub groups: Vec<TabGroup>,
                         pub windows: Vec<WindowState> }   // windows: desktop saja, tidak ada di JSON saat kosong
pub fn get_settings() -> Result<Settings, CtError>;
pub fn save_settings(settings: Settings) -> Result<(), CtError>;   // sakelar adblock/kosmetik langsung berlaku
// Hemat data (19 Desember 2026, ADR-36). Dispatcher: settings.savesData {metered, url?}, settings.videoScript.
pub fn saves_data(metered: bool, url: Option<String>) -> bool;     // menahan sekarang: always, atau mobile di jaringan berbayar;
                                                                   // dengan url: false bila Images situs itu Allow (31 Desember 2026)
pub fn video_script() -> String;                                   // skrip document-start untuk semua frame selama saves_data(metered, None);
                                                                   // diam di halaman situs yang diloloskan
// Minggu 15 (terpasang 4 Desember 2026) menggantikan save_tab_session/load_tab_session;
// tab_session versi 2 tetap terbaca. Dispatcher: settings.saveSession {session, profile?}, settings.loadSession.
pub fn save_session(session: TabSession, profile: Option<String>) -> Result<(), CtError>;           // tab terbuka + ≤ 10 tertutup (terbaru) + grup yang masih berisi tab; incognito tidak pernah dikirim
pub fn load_session() -> Result<TabSession, CtError>;                      // tab terbuka menurut posisi, lalu tab tertutup terbaru dulu
```

Bahasa app tidak ada di `Settings`: Android menyimpannya sendiri (`LocaleManager` di API 33+, SharedPreferences `ct_ui` di bawahnya; 06 §11), karena bahasa harus diketahui sebelum core Rust dimuat (`attachBaseContext`).

Field `Settings` baru tidak butuh migrasi SQL: `SettingsService` menimpa nilai default dengan kunci yang tersimpan, dan kunci yang belum ada memakai default (`#[serde(default)]`). Nilai di luar batas (`text_zoom`, URL `homepage`/`secure_dns` bukan http(s)) ditolak `save_settings` dengan `InvalidInput`.

### 6.9 `api::sites` (minggu 14)

Pengaturan per situs, kunci domain terdaftar (`m.news.example` → `news.example`), tabel `site_settings` (02 §2.3).

```rust
pub enum SitePermission { Javascript, Popups, ThirdPartyCookies, Sound, Camera, Microphone, Location, ProtectedMedia, Images }
pub enum PermissionState { Default, Allow, Block }   // = 0, 1, 2 di kolom
pub struct SiteSettings {
    pub host: String,
    pub adblock: bool, pub cosmetic: bool,           // sama dengan set_site_enabled (6.2)
    pub javascript: PermissionState, pub popups: PermissionState,
    pub third_party_cookies: PermissionState, pub sound: PermissionState,
    pub camera: PermissionState, pub microphone: PermissionState, pub location: PermissionState,
    pub protected_media: PermissionState,           // minggu 19, migrasi 0004
    pub user_agent: String,                          // 7 Desember 2026, migrasi 0005: "", desktop, iphone, android, custom:<teks>
    pub images: PermissionState,                     // 7 Desember 2026, migrasi 0005
}
pub fn get_site_settings(url_or_host: String) -> Result<SiteSettings, CtError>;    // baris default bila belum ada
pub fn set_site_permission(url_or_host: String, permission: SitePermission, state: PermissionState) -> Result<(), CtError>;
pub fn list_site_settings() -> Result<Vec<SiteSettings>, CtError>;               // hanya situs dengan nilai bukan default
pub fn reset_site_settings(url_or_host: String) -> Result<(), CtError>;          // hapus baris; iklan kembali aktif
pub fn reset_all_site_settings() -> Result<(), CtError>;                         // Settings → Site settings → Reset all sites
pub fn site_permission(url: String, permission: SitePermission) -> PermissionState; // JNI (CtCore.sitePermission): nilai efektif, Default diselesaikan
pub fn set_site_user_agent(url_or_host: String, value: String) -> Result<(), CtError>; // dispatcher sites.setSiteUserAgent; nilai lain → InvalidInput
pub fn user_agent_presets() -> serde_json::Value;                                     // dispatcher sites.userAgentPresets: {iphone, android}
```

Terpasang 4 Desember 2026. JNI bertipe: `CtCore.sitePermission(url: String, permission: Int): Int` dengan `permission` = urutan `SitePermission` di atas (0 JavaScript … 6 Location, 7 ProtectedMedia, 8 Images) dan hasil 0/1/2 = `Default`/`Allow`/`Block`; lewat dispatcher: `sites.getSiteSettings`, `sites.setSitePermission`, `sites.listSiteSettings`, `sites.resetSiteSettings`, `sites.resetAllSiteSettings`, `sites.sitePermission`. `adblock.setSiteEnabled` menulis kolom `adblock_enabled` lewat `SiteService` yang sama.

`site_permission` menyelesaikan `Default` dengan `Settings`: `Javascript` → `javascript`, `Popups` → `popups`, `ThirdPartyCookies` → `third_party_cookies`, `Sound` → `sound`; `Camera`, `Microphone`, `Location`, `ProtectedMedia` tetap `Default` yang berarti "tanya". `Images`: `images = never` atau `data_saver = always` → `Block`; `images = wifi` atau `data_saver = mobile` tetap `Default` dan platform memutuskan dari jaringan (berbayar → blokir); selain itu `Allow`. Pilihan situs sendiri selalu menang. Alamat kosong memberi nilai untuk situs tanpa pilihan sendiri (label "default" di layar Site settings). User agent per situs tidak lewat `site_permission`: platform membaca `user_agent` dari `get_site_settings` (memori, tanpa I/O) sebelum navigasi; toggle Situs desktop di tab menang setelah diketuk. Dipanggil sinkron sebelum navigasi frame utama (JavaScript, cookie pihak ketiga) dan saat situs meminta izin, jadi lewat JNI bertipe.
```

### 6.12 `api::profiles` (ADR-35)

```rust
pub struct Profile { pub id: String, pub name: String, pub color: u8, pub tabs: u32 }
pub struct Profiles { pub active: String, pub max: u32, pub profiles: Vec<Profile> } // max = 5
pub fn list() -> Result<Profiles, CtError>;
pub fn create(id: String, name: String, color: u8) -> Result<Profile, CtError>; // id: UUID v4 huruf kecil dari app; nama 1–30 karakter; warna 0..5
pub fn update(id: String, name: String, color: u8) -> Result<Profile, CtError>; // nama "" hanya untuk "main"
pub fn switch(id: String) -> Result<(), CtError>;                              // simpan sesi profil lama dulu, muat sesi baru sesudahnya
pub fn delete(id: String) -> Result<(), CtError>;                              // "main" dan profil aktif ditolak
pub fn clear_others(types: Vec<String>) -> Result<(), CtError>;                // hapus data saat keluar untuk profil yang tidak aktif: history, tabs
```

Dispatcher: `profiles.list`, `profiles.create`, `profiles.update`, `profiles.switch`, `profiles.delete`, `profiles.clearOthers`. Riwayat, bookmark, omnibox, unduhan, izin situs, dan sesi tab selalu milik profil aktif. `saveSession` dengan `profile` yang bukan profil aktif ditolak, jadi simpan yang terlambat tidak masuk ke profil lain. Nilai yang tidak sah menghasilkan `InvalidInput`.

---

### 6.13 `api::capture` (20 Desember 2026)

Tangkapan layar satu halaman penuh (docs/superpowers/specs/2026-12-20-full-page-screenshot-design.md): yang sama di semua platform. Dispatcher: `capture.plan {width, height, density, max_pixels, max_side}`, `capture.scripts`.

```rust
pub struct Plan { pub width: u32, pub height: u32, pub scale: f64, pub cut: bool }   // piksel; cut: ujung halaman tidak ikut
pub struct Scripts { pub ready: &'static str, pub still: &'static str }              // ekspresi JavaScript, dipanggil dengan argumen di belakangnya
pub fn plan(width: f64, height: f64, density: f64, max_pixels: f64, max_side: f64) -> Plan;   // halaman panjang mengecil dulu sampai setengah tajam, baru dipotong
pub fn scripts() -> Scripts;
// ready (ms, back): menggulir halaman sekali; '' selama berjalan, lalu ukuran halaman. back: kembali ke tempat semula. Membungkus fetch dan XMLHttpRequest.send halaman selama itu, jadi di WebKit harus jalan di dunia halaman (.page)
// still (first, last, back): sebelum tiap layar; jawabannya:
//   'ready'   gambar layar ini
//   'soon'    halaman belum tahu ia digulir, atau gambar di layar sedang didekode: tanya lagi sebentar lagi (±20 ms)
//   'wait'    gambar atau latar CSS di layar belum datang: tanya lagi setelah ±100 ms
//   'moved'   ada yang bergeser dan tidak pasti apa: mulai lagi dari atas, paling banyak dua kali. Geseran yang pasti dikembalikan skrip sendiri
//   'longer'  di layar terakhir: ujung halaman pindah ke bawah, kurang dari dua layar. Teruskan sampai sana (atau mulai lagi), paling banyak tiga kali
//   ''        bukan halaman itu lagi
```

## 7. Endpoint admin — tidak berlaku

## 8. Skema bersama

Tipe data didefinisikan sekali di `rust/src/domain/model.rs` dan dipakai langsung oleh `api`, dengan `serde::Serialize`/`Deserialize` untuk dispatcher. Bentuk JSON: struct sebagai objek dengan nama field Rust (`snake_case`), enum tanpa data sebagai string (`"LastHour"`), enum berdata dengan tag eksternal (`{"Ready": {"rules": 1, ...}}`), `i64` sebagai angka JSON (aman sampai 2^53; id dan timestamp ms di bawahnya). `CtError` ada di `rust/src/api/dto.rs`. Kotlin mencerminkan tipe yang dipakai sebagai `data class` di `core/Model.kt`; tes kontrak (01 §7.2) memastikan bentuknya cocok.

---

## 9. Endpoint eksternal

### 9.1 Filter list

Daftar id, URL, preset, dan lisensi: katalog di 09 §3.2 (sumber kebenaran, `rust/assets/catalog.json`). Ukuran unduhan gzip terukur 3 November 2026: preset Standar 2,7 MB, Maksimal 5,2 MB (gzip -9, include sudah di-resolve, tanpa regional), sekali di first run; update berikutnya kebanyakan `304`.

Sub-file `!#include` diunduh dari origin yang sama dengan list induk (`https://ublockorigin.github.io/uAssets/filters/<file>`), dengan header kondisional yang sama.

Request dari `FilterFetcher` (`HttpURLConnection`, ADR-26):

```
GET <url>
Accept-Encoding: gzip
User-Agent: CTBrowser/<version> (+https://ctbrowser.com)
If-None-Match: <etag>                 (bila ada)
If-Modified-Since: <last_modified>    (bila ada)
```

| Respons | Tindakan |
|---|---|
| 200 | `apply_list(id, 200, body, etag, last_modified)`; bila hasilnya `NeedsIncludes`, unduh tiap URL lalu `apply_include` |
| 304 | `apply_list(id, 304, [], ...)` → `NotModified`, `last_checked_at` diperbarui |
| 4xx/5xx/timeout (20 s) | Catat `last_error`, coba lagi dengan backoff 1 jam, 4 jam, 24 jam |

List tidak dibundel di APK (ukuran) kecuali `starter.txt` kecil turunan EasyList/EasyPrivacy dengan atribusi (09 §3.6).

### 9.2 Saran pencarian

Dimatikan di incognito. Dikirim setelah debounce 150 ms dan ≥ 2 karakter.

| Mesin | URL saran | Format respons |
|---|---|---|
| DuckDuckGo (default) | `https://duckduckgo.com/ac/?q={q}&type=list` | `["q", ["s1","s2"]]` |
| Google | `https://suggestqueries.google.com/complete/search?client=firefox&q={q}` | `["q", ["s1","s2"]]` |
| Bing | `https://api.bing.com/osjson.aspx?query={q}` | `["q", ["s1","s2"]]` |
| Brave Search | `https://search.brave.com/api/suggest?q={q}` | `["q", ["s1","s2"]]` |

URL hasil pencarian:

| Mesin | URL |
|---|---|
| DuckDuckGo | `https://duckduckgo.com/?q={q}` |
| Google | `https://www.google.com/search?q={q}` |
| Bing | `https://www.bing.com/search?q={q}` |
| Brave Search | `https://search.brave.com/search?q={q}` |
| Startpage | `https://www.startpage.com/do/search?q={q}` |
| Ecosia | `https://www.ecosia.org/search?q={q}` |

Daftar ini ada di Rust (`app/omnibox/engines.rs`), satu sumber kebenaran.

---

## 10. Kanal native

### 10.1 Tanpa MethodChannel

Sejak ADR-24 tidak ada kanal Dart ↔ Kotlin. Fungsi yang dulu lewat `bi/downloads` dan `bi/device` (enqueue/query `DownloadManager`, RAM, share, browser default, profil incognito) adalah kelas Kotlin biasa (`DownloadGateway`, `DeviceInfo`, `TabStore`, 06 §3).

### 10.2 JNI (ADR-25)

Kelas `com.ctbrowser.core.CtCore`:

```kotlin
object CtCore {
    init { System.loadLibrary("ct_core") }
    // Hot path, dipanggil dari thread pemanggil (thread IO WebView atau UI untuk displayUrl)
    @JvmStatic external fun check(url: String, sourceUrl: String, isMainFrame: Boolean, accept: String?, tabId: Int): String? // null izinkan, "" blokir, data: URL redirect
    @JvmStatic external fun hostScript(url: String): String?      // null bila tidak ada yang disuntik
    @JvmStatic external fun cosmeticJson(url: String): String?    // CosmeticPayload JSON, jalur cadangan
    @JvmStatic external fun tabStats(tabId: Int): Long            // blocked << 32 | trackers
    @JvmStatic external fun resetTab(tabId: Int)
    @JvmStatic external fun displayUrl(url: String): String       // DisplayUrl JSON
    @JvmStatic external fun classifyInput(text: String): String   // InputKind JSON (Enter di omnibox)
    @JvmStatic external fun isBookmarked(url: String): Boolean    // bintang menu
    @JvmStatic external fun isSiteEnabled(url: String): Boolean   // lembar shield dan info situs
    @JvmStatic external fun checkNavigation(url: String): String? // null jalan, "" diblokir, atau URL tanpa parameter pelacak (09 §3.7), minggu 17
    @JvmStatic external fun checkPopup(url: String, opener: String, tabId: Int): Boolean // pop-up iklan yang ditutup (09 §3.7), minggu 17
    @JvmStatic external fun sitePermission(url: String, permission: Int): Int // urutan SitePermission → PermissionState (6.9), minggu 14
    // Body filter list dalam byte[] (megabyte), bukan JSON
    @JvmStatic external fun applyList(id: String, status: Int, body: ByteArray?, etag: String?, lastModified: String?): String
    @JvmStatic external fun applyInclude(id: String, url: String, body: ByteArray?): String
    // Init dan dispatcher
    @JvmStatic external fun initCore(configJson: String): String  // {"ok": InitResult} / {"err": ...}
    @JvmStatic external fun call(method: String, argsJson: String): String
}
```

Rust di `rust/src/platform/android/hot.rs` (pintu `call` meneruskan ke `rust/src/platform/dispatch.rs`), nama simbol `Java_com_ctbrowser_core_CtCore_<nama>`. Setiap fungsi dibungkus `catch_unwind`: panic di hot path → izinkan (null), di dispatcher → `{"err":{"kind":"Panic"}}`. `check` membangun `RequestInfo` yang sama dengan `check_request`, jadi keputusan identik; tes kontrak `rust/tests/dispatch.rs` memeriksa setiap method dispatcher dan kesesuaian `check` dengan `check_request` pada korpus fixture.

Kelas JNI era Flutter (`com.ctbrowser.CtCore`: `check`, `resetTab`, `hostScript`, `cosmeticJson`) dihapus 4 Desember 2026 bersama host Flutter dan `legacy.rs`; hanya paket `core` di atas yang tersisa.

### 10.3 Kanal WebView ↔ app

| Kanal | Mekanisme | Arah dan isi | Batas |
|---|---|---|---|
| Skrip host | `WebViewCompat.addDocumentStartJavaScript` per origin | App → halaman: CSS host + scriptlet (06 §8.3) | Hanya origin yang sedang dinavigasi |
| `ctGeneric` | `WebViewCompat.addWebMessageListener`, origin `http(s)://*` | Halaman → app: `{href, classes[], ids[]}`; jawaban CSS lewat `evaluateJavascript` | ≤ 500 item per daftar, tiap nama ≤ 256 karakter, URL ≤ 2.048 |
| `ctMeta` | `WebViewCompat.addWebMessageListener` | Halaman → app: `{themeColor, dirtyForm}` (warna toolbar, perlindungan pembekuan 09 §2.3) | Nilai divalidasi tipe dan panjang |
| `__ctNative.cosmetic(url)` | `@JavascriptInterface`, satu-satunya | Halaman → app, sinkron, hanya baca: payload kosmetik untuk URL itu | Hanya untuk skrip cadangan redirect (07 §4.1) |

Semua argumen dari halaman divalidasi (tipe, panjang) sebelum diteruskan ke Rust (07 §4).
