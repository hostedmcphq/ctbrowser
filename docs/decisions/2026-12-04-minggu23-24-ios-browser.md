# 2026-12-04 · Minggu 23–24: browser iOS (Fase 8), desain

Versi 1.2 · 5 Desember 2026 · selesai di simulator (§6: tab pertama saat app dibuka menunggu list filter, angka penghitung diukur ulang; versi 1.1 — §6: hasil dan perbedaan dari desain); versi 1.0 — disetujui pemilik ("ya setuju dan kerjakan hingga tuntas"); tata letak dipilih pemilik: "Sama dengan Android".

## 1. Tujuan

Mengubah app spike minggu 22 (`docs/decisions/2026-12-04-minggu22-ios-spike.md`) menjadi browser iOS yang bisa dipakai harian: tab, incognito, perisai dengan penghitung dan sakelar per situs, dengan tampilan DESIGN.md yang sama dengan Android. Diuji di simulator saja (pemilik).

Bukan tujuan: layar Settings, Ad blocking, Bookmarks, History, Downloads, grup tab, Select tabs, izin situs, unduhan, Secure DNS (minggu 25–26). Tidak ada tombol untuk fitur yang belum ada (DESIGN.md §5).

## 2. Pendekatan yang dipertimbangkan

**Penghitung perisai.** WebKit tidak memberi tahu app request mana yang diblokir `WKContentRuleList`.

1. **Dipilih:** skrip halaman (`.page`, frame utama) mengumpulkan URL resource (`script`, `img`, `iframe`, `link rel=stylesheet`, termasuk yang ditambah lewat `MutationObserver`, serta `fetch`, `XMLHttpRequest`, `sendBeacon`), tanpa duplikat per dokumen, dikirim berkelompok tiap 500 ms ke handler `biRes`. Swift memeriksa tiap URL dengan `adblock.checkRequest` (tab runtime, `Accept` sesuai jenis elemen) di antrean latar, lalu membaca `adblock.tabStats`. Hitungan masuk `stats_daily` yang sama dengan Android. Angkanya mendekati: request dari CSS, font, dan iframe pihak ketiga tidak terlihat.
2. API privat WebKit (`_WKContentRuleListAction`): persis, tapi berisiko ditolak App Store. Ditolak.
3. Tanpa penghitung di iOS: menghapus motif identitas (DESIGN.md §2). Ditolak.

**Sakelar per situs.**

1. **Dipilih:** tiap tab punya `WKUserContentController` sendiri. Sebelum navigasi frame utama diizinkan, list `bi-<n>` dilepas dari tab bila situs tujuan dimatikan (`adblock.isSiteEnabled`), atau dipasang lagi bila tidak. Langsung, tanpa kompilasi.
2. List pengecualian `ignore-previous-rules` dengan `if-top-url`: pengecualian WebKit hanya berlaku di list-nya sendiri, jadi keempat list harus dikompilasi ulang (± 10 s) tiap sakelar diubah. Ditolak.

**Bekukan tab.** `WKWebView.interactionState` (iOS 15+) disimpan saat dibekukan dan dipakai saat dihidupkan lagi, jadi riwayat Back/Forward tab tetap utuh. Android memuat ulang URL saja. Sesi di disk tetap URL (`tab_session`, 09 §2.6), seperti Android.

**Incognito.** Satu `WKWebsiteDataStore.nonPersistent()` dipakai bersama semua tab incognito, dilepas saat tab incognito terakhir ditutup, jadi cookie dan storage hilang (padanan ADR-23).

## 3. Desain

### 3.1 Bar atas (DESIGN.md §5, sama dengan Android)

```
┌──────────────────────────────────────┐
│ ⌂ (🔒 kompas.com          ◖12◗) [3] ⋯ │  52 pt
├──────────────────────────────────────┤  garis 1 pt `line`, progress `ledger` 2 pt
```

- ⌂ membuka halaman tab baru di tab ini. Kapsul omnibox 40 pt radius 20 `field`: ikon koneksi (gembok redup https, `alert` untuk http), host saja dengan domain terdaftar `ink` 600 dan sisanya `ink-muted` (`omnibox.displayUrl`), kapsul penghitung di kanan.
- Ketuk host: mode edit. Tombol bar memudar keluar, field melebar (200 ms), URL lengkap terseleksi, saran di bawah: baris pertama apa yang dilakukan Enter, lalu `omnibox.localSuggestions` dan saran DuckDuckGo (`omnibox.suggestRequestUrl`, `parseRemoteSuggestions`; tidak di incognito atau bila `settings.suggestions` mati). Ketuk di luar menutup mode edit.
- Ketuk penghitung: lembar perisai tumbuh dari bawah bar (`paper`): jumlah "Ads and trackers blocked on this page" dengan rincian Ads and other / Trackers, sakelar "Block ads on this site" dengan keterangan "Turn off if the page looks broken. Applies to the whole site.", lalu muat ulang halaman saat sakelar berubah. Situs dimatikan: teks "Ad blocking is off on this site".
- Tombol tab: angka tab di mode itu dalam kotak 2 pt; ketuk membuka pengalih; tekan lama: New tab, New incognito tab, Close tab.
- ⋯: `UIMenu` bawaan iOS 17. Baris ikon di atas (`.displayAsPalette`): Back, Forward, Reload/Stop, Share. Lalu New tab, New incognito tab, Desktop site (centang). Item lain bergabung bersama layarnya di minggu 25–26.
- Back: usap tepi kiri (`allowsBackForwardNavigationGestures`). Tanpa riwayat dan tab dibuka oleh tab lain: usap tepi kiri menutup tab dan kembali ke induk. Forward: usap tepi kanan dan menu.
- Tarik halaman di puncak untuk muat ulang (`UIRefreshControl`).
- Incognito: bar `#2B2D31`, teks `#E6E8E6`, ikon topeng di kiri omnibox.

### 3.2 Tab (09 §2)

- `Tab`: `id` (UUID, disimpan), `runtimeId` (Int32 untuk adblock), `incognito`, `desktop`, `url`, `title`, `parentId`, `lastActiveAt`, `liveness` (live, frozen), `interactionState`, thumbnail.
- `TabStore` (logika murni, dapat diuji tanpa WebKit): buka, tutup dengan Undo, aktifkan, tab induk, batas tab hidup dari RAM (≤ 3 GB: 3, ≤ 6 GB: 5, lebih: 8; `settings.max_live_tabs` menimpa), korban pembekuan = tab latar dengan `lastActiveAt` terlama, snapshot sesi dan pemulihan.
- Sesi: `settings.saveSession` saat app ke latar dan tiap 10 s bila berubah; startup memulihkan tab normal, hanya tab aktif yang dibuatkan WKWebView. Incognito tidak disimpan.
- Pop-up: `createWebViewWith` → `checkPopup`; iklan ditutup diam-diam, selain itu tab baru dengan induk tab pembuka, memakai `configuration` dari WebKit.
- Halaman diblokir: lapisan native di atas halaman, "This page is blocked by your filters", "A filter list you use blocks pages on {host}. Open it only if you trust the site.", tombol Go back dan Open anyway (izin sekali untuk situs itu selama app hidup).
- Desktop site per tab: `WKWebpagePreferences.preferredContentMode` per navigasi, lalu muat ulang.
- Riwayat: `history.recordVisit` setelah halaman selesai, `history.updateTitle` saat judul berubah; tidak di incognito.

### 3.3 Pengalih tab (DESIGN.md §5)

Grid 2 kolom kartu `field` radius 20: kepala 40 pt (inisial situs, judul 14/600, ×), thumbnail (`takeSnapshot`, JPEG di disk untuk tab normal, memori saja untuk incognito). Tab aktif bercincin `ledger` 2 pt dengan celah 3 pt. Pil dua opsi Normal/Incognito di kepala, kolom "Search your tabs", tombol pil "New tab" di bawah tengah, ⋯ dengan New tab, New incognito tab, Close all tabs (konfirmasi). Usap kartu ke samping menutup tab dengan snack bar "Tab closed" + Undo. Masuk dan keluar: zoom 240 ms `easeOutCubic`, 0 ms bila Reduce Motion.

### 3.4 Halaman tab baru

Kotak pencarian kapsul 56 pt di ± 24% tinggi, ubin situs yang sering dibuka (`history.topSites`, maks 8, huruf putih di atas tint per domain), kartu "This week" (jumlah 7 hari dari `adblock.statsSummary`, batang per hari, hari ini `ledger`; disembunyikan bila 0). Kosong: "Sites you visit often will show up here." Incognito: "You're incognito" dengan dua kalimat Android.

### 3.5 Identitas

Warna DESIGN.md §3 (terang dan gelap, mengikuti sistem), font Atkinson Hyperlegible Next 400/600 dari file Android yang sama (`UIAppFonts`), ikon SF Symbols berat regular, perisai digambar sendiri. Angka penghitung berguling 180 ms, digabung maks 1×/250 ms. Teks bahasa Inggris dari `strings.xml` Android; terjemahan menyusul bersama Android.

### 3.6 Tindak lanjut spike (§6.4)

- `adblock.contentRules` dikunci terhadap panggilan bersamaan.
- File `rules-<n>.json` dihapus setelah WebKit berhasil mengompilasi. Rust mengembalikan `cached` bila `key` sama walau file sudah tidak ada; Swift meminta tulis ulang (`force: true`) hanya bila list WebKit hilang.
- `NSAllowsLocalNetworking` hanya di build Debug (tes memakai server lokal).

## 4. Tes

XCTest di simulator iPhone 17 (iOS 27.2) dengan `LocalServer`:

- `TabStoreTests`: buka/tutup/Undo, induk, aktif setelah tutup, korban bekukan, snapshot sesi pulang-pergi lewat Rust.
- `IncognitoTests`: cookie tab incognito tidak terlihat di tab normal dan hilang setelah incognito terakhir ditutup.
- `ShieldTests`: gambar terdaftar diblokir dan dihitung; situs dimatikan → gambar dimuat dan hitungan 0.
- `PopupTests`: pop-up iklan tidak membuat tab; jendela biasa membuat tab dengan induk.
- `BlockedPageTests`: halaman diblokir menampilkan lapisan; Open anyway memuatnya.
- `ChromeTests`: host di omnibox, angka tab, isi menu, Enter membuka alamat.
- `SessionTests`: tab normal pulih setelah browser dibuat ulang, incognito tidak.
- Tes spike lama tetap hijau.

## 5. Di luar lingkup dan risiko

- Kompilasi WebKit di iPhone belum diukur (spike §6.4 butir 1): butuh izin pemilik dan akun Apple.
- Penghitung lebih rendah dari Android untuk halaman yang memuat iklan lewat iframe pihak ketiga atau CSS.
- Screenshot incognito tidak bisa ditolak di iOS; halaman hanya ditutupi di app switcher.

## 6. Hasil (4 Desember 2026, simulator iPhone 17, iOS 27.2)

Semua butir §3 dibangun; 50 tes XCTest lulus (§6.2). Belum ada commit.

### 6.1 Yang terlihat di simulator

- Halaman tab baru: kotak pencarian, ubin situs, kartu "This week".
- detik.com: omnibox `www.` redup dan `detik.com` tebal.
- Penghitung (5 Desember 2026, setelah perbaikan §6.3): kompas.com 9 saat app dibuka dengan tab dari sesi, detik.com 7 (6 Ads and other + 1 Trackers). Angka 4 Desember (detik.com 65, kompas.com 87) diukur saat halaman pertama masih bisa dimuat sebelum list WebKit terpasang: skrip iklan sempat jalan dan memanggil iklan lain, jadi angkanya lebih tinggi dan iklannya tidak semua diblokir. Sekarang skrip induk iklan diblokir sejak awal, jadi request turunannya tidak pernah ada.
- Pengalih tab: tab yang dipulihkan dari sesi tampil dengan thumbnail dari disk.

### 6.2 Tes

| Kelas | Tes | Isi |
|---|---|---|
| `ThemeTests` | 2 | Font Atkinson dimuat, warna sama dengan DESIGN.md |
| `ContentRulesFilesTests` | 2 | JSON dihapus setelah kompilasi; list WebKit hilang → dikompilasi ulang |
| `TabStoreTests` | 10 | Buka, tutup, Undo, induk, aktif setelah tutup, batas tab hidup, korban bekukan, sesi lewat Rust |
| `IncognitoTests` | 3 | Cookie terpisah, data store dilepas bersama tab incognito terakhir |
| `PopupTests` | 2 | Pop-up iklan tanpa tab; `window.open` biasa → tab anak dengan controller sendiri |
| `BlockedPageTests` | 2 | Lapisan halaman diblokir, Open anyway |
| `ShieldTests` | 6 | Gambar diblokir dan dihitung, situs dimatikan → 0, sakelar mati lalu hidup, kelompok lama diabaikan, halaman berikut yang lambat mulai dari 0, link `#` di halaman yang sama tidak me-reset |
| `ChromeTests` | 11 | Host di omnibox, angka tab per mode, isi menu, Enter, ubin, usap tepi menutup tab anak, tab dari sesi menunggu list filter (lewat `Browser` dan lewat layar), tes tidak menulis store WebKit milik app |
| `SwitcherTests` | 4 | Saring per mode dan kata, tutup dan Undo, sesi hanya tab normal |
| Tes spike (`BridgeTests`, `ContentRulesTests`, `CosmeticsTests`, `NavigationTests`) | 8 | Tetap lulus |

Rust: `cargo test` lulus, termasuk `cached_without_files_until_forced` dan `concurrent_calls_leave_whole_files` di `rust/tests/content_rules.rs`.

### 6.3 Perbedaan dari desain

- Font tidak lewat `UIAppFonts` (§3.5): kedua file Atkinson memakai nama PostScript yang sama (`AtkinsonHyperlegibleNext-Regular`), jadi font dibuat dari file dengan `CTFontCreateWithGraphicsFont`. Ukuran tetap seperti DP di DESIGN.md; Dynamic Type belum.
- `NSAllowsLocalNetworking` dihapus seluruhnya, bukan dipindah ke Debug (§3.6): ATS tidak berlaku untuk `localhost`, dan semua tes lulus tanpanya.
- Tambahan tipe `Browser`: tab dan web view tanpa layar, digambar oleh `BrowserViewController`. Tes menjalankan tab tanpa UI.
- Halaman hanya diblokir oleh aturan yang menyebut host (`||host^`), sama dengan Android (`check_navigation`). Aturan path tidak memblokir dokumen.
- "Open anyway" melepas list WebKit untuk host itu di tab itu selama app hidup (§3.2 menyebut izin sekali), karena aturan WebKit juga memblokir dokumennya. Iklan di situs itu tidak diblokir WebKit sampai app ditutup.
- Thumbnail dibuat dengan `drawHierarchy`, bukan `takeSnapshot` (§3.3): sinkron dan cukup untuk ukuran kartu. Tepi gelap dari isi halaman bisa ikut terlihat.
- Tab halaman tab baru tidak disimpan di sesi: Rust `save_session` hanya menyimpan tab dengan alamat, sama dengan Android.
- Di halaman tab baru kapsul omnibox keluar dari bar dan kotak pencarian halaman memfokuskan field bar. Kapsul yang muncul saat halaman digulir (DESIGN.md §5) belum dibuat.
- Penghitung perisai di-reset saat dokumen baru commit (`didCommit`), bukan saat keputusan navigasi. Ditemukan di self-review: link `#bagian` me-reset hitungan ke 0, dan iklan halaman lama yang masih memuat terhitung ke halaman berikutnya bila halaman itu lambat. Dua tes di `ShieldTests` menjaga keduanya.
- Saat app dibuka, halaman menunggu engine dan list WebKit siap (`Browser(waitForRules:)`), paling lama 3 s. Ditemukan saat pemilik mencoba di simulator (5 Desember 2026): tab dari sesi dimuat sebelum list terpasang, jadi iklan halaman pertama tidak diblokir dan penghitung 0. Bila list harus dikompilasi ulang (store WebKit hilang), lewat 3 s halaman dimuat tanpa list.
- Di bawah XCTest app memakai store WebKit dan `UserDefaults` sendiri (`ContentRules.forApp()`). Sebelumnya tes menulis list kecilnya ke store app, dan app mengompilasi ulang list besar saat dibuka berikutnya.
- `Browser.saveSession()` selalu menjawab `false` (Rust menjawab `null`), sehingga sesi disimpan tiap 10 s walau tidak berubah. Diperbaiki.
- Kait peluncuran khusus Debug `-screen switcher|shield` untuk screenshot simulator. Tidak ada di build Release.

### 6.4 Belum dikerjakan

- Kompilasi WebKit di iPhone belum diukur (§5): butuh izin pemilik dan akun Apple.
- Dynamic Type, favicon di ubin halaman tab baru, halaman galat saat gagal memuat.
- Perlindungan `hasMedia` (tab dengan media tidak dibekukan) belum ada di iOS.
- Minggu 25–26: layar Settings, Ad blocking, Bookmarks, History, Downloads, grup tab, Select tabs, izin situs, unduhan, Secure DNS.
