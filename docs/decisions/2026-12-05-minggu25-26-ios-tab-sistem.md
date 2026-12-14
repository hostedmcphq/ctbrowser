# 2026-12-05 · Minggu 25–26 bagian C: tab dan sistem iOS, desain

Versi 1.0 · 5 Desember 2026 · disetujui lewat delegasi pemilik ("perbaiki masalah kecil lalu lanjutkan setujui mana yang bagus"). Semua pilihan pendekatan di §2 adalah keputusan saya atas delegasi itu, bukan pilihan pemilik. Rencana: `docs/superpowers/plans/2026-12-05-ios-tabs-system.md`. Bagian A (`2026-12-05-minggu25-26-ios-layar-data.md`) dan B (`2026-12-05-minggu25-26-ios-fitur-halaman.md`) selesai.

## 1. Tujuan

Bagian C menutup kolom iOS 09 §11 yang bertanda "C":

- tab yang baru ditutup (Recent tabs, Reopen closed tab);
- usap bar ke kiri/kanan untuk pindah tab, dan ke arah konten untuk pengalih;
- menu tekan lama tombol tab;
- grup tab, grup tab baru, "Open in new tab in group";
- Select tabs di pengalih;
- Paste and go, pencarian suara, pindai kode QR;
- kunci incognito;
- browser default dan tautan ke app lain;
- quick action (pengganti pintasan launcher) dan widget pencarian;
- shortcut keyboard fisik;
- tombol bar dan posisi bar alamat;
- baris Language di Settings;
- layar sambutan (onboarding).

Patokannya perilaku Android (09 §11, `apps/android`). iOS berbeda hanya bila platform memaksa, dan setiap perbedaan dicatat.

**Bukan tujuan:**

- entitlement `com.apple.developer.web-browser`. Entitlement ini harus diminta ke Apple oleh pemilik akun. Kodenya disiapkan (§3.10), tetapi entitlement tidak dimasukkan, karena build perangkat gagal ditandatangani sebelum Apple mengabulkannya;
- uji di perangkat (kamera untuk QR, Face ID, suara). Semua dikerjakan di simulator, dan daftar periksa perangkat ada di §7;
- iPad: tata letak split view dan pointer. Shortcut keyboard tetap berguna di iPhone dengan keyboard Bluetooth.

## 2. Pendekatan

### 2.1 Grup tab

1. **Seperti Android (dipilih).** Grup tampil sebagai satu kartu di grid pengalih, dengan pratinjau 2×2. Mengetuk kartu membuka lembar grup. Strip grup tampil di bawah bar saat tab aktif ada di grup. Ada 6 warna. Model, sesi, dan teks sama dengan Android; core sudah menyimpan `group_id` dan `tab_groups`.
2. Gaya Safari: daftar grup di samping, satu grid per grup. Ini butuh layar dan navigasi baru, dan berbeda dari Android serta DESIGN.md §5.

### 2.2 Posisi bar alamat

1. **Bar yang sama dipindah ke bawah (dipilih).** `TopBar` ditempel ke `view.keyboardLayoutGuide`, jadi saat mengetik ia naik di atas keyboard. Saran tampil di atas bar. Ini sama dengan `address_bar_bottom` Android: satu baris, DESIGN.md §5.
2. Bar alamat di atas dan toolbar di bawah (Safari lama). Ini memecah satu baris DESIGN.md menjadi dua, dan Android tidak punya bentuk itu.

### 2.3 Paste and go

1. **`UIPasteControl` (dipilih).** Ini tombol tempel milik sistem, jadi iOS tidak menampilkan dialog "Allow Paste". Baris "Link you copied" muncul hanya bila `UIPasteboard.hasURLs`. Pengecekan itu tidak membaca isi papan klip dan tidak memicu dialog.
2. Membaca `UIPasteboard.string` langsung. Cara ini memicu dialog izin iOS setiap kali, dan alamatnya terbaca sebelum orang memintanya.

Bedanya dengan Android: baris iOS tidak bisa menampilkan alamatnya sebelum diketuk. Teksnya cukup "Paste and go".

### 2.4 Pencarian suara

1. **Speech framework di app (dipilih).** Lembar "Listening…" dengan teks sementara; hasil akhirnya dikirim seperti input omnibox. Pengenalan di perangkat dipakai bila tersedia untuk bahasanya; selain itu server Apple, sama seperti dikte keyboard iOS. Usage description menjelaskannya. Ukuran tambahan 0 KB karena memakai framework sistem.
2. Hanya dikte keyboard. Cara ini tidak bisa dibuka dari tombol bar, quick action, atau widget.

### 2.5 Pindai kode QR

`DataScannerViewController` (VisionKit, iOS 16+, 0 KB). Tombolnya muncul hanya bila `isSupported && isAvailable`. Di simulator keduanya false, jadi tombol tersembunyi dan alur hasil dites lewat `handleScan(_:)`. Android tidak punya fitur ini (09 §11.2: biaya ukuran di atas batas). Di iOS biayanya 0 KB, jadi fitur ini ditambahkan.

### 2.6 Widget

1. **WidgetKit extension dengan deep link (dipilih).** Ada widget kecil, sedang, dan widget layar kunci. Widget tidak perlu data app, jadi tidak ada App Group. Tautannya: `bibrowser://search`, `bibrowser://voice`, `bibrowser://qr`, `bibrowser://incognito`.
2. Tanpa widget, hanya quick action. Android punya widget (minggu 16), jadi paritasnya hilang.

## 3. Desain

### 3.1 Tab tertutup (`TabStore.kt` `closed`, 09 §11.1)

- `TabStore.closed`: tab normal yang ditutup, terbaru di depan, maksimal 25 di memori. Isinya id, url, judul, waktu tutup, dan `interactionState` (riwayat back).
- Sesi menyimpan 10 terbaru sebagai baris `closed_at`. Ini sudah dibatasi core: `MAX_CLOSED_TABS`.
- `restore` membaca baris `closed_at` ke `closed`, tanpa riwayat back.
- Tab incognito tidak pernah masuk `closed`.
- `reopen(closed:)` membuka tab baru dengan url dan riwayatnya, lalu menghapusnya dari `closed`.
- **Recent tabs:** layar daftar (`ListScreen`) dari menu ⋮ dan menu pengalih. Isinya judul dan domain, ketuk untuk membuka; kosong → "No recently closed tabs".
- **Tekan lama tombol tab:** New tab, New incognito tab, Reopen closed tab (nonaktif bila kosong), Close tab.

### 3.2 Grup tab (`TabGroups.kt`)

- **Model.** `TabGroup(id, title, color 0–5, collapsed)`. `Tab.groupId`. `TabStore.groups`. Grup tanpa tab dibuang. Tab normal dan incognito tidak pernah satu grup.
- **Warna.** Enam warna Android `GROUP_COLORS` (biru, ungu, cokelat, teal, rose, hijau). Di chrome gelap diangkat 30% ke putih. Grup baru memakai warna pertama yang belum dipakai.
- **Pengalih.** Satu kartu per grup di posisi tab pertamanya. Kartu menampilkan pratinjau 2×2, judul (atau "N tabs"), dan titik warna. Ketuk → lembar grup.
- **Lembar grup.** Isinya:
  - nama (ketuk untuk ganti nama), warna, dan daftar tabnya;
  - New tab in group;
  - Ungroup: tab tetap terbuka;
  - Close group: dengan konfirmasi, tabnya masuk tab tertutup.
- **Tekan lama kartu tab.** Add to group, ke grup baru atau grup yang ada dengan jenis sama. Bila tab sudah di grup: Remove from group.
- **New tab group** (menu pengalih). Tab baru dalam grup sendiri, lalu lembar nama dan warna dengan keyboard terbuka.
- **Strip grup.** Tampil di bawah bar saat tab aktif ada di grup (di atas bar bila bar di bawah). Isinya titik warna dan nama grup, satu ikon per tab dengan tab aktif ditandai, dan "+" untuk tab baru di grup.
- **Open in new tab in group.** Baris baru di menu tekan lama tautan (`PageActions`). Tab baru masuk grup tab ini; grup dibuat bila belum ada. Tab baru menunggu di belakang.
- **Sesi.** `snapshot()` menulis `group_id` dan `groups`; `restore` membacanya.

### 3.3 Select tabs

Menu pengalih → Select tabs. Kartu diketuk untuk memilih; kepala pengalih menampilkan "N selected" dan ✕. Tiga aksi di bawah:

- **Add to group:** grup baru atau grup yang ada, satu jenis tab.
- **Bookmark:** ke folder teratas; yang sudah tersimpan dilewati. Snack "n tabs bookmarked".
- **Close:** `closeTabs`, satu Undo untuk semua. Snack "n tabs closed".

✕ atau mengganti mode normal/incognito keluar dari mode pilih.

### 3.4 Usap bar

- Pan di `TopBar`, hanya saat tidak mengetik.
- Horizontal lebih dari 48 pt dan lebih dari 2× gerak vertikal → pindah ke tab berikut/sebelumnya pada mode yang sama, urut daftar tab. Usap kiri berarti tab berikut.
- Vertikal ke arah konten lebih dari 48 pt → pengalih. Arahnya ke bawah bila bar di atas, ke atas bila bar di bawah.
- Animasi geser 200 ms, tanpa animasi bila Reduce Motion aktif.
- Tombol di bar tetap bisa diketuk, karena pan baru mulai setelah 24 pt.

### 3.5 Posisi bar dan tombol bar (09 §11.5)

- **Settings › Appearance › Address bar:** Top / Bottom (within thumb reach), kunci `address_bar_bottom`. Berlaku langsung tanpa restart.
- Bar di bawah ditempel ke `keyboardLayoutGuide.topAnchor`. Saran, panel shield, dan strip grup pindah ke atas bar. Snack naik di atas bar.
- **Settings › Appearance › Toolbar button:** New tab / Share / Bookmark this page / Search by voice / None, kunci `toolbar_shortcut`, default `new_tab`.
- Tombol itu ada di antara kapsul dan tombol tab. Bookmark menampilkan bintang terisi bila halaman tersimpan.
- Voice tanpa pengenal suara jatuh ke New tab, seperti Android.

### 3.6 Paste and go

- Saat field kosong dan `UIPasteboard.general.hasURLs`, baris pertama saran adalah `UIPasteControl` berlabel "Paste and go".
- Hasil tempelnya lewat `submit(_:)`.
- Ada juga aksi "Paste and Go" di menu edit field (`editMenuForCharactersIn`), yang memakai jalur tempel sistem.

### 3.7 Pencarian suara

- Ikon mikrofon di kapsul saat mengetik dan field kosong, dan dari tombol bar, quick action, serta widget.
- `VoiceSearch` membungkus `SFSpeechRecognizer` untuk bahasa app, dengan `AVAudioEngine`.
- Izin: `NSSpeechRecognitionUsageDescription` (baru) dan `NSMicrophoneUsageDescription` (sudah ada, sudah menyebut voice search).
- Lembar menampilkan "Listening…" dan teks sementara. Hasil akhir, atau diam 2 s, mengirim teks. Cancel menutup.
- Tidak tersedia, atau izin ditolak → ikon disembunyikan. Bila izin ditolak, snack menjelaskan cara mengizinkan di Settings iOS.

### 3.8 Pindai kode QR

- Ikon kamera di kapsul saat mengetik dan field kosong, ditambah quick action dan widget. Hanya tampil bila `DataScannerViewController.isSupported && isAvailable`.
- Teks QR pertama: alamat dibuka, teks lain dicari, lewat `submit(_:)`.
- Skema non-web masuk ke jalur §3.10.
- Teks `NSCameraUsageDescription` diubah agar menyebut QR.

### 3.9 Kunci incognito (`IncognitoLock.kt`)

- **Settings › Privacy › Lock incognito tabs.** Hanya bisa dinyalakan bila `LAContext.canEvaluatePolicy(.deviceOwnerAuthentication)`. Bila tidak bisa, snack "lock_incognito_needs_a_screen_lock". Kunci: `incognito_lock`.
- **Kapan terkunci.** Setelah app kembali dari latar belakang dengan tab incognito terbuka.
- **Selama terkunci.** Tab incognito aktif dan sisi incognito pengalih tertutup penutup berlogo topeng, dengan tombol Unlock (`evaluatePolicy`). Menu, bar, dan usap tidak membuka isi tab incognito.
- **Setelah terbuka.** Kunci tetap terbuka sampai app ke latar belakang lagi.
- **Izin.** `NSFaceIDUsageDescription`.
- **Tes.** `Authenticator` disuntikkan, karena simulator tanpa passcode tidak bisa `evaluatePolicy`.

### 3.10 Browser default, tautan masuk, dan tautan ke app lain

- **Tautan masuk.** `SceneDelegate` menangani `openURLContexts` dan `connectionOptions.urlContexts`:
  - `http(s)` → tab normal baru;
  - `bibrowser://new-tab`, `incognito`, `search`, `voice`, `qr` → aksi masing-masing.
- **Info.plist.** `CFBundleURLTypes` untuk `http`, `https` (syarat Apple untuk browser default) dan `bibrowser`.
- **Settings.** Kartu teratas "Make BI Browser your default browser" / "Links from other apps open here". Kartu membuka Settings iOS halaman app (`openSettingsURLString`). Kartu disembunyikan bila `UIApplication.shared.isDefault(.webBrowser)` (iOS 18.2+) berkata ya. Bila API melempar galat (dibatasi frekuensinya), kartu tetap tampil.
- **Tautan ke app lain** (09 §11.5) di `decidePolicyFor`:
  - Skema selain `http`, `https`, `about`, `data`, `blob`, `file` dibatalkan di WebKit.
  - Setelah ketukan (`.linkActivated`), tautan langsung dibuka ke sistem (`UIApplication.open`), misalnya `tel:`, `mailto:`, `sms:`, `facetime:`, `maps:` dan skema app lain.
  - Tanpa ketukan (redirect atau skrip): snack "Open in another app?" dengan Open.
  - Tidak ada app yang bisa membuka → snack "No app can open this link".
  - `https` biasa (termasuk `apps.apple.com`) tetap di browser.

### 3.11 Quick action dan widget

- **Quick action dinamis** dipasang saat app mulai: New tab, New incognito tab, Scan QR code (hanya bila didukung), Search by voice (hanya bila tersedia).
- Quick action ditangani `windowScene(_:performActionFor:)` dan `connectionOptions.shortcutItem`. Jalurnya sama dengan deep link §3.10.
- **Widget `BIBrowserWidget`** (target `app-extension` baru di `project.yml`, WidgetKit + SwiftUI):
  - kecil: kapsul "Search";
  - sedang: kapsul, mikrofon, QR, incognito;
  - layar kunci: `accessoryCircular` (Search) dan `accessoryRectangular` (Search, mikrofon).
- Widget memakai warna DESIGN.md (paper, ink, ledger). Ikon mikrofon dan QR selalu ada; bila tidak tersedia, app jatuh ke tab baru dengan keyboard.

### 3.12 Shortcut keyboard fisik

`UIKeyCommand` di `BrowserViewController` dengan `discoverabilityTitle` (daftar saat ⌘ ditahan):

- ⌘T: New tab
- ⌘⇧N: New incognito tab
- ⌘W: Close tab
- ⌘⇧T: Reopen closed tab
- ⌘L: Open location
- ⌃Tab / ⌃⇧Tab: tab berikut/sebelumnya
- ⌘⇧] / ⌘⇧[: tab berikut/sebelumnya
- ⌘F: Find in page
- ⌘R: Reload
- ⌘[ / ⌘]: Back/Forward
- Esc: berhenti mengetik atau menutup find

Find (⌘F) dan Esc mengikuti bagian B.

### 3.13 Language

Settings › Appearance › Language: nilainya nama bahasa app sekarang (`Bundle.main.preferredLocalizations.first`, ditampilkan dalam bahasa itu). Ketuk → Settings iOS halaman app, tempat iOS menaruh pilihan Language bila app punya lebih dari satu lokalisasi.

### 3.14 Layar sambutan (`WelcomeScreen.kt`)

- **Kapan tampil.** Saat run pertama (`onboarding_done == false`, bukan saat tes), di atas browser.
- **Isi:**
  - judul "pages_without_ads_from_the_first", subjudul "ads_and_trackers_are_blocked_with";
  - Blocking level: Standard ("ads_trackers_cookie_notices_and_app") / Maximum ("also_social_widgets_pop_ups_newsletter") → `filter_preset`;
  - Search engine: daftar sama dengan Settings, DuckDuckGo terpilih;
  - tombol "Start browsing".
- **Selesai.** Simpan `filter_preset` dan `search_engine`, set `onboarding_done`, lalu buka tab baru. Unduhan list berjalan seperti mengganti preset di Settings.
- **Mengetuk di luar** tidak menutup layar. Tombol Start browsing selalu aktif, karena default sudah terpilih.

## 4. Tes

| Fitur | Bukti |
|---|---|
| Tab tertutup | `TabStore` menyimpan 25 dengan urutan terbaru; sesi menulis `closed_at`; restore membacanya; reopen memulihkan url dan riwayat; incognito tidak masuk |
| Grup | Grup baru memakai warna bebas pertama; grup kosong hilang; ungroup, close group; sesi menyimpan dan memulihkan grup; kartu grup di pengalih; strip tampil hanya untuk tab bergrup; "Open in new tab in group" |
| Select tabs | Pilih tiga tab → Close → satu Undo memulihkan ketiganya; Bookmark melewati yang tersimpan; Add to group satu jenis |
| Usap bar | Pan sintetis 60 pt ke kiri → tab berikut; 30 pt → tidak berpindah; pan ke arah konten → pengalih; posisi bawah membalik arah |
| Posisi bar | Setting bawah → bar di atas `keyboardLayoutGuide`, saran di atas bar, snack di atas bar; kembali ke atas tanpa restart |
| Tombol bar | Tiap nilai menampilkan ikon dan aksinya; `none` menyembunyikan; voice tanpa pengenal → new tab |
| Paste and go | `hasURLs` false → tidak ada baris; true → `UIPasteControl` dengan `target` field; tempel URL → tab memuatnya |
| Suara | Tidak tersedia → ikon tersembunyi; hasil final dikirim; diam 2 s mengirim; Cancel tidak mengirim (pengenal palsu) |
| QR | Tidak didukung (simulator) → tombol tersembunyi; `handleScan` URL membuka, teks mencari, `tel:` lewat jalur app lain |
| Kunci incognito | Setting butuh `canEvaluate`; setelah latar → penutup; Unlock berhasil → isi tampil; gagal → tetap tertutup |
| Tautan masuk dan app lain | `http` masuk → tab baru; `bibrowser://search` → tab baru dengan keyboard; `tel:` dari ketukan → `open` dipanggil; tanpa ketukan → snack |
| Quick action | Item dinamis sesuai dukungan; tiap tipe menjalankan aksinya |
| Widget | Target extension terbangun di suite; deep link widget dites lewat tautan masuk |
| Shortcut keyboard | Daftar `keyCommands` lengkap dengan judul; tiap aksi dipanggil langsung |
| Language, browser default | Baris dan kartu ada; kartu tersembunyi bila default |
| Layar sambutan | Run pertama tampil; Start browsing menyimpan pilihan dan `onboarding_done`; run kedua tidak tampil |

Ditambah screenshot simulator: pengalih dengan grup, strip grup, bar bawah, layar sambutan, widget.

## 5. Risiko

| Risiko | Penanganan |
|---|---|
| `keyboardLayoutGuide` dan bar bawah bentrok dengan saran atau find bar sistem | Diukur di screenshot; find bar sistem muncul di atas keyboard sendiri |
| `isDefault(.webBrowser)` dibatasi frekuensi atau tidak ada di SDK | Galat → kartu tetap tampil; diperiksa di header SDK saat implementasi |
| Speech server Apple mengirim audio ke Apple | Disebut di usage description; on-device dipakai bila tersedia |
| Extension widget menambah waktu build dan ukuran | Diukur (ukuran `.appex`) dan dicatat di §7 |
| Tes gesture UIKit tanpa UI test | Logika ambang dipisah ke fungsi murni (`BarSwipe.decide`), gesture hanya memanggilnya |

## 6. Urutan

1. Tab tertutup dan sesi grup.
2. Recent tabs dan menu tombol tab.
3. Grup di pengalih dan lembar grup.
4. Select tabs.
5. Strip grup dan "Open in new tab in group".
6. Usap bar.
7. Posisi bar.
8. Tombol bar.
9. Paste and go dan QR.
10. Suara.
11. Tautan masuk, browser default, dan app lain.
12. Quick action dan widget.
13. Shortcut keyboard.
14. Kunci incognito.
15. Layar sambutan dan Language.
16. Docs dan ukur.

## 7. Hasil bagian C

Selesai 5 Desember 2026 di simulator iPhone 17 (iOS 27.2), 16 tugas rencana. Tes: 241 tes XCTest unit (naik dari 166 di bagian B): 239 lulus, 2 `MeasureTests` dilewati tanpa `TEST_RUNNER_BI_MEASURE=1`. Ada juga 3 UI test (XCUITest) yang lulus, satu di antaranya kegagalan yang diharapkan: menu gambar tanpa tautan. Bukti per fitur ada di §4.

Suite penuh pertama menemukan empat tes lama yang gagal:

- dua tes urutan baris Privacy (`HttpsFirstTests`, `SecureDnsAppTests`) belum memuat baris Lock incognito tabs;
- dua UI test tertutup layar sambutan, karena proses app di UI test bukan proses XCTest. Kini UI test meluncurkan app dengan `-skipWelcome YES`, yang juga berguna untuk screenshot simulator.

**Ukuran** (Release `iphoneos` arm64, belum ditandatangani, Rust core release, cara ukur spike minggu 22):

| Bagian | Ukuran |
|---|---|
| Biner app setelah `strip -x -S` | 5 148 440 B (4,91 MiB); gzip −9 2,02 MiB. Spike minggu 22: 3,50 MiB, gzip 1,41 MiB. Kenaikannya dari layar dan fitur minggu 23–26, bukan dari bagian C saja |
| Biner widget setelah strip | 146 360 B (143 KiB); gzip 28 KiB |
| `BIBrowserWidget.appex` di-zip | 72 489 B (71 KiB) |
| Bundle `.app` di disk (`du`) | 7 704 KB |

Core debug di xcframework membuat biner 16,6 MB; angka di atas dari core release (`tool/build_apple.sh release`).

**Keputusan yang mengubah desain:**

- **Paste and go (§3.6).** `UIPasteControl` tidak bisa membawa teks sendiri. Baris saran pertama berbunyi "Paste and go" dengan tombol Paste sistem di ujungnya, jadi iOS tidak bertanya "Allow Paste". Ketukan di bagian lain baris membaca clipboard dengan cara biasa, dan iOS bertanya.
- **Pindai QR (§3.8).** Teks `javascript:`, `data:`, `file:`, `vbscript:` dan `blob:` dicari sebagai kata lewat `omnibox.searchUrl`, tidak pernah dimuat. `tel:`, `mailto:`, `sms:`, `facetime(-audio):` dan `maps:` dibuka seperti tautan yang diketuk.
- **Suara (§3.7).** Tunggu diam 2 s dimulai setelah kata pertama. Sebelum ada kata, lembar mendengar sampai hasil final atau Cancel. Pengenal suara memakai bahasa app, di perangkat bila didukung. Izin yang ditolak menghilangkan mikrofon dan pilihan Voice di tombol bar.
- **Usap bar (§3.4).** Geser dimulai di ambang gerak UIKit sendiri, bukan 24 pt, supaya ketukan tombol bar tidak hilang. Aksi tetap butuh 48 pt.
- **Strip grup (§3.2).** Tinggi 44 pt di bawah bar, 0 bila tab aktif tanpa grup, seperti Android.
- **Tautan masuk (§3.10).**
  - Alert yang menunggu jawaban (login, izin, unduhan) tidak ditutup. Tautan berjalan di bawahnya, dan voice atau QR menjadi Search.
  - `bibrowser://search` memakai halaman tab baru normal yang sedang tampil, bila ada.
  - Lompatan ke app lain dari frame tanpa ketukan dibuang diam-diam (iklan ke App Store). Tanpa ketukan di frame utama, snack Android `this_page_wants_to_open_an_app` muncul dengan Open.
  - `UIApplication.isDefault(.webBrowser)` ada sejak iOS 18.2 dan dipanggil di bawah `#available`. Jawaban tidak diketahui dihitung "bukan default", jadi kartu tampil.
  - Entitlement `com.apple.developer.web-browser` belum dipasang sampai Apple memberikannya (§2).
- **Widget (§3.11).** Widget layar kunci hanya menerima `widgetURL`, jadi seluruh widget membuka Search. Ikon widget adalah `Mark` 120 px dari `tool/make_icons.py --ios`. Kali ini dibuat dengan `sips` dari ikon 1024 px yang sama, karena Pillow tidak terpasang. Katalog widget (7 kunci) dibangkitkan `make_ios_strings.py`, dan `--check` ikut memeriksanya.
- **Shortcut keyboard (§3.12).** ⌘⇧] dan ⌘⇧[ disembunyikan dari daftar ⌘, jadi tiap aksi tampil sekali. Pindah tab dengan keyboard berputar di dalam jenis tab yang tampil; usap bar berhenti di ujung.
- **Kunci incognito (§3.9).** Penutup menutupi seluruh layar termasuk bar, seperti Android. Di pengalih hanya sisi incognito yang ditutup, dan Select tabs mati di sana. Tanpa kunci layar perangkat, kunci tidak dipasang walau setelan menyala. Hanya `bibrowser://incognito` yang menunggu Unlock; tautan lain membuka tab normal segera.
- **Layar sambutan (§3.14).** Nilai yang sedang berlaku dipilih lebih dulu, seperti Android; di first run nyata itu DuckDuckGo dan Standar. Tautan yang datang bersama first run menunggu sampai Start browsing.
- **Bahasa app.** Pemilik meminta UI dalam 13 bahasa listing (en, id, es-419, pt-BR, de, fr, ru, tr, ja, ko, hi, vi, ar), bukan hanya en dan id. Dikerjakan sesudah bagian C sebagai commit sendiri untuk Android dan iOS. Tabel nama bahasa di Settings › Language sudah memuat ke-13 bahasa itu.
- **Screenshot simulator** (strip grup, pengalih dengan grup, Select tabs, bar bawah dengan keyboard, kunci incognito, layar sambutan) tidak menemukan cacat.

**Diperiksa ulang di perangkat:** tampilan widget di layar utama dan layar kunci, prompt Face ID atau kode sandi, kamera QR (VisionKit), pengenal suara di perangkat, quick action di ikon app, tautan dari app lain, keyboard fisik, kartu browser default setelah Apple memberi entitlement, dan butir bagian B yang masih terbuka (menu gambar tanpa tautan, izin kamera dan mikrofon, PiP, listener Secure DNS setelah app ditangguhkan, background mode `audio`).
