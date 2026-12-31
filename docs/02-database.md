# 02 · Database

Versi 1.11 · 31 Desember 2026 · berjalan (yang ditahan hemat data per hari: migrasi `0009_held`, skema versi 9; versi 1.10 — profil, docs/superpowers/specs/2026-12-19-profiles-design.md: migrasi `0008_profiles`, skema versi 8, satu database per profil; versi 1.9 — jendela desktop di sesi tab: migrasi `0006_tab_windows`, skema versi 6; versi 1.8 — setelan ala Via, docs/decisions/2026-12-07-setelan-via.md: migrasi `0005_site_ua_images`, file `filters/my-filters.txt`, field `Settings` baru; versi 1.7 — rebrand CTBrowser, docs/decisions/2026-12-07-rebrand-ctbrowser.md: nama dan crate `ct_core`; versi 1.6 — folder Reading list terpasang minggu 16; versi 1.5 — migrasi `0003_tabs_reading_list` terpasang, skema versi 3, folder Reading list dibuat saat pertama dipakai; versi 1.4 — migrasi `0002_site_settings` terpasang, skema versi 2; versi 1.3 — pemilik file klien pindah ke Kotlin, ADR-24; migrasi 0002 dan 0003 direncanakan §2.3; versi 1.2 — Fase 1 selesai; versi 1.1 — Fase 0; versi 1.0 — draf)

Semua data persisten CTBrowser dikelola oleh Rust (`ct_core::infra`). UI (Kotlin) tidak membuka file DB (ADR-03). Migrasi UI ke native tidak mengubah skema atau lokasi file, jadi data build Flutter terbaca langsung oleh app native (06 §19.1).

---

## 1. Peta penyimpanan

Semua path relatif terhadap `Context.getFilesDir()` (Android: `/data/data/com.ctbrowser/files`), dikirim ke `init_core`.

| Data | Lokasi | Format | Pemilik |
|---|---|---|---|
| Bookmark, history, unduhan, pengaturan, statistik, allowlist, sesi tab | `ct.db` | SQLite (WAL) | `infra::sqlite` |
| Data profil selain Utama: bookmark, history, unduhan, allowlist dan izin situs, sesi tab | `profiles/<id>/ct.db` (skema yang sama), thumbnail di `profiles/<id>/thumbs/` | SQLite (WAL) | `app::profiles`; foldernya terhapus bersama profilnya |
| Teks filter list mentah | `filters/lists/<list_id>.txt` | Teks UTF-8 | `infra::fs::FsFilterStore` |
| Engine adblock terserialisasi | `filters/engine.dat` | Biner `adblock` (versi-terikat) | `infra::adblock` |
| Filter saya | `filters/my-filters.txt` | Teks UTF-8, satu aturan ABP per baris; baris kosong, `!` dan `# ` diabaikan. Dibangun menjadi engine kecil di RAM, dicek sebelum engine utama, tidak ikut `engine.dat` | `infra::fs::FsFilterStore` |
| Metadata engine | `filters/engine.meta.json` | JSON (`crate_version`, `lists`, `sha256`, `built_at`, `rules`, `popup_hosts`: host aturan `||host^$popup`, 09 §3.7; file tanpa field ini dibangun ulang) | `infra::adblock` |
| Thumbnail tab | `thumbs/<tab_id>.jpg` | JPEG lebar 320 px, kualitas 60; hanya tab normal | `ThumbnailStore` (Kotlin) |
| Ikon situs | `site_icons/<domain terdaftar>` | Gambar dari situs (PNG/ICO/JPEG), ≤ 256 KB, diperbarui paling sering seminggu sekali | `TabWebView` (Kotlin, 06 §8.6) |
| Penanda incognito terbuka | `incognito.open` | File kosong | `TabStore` (Kotlin); ada saat start → profil `ct_incognito` dibersihkan |
| Data WebView (cookie, cache, localStorage) | dikelola sistem (`app_webview/`) | — | Android WebView |
| Log panic | `logs/panic.log` | Teks, satu baris per panic (waktu UTC, thread, lokasi, pesan; URL dipotong menjadi skema dan host). Di atas 256 KB file lama menjadi `panic.log.1` (`infra::panic_log`, hook dipasang `init_core`) | `ct_core` |

Tidak ada server, KV, object storage, atau analytics dataset. Bagian 5–8 template blueprint (KV, Durable Objects, object storage, analytics) tidak berlaku.

---

## 2. Skema

File migrasi: `rust/src/infra/sqlite/migrations/` dengan nama `NNNN_name.sql`, disematkan dengan `include_str!` (`0001_init.sql` sudah ada). Satu koneksi tulis dan satu koneksi baca pada file WAL yang sama; `busy_timeout = 2000`. Pragma saat membuka koneksi:

```sql
PRAGMA journal_mode = WAL;
PRAGMA synchronous = NORMAL;      -- aman dengan WAL, jauh lebih cepat dari FULL
PRAGMA foreign_keys = ON;
PRAGMA temp_store = MEMORY;
PRAGMA cache_size = -2000;        -- 2 MB
PRAGMA mmap_size = 0;             -- hemat RSS di perangkat kecil
```

### 2.1 `0001_init.sql`

```sql
-- Versi skema
CREATE TABLE schema_meta (
  key   TEXT PRIMARY KEY,
  value TEXT NOT NULL
) WITHOUT ROWID;

-- History: satu baris per URL ternormalisasi
CREATE TABLE history (
  id               INTEGER PRIMARY KEY,
  url              TEXT    NOT NULL UNIQUE,     -- URL ternormalisasi (tanpa fragment)
  host             TEXT    NOT NULL,            -- host tanpa "www." untuk grup & ranking
  title            TEXT    NOT NULL DEFAULT '',
  visit_count      INTEGER NOT NULL DEFAULT 1,
  typed_count      INTEGER NOT NULL DEFAULT 0,  -- diketik di omnibox, bobot ranking lebih besar
  first_visit_at   INTEGER NOT NULL,            -- unix ms
  last_visit_at    INTEGER NOT NULL
);
CREATE INDEX idx_history_last_visit ON history(last_visit_at DESC);
CREATE INDEX idx_history_host       ON history(host);

-- Kunjungan individual untuk tampilan timeline (dipangkas, §12)
CREATE TABLE visits (
  id          INTEGER PRIMARY KEY,
  history_id  INTEGER NOT NULL REFERENCES history(id) ON DELETE CASCADE,
  visited_at  INTEGER NOT NULL,
  transition  INTEGER NOT NULL                -- 0 link, 1 typed, 2 bookmark, 3 reload, 4 redirect
);
CREATE INDEX idx_visits_time ON visits(visited_at DESC);
CREATE INDEX idx_visits_history ON visits(history_id);

-- Bookmark dan folder dalam satu tabel pohon
CREATE TABLE bookmarks (
  id          INTEGER PRIMARY KEY,
  parent_id   INTEGER REFERENCES bookmarks(id) ON DELETE CASCADE, -- NULL = root
  kind        INTEGER NOT NULL,                -- 0 bookmark, 1 folder
  url         TEXT,                            -- NULL untuk folder
  title       TEXT    NOT NULL,
  position    INTEGER NOT NULL,                -- urutan di dalam parent, celah 1024
  created_at  INTEGER NOT NULL,
  updated_at  INTEGER NOT NULL,
  CHECK ((kind = 0 AND url IS NOT NULL) OR (kind = 1 AND url IS NULL))
);
CREATE INDEX idx_bookmarks_parent ON bookmarks(parent_id, position);
CREATE UNIQUE INDEX idx_bookmarks_url ON bookmarks(url) WHERE kind = 0;

-- Indeks teks untuk omnibox (history + bookmark)
CREATE VIRTUAL TABLE omnibox_fts USING fts5(
  title, url,
  content = '',                                -- contentless: hemat ruang
  tokenize = 'unicode61 remove_diacritics 2',
  prefix = '2 3'
);
-- Baris FTS diisi lewat trigger AFTER INSERT/DELETE/UPDATE OF title, url pada history (rowid = history.id)
-- dan bookmarks kind = 0 (rowid = -bookmarks.id). Penghapusan memakai perintah 'delete' FTS5 dengan nilai
-- lama, karena tabel contentless dan contentless_delete belum ada di SQLite sistem iOS 15.

-- Unduhan
CREATE TABLE downloads (
  id            INTEGER PRIMARY KEY,
  system_id     INTEGER,                       -- id DownloadManager Android
  url           TEXT    NOT NULL,
  file_name     TEXT    NOT NULL,
  mime_type     TEXT,
  total_bytes   INTEGER,
  status        INTEGER NOT NULL,              -- 0 pending, 1 running, 2 paused, 3 done, 4 failed, 5 cancelled
  local_uri     TEXT,
  incognito     INTEGER NOT NULL DEFAULT 0,
  created_at    INTEGER NOT NULL,
  finished_at   INTEGER
);
CREATE INDEX idx_downloads_created ON downloads(created_at DESC);

-- Filter list yang dikenal
CREATE TABLE filter_lists (
  id             TEXT    PRIMARY KEY,          -- id katalog 09 §3.2: 'ublock-filters', 'easylist', 'IDN-0', ...
  grp            TEXT    NOT NULL,             -- ads | privacy | fixes | annoyances_light | annoyances | security | regional | custom
  presets        TEXT    NOT NULL,             -- 'standar,maksimal' | 'maksimal' | '' (opt-in)
  lang           TEXT,                         -- regional: kode bahasa dipisah spasi (dari assets.json uBO)
  title          TEXT    NOT NULL,
  url            TEXT    NOT NULL,
  enabled        INTEGER NOT NULL,
  builtin        INTEGER NOT NULL,             -- 1 = bawaan, tidak bisa dihapus
  etag           TEXT,
  last_modified  TEXT,
  sha256         TEXT,
  size_bytes     INTEGER,
  rule_count     INTEGER,
  expires_hours  INTEGER NOT NULL DEFAULT 96,  -- dari header "! Expires:" bila ada
  last_checked_at INTEGER,
  last_updated_at INTEGER,
  backoff_until  INTEGER,                      -- unix ms; diisi setelah gagal (1 j, 4 j, 24 j)
  fail_count     INTEGER NOT NULL DEFAULT 0,   -- kegagalan beruntun, memilih jeda backoff
  last_error     TEXT
) WITHOUT ROWID;

-- Pengaturan per situs (allowlist adblock, dll.)
CREATE TABLE site_settings (
  host            TEXT    PRIMARY KEY,         -- host terdaftar (eTLD+1)
  adblock_enabled INTEGER NOT NULL DEFAULT 1,
  cosmetic_enabled INTEGER NOT NULL DEFAULT 1,
  updated_at      INTEGER NOT NULL
) WITHOUT ROWID;

-- Minggu 14: migrasi 0002 menambah kolom Site settings (10 §5, 09 §11.3), semuanya
--   INTEGER NOT NULL DEFAULT 0: javascript, popups, third_party_cookies, sound,
--   camera, microphone, location (0 = ikut default, 1 = izinkan, 2 = blokir).
-- Minggu 15: migrasi 0003 (tab tertutup, grup tab, bookmarks.unread untuk reading list); isi di §2.3.
--   Terpasang 4 Desember 2026.
-- Minggu 19: migrasi 0004 menambah protected_media (konten terlindungi/DRM, 0 = tanya); isi di §2.3.
-- 7 Desember 2026: migrasi 0005 menambah user_agent dan images (setelan ala Via); isi di §2.3.

-- Statistik blokir per hari (hanya lokal)
CREATE TABLE stats_daily (
  day              INTEGER PRIMARY KEY,        -- yyyymmdd
  requests_blocked INTEGER NOT NULL DEFAULT 0,
  trackers_blocked INTEGER NOT NULL DEFAULT 0,
  bytes_saved_est  INTEGER NOT NULL DEFAULT 0  -- estimasi: rata-rata ukuran per tipe request
);
-- 31 Desember 2026: migrasi 0009 menambah held (gambar dan video yang ditahan hemat data); isi di §2.3.

-- Pengaturan aplikasi
CREATE TABLE settings (
  key   TEXT PRIMARY KEY,
  value TEXT NOT NULL                          -- JSON
) WITHOUT ROWID;

-- Sesi tab untuk pemulihan setelah app dibunuh
CREATE TABLE tab_session (
  tab_id       TEXT    PRIMARY KEY,            -- UUID v4 dari app
  position     INTEGER NOT NULL,
  url          TEXT    NOT NULL,
  title        TEXT    NOT NULL DEFAULT '',
  scroll_y     INTEGER NOT NULL DEFAULT 0,
  is_active    INTEGER NOT NULL DEFAULT 0,
  updated_at   INTEGER NOT NULL
) WITHOUT ROWID;
-- Tab incognito TIDAK pernah ditulis ke tab_session.
```

### 2.2 Data awal (seed)

Dimasukkan di migrasi `0001`:

| Tabel | Isi |
|---|---|
| `filter_lists` | Semua baris katalog 09 §3.2 dari `rust/assets/catalog.json` (umum + 39 regional). `enabled` dihitung saat first run: preset dari RAM (`total_ram_mb` ≤ 4096 → Standar, selain itu Maksimal), regional bila `lang` cocok dengan `CoreConfig.locale`. Rilis berikutnya menyinkronkan katalog (list baru ditambah, URL diperbarui, pilihan pengguna dipertahankan) |
| `settings` | Satu kunci per field `Settings` (03 §6.8), ditulis `SettingsService` saat start dari `Settings::default()` ditimpa nilai tersimpan, bukan oleh SQL. Default: `search_engine = "duckduckgo"`, `suggestions = true`, `adblock = true`, `cosmetic = true`, `filter_preset` (dari RAM, lihat baris atas), `max_live_tabs = 0` (otomatis dari RAM), `crash_reports = false` (tidak dipakai, ADR-27), `theme = "system"`, `desktop_mode_default = false`, `javascript = true`, `onboarding_done = false`, `address_bar_bottom = false`, `restore_tabs = true`; field minggu 14 dan 16 dengan default di 03 §6.8; setelan ala Via (7 Desember 2026): `clear_on_exit = false`, `clear_on_exit_types = "tabs,history,cookies,cache"`, `gpc = true`, `block_webrtc = false`, `images = "always"`, `hide_toolbar_on_scroll = true`; hemat data (19 Desember 2026): `data_saver = "off"`. Field baru tidak butuh migrasi SQL |
| `bookmarks` | Folder root "Bookmarks" (`id = 1`) |

URL list dicek ulang di Fase 1 (sumber bisa pindah).

### 2.3 Migrasi terencana

`0002_site_settings.sql` (minggu 14, 03 §6.9, 10 §5) — terpasang 4 Desember 2026 (`SCHEMA_VERSION = 2`):

```sql
-- Izin dan pengaturan per situs. 0 = ikut default (Settings atau "tanya"), 1 = izinkan, 2 = blokir.
ALTER TABLE site_settings ADD COLUMN javascript          INTEGER NOT NULL DEFAULT 0;
ALTER TABLE site_settings ADD COLUMN popups              INTEGER NOT NULL DEFAULT 0;
ALTER TABLE site_settings ADD COLUMN third_party_cookies INTEGER NOT NULL DEFAULT 0;
ALTER TABLE site_settings ADD COLUMN sound               INTEGER NOT NULL DEFAULT 0;
ALTER TABLE site_settings ADD COLUMN camera              INTEGER NOT NULL DEFAULT 0;
ALTER TABLE site_settings ADD COLUMN microphone          INTEGER NOT NULL DEFAULT 0;
ALTER TABLE site_settings ADD COLUMN location            INTEGER NOT NULL DEFAULT 0;
```

`0004_protected_media.sql` (minggu 19; 03 §6.9, 09 §11) — terpasang 4 Desember 2026 (`SCHEMA_VERSION = 4`):

```sql
-- Konten terlindungi (DRM, `RESOURCE_PROTECTED_MEDIA_ID` WebView) per situs: 0 = tanya, 1 = izinkan, 2 = blokir.
ALTER TABLE site_settings ADD COLUMN protected_media INTEGER NOT NULL DEFAULT 0;
```

`0005_site_ua_images.sql` (docs/decisions/2026-12-07-setelan-via.md §5.2, §5.5) — terpasang 7 Desember 2026 (`SCHEMA_VERSION = 5`):

```sql
-- user_agent: '' (milik browser), 'desktop', 'iphone', 'android' atau 'custom:<teks>'.
-- images: 0 = ikut Settings.images, 1 = izinkan, 2 = blokir.
ALTER TABLE site_settings ADD COLUMN user_agent TEXT    NOT NULL DEFAULT '';
ALTER TABLE site_settings ADD COLUMN images     INTEGER NOT NULL DEFAULT 0;
```

`0006_tab_windows.sql` (minggu 33, desktop; 09 §2.6) — terpasang 8 Desember 2026 (`SCHEMA_VERSION = 6`):

```sql
-- Jendela desktop di sesi tab. `window_id`, karena WINDOW kata kunci SQLite.
-- Ponsel membiarkannya 0 dan tidak pernah menulis tab_windows.
ALTER TABLE tab_session ADD COLUMN window_id INTEGER NOT NULL DEFAULT 0;
CREATE TABLE tab_windows (
    window_id INTEGER PRIMARY KEY,
    x INTEGER NOT NULL,                 -- posisi dan ukuran dalam px logis
    y INTEGER NOT NULL,
    width INTEGER NOT NULL,
    height INTEGER NOT NULL,
    maximized INTEGER NOT NULL DEFAULT 0
);
```

`save_session` menyimpan hanya jendela yang punya tab terbuka; `load_session` mengurutkan tab terbuka menurut `window_id`, lalu `position`. Tes: `rust/tests/storage.rs`.

`0007_user_scripts.sql` (docs/superpowers/specs/2026-12-19-five-features-design.md) — terpasang 19 Desember 2026 (`SCHEMA_VERSION = 7`): tabel skrip pengguna per situs.

`0008_profiles.sql` (docs/superpowers/specs/2026-12-19-profiles-design.md, ADR-35) — terpasang 19 Desember 2026 (`SCHEMA_VERSION = 8`):

```sql
CREATE TABLE profiles (
  id       TEXT    PRIMARY KEY,            -- 'main', selain itu UUID v4 huruf kecil dari app
  name     TEXT    NOT NULL,               -- '' = "Utama" terjemahan app
  color    INTEGER NOT NULL,               -- 0..5, warna grup tab
  position INTEGER NOT NULL,
  tabs     INTEGER NOT NULL DEFAULT 0,     -- tab terbuka di sesi tersimpan terakhir
  active   INTEGER NOT NULL DEFAULT 0
);
```

Daftar profil hidup di `ct.db` utama. Database profil lain punya tabel yang sama karena memakai migrasi yang sama, tetapi tidak membacanya. Pengaturan, statistik, filter list, dan skrip pengguna tetap dibaca dari `ct.db` utama untuk semua profil. Di desktop data web profil selain Utama ada di luar database ini: macOS mengelolanya per id, Windows di `EBWebView\WV2Profile_<id heksadesimal>`, Linux di `profiles/<id>/web`. Saat start, folder di `profiles/` tanpa baris dihapus, dan profil aktif yang databasenya hilang atau rusak kembali ke Utama (`rust/tests/profiles.rs`).

`0009_held.sql` (docs/superpowers/specs/2026-12-31-site-report-and-week-design.md) — 31 Desember 2026 (`SCHEMA_VERSION = 9`): `ALTER TABLE stats_daily ADD COLUMN held INTEGER NOT NULL DEFAULT 0;`, jumlah gambar dan video yang ditahan hemat data hari itu.

`0003_tabs_reading_list.sql` (minggu 15; kolom grup dan `unread` mulai dipakai minggu 16; 03 §6.5 dan §6.8, 09 §11) — terpasang 4 Desember 2026 (`SCHEMA_VERSION = 3`):

```sql
-- Tab yang baru ditutup dan grup tab.
ALTER TABLE tab_session ADD COLUMN group_id  TEXT;        -- NULL = tanpa grup
ALTER TABLE tab_session ADD COLUMN closed_at INTEGER;     -- NULL = terbuka; selain itu unix ms ditutup
CREATE INDEX tab_session_closed ON tab_session (closed_at) WHERE closed_at IS NOT NULL;

CREATE TABLE tab_groups (
  group_id   TEXT    PRIMARY KEY,                -- UUID v4 dari app
  title      TEXT    NOT NULL DEFAULT '',
  color      INTEGER NOT NULL DEFAULT 0,         -- 0..5, tint DESIGN.md
  collapsed  INTEGER NOT NULL DEFAULT 0
) WITHOUT ROWID;

-- Reading list: hanya kolomnya. Foldernya dibuat saat pertama dipakai (minggu 16).
ALTER TABLE bookmarks ADD COLUMN unread INTEGER NOT NULL DEFAULT 0;
```

Nomor versi di `schema_meta('version')` ditulis runner migrasi (`infra/sqlite/mod.rs`) dalam transaksi yang sama, bukan oleh file SQL. Tab tertutup dibatasi 10 baris (yang lebih lama dihapus saat `save_session`); grup tanpa tab dihapus pada simpan yang sama. Folder Reading list tidak dibuat oleh migrasi (revisi 4 Desember 2026): folder kosong akan muncul di Bookmarks sebelum fiturnya ada. `add_to_reading_list` membuatnya saat pertama dipakai dan menyimpan idnya di `schema_meta('reading_list_folder')`, keduanya dalam satu transaksi (terpasang minggu 16); dari situ folder disaring dari `list_children(None)`, `list_folders()`, ekspor HTML, cache URL bintang dan `find_bookmark` (03 §6.5). Tab incognito tetap tidak pernah ditulis. Tes: `rust/tests/storage.rs` (`a_version_2_session_is_read_after_the_closed_tab_columns_arrive`, `the_ten_newest_closed_tabs_and_the_groups_are_kept`).

---

## 3. ERD

```mermaid
erDiagram
  history ||--o{ visits : "punya"
  bookmarks ||--o{ bookmarks : "folder berisi"
  history }o..o{ omnibox_fts : "diindeks"
  bookmarks }o..o{ omnibox_fts : "diindeks"
  filter_lists ||..|| engine_dat : "dibangun menjadi (file)"
  site_settings }o..o{ history : "host sama (logis)"
  tab_groups ||--o{ tab_session : "berisi (0003)"

  history {
    int id PK
    text url UK
    text host
    text title
    int visit_count
    int typed_count
    int last_visit_at
  }
  visits {
    int id PK
    int history_id FK
    int visited_at
    int transition
  }
  bookmarks {
    int id PK
    int parent_id FK
    int kind
    text url
    text title
    int position
  }
  downloads {
    int id PK
    int system_id
    text url
    int status
  }
  filter_lists {
    text id PK
    text url
    int enabled
    text etag
    int rule_count
  }
  site_settings {
    text host PK
    int adblock_enabled
    int cosmetic_enabled
    int javascript "0002"
    int camera "0002, dst."
  }
  tab_session {
    text tab_id PK
    int position
    text url
    text group_id FK "0003"
    int closed_at "0003"
    int window_id "0006"
  }
  tab_groups {
    text group_id PK "0003"
    text title
    int color
  }
```

---

## 4. Indeks dan pola query

| Kebutuhan | Query | Indeks | Target |
|---|---|---|---|
| Saran omnibox | FTS5 `MATCH 'kata*'` gabung `history` urut skor frecency, `LIMIT 8` | `omnibox_fts`, PK | < 5 ms dengan 50k baris (estimasi) |
| Saran host diketik | `SELECT ... FROM history WHERE host >= ?1 AND host < ?1 || x'FF' ORDER BY typed_count DESC LIMIT 3` | `idx_history_host` | < 1 ms |
| Layar history | `visits JOIN history ORDER BY visited_at DESC LIMIT 50 OFFSET ...` (keyset paging dengan `visited_at < ?`) | `idx_visits_time` | < 5 ms per halaman |
| Folder bookmark | `WHERE parent_id = ? ORDER BY position` | `idx_bookmarks_parent` | < 1 ms |
| Apakah URL dibookmark (bintang di omnibox) | `WHERE url = ? AND kind = 0` | `idx_bookmarks_url` | < 1 ms |
| Allowlist host | dibaca sekali ke `HashSet` di memori saat init, ditulis-terus saat berubah | PK | O(1) di hot path |

Frecency (skor ranking omnibox):

```
skor = (visit_count + 4 × typed_count) × bobot_umur(last_visit_at) + 50 × is_bookmark
bobot_umur: ≤ 4 hari 1.0 · ≤ 14 hari 0.7 · ≤ 31 hari 0.5 · ≤ 90 hari 0.3 · lainnya 0.1
```

Pencocokan prefiks host (`kom` → `kompas.com`) diberi skor tambahan × 2 supaya autocomplete inline terasa benar.

---

## 5. KV — tidak berlaku

## 6. Koordinasi — tidak berlaku

Satu proses, satu koneksi tulis (`parking_lot::Mutex<Connection>`) dan satu koneksi baca terpisah (WAL mengizinkan baca paralel dengan tulis). Tulis history dibatch: antrean di memori, di-flush tiap 1 detik atau 20 entri dalam satu transaksi.

## 7. Object storage — tidak berlaku (lihat §1 untuk file lokal)

## 8. Analytics — tidak berlaku (statistik hanya lokal, `stats_daily`)

---

## 9. Database lokal per app

Hanya satu app; semua di atas. Tidak ada antrean sinkronisasi di MVP. Bila sinkronisasi ditambahkan (backlog), tabel mendapat kolom `guid TEXT UNIQUE` dan `deleted_at` lewat migrasi baru.

---

## 10. Seeds

Lihat §2.2. Fixture uji ada di `rust/tests/fixtures/` (`adblock_fixture.txt`, `adblock_cases.tsv`); tes lain membangun datanya sendiri di direktori sementara. Korpus benchmark ada di `tool/bench/` dan `tool/.cache/` (tidak di-commit).

---

## 11. Migrasi

- Nomor berurutan `0001_init.sql`, `0002_...`. Disimpan di `schema_meta('version')`.
- Dijalankan di `init_core` dalam satu transaksi per file. Gagal → transaksi dibatalkan, app tetap jalan dengan DB versi lama dan fitur yang butuh kolom baru dimatikan; error dilaporkan ke app sebagai `CtError::Storage`.
- Sebelum migrasi yang mengubah tabel besar (history), salin `ct.db` ke `ct.db.bak` (dihapus setelah sukses).
- Tidak ada migrasi turun. Downgrade app tidak didukung (Play tidak mengizinkan versionCode turun).
- Tes: `rust/tests/storage.rs` (`migrations_are_idempotent`) membuka DB baru, membukanya lagi, dan memastikan FTS5 tersedia. Sejak `0002`: `rust/tests/sites.rs` (`a_version_1_database_gains_the_site_columns_and_keeps_its_rows`) membuat DB versi 1 dari `0001_init.sql` dengan satu baris allowlist, membukanya dengan `Db::open`, dan memastikan versi 2 serta baris lama utuh.

---

## 12. Retensi dan purge

| Data | Retensi | Mekanisme |
|---|---|---|
| `visits` | 90 hari | Dihapus saat startup ke-n (paling sering sekali per hari) di thread latar |
| `history` | Baris tanpa kunjungan 90 hari dan bukan bookmark dihapus; maksimal 50.000 baris (hapus skor frecency terendah) | Sama |
| `stats_daily` | 365 hari | Sama |
| `downloads` | Sampai pengguna menghapus; file tidak ikut terhapus kecuali dipilih | Manual |
| Thumbnail | Dihapus saat tab ditutup; sapu yatim saat startup | `ThumbnailStore` |
| Hapus data penjelajahan | Pengguna memilih rentang (1 jam, 24 jam, 7 hari, semua) dan jenis (history, cookie dan data situs, cache). Cookie, storage, dan cache WebView tidak punya tanggal, jadi selalu dihapus seluruhnya; layar menyebutkannya. Cookie dan data situs membawa service worker, Cache Storage, login HTTP, dan isi cache (`WebStorageCompat.deleteBrowsingData`, 19 Desember 2026); WebView lama tanpa API itu hanya cookie dan storage. History "semua" juga menghapus `site_icons/` | `api::history::clear_history(range)` + `Profiles.clearWeb` (Kotlin) |
| Profil | Sampai pengguna menghapusnya: database, thumbnail, dan data WebView ikut terhapus, file unduhan tetap | `api::profiles::delete` + penghapusan penyimpanan WebView per platform (06 §8.8) |
| Incognito | Tidak pernah ditulis | 07 §3 |

---

## 13. Estimasi ukuran

Asumsi: pengguna aktif 6 bulan, 80 halaman/hari, 30% URL unik.

| Item | Estimasi |
|---|---|
| `history` (± 50k baris × ± 180 B) | ± 9 MB |
| `visits` (90 hari × 80 × ± 24 B) | ± 0,2 MB |
| `omnibox_fts` (contentless) | ± 3 MB |
| `bookmarks` (500) | < 0,1 MB |
| Filter list mentah (setelah `!#include` di-resolve) | Standar 9,3 MB, Maksimal 18,1 MB (terukur 3 November 2026, tanpa regional) |
| `engine.dat` | Standar 11,1 MB, Maksimal 19,9 MB (terukur Fase 0) |
| Thumbnail (20 tab × ± 15 KB) | ± 0,3 MB |
| **Total data app (tanpa cache WebView)** | **Standar ± 33 MB, Maksimal ± 51 MB** |

Teks list mentah disimpan supaya engine bisa dibangun ulang tanpa unduhan saat versi `adblock` naik (04 §3.4). Bila ruang disk menjadi keluhan, teks bisa dihapus setelah build dan diunduh ulang saat dibutuhkan (keputusan Fase 5).
