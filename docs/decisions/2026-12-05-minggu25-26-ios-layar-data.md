# 2026-12-05 · Minggu 25–26 bagian A: layar data iOS, desain

Versi 1.1 · 5 Desember 2026 · bagian A selesai di simulator (§6; §3.1, §3.2, §3.3, §3.5, §3.6 disesuaikan dengan yang dipasang). Versi 1.0 disetujui pemilik ("setuju dan teruskan saja tidak perlu konfirmasi"); urutan bagian A → B → C disetujui ("setuju").

## 1. Tujuan

Minggu 25–26 (08 §4) membawa iOS ke paritas 09 §11. Pekerjaan dibagi tiga bagian, masing-masing dengan desain, rencana, kode, dan tes sendiri:

- **A, dokumen ini:** layar data. Settings, Ad blocking, Site settings, Bookmarks dan Reading list, History, Clear browsing data, Downloads, About.
- **B:** fitur halaman. Menu tekan lama, find in page, print, mode baca, simpan offline, info halaman, login HTTP, izin kamera dan mikrofon, HTTPS-first, DNT, Safe Browsing, ukuran teks, Secure DNS.
- **C:** tab dan sistem. Grup tab, Select tabs, Recent tabs, usap toolbar, shortcut keyboard, kunci incognito, quick action, widget, QR, suara, browser default, bahasa, layar sambutan, posisi bar dan tombol toolbar.

Logika semua layar A sudah ada di Rust (`settings.*`, `filters.*`, `sites.*`, `bookmarks.*`, `history.*`, `downloads.*`). Kerja iOS adalah UI dan sambungan ke WebKit. Diuji di simulator saja.

## 2. Pendekatan

**Wadah layar.**

1. **Dipilih:** `UINavigationController` sebagai akar jendela, browser di dasar dengan bar navigasi tersembunyi, layar didorong di atasnya. Back lewat usap tepi kiri bawaan iOS, sama artinya dengan back sistem Android.
2. Modal layar penuh per layar: tanpa usap back bawaan. Ditolak.

**Daftar.** `UICollectionView` dengan list layout dan sel sendiri. Lebih mudah untuk aksesibilitas dan Dynamic Type nanti daripada tumpukan view seperti `ListScreen` Android.

**Pilihan.** Lembar bawah (`UISheetPresentationController`) berisi baris radio, sama dengan `choiceSheet` Android. Isian teks memakai dialog dengan field, seperti `promptSheet`.

**Teks.** `tool/make_ios_strings.py` mengubah `strings.xml` Android (`values`, `values-in`) menjadi `apps/ios/BIBrowser/Localizable.xcstrings`; Swift memanggil `L("key")`. Teks iOS yang sudah ada ikut dipindah. Bahasa Indonesia mengikuti bahasa app iOS (Settings iOS → BI Browser → Language), jadi baris Language di bagian C hanya membuka Settings iOS.

## 3. Desain

### 3.1 Settings (DESIGN.md §5, `SettingsScreen.kt`)

Hanya baris yang berfungsi setelah bagian A, dalam urutan Android:

- Ad blocking (baris utama, ikon `ledger`): "On, blocking ads and trackers" atau "Off".
- Search: Search engine (DuckDuckGo default; Brave Search tetap pilihan seperti di Android, tidak pernah default), Search suggestions, catatan kata kunci mesin.
- Privacy: Clear browsing data, Site settings.
- Downloads: Downloads, Ask before downloading, Large files wait for Wi-Fi (Off, 20, 100, 500 MB).
- Appearance: Theme (Same as device, Light, Dark), Desktop site by default, Homepage (New tab page atau alamat sendiri, aturan omnibox).
- Tabs: Reopen tabs on start, Tabs kept in memory (Automatic, 3, 5, 8; berlaku setelah app dibuka ulang).
- About: "About BI Browser" dengan versi.

Menyusul: HTTPS-first, Secure DNS, DNT, Text size, Force zoom (B); Lock incognito, Language, Address bar, Toolbar button, browser default (C). Tidak ada di iOS: Dark mode for sites (WKWebView tidak punya API penggelapan otomatis).

### 3.2 Ad blocking (`AdblockScreens.kt`)

Sakelar "Block ads and trackers"; kepala dengan jumlah iklan dan pelacak yang diblokir minggu ini (angka, seperti Android) dan status engine; Blocking level Standard/Maximum; Hide empty ad spaces (`settings.cosmetic`); Filter lists (per kelompok, regional); Update lists now dengan status. Tidak ada tambah list lewat URL: Android tidak punya barisnya dan core belum punya panggilan hapus, jadi list tambahan tidak bisa dibuang lagi. Mematikan iklan secara umum melepas list WebKit dari semua tab dan menghentikan hitungan perisai. Mengganti list membangun ulang engine dan mengompilasi list WebKit di latar: "Applies from the next page you open".

### 3.3 Site settings (`SiteSettings.kt`)

Default JavaScript dan Pop-ups, daftar situs yang pernah diubah, per situs: Ads, JavaScript, Pop-ups, reset situs, reset semua. JavaScript per situs lewat `WKWebpagePreferences.allowsContentJavaScript` pada tiap navigasi frame utama. Pop-ups: diblokir berarti halaman situs itu tidak bisa membuka jendela sendiri (`javaScriptCanOpenWindowsAutomatically` mati); jendela dari ketukan pengguna tetap terbuka, seperti `onCreateWindow` Android dan teks `pop_ups_explained`. Kamera dan mikrofon bergabung di bagian B. Lokasi tidak ada di daftar: WebKit menanyakannya sendiri. Cookie pihak ketiga dan suara per situs tidak ada di iOS.

### 3.4 Bookmarks dan Reading list (`Bookmarks.kt`, `ReadingList.kt`)

Gaya Settings. Folder dulu lalu situs; baris 64 pt dengan huruf di atas tint (sama dengan ubin halaman tab baru); menu per baris Open in new tab, Edit, Delete; hapus bookmark dengan Undo, hapus folder dengan konfirmasi; folder baru, pindah folder; impor dan ekspor Netscape HTML lewat Files. Reading list dari Bookmarks, belum dibaca di atas, membuka halaman menandainya dibaca. Menu ⋯: bintang bookmark di baris ikon (terisi bila tersimpan), Add to reading list.

### 3.5 History dan Clear browsing data (`History.kt`)

History: kolom cari, judul hari (Today, Yesterday, tanggal), jam dengan angka tabular, × menghapus halaman beserta kunjungannya, tekan lama membuka di tab baru, baris Clear browsing data. Clear browsing data: Time range (Last hour, Last 24 hours, Last 7 days, All time) dan History, Cookies and site data, Cached files. Berbeda dari Android: WebKit menyimpan tanggal cookie dan cache, jadi rentang waktu berlaku untuk keduanya (`WKWebsiteDataStore.removeData(ofTypes:modifiedSince:)`). WebKit mengabaikan tanggal untuk cookie (diuji di simulator iOS 27.2: tidak ada cookie terhapus kecuali dengan `distantPast`), jadi cookie dalam rentang dihapus satu per satu menurut properti `Created` (detik penuh). Tekan lama baris History membuka menu (Open in new tab, Open in incognito tab, Remove from history), cara iOS.

### 3.6 Downloads (`Downloads.kt`, `DownloadFlow.kt`)

`WKDownload` untuk respons yang tidak bisa ditampilkan (`canShowMIMEType` salah atau `Content-Disposition: attachment`) dan tautan `download`. Dialog "Download file?" (alert iOS dengan kolom nama; ukuran dan situs sebagai pesan) bila Ask before downloading aktif (incognito selalu bertanya, dengan catatan bahwa file tetap ada). File besar di jaringan mahal (`NWPathMonitor`) menunggu Wi-Fi bila diatur: unduhan ditolak di langkah tujuan, lalu dimulai lagi dari web view tersembunyi dengan data store yang sama saat jaringan tidak mahal. File disimpan di `Documents/Downloads`, terlihat di Files (On My iPhone › BI Browser). Layar Downloads: progress, Open (Quick Look), Share, Rename, Delete. Batasan iOS: unduhan berhenti bila app lama di latar (± 30 s tugas latar).

### 3.7 About (`About.kt`)

Versi; Open source licences (crate Rust untuk iOS dari `cargo metadata`, font Atkinson); Filter list authors; Share diagnostics (versi, pengaturan, log galat; tanpa riwayat). Rate BI Browser disembunyikan sampai halaman App Store ada.

### 3.8 Gaya

Judul besar 32/600, baris selebar layar tanpa kartu, judul bagian 13/600 `ledger`, ikon SF Symbols 24 pt `inkMuted` (baris utama `ledger`), nilai pilihan di kanan sebelum chevron, garis menjorok 56 pt, sakelar `ledger`. Incognito tidak mengubah layar data (layar itu tentang data normal).

## 4. Tes

XCTest di simulator iPhone 17 (iOS 27.2) dengan `LocalServer`: teks en/id dari katalog; pengaturan tersimpan lewat Rust dan berlaku (tema, desktop default, homepage, buka ulang tab); iklan mati secara umum melepas list; preset berganti membangun ulang list; JavaScript per situs mati memblokir skrip; pop-up per situs; bookmark tambah/hapus/Undo/pindah, impor-ekspor pulang-pergi; reading list ditandai dibaca; riwayat cari dan hapus; hapus data per rentang; unduhan dari server lokal (attachment dan tautan `download`), ganti nama, hapus; isi About dan lisensi.

## 5. Risiko

- Mengompilasi ulang list WebKit setelah ganti preset di iPhone belum diukur (± 2 s di simulator untuk konversi Rust).
- Unduhan berhenti di latar (batasan iOS).
- Menu ⋯ bertambah panjang; `UIMenu` menggulir sendiri bila perlu.

## 6. Hasil bagian A

Selesai 5 Desember 2026 di simulator iPhone 17 (iOS 27.2). Rencana `docs/superpowers/plans/2026-12-05-ios-data-screens.md`, 10 tugas, TDD per tugas (tes ditulis dan gagal dulu). 94 tes XCTest lulus; `tool/check.sh rust docs ios` lulus.

- **Layar:** Settings, Ad blocking, Filter lists, Site settings dan detail situs, Bookmarks (satu layar per folder, impor-ekspor Netscape HTML lewat Files), Reading list, History (cari, judul hari, halaman berikut dimuat saat menggulir), Clear browsing data, Downloads, About, Open source licences, Filter list authors, Share diagnostics. Menu ⋯: bintang bookmark, Add to reading list, Bookmarks, History, Downloads, Ad blocking, Settings.
- **Teks:** 1 020 entri en/id di `Localizable.xcstrings` dari `strings.xml` Android plus `apps/ios/strings` (teks khusus iOS: OK, Incognito tabs, subjudul Site settings dan Downloads, teks Clear browsing data, Rename).
- **Fokus review:** (1) iklan mati secara umum melepas list WebKit dari tab terbuka, hitungan 0, nyala lagi memblokir; (2) JavaScript situs mati sejak pemuatan pertama; (3) rentang waktu menyimpan cookie yang lebih tua; (4) nama dari `Content-Disposition` tetap, bentrok menjadi "report (1).pdf"; (5) Undo bookmark kembali ke tempatnya di folder. Semua lewat tes.
- **Ditemukan di Android, belum diperbaiki:** `BookmarksStore.restore` mengirim `position` core (berjarak GAP, bukan indeks) sebagai indeks, jadi Undo hapus bookmark menaruhnya di akhir folder. iOS memakai indeks saudara sebelum hapus.
- **Ikon app iOS** dibuat (DESIGN.md §7) setelah pemilik mencatat belum ada.
- **Belum diuji:** menunggu Wi-Fi (simulator tidak pernah melaporkan jaringan mahal); kompilasi ulang list WebKit setelah ganti preset di iPhone (§5).
