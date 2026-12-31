# Listing App Store · CTBrowser

Versi 1.1 · 31 Desember 2026 · butir hemat data di 14 locale, iPhone dan Mac (§1), belum diunggah. Versi 1.0 (7 Desember 2026): dibuat atas permintaan pemilik ("skrg prepare di ios", "buat screenshoot, header search dll seperti bishare", "kita buat locale jg di ios", "pastikan listingan aso nya kuat"). Record app dibuat pemilik di App Store Connect pada 7 Desember 2026 (Apple ID `6844143599`, nama sementara "ctbrowser adblocker"). Belum diunggah: unggahan ke toko hanya atas kata pemilik.

14 locale: 13 bahasa listing Play ditambah `en-GB` (§2). Teks `es-419` memakai locale App Store `es-MX`, dan `ar` memakai `ar-SA`.

Teks setiap bahasa ada di `docs/marketing/app-store/<locale>/` dengan susunan metadata fastlane `deliver`: `name.txt`, `subtitle.txt`, `keywords.txt`, `promotional_text.txt`, `description.txt`, `privacy_url.txt`, `support_url.txt`, `marketing_url.txt`. Batas Apple: nama 30 karakter, subjudul 30, kata kunci 100, teks promosi 170, deskripsi 4 000. Diperiksa oleh `tool/check_listing.py` (bagian `docs` di `tool/check.sh`). Screenshot dan aset kreatif: `docs/marketing/store-shots.md` §iOS.

## 1. Asal teks dan bedanya dengan Play

Deskripsi diturunkan dari deskripsi Play bahasa yang sama (`docs/marketing/play/<locale>/full_description.txt`, play-listing.md §1 untuk dasar setiap klaim). Susunannya sama: tiga paragraf, tiga bagian, baris kontak. Yang diubah karena tidak berlaku atau belum terukur di iOS:

| Play (Android) | App Store (iOS) | Dasar |
|---|---|---|
| "for Android", "on Android" | "for iPhone", "on iPhone" | |
| Ukuran "about 3 MB"; halaman digambar Android System WebView yang diperbarui lewat Google Play | Halaman digambar WebKit, mesin bawaan iOS; tanpa angka ukuran | Ukuran unduhan App Store belum terukur (IPA 4,06 MB, 7 Desember 2026; App Store mengenkripsi biner, jadi unduhannya bisa lebih besar). Angka ditulis setelah build pertama diproses |
| Maximum "on phones with more memory" | Standard atau Maximum, tanpa syarat memori | Di iOS kedua level bisa dipilih di semua perangkat (`AdblockScreen`) |
| "Removes tracking parameters such as fbclid" | Dihapus | `removeparam` hanya ada di jalur Android (`rust/src/platform/android/hot.rs`); content rule list WebKit tidak bisa menulis ulang alamat |
| Kunci incognito dengan sidik jari, wajah, atau kunci layar | Face ID, Touch ID, atau kode sandi | `NSFaceIDUsageDescription`, tes `IncognitoLockTests` |
| "dark mode for sites" | Dihapus | Belum ada di iOS |
| Hemat data "from 68 MB to 2 MB" | "from 72 MB to 3 MB"; di teks Mac "from 45 MB to 3 MB", "click" bukan "tap" | Terukur per platform 19 Desember 2026: iOS 72,4 → 2,6 MB (simulator), macOS 44,7 → 2,8 MB (docs/superpowers/specs/2026-12-19-data-saver-design.md) |
| "add a site to your Home screen" | Dihapus | Belum ada di iOS |

`tool/check_listing.py` menolak kata "Android", "Google Play", "WebView", dan "fbclid" di semua teks App Store. Jumlah butir setiap bahasa harus sama dengan en-US (17 untuk iPhone, 16 untuk Mac).

## 2. Nama, subjudul, kata kunci

Nama sama dengan judul Play ("<frasa pencarian>: CTBrowser", play-listing.md §2). Subjudul dan kata kunci berasal dari riset Semrush khusus iOS, 7 Desember 2026: `docs/marketing/research/2026-12-07/ios_keywords.csv`. Pemilik meminta "pastikan listingan aso nya kuat" dan "gunakan semrush". Volume adalah pencarian Google bulanan, dipakai sebagai proksi karena Semrush tidak punya data pencarian App Store.

Ada tiga temuan:

- **Mode samaran adalah frasa terbesar di hampir semua pasar.** Frasa ini jauh lebih besar daripada frasa "iPhone" maupun "ad blocker". Contohnya:
  - ja シークレットモード 90 500
  - ko 시크릿 모드 40 500
  - fr navigation privée 40 500
  - tr gizli sekme 27 100
  - de inkognito modus 18 100
  - ru режим инкогнито 12 100
  - vi tab ẩn danh 8 100
  - sa متصفح خفي 8 100

  Fitur ini ada di app, jadi frasanya masuk subjudul. Subjudul punya bobot lebih tinggi daripada kata kunci.
- **Frasa iPhone hanya besar di pasar tertentu.** Di US: "ad blocker for iphone" 8 100 dan "how to block ads on iphone" 1 300; di JP: 広告ブロック iphone 5 400. Di pasar lain kecil (≤ 1 000). Kata "iPhone" tidak dipakai di kata kunci karena app ini memang hanya untuk iPhone. Kata pembentuk frasanya (ad, blocker, block, ads) sudah ada di nama atau kata kunci.
- **App Store menggabungkan kata dalam satu locale.** Kata dari nama, subjudul, dan kata kunci digabung, tetapi tidak antar-locale. Karena itu kata kunci diisi kata tunggal yang membentuk frasa riset bersama nama dan subjudul, tanpa mengulang kata yang sudah ada.

| Locale | Subjudul | Frasa riset di subjudul (volume) |
|---|---|---|
| `en-US` | Private browser, popup blocker | private browsing 12 100, popup blocker 8 100 |
| `en-GB` | Incognito mode, block pop-ups | incognito browser 6 600, block pop up ads 720 |
| `id` | Blokir iklan, mode samaran | mode samaran 2 900, blokir iklan 1 600 |
| `es-MX` | Navegador incógnito y privado | navegador privado 1 600, navegador incognito 1 300 |
| `pt-BR` | Navegador anônimo e privado | navegador anônimo 4 400, navegador privado 1 900 |
| `de-DE` | Inkognito Browser ohne Werbung | inkognito modus 18 100, browser ohne werbung 260 |
| `fr-FR` | Navigation privée, sans pub | navigation privée 40 500, navigateur sans pub 260 |
| `ru` | Режим инкогнито без рекламы | режим инкогнито 12 100, браузер без рекламы 390 |
| `tr` | Gizli mod, reklamsız tarayıcı | gizli sekme 27 100, gizli mod 6 600, reklamsız tarayıcı 170 |
| `ja` | 広告なし・シークレットモード | シークレットモード 90 500, 広告なし ブラウザ 1 000 |
| `ko` | 시크릿 모드, 팝업 차단 | 시크릿 모드 40 500, 팝업 차단 2 400 |
| `hi` | Private browser, popup blocker | private browser 33 100 (in), popup blocker 8 100 (in) |
| `vi` | Tab ẩn danh, trình duyệt nhẹ | tab ẩn danh 8 100, trình duyệt ẩn danh 260 |
| `ar-SA` | متصفح خفي بدون إعلانات | متصفح خفي 8 100, متصفح بدون اعلانات 210 |

**Locale tambahan `en-GB`.** Menurut uji AppTweak (2022, uji dengan kata palsu; Apple tidak menulisnya di dokumentasi), toko Inggris dan banyak toko lain juga mengindeks en-GB di samping bahasanya sendiri. Jadi en-GB memakai nama dan deskripsi en-US dengan subjudul dan kata kunci yang berbeda, dan kata kunci keduanya tidak saling mengulang. Screenshot en-GB memakai set en-US.

**Aturan kata kunci.** Tanpa nama app atau merek lain (App Review Guidelines 2.3.7: tanpa Safari, Google, Bing, DuckDuckGo, "adblock", dan "iPhone"), tanpa spasi di sekitar koma, tanpa kata yang sudah ada di nama atau subjudul. Semua aturan ini diperiksa `tool/check_listing.py`. Ejaan tanpa hamzah (اعلانات) dan tanpa aksen (incognito, anonimo) ikut dipakai, karena pencarian sering diketik begitu.

Deskripsi tidak diindeks untuk pencarian di App Store. Ia ditulis untuk orang yang membaca halaman produk.

## 3. Isian lain di App Store Connect

- **Record app**: dibuat pemilik pada 7 Desember 2026 (Apple ID `6844143599`, bundle ID `com.ctbrowser`). API App Store Connect tidak bisa membuat app. Nama sementaranya diganti nama listing saat teks diunggah.
- **Kategori**: Utilities (utama), Productivity (kedua). App Store tidak punya kategori Communication seperti Play; pilihan ini keputusan Claude dan bisa diganti pemilik di App Store Connect.
- **Privasi app**: "Data Not Collected". Kode negara untuk trending tidak disimpan server (07 §6), dan app tanpa analitik maupun SDK pihak ketiga. Manifest privasi: `apps/ios/CTBrowser/PrivacyInfo.xcprivacy`.
- **Enkripsi ekspor**: hanya enkripsi bawaan iOS, `ITSAppUsesNonExemptEncryption = NO` di Info.plist.
- **Rating usia**: di kuesioner, "Unrestricted Web Access" dijawab Ya karena app ini browser. Angka rating ditentukan App Store dari jawaban itu.
- **Browser default**: entitlement `com.apple.developer.web-browser` belum diminta. Permintaannya lewat formulir Apple setelah app terbit.
- **URL**: privasi `https://ctbrowser.com/privacy`, dukungan dan pemasaran `https://ctbrowser.com`, email dukungan support@billiongroup.net (di deskripsi).

Terjemahan dibuat tanpa penutur asli, sama dengan Play. Sebelum unggah, setiap bahasa selain en dan id dibaca penutur asli.
