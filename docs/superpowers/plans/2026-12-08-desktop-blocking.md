# apps/desktop · Pemblokiran setara ponsel (minggu 32) · Rencana

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task (aturan pemilik: inline, tanpa subagent). Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** pemblokiran desktop setara Android dan iOS (09 §3.7–§3.8). Cakupannya kosmetik, hitungan perisai, sakelar per situs, halaman diblokir, dan pop-up iklan. macOS selesai dan teruji. Linux dan Windows ditulis bersamaan dan baru diuji di VM di akhir (arahan pemilik, 8 Desember 2026).

**Architecture:**
- **`pagekit.rs` tanpa tipe webview.** Isinya:
  - skrip awal dokumen per navigasi frame utama;
  - keputusan navigasi frame utama;
  - pesan dari halaman ke Rust.

  Adapter per OS hanya menyambungkan tiga hal itu ke API mesinnya.
- **Saluran halaman ke Rust.** Satu saluran satu arah bernama `ct` (`webkit.messageHandlers.ct` di WebKit, `chrome.webview.postMessage` di WebView2), berisi JSON string. Jawaban kembali lewat `Webview::eval`.
- **macOS: delegate navigasi sendiri.** wry memanggil `on_navigation` untuk semua frame tanpa penanda frame utama, jadi macOS memasang delegate proxy. Proxy memutuskan sendiri, lalu meneruskan metode lain ke delegate wry.
- **Halaman diblokir digambar chrome.** Bila tab aktif diblokir, webview `chrome` mengisi jendela dan webview halaman disembunyikan.

**Tech Stack:** seperti minggu 31. Tauri `=2.13.0` (`unstable`), `objc2`/`objc2-web-kit` 0.3, `webkit2gtk` 3.1, `webview2-com` 0.39, TypeScript 7.0.2. Tanpa dependency baru; fitur `objc2-web-kit` boleh ditambah.

**Spec:**
- `docs/decisions/2026-12-07-desktop-tauri.md` (ADR-31, §3 arsitektur, §5 minggu 32)
- `docs/09-browser-design.md` §3.5, §3.7, §3.8 (perilaku yang ditiru dari iOS)
- `docs/decisions/2026-12-08-g-desktop.md`
- rencana minggu 31 `docs/superpowers/plans/2026-12-08-desktop-app.md` (Global Constraints-nya tetap berlaku)

## Global Constraints

- Semua Global Constraints rencana minggu 31 berlaku: versi, keamanan, CSP, teks Inggris tanpa em dash, kode e2e di belakang feature `e2e`.
- **Skrip yang sama dengan ponsel.** `generic_hide.js` diambil dari `apps/android/app/src/main/assets/js/` (`include_str!`), tidak disalin. Skrip perisai sama dengan `apps/ios/CTBrowser/Adblock/Shield.swift`, hanya cara kirimnya yang berbeda.
- **Batas pesan dari halaman** (07 §4.1, sama dengan iOS):
  - body ≤ 1 MB, `href` ≤ 2048 karakter;
  - ≤ 500 nama class/id, masing-masing 1–256 karakter;
  - ≤ 500 baris request per batch, URL ≤ 4096 karakter.

  Pesan yang melanggar dibuang tanpa jawaban. Hanya pesan dari frame utama yang diterima bila mesinnya bisa membedakan frame.
- **Navigasi frame utama** ke selain `http`, `https`, dan `about:blank` ditolak (minggu 31).
- **Navigasi subframe** hanya menolak `file:` dan skema app (`ctbrowser:`, `tauri:`, `ipc:`, `asset:`). `about:srcdoc`, `data:`, dan `blob:` dimuat.
- **Teks UI dari Android `strings.xml`, persis:**
  - "This page is blocked by your filters"
  - "A filter list you use blocks pages on %1$s. Open it only if you trust the site."
  - "Go back", "Open anyway"
  - "Pop-up ad blocked"
  - "Block ads on this site"
  - "No ads blocked on this page"
  - "%1$s ad or tracker blocked on this page" / "%1$s ads and trackers blocked on this page"
  - "Connection is secure. Site information" / "Not secure. Site information"
- **Ukuran tetap datar:** tanpa aset baru selain path ikon di `icons.ts`. Selisih DMG dilaporkan di Task 8.
- **Linux dan Windows:**
  - Linux hanya `cargo check` dan `clippy` di container, dengan `--cpus 2` dan `nice`, supaya Mac tidak lag ("lag parah", 8 Desember 2026).
  - Windows hanya `wincheck`.
  - Uji jalan keduanya menunggu VM.

## Review Focus

1. **Iframe yang sah tetap jalan.** Iframe `srcdoc`, `blob:`, atau `data:` harus memuat; minggu 31 membatalkannya di macOS karena `on_navigation` berlaku untuk semua frame. Dikunci e2e `frames` di Task 2.
2. **Pesan palsu dari halaman tidak berbahaya.** Situs bisa mengirim pesan `ct` palsu atau sangat besar. App tidak boleh crash, macet, atau menjalankan jawaban di luar batas. Dikunci tes `pagekit` di Task 1.
3. **Sakelar situs tidak memicu muat ulang tanpa henti.** Setelah perisai situs dimatikan, tautan ke halaman lain di situs yang sama dimuat sekali. Dikunci e2e `site` di Task 4 (hitungan request halaman di fixture).
4. **Halaman diblokir tidak ikut ke tab lain.** Pindah ke tab lain mengembalikan area halaman, dan kembali ke tab yang diblokir menampilkannya lagi. Dikunci e2e `blocked` di Task 3.
5. **Pop-up dari tab incognito tetap incognito.** Pop-up yang diizinkan dari tab incognito membuka tab incognito. Dikunci e2e `popup` di Task 5.

---

### Task 1: `pagekit`, logika halaman lintas OS

**Files:**
- Create: `apps/desktop/src-tauri/src/pagekit.rs`, `apps/desktop/src-tauri/src/pagekit/shield.js`, `apps/desktop/src-tauri/src/pagekit/fallback.js`
- Modify: `apps/desktop/src-tauri/src/main.rs` (`mod pagekit;`)

**Interfaces:**
- Produces:
  - `pub enum Post { WebKit, WebView2 }`
  - `pub fn page_scripts(url: &str, post: Post) -> Vec<String>`: skrip awal dokumen frame utama. Urutannya: prelude `__ctPost`, perisai (WebKit saja), shim `ctGeneric`, `generic_hide.js`, skrip host berpenjaga `location.host`, lalu fallback. Skrip host dilewati bila `adblock.hostScript` kosong.
  - `pub fn static_scripts(post: Post) -> Vec<String>`: sama dengan `page_scripts` tanpa skrip host, untuk mesin yang tidak bisa mengganti skrip per navigasi.
  - `pub enum NavKind { Link, Other, BackForward, Reload, Form }`
  - `pub enum Decision { Allow { rules: bool }, Deny, Blocked, Rewrite(String) }`
  - `pub fn decide(url: &str, kind: NavKind, get: bool) -> Decision`
  - `pub fn subframe_allowed(url: &str) -> bool`
  - `pub fn open_anyway(url: &str)`, `pub fn opened_anyway(url: &str) -> bool`: host yang dibuka lewat "Open anyway", disimpan selama app berjalan.
  - `pub enum Reply { Eval(String), Counted }`
  - `pub fn on_message(tab_id: u32, body: &str) -> Option<Reply>`

- [ ] **Step 1: Write the failing tests** in `pagekit.rs` `mod tests`. Core tidak dijalankan, sehingga `hostScript` kosong, `checkNavigation` Allow, dan `isSiteEnabled` true.
  - `scripts_post_through_the_os`:
    - `page_scripts(u, Post::WebKit)[0]` mengandung `webkit.messageHandlers.ct.postMessage`.
    - Versi `WebView2` mengandung `chrome.webview.postMessage` dan tidak berisi skrip perisai (tidak mengandung `__ctRes`).
  - `scripts_carry_generic_hide`: salah satu skrip sama persis dengan `include_str!` dari `generic_hide.js`.
  - `host_guard_quotes_the_host`: `guard("a.example:8080", "X")` menghasilkan `if(location.host==="a.example:8080"){\nX\n}`, dengan host di-escape sebagai string JSON.
  - `non_web_main_frames_are_denied`: `decide` mengembalikan `Deny` untuk `file:///x`, `javascript:1`, `ctbrowser://x`, dan `data:text/html,x`. `https://a.example/` dengan `NavKind::Link` mengembalikan `Allow { rules: true }`.
  - `subframes_keep_srcdoc_blob_and_data`:
    - `subframe_allowed` true untuk `about:srcdoc`, `blob:https://a.example/1`, `data:text/html,x`, `https://a.example/`.
    - false untuk `file:///etc/hosts`, `ctbrowser://new-tab`, `tauri://localhost`, `ipc://localhost/x`, `asset://localhost/x`.
  - `opened_anyway_drops_rules`: setelah `open_anyway("https://b.example/x")`, `decide("https://b.example/y", Link, true)` mengembalikan `Allow { rules: false }`, dan `opened_anyway("https://b.example/")` true.
  - `messages_outside_the_limits_are_dropped`: `on_message` mengembalikan `None` untuk:
    - body bukan JSON
    - `k` tidak dikenal
    - body > 1 MB
    - `href` 2049 karakter
    - `generic` dengan `m` yang bukan string
    - `res` tanpa `r`
  - `generic_reply_targets_generic_css`: `on_message` untuk `generic` dengan CSS kosong (core mati) mengembalikan `None`. `generic_eval("a{}")` menghasilkan `window.__ctGenericCss&&__ctGenericCss("a{}")`.
  - `res_counts`: `on_message(1, r#"{"k":"res","h":"https://a.example/","r":[["https://ads.example/x.js","script"]]}"#)` mengembalikan `Some(Reply::Counted)`.

- [ ] **Step 2: Run, expect FAIL**

  Run: `cd apps/desktop/src-tauri && cargo test pagekit`
  Expected: FAIL (`pagekit` belum ada).

- [ ] **Step 3: Implement `pagekit.rs`**
  - **Skrip.**
    - `shield.js` adalah `Shield.script` iOS. Ganti `h.postMessage({h:..,r:..})` dengan `__ctPost(JSON.stringify({k:'res',h:location.href,r:..}))`; penjaga `h` menjadi `typeof __ctPost==='function'`.
    - `fallback.js` adalah fallback iOS. Ia mengirim `{k:'cosmetic',h:location.href}` dan mendefinisikan `window.__ctApply(p)`, yang memasang `p.css` dan menjalankan `p.script` seperti iOS.
    - Prelude: `window.__ctPost=function(m){webkit.messageHandlers.ct.postMessage(m)}` (WebKit) atau `...chrome.webview.postMessage(m)` (WebView2). Bila sudah ada, prelude tidak menimpanya.
    - Shim: `window.ctGeneric={onmessage:null,postMessage:function(m){__ctPost(JSON.stringify({k:'generic',m:m}))}}`.
  - **`on_message`.**
    - `generic`: `m` di-parse sebagai `{href, classes, ids}` lalu ke `adblock.hiddenSelectors`. Hasilnya `Eval(generic_eval(css))`, atau `None` bila CSS kosong.
    - `cosmetic`: `adblock.cosmeticForUrl` menjadi `Eval("window.__ctApply&&__ctApply(<json>)")`, atau `None` bila `css` dan `script` kosong.
    - `res`: setiap baris ke `adblock.checkRequest` dengan `req = {url, source_url: h, is_main_frame: false, accept: accept(kind), tab_id}`. `accept` memakai pemetaan `Shield.accept` iOS. Hasilnya `Counted`.
  - **`decide`.**
    1. Bukan `allowed()` (minggu 31): `Deny`.
    2. `about:blank`: `Allow { rules: true }`.
    3. Untuk `Link`/`Other` dengan `get`, dan host belum `opened_anyway`: `adblock.checkNavigation`. `Block` menjadi `Blocked`, `Rewrite { url }` menjadi `Rewrite(url)`.
    4. Selain itu `Allow { rules: isSiteEnabled(url) && !opened_anyway(url) }`.

    `allowed` pindah dari `tabs.rs` ke `pagekit.rs`; `tabs.rs` memakainya dari sana.

- [ ] **Step 4: Run, expect PASS**

  Run: `cd apps/desktop/src-tauri && cargo test pagekit && cargo clippy --all-targets --all-features -- -D warnings`
  Expected: semua tes `pagekit` lulus, clippy bersih. Fungsi yang belum dipakai diberi `allow(dead_code)` sementara, dan izin itu dicabut di Task 2.

- [ ] **Step 5: Commit**: `feat(desktop): pagekit, the page logic every engine shares`

### Task 2: macOS, delegate navigasi, skrip per navigasi, dan pesan halaman

**Files:**
- Create: `apps/desktop/src-tauri/src/engine/macos/nav.rs` (proxy), `apps/desktop/src-tauri/src/engine/macos/messages.rs`
- Move: `engine/macos.rs` menjadi `engine/macos/mod.rs`
- Modify: `engine/mod.rs`, `page.rs`, `tabs.rs`, `tablist.rs`, `main.rs`, `Cargo.toml` (fitur `objc2-web-kit`: `WKNavigationDelegate`, `WKNavigationAction`, `WKFrameInfo`, `WKUserScript`, `WKScriptMessage`, `WKScriptMessageHandler`, `WKWebView`, `WKWebViewConfiguration`, `WKPreferences`, `WKContentWorld`), `e2e/mod.rs`, `e2e/fixture.rs`

**Interfaces:**
- Consumes: `pagekit::{page_scripts, decide, subframe_allowed, on_message, Decision, NavKind, Reply}`.
- Produces:
  - `Engine::install(&self, webview: &tauri::Webview, tab: u32) -> Result<(), String>` (parameter baru `tab`)
  - `Engine::forget(&self, tab: u32)` (bawaan kosong), dipanggil dari `Tabs::close`
  - `crate::tabs::app() -> &'static AppHandle` (`OnceLock`, diisi di `setup`)
  - `Tabs::counted(&self, app, id)`: membaca `adblock.tabStats` ke `TabInfo.blocked`/`trackers` lalu emit
  - `Tabs::blocked_page(&self, app, id, url)` (badannya di Task 3; di Task ini cukup menyimpan `url` dan emit)
  - `TabInfo` bertambah `blocked: u32`, `trackers: u32`, `blocked_page: Option<String>`

- [ ] **Step 1: Write the failing e2e checks.**
  - **My filters e2e** (`main.rs`), ditambah: `##.ct-e2e-generic`, `127.0.0.1##.ct-e2e-host`, `127.0.0.1##+js(set-constant, ctE2E, 7)`, `/e2e-blocked.html$document`, `||localhost^$popup`.
  - **Halaman fixture baru:**
    - `/cosmetic.html`: `<div class="ct-e2e-generic">`, `<div class="ct-e2e-host">`, dan skrip inline yang segera memanggil `fetch('/cos?const='+(window.ctE2E===7?1:0))`.
    - `/frames.html`: iframe `srcdoc` yang memanggil `fetch('/frame?srcdoc=1')`, dan iframe dari `blob:` yang memanggil `fetch(location.origin... '/frame?blob=1')`.
  - **Mode `cosmetic`** lulus bila:
    - fixture menerima `/cos?const=1`, yang membuktikan skrip host jalan sebelum skrip halaman;
    - `eval_with_callback` di tab memberi `getComputedStyle(...).display == "none"` untuk kedua div setelah 2 s.
  - **Mode `frames`** lulus bila fixture menerima `/frame?srcdoc=1` dan `/frame?blob=1`.
  - **Mode `shield`** lulus bila setelah `/page.html` selesai, `snapshot().tabs[0].blocked >= 1`.

- [ ] **Step 2: Run, expect FAIL**

  Run: `cd apps/desktop/src-tauri && for m in cosmetic frames shield; do CT_DESKTOP_CHECK=$m cargo run -q --features e2e | grep CT_DESKTOP; done`
  Expected:
  - `cosmetic` gagal (`const=0`, display bukan none);
  - `frames` gagal (srcdoc dibatalkan);
  - `shield` gagal (`blocked` belum ada).

- [ ] **Step 3: Implement**
  - **`install` di macOS (per tab):**
    1. `preferences.javaScriptCanOpenWindowsAutomatically = false`.
    2. `removeAllUserScripts` (tetap; ini juga menghapus global Tauri).
    3. Message handler `ct` di dunia `.page`.
    4. Proxy `CtNavigation` membungkus `navigationDelegate` wry yang sekarang. Proxy disimpan per tab di `MacEngine` bersama `rules_on: bool`, lalu dilepas di `forget`.
  - **`CtNavigation` (`define_class!`).**
    - Menimpa `respondsToSelector:` (true bila dirinya atau delegate wry menjawab) dan `forwardingTargetForSelector:` (ke delegate wry).
    - Mengimplementasi `webView:decidePolicyForNavigationAction:decisionHandler:`:
      - `shouldPerformDownload` atau `targetFrame` nil: teruskan ke wry.
      - Subframe: `subframe_allowed` menentukan Allow atau Cancel.
      - Frame utama: `decide`, dengan `NavKind` dari `navigationType` dan `get` dari `httpMethod`.
        - `Deny`: Cancel.
        - `Blocked`: Cancel, lalu `Tabs::blocked_page` lewat `run_on_main_thread`.
        - `Rewrite(u)`: Cancel, lalu `loadRequest(u)`.
        - `Allow { rules }`: bila `rules != rules_on`, list dipasang atau dilepas (`addContentRuleList` / `removeAllContentRuleLists`). Bila berubah dan navigasinya GET bukan BackForward: Cancel, lalu `loadRequest(action.request)` sekali. Selain itu skrip pengguna dibangun ulang dari `page_scripts(url, Post::WebKit)` (`atDocumentStart`, `forMainFrameOnly: true`, dunia `.page`), lalu Allow.
  - **`CtMessages`.**
    1. Hanya `frameInfo.isMainFrame`. Body `NSString` menjadi `String`.
    2. `on_message` dijalankan di thread latar.
    3. `Eval(js)` menjadi `app().get_webview(label).eval(js)`; `Counted` menjadi `Tabs::counted` di main thread.
  - **`tabs.rs`.** `on_page_load` `Started` (commit di macOS) memanggil `adblock.resetTabStats`, lalu mengosongkan `blocked`, `trackers`, dan `blocked_page`. Pemanggilan `engine.install` mendapat `id`.

- [ ] **Step 4: Run, expect PASS**

  Run: perintah Step 2, ditambah mode minggu 31 (`block tabs last-tab schemes omnibox ui clicks hardening quit`).
  Expected: semua `"pass":true`.

- [ ] **Step 5: Commit**: `feat(desktop): macOS cosmetics, shield count and frame-aware navigation`

### Task 3: Halaman diblokir

**Files:**
- Create: `apps/desktop/ui/src/blocked.ts`
- Modify: `layout.rs`, `tabs.rs`, `commands.rs`, `build.rs`, `capabilities/chrome.json`, `main.rs`, `ui/src/main.ts`, `ui/src/types.ts`, `ui/styles/chrome.css`, `e2e/mod.rs`, `e2e/fixture.rs`

**Interfaces:**
- Consumes: `TabInfo.blocked_page`, `pagekit::open_anyway`.
- Produces:
  - `layout::chrome_height(h: f64, full: bool) -> f64`
  - command `tab_blocked_back(id)` dan `tab_open_anyway(id)`
  - elemen `<ct-blocked>`

- [ ] **Step 1: Write the failing tests.**
  - **Unit:** `chrome_fills_the_window_for_a_blocked_tab`: `chrome_height(800.0, true) == 800.0` dan `chrome_height(800.0, false) == 88.0`.
  - **Fixture:** `/e2e-blocked.html`.
  - **e2e `blocked`:**
    1. Buka `/page.html`, lalu navigasi ke `/e2e-blocked.html`.
    2. Periksa:
       - `blocked_page` berisi URL itu;
       - fixture tidak pernah menerima `/e2e-blocked.html`;
       - `chrome_eval` memberi `innerHeight` > 88, dan `<ct-blocked>` terlihat dengan teks "This page is blocked by your filters".
    3. Buka tab kedua: `innerHeight` chrome kembali 88. Aktifkan tab pertama: tinggi itu kembali penuh.
    4. `tab_blocked_back`: `blocked_page` kosong, url `/page.html`.
    5. Navigasi ke halaman diblokir lagi, lalu `tab_open_anyway`: fixture menerima `/e2e-blocked.html`.

- [ ] **Step 2: Run, expect FAIL**

  Run: `cargo test layout && CT_DESKTOP_CHECK=blocked cargo run -q --features e2e | grep CT_DESKTOP`
  Expected: unit gagal karena `chrome_height` belum ada; e2e gagal.

- [ ] **Step 3: Implement**
  - **`Tabs::blocked_page`:** mengisi `blocked_page` dan `url`, `loading = false`, lalu relayout.
  - **`relayout` / `show_only`:**
    - Bila tab aktif punya `blocked_page`, chrome setinggi jendela dan webview halaman tab itu disembunyikan.
    - Selain itu chrome 88 px. Navigasi tab lewat omnibox mengosongkan `blocked_page`.
  - **`tab_blocked_back`:** mengosongkan `blocked_page` saja. Navigasinya dibatalkan, jadi webview masih menampilkan halaman sebelumnya.
  - **`tab_open_anyway`:** `pagekit::open_anyway(url)`, kosongkan, lalu navigasi.
  - **`<ct-blocked>`:**
    - Isinya judul, kalimat "A filter list you use blocks pages on {host}...", tombol utama "Go back", dan tombol kedua "Open anyway".
    - Hanya tampil untuk tab aktif dengan `blocked_page`. Memakai token DESIGN.md dan fokus keyboard ke "Go back".

- [ ] **Step 4: Run, expect PASS**

  Run: Step 2, ditambah `npm run check` di `apps/desktop`.
  Expected: lulus.

- [ ] **Step 5: Commit**: `feat(desktop): the blocked page`

### Task 4: Perisai di toolbar dan sakelar per situs

**Files:**
- Modify: `ui/src/toolbar.ts`, `ui/src/icons.ts`, `ui/src/types.ts`, `ui/styles/chrome.css`, `menu.rs`, `commands.rs`, `build.rs`, `capabilities/chrome.json`, `tabs.rs`, `tablist.rs`, `main.rs`, `e2e/mod.rs`

**Interfaces:**
- Consumes: `TabInfo.blocked`, `Tabs::counted`, `Engine` (proxy macOS menerapkan `rules` di navigasi berikutnya).
- Produces:
  - `TabInfo.site_enabled: bool`
  - command `shield_menu(id)` (popup menu native)
  - `Tabs::set_site(&self, app, id, enabled: bool) -> Result<(), String>`: memanggil `adblock.setSiteEnabled`, lalu memuat ulang tab

- [ ] **Step 1: Write the failing e2e checks.**
  - **`shield`** (diperluas): setelah `/page.html`, `chrome_eval` atas badge tombol situs sama dengan `blocked`.
  - **`site`:**
    1. Buka `/page.html`.
    2. `set_site(false)`: dalam 3 s fixture menerima `/ads728x90.png`, dan `site_enabled == false`.
    3. Navigasi ke `/page.html?2`: fixture menerima request halaman itu tepat sekali (Review Focus 3).
    4. `set_site(true)`, lalu muat ulang: hitungan `/ads728x90.png` tidak bertambah.

- [ ] **Step 2: Run, expect FAIL**

  Run: `for m in shield site; do CT_DESKTOP_CHECK=$m cargo run -q --features e2e | grep CT_DESKTOP; done`
  Expected: FAIL.

- [ ] **Step 3: Implement**
  - **Tombol situs di awal omnibox,** menggantikan span gembok.
    - Ikonnya sama dengan tombol situs omnibox Android (path Material Symbols dari drawable-nya), dengan badge `blocked` bila > 0.
    - `aria-label`/`title`: "Connection is secure. Site information" untuk https, "Not secure. Site information" untuk lainnya.
  - **`shield_menu`** adalah popup native. Isinya:
    1. Baris nonaktif berisi hitungan (plural Android, atau "No ads blocked on this page").
    2. `CheckMenuItem` "Block ads on this site", hanya untuk http(s).

    Event menu memakai id `shield-site` dan tab target disimpan saat menu dibuka.
  - **`site_enabled`** diisi dari `adblock.isSiteEnabled` setiap url tab berubah.

- [ ] **Step 4: Run, expect PASS**

  Run: Step 2, ditambah `npm run check`.
  Expected: lulus.

- [ ] **Step 5: Commit**: `feat(desktop): site button with the shield count and the per-site switch`

### Task 5: Pop-up

**Files:**
- Modify: `tabs.rs` (`on_new_window`), `ui/src/toolbar.ts`, `ui/src/main.ts`, `e2e/mod.rs`, `e2e/fixture.rs`

**Interfaces:**
- Consumes: `adblock.checkPopup`, `Tabs::open`, `Tabs::counted`.
- Produces:
  - event `popup-blocked` ke chrome, berisi `{ tab: u32 }`;
  - `Tabs::open_from(&self, app, opener: u32, url: &str) -> Result<u32, String>`: tab baru tepat sesudah pembukanya, dengan incognito mengikuti pembuka.

- [ ] **Step 1: Write the failing e2e `popup`.**
  - **Fixture `/popup.html`:**
    - `<a id=ad href="http://localhost:PORT/popup-target.html" target=_blank>`
    - `<a id=ok href="/page.html" target=_blank>`
  - **Klik `#ad`** (eval di tab). Setelah 1 s:
    - jumlah tab tetap;
    - `blocked` pembuka +1;
    - pesan toolbar "Pop-up ad blocked";
    - fixture tidak menerima `/popup-target.html`.
  - **Klik `#ok`:** tab +1, url tab baru berakhir `/page.html`, dan posisinya tepat sesudah pembuka.
  - **Ulangi `#ok` dari tab incognito:** tab barunya incognito.

- [ ] **Step 2: Run, expect FAIL**

  Run: `CT_DESKTOP_CHECK=popup cargo run -q --features e2e | grep CT_DESKTOP`
  Expected: FAIL. Tanpa handler, wry membuka jendela sendiri atau tidak membuka apa pun.

- [ ] **Step 3: Implement.** `on_new_window(url, features)` di builder halaman:
  - Bukan `allowed`: `Deny`.
  - `checkPopup(url, opener_url, tab)`: `Deny`, `Tabs::counted(opener)`, emit `popup-blocked`. Toolbar menampilkan "Pop-up ad blocked" 3 s di `.message`.
  - Selain itu: `Deny` lalu `open_from` lewat `run_on_main_thread`. Ruling: `window.opener` hilang, sehingga login OAuth lewat pop-up belum jalan. Dibuka lagi di minggu 33 bersama banyak jendela.

  Bila klik lewat `eval` tidak dihitung WebKit sebagai gestur, cek memakai jalur lain yang dicatat sebagai ruling. Preferensi pop-up tidak diubah demi tes.

- [ ] **Step 4: Run, expect PASS**

  Run: Step 2, ditambah semua mode Task 2–4.
  Expected: lulus.

- [ ] **Step 5: Commit**: `feat(desktop): pop-up ads blocked, other pop-ups open as tabs`

### Task 6: Adapter Linux

**Files:**
- Modify: `engine/linux.rs`, `tabs.rs` (`on_navigation` hanya `cfg(windows)`), `tool/linux_dev.sh` (`--cpus "${CT_DOCKER_CPUS:-2}"`)

**Interfaces:**
- Consumes: `pagekit::*`, `Engine::install(webview, tab)`, `Engine::forget`.
- Produces: perilaku Task 2–5 di WebKitGTK.

- [ ] **Step 1: Cari penanda frame utama** di WebKitGTK 4.1 (`webkit2gtk-sys` 3.1 di volume `ct-cargo`, dokumentasi WebKitGTK). Catat temuannya di ledger.
  - **Bila ada:** `decide-policy` milik app menangani frame utama seperti proxy macOS, dan `UserContentManager` dibangun ulang per navigasi.
  - **Bila tidak ada:** tetap `decide-policy` milik app, tetapi:
    - pemeriksaan halaman diblokir hanya untuk navigasi yang dimulai app (alamat yang diketik atau dibuka);
    - subframe memakai `subframe_allowed`;
    - skrip memakai `static_scripts(Post::WebKit)` sekali per tab.

    Ini dicatat sebagai ruling.
- [ ] **Step 2: Implement:**
  - `register_script_message_handler("ct")` dan `script-message-received::ct` ke `on_message`;
  - list dipasang atau dilepas lewat `user_content_manager_add_filter` / `remove_all_filters`;
  - `forget` per tab.
- [ ] **Step 3: Check**

  Run: `nice -n 19 tool/linux_dev.sh bash -c 'cd apps/desktop/src-tauri && cargo check --all-targets --all-features && cargo clippy --all-targets --all-features -- -D warnings'`
  Expected: bersih.
- [ ] **Step 4: Commit**: `feat(desktop): Linux engine on pagekit`

### Task 7: Adapter Windows

**Files:**
- Modify: `engine/windows.rs`, `tabs.rs` (hapus `on_navigation`), `apps/desktop/wincheck/src/*` (sertakan `pagekit.rs` lewat `#[path]`), `wincheck/ct_core_stub` (tanda tangan yang dipakai `pagekit`)

**Interfaces:**
- Consumes: `pagekit::*`.
- Produces: perilaku Task 2–5 di WebView2.

- [ ] **Step 1: Implement**
  - **`WebResourceRequested`** dengan `tab_id` tab, sehingga request nyata langsung dihitung. Setelah request diblokir, `Tabs::counted` dipanggil paling sering sekali per 500 ms. Bila `rules` mati untuk tab itu, request tidak diperiksa.
  - **`NavigationStarting`** (frame utama) ke `decide`:
    - `Blocked`/`Deny`: `Cancel`.
    - `Rewrite`: `Cancel`, lalu `Navigate`.
    - `NavKind` dari `NavigationKind` (bila tersedia) dan `IsUserInitiated`.
  - **`FrameNavigationStarting`** ke `subframe_allowed`.
  - **`AddScriptToExecuteOnDocumentCreated(static_scripts(Post::WebView2))`** sekali per tab. Skrip host lewat fallback asinkron; ini dicatat sebagai ruling.
  - **`WebMessageReceived`:** `TryGetWebMessageAsString` ke `on_message`.
- [ ] **Step 2: Check**

  Run: `cd apps/desktop/wincheck && cargo check --target x86_64-pc-windows-msvc`
  Expected: bersih.
- [ ] **Step 3: Commit**: `feat(desktop): Windows engine on pagekit`

### Task 8: Dokumen, ukuran, cek penuh

**Files:**
- Modify: `docs/09-browser-design.md` §3.8 (paragraf desktop), `docs/08-timeline.md` (baris 32), `apps/desktop/README.md`

- [ ] **Step 1: Ukuran.** Ukur DMG release dan bandingkan dengan 3 089 002 B minggu 31. Bila naik lebih dari 5%, catat penyebabnya.
- [ ] **Step 2: Dokumen.**
  - 09 §3.8 mendapat ringkasan desktop: proxy navigasi macOS, `pagekit`, saluran `ct`, halaman diblokir di chrome, pop-up sebagai tab, serta ruling Linux dan Windows.
  - Baris minggu 32 di 08 diberi status selesai.
- [ ] **Step 3: Cek**

  Run: `tool/check.sh desktop docs`, ditambah semua mode e2e.
  Expected: `check ok: desktop docs`, dan semua mode `"pass":true`.
- [ ] **Step 4: Commit**: `docs: apps/desktop week 32`
