# apps/desktop · Kerangka app (minggu 31) · Rencana

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task (aturan pemilik: inline, tanpa subagent). Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `apps/desktop` bisa dipakai browsing di macOS, dan dibangun di Linux.
- Satu jendela berisi strip tab, toolbar dengan omnibox, dan tab-tab halaman dengan pemblokiran aktif sejak halaman pertama.
- Hasil spike dipakai ulang tanpa kode ukur.

**Architecture:**
- **Tauri 2.13.0 dalam satu proses.** Webview `chrome` (TypeScript polos) di atas, satu webview halaman per tab di bawahnya.
- **Rust core langsung.** `ct_core` sebagai dependency path; `ct_call` adalah satu-satunya pintu chrome ke core, ditambah command tab.
- **Logika tab terpisah.** Logika tab murni (`TabList`) dipisah dari lapisan webview (`Tabs`), supaya bisa dites tanpa jendela.
- **Engine per OS dari spike,** ditambah cache aturan terkompilasi per `key`.

**Tech Stack:** Tauri `=2.13.0` (feature `unstable`), `ct_core`, `objc2-web-kit`/`webkit2gtk-sys`/`webview2-com` (versi milik Tauri 2.13.0), dan TypeScript 7.0.2 (devDependency saja; `tsc` ke ES module, tanpa bundler).

**Spec:** `docs/decisions/2026-12-07-desktop-tauri.md` (ADR-31), `docs/decisions/2026-12-08-g-desktop.md` (hasil spike), `docs/decisions/2026-12-08-desktop-ui-layer.md` (UI), DESIGN.md (token dan bahasa visual).

## Global Constraints

- **Versi:** Tauri dikunci `=2.13.0`, `tauri-build` `~2`. Identifier `com.ctbrowser`, `productName` "CTBrowser".
- **OS minimum:** macOS 14, Windows 10 1809+, WebKitGTK 4.1.
- **JS:** tanpa dependency runtime. Satu-satunya devDependency adalah `typescript` 7.0.2. Event Tauri dipakai lewat `window.__TAURI_INTERNALS__` (`invoke`, `transformCallback`, command `plugin:event|listen`), tanpa `@tauri-apps/api`.
- **Keamanan:**
  - Hanya webview `chrome` yang punya capability. Command app punya permission sendiri (`AppManifest::commands`).
  - Webview halaman tanpa capability, dan `__TAURI_INTERNALS__` dihapus dari halaman sebelum skrip situs berjalan.
  - CSP chrome tanpa `unsafe-inline`.
  - Navigasi halaman hanya ke `http`, `https`, `about:blank`, dan `data:` untuk gambar. Skema lain ditolak.
  - Tidak ada opsi untuk mengabaikan galat SSL.
- **Tampilan:**
  - Token warna, tipografi, dan radius DESIGN.md §3–§5 menjadi CSS custom properties, dengan versi terang dan gelap lewat `prefers-color-scheme`.
  - Font Atkinson Hyperlegible Next memakai file yang sama dengan Android (`apps/android/app/src/main/res/font/atkinson_*.ttf`).
  - URL domain-dulu memakai `omnibox.displayUrl` (DESIGN.md §2).
  - Teks UI dalam bahasa Inggris, tanpa em dash. Lokalisasi menyusul di minggu 34, dari `strings.xml` seperti iOS.
- **Build:** profil release mengikuti `rust/Cargo.toml` (`opt-level`, `lto`, `codegen-units`, `strip`, `panic`).
- **Kode tes:** kode cek end-to-end berada di belakang feature Cargo `e2e` (bawaannya mati), dan tidak masuk build rilis.
- **Pemblokiran:** list WebKit dikompilasi sekali per `key` (`adblock.contentRules` dengan `force: false`), lalu diambil dari store di peluncuran berikutnya.
- **Aturan proyek:** tidak ada push dan tidak ada unggahan. Linux dibangun lewat `tool/linux_dev.sh`; Windows hanya dicek tipe (build penuh butuh Windows SDK).

**Tata letak desktop** (keputusan Claude dari DESIGN.md; pemilik bisa mengoreksi):

- **Strip tab 36 px** di atas.
  - Tab selebar 160–240 px, menyusut bila banyak, berisi favicon/inisial, judul satu baris 13/600, dan tombol ×.
  - Tab aktif memakai `paper`, tab lain `field`; tombol + di ujung strip.
- **Toolbar 52 px** di bawahnya.
  - Isinya Back, Forward, Reload/Stop, omnibox kapsul `field` (radius pill), dan tombol menu ⋮.
  - Omnibox diam menampilkan URL domain-dulu. Saat difokus, URL penuh terpilih.
- **Tinggi chrome total 88 px.** Halaman mengisi sisanya.

## Review Focus

- **Tab terakhir ditutup:** jendela tidak pernah kosong, karena tab baru dengan halaman tab baru terbuka. Tes: `TabList::close` pada tab terakhir mengembalikan `None`, dan e2e `last-tab` memeriksa ada 1 tab.
- **Teks dengan spasi, IP, `localhost`, dan alamat tanpa skema:** hasilnya diputuskan core (`omnibox.classifyInput`), tidak ditebak di UI. Tes e2e `omnibox`: "riverside daily" menjadi URL pencarian DuckDuckGo, sedangkan "127.0.0.1:<port>/page.html" menjadi URL itu sendiri.
- **Halaman menuju `file:`, `javascript:`, atau `ctbrowser:`:** navigasi ditolak dan tab tetap di halamannya. Tes e2e `schemes`.
- **Halaman membaca `__TAURI_INTERNALS__`:** hasilnya `undefined`, dan IPC tetap ditolak. Tes e2e `hardening`, dengan fixture `/fp.html` yang melapor ke `/fp?tauri=0|1`.
- **Jendela ditutup saat tab masih terbuka:** proses selesai tanpa hang. Tes e2e `quit`, yaitu proses keluar < 5 s setelah `close()`.

---

### Task 1: Kerangka `apps/desktop` dan bagian `desktop` di `tool/check.sh`

**Files:**
- Create: `apps/desktop/package.json`, `apps/desktop/ui/{index.html,tsconfig.json,src/main.ts,styles/tokens.css}`
- Create: `apps/desktop/src-tauri/{Cargo.toml,build.rs,tauri.conf.json,capabilities/chrome.json,src/main.rs,icons/}`, `apps/desktop/.gitignore`
- Modify: `tool/check.sh` (bagian `desktop`), `docs/.docs-audit.json` (hapus `apps/desktop` dari `ignorePaths`)

**Interfaces:**
- Produces:
  - `npm run build` di `apps/desktop` menjalankan `tsc -p ui` dan menulis `ui/dist/*.js`. `frontendDist` adalah `../ui`, dan `index.html` memuat `./dist/main.js` sebagai module.
  - `tool/check.sh desktop` menjalankan `npm ci`, `tsc --noEmit`, lalu `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, dan `cargo test` di `src-tauri`.

- [ ] **Step 1:** Buat kerangka. `main.rs` membuka jendela "CTBrowser" 1280×800 (minimum 640×480) dan webview `chrome` setinggi 88 px yang memuat `index.html` dengan teks "CTBrowser". Ikon dari `tool/make_icons.py` atau ikon Play (RGBA), lalu `cargo tauri icon` menghasilkan `.icns`/`.ico`/PNG.
- [ ] **Step 2: Tes awal.** Tambahkan tes `chrome_height_is_88` di `src-tauri/src/layout.rs`, yang memeriksa `layout::page_bounds(1280.0, 800.0) == (0.0, 88.0, 1280.0, 712.0)`.
  - Run: `cd apps/desktop/src-tauri && cargo test layout`
  - Expected: FAIL (`page_bounds` belum ada).
- [ ] **Step 3:** Implementasi `pub fn page_bounds(w: f64, h: f64) -> (f64, f64, f64, f64)` dan `pub const CHROME_H: f64 = 88.0` di `layout.rs`. Tinggi halaman `max(0, h − 88)`.
- [ ] **Step 4: Cek bagian desktop.**
  - Run: `tool/check.sh desktop`
  - Expected: `check ok: desktop`.
- [ ] **Step 5: Commit** `feat(desktop): apps/desktop skeleton on Tauri 2.13.0 (ADR-31)`

### Task 2: Core dan engine pemblokiran dengan cache

**Files:**
- Create: `apps/desktop/src-tauri/src/core.rs`, `src/engine/{mod.rs,macos.rs,linux.rs,windows.rs}`
- Create: `apps/desktop/wincheck/` (pola `spikes/desktop-tauri/wincheck`)

**Interfaces:**
- Consumes: `ct_core::api::init::init_core(CoreConfig)`, `ct_core::platform::dispatch::call`, dan `adblock.contentRules {"dir", "force": false}`. Field `ContentRulesInfo` yang dipakai: `key`, `files`, `user_file`, `user_key`, `cached`.
- Produces:
  - `core::start(data_dir: &Path, locale: &str, country: &str) -> Result<PathBuf, String>`. Folder data ada di `app.path().app_data_dir()`, dengan `Flavor::Prod` di build rilis dan `Flavor::Dev` di debug. Fungsi ini memuat engine (`adblock.loadEngine`).
  - Trait `Engine` sama dengan spike (`prepare`, `install`, `ready`).
  - Identifier list WebKit: `ct-<key>-<n>` dan `ct-user-<user_key>`.
    - **macOS:** `lookUpContentRuleListForIdentifier_completionHandler` dulu; kompilasi hanya bila tidak ada.
    - **Linux:** `webkit_user_content_filter_store_load` dulu, lalu `save`.

- [ ] **Step 1: Tes cache (RED).**
  - Tambahkan e2e `cache`: jalankan app dua kali pada folder data yang sama, dengan mode `CT_DESKTOP_CHECK=cache`. Run kedua harus mencetak `{"check":"cache","compiled":0}`, artinya semua list diambil dari store.
  - Run: `cargo run --features e2e` dua kali.
  - Expected: run kedua masih `compiled > 0` (RED), karena kode spike selalu mengompilasi ulang.
- [ ] **Step 2:** Port engine dari spike, ditambah lookup/load sebelum compile. Engine mencatat jumlah yang benar-benar dikompilasi di `Engine::compiled() -> usize` (bawaannya 0).
- [ ] **Step 3: GREEN.** Perintah yang sama. Expected: run kedua `compiled: 0`, dan e2e `block` (fixture `/ads728x90.png` tidak diminta) lulus.
- [ ] **Step 4: Linux dan Windows.**
  - Run: `tool/linux_dev.sh bash -c 'cd apps/desktop/src-tauri && cargo build --features e2e && CT_DESKTOP_CHECK=block xvfb-run -a /target/debug/ctbrowser'`, dan `cd apps/desktop/wincheck && cargo check --target x86_64-pc-windows-msvc`.
  - Expected: `"pass":true`, dan cek tipe Windows bersih.
- [ ] **Step 5: Commit** `feat(desktop): core in process and WebKit rule lists cached by key`

### Task 3: Model tab dan lapisan webview

**Files:**
- Create: `apps/desktop/src-tauri/src/tablist.rs` (murni, dengan tes), `src/tabs.rs` (webview), `src/commands.rs`

**Interfaces:**
- Produces (`tablist.rs`):
  - `#[derive(Clone, Serialize, PartialEq, Debug)] pub struct TabInfo { pub id: u32, pub url: String, pub title: String, pub loading: bool, pub incognito: bool, pub can_back: bool, pub can_forward: bool }`
  - `TabList::open(url: &str, incognito: bool) -> u32`: disisipkan tepat setelah tab aktif, lalu menjadi aktif.
  - `TabList::close(id) -> Option<u32>`: mengembalikan tab aktif baru, yaitu tetangga kanan, lalu kiri; `None` bila tidak ada tab tersisa.
  - `TabList::activate(id) -> bool`
  - `TabList::update(id, f: impl FnOnce(&mut TabInfo)) -> bool`
  - `TabList::list() -> Vec<TabInfo>`
  - `TabList::active() -> Option<u32>`
- Produces (`tabs.rs`, `commands.rs`, semua async dan chrome-only):
  - Command: `tab_open(url, incognito) -> u32`, `tab_activate(id)`, `tab_close(id)`, `tab_navigate(id, input)` (lewat `omnibox.classifyInput`; `Empty` diabaikan), `tab_back(id)`, `tab_forward(id)`, `tab_reload(id)`, `tab_stop(id)`, `tabs() -> Vec<TabInfo>`.
  - Event `tabs-changed` (payload `{tabs: Vec<TabInfo>, active: Option<u32>}`) dikirim hanya ke webview `chrome`, setiap kali daftar atau isi tab berubah.
  - Halaman baru memakai `about:blank` sampai halaman tab baru ada di minggu 33. Navigasi lewat `on_navigation` hanya untuk skema yang diizinkan.

- [ ] **Step 1: Tes `TabList` (RED).** Tes unit:
  - `open_inserts_after_active_and_activates`: urutan id `[1, 3, 2]` setelah open, activate(1), lalu open.
  - `close_active_moves_right_then_left`
  - `close_last_returns_none`
  - `activate_unknown_is_false`
  - `update_changes_only_that_tab`

  Run: `cargo test tablist`. Expected: FAIL.
- [ ] **Step 2:** Implementasi `TabList`.
- [ ] **Step 3:** Run `cargo test tablist`. Expected: 5 lulus.
- [ ] **Step 4: Lapisan webview.**
  - `tabs.rs` menghubungkan `TabList` dengan webview, dengan urutan `about:blank` → `install` → `navigate` seperti spike.
  - Judul, URL, `loading`, `can_back`, dan `can_forward` diperbarui dari `on_page_load` dan `on_document_title_changed`. `can_back` dan `can_forward` dibaca lewat `Webview::eval_with_callback` (ada di 2.13.0) pada `Finished`. Tauri tidak punya `go_back`, jadi `tab_back`/`tab_forward` menjalankan `history.back()`/`history.forward()` lewat `eval`, dan `tab_reload` memakai `Webview::reload`.
  - Menutup tab terakhir membuka tab baru `about:blank`.
- [ ] **Step 5: e2e.** Mode `tabs`, `last-tab`, dan `schemes` lulus di macOS dan di container Linux. Commit `feat(desktop): tab model, page webviews and tab commands`.

### Task 4: Chrome UI (strip tab, toolbar, omnibox)

**Files:**
- Create: `apps/desktop/ui/src/{ipc.ts,dom.ts,tabstrip.ts,toolbar.ts,omnibox.ts,shortcuts.ts}`, `ui/styles/{tokens.css,chrome.css}`, `ui/fonts/` (salinan Atkinson saat build)
- Test: `apps/desktop/ui/test/*.test.mjs` (`node --test` pada `ui/dist`)

**Interfaces:**
- Consumes: command dan event Task 3, `omnibox.displayUrl` (lewat `ct_call`).
- Produces:
  - `ipc.ts`:
    - `call<T>(cmd: string, args?: object): Promise<T>`
    - `core<T>(method: string, args?: object): Promise<T>`, yang membuka `{ok|err}` jawaban `ct_call` dan melempar `Error(err.message)`
    - `listen<T>(event: string, fn: (payload: T) => void): Promise<() => void>`
  - `dom.ts`: `h(tag: string, attrs?: Record<string, unknown>, ...children): HTMLElement`
  - `<ct-tabstrip>` dan `<ct-toolbar>` sebagai custom elements.
  - Shortcut: ⌘/Ctrl+T (tab baru), ⌘/Ctrl+W (tutup tab), ⌘/Ctrl+L (fokus omnibox), ⌘/Ctrl+R (reload), ⌘/Ctrl+1…9 (pindah tab).

- [ ] **Step 1: Tes `core` (RED).** Tes `core_unwraps_ok_and_throws_err` di `test/ipc.test.mjs`, dengan `__TAURI_INTERNALS__` tiruan yang menjawab `'{"ok":3}'` dan `'{"err":{"kind":"x","message":"no"}}'`.
  - Run: `npm run build && node --test ui/test`
  - Expected: FAIL.
- [ ] **Step 2:** Implementasi `ipc.ts` dan `dom.ts`. Run lagi. Expected: lulus.
- [ ] **Step 3: UI.**
  - Strip tab dan toolbar mengikuti tata letak di Global Constraints. Omnibox mengirim `tab_navigate`.
  - Semua kontrol punya `aria-label` dan bisa dipakai dengan keyboard. Fokus terlihat dengan outline 2 px `accent`.
  - Antislop berlaku: tanpa gradien atau bayangan dekoratif, dengan token DESIGN.md saja.
- [ ] **Step 4: e2e `omnibox`** (Review Focus 2) dan e2e `ui` (strip menampilkan judul tab fixture "Page") lulus di macOS. Tangkapan layar jendela disimpan untuk ditinjau.
- [ ] **Step 5: Commit** `feat(desktop): chrome UI with tab strip, toolbar and omnibox`

### Task 5: Pengerasan halaman dan keluar dengan bersih

**Files:**
- Modify: `apps/desktop/src-tauri/src/tabs.rs` (skrip awal dokumen), `src/main.rs` (keluar)

**Interfaces:**
- Produces: skrip awal dokumen di setiap frame webview halaman (`WebviewBuilder::initialization_script_for_all_frames`), dengan isi tetap ini:

  `delete window.__TAURI_INTERNALS__; delete window.__TAURI_EVENT_PLUGIN_INTERNALS__;`

- [ ] **Step 1: RED.** e2e `hardening` dengan fixture `/fp.html` yang melapor `typeof window.__TAURI_INTERNALS__`. Expected: `tauri=1` sebelum perubahan.
- [ ] **Step 2:** Tambahkan skrip itu. Bila objeknya tidak bisa dihapus (non-configurable), timpa dengan `Object.defineProperty(window, '__TAURI_INTERNALS__', {value: undefined})`, lalu catat temuannya.
- [ ] **Step 3: GREEN.** `tauri=0`, dan e2e `ipc` tetap `ok=0`.
- [ ] **Step 4:** e2e `quit` (Review Focus 5) lulus di macOS dan Linux.
- [ ] **Step 5: Commit** `fix(desktop): pages cannot see Tauri's internals`

### Task 6: Dokumen, cek penuh, dan catatan minggu 31

**Files:**
- Modify: `docs/00-index.md` §6, `docs/01-architecture.md` (pohon `apps/desktop`), `docs/08-timeline.md` (minggu 31), `apps/desktop/README.md`

- [ ] **Step 1:** Run `tool/check.sh desktop docs`, lalu semua mode e2e di macOS. Mode e2e di Linux dijalankan lewat `tool/linux_dev.sh` dengan Xvfb. Expected: semua `"pass":true` dan `check ok: desktop docs`.
- [ ] **Step 2:** Ukur paket rilis (`cargo tauri build --bundles dmg` di macOS, `deb` di Linux) dan catat di 09 §8 sebagai anggaran awal desktop.
- [ ] **Step 3: Commit** `docs: apps/desktop week 31`
