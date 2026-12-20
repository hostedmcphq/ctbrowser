# 10 · Design System

Versi 1.17 · 20 Desember 2026 · berjalan (§4, §5: logo mesin pencari; versi 1.16 — §4: baris Full-page screenshot di menu halaman, §7: kilatnya; versi 1.15 — §2.3, §4: satu lembar bawah untuk semua pertanyaan, pilihan, dan formulir; avatar profil; versi 1.14 — §4, §5: setelan ala Via, docs/decisions/2026-12-07-setelan-via.md: panel pemilih elemen, `MyFiltersScreen`, baris setelan baru; versi 1.13 — §4: `SiteSheet` dua tingkat, `NewTabView` dengan `BrandMark`, suara, dan kartu minggu sejak hari pertama, permintaan pemilik; versi 1.12 — rebrand CTBrowser, docs/decisions/2026-12-07-rebrand-ctbrowser.md: §2.1 token `accent`, `onAccent`, `accentPill` (palet A · Kunci), ikon lubang kunci; versi 1.11 — §4: `Toggle` menggantikan `Switch` bawaan Android; versi 1.10 — §4: `SiteButton` dan `SiteSheet` menggantikan `ShieldCounterView`, `ShieldSheet` dan `SiteInfoSheet`; versi 1.9 — §4: `PrivacyReportScreen` dan `ViewSourceScreen`; versi 1.8 — §4: `DownloadsScreen` dengan tab jenis file dan kartu thumbnail; versi 1.7 — §12: screenshot store dibuat dan diunggah; di tab samaran garis di belakang status bar ikut warna bar; versi 1.6 — §4: halaman status menggantikan `ErrorView`/`CertificateView`; versi 1.5 — §4: snack bar menjadi kapsul selebar teksnya, di pengalih tab di tempat tombol New tab; versi 1.4 — minggu 16: `GroupStrip`, Reading list, mode baca, widget, Settings; versi 1.3 — menu tekan lama dan `FindBar`; versi 1.2 — layar Site settings terpasang; versi 1.1 — komponen View native, token mengikuti DESIGN.md, Settings lengkap setara Chrome; versi 1.0 — 3 November 2026, draf)

CTBrowser adalah alat, bukan tontonan: halaman web adalah isinya, chrome browser harus kecil, tenang, dan cepat. Sumber arah visual dan token adalah DESIGN.md; dokumen ini menerjemahkannya ke komponen View Android (ADR-24), struktur layar, motion, dan aksesibilitas. Bila keduanya berbeda, DESIGN.md yang benar dan dokumen ini diperbaiki.

---

## 1. Prinsip

1. **Konten dulu.** Chrome browser satu baris 52 dp di atas (beranda, omnibox, tab baru, jumlah tab, menu; DESIGN.md §5), atau di bawah bila dipilih (ADR-19), tetap saat menggulir (ADR-21).
2. **Satu warna aksen.** `accent` (navy di tema terang, saffron di tema gelap, dengan `onAccent` sebagai isinya) hanya untuk badge blokir, progress, aksi utama, sakelar yang hidup, dan chip terpilih (DESIGN.md §3).
3. **Tidak ada animasi yang membuat menunggu.** Durasi ≤ 250 ms, nol bila sistem meminta animasi dikurangi.
4. **Kata polos.** "Ads blocked", "Block ads on this site", bukan "Network filter".
5. **Selengkap browser utama, setenang alat.** Fitur setara Chrome (09 §11) dengan pola yang sudah dikenal pengguna Android: menu ⋮, tekan lama untuk menu konteks, usap untuk menutup, snack bar dengan Undo. Kerapian datang dari ritme dan detail yang konsisten (§2.3, §4), bukan dekorasi.

## 2. Token

### 2.1 Warna

Nilai dan alasan di DESIGN.md §3; di kode satu tempat: `ui/Theme.kt` (06 §12).

| Token | Peran |
|---|---|
| `paper` | Latar chrome dan layar app |
| `ink` | Teks utama, domain di URL |
| `inkMuted` | Path URL, keterangan |
| `line` | Garis pemisah, outline |
| `field` | Isi omnibox, kotak input, kartu tab |
| `accent` | Badge blokir, progress, aksi utama, sakelar hidup, chip terpilih (navy di terang, saffron di gelap) |
| `onAccent` | Isi bidang `accent`: angka badge, teks tombol, kenop sakelar |
| `accentPill` | Kapsul penghitung: `accent` 10 % di atas `field` |
| `alert` | Peringatan sertifikat, situs berbahaya, hapus |
| `incognito` | Toolbar dan pengalih tab incognito |

Kontras teks ≥ 4,5:1 di semua kombinasi teks/latar di kedua tema (DESIGN.md §3 mencantumkan angka terukur); dicek ulang di tes screenshot (06 §15).

### 2.2 Tipografi

Atkinson Hyperlegible Next 400/600 (`res/font`), skala di DESIGN.md §4. Ukuran dalam `sp` supaya mengikuti skala font sistem.

### 2.3 Ruang, radius, elevasi

Grid 4 dp. Baris daftar 56 dp minimum (64 dp bila dua baris teks), sela kiri 16 dp, ikon 24 dp, teks mulai di 56 dp atau 72 dp (dengan ikon situs 40 dp). Radius: kontrol 12, kapsul omnibox 20, kartu tab 20, lembar bawah 30 dan mengambang 8 dp dari tepi layar (lembar situs di bar tetap 20), tombol lembar 26, baris lembar 18, snack bar 24 (kapsul). Elevasi hanya untuk lembar, menu, dan snack bar; toolbar datar dengan garis 1 dp `line`.

### 2.4 Ikon

Vector drawable Material Symbols Rounded, berat 400, 24 dp, hanya ikon yang dipakai (00 §3.2). Ikon khusus: ikon lubang kunci app di DESIGN.md §7. Tombol situs omnibox memakai `ic_tune` (Android) dan SF Symbol `slider.horizontal.3` (iOS).

## 3. Tema per app — tidak berlaku (satu app)

## 4. Komponen

| Komponen (View) | Spesifikasi |
|---|---|
| `TopBar` | Satu baris 52 dp: Home, `OmniboxView`, New tab (+), tombol jumlah tab, Menu ⋮. Di halaman tab baru omnibox disembunyikan sampai kolom cari halaman tergulir ke bawah bar. Usap kiri/kanan pindah tab, usap bawah buka pengalih (09 §11.1) |
| `OmniboxView` | Kapsul 40 dp radius 20 (DESIGN.md §5). Diam: `SiteButton` kiri (tune atau peringatan, badge jumlah blokir `accent`), domain terdaftar (600) + sisa redup. Edit: tombol bar keluar, field melebar, URL lengkap terseleksi, tombol hapus, ikon suara |
| `SuggestionsView` | `ScrollView` berisi `LinearLayout`; baris 56 dp: ikon sumber dalam lingkaran 32 dp `field` (jam = history, bintang = bookmark, kaca pembesar = pencarian, klip = clipboard), judul satu baris, URL domain-dulu `inkMuted`, tombol "isi ke omnibox" (panah ↖). Kecocokan terbaik paling dekat ke field. Ketuk ruang kosong di panel = selesai mengedit (keyboard turun, URL kembali); geser daftar menurunkan keyboard saja. Tombol alamat menempel di bawah panel, tepat di atas keyboard: pil 36 dp `field` dengan teks tebal 15 sp, garis tipis `line` di atasnya, isi menurut negara tempat ponsel berada: jaringan seluler dulu, lalu SIM, lalu wilayah perangkat, dilihat lagi setiap omnibox dibuka (`addressKeysFor`; Indonesia `www.` `.com` `.co.id` `.id` `/`, Malaysia `.com.my` `.my`, Jerman `.de` `.org`, Amerika Serikat atau tanpa negara `.org` `.net`). Ketukan menyisipkan teks di kursor, menimpa saran inline seperti tombol keyboard. Alasannya: pemilik melaporkan keyboard ponselnya (Mint Keyboard) tidak memberi tombol `.com` di omnibox kita, padahal `EditorInfo` omnibox sama dengan Chrome (`inputType` `0x80011`, `imeOptions` `0x12000002`, diperiksa di emulator) |
| `ProgressLine` | 2 dp `accent` di garis bawah toolbar, lebar mengikuti progress, pudar 120 ms di 100% |
| `TabCardView` | Kartu `field` radius 20, kepala 40 dp (inisial situs, judul satu baris 13/600, × target 48 dp), thumbnail mengisi sisa kartu. Aktif: cincin `accent` 2 dp dengan celah 3 dp. Usap ke samping menutup |
| `TabSwitcherView` | Grid dua kolom, pil normal/incognito di tengah kepala (sorotan geser 180 ms), kolom "Search your tabs" 48 dp selalu tampil di bawah kepala (× hapus), tombol "New tab" pil di bawah tengah, menu ⋮ sebagai `PopupMenu` (New tab, New incognito tab, New tab group, Select tabs, garis, Recent tabs, Close all tabs, Clear browsing data, Settings). Select tabs (minggu 17): kartu tab saja dengan lingkaran centang 22 dp di tempat × (kosong bergaris `inkMuted`, terisi `accent` dengan centang `paper`), cincin `accent` pada yang terpilih, bar pil `ink` 56 dp menggantikan New tab: "n selected", Add to group, Bookmark, Close; kepala menjadi × "Select tabs". Grup tab (minggu 16): satu kartu dengan titik warna grup di kepala dan pratinjau 2×2 thumbnail atau huruf; tidak bisa diusap, × bertanya dulu |
| `GroupStrip` | Minggu 16. Baris 44 dp di bawah toolbar (di atas bar bila bar di bawah) selama tab yang tampil ada di grup: nama grup 14/600 dengan titik warna 10 dp (kapsul radius 20, ketuk → lembar grup), chip ikon situs 40×36 radius 12 (yang tampil bercincin 2 dp warna grup), "+" 44 dp. Warna grup: 6 tint DESIGN.md (`GROUP_COLORS`), diangkat 30% ke putih di tema gelap |
| `SiteSheet` | Satu lembar dari tombol situs (docs/decisions/2026-12-07-omnibox-satu-tombol.md), dua tingkat (revisi pemilik 7 Desember 2026). Ringkasan: domain, baris koneksi dengan chevron, baris "Block ads on this site" dengan kapsul jumlah diblokir (`accent`/`onAccent`) dan `Toggle` 48 dp di balik garis tegak, laporan privasi, Tampilan sederhana pada halaman artikel, izin situs yang disimpan, "Cookies and site data", Site settings. Tingkat kedua: koneksi (penjelasan, kotak sertifikat) dan Ad blocking (angka besar `accent`, rincian iklan/pelacak, Ad blocking settings), masing-masing dengan tombol kembali. `Sheet.swap` memudarkan tingkat dan menggeser tepi panel (180 ms); `Sheet.backTop` membuat Back kembali ke ringkasan dulu. Android `showSiteSheet`; iOS `PageInfoScreen` dalam sheet medium/large, tingkat kedua didorong di navigasinya. Tumbuh dari tepi bar alamat (`Sheet` dengan `anchor`, revisi pemilik 4 Desember 2026): bar di atas → panel turun di bawah bar, sudut bawah radius 20, pegangan di bawah, didorong ke atas untuk menutup; bar di bawah → panel naik di atas bar. Bar tidak diredupkan; ketuk bar menutup panel |
| `Toggle` | Saklar Android, digambar dalam kode (`ui/Toggle.kt`) karena thumb `Switch` bawaan lebih besar dari track-nya. Kapsul 52 × 32 dp. Mati: isi `field`, garis 2 dp `inkMuted`, thumb 16 dp `inkMuted` di kiri. Hidup: isi `accent`, thumb 24 dp `onAccent` di kanan. Bergeser 150 ms dan dicerminkan di RTL. Pembaca layar mendengarnya sebagai switch. iOS tetap memakai `UISwitch`. |
| Menu halaman | `PopupMenu` di atas ⋮ (minggu 17; sebelumnya lembar bawah), baris 48 dp: baris ikon (Back, Forward, Reload/Stop, bintang, Share) lalu daftar: New tab, New incognito tab, Bookmarks, History, Downloads, Recent tabs, garis, Find in page, Add to reading list (tidak di incognito), Simplified view, Download page, Full-page screenshot, Add to Home screen, Print, Desktop site (sakelar), garis, Ad blocking, Settings. Baris halaman mati di halaman tab baru. Menggulir bila lebih tinggi dari ruang layar |
| `PopupMenu` | Minggu 17, `ui/PopupMenu.kt`. Menu yang menempel pada tombol pembukanya: kartu `field` radius 20, elevasi 8 dp dengan bayangan lembut, padding 8 dp atas-bawah, baris 52 dp (ikon 24 dp `ink`, teks 16, baris mati 38%), garis `line` sebagai pemisah. Lebar mengikuti baris terpanjang, min 232 dp; ujung kanan menempel ujung kanan tombol (kiri di RTL), tetap di antara status bar dan nav bar. Overlay di `android.R.id.content` seperti `Sheet`; ketuk di luar atau Back menutup, isi di belakang disembunyikan dari TalkBack. Opsional: baris tombol ikon di atas (`action`), ujung baris seperti sakelar (`end`), tinggi baris (`rowDp`). Dipakai menu ⋮ halaman, tekan lama tombol tab dan menu ⋮ pengalih tab |
| `ContextMenuSheet` | Tekan lama tautan atau gambar (09 §11.3): kepala dengan teks tautan (tebal, 2 baris) dan URL domain-dulu, garis, lalu aksi; tautan dan gambar dipisah garis. Ada sebagai `PageActions.menu` (minggu 15) |
| `FindBar` | Find in page: kapsul kolom 40 dp dengan cincin accent seperti omnibox saat mengedit, hitungan "n/m" (merah saat 0 cocok), tombol naik, turun, tutup 44 dp; menutupi bar |
| `NewTabView` | `BrandMark` 34 dp dan wordmark di atas kolom cari, kolom cari 56 dp di ± 24% tinggi dengan mikrofon bila ada pengenal suara, ubin situs sering 4×2 (`SiteIconView` 56 dp + nama pendek), kartu "This week" sejak hari pertama dengan level blokir, ketuk membuka Ad blocking |
| `SiteIconView` | Favicon tersimpan di atas `field` atau huruf putih di atas tint per domain; radius 0,32 × ukuran. 56 dp di halaman tab baru, 40 dp di daftar. Mesin pencari memakai logonya sendiri (`setMark`, 48 dp di Welcome, 40 dp di lembar pilihan), 54% lebar di atas `field`, warna sama di kedua tema |
| `SettingsList` | Grup (judul 13/600 `accent`), baris (ikon, judul 16/600, keterangan 13, nilai, chevron/sakelar), judul layar 32/600, garis menjorok 56 dp; tanpa kartu (DESIGN.md §5) |
| `BookmarksScreen` | Satu folder per layar, folder dulu, menu ⋮ per baris, `BookmarkEditor` (lembar: nama, alamat, folder, hapus) dipakai juga oleh bintang menu, `FolderPicker` berindentasi. Di root, ubin "Reading list" ("Pages saved for later") membuka `ReadingListScreen` |
| `ReadingListScreen` | Minggu 16. Bagian "Unread" lalu "Read"; baris 64 dp: `SiteIconView` 40 dp dengan titik `accent` 14 dp bercincin `paper` di sudut untuk yang belum dibaca, judul 16 (tebal bila belum dibaca, 2 baris) dan domain 13 `inkMuted`, menu ⋮ (Open in new tab, Open in incognito tab, Mark as read/unread, Delete dengan Undo). Kosong: kacamata + "Pages you save for later show up here" |
| `ReaderScreen` | Minggu 16. Bar 56 dp: tutup, nama situs 16 `inkMuted`, A−, A+. Isi: kolom maks 38em, `paper`/`ink`, teks 18 px tinggi baris 1,55, judul 1,55em, baris situs · penulis `inkMuted`, tautan `accent`, kutipan bergaris `line` |
| `HistoryScreen` | Cari (FTS, debounce 120 ms), kunjungan per hari, × hapus halaman, muat berikutnya menjelang akhir daftar (100 per halaman) |
| `ClearDataScreen` | Rentang waktu + History / Cookies and site data / Cached images and files; dari Settings → Privacy dan dari History |
| `DownloadsScreen` | Baris "X used of Y" 14 `inkMuted`; tab jenis file berupa chip 36 dp (48 dp area sentuh) radius 10: terpilih `accentPill` dengan centang `accent`, lainnya garis `line` dengan ikon jenis; judul hari 15/600 `inkMuted`; baris file ikon jenis dalam lingkaran `field` 40 dp, nama, "ukuran • domain"; gambar dan video selesai sebagai kartu `field` radius 20 dengan thumbnail 16:9 dan tombol putar putih 56 dp untuk video. Halaman offline (`.mht`) dibuka di tab browser |
| `PrivacyReportScreen` | Layar data gaya Settings: domain 20/600 dan ringkasan "Blocked: n · Other sites: n" 13 `inkMuted`; di iOS catatan perkiraan di bawahnya. Bagian Blocked, Other sites contacted, Cookies, Site storage dengan judul 13/600 `accent`; baris situs ikon globe, "n requests" (dan "n tracking"); baris cookie nama, nilai · masa berlaku · flag dalam satu baris redup, tombol hapus ikon tempat sampah 44 dp di kanan dengan label "Delete <nama>"; baris storage dengan jumlah item di kanan. Di shield sheet barisnya ikon sidik jari dan teks "Privacy report" |
| `ViewSourceScreen` | Bar: back, domain di tengah, cari dan menu ⋮. Catatan 13 `inkMuted` di atas ("This is what the site sends…", "Showing the first 2 MB"). Baris monospace 12 dengan gutter nomor rata kanan `inkMuted`; warna: tag `accent`, atribut `alert`, string `inkMuted`, komentar `inkMuted` miring; wrap bawaan, tanpa wrap digeser ke samping. Cari: kolom kapsul `field`, hitungan "n/m" tabular, naik/turun dan tutup; cocok saat ini latar `accent` teks `onAccent`, cocok lain latar `accentPill`. Menu: Wrap lines (centang), Copy all |
| Widget pencarian | Minggu 16. 4×1, kapsul `widget_bg` (terang/gelap dari `values-night`), ikon cari, teks "Search or type a web address" `widget_hint`, mikrofon; ketuk di mana saja di kolom → tab baru |
| `SnackBar` | Kapsul warna terbalik selebar teksnya (maksimal 440 dp teks, dua baris), di tengah, tinggi minimum 48 dp; satu aksi (Undo, Edit, Open) dengan sentuhan 48 dp; 4 detik, muncul dengan fade dan naik 8 dp. 16 dp di atas nav bar dan keyboard, di atas toolbar bawah bila bar di bawah. Di pengalih tab ia mengambil tempat tombol New tab (tombol itu memudar dan tidak bisa diketuk selama snack tampil) dan hilang bersama pengalih, karena di atas halaman ia akan menutupi bar. Android `Snack.show(replaces = …)`, iOS `showSnack` |
| `EmptyState` | Ikon 48 dp `inkMuted`, satu kalimat, satu aksi bila ada |
| Panel pemilih elemen | Setelan ala Via §5.1 (7 Desember 2026), `browser/ElementPicker.kt`. Kartu `paper` radius 20 elevasi 8 dp di bawah layar selama Menu → Block element: sebelum memilih "Tap the part of the page to block" 14; setelah memilih selektor monospace 14 (maks 2 baris) dan "Matches on this page: n" 13 `inkMuted`; tombol teks Smaller dan Larger (ke anak atau induk), Cancel, dan Block sebagai tombol utama. Block menyimpan `situs##selektor` dan snack "Element blocked" dengan Undo |
| `MyFiltersScreen` | Ad blocking → My filters (`adblock/MyFilters.kt`). Catatan di atas ("One rule per line, written as in uBlock Origin and AdGuard…"), editor monospace 14 dengan padding 12 dp, baris "Rules: n" dan Save sebagai tombol utama, baris tidak sah sebagai daftar "Line n is not a rule: …" 13 warna `alert`, tombol teks "How to write rules"; batas 10.000 baris |
| `StatusPage` (iOS `StatusPageView`) | Pengganti halaman yang tidak tampil: gagal dimuat, 404/5xx kosong, sertifikat, tanpa HTTPS, diblokir filter. Ubin 64 dp `field` radius 20 dengan ikon 32 dp, judul 22 tebal (heading), penjelasan 16 `inkMuted`, kode teknis 13 `inkMuted`; teks sekitar 40% dari atas, tombol di bawah: utama `accent` selebar kolom, kedua tombol teks (`alert` bila berisiko). Kolom maksimal 520 dp, bisa digulir, fade 150 ms tanpa Reduce Motion. Isi per jenis: docs/decisions/2026-12-05-halaman-status.md |

## 5. Struktur Settings

Halaman utama Settings hanya berisi baris kelompok (ikon, nama, ringkasan isi, chevron); setiap kelompok punya layarnya sendiri (ADR-19, docs/decisions/2026-12-07-settings-kategori.md), urutan seperti browser utama Android supaya mudah ditemukan. Sakelar hanya tampil setelah fiturnya bekerja (R-26 antislop, ADR-19).

| Kelompok | Isi | Minggu |
|---|---|---|
| (atas) | "Make CTBrowser your default browser" hanya saat belum default | ada |
| Ad blocking | Sakelar, hide empty ad spaces, blocking level, filter lists, My filters (7 Desember 2026) | ada |
| Search engine | Mesin dengan logonya, saran pencarian, penelusuran trending (7 Desember 2026), catatan pintasan mesin (`g`, `ddg`, `b`, `w` + spasi) | ada; pintasan minggu 16 |
| Privacy and security | Clear browsing data, Secure DNS dengan "Only use Secure DNS", HTTPS-first, Do Not Track, lock incognito tabs (minggu 16). Safe Browsing selalu hidup (`WebSettingsCompat.setSafeBrowsingEnabled`, tanpa sakelar); cookie pihak ketiga ada di Site settings | ada |
| Site settings | Per situs dan default: iklan, JavaScript, pop-up, kamera, mikrofon, lokasi, suara, cookie pihak ketiga. Ada: `SiteSettingsScreen` (default "All sites" + "Changed sites" + Reset all), `SiteDetailScreen` (Default/Allow/Block per izin, Reset site) | 14 |
| Appearance | Theme, language, address bar top/bottom, hide the toolbar when scrolling (7 Desember 2026), toolbar button (minggu 16), dark mode for sites (minggu 16) | ada |
| Tabs and browsing | Homepage (halaman tab baru atau URL), reopen tabs on start, tabs kept in memory, desktop site by default | ada; dikelompokkan 7 Desember 2026 |
| Accessibility | Text size, force enable zoom, haptic feedback (7 Desember 2026) | ada (minggu 16) |
| Backup and restore | Cadangkan dan pulihkan lewat satu file berkata sandi (20 Desember 2026; 09 §11.5) | ada |
| Downloads | Downloads (buka layar), Ask before downloading, Large files wait for Wi-Fi | ada |
| Languages | Bahasa app (`en`, `id`) | 14 |
| About CTBrowser | Version, Android System WebView, Rate CTBrowser, Share diagnostics (laporan ditampilkan dulu, lalu Share), Open source licences (per grup: Android, inti Rust, skrip halaman, font dan ikon), Filter list authors (06 §18.1) | ada (minggu 18) |

## 6. Warna toolbar dari halaman

Bila halaman memiliki `<meta name="theme-color">` (dilaporkan lewat `ctMeta`, 03 §10.3), toolbar memakai warna itu bila kontras dengan ikon ≥ 3:1; ikon berganti terang/gelap sesuai luminans. Tidak berlaku di incognito (selalu `incognito`). Transisi warna 200 ms.

## 7. Motion

Durasi dan alasan di DESIGN.md §6. Ringkas untuk implementasi:

| Interaksi | Animasi | Durasi |
|---|---|---|
| Buka/tutup pengalih tab | Zoom: gambar halaman mengecil ke kartu tab aktif (masuk) atau kartu yang diketuk membesar ke halaman (keluar), sudut 12 dp di kartu, layar pengalih memudar; geser biasa bila animasi sistem mati atau API < 26 | 240 ms `easeOutCubic` (PathInterpolator 0.33, 1, 0.68, 1) |
| Tutup tab (usap) | Kartu keluar + grid merapat | 200 ms |
| Omnibox diam ↔ edit | Tombol bar keluar/masuk, field melebar, saran memudar | 200 ms, saran 150 ms |
| Lembar | Naik dari bawah | 200 ms masuk, 150 ms keluar |
| Menu popup | Tumbuh dari tombolnya (skala 0,85 → 1 + pudar, poros di tombol), keluar memudar | 150 ms `easeOutCubic` masuk, 100 ms keluar |
| Bar pilihan pengalih | Naik 16 dp + pudar | 150 ms |
| Tangkapan layar halaman penuh | Kilat putih 85% di atas gambar diam halaman, memudar sekali; di Windows dan Linux elemen sementara di halaman, hilang sebelum gambar pertama | 350 ms |
| Penghitung blokir | Angka berguling | 180 ms, maks 1×/250 ms |
| Progress | Lebar linear | per update |

Semua durasi menjadi 0 bila `Settings.Global.ANIMATOR_DURATION_SCALE` = 0 (`ValueAnimator.areAnimatorsEnabled()`).

## 8. Audio dan haptics

Tanpa audio. Haptic ringan (`View.performHapticFeedback(HapticFeedbackConstants.CLOCK_TICK)`) saat tab ditutup dengan usap dan saat sakelar shield berubah; `LONG_PRESS` saat menu konteks terbuka.

## 9. Copywriting

Bahasa Inggris sumber, bahasa Indonesia dilokalkan manusia (bukan mesin) di MVP. Kunci di `values/strings.xml`. Contoh:

| Kunci | en | id |
|---|---|---|
| `shield_title` | Ads blocked on this page | Iklan diblokir di halaman ini |
| `shield_site_toggle` | Block ads on this site | Blokir iklan di situs ini |
| `incognito_intro` | Pages you view here won't be saved in history. Sites, your network, and downloads can still see what you do. | Halaman di sini tidak disimpan di riwayat. Situs, jaringanmu, dan unduhan tetap bisa melihat aktivitasmu. |
| `filters_updating` | Updating ad block lists… | Memperbarui daftar blokir iklan… |

## 10. Aksesibilitas

- Target sentuh ≥ 48 dp.
- Semua tombol ikon punya `contentDescription` dan tooltip (`View.setTooltipText`, API 26+).
- Teks mengikuti skala font sistem sampai 200% tanpa terpotong (tes screenshot pada 1,0 dan 1,3; pemeriksaan manual pada 2,0).
- Kontras sesuai §2.1.
- TalkBack: omnibox mengumumkan URL lengkap, shield mengumumkan "N ads blocked", baris daftar dibaca sebagai satu item.
- Keyboard fisik: urutan fokus logis, fokus selalu terlihat (cincin `accent`), shortcut di 09 §11.5.

## 11. Skin raster — tidak berlaku

## 12. Arah aset store

Screenshot ponsel dengan bingkai polos: (1) lembar perisai di atas halaman berita demo dengan jumlah terblokir yang sungguhan, (2) perbandingan blokir mati dan aktif di halaman yang sama, (3) pengalih tab, (4) tab samaran, (5) Settings › Ad blocking dengan "Under 3 MB" (terukur). Judul besar di atas tiap screenshot dengan satu kata `accent`; latar `ink` dan `field` bergantian; ponsel terpotong di tepi bawah. Dibuat dan diunggah untuk 13 bahasa pada 6 Desember 2026: docs/marketing/store-shots.md.
