# 04 · Services

Versi 1.12 · 19 Desember 2026 · berjalan (§4.2, §4.5, §9: hemat data; versi 1.11 — §9b: profil; versi 1.10 — rebrand CTBrowser, docs/decisions/2026-12-07-rebrand-ctbrowser.md: crate `ct_core`, `CtError`; versi 1.9 — §2: `Cargo.toml` tanpa `embedded-domain-resolver`, `addr` pindah ke dev-dependency; versi 1.8 — `check_navigation` minggu 17; versi 1.7 — Reading list, simpan offline, mode baca terpasang minggu 16; versi 1.6 — `PageActions`, sesi dengan tab tertutup; versi 1.5 — `SiteService` dan `PermissionBroker` terpasang; versi 1.4 — history per hari, log lewat liblog, FRB dihapus; versi 1.3 — koordinator klien pindah ke Kotlin, bridge JNI, ADR-24 sampai ADR-26; `SiteService`, `SecureDnsProxy`, `PermissionBroker`; versi 1.2 — Fase 1 selesai; versi 1.1 — Fase 0; versi 1.0 — draf)

Service adalah lapisan `app/` di crate `ct_core` (Rust) ditambah beberapa koordinator di app Kotlin yang mengurus hal yang hanya bisa dilakukan platform (jaringan, WebView, siklus hidup app). Kontrak publiknya di dokumen 03; dokumen ini menjelaskan isinya.

---

## 1. Peta service

```mermaid
flowchart LR
  subgraph Kotlin["App Kotlin"]
    FUC[FilterUpdateCoordinator]
    RI[FastInterceptor]
    CI[HostScripts]
    TMM[TabStore]
    DG[DownloadGateway]
  end
  subgraph Rust["ct_core::app"]
    AS[AdblockService]
    FS[FilterService]
    HS[HistoryService]
    BS[BookmarkService]
    OS[OmniboxService]
    DS[DownloadService]
    SS[SettingsService]
    ST[StatsService]
    SI[SiteService]
  end
  subgraph Infra["ct_core::infra"]
    EH[ArcSwapOption Engine<br/>milik AdblockService]
    FST[FsFilterStore]
    SQL[(SQLite repos)]
  end
  FUC --> FS --> FST
  FS -- install --> AS
  RI --> AS --> EH
  CI --> AS
  AS --> ST --> SQL
  HS --> SQL
  BS --> SQL
  OS --> SQL
  DS --> SQL
  SS --> SQL
  SI --> SQL
  RI --> SI
  DG --> DS
```

| Service | Lapisan | Tanggung jawab | Thread |
|---|---|---|---|
| `AdblockService` | Rust | Keputusan blokir, CSS kosmetik, allowlist, penghitung | Pemanggil (sync) |
| `FilterService` | Rust | Daftar list, rencana update, validasi, build dan serialisasi engine | `CoreExecutor` (dipanggil dari Kotlin) |
| `HistoryService` | Rust | Catat kunjungan (batch), cari, hapus, purge | Writer thread |
| `BookmarkService` | Rust | Pohon bookmark, cache URL ter-bookmark | Thread pool |
| `OmniboxService` | Rust | Klasifikasi input, saran lokal, URL pencarian | Sync / thread pool |
| `DownloadService` | Rust | Catatan unduhan, nama file | Thread pool |
| `SettingsService` | Rust | Pengaturan, sesi tab | Thread pool |
| `StatsService` | Rust | Penghitung atomik → `stats_daily` | Flush tiap 5 detik |
| `SiteService` | Rust | Pengaturan dan izin per situs, nilai efektif dengan default dari `Settings` (minggu 14) | Sync (cache) / `CoreExecutor` |
| `FilterUpdateCoordinator` | Kotlin | Kapan cek update, eksekusi GET, panggil `apply_list`/`rebuild_engine` | Thread HTTP + `CoreExecutor` |
| `FastInterceptor` | Kotlin | `shouldInterceptRequest` → JNI `check` | Thread IO WebView |
| `HostScripts` | Kotlin | Skrip dokumen per host, skrip cadangan, `ctGeneric` | UI thread (JNI sync), jawaban generik di `CoreExecutor` |
| `TabStore` | Kotlin | Batas tab hidup, pembekuan, respons `onTrimMemory` | UI thread |
| `DownloadGateway` | Kotlin | Enqueue/query `DownloadManager` | UI thread + receiver sistem |
| `SecureDnsProxy` | Kotlin | Proxy CONNECT lokal + resolver DoH (ADR-22, minggu 14) | Thread proxy sendiri |
| `PermissionBroker` | Kotlin | Izin situs (kamera, mikrofon, lokasi) dan izin runtime Android (ada sejak minggu 14) | UI thread |

---

## 2. Struktur crate `ct_core`

```
rust/
├── assets/
│   ├── catalog.json        # katalog list 09 §3.2, dibangkitkan tool/make_catalog.py dari assets.json uBO
│   ├── starter.txt         # 124 domain jaringan iklan/pelacak, dibangkitkan tool/make_starter.py
│   └── exceptions.txt      # perbaikan darurat, dimuat terakhir
├── src/
│   ├── lib.rs
│   ├── api/                # dokumen 03: init, adblock, filters, history, bookmarks, omnibox, downloads, settings, dto (CtError)
│   ├── app/
│   │   ├── mod.rs          # AppContext, init, thread latar (flush stats 5 s, purge history)
│   │   ├── adblock.rs      # AdblockService
│   │   ├── filters.rs      # FilterService + katalog
│   │   ├── history.rs      # HistoryService + writer thread
│   │   ├── bookmarks.rs    # BookmarkService + import/ekspor Netscape
│   │   ├── omnibox/{mod.rs, classify.rs, engines.rs, rank.rs}
│   │   ├── downloads.rs    # DownloadService + suggest_file_name
│   │   ├── settings.rs     # + sesi tab, grup, tab tertutup (minggu 15–16)
│   │   ├── sites.rs        # SiteService (minggu 14)
│   │   └── stats.rs
│   ├── domain/
│   │   ├── error.rs        # DomainError (thiserror)
│   │   ├── model.rs        # semua tipe yang juga menyeberang bridge (03 §8), serde
│   │   ├── ports.rs        # trait HistoryRepo, BookmarkRepo, FilterRepo, SettingsRepo, StatsRepo, DownloadRepo, FilterStore
│   │   ├── time.rs         # now_ms, day_key (yyyymmdd dengan offset UTC)
│   │   └── url.rs          # normalize, display_host, registrable_domain (PSL lewat addr)
│   ├── infra/
│   │   ├── sqlite/{mod.rs, migrations/0001_init.sql, *_repo.rs}   # Db: satu koneksi tulis + satu baca (WAL)
│   │   ├── adblock/{mod.rs, kind.rs, cosmetic_cache.rs}           # ADBLOCK_VERSION, tebak tipe, cache exceptions
│   │   └── fs/{mod.rs, filter_store.rs}                           # write_atomic, FsFilterStore
│   └── platform/           # dispatch.rs (JSON, ADR-25); android/hot.rs (JNI bertipe + call), android/logcat.rs (log → liblog)
├── examples/
│   ├── fase0_spike.rs      # build/serialize/latensi engine mentah (Fase 0)
│   └── bench_check.rs      # latensi AdblockService::check (Fase 1)
└── tests/                  # adblock, filters, history, bookmarks, omnibox, storage, engine_sync + fixtures/
```

`rust/Cargo.toml` (bentuk sejak 4 Desember 2026, tanpa `flutter_rust_bridge`):

```toml
[package]
name = "ct_core"
version = "0.1.0"
edition = "2021"

[lib]
crate-type = ["cdylib", "staticlib", "rlib"]   # rlib untuk rust/examples dan rust/tests

[dependencies]
adblock = { version = "0.13.5", default-features = false, features = ["full-regex-handling"] }  # domain: domain::psl
base64 = "0.22.1"           # sudah ikut lewat adblock
anyhow = "1.0.104"
arc-swap = "1.9.3"
log = "0.4.35"
parking_lot = "0.12.5"
serde = { version = "1.0.229", features = ["derive"] }
serde_json = "1.0.154"
sha2 = "0.11.1"
thiserror = "2.0.21"
url = "2.5.8"
percent-encoding = "2.3.2"  # sudah ikut lewat url

[target.'cfg(not(any(target_os = "ios", target_os = "macos")))'.dependencies]
rusqlite = { version = "0.41.1", features = ["bundled"] }

[target.'cfg(any(target_os = "ios", target_os = "macos"))'.dependencies]
rusqlite = { version = "0.41.1" }                # SQLite sistem
# Fase 8: adblock dengan fitur tambahan "content-blocking"

[target.'cfg(target_os = "android")'.dependencies]
jni = { version = "0.22.4", default-features = false }  # seluruh bridge Android (ADR-25)

[dev-dependencies]
static_assertions = "1.1.0"
addr = "0.15.6"             # tests/psl.rs: paritas domain::psl dengan crate psl

[profile.release]
opt-level = "s"           # ADR-14
lto = "fat"
codegen-units = 1
strip = true
panic = "unwind"          # ADR-11

[profile.dev]
debug = false             # .so debug kecil untuk emulator (01 §7.3)
strip = "debuginfo"
```

Status 4 Desember 2026: semua baris di atas ada di `rust/Cargo.toml`; FRB sudah dihapus. Log ke logcat tidak memakai crate: `platform/android/logcat.rs` memanggil `__android_log_write` dari `liblog` NDK. Baris bertanda fase ditambahkan saat fase itu dimulai dan versinya ditulis ke 00 §3.3.

---

## 3. AdblockService

### 3.1 Tanggung jawab

- Memegang engine aktif di `ArcSwapOption<Engine>`.
- `check(&RequestInfo) -> Verdict` untuk hot path (target p99 < 50 µs di Rust, 09 §8.2).
- `cosmetic(url)` dan `hidden(url, classes, ids)` untuk CSS.
- Allowlist host di `ArcSwap<HashSet<String>>` (disalin-saat-tulis; perubahan jarang).
- Penghitung per tab di `Mutex<HashMap<u32, TabStats>>` (dikunci hanya untuk increment; diganti slot `AtomicU32` per tab bila profiler menunjukkan kontensi). Total harian di `StatsService` (§9).

### 3.2 Contoh kode: engine holder dan pemeriksaan request

Kode di bawah adalah inti `check`. Versi di repo menambah satu langkah sebelum matching: `page_excepted`. Sebuah halaman dibebaskan bila exception cocok dengan dokumennya (`@@||situs^$document`, semantik uBO yang diikuti `adblock`, uBlock-issues#1501). Pemeriksaannya `check_network_request_subset(request document, false, true)`, sekali per URL halaman, dengan cache 16 entri yang dikosongkan saat engine diganti. Aturan yang sama juga mematikan CSS kosmetik di halaman itu.

Navigasi frame utama tidak lewat `check` (frame utama selalu `Allow` di sana) tetapi lewat `check_navigation` (minggu 17, 09 §3.7): `Request::new(url, url, "document", "GET")` lalu `check_network_request`. `should_block()` berarti halaman diblokir (aturan host `||situs^` tanpa tipe berlaku juga untuk dokumen di `adblock`, seperti strict blocking uBO, ditambah aturan `$document`); bila tidak, `rewritten_url` dari aturan `removeparam` menjadi `Rewrite`. Tes: `rust/tests/adblock.rs` (`navigations_are_blocked_or_cleaned`).

Pop-up (minggu 17, 09 §3.7): `adblock` 0.13.5 membuang aturan `$popup`, jadi `rebuild` mengumpulkan host dari aturan `||host^$popup` (`infra::adblock::popup::popup_hosts`, hanya baris yang memuat "popup" disimpan sementara, jadi list tidak dipegang dua kali) dan menyimpannya di `EngineMeta.popup_hosts`. `engine.meta.json` tanpa field itu dianggap usang dan engine dibangun ulang saat start. `check_popup(url, opener, tab_id)` memeriksa host dan domain di atasnya terhadap set itu, lalu `check_navigation`; situs pembuka menentukan apakah adblock berlaku. Tes: `rust/tests/adblock.rs` (`popup_ads_are_closed`), `rust/tests/filters.rs` (`popup_rules_survive_the_engine_cache`).

`rust/src/app/adblock.rs`:

```rust
use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use adblock::request::Request;
use adblock::Engine;
use arc_swap::{ArcSwap, ArcSwapOption};

use crate::domain::url::registrable_domain;
use crate::infra::adblock::kind::{guess_kind, ResourceKind};

pub struct RequestInfo<'a> {
    pub url: &'a str,
    pub source_url: &'a str,
    pub is_main_frame: bool,
    pub accept: Option<&'a str>,
    pub tab_id: u32,
}

pub enum Verdict {
    Allow,
    Block,
    Redirect { data_url: String },
    Rewrite { url: String },
}

pub struct AdblockService {
    engine: ArcSwapOption<Engine>,
    allowlist: ArcSwap<HashSet<String>>,
    enabled: AtomicBool,
    stats: crate::app::stats::StatsService,
}

impl AdblockService {
    pub fn install(&self, engine: Engine) {
        self.engine.store(Some(Arc::new(engine)));
    }

    pub fn check(&self, req: &RequestInfo) -> Verdict {
        if !self.enabled.load(Ordering::Relaxed) || req.is_main_frame {
            return Verdict::Allow;
        }
        let guard = self.engine.load();
        let Some(engine) = guard.as_deref() else {
            return Verdict::Allow;
        };
        if let Some(site) = registrable_domain(req.source_url) {
            if self.allowlist.load().contains(site) {
                return Verdict::Allow;
            }
        }

        let kind = guess_kind(req.url, req.accept);
        let Ok(request) = Request::new(req.url, req.source_url, kind.as_adblock_str(), "GET") else {
            return Verdict::Allow;
        };
        let result = engine.check_network_request(&request);

        if result.should_block() {
            self.stats.blocked(req.tab_id, kind);
            return match result.redirect {
                Some(data_url) => Verdict::Redirect { data_url },
                None => Verdict::Block,
            };
        }
        match result.rewritten_url {
            Some(url) => Verdict::Rewrite { url },
            None => Verdict::Allow,
        }
    }
}

#[cfg(test)]
static_assertions::assert_impl_all!(Engine: Send, Sync); // ADR-04: `cargo test` gagal kompilasi bila fitur single-thread aktif
```

Catatan API `adblock` 0.13.5 (dicek dari source crate 3 November 2026):

| API | Bentuk |
|---|---|
| Membangun | `FilterSet::new(debug: bool)`, `set.add_filter_list(text: String, ParseOptions)`, `Engine::new_with_filter_set(set)` |
| Memeriksa | `Request::new(url, source_url, request_type, method) -> Result<Request, RequestError>`, `engine.check_network_request(&request) -> BlockerResult` |
| Keputusan | `BlockerResult::should_block()`, field `redirect: Option<String>`, `rewritten_url: Option<String>`, `important`, `filter`, `exception` |
| Kosmetik | `engine.url_cosmetic_resources(url) -> UrlSpecificResources { hide_selectors, procedural_actions, exceptions, injected_script, generichide }`, `engine.hidden_class_id_selectors(classes, ids, &exceptions) -> Vec<String>` |
| Serialisasi | `engine.serialize() -> Vec<u8>`, `engine.deserialize(&[u8]) -> Result<(), DeserializationError>` (pada `Engine::default()`) |
| Resource redirect/scriptlet | `engine.use_resources(impl IntoIterator<Item = Resource>)` — Fase 2 (ADR-15) |

### 3.3 Contoh kode: CSS kosmetik

```rust
impl AdblockService {
    pub fn cosmetic(&self, url: &str) -> CosmeticPayload {
        let guard = self.engine.load();
        let Some(engine) = guard.as_deref() else { return CosmeticPayload::default() };
        if !self.cosmetic_allowed(url) { return CosmeticPayload::default(); }

        let res = engine.url_cosmetic_resources(url);
        self.cosmetic_cache.remember(url, res.exceptions.clone()); // LRU 32 host, untuk hidden()
        CosmeticPayload {
            css: hide_rule(res.hide_selectors.iter()),
            script: res.injected_script,          // kosong sampai resource dimuat (Fase 2)
            generichide: res.generichide,
        }
    }

    pub fn hidden(&self, url: &str, classes: &[String], ids: &[String]) -> String {
        let guard = self.engine.load();
        let Some(engine) = guard.as_deref() else { return String::new() };
        let exceptions = self.cosmetic_cache.exceptions_for(url);
        let selectors = engine.hidden_class_id_selectors(
            classes.iter().take(500),
            ids.iter().take(500),
            &exceptions,
        );
        hide_rule(selectors.iter())
    }
}

/// Satu aturan per 1.000 selector: satu selector tidak valid tidak membatalkan seluruh blok.
fn hide_rule<'a>(selectors: impl Iterator<Item = &'a String>) -> String {
    let mut out = String::new();
    let all: Vec<&String> = selectors.collect();
    for chunk in all.chunks(1000) {
        out.push_str(&chunk.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(","));
        out.push_str("{display:none!important}\n");
    }
    out
}
```

`procedural_actions` (`:has-text`, `:upward`, dll.) diabaikan di MVP (backlog, 09 §3.1). Scriptlet dan redirect resource masuk Fase 2 (ADR-15).

### 3.4 Memuat engine saat startup

Dipanggil oleh `api::adblock::load_engine`, diimplementasikan di `FilterService` karena butuh `FsFilterStore`.

```rust
// FilterService
pub fn load_engine(&self) -> Result<EngineStatus, CtError> {
    match self.store.read_engine_dat()? {
        Some((bytes, meta)) if meta.crate_version == ADBLOCK_VERSION => {
            let mut engine = Engine::default();
            match engine.deserialize(&bytes) {
                Ok(()) => { self.adblock.install(engine); return Ok(EngineStatus::ready(&meta)); }
                Err(e) => log::warn!("engine.dat rejected: {e:?}"),   // korup → bangun ulang
            }
        }
        _ => {}
    }
    if self.store.has_any_list()? {
        return self.rebuild();                    // versi crate berubah: bangun ulang dari lists/*.txt
    }
    self.adblock.install(build_from_text(STARTER_LIST)); // include_str!("../../assets/starter.txt")
    Ok(EngineStatus::Starter { rules: STARTER_RULES })
}
```

`ADBLOCK_VERSION` = `"0.13.5"` dari konstanta build (`env!` lewat `build.rs` membaca `Cargo.lock`).

### 3.5 Kegagalan dan tes

| Kegagalan | Perilaku |
|---|---|
| Engine belum siap | `Allow` semua; shield menampilkan "Loading" |
| `engine.dat` korup | Dibangun ulang dari list; bila list juga tidak ada, starter |
| URL tidak bisa diparse | `Allow` |
| Panic di dalam `adblock` | Ditangkap `catch_unwind` di fungsi JNI → `Allow` dan dicatat ke `logs/panic.log` |

Tes: `rust/tests/adblock.rs` memakai `rust/tests/fixtures/adblock_fixture.txt`. Isinya 32 kasus tertulis di `rust/tests/fixtures/adblock_cases.tsv` (exception `@@`, `$third-party`, `$domain=`, `$important`, tipe resource, `$document`, URL rusak) ditambah 111 kasus bangkitan (host × tipe × halaman, plus frame utama), sakelar dan allowlist, kosmetik spesifik/generik/exception, statistik per tab, dan engine kosong. Benchmark: `rust/examples/bench_check.rs` dengan korpus Fase 0 (`tool/bench/`), dijalankan di perangkat lewat `adb`; hasil Redmi Note 8 di 03 §6.2.

---

## 4. FilterService

### 4.1 Tanggung jawab

Mengetahui list apa yang aktif, kapan harus diperbarui, memvalidasi teks yang diunduh app, menyimpannya secara atomik, membangun engine, dan menyerialisasinya.

### 4.2 Rencana update

```rust
pub fn plan_update(&self, force: bool, hold: bool) -> Result<Vec<FetchPlan>> { // hold: hemat data menahan
    let now = now_ms();
    Ok(self.repo.enabled_lists()?
        .into_iter()
        .filter(|l| force || l.last_checked_at.map_or(true, |t| now - t > l.expires_hours as i64 * 3_600_000))
        .filter(|l| force || l.backoff_until.map_or(true, |t| now >= t))
        .filter(|l| force || !hold || l.last_checked_at.is_none())   // tanpa list itu tidak ada yang diblokir
        .map(|l| FetchPlan { id: l.id, url: l.url, if_none_match: l.etag, if_modified_since: l.last_modified })
        .collect())
}
```

`expires_hours` dibaca dari header list `! Expires: 4 days` saat diterapkan (minimum 24 jam, maksimum 14 hari, default 96 jam).

### 4.3 Validasi `apply_list`

1. `status == 304` → `NotModified`.
2. Baris `!#include <path>`: `path` harus relatif, tanpa `..`, dan diselesaikan terhadap URL list induk (origin sama). Bila ada, teks induk disimpan sementara sebagai `lists/<id>.parts/_root.txt` dan hasilnya `NeedsIncludes { urls }`. `apply_include` menyimpan tiap sub-file ke `lists/<id>.parts/`; setelah semua lengkap, sub-file disisipkan di posisi direktifnya, digabung menjadi `lists/<id>.txt`, lalu langkah 3–6 berjalan. Include bersarang tidak di-resolve (sama dengan uBO).
3. Ukuran ≤ 15 MB per file, UTF-8 valid (byte tak valid diganti, bukan ditolak).
4. Format ABP/uBO/AdGuard: ada baris komentar `!` atau header `[Adblock` di 20 baris pertama. List format hosts tidak dipakai (katalog memilih varian ABP, mis. Peter Lowe `hostformat=adblockplus`).
5. Jumlah aturan ≥ 10% dari jumlah sebelumnya (melindungi dari respons terpotong atau halaman error yang lolos sebagai 200).
6. Tulis ke `lists/<id>.txt.tmp`, `fsync`, `rename` ke `lists/<id>.txt`. Perbarui `filter_lists` (etag, sha256, rule_count, waktu).

### 4.4 Build engine

```rust
pub fn rebuild(&self) -> Result<EngineStatus> {
    let _guard = self.build_lock.try_lock().ok_or(CtError::Engine("build in progress".into()))?;
    let started = Instant::now();
    let mut set = FilterSet::new(false);                       // debug=false: hemat memori
    let mut lists = 0;
    for list in self.repo.enabled_lists()? {
        if let Some(text) = self.store.read_list(&list.id)? {
            set.add_filter_list(text, ParseOptions::default());
            lists += 1;
        }
    }
    let engine = Engine::new_with_filter_set(set);
    let bytes = engine.serialize();
    self.store.write_engine_dat(&bytes, &EngineMeta::new(ADBLOCK_VERSION, lists, sha256(&bytes)))?; // atomik
    self.adblock.install(engine);
    let rules = self.repo.enabled_rule_count()?;                // jumlah filter_lists.rule_count
    Ok(EngineStatus::Ready { rules, lists, built_at_ms: now_ms() })
}
```

Build berjalan di `CoreExecutor` (bukan UI thread). Terukur Fase 0 di Redmi Note 8 (Snapdragon 665): 505 ms (Standar), 863 ms (Maksimal), puncak RSS build + 25 / + 43 MB. Selama build engine lama tetap melayani.

Untuk iOS (Fase 8) serta desktop macOS dan Linux (Fase 9, ADR-31) `FilterService` juga mengekspor `content_blocking_json()` dengan fitur `content-blocking`, dipecah per 50.000 aturan (09 §3.8).

### 4.5 Koordinator Kotlin

`FilterUpdateCoordinator`:

| Pemicu | Tindakan |
|---|---|
| Frame pertama selesai + 2 detik, `first_run == true` | `plan_update(force: true)`, unduh semua paralel (maks 3), `rebuild_engine` sekali di akhir |
| App kembali ke foreground, cek terakhir > 6 jam | `plan_update(false)` |
| Pengguna menekan "Update now" | `plan_update(true)` |
| Hemat data menahan (`Settings::saves_data(metered)`) | `plan_update(false, metered)` hanya memberi list yang belum pernah diambil; "Update now" tetap mengambil semua |

Status ditampilkan di Pengaturan → Ad blocking (jumlah aturan, waktu update, error per list).

---

## 5. HistoryService

- `record_visit` memasukkan ke antrean `std::sync::mpsc` yang dibaca writer thread; flush tiap 1 detik atau 20 entri (02 §6). Writer menggabungkan entri URL sama dalam satu batch, lalu `INSERT ... ON CONFLICT(url) DO UPDATE SET visit_count = visit_count + 1, last_visit_at = ?, title = COALESCE(NULLIF(?, ''), title)` dan `INSERT INTO visits`.
- `list` mengembalikan satu baris per halaman per hari lokal: kunjungan terbaru halaman itu pada hari itu, terbaru dulu. Hari = `(visited_at + utc_offset_ms).div_euclid(86_400_000)` dengan offset dari `CoreConfig.utc_offset_minutes`. Untuk halaman lanjutan (`before_ms`), halaman yang sudah tampil di hari yang sama sebelum batas itu tidak diulang. Pemulihan tab, Undo, dan tab beku tidak membuat kunjungan baru (06 §8.1).
- Normalisasi URL (`domain::url::NormalizedUrl`): hapus fragment, host huruf kecil, hapus port default, pertahankan query. URL `about:`, `data:`, `blob:`, `javascript:`, `file:` tidak dicatat.
- Redirect: hanya URL akhir yang dicatat, dengan `transition = Redirect`. URL awal tidak dicatat.
- Purge (02 §12) sekali sehari di writer thread saat idle.
- Tes: dedup, normalisasi, purge, clear per rentang, penolakan incognito.

## 6. BookmarkService

- Pohon dengan `position` bercelah 1024; `move_bookmark` menghitung posisi di antara tetangga, renumber folder bila celah habis.
- Cache `HashSet<String>` URL ter-bookmark di memori untuk `is_bookmarked` sync (bintang di menu tanpa round-trip, JNI bertipe).
- Import/ekspor format Netscape Bookmark File (minggu 14), parser sederhana berbasis tag `<DT><A HREF=...>` dan `<DT><H3>`.
- Reading list (terpasang minggu 16, `app/bookmarks.rs`): folder khusus dari `schema_meta('reading_list_folder')` (id di-cache di `RwLock`), dibuat oleh `add_to_reading_list` pertama, disaring dari pohon biasa, ekspor HTML, cache URL bintang dan `find_bookmark`; `add_to_reading_list` menyetel `unread = 1` dan posisi teratas; URL yang sudah di-bookmark di folder lain ditolak (`InvalidInput`); `add_bookmark` untuk URL yang menunggu di Reading list memindahkannya keluar (jadi bookmark biasa); `set_read` dipanggil app saat halaman dibuka dari layar Reading list (ketuk atau "Open in new tab").
- Tes (`rust/tests/bookmarks.rs`, `rust/tests/dispatch.rs`): folder dibuat saat pertama dipakai dan tidak muncul di `list_children(None)`, `list_folders()`, ekspor dan bintang; URL yang sudah di-bookmark ditolak; urutan belum dibaca dulu; bookmark memindahkan URL keluar dari Reading list; folder ditemukan lagi setelah restart.

## 7. OmniboxService

- `classify_input` — aturan di 09 §4.1, murni string, tanpa DB.
- `local_suggestions` — FTS5 + ranking frecency (02 §4) + pencocokan prefiks host untuk `inline_completion`.
- `suggest_request_url` / `parse_remote_suggestions` — app melakukan GET (`Http`), Rust membangun URL dan mem-parse respons, jadi daftar mesin dan format hanya di satu tempat (03 §9.2).
- Penggabungan akhir di Kotlin (`OmniboxStore`): lokal dulu (≤ 5 ms), saran jarak jauh menyusul tanpa menggeser item yang sedang disentuh.

## 8. DownloadService

- `suggest_file_name`: urutan `Content-Disposition` (`filename*=` RFC 5987, lalu `filename=`), segmen terakhir path URL, lalu `download` + ekstensi dari MIME. Karakter `/ \ : * ? " < > |` dan kontrol diganti `_`, panjang ≤ 120 karakter.
- Catatan di SQLite; status sebenarnya dari `DownloadManager` (ADR-09). `DownloadsStore` meminta `query` hanya saat layar unduhan terbuka atau ada unduhan berjalan (polling 1 detik, berhenti saat tidak ada yang berjalan).

## 9. SettingsService dan StatsService

- Settings disimpan sebagai JSON per kunci; perubahan `adblock`/`cosmetic` langsung diteruskan ke `AdblockService` (atomik); perubahan default situs (`javascript`, `popups`, `third_party_cookies`, `sound`) membatalkan cache `SiteService`.
- Validasi `save_settings` (`app/settings.rs::validate`): `secure_dns` = `off`, nama resolver (`SECURE_DNS_RESOLVERS`) atau URL `https://` dengan host, ≤ 2048 karakter, tanpa spasi (ada); `download_wifi_only_mb` ≤ 100 000 (ada); minggu 16: `text_zoom` 50–300, `homepage` kosong atau URL http(s) ternormalisasi, `toolbar_shortcut` dari daftar tetap. Hemat data (19 Desember 2026): `data_saver` = `off`, `mobile`, atau `always`. Nilai lama yang tidak lolos dikembalikan ke default saat start. Bahasa app tidak divalidasi di Rust karena disimpan Android (03 §6.8).
- Hemat data (ADR-36): `Settings::saves_data(metered)` satu-satunya aturan kapan menahan; `app/video.js` dengan `app/images.js` di dalamnya (19,7 KB tanpa komentarnya, 6,8 KB terkompres) skrip yang menahan video dan suara dan memberi setiap gambar yang ditahan sebuah kotak (docs/superpowers/specs/2026-12-31-image-boxes-design.md), dipasang platform di setiap frame sebelum skrip halaman. Situs dengan Images = Allow diloloskan, gambar dan videonya (menu › Tampilkan semua di situs ini, 31 Desember 2026): skrip menamai situs itu dan diam di halamannya. Apa yang dihitung sebagai ketukan ada di docs/superpowers/specs/2026-12-19-data-saver-design.md. Tes: `rust/tests/data_saver.rs`; perilaku skripnya diuji dengan sentuhan asli per platform (06 §8.9, 09 §11.8).
- Sesi (minggu 15, grup dipakai minggu 16): `save_session` menulis tab terbuka, ≤ 10 tab tertutup terbaru (`closed_at`), dan grup yang masih punya tab dalam satu transaksi; `load_session` membaca `tab_session` versi lama tanpa kolom baru sebagai tab tanpa grup.
- `StatsService` memakai penghitung atomik di memori, flush ke `stats_daily` tiap 5 detik bila ada perubahan. Hari dihitung dengan `CoreConfig.utc_offset_minutes` (jam perangkat). `trackers` = request terblokir yang tidak tampil (XHR, websocket, ping, lainnya). `held` = gambar dan video yang ditahan hemat data, dihitung skrip halaman sekali per elemen dan dikirim sebagai jumlah saja, tanpa alamat (docs/superpowers/specs/2026-12-31-site-report-and-week-design.md). Estimasi byte dihemat memakai rata-rata per tipe (script 24 KB, image 18 KB, lainnya 4 KB), diberi label "estimated" di UI.

---

## 9a. SiteService (minggu 14)

- Satu baris `site_settings` per domain terdaftar (02 §2.3); `adblock_enabled`/`cosmetic_enabled` tetap dipakai `AdblockService` lewat repo yang sama.
- Cache `RwLock<HashMap<String, SiteSettings>>` berisi hanya situs dengan nilai bukan default, dimuat saat init (jumlahnya kecil), sehingga `site_permission` sync tanpa I/O (JNI bertipe, 03 §6.9).
- `site_permission(url, p)`: ambil domain terdaftar → baris cache atau default → `Default` diganti nilai `Settings` untuk JavaScript, pop-up, cookie pihak ketiga, suara, dan untuk gambar dari `images` bersama `data_saver` (03 §6.9); kamera, mikrofon, lokasi tetap `Default` ("tanya").
- Clear browsing data tidak menghapus `site_settings`; "Reset" per situs dan "Reset all" ada di Settings → Site settings.
- Terpasang 4 Desember 2026 (`app/sites.rs`): cache memuat semua baris; baris yang kembali ke default dihapus dari tabel; allowlist `AdblockService` dibangun dari `SiteService::disabled()` saat start dan dijaga sinkron oleh `set_site_enabled`, `reset_site_settings`, `reset_all_site_settings`. Tes di `rust/tests/sites.rs` (migrasi v1, domain terdaftar, penyelesaian default, baris dan restart).
- Tes: domain terdaftar (`m.a.example` dan `a.example` satu baris), penyelesaian default, cache diperbarui setelah set/reset.

## 9b. Profil (ADR-35)

- `app/profiles.rs`: `ProfileData` memegang service yang datanya milik satu profil (history, bookmark, omnibox, unduhan, situs, sesi). `AppContext` menyimpannya di `ArcSwap`, jadi pindah profil menukar satu penunjuk. Engine adblock, filter list, pengaturan, statistik, dan skrip pengguna tetap satu untuk semua profil.
- `switch_profile`: buka database tujuan dulu, flush history profil lama, tandai aktif di `ct.db` utama, ganti allowlist adblock, lalu tukar. Bila database tujuan tidak bisa dibuka, profil lama tetap aktif.
- Maksimal 5 profil. Utama tidak bisa dihapus; profil aktif harus ditinggalkan dulu.
- `with_downloads(profile, …)` membuka database profil lain untuk satu panggilan, karena unduhan dapat selesai setelah pindah profil.
- Tes: `rust/tests/profiles.rs`.

## 10. Service sisi klien lainnya (Kotlin)

| Service | Inti |
|---|---|
| `FastInterceptor` | 06 §8.2 — memanggil JNI `check` di thread IO WebView, mengembalikan request gagal (bingkai: respons kosong), redirect, atau `null` |
| `HostScripts` | 06 §8.3 — skrip dokumen per host, skrip cadangan, `ctGeneric` |
| `TabStore` | 09 §2.3 — LRU tab hidup, `onTrimMemory`, sesi |
| `ThumbnailStore` | 06 §8.5 — `PixelCopy` (API 26+) atau `View.draw`, JPEG kualitas 60, lebar 320 px, ditulis di thread latar |
| `SecureDnsProxy` | Ada (minggu 14, `net/SecureDns.kt`, detail 09 §10.4). 09 §10, 07 §12 — `ServerSocket` di `127.0.0.1` port acak, hanya `CONNECT` dengan token `Proxy-Authorization` per proses (dijawab WebView lewat `onReceivedHttpAuthRequest`, dan `Http` app lewat `java.net.Authenticator` untuk saran dan filter list); nama host di-resolve lewat DoH (`HttpsURLConnection` ke resolver, format `application/dns-message`, cache TTL di memori, cache incognito terpisah); dipasang dengan `ProxyController.setProxyOverride` (fitur `PROXY_OVERRIDE`); mode strict tidak jatuh ke DNS sistem. Mati = `clearProxyOverride` |
| `PermissionBroker` | Ada (minggu 14, `browser/PermissionBroker.kt`). 06 §8.7 — `onPermissionRequest` dan `onGeolocationPermissionsShowPrompt` → `CtCore.sitePermission` → izinkan/tolak langsung atau lembar Allow/Block → bila diizinkan dan app belum punya izin Android (`CAMERA`, `RECORD_AUDIO`, `ACCESS_FINE_LOCATION`), minta izin runtime; incognito selalu tanya dan tidak menyimpan |
| `PageActions`, `FindBar` | Ada (minggu 15, `browser/PageActions.kt`): menu tekan lama tautan dan gambar (minggu 16: "Open in new tab in group", "Read later"), print, Add to Home screen; `FindBar` untuk find in page. Minggu 16: simpan offline di `DownloadFlow.savePage` (MHTML, `DownloadGateway.offlineCopy`/`isOfflineCopy`), mode baca di `browser/Reader.kt` (`Reader`, `ReaderScreen`), PiP di `BrowserActivity`. 06 §8.7 |

## 11. Bot / solver — tidak berlaku
