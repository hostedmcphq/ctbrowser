# Setelan setara Via: rencana implementasi

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Filter saya (editor, pemilih elemen, blokir domain/link dari tekan lama), user agent per situs, hapus data saat keluar, GPC/WebRTC/X-Requested-With, gambar (Selalu/Wi-Fi/Jangan + izin situs), dan toolbar yang sembunyi saat menggulir, di Android dan iOS.

**Architecture:** Core Rust memegang data dan aturan (engine pengguna kedua di `AdblockService`, field `Settings`/`SiteSettings` baru, preset user agent). Platform memakai dispatcher JSON yang ada (`adblock.*`, `sites.*`, `settings.*`) dan typed JNI `sitePermission` untuk izin `images`. Satu skrip pemilih (`picker.js`) dipakai kedua platform.

**Tech Stack:** Rust (adblock 0.13.5, rusqlite), Kotlin + WebView/androidx.webkit, Swift + WKWebView. Tanpa dependensi baru.

**Spec:** docs/decisions/2026-12-07-setelan-via.md (v1.1, disetujui pemilik "ya setuju semua").

## Global Constraints

- Tanpa dependensi atau aset baru selain `picker.js` (sekitar 3 KB). Unduhan APK arm64 release naik paling banyak 30 KB, diukur dengan `tool/size_report.py --download`.
- Jalur panas `check` (ADR-16) tidak boleh lebih lambat untuk pengguna tanpa Filter saya: engine pengguna kosong berarti satu `load()` atomik saja.
- Hapus saat keluar mati secara bawaan; Blokir WebRTC mati secara bawaan dengan peringatan; GPC nyala; toolbar sembunyi nyala.
- Tidak pernah "abaikan peringatan SSL" atau "matikan safe browsing". Tidak ada data yang keluar dari ponsel.
- Teks UI baru masuk ke 13 bahasa (en, ar, de, es, fr, hi, in/id, ja, ko, pt, ru, tr, vi) dengan pola kunci yang ada; tanpa em dash. `tool/check_l10n.py` hijau.
- `my-filters.txt` paling banyak 10 000 baris; lebih panjang ditolak dengan pesan.
- User agent per situs: `""`, `desktop`, `iphone`, `android`, `custom:<teks>`. Toggle Situs desktop yang dipilih di tab menang atas user agent situs; user agent situs menang atas "Situs desktop secara bawaan".
- Tes perangkat Android hanya di Redmi Note 17 Pro dan menunggu pemilik (HyperOS meminta izin pasang). JVM test, `cargo test`, dan simulator iOS jalan sekarang.
- Commit lokal di `native-apps`, trailer `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`. Tanpa push.

## Review Focus

1. Baris Filter saya yang tidak valid atau setengah diketik: tersimpan, dilaporkan di `invalid` dengan nomor baris, tidak ikut dibangun, dan tidak merusak baris lain.
2. Urungkan setelah blokir domain/elemen menghapus tepat baris itu, juga bila pengguna mengubah baris lain di antaranya.
3. iOS: pergantian user agent saat navigasi main frame berjalan membatalkan dan memuat ulang sekali saja, tanpa loop.
4. Hapus saat keluar di cold start berjalan sebelum sesi dipulihkan dan sebelum WebView memuat; tidak berjalan saat setelan mati.
5. Toolbar tidak pernah sembunyi di puncak halaman, di halaman error, saat omnibox/keyboard terbuka, atau saat TalkBack/VoiceOver aktif.

---

### Task 1: Core: Filter saya

**Files:**
- Create: `rust/src/app/my_filters.rs` (teks, validasi per baris, bangun engine pengguna)
- Modify: `rust/src/app/adblock.rs` (field `user`, urutan `check`/`check_navigation`, gabungan kosmetik), `rust/src/app/mod.rs` (wiring), `rust/src/domain/ports.rs` + `rust/src/infra/fs/filter_store.rs` (`read_my_filters`/`write_my_filters`), `rust/src/domain/model.rs` (`MyFilters`, `MyFiltersResult`, `InvalidLine`), `rust/src/api/adblock.rs`, `rust/src/platform/dispatch.rs`, content rules iOS (`rust/src/app/filters.rs`, `rust/src/infra/adblock/content_rules.rs`)
- Test: `rust/tests/my_filters.rs`, `rust/tests/dispatch.rs` (kontrak METHODS)

**Interfaces:**
- Produces: dispatcher `adblock.myFilters {}` → `{text, rules}`; `adblock.setMyFilters {text}` / `adblock.addMyFilter {rule}` / `adblock.removeMyFilter {rule}` → `{rules, invalid: [{line, text}]}`. `content_rules` juga menulis `rules-user.json` dan mengembalikan namanya di `ContentRulesInfo.user_file: Option<String>` dengan `user_key`.

- [ ] Step 1: Tulis test gagal di `rust/tests/my_filters.rs`:
  - `user_block_blocks_what_lists_allow` (`||ads.example^` memblokir `https://ads.example/x.js` dari `https://news.example/`).
  - `user_exception_frees_what_lists_block` (daftar memblokir `||tracker.example^`, `@@||tracker.example^` pengguna mengizinkan, dan request tetap dicatat di laporan).
  - `user_domain_rule_blocks_navigation` (`check_navigation("https://ads.example/")` = `Block`; bukti sintaks blokir domain).
  - `user_link_rule_blocks_only_that_address` (`|https://a.example/p?x=1|`).
  - `user_element_rule_hides_on_its_host_only` (`news.example##.promo` ada di CSS `cosmetic` news.example, tidak di other.example).
  - `user_cosmetic_exception_unhides_list_selector` (`news.example#@#.ad` menghapus `.ad` daftar).
  - `invalid_lines_are_kept_and_reported` (teks `"||ok.example^\n##[\n! komentar"` → rules 1, invalid `[{line: 2, text: "##["}]`, teks tersimpan utuh).
  - `add_does_not_repeat_and_remove_takes_exactly_that_line`.
  - `more_than_10000_lines_is_refused` (`InvalidInput`).
  - `empty_user_filters_leave_check_unchanged`.
- [ ] Step 2: `cargo test --test my_filters` → gagal (modul belum ada).
- [ ] Step 3: Implementasi. Validasi per baris memakai `FilterSet::add_filter`; baris kosong, `!`, dan `[` header bukan invalid. Engine pengguna = `Engine::from_filter_set(set, true)` + `use_resources(resources())`, disimpan `ArcSwapOption`; `None` bila tidak ada aturan valid. `check`: main frame → situs mati → pengecualian halaman di salah satu engine → engine pengguna (`exception` tanpa `matched` = allow dan dicatat; `matched` = blokir/redirect) → engine utama. Kosmetik: selector gabungan dikurangi `exceptions` pengguna; skrip disambung; `generichide` OR.
- [ ] Step 4: content rules: aturan pengguna dikonversi (`FilterSet::into_content_blocking`), blokir + `css-display-none` ke `rules-user.json`; `ignore-previous-rules` pengguna ditambahkan ke setiap chunk utama dan masuk hash kunci utama. Test di `rust/tests/content_rules.rs` (cfg apple) bila ada, atau test unit di `content_rules.rs`.
- [ ] Step 5: `cd rust && cargo test` hijau; `tool/check.sh rust` hijau.
- [ ] Step 6: Commit `feat(core): my filters, a small engine of the user's own rules checked first`.

### Task 2: Core: field Settings, SiteSettings, preset user agent

**Files:**
- Create: `rust/src/infra/sqlite/migrations/0005_site_ua_images.sql`, `rust/src/domain/user_agent.rs`
- Modify: `rust/src/domain/model.rs` (`Settings`: `clear_on_exit` false, `clear_on_exit_types` `"tabs,history,cookies,cache"`, `gpc` true, `block_webrtc` false, `images` `"always"`, `hide_toolbar_on_scroll` true; `SiteSettings`: `user_agent: String`, `images: PermissionState`; `SitePermission::Images` di indeks 8), `rust/src/app/settings.rs` (validate/repair: `images` ∈ always|wifi|never, `clear_on_exit_types` ⊆ tabs|history|cookies|cache), `rust/src/app/sites.rs` (`set_user_agent`, `effective` untuk Images), `rust/src/infra/sqlite/site_repo.rs`, `rust/src/api/sites.rs`, `dispatch.rs`
- Test: `rust/tests/sites.rs`, `rust/tests/settings.rs` (atau file test yang sudah memegang topik itu)

**Interfaces:**
- Produces: `sites.setSiteUserAgent {url_or_host, value}` (nilai di luar daftar → `InvalidInput`; `custom:` 1..=512 karakter tanpa kontrol); `sites.userAgentPresets {}` → `{iphone, android}`; `sitePermission(url, 8)` → Images: milik situs, else `never`→Block, `always`→Allow, `wifi`→Default (platform: Default = blokir saat jaringan berbayar).

- [ ] Step 1: Test gagal: default enam field Settings; `images: "sometimes"` ditolak dan di-repair; migrasi 0005 menambah kolom dengan default; `set_site_user_agent` menyimpan dan `""` menghapus baris default; nilai `custom:` kosong ditolak; `effective(Images)` untuk ketiga nilai global dan izin situs Allow/Block.
- [ ] Step 2: `cargo test` → gagal.
- [ ] Step 3: Implementasi.
- [ ] Step 4: `tool/check.sh rust` hijau. Commit `feat(core): settings and site fields for user agent, images, clear on exit, GPC, WebRTC, toolbar`.

### Task 3: Android: Filter saya

**Files:**
- Create: `apps/android/app/src/main/kotlin/com/ctbrowser/adblock/MyFilters.kt` (editor + aturan), `apps/android/app/src/main/kotlin/com/ctbrowser/browser/ElementPicker.kt` (panel + jembatan), `assets/picker.js` dibagi kedua platform (`apps/shared/picker.js`, disalin oleh build seperti `generic_hide.js`)
- Modify: `AdblockScreens.kt` (baris "Filter saya"), `BrowserActivity.kt` (menu halaman "Blokir elemen", tekan lama), strings 13 bahasa
- Test: `apps/android/app/src/test/kotlin/com/ctbrowser/adblock/MyFilterRulesTest.kt` (JVM), `apps/android/app/src/androidTest/kotlin/com/ctbrowser/MyFiltersTest.kt` (perangkat, ditunda)

**Interfaces:**
- Produces: `object MyFilterRules { fun domain(host: String): String /* "||host^" */; fun link(url: String): String /* "|url|" */; fun element(pageUrl: String, selector: String): String? /* "host##sel", host tanpa www. */; fun offersDomain(pageUrl: String, targetUrl: String): Boolean /* beda registrable domain */ }`.
- Consumes: dispatcher Task 1.

- [ ] Step 1: JVM test `MyFilterRulesTest` untuk keempat fungsi (termasuk `www.` dibuang, link dengan `|`/`^` di alamat tetap persis, situs sendiri tidak ditawarkan).
- [ ] Step 2: `./gradlew :app:testDevDebugUnitTest --tests '*MyFilterRulesTest'` gagal → implementasi → hijau.
- [ ] Step 3: Editor, tekan lama dengan snack bar Urungkan, pemilih elemen (WebMessageListener `ctPicker` hanya menerima pesan dengan token sesi pemilih, dari main frame), panel Lebih besar/Lebih kecil/Blokir/Batal; Back menutup.
- [ ] Step 4: Test perangkat ditulis (ditunda sampai pemilik ada). `tool/check.sh android` hijau. Commit.

### Task 4: iOS: Filter saya

**Files:**
- Create: `apps/ios/CTBrowser/Screens/MyFiltersScreen.swift`, `apps/ios/CTBrowser/Browser/ElementPicker.swift`
- Modify: `Adblock/ContentRules.swift` (daftar `rules-user.json` dengan kuncinya sendiri), `Screens/AdblockScreen.swift`, `Browser/BrowserViewController.swift` (menu halaman, context menu), `Localizable.xcstrings`
- Test: `apps/ios/CTBrowserTests/MyFiltersTests.swift`

- [ ] Step 1: Test simulator gagal: aturan `||<host lokal>^` memblokir gambar LocalServer setelah content rules dikompilasi ulang; `host##.promo` menyembunyikan elemen; pemilih (`picker.js` di `WKContentWorld` sendiri) mengembalikan selector stabil untuk `#id`, kelas, dan jalur `nth-of-type` ≤ 4 tingkat.
- [ ] Step 2: Implementasi → `xcodebuild test -only-testing:CTBrowserTests/MyFiltersTests` hijau. Commit.

### Task 5: User agent per situs (Android + iOS)

**Files:** Android `browser/TabWebViews.kt` (`applySite`), `tabs/TabStore.kt` (`Tab.desktopChosen`), `settings/SiteSettings.kt` (baris User agent + pilihan + Kustom); iOS `Browser/TabWebViews.swift`/`Browser.swift` (`customUserAgent`, batal + muat ulang sekali), `Screens/SiteSettingsScreen.swift`. Test: JVM `UserAgentChoiceTest` (fungsi murni `userAgentFor(choice, deviceUa, desktopUa, presets, desktopChosen, tabDesktop)`), iOS `SiteUserAgentTests` (LocalServer membaca header `User-Agent`).

- [ ] Test gagal → implementasi → hijau, kedua platform. Commit.

### Task 6: Hapus data saat keluar

**Files:** Android `settings/SettingsScreen.kt` (Privasi), `BrowserActivity.kt` (menu Keluar, cold start sebelum restore), pemakaian kode Hapus data penjelajahan yang ada; iOS `Screens/SettingsScreen.swift`, start app sebelum `TabStore` memulihkan. Test: JVM untuk parser jenis; iOS `ClearOnExitTests` (data ditanam, cold start disimulasikan, riwayat/tab/cookie kosong; setelan mati tidak menghapus).

- [ ] Test gagal → implementasi → hijau. Commit.

### Task 7: Privasi: GPC, WebRTC, X-Requested-With

**Files:** Android `TabWebViews.kt` (`Sec-GPC` bersama `DNT`, skrip document-start, `setRequestedWithHeaderOriginAllowList(emptySet())`), `SettingsScreen.kt`; iOS `Browser.swift` (header), `TabWebViews.swift` (`WKUserScript` semua frame), `SettingsScreen.swift`. Test iOS `PrivacySignalsTests`: header `Sec-GPC: 1` sampai di LocalServer, `navigator.globalPrivacyControl === true` di iframe, `typeof RTCPeerConnection === "undefined"` di halaman dan iframe kosong buatan halaman saat nyala.

- [ ] Test gagal → implementasi → hijau. Commit.

### Task 8: Gambar

**Files:** Android `TabWebViews.kt` (`blockNetworkImage` di `applySite`, callback jaringan untuk WebView hidup), `settings/SiteSettings.kt` (baris global + izin situs); iOS `Adblock/ContentRules.swift` atau file baru `Browser/ImageRules.swift` (daftar `resource-type: image`, `if-domain`/`unless-domain`), `NWPathMonitor`. Test iOS `ImagesTests` (gambar LocalServer tidak dimuat saat `never`; izin situs Allow menang).

- [ ] Test gagal → implementasi → hijau. Commit.

### Task 9: Toolbar Android sembunyi saat menggulir

**Files:** `browser/Chrome.kt`/`BrowserActivity.kt`, setelan di Tampilan. Pendekatan: bar dan WebView digeser `translationY` selama menggulir, layout ulang sekali saat gulir berhenti; syarat §5.6. Test perangkat ditunda; logika keputusan (kapan bar wajib tampil) di fungsi murni dengan JVM test `BarVisibilityTest`.

- [ ] Test gagal → implementasi → hijau. Commit.

### Task 10: Toolbar iOS sembunyi saat menggulir

**Files:** `Browser/BrowserViewController.swift`, `UI/TopBar.swift`; `setMinimumViewportInset`, `scrollView.contentInset`. Test `ToolbarHideTests` (gulir ke bawah menyembunyikan, ke atas memunculkan, puncak/halaman error/VoiceOver selalu tampil).

- [ ] Test gagal → implementasi → hijau. Commit.

### Task 11: Dokumen dan ukuran

- [ ] docs 02 (migrasi 0005), 03 (method dan field), 06, 07 §13, 09 §11.4, 10 (panel pemilih, editor); keputusan builder di §6 desain dicatat di dokumen keputusan.
- [ ] Ukur unduhan APK arm64 release terhadap dasar (sebelum Task 1) dan catat. Commit.
