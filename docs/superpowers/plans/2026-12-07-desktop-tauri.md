# Desktop Tauri · Spike G-DESKTOP · Rencana

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking. Aturan pemilik proyek ini: eksekusi inline, tanpa subagent.

**Goal:** mengukur gate G-DESKTOP di macOS, Linux, dan Windows dengan spike Tauri 2, sebelum kode produk `apps/desktop` ditulis.

**Architecture:** satu app spike di `spikes/desktop-tauri/` terdiri dari:
- jendela dengan webview `chrome` (HTML polos);
- webview halaman per tab (`Window::add_child`);
- `ct_core` sebagai dependency path;
- adapter pemblokiran per OS lewat `Webview::with_webview`.

Mode ukur (`CT_SPIKE=measure`) mencetak satu baris JSON per kriteria. Server HTTP lokal di dalam spike mencatat request yang benar-benar sampai, untuk membuktikan pemblokiran.

**Tech Stack:** Tauri `=2.13.0` (feature `unstable`), wry dari Tauri, `objc2-web-kit` (macOS), `webkit2gtk` (Linux), `webview2-com` (Windows), dan `ct_core` (Rust core proyek ini). Versi crate platform ikut versi yang dipakai Tauri 2.13.0 (lihat `cargo tree`), bukan dipilih sendiri.

**Spec:** `docs/decisions/2026-12-07-desktop-tauri.md` (ADR-31, gate di §4). Rencana `apps/desktop` (minggu 31 dst.) ditulis setelah gate tercatat.

## Global Constraints

- Tauri dikunci `=2.13.0`. `with_webview` mengikuti `webview2-com`, `webkit2gtk`, dan `objc2-web-kit` milik versi itu (docs.rs Tauri).
- Spike adalah kode buang. Ia tinggal di `spikes/desktop-tauri/`, tidak ikut `tool/check.sh`, tidak dipaketkan, dan tanpa framework UI: chrome berupa `ui/index.html` dan `ui/chrome.js` polos.
- Hanya webview `chrome` yang boleh memanggil `ct_call` (capability `chrome`). Webview halaman tidak punya capability.
- Tidak ada push, tidak ada CI, tidak ada unggahan. Pengukuran Windows memakai mesin pemilik atau CI, keduanya atas kata pemilik.
- Linux diukur di container Docker Ubuntu 24.04 arm64 dengan Xvfb. Angkanya ditandai "container".
- Jangan menyentuh app, simulator, atau sertifikat BIShare.
- Ambang gate (spec §4):
  1. Pemblokiran aktif sebelum halaman pertama dimuat.
  2. 20 tab × 3 putaran tanpa crash atau deadlock.
  3. RAM per tab ≤ 110% dari mode `baseline`.
  4. Cold start ≤ 1000 ms (median dari 5).
  5. Ukuran paket tercatat.

## Review Focus

- **Navigasi pertama sebelum aturan terpasang.** Halaman pertama setiap tab tidak boleh memuat `/ads728x90.png`. Tab dibuat di `about:blank`, aturan dipasang, baru `navigate`. Tes: log server di Task 3, 4, 5 untuk halaman pertama tab baru.
- **Situs mencoba IPC.** `window.__TAURI_INTERNALS__.invoke('ct_call', …)` dari webview halaman harus gagal. Tes: fixture `/ipc.html` melapor ke server `/ipc?ok=0|1`; yang diharapkan `ok=0`.
- **Tab incognito.** Tab incognito tidak membawa cookie tab normal. Tes: `/set-cookie` di tab normal, lalu `/echo-cookie` di tab incognito mencatat header `Cookie` kosong.
- **Menutup tab aktif.** Tab lain harus tampil dan tidak ada webview yatim. Tes: putaran 20 tab memeriksa jumlah webview anak jendela sama dengan jumlah tab setelah tiap penutupan.
- **Jendela diubah ukurannya.** Webview halaman mengikuti di bawah chrome. Tes: mode ukur mengubah ukuran ke 900×700, lalu memeriksa bounds tab aktif `y = 80` dan `height = 620`.

---

### Task 1: Rust core untuk desktop WebKit (Linux)

**Files:**
- Modify: `rust/Cargo.toml` (cfg `adblock` dengan `content-blocking`)
- Modify: `rust/src/api/adblock.rs:82-94` (`content_rules` untuk Linux)
- Modify: `rust/tests/content_rules.rs:3` (`#![cfg(...)]`)
- Create: `tool/linux_dev.sh`, `tool/docker/linux-dev.Dockerfile`

**Interfaces:**
- Produces: `adblock.contentRules` (dispatcher) bekerja di `target_os = "linux"`. `tool/linux_dev.sh <cmd…>` menjalankan perintah di container Ubuntu 24.04 arm64 dengan repo di `/repo`, toolchain Rust stabil, `libwebkit2gtk-4.1-dev`, dependensi Linux Tauri 2 (`build-essential curl wget file libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev`), dan `xvfb`. Cache cargo memakai volume bernama `ct-cargo`.

- [ ] **Step 1: Image dan skrip.** Buat Dockerfile dan `tool/linux_dev.sh`: `docker build -t ct-linux-dev -f tool/docker/linux-dev.Dockerfile tool/docker`, lalu `docker run --rm -v "$PWD:/repo" -v ct-cargo:/root/.cargo/registry -w /repo ct-linux-dev "$@"`.
- [ ] **Step 2: Jalankan tes sebelum diubah.**
  Run: `tool/linux_dev.sh bash -c 'cd rust && cargo test --test content_rules'`
  Expected: `running 0 tests`. File tes itu masih `#![cfg(target_os = "macos")]`, jadi di Linux belum ada yang diuji (RED).
- [ ] **Step 3: Ubah cfg.**
  - Di `rust/Cargo.toml`, blok `adblock` dengan `content-blocking` pindah ke `[target.'cfg(any(target_os = "ios", target_os = "macos", target_os = "linux"))'.dependencies]`. `rusqlite` sistem tetap hanya untuk iOS/macOS.
  - `content_rules` di `api/adblock.rs` dan `#![cfg]` di `tests/content_rules.rs` memakai `any(target_os = "ios", target_os = "macos", target_os = "linux")`.
  - Teks galat untuk OS lain menjadi `"content rules are for WebKit platforms"`.
- [ ] **Step 4: Tes hijau di dua OS.**
  Run: `tool/linux_dev.sh bash -c 'cd rust && cargo test --test content_rules'` dan `(cd rust && cargo test --test content_rules)`
  Expected: keduanya lulus dengan jumlah tes yang sama (> 0).
- [ ] **Step 5: Suite penuh dan ukuran Android tetap.**
  Run: `tool/check.sh rust` dan `python3 -I tool/size_report.py --download`
  Expected: `check ok: rust`, dan unduhan Android sama dengan 2822 KB ± 1 KB. Android tidak memakai target `linux`.
- [ ] **Step 6: Commit** `feat(core): content rules on Linux WebKit for the desktop (ADR-31)`

### Task 2: Kerangka spike (macOS dulu)

**Files:**
- Create: `spikes/desktop-tauri/src-tauri/{Cargo.toml,build.rs,tauri.conf.json,capabilities/chrome.json,src/main.rs,src/tabs.rs,src/fixture.rs,src/measure.rs,src/engine/mod.rs}`
- Create: `spikes/desktop-tauri/ui/{index.html,chrome.js}`, `spikes/desktop-tauri/README.md`

**Interfaces:**
- Consumes: `ct_core::api::init::init_core(CoreConfig)` dan `ct_core::platform::dispatch::call(&str, &str) -> String`.
- Produces:
  - `#[tauri::command] fn ct_call(method: String, args: String) -> String`, terdaftar hanya untuk label `chrome`.
  - `struct Tabs { open(&self, url: &str, incognito: bool) -> tauri::Result<String>, activate(&self, label: &str), close(&self, label: &str), labels(&self) -> Vec<String> }`. Chrome setinggi `CHROME_H = 80.0` logical px; tab aktif di `(0, 80)` dengan tinggi `inner_height − 80`; tab lain disembunyikan.
  - `fixture::serve() -> (u16, Arc<Mutex<Vec<String>>>)`: server `std::net` di `127.0.0.1:0` yang mencatat setiap path dan header `Cookie`. Rutenya:
    - `/page.html`: `<img src="/ok.png">` dan `<img src="/ads728x90.png">`
    - `/ok.png`, `/ads728x90.png`
    - `/ipc.html`
    - `/set-cookie`, `/echo-cookie`
  - `trait Engine { fn prepare(&self, core_dir: &Path) -> Result<()>; fn install(&self, wv: &tauri::Webview) -> Result<()> }`, ditambah `fn engine() -> Box<dyn Engine>` per `cfg(target_os)`.
  - `measure::run(app) -> Vec<serde_json::Value>`, satu objek per kriteria: `{"gate":1..5,"pass":bool,…}`.

- [ ] **Step 1: Kerangka.**
  - `main.rs`: Tauri builder dengan jendela 1280×800, webview `chrome` (`WebviewUrl::App("index.html")`), dan `Tabs`.
  - Core di-init pada folder sementara: `CoreConfig{data_dir: <tmp>, flavor: Flavor::Dev, locale: "en", country: "", total_ram_mb: 8192, utc_offset_minutes: 0}`.
  - Spike mengisi My filters `"/ads728x90.\n"` lewat `ct_call("adblock.setMyFilters", {"text": …})`, lalu memanggil `adblock.loadEngine`.
  - Tauri `=2.13.0` dengan feature `unstable`.
  - `capabilities/chrome.json`: `"webviews": ["chrome"]`, izin `core:default` dan command `ct_call`.
- [ ] **Step 2: Jalankan.**
  Run: `cd spikes/desktop-tauri/src-tauri && cargo run`
  Expected: jendela tampil, chrome bisa mengetik alamat dan membuka tab, dan `ct_call("adblock.engineStatus","{}")` dari konsol chrome menjawab `{"ok":…}`.
- [ ] **Step 3: Tes IPC dari halaman.**
  - Fixture `/ipc.html` mencoba `window.__TAURI_INTERNALS__.invoke('ct_call', {method:'adblock.engineStatus', args:'{}'})`.
  - Hasilnya dilapor ke `/ipc?ok=1` bila berhasil, atau `/ipc?ok=0` bila gagal atau `__TAURI_INTERNALS__` tidak ada.
  - Run: `CT_SPIKE=ipc cargo run`
  - Expected: log server berisi `/ipc?ok=0`.
- [ ] **Step 4: Commit** `spike(desktop): Tauri window, chrome webview, tabs, fixture server`

### Task 3: Adapter macOS dan pengukuran macOS

**Files:**
- Create: `spikes/desktop-tauri/src-tauri/src/engine/macos.rs`

**Interfaces:**
- Consumes: `Engine` dari Task 2, dan `adblock.contentRules {"dir": <core_dir>/content_rules, "force": false}` yang menulis `rules-<n>.json` dan `user` (rust/src/app/filters.rs).
- Produces: `MacEngine`, yang mengimplementasikan `Engine`:
  - `prepare` mengompilasi setiap file JSON dengan `WKContentRuleListStore::defaultStore().compileContentRuleListForIdentifier_encodedContentRuleList_completionHandler`, lalu menyimpan `WKContentRuleList`-nya.
  - `install` memanggil `addContentRuleList` pada `WKUserContentController` dari `with_webview` (`webview.controller()`).

- [ ] **Step 1: Uji pemblokiran (RED).**
  - Run: `CT_SPIKE=block cargo run`, dengan `install` masih kosong.
  - `Tabs::open` membuat tab di `about:blank`, memanggil `install`, lalu navigasi ke `/page.html`.
  - Expected: log server berisi `/ads728x90.png`. Ini RED: belum terblokir.
- [ ] **Step 2: Implementasi `MacEngine`.** Kompilasi berjalan di main thread lewat `with_webview`, dengan callback ke channel. `prepare` ditunggu selesai sebelum tab pertama dibuka.
- [ ] **Step 3: Uji lagi.**
  Run: `CT_SPIKE=block cargo run`
  Expected: log berisi `/page.html` dan `/ok.png`, tanpa `/ads728x90.png`, dan baris `{"gate":1,"pass":true}`.
- [ ] **Step 4: Mode ukur.** `measure::run` mengerjakan lima hal:
  - **Gate 1:** seperti Step 3, ditambah halaman demo `https://riverside-daily.pages.dev/` dengan list Standard. Hanya dicatat, bukan syarat lulus.
  - **Gate 2:** 20 tab `/page.html` × 3 putaran: buka, aktifkan masing-masing, tutup semua. Setiap putaran memeriksa `Tabs::labels().len()` sama dengan jumlah webview anak jendela.
  - **Gate 3:** 10 tab halaman demo, tunggu 10 s, lalu hitung `rss_total_kb` = RSS proses app + semua proses `com.apple.WebKit.*` milik app. Pemilik dicari lewat `ps -o pid,rss,command` dan responsible pid dari `launchctl procinfo`; bila tidak ada, ukur saat Safari tertutup dan catat caranya. Hasilnya `rss_per_tab_kb` = total / 10.
  - **Gate 4:** proses yang sama diluncurkan 5 kali oleh `measure.rs` (`std::process::Command` pada biner sendiri dengan `CT_SPIKE=cold`). Waktu dihitung dari `main` sampai `PageLoadEvent::Finished` halaman pertama. Hasilnya median.
  - **Review Focus:** cookie incognito (`/echo-cookie` tanpa `Cookie`), dan resize ke 900×700 (bounds tab `y=80`, `h=620`).
- [ ] **Step 5: Baseline Gate 3.**
  - `CT_SPIKE=baseline` membuka 10 halaman demo yang sama tanpa webview `chrome`, tanpa engine, dan tanpa `ct_core` init.
  - Rasio = `rss_per_tab_kb` ukur / baseline.
  - Expected: `{"gate":3,"ratio":…,"pass":ratio<=1.10}`.
- [ ] **Step 6: Gate 5.**
  Run: `cargo tauri build --bundles dmg` (tanpa tanda tangan).
  Expected: ukuran `.dmg` dan `.app` tercatat.
- [ ] **Step 7: Commit** `spike(desktop): macOS content rules engine and G-DESKTOP measurements`, beserta output JSON di `spikes/desktop-tauri/results/macos.json`.

### Task 4: Adapter Linux dan pengukuran (container)

**Files:**
- Create: `spikes/desktop-tauri/src-tauri/src/engine/linux.rs`

**Interfaces:**
- Consumes: JSON yang sama dari `adblock.contentRules`, dan `tool/linux_dev.sh` dari Task 1.
- Produces: `LinuxEngine`, yang mengimplementasikan `Engine`:
  - `prepare` memanggil `webkit2gtk::UserContentFilterStore::new(<core_dir>/wk_filters)`, lalu `save(id, &glib::Bytes, None, cb)` per file.
  - `install` memanggil `add_filter` pada `webview.inner().user_content_manager()`.

- [ ] **Step 1: RED.**
  Run: `tool/linux_dev.sh xvfb-run -a bash -c 'cd spikes/desktop-tauri/src-tauri && CT_SPIKE=block cargo run'`, dengan `install` kosong.
  Expected: `/ads728x90.png` ada di log.
- [ ] **Step 2: Implementasi `LinuxEngine`.** Bila `UserContentFilterStore` tidak ada di `webkit2gtk` versi Tauri 2.13.0, berhenti dan catat. Kriteria "Would change if" di spec §2 terpenuhi, dan Linux memakai runner-up.
- [ ] **Step 3: GREEN.** Perintah yang sama. Expected: tanpa `/ads728x90.png`, dan `{"gate":1,"pass":true}`.
- [ ] **Step 4: Ukur.** `CT_SPIKE=measure` dan `CT_SPIKE=baseline` di `xvfb-run`. RSS dihitung dari proses app + `WebKitWebProcess` + `WebKitNetworkProcess`. Gate 5: `cargo tauri build --bundles appimage,deb`.
- [ ] **Step 5: Commit** `spike(desktop): Linux content filter engine and measurements (container)`, beserta `results/linux-container.json`.

### Task 5: Adapter Windows (kode dan uji kompilasi di Mac; ukur di Windows)

**Files:**
- Create: `spikes/desktop-tauri/src-tauri/src/engine/windows.rs`, `spikes/desktop-tauri/MEASURE-WINDOWS.md`

**Interfaces:**
- Consumes: `ct_core::api::adblock::check_request(RequestInfo) -> Verdict` (rust/src/api/adblock.rs:47). `RequestInfo{url, source_url, is_main_frame, accept, tab_id}`.
- Produces: `WinEngine`, yang mengimplementasikan `Engine`:
  - `prepare` tidak melakukan apa-apa, karena engine sudah dimuat.
  - `install` mengambil `CoreWebView2` dari `webview.controller()`, lalu memanggil `AddWebResourceRequestedFilter("*", COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL)` dan `add_WebResourceRequested`.
  - Handler membangun `RequestInfo` dari `Request().Uri()` dan URL halaman tab, lalu memanggil `check_request`. Bila hasilnya `Verdict::Block`, handler menjawab `CreateWebResourceResponse(None, 403, "Blocked", "")`.

- [ ] **Step 1: Uji kompilasi di Mac.**
  Run: `rustup target add x86_64-pc-windows-msvc && cd spikes/desktop-tauri/src-tauri && cargo check --target x86_64-pc-windows-msvc`
  Expected: lolos tanpa galat. Linking tidak diuji di Mac.
- [ ] **Step 2: Petunjuk ukur.** `MEASURE-WINDOWS.md` berisi:
  - prasyarat: Rust, WebView2 Runtime, dan Visual Studio Build Tools;
  - perintah `CT_SPIKE=block|measure|baseline cargo run --release` dan `cargo tauri build --bundles msi`;
  - lokasi menulis `results/windows.json`.

  RSS dihitung dari proses app + semua `msedgewebview2.exe` anak proses app.
- [ ] **Step 3: Commit** `spike(desktop): WebView2 request blocking adapter (Windows measured on the owner's machine)`.

### Task 6: Catatan gate

**Files:**
- Create: `docs/decisions/2026-12-xx-g-desktop.md` (tanggal hari pengukuran)
- Modify: `docs/08-timeline.md` (baris minggu 30), `docs/01-architecture.md` (Konsekuensi ADR-31 bila ada OS yang gagal)

- [ ] **Step 1: Tabel per OS.** Isi tabel kriteria 1–5 dari `results/*.json`. Setiap angka ditulis bersama cara ukur dan mesinnya: Mac ini; container arm64; mesin Windows pemilik, atau "menunggu" bila belum ada.
- [ ] **Step 2: Keputusan per OS.**
  - Lulus: OS itu lanjut ke rencana `apps/desktop`.
  - Gagal: OS itu memakai runner-up native, dengan alasan di ADR-31.
  - Menunggu: Windows tanpa mesin.
- [ ] **Step 3: Cek dan commit.**
  Run: `tool/check.sh docs`
  Expected: `check ok: docs`.
  Commit: `docs: G-DESKTOP results (ADR-31)`.
