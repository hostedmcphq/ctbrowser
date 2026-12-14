# 2026-12-04 · Minggu 22: spike iOS (Fase 8), desain

Versi 1.1 · 4 Desember 2026 · disetujui pemilik ("ok setuju kerjakan dan test menggunakan simulator saja"); versi 1.1: hasil spike di §6.

## 1. Tujuan

Membuktikan tiga hal sebelum layar iOS ditulis (08 §4 minggu 22):

1. Rust core yang sama jalan di iOS lewat C ABI dengan dispatcher JSON yang sama (ADR-25).
2. Filter list yang sama bisa diubah menjadi `WKContentRuleList` dan memblokir di WKWebView (09 §3.8).
3. Angka yang bisa memaksa perubahan rencana: ukuran app, waktu konversi aturan di Rust, waktu kompilasi aturan di WebKit (pertama kali dan dari cache), persentase aturan jaringan yang tidak bisa dikonversi.

Hanya simulator (keputusan pemilik). Tanpa akun Apple.

## 2. Bukan tujuan

Tab ganda, incognito, layar Settings/Bookmarks/History/Downloads, Secure DNS, sakelar per situs, hitungan perisai, perangkat fisik, TestFlight. Semuanya minggu 23–26. Frame tidak diukur: angka frame simulator tidak mewakili ponsel, jadi diukur saat ada perangkat.

## 3. Keputusan

| Hal | Keputusan | Alasan |
|---|---|---|
| Versi minimum | iOS 17, macOS 14 (ADR-30) | `WKWebsiteDataStore.proxyConfigurations` dan `dataStoreForIdentifier:` mulai iOS 17; Secure DNS memakai pola proxy lokal Android (09 §10) |
| Jembatan | C ABI di `rust/src/platform/apple.rs`, dikompilasi untuk iOS dan macOS (macOS supaya `cargo test` di Mac ikut menguji ABI) | ADR-25 |
| Header | `apps/ios/BiCore/bi_core.h` ditulis tangan | ± 12 fungsi; cbindgen tidak perlu |
| Konversi aturan | Metode dispatcher baru `adblock.contentRules` | Bukan jalur panas; satu kali per engine baru |
| Fitur `content-blocking` | Hanya untuk target Apple (`[target.'cfg(any(target_os = "ios", target_os = "macos"))'.dependencies]`) | `libbi_core.so` Android tidak berubah |
| Proyek Xcode | `apps/ios/project.yml` dibangkitkan dengan xcodegen 2.49.0 (MIT), `.xcodeproj` tidak di-commit | File proyek bisa dibaca dan di-review; tanpa dependensi di app |
| Bundle ID spike | `net.billiongroup.bibrowser.dev` | Sama dengan flavor dev Android |
| Unduh list | `URLSession`, alur sama dengan `FilterUpdateCoordinator.kt` | ADR-26 |

## 4. Bagian

### 4.1 C ABI (`rust/src/platform/apple.rs`)

String masuk: `const char*` UTF-8 (NULL = tidak ada). String keluar: `char*` milik Rust, dibebaskan dengan `bi_string_free`; NULL berarti `null` di Kotlin. Setiap fungsi membungkus isinya dengan `catch_unwind`.

| Fungsi C | Padanan Kotlin (`BiCore.kt`) |
|---|---|
| `bi_init(config_json)` | `initCore` |
| `bi_call(method, args_json)` | `call` |
| `bi_check_navigation(url)` | `checkNavigation` |
| `bi_check_popup(url, opener, tab_id)` | `checkPopup` |
| `bi_host_script(url)` | `hostScript` |
| `bi_cosmetic_json(url)` | `cosmeticJson` |
| `bi_reset_tab(tab_id)` | `resetTab` |
| `bi_apply_list(id, status, body, len, etag, last_modified)` | `applyList` |
| `bi_apply_include(id, url, body, len)` | `applyInclude` |
| `bi_string_free(s)` | (GC) |

`check` per request tidak ada: WebKit memblokir sendiri lewat aturan.

### 4.2 `adblock.contentRules {dir}`

1. List aktif yang tersimpan (`FilterStore::read_list`) dan `exceptions.txt` masuk ke `FilterSet::new(true)` dengan `ParseOptions` yang sama seperti `rebuild` (list tepercaya dapat izin scriptlet). Tanpa list tersimpan: starter list.
2. `into_content_blocking()`. Aturan `css-display-none` dibuang: kosmetik tetap lewat script (09 §3.8).
3. Aturan dipisah: blokir dan sejenisnya, lalu `ignore-previous-rules`. Di WebKit `ignore-previous-rules` hanya berlaku di list yang sama, jadi setiap potongan berisi ≤ 50 000 aturan blokir lalu semua aturan pengecualian.
4. Ditulis ke `dir/rules-<n>.json`. Jawaban: `{key, files, network_filters, converted_filters, rules, ms}`. `key` = sha256 isi semua potongan; Swift mengompilasi ulang hanya bila `key` berubah.

### 4.3 App spike (`apps/ios`)

- `BiCore.swift`: pembungkus C ABI (String in/out, `call` mengembalikan `ok` atau melempar `err`).
- `Core.swift`: `bi_init` dengan `data_dir` = Application Support/`bi`, `locale` = bahasa pertama, `country` = region perangkat (negara SIM tidak tersedia sejak iOS 16, `CTCarrier`), `total_ram_mb` dari `ProcessInfo`, offset UTC.
- `FilterUpdater.swift`: `adblock.loadEngine`, 2 detik kemudian `filters.planUpdate`, unduh maks 3 paralel, `bi_apply_list`/`bi_apply_include`, `filters.rebuildEngine` bila ada yang berubah.
- `ContentRules.swift`: `adblock.contentRules`, lalu `WKContentRuleListStore.default()` dengan id `bi-<n>`; `key` disimpan di `UserDefaults`, sama = `lookUpContentRuleList`. Mencatat waktu konversi dan kompilasi.
- `Cosmetics.swift`: sebelum navigasi frame utama (`decidePolicyFor`), user script disusun ulang: shim `biGeneric` (ke `WKScriptMessageHandlerWithReply` → `adblock.hiddenSelectors`), `generic_hide.js` (salinan dari Android), dan `bi_host_script(url)` dijaga `location.host`. Untuk redirect ke host lain, script cadangan meminta `bi_cosmetic_json` lewat pesan `biCosmetic`.
- `BrowserViewController.swift`: omnibox (alamat atau pencarian DuckDuckGo lewat `omnibox.searchUrl`), satu WKWebView, baris status (engine, jumlah aturan, waktu kompilasi). Navigasi diperiksa dengan `bi_check_navigation`; pop-up dengan `bi_check_popup`.

### 4.4 Build

`tool/build_apple.sh [debug|release]`: `cargo build --lib` untuk `aarch64-apple-ios` dan `aarch64-apple-ios-sim`, `xcodebuild -create-xcframework` ke `apps/ios/Frameworks/bi_core.xcframework` (git-ignored) dengan header §4.1. `tool/check.sh ios`: build xcframework, `xcodegen`, `xcodebuild test` di simulator.

## 5. Tes

| Tingkat | Isi |
|---|---|
| Rust (`rust/tests/apple_abi.rs`, jalan di Mac) | ABI: init, `bi_call` ok/err, NULL aman, string dibebaskan. `adblock.contentRules`: JSON valid, potongan ≤ 50 000 aturan blokir, setiap potongan berakhir dengan semua pengecualian, tanpa `css-display-none`, `key` stabil |
| Dispatcher | `adblock.contentRules` masuk `METHODS` dan tes kontrak yang ada |
| XCTest (simulator) | Jembatan: `settings.getSettings` memberi `duckduckgo`. Aturan hasil starter list terkompilasi di `WKContentRuleListStore`. Ujung ke ujung tanpa internet: server HTTP lokal di proses tes (`NWListener`, 127.0.0.1) menyajikan list berisi `/bi-test-ad.png` dan halaman dengan dua gambar; list diunduh lewat `FilterUpdater` sebagai isi list katalog `easylist` (list kustom wajib `https`), dikonversi, dikompilasi, lalu halaman dimuat di WKWebView. Lulus bila server menerima `/ok.png` dan tidak pernah menerima `/bi-test-ad.png`. Saat dijalankan XCTest, app tidak memulai unduhan list sendiri |

## 6. Hasil

Diukur 4 Desember 2026 di Mac Apple M4 16 GB, Xcode 27.2, simulator iPhone 17 iOS 27.2. Simulator memakai CPU Mac, jadi waktu di bawah lebih cepat dari iPhone; angka ponsel diukur saat ada perangkat.

### 6.1 Yang terbukti

| Hal | Bukti |
|---|---|
| Rust core lewat C ABI | `rust/tests/apple_abi.rs` (di Mac) dan `BridgeTests` (simulator): `settings.getSettings` memberi `duckduckgo`, `err` sampai ke Swift dengan `kind` |
| Konversi dan pemblokiran WebKit | `rust/tests/content_rules.rs` (5 tes: starter, potongan, pengecualian di tiap potongan, tanpa `css-display-none`, cache per key); `ContentRulesTests.testBlocksListedImage`: list diunduh dari server lokal, dikonversi, dikompilasi, dan WKWebView tidak pernah meminta `/bi-test-ad.png` |
| Kosmetik | `CosmeticsTests`: aturan host dan generik tersembunyi, aturan host lain tidak berlaku, redirect ke host lain tetap mendapat kosmetiknya |
| Unduh list nyata | Instal bersih, build Release: 25 list diunduh dan diterapkan 9 detik setelah peluncuran (termasuk jeda 2 detik); aturan WebKit penuh terpasang 19 detik setelah peluncuran |
| Halaman nyata | detik.com tampil di app spike (dilihat dari screenshot simulator) |

`tool/check.sh ios`: 7 tes XCTest lulus. `cargo test`: semua lulus, termasuk 6 tes baru.

### 6.2 Ukuran (Release, `iphoneos` arm64, tanpa tanda tangan)

| Bagian | Ukuran |
|---|---|
| Biner app (Swift + Rust core, belum di-strip) | 4 638 768 B |
| Biner setelah `strip -x -S` (seperti saat archive) | 3 671 928 B (3,50 MiB); gzip -9 1 475 114 B |
| `.app` di disk | 4 544 KB; zip 1 648 392 B |
| `libbi_core.a` ios-arm64 (sebelum link, tidak dikirim) | 11 113 488 B |

Pembanding: APK arm64 Android 2,82 MiB (09 §8.4). Ukuran unduhan App Store baru diketahui dari App Store Connect setelah build pertama diunggah (atas perintah pemilik).

### 6.3 Aturan WebKit

25 list aktif: preset Maksimal, karena simulator melaporkan RAM Mac (16 GB, di atas batas 4 096 MB `FilterPreset::for_ram`). iPhone dengan RAM ≤ 4 GB mendapat preset Standar dan lebih sedikit aturan.

| Ukuran | Nilai |
|---|---|
| Filter jaringan di list aktif | 168 876 |
| Bisa dikonversi | 160 653 (95,1%); 8 223 filter tanpa padanan di format WebKit, rinciannya per jenis belum dihitung |
| Aturan WebKit | 185 372 di 4 file (pengecualian diulang di setiap file); JSON 21 MB di Application Support |
| Starter list (sebelum unduhan) | 125 aturan, kompilasi 31 ms |

| Waktu (build Release, instal bersih) | Sampel 1 | Sampel 2 | Sampel 3 |
|---|---|---|---|
| Konversi Rust (`adblock.contentRules`) | 500 ms | 319 ms | 305 ms |
| Kompilasi WebKit (4 list) | 9 360 ms | 12 856 ms | 10 715 ms |

Start ulang dengan list yang sama: 34 ms (hash list di Rust) + 1 ms (lookup WebKit), tanpa kompilasi. Build debug sekali: konversi 6,8 s, kompilasi 37,2 s; tidak dipakai sebagai acuan.

### 6.4 Akibat untuk minggu 23–24

1. **Kompilasi WebKit adalah angka penentu.** 9–13 detik di CPU Mac untuk preset Maksimal; di iPhone lebih lama. Selama kompilasi, aturan lama (starter atau versi sebelumnya) tetap memblokir dan UI tidak tertahan. Diukur di iPhone sebelum layar dibangun; bila terlalu lama: kompilasi dan pasang per file begitu selesai, atau preset Standar di iOS. Ditulis sebagai ADR bila mengubah preset.
2. File JSON 21 MB disimpan terus. Cukup simpan `key`; file dihapus setelah kompilasi berhasil.
3. Jawaban `biGeneric` dan `biCosmetic` dihitung di main thread. Diukur dengan halaman besar; dipindah ke antrean latar bila lebih dari 1 frame.
4. Hitungan perisai, sakelar per situs, Secure DNS, tab, dan incognito belum ada (bukan tujuan spike, §2).
5. Dari review akhir: puncak memori konversi belum diukur; `NSAllowsLocalNetworking` hanya dibutuhkan tes dan dibatasi ke build dev; script kosmetik host hanya di frame utama (Android juga iframe origin yang sama); `adblock.contentRules` belum dikunci terhadap panggilan bersamaan.
6. Navigasi frame utama diperiksa hanya untuk GET, sama dengan Android: form POST ke alamat dengan parameter pelacak tidak diubah (`NavigationTests`).

Frame tidak diukur: angka simulator tidak mewakili ponsel (§2).
