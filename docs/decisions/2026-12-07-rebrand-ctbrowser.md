# 2026-12-07 · Rebrand BI Browser menjadi CTBrowser

Versi 1.1 · 7 Desember 2026 · disetujui pemilik beserta keputusan Claude di §8 ("ya setuju email tetap billiongroup").

## 1. Tujuan

Pemilik membeli domain ctbrowser.com dan mengganti merek aplikasi menjadi **CTBrowser**. Pesannya: "ubah brand total jgn sama seperti BI". Jadi yang berganti bukan hanya nama. Logo, warna, font merek, listing store, dan situs juga ganti. Tidak ada unsur visual BI yang tersisa.

Waktunya tepat karena aplikasi lama `net.billiongroup.bibrowser` sudah dihapus pemilik dari Play Console. CTBrowser masuk sebagai aplikasi baru, jadi tidak ada pengguna, data, atau ulasan yang harus dipindahkan.

**Berhasil kalau:**
- pengguna tidak bisa menemukan sisa "BI" di aplikasi, store, atau situs;
- semua test kedua platform hijau dengan nama baru;
- ukuran APK tetap datar.

## 2. Yang sudah diputuskan pemilik

| Keputusan | Asal |
|---|---|
| Nama tampilan `CTBrowser`, tanpa spasi | 7 Des 2026 |
| Package Android dan bundle id iOS `com.ctbrowser` | 7 Des 2026 |
| Domain ctbrowser.com untuk situs, kebijakan privasi, dan ketentuan | 7 Des 2026 |
| Rename penuh sampai kode: package, kelas, crate, folder iOS. Jawaban "ok" pada pilihan A, rename penuh vs hanya nama tampilan | 7 Des 2026 |
| Brand total, bukan gaya BI | "ubah brand total jgn sama seperti BI" |
| Arah merek **A · Kunci** dari tiga konsep | "A bagus" |
| Aplikasi lama tidak dipindahkan; CTBrowser disubmit sebagai aplikasi baru | "sudah saya hapus app di play console" |

## 3. Pendekatan

**Rename.**
- **Dipilih: rename penuh.** Package, nama kelas, crate Rust, dan folder iOS ikut ganti. Kode, log, dan nama file tidak lagi menyebut BI.
- **Ditolak: hanya nama tampilan dan id aplikasi.** Lebih cepat, tapi `net.billiongroup` tetap ada di stack trace, laporan crash pengguna, dan nama library. Sisa ini akan terus muncul.

**Arah merek.** Tiga konsep ditunjukkan ke pemilik sebagai lembar pratinjau (ikon, wordmark, palet, mock omnibox):
- **A · Kunci** (dipilih): C navy memeluk lubang kunci saffron. Pesannya privasi.
- **B · Potong:** "ct" hitam terbelah satu garis di atas kuning. Paling mencolok di store, tapi kuning tidak bisa dipakai sebagai warna teks.
- **C · Tab Bersih:** siluet tab browser di atas biru kobalt. Biru sudah banyak dipakai browser lain.

## 4. Identitas baru

### 4.1 Ikon aplikasi

Grid ikon adaptif 108 unit:
- **Latar** putih `#FFFFFF`.
- **Huruf C** navy `#0F1A2B`: cincin berpusat di (54, 54), jari-jari luar 27 dan dalam 15. Bukaan menghadap kanan, ±34° dari sumbu horizontal.
- **Lubang kunci** saffron `#F5B301` di dalam C:
  - kepala berupa lingkaran r 6,2 di (54, 50);
  - kaki berupa trapesium dari y 52 (setengah lebar 3,2) sampai y 65 (setengah lebar 5).
- **Ukuran:** C bergaris tengah 54 unit, masih di dalam safe zone 66 unit.

Ikon ini sengaja terang. BI memakai huruf putih di atas latar gelap dengan satu titik aksen, dan pola itu tidak dipakai lagi.

**Varian:**
- **Android:** layer foreground dan background (vector drawable), layer `monochrome` untuk themed icon Android 13 (C dan lubang kunci sebagai satu siluet), PNG mipmap untuk Android 7, dan ikon Play 512 px.
- **iOS:**
  - terang: seperti di atas;
  - gelap: latar navy `#0F1A2B`, C putih, lubang kunci saffron;
  - tinted: abu-abu, sesuai ketentuan iOS 18.
  - Mark widget pencarian 120 px ikut diganti.
- **Sumber:** `tool/make_icons.py` ditulis ulang untuk bentuk ini. Bentuknya mengikuti `mark_keyhole` di skrip pratinjau yang disetujui.

Lubang kunci saffron di atas putih hanya berkontras 1,85:1. Logo dikecualikan dari aturan kontras WCAG, tapi bentuknya tetap diperiksa pada ukuran 48 px di launcher. Kalau tidak terbaca, saffron untuk ikon boleh digelapkan sedikit tanpa mengubah token aplikasi.

### 4.2 Wordmark dan font merek

- **Wordmark:** `CTBrowser` dalam **Space Grotesk Bold** (OFL), berwarna `ink`.
- **Di aplikasi:** wordmark tampil di Welcome dan About sebagai vector drawable (Android) dan aset vektor (iOS). Bentuknya path hasil konversi glyph, jadi file font tidak ikut dibundel. Konversinya memakai `tool/make_wordmark.py` dengan fontTools 4.69.1 (MIT, terawat, tanpa advisory, dicek 7 Des 2026). fontTools hanya dipakai di venv tool dan tidak masuk aplikasi. Wordmark Welcome menggantikan label teks "BI Browser" di `WelcomeScreen.kt:56`.
- **Di luar aplikasi:** Space Grotesk dipakai untuk grafis store dan situs ctbrowser.com.
- **Font teks aplikasi tetap Atkinson Hyperlegible Next** (keputusan Claude, §8). Atkinson dipilih karena fungsinya, bukan karena merek: `l`/`I`/`1` dan `O`/`0` tetap berbeda di URL, dan itu perlindungan anti-phishing (DESIGN.md §2 dan §4). Space Grotesk tidak membedakan `l` dan `I` sejelas itu.

### 4.3 Warna

Token `ledger` adalah nama dari merek lama, jadi diganti nama.

| Lama | Baru |
|---|---|
| `ledger` | `accent` |
| `onLedger` | `onAccent` |
| `ledgerPill` | `accentPill` |

Perubahan ini berlaku di `Palette` Android, `Theme` iOS, dan dokumen. Nilai semua token netral ikut bergeser ke abu kebiruan supaya serasi dengan navy.

| Token | Terang | Gelap |
|---|---|---|
| `paper` | `#F4F5F7` | `#0E141D` |
| `ink` | `#0F1A2B` | `#E7EAEF` |
| `inkMuted` | `#5B6472` | `#9AA3B0` |
| `line` | `#DADDE3` | `#252D38` |
| `field` | `#E6E9EE` | `#1A212C` |
| `accent` | `#0F1A2B` navy | `#F5B301` saffron |
| `onAccent` | `#F5B301` saffron | `#0F1A2B` navy |
| `accentPill` | `accent` 10 % di atas `field` | sama |
| `alert` | `#B3261E` (tetap) | `#F2B8B5` (tetap) |
| `disabled` | `#AEB4BC` | `#5A6370` |
| `editField` | `#FFFFFF` | `#1A212C` |

**Kontras terukur (WCAG):**

| Pasangan | Terang | Gelap |
|---|---|---|
| `ink` / `paper` | 16,0 | 15,3 |
| `inkMuted` / `paper` | 5,5 | 7,3 |
| `inkMuted` / `field` | 4,9 | 6,3 |
| `accent` / `paper` | 16,0 | 10,0 |
| `onAccent` / `accent` | 9,4 | 9,4 |
| `alert` / `paper` | 6,0 | 10,8 |

**Peran warna:**
- **Tema terang:** pasangan navy dan saffron. Bidang terisi berwarna navy dengan isi saffron: tombol utama, badge jumlah blokir, track toggle yang hidup, dan chip terpilih. Garis progress berwarna navy.
- **Tema gelap:** pasangannya dibalik. Bidang saffron, isinya navy.
- **Angka besar diblokir** di lembar situs memakai `accent`.

**Tab samaran** tetap gelap netral seperti sekarang (`#2B2D31`). Warna ini membedakan mode, bukan bagian merek.

**Akibat yang disengaja:** di tema terang, tombol teks seperti "Ad blocking settings" menjadi navy tebal. Warnanya hampir sama dengan teks utama, jadi dikenali sebagai tombol dari posisi dan ripple-nya.

### 4.4 Yang tidak berubah

- tata letak dan fitur;
- gerak;
- ikon Material Symbols;
- motif URL domain-dulu;
- bentuk `Toggle` dan `SiteButton` (hanya warnanya yang ikut token).

## 5. Rename teknis

**Android:**
- `applicationId` dan `namespace` menjadi `com.ctbrowser`. Varian dev memakai `com.ctbrowser.dev` (suffix `.dev` tetap).
- Folder kode `net/billiongroup/bibrowser` pindah ke `com/ctbrowser` di main, test, dan androidTest.
- Kelas `BiCore` menjadi `CtCore`, `BiApp` menjadi `CtApp`, dan `BiError` menjadi `CtError`.
- Label manifest berubah dari `BI Browser` / `BI Dev` menjadi `CTBrowser` / `CT Dev`.
- `versionName` menjadi `1.0.0`, karena ini aplikasi baru. `versionCode` tetap dihitung dari `versionName`.
- Versi iOS (`MARKETING_VERSION`) juga dimulai dari `1.0.0`.

**Rust:**
- Crate `bi_core` menjadi `ct_core`, termasuk `System.loadLibrary`, nama xcframework, dan modul Swift `BiCore` yang menjadi `CtCore`.
- Nama fungsi JNI di `rust/src/platform/android/hot.rs` menjadi `Java_com_ctbrowser_core_CtCore_*`.
- Judul daftar di `rust/assets/exceptions.txt` dan `starter.txt` menjadi "CTBrowser …".

**iOS:**
- Proyek, target, dan folder `BIBrowser*` menjadi `CTBrowser*`: app, Tests, UITests, Widget.
- Bundle id menjadi `com.ctbrowser.dev`, ditambah `.widget`, `.tests`, dan `.uitests`.
- `CFBundleDisplayName` menjadi `CTBrowser`.
- URL scheme `bibrowser://` menjadi `ctbrowser://`.
- Nama internal ikut ganti: subsystem Logger, prefix quick action, identifier `UIMenu`, dan suite UserDefaults test.

**Teks:**
- Semua string "BI Browser" di 13 bahasa menjadi "CTBrowser". Nama key string ikut diganti, misalnya `rate_bi_browser` menjadi `rate_ctbrowser`.
- File iOS dibuat ulang dengan `tool/make_ios_strings.py`.

**User agent:** `CTBrowser/<versi> (+https://ctbrowser.com)`, menggantikan `BIBrowser/<versi> (+https://browser.billiongroup.net)` di `BiApp.kt:55`. Kalau iOS mengirim UA buatan sendiri, nilainya disamakan.

**Tools:** semua yang menyebut nama atau path lama ikut diganti: `tool/*.py`, `check.sh`, `build_apple.sh`, `tool/bench`, dan `tool/play.py` (package name).

## 6. Situs, store, dan dukungan

**Situs.**
- Kebijakan privasi dan ketentuan pindah ke `https://ctbrowser.com/privacy` dan `/terms`, ditambah `/id/privacy` dan `/id/terms`.
- Diganti 7 Desember 2026 oleh docs/decisions/2026-12-07-situs-ctbrowser.md: situs Next.js di `web/ctbrowser` (landing, kebijakan privasi, ketentuan), Worker aset statis `ctbrowser-site` dengan custom domain ctbrowser.com yang dipasang dari wrangler, jadi aksi pemilik di dashboard tidak perlu lagi. `tool/make_site.py` dihapus.
- Teks dokumen di `docs/marketing` ikut memakai nama baru.
- Deploy live hanya atas kata pemilik (diberikan 7 Desember 2026: "buatkan dan publish").

**Store.**
- Teks listing di 13 bahasa memakai nama baru dan lolos `tool/check_listing.py`.
- Screenshot dibuat ulang lewat `StoreShotsTest` dan `tool/make_store_shots.py` dengan palet baru.
- Feature graphic dibuat ulang dengan wordmark Space Grotesk.
- Ikon Play 512 px berasal dari §4.1.
- Upload hanya atas kata pemilik.

**Email dukungan** tetap `support@billiongroup.net` (pilihan pemilik), di listing dan `tool/check_listing.py`.

## 7. Data, perangkat, dan batasan

- **Tidak ada migrasi data,** karena belum ada pengguna CTBrowser.
- **Redmi pemilik:** `com.ctbrowser.dev` akan terpasang di samping `net.billiongroup.bibrowser.dev` yang lama. Data aplikasi lama tidak pindah otomatis. Bookmark bisa dibawa lewat Export bookmarks di aplikasi lama, lalu Import bookmarks di aplikasi baru. Aplikasi lama tidak dicopot tanpa izin pemilik.
- **Kunci upload Android** yang sama dipakai untuk aplikasi Play baru. Tidak ada kunci baru.
- **Ukuran:** ikon dan wordmark berupa vector, tanpa font baru di aplikasi. Selisih APK dilaporkan dan diharapkan kurang dari +5 KB.
- **Dokumen hidup diperbarui:** 00 sampai 11, `DESIGN.md`, dan `README.md`. `DESIGN.md` §1, §3, §4, dan §7 ditulis ulang untuk merek baru. Dokumen di `docs/decisions` dan `docs/superpowers` adalah catatan sejarah dan tidak diubah.

## 8. Keputusan Claude yang perlu dicek pemilik

1. **Font teks aplikasi tetap Atkinson** demi URL yang tidak bisa dipalsukan. Space Grotesk hanya untuk logo, wordmark, store, dan situs.
2. **Ikon terang** (latar putih), bukan gelap, supaya polanya tidak sama dengan ikon BI.
3. **Pembagian warna:** di tema terang, navy menjadi warna aksi dan saffron mengisi di atas navy. Di tema gelap, kebalikannya. Saffron tidak pernah dipakai sebagai warna teks di atas latar terang, karena kontrasnya hanya 1,85:1 terhadap putih.
4. **Token `ledger` diganti nama** menjadi `accent` di kode dan dokumen.
5. **`versionName` dimulai dari 1.0.0.**
6. **Pengaman sisa nama lama:** `tool/check_brand.py` dijalankan oleh `check.sh`. Skrip ini gagal kalau "BI Browser", "BIBrowser", "billiongroup", atau "bibrowser" masih ada di luar `docs/decisions`, `docs/superpowers`, dan daftar pengecualian yang ditulis di skrip. Daftar itu memuat email dukungan `support@billiongroup.net` dan nama AVD `bibrowser-test`.

## 9. Jawaban pemilik

1. Email dukungan tetap `support@billiongroup.net` ("email tetap billiongroup").

## 10. Yang diserahkan ke builder

- **Urutan pengerjaan:**
  1. Rust dan JNI;
  2. Android;
  3. iOS;
  4. teks;
  5. warna;
  6. ikon dan wordmark;
  7. situs dan UA;
  8. dokumen;
  9. screenshot store;
  10. pengaman sisa nama.

  Setiap langkah diakhiri test yang hijau.
- **Test baru:**
  - label aplikasi prod adalah `CTBrowser`;
  - UA diawali `CTBrowser/`;
  - nilai token `accent` dan `onAccent` di kedua tema;
  - `tool/check_brand.py` bersih.
- **Ikon:** diperiksa visual pada 48 px dan 192 px, di launcher terang dan gelap.
- **Test instrumen Android** hanya dijalankan di emulator `bibrowser-test`; nama AVD tidak diganti. Test iOS hanya di simulator.
