# 00 · Index — CTBrowser

Versi 1.14 · 19 Desember 2026 · berjalan (ADR-36: hemat data; versi 1.13 — ADR-35: profil; versi 1.12 — ADR-34: DMG macOS lzma; versi 1.11 — desktop macOS, Windows dan Linux dengan Tauri 2, ADR-31, docs/decisions/2026-12-07-desktop-tauri.md; versi 1.10 — rebrand CTBrowser, docs/decisions/2026-12-07-rebrand-ctbrowser.md: nama, id `com.ctbrowser`, crate `ct_core`, domain `ctbrowser.com` dan landing Next.js; versi 1.9 — § domain: kebijakan privasi di `ctbrowser.com`; versi 1.8 — §3.3: `adblock` tanpa `embedded-domain-resolver`, Public Suffix List sebagai data, `addr` hanya untuk tes; versi 1.7 — status iOS di §3.4 dan struktur repo §6: browser iOS minggu 23–24 di simulator; versi 1.6 — ADR-30, toolchain iOS di §3.1, platform iOS 17+/macOS 14+ di §3.4; versi 1.5 — minggu 16: Mozilla Readability 0.6.0 di §3.2; versi 1.4 — minggu 13 selesai: G-PARITY, kode Flutter dihapus; versi 1.3 — UI native di atas Rust core, ADR-24 sampai ADR-27; versi 1.2 — Fase 1 selesai; versi 1.1 — Fase 0; versi 1.0 — draf)

Pemilik: Billion Group (support@billiongroup.net)

---

## 1. Tentang proyek

CTBrowser adalah browser mobile dan desktop yang ringan, cepat, dan bersih dari iklan. UI ditulis native di ponsel (Android: Kotlin dengan View platform; iOS: Swift) dan dengan Tauri 2 di desktop (macOS, Windows, Linux; ADR-31), logika inti (pemblokir iklan, penyimpanan, klasifikasi input address bar, manajemen filter list) ditulis sekali dengan Rust dan dipanggil lewat JNI (Android) atau C ABI (Apple) (ADR-24, ADR-25). Halaman web dirender oleh WebView bawaan sistem (Android System WebView, WKWebView, WebView2, WebKitGTK) yang dipakai langsung, jadi CTBrowser tidak membawa engine render sendiri maupun runtime UI. Itulah sumber ukuran kecilnya.

Fase 0–3 dan minggu 8 dibangun dengan Flutter; UI itu dipindahkan ke Kotlin di minggu 9–13 (08 §3), dan kode Flutter dihapus 4 Desember 2026 setelah G-PARITY (08 §5).

Target pengguna: pengguna Android di seluruh dunia, terutama dengan perangkat menengah ke bawah dan kuota data terbatas, yang ingin browser tanpa iklan dan pelacak tetapi tidak mau memasang browser 130 MB+. Pemblokir memakai list open source sebanyak yang masih masuk anggaran memori, termasuk list regional otomatis per bahasa (ADR-15).

Cara menghasilkan: **tidak ada di MVP**. CTBrowser tidak menampilkan iklan (itu bertentangan dengan produknya). Opsi pasca rilis dicatat di dokumen 08 §8 (kemitraan mesin pencari, versi Pro sekali beli). Keputusan monetisasi diambil setelah ada data retensi (ADR-12).

### 1.1 Lingkup MVP (masuk)

| Fitur | Ringkas | Detail |
|---|---|---|
| Multi-tab | Tab normal dan incognito, pengalih tab berbentuk grid, batas WebView hidup dengan pembekuan tab latar | 09 §2 |
| Address bar (omnibox) | Deteksi URL vs kata kunci, saran dari history/bookmark lokal dan mesin pencari | 09 §4 |
| Navigasi | Back, forward, refresh/stop, progress bar, pull-to-refresh | 09 §2.5 |
| Ad & tracker blocker | `adblock` crate (adblock-rust) di Rust: blokir request jaringan + cosmetic filtering (CSS injection) + scriptlet + redirect resource | 09 §3 |
| Filter list | Katalog OSS uBlock Origin (uBlock, EasyList, AdGuard, Peter Lowe, 39 regional), preset Standar/Maksimal, diunduh saat pertama kali dibuka, engine diserialisasi ke disk | 09 §3.2 |
| Bookmark dan history | SQLite yang dikelola Rust | 02 |
| Incognito | Tanpa history, tanpa cache persisten, cookie terpisah sejauh platform mengizinkan | 09 §5 |
| Pengaturan lengkap | Tampilan (address bar atas/bawah), pencarian, privasi, shields, tab, unduhan, per situs | 10 §5 |
| Akses terbuka | Secure DNS (DoH); anti-DPI setelah tinjauan hukum | 09 §10 |
| Download manager | Android `DownloadManager` sistem, daftar unduhan di SQLite | 09 §6 |
| Kelengkapan setara Chrome | Menu konteks tautan/gambar, video layar penuh, unggah file, izin situs, find in page, grup tab, tab yang baru ditutup, mode baca, simpan offline, print, Add to Home screen, gestur toolbar, dan lainnya (tanpa layanan khusus Google) | 09 §11 |

### 1.2 Di luar lingkup MVP

Sinkronisasi antar perangkat, akun pengguna, ekstensi, terjemahan halaman, VPN, dompet kripto, AI assistant, tema kustom, backend sendiri, panel admin. Beberapa ada di backlog (08 §8).

### 1.3 Prinsip yang mengikat semua dokumen

1. **Ringan dulu.** Setiap dependensi baru harus menjelaskan biaya ukurannya (KB per ABI) di PR. Anggaran ukuran: dokumen 09 §8.
2. **UI tipis, inti tebal.** UI native hanya menggambar dan meneruskan event. Keputusan (blokir atau tidak, URL atau pencarian, kapan update filter) ada di Rust.
3. **Hot path tanpa jaringan dan tanpa alokasi besar.** Pemeriksaan request adblock harus selesai di bawah 50 µs p99 di Rust (09 §8.2).
4. **Privasi bawaan.** Tidak ada telemetri default. Crash report hanya dengan persetujuan (07 §6).
5. **Android dulu, platform lain siap.** Kode platform-spesifik dikurung di adapter (01 §3), domain tidak tahu platform.
6. **Tidak ada fitur tanpa ukuran.** Setiap fitur punya metrik lokal (misal jumlah request diblokir per halaman) yang bisa dilihat pengguna atau dipakai di benchmark.

---

## 2. Daftar dokumen

| No | Dokumen | Isi |
|---|---|---|
| 00 | [Index](00-index.md) | Dokumen ini. Lingkup, tech stack, identitas, struktur repo, glosarium, ADR ringkas |
| 01 | [Architecture](01-architecture.md) | Diagram sistem, lapisan UI native dan Rust, struktur folder lengkap, alur utama, bridge Kotlin ↔ Rust, ADR |
| 02 | [Database](02-database.md) | Skema SQLite (Rust, `rusqlite`), indeks, FTS, migrasi, file engine adblock, retensi |
| 03 | [API Spec](03-api-spec.md) | Kontrak Rust core (semua fungsi `api::*`) dan pintunya (JNI bertipe, dispatcher JSON), DTO, error, endpoint eksternal (filter list, saran pencarian), kanal WebView ↔ app |
| 04 | [Services](04-services.md) | Service di Rust: adblock engine, filter manager, storage, omnibox, downloads; contoh kode integrasi adblock-rust |
| 05 | [Admin Panel](05-admin-panel.md) | Tidak ada di MVP; rencana remote config ringan |
| 06 | [Mobile App](06-mobile-app.md) | App Android Kotlin: lapisan, Store, DI manual, navigasi, integrasi WebView, build release, pengujian, migrasi dari Flutter |
| 07 | [Security](07-security.md) | Model ancaman, isolasi incognito, keamanan WebView, integritas filter list, privasi, rilis |
| 08 | [Timeline](08-timeline.md) | Riset pasar, asumsi, fase, tabel per minggu, gate, backlog |
| 09 | [Browser Design](09-browser-design.md) | Inti produk: tab lifecycle, pipeline adblock, omnibox, incognito, download, performa dan anggaran ukuran |
| 10 | [Design System](10-design-system.md) | Token, tipografi, komponen (omnibox, tab grid, shield), motion, aksesibilitas |
| 11 | [Asset Prompts](11-asset-prompts.md) | Ikon app, splash, grafis store, prompt generatif |

Dokumen 12 (identitas per app) tidak berlaku: CTBrowser adalah satu app.

Urutan baca untuk orang baru: 00, 01, 09, 04, 03, 06, 02, 07, 08, 10, 11.

---

## 3. Tech stack

Versi bertanda "terverifikasi" dicek pada tanggal yang disebut di baris itu (crates.io, Maven Central lewat deps.dev, toolchain lokal). Versi lain dikunci di minggu 9 (spike G-NATIVE) dan ditulis balik ke sini.

### 3.1 Toolchain

| Komponen | Versi | Catatan |
|---|---|---|
| Rust | 1.99.1 (terverifikasi 4 Desember 2026, lokal) | Edition 2021; target iOS `aarch64-apple-ios` dan `aarch64-apple-ios-sim` |
| Android Gradle Plugin | 9.5.3 (terverifikasi 19 Desember 2026, Google Maven) | DSL baru dan Kotlin bawaan AGP (`android.newDsl`, `android.builtInKotlin` default); compileSdk 37, targetSdk 36 |
| Kotlin | 2.5.0 (terverifikasi 19 Desember 2026, Maven Central) | Kotlin bawaan AGP 9; versinya dipilih lewat classpath `kotlin-gradle-plugin` di `apps/android/build.gradle.kts` |
| Gradle | 9.9.4 (terverifikasi 19 Desember 2026, services.gradle.org) | |
| Android NDK | 27.0.12077973 (r27, terpasang lokal) | 28.2 juga terpasang; versi dikunci di `ndkVersion` minggu 9 |
| `cargo-ndk` | 4.1.2 (terverifikasi 2 Desember 2026, crates.io) | Membangun `libct_core.so` per ABI dari task Gradle `buildRust` (01 §7.3), menggantikan Cargokit |
| JDK | 17+ | Untuk Gradle dan AGP |
| Xcode | 27.2 (terverifikasi 4 Desember 2026, lokal) | Fase 8; SDK iOS 27.2, simulator iOS 27.2 |
| Swift | 6.4.2 (Xcode 27.2), mode bahasa 6 | `SWIFT_VERSION 6.0` di `apps/ios/project.yml` |
| xcodegen | 2.49.0 (terverifikasi 4 Desember 2026, Homebrew, MIT) | Membangkitkan `CTBrowser.xcodeproj` dari `apps/ios/project.yml`; tidak masuk app |

Toolchain era Flutter (Flutter 3.47.7, `flutter_rust_bridge_codegen` 2.13.0, Cargokit) tidak dipakai lagi sejak kode Flutter dihapus 4 Desember 2026.

### 3.2 App Android (UI, ADR-24)

| Komponen | Pilihan | Versi | Catatan |
|---|---|---|---|
| UI | View platform Android (`android.view`, `android.widget`), satu `Activity` | SDK | Tanpa AppCompat, Material Components, Compose, Fragment (ADR-24) |
| WebView | `android.webkit.WebView` + `androidx.webkit` | 1.18.0 (terverifikasi 3 November 2026; 1.19.0 masih alpha per 2 Desember 2026) | `addDocumentStartJavaScript`, `addWebMessageListener`, `setProfile`/`ProfileStore` (MULTI_PROFILE), `ProxyController` (ADR-22) |
| Daftar dan grid | `androidx.recyclerview:recyclerview` | 1.4.0 (terverifikasi 2 Desember 2026) | Pengalih tab, Bookmarks, History, Filter lists, saran omnibox |
| Pull-to-refresh | `androidx.swiperefreshlayout:swiperefreshlayout` | 1.2.0 (terverifikasi 2 Desember 2026) | Biaya ukuran diukur di spike; bila > 50 KB DEX, diganti View kecil sendiri |
| Thread | `java.util.concurrent` `Executor` + `Handler` main looper | SDK | Tanpa kotlinx.coroutines (ADR-24) |
| JSON | `org.json` | SDK | Dekode hasil dispatcher (ADR-25) |
| HTTP | `HttpURLConnection` | SDK | Filter list, saran pencarian, favicon (ADR-26) |
| DI | Manual (`AppGraph`) | — | 01 §6.1 |
| l10n | Resource string Android (`values/`, `values-in/`) | SDK | `en` sumber, `id` di MVP (folder `in`, kode lama Android); `localeFilters` di Gradle, pemilih bahasa di Settings (06 §11) |
| Font | Atkinson Hyperlegible Next 400/600 sebagai `res/font` | — | DESIGN.md §4 |
| Ikon | Vector drawable Material Symbols Rounded, hanya yang dipakai | — | Disalin dari repo Material Symbols (Apache 2.0), tanpa font ikon |
| Mode baca | Mozilla Readability (`Readability.js`, `Readability-readerable.js`) di `assets/js/readability/` | 0.6.0 (terverifikasi 4 Desember 2026 di npm, sha512 tarball dicocokkan; Apache 2.0, `LICENSE.md` ikut dibundel) | 25 KB terkompresi di APK (89 980 B mentah); dijalankan `evaluateJavascript` (09 §11.3) |
| Crash | Tidak ada SDK; Android vitals Play Console | — | ADR-27 |
| Tes unit | JUnit | 4.13.2 (terverifikasi 2 Desember 2026; lisensi EPL 1.0, hanya tes) | Store dengan sumber data palsu |
| Tes instrumented | `androidx.test` (runner, ext.junit), UiAutomator | stabil terbaru, dikunci minggu 9 (UiAutomator 2.4.1 terverifikasi 2 Desember 2026) | Emulator `bibrowser-test`, tidak masuk APK |

Tidak dipakai, dengan alasan: AppCompat/Material Components/Compose (ukuran; tema dari token sendiri), Hilt/Dagger/Koin (grafik kecil, 01 §6.1), OkHttp/Retrofit (tidak ada backend; `HttpURLConnection` cukup), Room/SQLDelight (SQLite dikelola Rust, ADR-03), kotlinx.serialization/Moshi/Gson (`org.json` cukup untuk dispatcher), Sentry Android (ADR-27), Play In-App Review (prompt rating diganti tautan ke listing, 06 §18).

### 3.3 Rust (core)

| Crate | Versi | Fitur | Catatan |
|---|---|---|---|
| `adblock` | 0.13.5 (terverifikasi) | `default-features = false`, `full-regex-handling`; `content-blocking` untuk iOS, macOS dan Linux (WebKit) | Fitur default `single-thread` dimatikan supaya `Engine` bisa dibagi antar thread (ADR-04, terverifikasi). Tanpa `embedded-domain-resolver`: domain diberikan `domain::psl` lewat `set_domain_resolver` (09 §8.4) |
| `rusqlite` | 0.41.1 (terverifikasi, `libsqlite3-sys` 0.39.1) | `bundled` di Android, Windows dan Linux; SQLite sistem di iOS/macOS | Android NDK tidak menyediakan `libsqlite` publik |
| `arc-swap` | 1.9.3 (terverifikasi) | | Tukar engine baru tanpa lock di hot path |
| `parking_lot` | 0.12.5 (terverifikasi) | | Mutex koneksi SQLite. 0.13 butuh rustc 1.95; toolchain lokal 1.94.1 |
| `anyhow` / `thiserror` | 1.0.104 / 2.0.21 (terverifikasi) | | `thiserror` untuk error domain, `anyhow` hanya di lapisan `api` |
| `url` | 2.5.8 (terverifikasi) | | Normalisasi URL history/omnibox |
| `percent-encoding` | 2.3.2 (terverifikasi) | | Dekode nama file; sudah ikut lewat `url`. Public Suffix List bukan crate lagi: data `rust/assets/psl.txt` dari `tool/make_psl.py`, dibaca `domain::psl` (09 §8.4). `addr` 0.15.6 tinggal dev-dependency untuk uji paritas `rust/tests/psl.rs` |
| `jni` | 0.22.4 (terverifikasi) | `default-features = false`, hanya `target_os = "android"` | Seluruh bridge Android (ADR-25) |
| `base64` | 0.22.1 (terverifikasi) | | Encode scriptlet `resources.json` saat dimuat; sudah ikut lewat `adblock` |
| `sha2` | 0.11.1 (terverifikasi) | | Checksum file engine dan filter list |
| `serde` + `serde_json` | 1.0.229 + 1.0.154 (terverifikasi) | `derive` | `engine.meta.json`, nilai `settings`, katalog, dispatcher JSON (ADR-25) |
| `log` | 0.4.35 (terverifikasi) | | Log ke logcat dengan tag `ct_core` lewat `__android_log_write` dari `liblog` NDK (`platform/android/logcat.rs`, ± 50 baris), tanpa crate `android_logger`; level Info ke atas |

`flutter_rust_bridge` (=2.13.0) dihapus dari `Cargo.toml` 4 Desember 2026 bersama kode Flutter (`libct_core.so` arm64 turun 120 KB terkompresi). Rust **tidak** membawa klien HTTP (`reqwest`/`ureq` + TLS menambah 1,5–3 MB per ABI). Transport jaringan di API platform, keputusan di Rust (ADR-26).

### 3.4 Platform

| Platform | UI | WebView | Status | Pemblokiran jaringan |
|---|---|---|---|---|
| Android 7.0+ (API 24) | Kotlin, View platform | Android System WebView (Chromium) | MVP | `shouldInterceptRequest` → JNI → Rust |
| iOS 17+ (ADR-30) | Swift, UIKit | WKWebView | Fase 8: browser (tab, incognito, perisai) jalan di simulator; layar Settings dan lainnya di minggu 25–26 | `WKContentRuleList` hasil konversi adblock-rust (`content-blocking`) |
| macOS 14+ (ADR-30) | Tauri 2, UI desktop HTML/TypeScript bersama (ADR-31) | WKWebView | Fase 9 | JSON content blocker yang sama dengan iOS → `WKContentRuleList` |
| Windows 10 1809+ | Tauri 2 (ADR-31) | WebView2 | Fase 9 | `WebResourceRequested` → Rust |
| Linux (WebKitGTK 4.1, Ubuntu 22.04+) | Tauri 2 (ADR-31) | WebKitGTK | Fase 9 | JSON content blocker yang sama → content filter WebKitGTK |

---

## 4. Identitas dan penamaan

| Hal | Nilai |
|---|---|
| Nama produk | CTBrowser |
| Nama pendek (launcher) | CTBrowser |
| Android `applicationId` | `com.ctbrowser` (app baru di Play: app dengan nama lama dihapus pemilik, docs/decisions/2026-12-07-rebrand-ctbrowser.md §5). Tidak bisa diganti setelah rilis pertama. Data app lama tidak dipindah: id baru berarti instalasi baru |
| iOS/macOS bundle id | `com.ctbrowser` (identifier Tauri desktop sama, ADR-31) |
| Paket Kotlin | `com.ctbrowser` (nama paket Dart `bi_browser` gugur bersama kode Flutter) |
| Nama crate Rust | `ct_core` (lib `libct_core.so` / `ct_core.framework` / `ct_core.dll`) |
| Repo | git lokal, branch kerja `native-apps`; nama folder checkout bukan bagian merek |
| Akun store | Google Play Console Billion Group; Apple Developer Billion Group |
| Judul listing Play | "Ad Blocker Browser: CTBrowser" (en; pola "<frasa pencarian>: <Brand>", 13 bahasa di docs/marketing/play-listing.md) |

---

## 5. Lingkungan dan domain

| Lingkungan | Isi | Catatan |
|---|---|---|
| Lokal | `./gradlew :app:installDevDebug` di `apps/android` (flavor `dev`) | Filter list dari URL asli atau file lokal `tool/fixtures/` |
| Staging | Build `staging` di Play Internal Testing | Mengarah ke mirror filter staging bila ada |
| Produksi | Play Store produksi | |

Domain:

| Domain | Fungsi | Fase |
|---|---|---|
| `ctbrowser.com` | Kebijakan privasi dan ketentuan (`/privacy`, `/terms`, `/id/…`), Cloudflare Pages proyek `ctbrowser` (docs/decisions/2026-12-07-rebrand-ctbrowser.md §6). Domain dibeli pemilik 7 Desember 2026 | Menunggu domain dipasang dan kata pemilik untuk deploy |
| `ctbrowser.com/` | Landing page (Next.js, pilihan pemilik; stack diperiksa saat mulai) di proyek Pages yang sama | Setelah Via-parity |
| `filters.ctbrowser.com` | Mirror filter list (Cloudflare Worker + R2), gzip, ETag | Backlog 08 §8 (MVP mengambil langsung dari sumber) |

---

## 6. Struktur repositori (ringkas)

```
./
  apps/android/   App Android Kotlin (proyek Gradle)
  apps/ios/       App iOS Swift (UIKit, proyek dari xcodegen), Fase 8
  apps/desktop/   App desktop Tauri 2 untuk macOS, Windows, Linux (ADR-31), Fase 9
  rust/           Crate ct_core — logika inti, termasuk bridge JNI (platform/android)
  tool/           check.sh, build_release.sh, size_report.py, make_*.py, bench
  docs/           Dokumen rencana ini
  DESIGN.md       Arah visual dan token
```

Implementasi acuan Flutter (`lib/`, `android/` host Flutter, `rust_builder/`, `third_party/`, `test/`, `integration_test/`, `pubspec.yaml`) dihapus 4 Desember 2026; isinya tetap ada di riwayat git (commit `8ad575a`).

Pohon lengkap: dokumen 01 §4.

---

## 7. Glosarium

| Istilah | Arti di proyek ini |
|---|---|
| Engine (adblock) | Instance `adblock::Engine` yang sudah memuat semua filter list aktif |
| Filter list | File teks aturan Adblock Plus/uBO/AdGuard (katalog 09 §3.2) |
| Preset | Kumpulan list aktif: Standar (RAM ≤ 4 GB) atau Maksimal (ADR-15) |
| `!#include` | Direktif list uBO yang menyisipkan sub-file dari origin yang sama; di-resolve `FilterService` |
| Network filter | Aturan yang memblokir atau mengizinkan request (`||ads.example^`) |
| Cosmetic filter | Aturan yang menyembunyikan elemen dengan CSS (`##.ad-banner`) |
| Scriptlet | Potongan JS dari aturan `+js(...)` yang disuntik ke halaman |
| `engine.dat` | Engine terserialisasi di disk; dimuat saat startup tanpa parsing ulang |
| Hot path | Kode yang berjalan per request jaringan (puluhan sampai ratusan per halaman) |
| Tab hidup | Tab dengan WebView yang masih ada di memori |
| Tab beku | Tab yang WebView-nya dibuang; hanya URL, judul, thumbnail, dan state yang disimpan |
| Omnibox | Address bar yang juga kotak pencarian |
| Shield | Ikon perisai di address bar: jumlah request diblokir di halaman ini, sakelar per situs |
| Allowlist | Daftar host tempat adblock dimatikan oleh pengguna |
| Incognito | Tab yang tidak menulis history, cache, atau cookie persisten |
| Bridge | Pintu Kotlin ↔ Rust: fungsi JNI bertipe untuk hot path dan dispatcher JSON `CtCore.call` untuk sisanya (ADR-25) |
| Store | Kelas Kotlin pemegang state satu fitur yang memberi tahu View lewat listener (06 §4) |

---

## 8. Konvensi dokumen

- Prosa Bahasa Indonesia; nama kode, tabel, fungsi, istilah teknis dalam bahasa Inggris. Teks UI ditulis dalam bahasa Inggris sebagai sumber, lalu dilokalkan.
- Tiap dokumen dibuka dengan versi dan tanggal; perubahan besar menaikkan versi minor.
- Bagian bernomor supaya bisa dirujuk sebagai `docs/04 §3.2`.
- Diagram dengan Mermaid. Tabel untuk apa saja dengan lebih dari dua atribut.
- Setiap estimasi (ukuran, durasi, latensi) menyebut asumsinya dan diberi label "estimasi" sampai diukur.
- Keputusan ditulis sebagai ADR di 01 §11. Dokumen lain merujuk nomornya dan tidak mengulang alasannya.
- Dokumen adalah sumber kebenaran. Kalau implementasi berbeda, dokumen diperbarui di commit yang sama.

---

## 9. Keputusan kunci (ringkas)

| ADR | Keputusan |
|---|---|
| ADR-01 | WebView sistem, bukan engine sendiri (GeckoView/Chromium); bagian `flutter_inappwebview` digantikan ADR-24 |
| ADR-02 | Logika inti di Rust; bagian `flutter_rust_bridge`/Cargokit digantikan ADR-25 |
| ADR-03 | SQLite dikelola Rust (`rusqlite`), bukan `drift`/`sqflite` di Dart |
| ADR-04 | `adblock` tanpa fitur `single-thread`; engine dibagi lewat `ArcSwap`, diserialisasi ke `engine.dat` |
| ADR-05 | Jalur pemeriksaan request Android dua tahap (digantikan ADR-24: hanya jalur JNI) |
| ADR-06 | Cosmetic filtering lewat user script `DOCUMENT_START` + handler JS, CSS dibangkitkan Rust |
| ADR-07 | Transport HTTP di Dart (digantikan ADR-26) |
| ADR-08 | Batas tab hidup + pembekuan tab latar untuk memori |
| ADR-09 | Download memakai `DownloadManager` Android, bukan downloader di app |
| ADR-10 | Crash report opt-in dengan paket `sentry` Dart murni (digantikan ADR-27) |
| ADR-11 | Build release: Rust LTO fat, `codegen-units=1`, strip, `panic="unwind"` (opt-level: ADR-14; bagian Flutter digantikan ADR-24) |
| ADR-12 | Tanpa iklan dan tanpa monetisasi di MVP |
| ADR-13 | Incognito Android MVP (digantikan ADR-23) |
| ADR-14 | Rust `opt-level = "s"` (2× lebih cepat dari `"z"`, ukuran gzip sama), menggantikan bagian ADR-11 |
| ADR-18 | Resource scriptlet/redirect dirakit dari rilis uBO 1.75.2 (`tool/make_resources.mjs`) |
| ADR-19 | Pengaturan lengkap (10 §5) dan address bar atas/bawah |
| ADR-20 | Mesin pencari default tetap DuckDuckGo (keputusan pemilik); jaringan yang memblokirnya ditangani Secure DNS |
| ADR-21 | Chrome tetap dan pemeriksaan request native JNI; bagian texture layer gugur dengan ADR-24 |
| ADR-22 | Akses terbuka: Secure DNS (DoH) dan anti-DPI lewat proxy lokal Kotlin, bukan VPN |
| ADR-23 | Incognito dengan profil WebView terpisah (`ct_incognito`), menggantikan ADR-13 |
| ADR-15 | Katalog list OSS global dari uBO, preset Standar/Maksimal, regional otomatis, `!#include`, scriptlet dimajukan ke Fase 2 |
| ADR-16 | Target `check_network_request` di perangkat kelas Snapdragon 665: p50 ≤ 50 µs, p99 ≤ 150 µs |
| ADR-17 | Android memakai Skia, bukan Impeller; gugur bersama Flutter di minggu 13 (ADR-24) |
| ADR-24 | UI native per platform di atas Rust core (Android: Kotlin + View platform), gate G-NATIVE |
| ADR-25 | Bridge Kotlin ↔ Rust: JNI bertipe untuk hot path, dispatcher JSON untuk sisanya |
| ADR-26 | Transport HTTP lewat API platform (`HttpURLConnection`, `URLSession`), menggantikan ADR-07 |
| ADR-27 | Crash dan ANR dari Android vitals, tanpa SDK di app, menggantikan ADR-10 |
| ADR-28 | G5 diukur dari waktu muat halaman (adblock ON ≤ OFF), bukan p95 latensi `shouldInterceptRequest` |
| ADR-29 | Kotlin Multiplatform tidak dipakai; Rust core tetap lapisan bersama, UI native per platform (ADR-24) |
| ADR-30 | Versi minimum iOS 17 dan macOS 14 (proxy WebView untuk Secure DNS, data store per profil) |
| ADR-31 | Desktop (macOS, Windows, Linux) dengan Tauri 2: satu UI desktop, Rust core langsung, adapter mesin per OS; gate G-DESKTOP. Menggantikan bagian macOS/Windows ADR-24 dan ADR-29 |
| ADR-32 | Engine halaman tetap engine sistem di semua platform; runner-up Servo bila mencapai 1.0 dan batas ukuran dilonggarkan |
| ADR-33 | `opt-level` campuran untuk desktop: `"z"` untuk crate app, `"s"` untuk jalur cek; DMG kembali di bawah 4 MB |
| ADR-34 | DMG macOS dengan kompresi lzma (ULMO) lewat `tool/build_dmg.sh`; anggaran 4 MB diukur pada DMG ULMO |
| ADR-35 | Profil seperti Chrome: satu database `ct_core` dan satu penyimpanan web per profil; engine, filter, dan pengaturan bersama |
| ADR-36 | Hemat data menahan gambar, video, dan update list di perangkat; tidak ada server perantara |

Detail: dokumen 01 §11.

---

## 10. Tautan eksternal

| Hal | Tautan |
|---|---|
| adblock-rust | https://github.com/brave/adblock-rust |
| androidx.webkit | https://developer.android.com/jetpack/androidx/releases/webkit |
| cargo-ndk | https://github.com/bbqsrc/cargo-ndk |
| Katalog list uBO (`assets.json`) | https://github.com/gorhill/uBlock/blob/master/assets/assets.json |
| EasyList / EasyPrivacy | https://easylist.to/ |
| AdGuard Filters | https://github.com/AdguardTeam/AdguardFilters |
| malware-filter (URLhaus, phishing) | https://gitlab.com/malware-filter |
| uBlock Origin filters (uAssets) | https://github.com/uBlockOrigin/uAssets |
| Play Console | https://play.google.com/console |
| Android WebView `shouldInterceptRequest` | https://developer.android.com/reference/android/webkit/WebViewClient#shouldInterceptRequest(android.webkit.WebView,%20android.webkit.WebResourceRequest) |
