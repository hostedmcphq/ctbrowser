# 2026-12-07 · Desktop dengan Tauri 2 (macOS, Windows, Linux)

Versi 1.0 · 7 Desember 2026 · disetujui pemilik. Urutan percakapannya:

1. Pemilik bertanya, "untuk desktop app apa mungkin kita menggunakan tauri?"
2. Pemilik menetapkan cakupan: "jd soal tauri untuk mac, windows dan linux".
3. Pemilik bertanya, "menurutmu native atau tauri?", dan Claude merekomendasikan Tauri.
4. Pemilik menutup dengan "jadi kita update dlu docs plannya dan buat rencana tauri".

Keputusan ini dicatat sebagai ADR-31 (01 §11). ADR-31 menggantikan bagian macOS dan Windows di ADR-24 dan ADR-29. Rencana pertama ada di `docs/superpowers/plans/2026-12-07-desktop-tauri.md`.

## 1. Konteks

CTBrowser adalah browser ringan dengan pemblokir iklan. Logikanya ada di Rust core `ct_core`, dan UI-nya native di Android (Kotlin) dan iOS (Swift).

Rencana lama untuk desktop:

- macOS: AppKit, di Fase 8.
- Windows: Rust + WebView2, di Fase 9.
- Linux: tidak ada.

Pemilik kini menginginkan ketiga desktop. Kalau semuanya native, hasilnya tiga UI dalam tiga bahasa (Swift/AppKit, C#/WinUI atau Win32, dan GTK). Tim terdiri dari pemilik dan Claude.

UI mobile tidak cocok untuk desktop. Desktop butuh strip tab, banyak jendela, menu, dan shortcut keyboard. Jadi yang bisa dipakai ulang dari iOS hanya pengetahuan lapisan WebKit, bukan layarnya.

## 2. Keputusan

```
Decision: framework app desktop (macOS, Windows, Linux)
Pick: Tauri 2.13.0 (wry 0.58.2): satu UI desktop (HTML/TypeScript) untuk tiga OS, ct_core sebagai
      dependency Rust langsung, plus adapter mesin tipis per OS lewat Webview::with_webview
Why: tiga UI native adalah beban ±3 kali lipat untuk tim sekecil ini. Penyebab lag yang menjatuhkan
     Flutter (ADR-24, halaman sebagai tekstur di kanvas sendiri) tidak ada di Tauri, karena tiap
     halaman tetap view atau jendela anak native milik sistem. Bundler (dmg, msi, AppImage/deb),
     updater, dan penandatanganan sudah ada.
Runner-up: native per OS (AppKit, WinUI/C# atau Win32, GTK4 + WebKitGTK). Menang bila spike gagal di
     satu OS, atau bila Mac harus terasa 100% native.
Would change if: multiwebview Tauri (feature `unstable`, ada catatan deadlock di Windows) tidak tahan
     20 tab; WebKitGTK tidak menerima JSON content blocker yang sama dengan iOS; with_webview tidak
     bisa memasang pemblokiran sebelum halaman pertama dimuat
Revisit when: RAM per tab di Tauri lebih dari 110% dibanding wry polos dengan halaman yang sama;
     cold start sampai halaman pertama lebih dari 1 s di mesin acuan; Tauri 3 mengubah API multiwebview
Not measured because: belum ada spike. Angka-angka ini diukur oleh gate G-DESKTOP (§4) sebelum kode
     produk ditulis
```

Pilihan ini tidak membawa tagihan bulanan. Sertifikat penandatanganan Windows diperlukan oleh kedua pilihan, jadi diputuskan di fase paket (§5).

**Asumsi.** Tim tetap pemilik dan Claude. UX desktop memang beda dari mobile. Pengguna desktop menerima UI chrome yang digambar HTML selama terasa cepat.

**Fakta yang diperiksa 7 Desember 2026** (crates.io lewat deps.dev, OSV, docs.rs):

- **Versi crate**, semuanya tanpa advisory:
  - tauri 2.13.0 (28 November 2026)
  - wry 0.58.2
  - webview2-com 0.39.1
  - webkit2gtk 3.1.0
  - objc2-web-kit 0.3.2
- **Multiwebview.** `Window::add_child` butuh feature `unstable` dan hanya ada di desktop. Di Windows ada catatan deadlock bila webview dibuat dari command sinkron.
- **`on_web_resource_request`** hanya berlaku untuk protokol `tauri`, tidak untuk situs luar.
- **`with_webview`** memberi handle per OS:
  - `ICoreWebView2Controller` di Windows
  - `WKWebView` dan `WKUserContentController` di macOS
  - `webkit2gtk::WebView` di Linux
- **Builder webview** punya:
  - `incognito` (Windows butuh WebView2 Runtime ≥ 101.0.1210.39; macOS memakai data store non-persisten)
  - `proxy_url` (macOS butuh feature `macos-proxy` dan macOS 14+)
  - `on_download`, `on_navigation`, `data_directory`

## 3. Arsitektur

```
apps/desktop/
  ui/                  UI chrome: strip tab, omnibox, menu, layar (HTML, CSS, TypeScript)
  src-tauri/
    src/main.rs        jendela, webview chrome, command ct_call, siklus tab
    src/tabs.rs        satu webview halaman per tab (Window::add_child), posisi di bawah chrome
    src/engine/mod.rs  trait Engine: pasang pemblokiran, kosmetik, hitungan perisai
    src/engine/macos.rs    JSON content blocker → WKContentRuleListStore → WKUserContentController
    src/engine/linux.rs    JSON yang sama → WebKitUserContentFilterStore → UserContentManager
    src/engine/windows.rs  WebResourceRequested → ct_core check_network_request → 403 kosong
    tauri.conf.json, capabilities/chrome.json
```

- **Satu proses, satu jendela per jendela browser.** Webview `chrome` (UI app) ada di atas. Setiap tab adalah webview halaman yang ditambahkan dengan `add_child`, dan hanya tab aktif yang terlihat.
- **Rust core tanpa jembatan.** `ct_core` adalah dependency path. UI chrome memanggil satu command Tauri, `ct_call(method, args)`, yang men-dispatch ke `api::*` dengan kontrak JSON yang sama dengan dispatcher ADR-25. Tes kontrak dispatcher dijalankan juga di desktop.
- **Pemblokiran jaringan.**
  - **macOS dan Linux (WebKit):** memakai JSON content blocker dari `adblock` (feature `content-blocking`) yang sudah dipakai iOS (09 §3.8). Hanya cara kompilasinya yang berbeda per OS.
  - **Windows:** memeriksa tiap request dengan engine Rust, pola yang sama dengan `shouldInterceptRequest` Android, dengan anggaran ADR-16.
- **Kosmetik.** Skrip awal dokumen (`initialization_script`) memakai file yang sama dengan Android dan iOS: `generic_hide.js`, `picker.js`, `no_webrtc.js`.
- **Incognito.** `WebviewBuilder::incognito(true)` per tab incognito.
- **SQLite.** `bundled` di Windows dan Linux, sistem di macOS (04 §2).
- **Keamanan.**
  - Hanya webview `chrome` yang punya capability IPC (`capabilities/chrome.json`, berisi `ct_call` saja).
  - Webview halaman tidak punya capability apa pun, jadi situs tidak bisa memanggil Rust.
  - UI chrome memakai CSP ketat tanpa `unsafe-inline`.
  - Tidak ada opsi untuk mengabaikan galat SSL (aturan proyek).
- **Identitas.**
  - Identifier `com.ctbrowser`, sama dengan iOS, sehingga pembelian universal di Mac App Store tetap mungkin. Saluran rilis Mac diputuskan di fase paket.
  - OS minimum: macOS 14 (ADR-30), Windows 10 1809+ dengan WebView2, dan Linux dengan WebKitGTK 4.1 (Ubuntu 22.04+, syarat Tauri 2).
- **Lapisan UI chrome.** Pilihannya antara TypeScript polos dengan Web Components (tanpa dependency) dan Svelte 5. Keputusan diambil dengan blok no-regret-stack di Task 4 rencana, karena memengaruhi banyak file. Bawaannya TypeScript polos, karena aturan proyek meminta ukuran datar dan tanpa dependency baru.

## 4. Gate G-DESKTOP (spike, sebelum kode produk)

Lulus bila setiap baris terpenuhi di OS yang diuji. Satu OS yang gagal menjalankan runner-up untuk OS itu saja.

| # | Kriteria | Cara ukur |
|---|---|---|
| 1 | Pemblokiran aktif sebelum halaman pertama dimuat, di halaman demo `riverside-daily.pages.dev` | Iklan dan pelacak demo tidak dimuat, dan hitungan > 0. Diperiksa dari log request (Windows) atau dari tidak adanya elemen iklan (macOS, Linux) |
| 2 | 20 tab dibuka, dipindah, dan ditutup 3 kali tanpa crash atau deadlock | Skrip spike, log selesai |
| 3 | RAM per tab ≤ 110% dari wry polos dengan halaman yang sama | Total RSS proses (termasuk proses web) dengan 10 tab, dibagi 10 |
| 4 | Cold start sampai halaman pertama selesai ≤ 1 s | Jam di skrip spike, median 5 kali |
| 5 | Ukuran paket tercatat (dmg, msi, AppImage) | `du`, menjadi anggaran 09 §8 |

Mesin uji:

- **macOS:** Mac ini.
- **Linux:** container Docker Ubuntu 24.04 arm64 dengan Xvfb di Mac ini, sebagai pengganti mesin. Angka RAM dan waktunya ditandai "container".
- **Windows:** mesin Windows dari pemilik, atau runner CI. Runner CI butuh push, yang hanya dilakukan atas kata pemilik.

## 5. Fase (08 §3–§4)

| Minggu | Isi | Hasil |
|---|---|---|
| 30 | Spike G-DESKTOP di tiga OS | Gate tercatat; ADR-31 tetap atau OS yang gagal memakai runner-up |
| 31 | `apps/desktop`: jendela, chrome, `ct_call`, strip tab, omnibox, satu tab dengan pemblokiran | Bisa browsing di macOS |
| 32 | Adapter mesin di tiga OS, kosmetik, perisai, halaman diblokir, pop-up | Pemblokiran setara Android/iOS |
| 33 | Multi-tab, banyak jendela, sesi, incognito, unduhan | Browser harian |
| 34 | Layar: Settings (grup), Ad blocking, Filter lists, Bookmarks, History, Downloads, About | Paritas layar |
| 35 | Fitur desktop: menu dan shortcut, find in page, print, zoom, Secure DNS (`proxy_url`), browser default | Paritas fitur 09 §11 versi desktop |
| 36 | Paket dan tanda tangan per OS (keputusan saluran rilis), updater, anggaran ukuran | Paket siap |
| 37 | Rilis atas perintah pemilik | CTBrowser desktop |

## 6. Ditolak

- **Native per OS:** runner-up (§2).
- **Electron:** membawa Chromium sendiri, sehingga paketnya puluhan MB. Ini bertentangan dengan inti produk: browser kecil yang memakai mesin sistem.
- **Mac Catalyst dari app iOS:** UI ponsel di layar desktop, dan app iOS hanya untuk iPhone.
- **Flutter desktop dan Compose Multiplatform:** halaman dikomposisi di kanvas sendiri, pola yang ditinggalkan di ADR-24 dan ADR-29.
