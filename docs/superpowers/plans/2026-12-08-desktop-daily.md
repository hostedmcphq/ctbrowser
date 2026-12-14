# apps/desktop · Browser harian (minggu 33) · Rencana

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task (aturan pemilik: inline, tanpa subagent). Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** desktop bisa dipakai harian (08 baris 33): banyak jendela, sesi yang pulih, incognito dengan satu sesi bersama, dan unduhan. Gate G3 versi desktop diukur. macOS selesai dan teruji; Linux dan Windows ditulis bersamaan dan diuji di VM di akhir (arahan pemilik, 8 Desember 2026).

**Architecture:**
- **Satu `TabList` untuk semua jendela.** Id tab global (label webview `tab-<id>` tetap unik). Tiap jendela punya urutan tab dan tab aktifnya sendiri.
- **Label jendela `w<n>`, chrome `chrome-w<n>`.** Command dari chrome tahu jendelanya dari webview pemanggil. Event ke chrome dikirim ke label chrome jendela itu, dan chrome hanya mendengar label sendiri. Listener `Any` Tauri menerima event untuk target mana pun (`match_any_or_filter`, tauri 2.13.0 `event/listener.rs:360`).
- **Siklus hidup app.**
  - App berjalan lewat `Builder::build(..).run(|app, event| ..)`.
  - macOS: app tetap hidup setelah jendela terakhir ditutup (`prevent_exit` untuk `ExitRequested { code: None }`, yang hanya muncul saat jendela terakhir hancur). Dock (`Reopen`) membuka jendela baru.
  - Windows dan Linux keluar saat jendela terakhir ditutup.
  - Cmd+Q memanggil `applicationWillTerminate`, lalu `RunEvent::Exit`. Tidak ada `ExitRequested`, jadi Cmd+Q tidak tertahan.
- **Sesi lewat core.** Memakai `settings.saveSession`/`loadSession` dengan kolom jendela baru. JSON ponsel tidak berubah: field baru tidak diserialisasi saat nilainya default.
- **Pemulihan sesi.**
  - Dipulihkan sekali, di `boot` pertama.
  - Hanya tab aktif tiap jendela yang dibuatkan webview. Tab lain dibuat saat dipilih (09 §2.6, "Others reload when you open them").
- **Incognito di macOS.** Semua tab incognito memakai satu `WKWebsiteDataStore.nonPersistentDataStore()`. Store dilepas setelah tab incognito terakhir ditutup (09 §5, ADR-23). Sekarang wry memberi tiap tab store sendiri, jadi login di satu tab incognito tidak terbawa ke tab incognito lain.
- **Unduhan lewat `on_download` wry.** File masuk folder Downloads sistem dengan nama yang aman dan unik. Catatannya disimpan di core (`create_download`/`update_download_status`), dan kabarnya tampil di toolbar.

**Tech Stack:** seperti minggu 32. Tauri `=2.13.0` (`unstable`), wry 0.58, `objc2-web-kit` 0.3, TypeScript 7.0.2. Tanpa dependency baru; fitur `objc2-web-kit`/`objc2-foundation` boleh ditambah.

**Spec:**
- `docs/decisions/2026-12-07-desktop-tauri.md` (ADR-31, §5 minggu 33)
- `docs/09-browser-design.md` §2.6 (sesi), §5 (incognito), §6 (unduhan)
- `docs/08-timeline.md` baris 33 dan gate G3
- rencana minggu 31 dan 32 (`2026-12-08-desktop-app.md`, `2026-12-08-desktop-blocking.md`); Global Constraints keduanya tetap berlaku

## Global Constraints

- Semua Global Constraints rencana minggu 31 dan 32 berlaku: versi, keamanan, CSP, teks Inggris tanpa em dash, kode e2e di belakang feature `e2e`, `pagekit` untuk semua OS.
- **Teks UI dari Android `strings.xml`, persis:**
  - "You're incognito"
  - "Pages you view here won't be saved in history. Sites, your network, and downloads can still see what you do."
  - "Cookies and site data are deleted when you close the last incognito tab."
  - "Downloading %1$s", "Downloaded %1$s", "%1$s could not be downloaded", "Show"
  - "Reload", "Close tab", "New tab", "New incognito tab"

  Teks baru hanya lewat ruling: "New Window" dan "Close Window" di menu app (Title Case seperti menu app minggu 31), serta "Move to new window" di menu tab.
- **Mobile tidak berubah.** JSON `TabSession` tanpa jendela diserialisasi sama persis seperti sebelumnya. Migrasi 0006 hanya menambah kolom dan tabel.
- **Command chrome tetap khusus chrome.** Capability hanya untuk webview `chrome-*`. Webview halaman tidak dapat capability.
- **Uji jalan tanpa mengganggu pemilik** (memori "tests hidden, in background"):
  - e2e lewat `tool/desktop_e2e.sh` dengan `nice`, di latar.
  - DMG dibangun dengan `CI=true`.
  - Linux hanya `nice -n 19 tool/linux_dev.sh` (2 core).
  - Windows hanya `wincheck`.
- **Ukuran tetap datar.** Tanpa aset baru. Selisih DMG dilaporkan di Task 7.

## Review Focus

1. **Event tidak menyeberang jendela.** Tab yang dibuka di jendela 2 tidak muncul di strip jendela 1, dan catatan unduhan tampil di jendela tab asalnya. Dikunci e2e `windows` (Task 3) dan `download` (Task 6).
2. **Menutup jendela terakhir di macOS tidak menghapus sesi.** Setelah semua jendela ditutup lalu Cmd+Q, start berikutnya memulihkan jendela itu. Dikunci e2e `session-save` dan `session-restore` (Task 4).
3. **Jendela yang dipulihkan selalu terlihat.** Monitor bisa dicabut, jadi posisi lama bisa di luar layar; jendela itu dipindah ke layar utama. Dikunci tes unit `session::on_screen` (Task 4).
4. **Nama file dari server tidak keluar dari folder Downloads.** Nama seperti `../../x`, `/etc/passwd`, `a\b`, kosong, atau `.` tetap jadi file biasa di folder Downloads. Dikunci tes unit `downloads::safe_name` (Task 6).
5. **Incognito tidak meninggalkan apa-apa.** Tab incognito tidak masuk sesi, dan cookie-nya hilang setelah tab incognito terakhir ditutup. Dikunci e2e `incognito` (Task 5) dan `session-save` (Task 4).

---

### Task 1: Core: sesi dengan jendela

**Files:**
- Create: `rust/src/infra/sqlite/migrations/0006_tab_windows.sql`
- Modify: `rust/src/infra/sqlite/mod.rs` (daftar migrasi), `rust/src/domain/model.rs` (`TabSnapshot`, `TabSession`, `WindowState` baru), `rust/src/infra/sqlite/settings_repo.rs`
- Test: `rust/tests/storage.rs`, tes unit serde di `rust/src/domain/model.rs`

**Interfaces:**
- Produces:
  - `TabSnapshot.window: u32` dengan `#[serde(default, skip_serializing_if = "is_zero")]`. Kolomnya `tab_session.window_id`, karena `WINDOW` adalah kata kunci SQLite.
  - `pub struct WindowState { pub window: u32, pub x: i32, pub y: i32, pub width: u32, pub height: u32, pub maximized: bool }`, dalam px logis; serde default untuk `maximized`.
  - `TabSession.windows: Vec<WindowState>` dengan `#[serde(default, skip_serializing_if = "Vec::is_empty")]`.

- [ ] **Step 1: Tulis tes yang gagal.**
  - `tab_session_keeps_windows` (storage.rs): simpan dua jendela (0 dan 1) dengan tab di keduanya dan `WindowState` masing-masing; `load_session` sama persis.
  - `a_session_without_windows_serializes_as_before` (model.rs): `TabSession` dengan `window: 0` dan tanpa `windows` diserialisasi tanpa key `window`/`windows`. JSON lama tanpa key itu terbaca dengan `window == 0`.
  - Tes migrasi yang ada tetap lulus dengan versi 6.
- [ ] **Step 2:** `cd rust && cargo test --test storage tab_session_keeps_windows`. Expected: gagal kompilasi (field belum ada).
- [ ] **Step 3: Implementasi.**
  - Migrasi 0006:
    - `ALTER TABLE tab_session ADD COLUMN window_id INTEGER NOT NULL DEFAULT 0`;
    - `CREATE TABLE tab_windows (window_id INTEGER PRIMARY KEY, x INTEGER NOT NULL, y INTEGER NOT NULL, width INTEGER NOT NULL, height INTEGER NOT NULL, maximized INTEGER NOT NULL DEFAULT 0)`.
  - `save_session` menghapus dan mengisi ulang `tab_windows` dalam transaksi yang sama.
  - `load_session` mengurutkan tab per `window_id`, lalu `position` (tab tertutup tetap di akhir).
- [ ] **Step 4:** `cd rust && cargo test`. Expected: semua lulus.
- [ ] **Step 5:** commit `feat(core): tab session keeps windows`.

### Task 2: `TabList` untuk banyak jendela

**Files:**
- Modify: `apps/desktop/src-tauri/src/tablist.rs` (model murni dan tesnya)

**Interfaces:**
- Produces, di `TabList`:
  - `add_window(&mut self) -> u32`: nomor 1, 2, …, tidak dipakai ulang selama app jalan.
  - `windows(&self) -> Vec<u32>`.
  - `open(&mut self, window: u32, url: &str, incognito: bool) -> u32`: setelah tab aktif jendela itu; tab baru jadi aktif.
  - `open_after(&mut self, opener: u32, url: &str, incognito: bool) -> Option<u32>`: di jendela opener; `None` bila opener sudah hilang.
  - `close(&mut self, id: u32) -> Option<(u32, Option<u32>)>`: jendela tab itu dan tab aktifnya sesudahnya, dengan aturan kanan lalu kiri seperti sekarang.
  - `activate(&mut self, id: u32) -> Option<u32>` dan `update(&mut self, id: u32, f) -> Option<u32>`: mengembalikan jendela tab itu.
  - `window_of(&self, id: u32) -> Option<u32>`, `get(&self, id: u32) -> Option<TabInfo>`.
  - `list(&self, window: u32) -> Vec<TabInfo>`, `active(&self, window: u32) -> Option<u32>`.
  - `move_to(&mut self, id: u32, window: u32, index: usize) -> bool`:
    - menyusun ulang di jendela yang sama, atau memindah ke jendela lain;
    - indeks dibatasi ke panjang strip;
    - tab itu jadi aktif di jendela tujuan;
    - jendela asal memilih aktif barunya seperti `close`.
  - `remove_window(&mut self, window: u32) -> Vec<u32>`: id tab yang ikut hilang.

- [ ] **Step 1: Tulis tes yang gagal** (yang lama disesuaikan ke jendela 1):
  - `windows_keep_their_own_order_and_active_tab`
  - `open_after_stays_in_the_openers_window`
  - `close_reports_the_window_and_its_next_active_tab`
  - `move_to_reorders_within_a_window`
  - `move_to_another_window_activates_it_there_and_fixes_the_source`
  - `remove_window_returns_its_tabs`
  - `ids_are_global_across_windows`
- [ ] **Step 2:** `cd apps/desktop/src-tauri && cargo test --features e2e tablist`. Expected: gagal kompilasi.
- [ ] **Step 3: Implementasi.** `Vec<Win { id, tabs: Vec<TabInfo>, active: Option<u32> }>` dalam urutan pembuatan; satu penghitung id tab dan satu penghitung jendela.
- [ ] **Step 4:** tes yang sama. Expected: lulus. (`tabs.rs` belum dikompilasi ulang dengan API baru; Task 3 menyusulnya dalam commit yang sama.)
- [ ] **Step 5:** commit digabung dengan Task 3, karena crate tidak bisa dikompilasi di antara keduanya. Ledger mencatatnya.

### Task 3: Banyak jendela

**Files:**
- Create: `apps/desktop/src-tauri/src/window.rs` (label, membuat jendela dan chrome, event jendela)
- Modify:
  - `src/main.rs` (`build().run`, `RunEvent`), `src/tabs.rs` (per jendela), `src/commands.rs` (webview pemanggil), `src/menu.rs` (jendela fokus, New Window, Close Window, menu tab), `src/e2e/mod.rs`
  - `capabilities/chrome.json`
  - `ui/src/ipc.ts` (listen ke label sendiri), `ui/src/main.ts`, `ui/src/tabstrip.ts` (menu konteks, seret untuk menyusun ulang), `ui/src/types.ts`
- Test: tes unit `window::number`; `ui/test/ipc.test.mjs`; e2e `windows` dan `last-tab` (diubah)

**Interfaces:**
- Consumes: API `TabList` dari Task 2.
- Produces:
  - `window::label(n: u32) -> String` (`"w1"`), `window::chrome(n: u32) -> String` (`"chrome-w1"`), `window::number(label: &str) -> Option<u32>` (menerima `w<n>` dan `chrome-w<n>`).
  - `window::create(app: &AppHandle, n: u32, bounds: Option<WindowState>) -> tauri::Result<tauri::Window>`.
  - `Tabs`:
    - `new_window(&self, app, bounds: Option<WindowState>) -> Result<u32, String>`;
    - `focused(&self, app) -> Option<u32>`: jendela terakhir yang `Focused(true)` dan masih ada;
    - `window_closed(&self, app, n: u32)`;
    - `move_to_new_window(&self, app, id: u32) -> Result<u32, String>`: `Webview::reparent`, halaman tidak dimuat ulang;
    - `move_tab(&self, app, id: u32, index: usize)`;
    - `snapshot(&self, window: u32) -> Snapshot`.
  - `Snapshot { window: u32, tabs, active }`. Event `tabs-changed` hanya ke `chrome-w<n>`.
  - Command baru `tab_move(id, index)` dan `tab_menu(id)`. `tab_open`, `tabs`, `chrome_menu`, `site_menu`, dan `tab_menu` mendapat `webview: tauri::Webview` untuk tahu jendelanya.

- [ ] **Step 1: Tulis tes yang gagal.**
  - `window::number`: `"w3"` → 3, `"chrome-w3"` → 3, `"tab-3"` → None, `"w"` → None.
  - `ipc.test.mjs`: `listen` mengirim `target: { kind: "Webview", label: <metadata.currentWebview.label> }`.
  - e2e `windows`:
    - buka jendela 2 dan dua tab fixture di sana; strip jendela 1 (`chrome_eval` w1) tetap satu tab;
    - pasang variabel JS di satu tab, pindahkan tab itu ke jendela baru, lalu variabel masih ada (tanpa muat ulang);
    - tutup jendela 2: tabnya hilang dari `TabList` dan app masih hidup.
  - e2e `last-tab`: menutup tab terakhir jendela terakhir menutup jendela. Di macOS app tetap hidup, dan `reopen` membuka jendela dengan tab kosong.
- [ ] **Step 2:** `cargo test --features e2e window::` dan `npm test` (apps/desktop). Expected: gagal.
- [ ] **Step 3: Implementasi.**
  - Semua `"main"`/`"chrome"` di `tabs.rs`, `commands.rs`, `menu.rs`, dan `e2e/mod.rs` diganti label per jendela. Helper e2e mendapat argumen jendela; mode lama memakai jendela 1.
  - Menutup tab terakhir menutup jendelanya, seperti Chrome dan Safari. Ini mengganti aturan minggu 31 "tak pernah tanpa tab" (ruling).
  - Event menu berlaku untuk jendela fokus. Tanpa jendela (macOS), New Tab, New Incognito Tab, dan New Window membuka jendela baru.
  - Menu app:
    - File: "New Window" `CmdOrCtrl+N` dan "Close Window" `CmdOrCtrl+Shift+W`;
    - Tab: "Move to new window".
  - Menu tab (klik kanan pada tab): "Reload", "Move to new window" (mati bila tab satu-satunya di jendela), "Close tab".
  - Strip memakai seret HTML5 di dalam satu jendela (`tab_move`). Seret antarjendela ditunda (ruling).
  - Capability: hapus `windows`, isi `webviews: ["chrome-*"]`. Ini juga menutup kelonggaran lama: `windows: ["main"]` memberi capability ke semua webview di jendela itu.
  - `main.rs`:
    - `RunEvent::ExitRequested { code: None }` di macOS dicegah;
    - `RunEvent::Reopen { has_visible_windows: false }` memanggil `new_window`;
    - `boot` jadi idempoten: start core dan `engine.prepare` hanya sekali, lalu panggilan berikutnya menunggu hasil yang sama.
- [ ] **Step 4:** tes unit, `npm test`, `tool/desktop_e2e.sh windows last-tab tabs clicks quit` (latar, `nice`). Expected: semua `"pass":true`. Mode `quit` disesuaikan bila perilakunya berubah di macOS (ruling).
- [ ] **Step 5:** commit `feat(desktop): several windows` (Task 2 dan 3).

### Task 4: Sesi

**Files:**
- Create: `apps/desktop/src-tauri/src/session.rs` (konversi murni dan penyimpan)
- Modify: `src/tabs.rs` (tab tanpa webview, `ensure_webview`), `src/window.rs` (batas jendela), `src/main.rs` (`boot` memulihkan, `Exit` menyimpan), `src/e2e/mod.rs`
- Test: tes unit `session`; e2e `session-save` dan `session-restore`

**Interfaces:**
- Consumes:
  - Task 1: `TabSession.windows`, `TabSnapshot.window`, `WindowState`.
  - Task 3: `Tabs::new_window`, `TabList::{windows, list, active}`.
- Produces:
  - `session::to_session(windows: &[(WindowState, Vec<TabInfo>, Option<u32>)]) -> TabSession`:
    - hanya tab `http`/`https` yang tidak incognito;
    - jendela tanpa tab seperti itu dibuang;
    - nomor jendela dan posisi dimulai dari 0;
    - `tab_id` mengikuti aturan validasi core (cek saat implementasi; ruling bila harus UUID).
  - `session::restore_plan(s: &TabSession) -> Vec<RestoreWindow { bounds: Option<WindowState>, tabs: Vec<(String, String)>, active: usize }>`: tab tertutup (`closed_at`) dan grup diabaikan.
  - `session::on_screen(b: &WindowState, monitors: &[(i32, i32, u32, u32)]) -> bool`: minimal 100×40 px bagian atas jendela ada di satu monitor.
  - `Tabs::save_now(&self, app)`, `Tabs::touch(&self)` (tandai berubah), `Tabs::freeze(&self)` (berhenti menyimpan), `Tabs::restore(&self, app) -> Result<(), String>` (sekali).

- [ ] **Step 1: Tulis tes yang gagal.**
  - Unit:
    - `to_session_skips_incognito_blank_and_empty_windows`
    - `to_session_numbers_windows_and_positions_from_zero`
    - `restore_plan_ignores_closed_tabs_and_keeps_the_active_one`
    - `on_screen_accepts_a_window_on_any_monitor`
    - `on_screen_rejects_a_window_on_a_missing_monitor`
  - e2e `session-save`:
    - jendela 1 berisi 3 tab fixture (aktif yang kedua), jendela 2 berisi 1 tab fixture dengan batas 900×600 di (120, 140), plus 1 tab incognito dan 1 tab kosong;
    - tutup semua jendela (macOS), lalu `app.exit(0)`;
    - `loadSession` di run itu berisi 2 jendela dan 4 tab, tanpa incognito dan tanpa kosong.
  - e2e `session-restore`:
    - run berikutnya pada folder data yang sama memulihkan 2 jendela, urutan, judul, tab aktif per jendela, dan batas jendela 2;
    - tab tidak aktif belum punya webview, lalu punya setelah dipilih.
- [ ] **Step 2:** `cargo test --features e2e session`. Expected: gagal kompilasi.
- [ ] **Step 3: Implementasi.**
  - Simpan bila berubah, paling sering tiap 10 s (09 §2.6). Juga simpan saat jendela terakhir ditutup (lalu `freeze`) dan di `RunEvent::Exit` bila belum dibekukan.
  - Jendela baru setelah dibekukan mencairkan penyimpanan.
  - Pemulihan berjalan di `boot` pertama:
    - jendela 1 memakai batas jendela pertama sesi;
    - jendela lain dibuat dengan batasnya;
    - batas di luar layar diganti ukuran bawaan di tengah layar utama.
  - Selama e2e, simpan dan pulihkan hanya aktif untuk mode berawalan `session`.
  - `clear_on_exit` belum dipakai desktop; layar Settings datang di minggu 34 (ruling).
- [ ] **Step 4:** tes unit dan `tool/desktop_e2e.sh session-save session-restore windows tabs`. Expected: lulus.
- [ ] **Step 5:** commit `feat(desktop): sessions restore windows and tabs`.

### Task 5: Incognito

**Files:**
- Create: `apps/desktop/src-tauri/src/incognito.rs` (macOS: store bersama), `apps/desktop/ui/src/incognito.ts` (`<ct-incognito>`)
- Modify:
  - `src/page.rs` (konfigurasi tab incognito), `src/tabs.rs` (lepas store setelah tab incognito terakhir; chrome penuh untuk tab incognito kosong), `src/layout.rs`
  - `ui/src/main.ts`, `ui/styles/chrome.css`, `src/e2e/mod.rs`
- Test: e2e `incognito`; tes unit `layout`

**Interfaces:**
- Consumes: `Tabs::sync_view` per jendela (Task 3).
- Produces:
  - `incognito::configuration() -> Option<Retained<WKWebViewConfiguration>>` (macOS): konfigurasi baru per tab yang memakai store bersama.
  - `incognito::release()`: hapus semua data store lalu lepaskan.
  - `TabInfo` tidak berubah. Chrome menampilkan panel bila tab aktif incognito dan URL-nya `about:blank`.

- [ ] **Step 1: Tulis tes yang gagal.**
  - Tes unit `chrome_fills_the_window_for_a_blank_incognito_tab`.
  - e2e `incognito`:
    - tab incognito A memasang `document.cookie` di fixture, dan tab incognito B membacanya;
    - tab normal tidak melihatnya;
    - setelah A dan B ditutup, tab incognito baru tidak melihatnya;
    - tab incognito kosong menampilkan `<ct-incognito>` dengan tiga teks persis.
- [ ] **Step 2:** `tool/desktop_e2e.sh incognito`. Expected: gagal (cookie tidak terbawa ke tab B).
- [ ] **Step 3: Implementasi.**
  - macOS: `WebviewBuilder::with_webview_configuration` dengan `WKWebViewConfiguration::new()` yang `websiteDataStore`-nya store bersama. Cek dulu bahwa wry memakai konfigurasi itu dan tetap memasang `userContentController`-nya sendiri.
  - Linux: periksa sumber wry. Bila tiap tab incognito mendapat konteks ephemeral sendiri, tulis ruling; uji di VM.
  - Windows: InPrivate WebView2 sudah satu sesi per profil, jadi tidak ada perubahan.
  - Panel memakai token DESIGN.md `incognito`.
- [ ] **Step 4:** `tool/desktop_e2e.sh incognito popup tabs`. Expected: lulus.
- [ ] **Step 5:** commit `feat(desktop): incognito tabs share one session`.

### Task 6: Unduhan

**Files:**
- Create: `apps/desktop/src-tauri/src/downloads.rs`
- Modify:
  - `src/page.rs` (`on_download`), `src/commands.rs` (`download_show`), `src/main.rs`, `capabilities/chrome.json`
  - `src/e2e/fixture.rs` (`/file.bin` dengan `Content-Disposition: attachment`), `src/e2e/mod.rs`
  - `ui/src/toolbar.ts` (`note(text, action?)`), `ui/src/main.ts`
- Test: tes unit `downloads`; e2e `download`

**Interfaces:**
- Produces:
  - `downloads::safe_name(name: &str) -> String`:
    - tanpa `/`, `\`, NUL, atau karakter kontrol;
    - bukan `.` atau `..`, tanpa titik di depan;
    - maksimal 200 byte; kosong menjadi `"download"`.
  - `downloads::unique_path(dir: &Path, name: &str) -> PathBuf`: `a.pdf`, lalu `a (1).pdf`, `a (2).pdf`, dan seterusnya.
  - `downloads::handle(app, tab: u32, incognito: bool, event: DownloadEvent) -> bool`.
  - Event `download` ke chrome jendela tab asal: `{ id: i64, state: "started"|"done"|"failed", name: String }`.
  - Command `download_show(id: i64)` membuka folder dan memilih file. Path diambil dari catatan core, bukan dari chrome. macOS memakai `open -R`, Windows `explorer /select,`, dan Linux `xdg-open <folder>`.

- [ ] **Step 1: Tulis tes yang gagal.**
  - Unit:
    - `safe_name_keeps_files_inside_downloads` (kasus Review Focus 4)
    - `unique_path_counts_up`
  - e2e `download`:
    - klik tautan `/file.bin`;
    - file muncul di folder unduhan e2e (`CT_DESKTOP_DOWNLOADS`) dengan isi yang benar;
    - catatan core `Done`;
    - toolbar menampilkan "Downloaded file.bin" dengan tombol "Show";
    - unduhan kedua jadi `file (1).bin`.
- [ ] **Step 2:** `cargo test --features e2e downloads` dan `tool/desktop_e2e.sh download`. Expected: gagal.
- [ ] **Step 3: Implementasi.**
  - Saat `Requested`: nama dari `suggest_file_name`, lalu `safe_name` dan `unique_path` di folder Downloads sistem. Lalu `create_download(url, name, None, None, incognito)` dengan status `Running`, dan simpan peta url → (id, path, tab).
  - Saat `Finished`: path dari peta (di macOS path-nya `None`), lalu `update_download_status` `Done`/`Failed` beserta ukuran file.
  - Tanpa lembar tanya. "Ask before downloading" datang bersama layar Downloads di minggu 34 (ruling).
- [ ] **Step 4:** tes unit dan `tool/desktop_e2e.sh download windows`. Expected: lulus.
- [ ] **Step 5:** commit `feat(desktop): downloads`.

### Task 7: G3 desktop, dokumen, ukuran, pemeriksaan OS lain

**Files:**
- Modify: `src/e2e/mod.rs` (mode `g3`), `tool/desktop_e2e.sh` (bila aturan lulus perlu), `docs/09-browser-design.md` (§2.6, §5, §6, catatan desktop), `docs/08-timeline.md` (baris 33, G3), `apps/desktop/README.md`

- [ ] **Step 1:** tulis e2e `g3`.
  - Buka 30 tab fixture dan tunggu semuanya dimuat.
  - Pindah ke 10 tab. Waktu diukur dari `activate` sampai frame pertama halaman yang tampil: `visibilitychange`, lalu `requestAnimationFrame`, dengan `Date.now()`.
  - Laporkan p50/p90 dan RSS app beserta proses WebKit (`ps`).
  - Lulus bila p90 < 100 ms dan tidak ada crash.
- [ ] **Step 2:** jalankan semua mode e2e (`tool/desktop_e2e.sh` tanpa argumen, di latar). Expected: semua lulus.
- [ ] **Step 3: Pemeriksaan OS lain.**
  - `nice -n 19 tool/linux_dev.sh` untuk `cargo clippy --all-targets -- -D warnings`.
  - `wincheck` `cargo check` dan `clippy`.
  - Expected: bersih.
- [ ] **Step 4:** `CI=true cargo tauri build --bundles dmg`. Catat selisih DMG dan binary terhadap minggu 32: DMG 3.130.878 B, binary 7.140.128 B.
- [ ] **Step 5: Dokumen.**
  - 09: catatan desktop di §2.6, §5, §6, dan ukuran §8.5.
  - 08: baris 33 selesai di macOS, beserta hasil G3.
  - README: mode e2e baru.
  - `tool/check.sh desktop docs`. Expected: lulus.
- [ ] **Step 6:** commit `docs: apps/desktop week 33`.

## Ditunda (ruling di ledger)

- Jendela pop-up OAuth dengan `window.opener`. Di macOS, konfigurasi pop-up dari WebKit berbagi `userContentController` milik opener, jadi skrip dan handler `ct` tab baru akan bertabrakan. Ditunda sampai ada cara yang aman.
- Riwayat (history) desktop: minggu 34, bersama layar History.
- Buka lagi tab yang ditutup: minggu 35, bersama menu dan shortcut.
