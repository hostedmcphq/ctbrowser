# Screenshot dan grafis toko: Play, App Store dan Mac App Store

Versi 1.2 · 14 Desember 2026 · bagian Mac App Store. Versi 1.1 · 7 Desember 2026 · merek CTBrowser: ikon lubang kunci, wordmark, judul Space Grotesk, palet A · Kunci (docs/decisions/2026-12-07-rebrand-ctbrowser.md §6); tangkapan layar ulang menunggu Redmi. Versi 1.0 (6 Desember 2026) dibuat untuk 13 bahasa listing (pemilik: "buatkan screenshoot yang modern seperti app besar dan unik")

Arah dari 10 §12 dan 11 §4: gambar dari app sungguhan, bukan gambar generatif, tanpa merek situs pihak ketiga, angka yang benar-benar terukur. Yang diputuskan di sini adalah keputusan Claude; pemilik menyerahkan gayanya.

## Isi lima screenshot

| # | Layar app | Judul (en) | Latar |
|---|---|---|---|
| 1 | Lembar perisai di atas halaman berita demo: jumlah yang diblokir di halaman itu (10: 9 iklan dan lainnya, 1 pelacak) | Ads and trackers, *gone* | navy `#0F1A2B` |
| 2 | Halaman yang sama berdampingan: blokir dimatikan untuk situs itu (iklan banner, iklan 300×250, iklan lengket di bawah) dan blokir aktif | The same page, *without the clutter* | `field` terang |
| 3 | Pengalih tab dengan empat artikel dan gambarnya | All your tabs, *at a glance* | navy `#0F1A2B` |
| 4 | Tab samaran baru | Incognito that *leaves nothing behind* | `field` terang |
| 5 | Settings › Ad blocking: jumlah minggu ini, Standard/Maximum, daftar filter | Standard or Maximum, *your choice* | navy `#0F1A2B` |

Feature graphic 1024×500: ikon, wordmark, kalimat sambutan app ("Pages without ads, from the first one"), dan "Under 3 MB · No account". Semua teks per bahasa ada di `docs/marketing/store-shots.json`. Kata yang diapit `*` berwarna `accent`: saffron di latar navy; di latar terang `accent` sama dengan warna teks, jadi katanya diberi garis bawah saffron.

Klaim: "under 3 MB" adalah ukuran unduhan (2,64 MB terukur di Play, 09 §8.4; perkiraan APK arm64 2853 KB pada 6 Desember 2026); "no account" dan "no analytics" dari 07 §6. Angka blokir di gambar adalah hitungan app sungguhan di halaman demo.

## Tampilan

- Kanvas 1080×1920. Play menolak sisi panjang lebih dari dua kali sisi pendek, jadi tangkapan 1080×2400 (11 §4) masuk ke dalam bingkai, bukan dipakai mentah.
- Pojok kiri atas: ikon dan wordmark CTBrowser (SVG dari `tool/make_wordmark.py`, warna teks slide).
- Latar gelap dan terang bergantian supaya deretan di Play punya irama; ponsel tampil sebagai bingkai polos dan terpotong di tepi bawah supaya layar tetap besar; perbandingan di #2 memakai dua ponsel dengan label "Blocking off" dan "Blocking on".
- Space Grotesk Bold (font merek, §4.2 rebrand) untuk judul, Atkinson Hyperlegible Next untuk teks lain; huruf yang tidak ada di keduanya memakai font sistem (Hiragino, Apple SD Gothic Neo, Kohinoor Devanagari, Geeza Pro). Judul paling banyak dua baris, mengecil bila perlu. Bahasa Arab dicerminkan.
- JPEG kualitas 92, tanpa alpha (Play menolak PNG dengan alpha).

## Cara membuat ulang

1. Halaman demo: situs berita karangan "Riverside Daily" di `https://riverside-daily.pages.dev` (sumber `web/demo/`, proyek Cloudflare Pages `riverside-daily`, `noindex`). Iklan dan pelacaknya palsu dan disajikan dari situs itu sendiri, di alamat yang memang diblokir aturan EasyList dan EasyPrivacy sungguhan (`/ads728x90.`, `-300x250-`, `/adsbanner-`, `/ads.bundle.js`, `/beacon.js`, `/gtag.js`, `/pixel.gif?`, `/stats.gif?`, `/tracker.gif?`, `/track.gif?data=`, `/stats.php?*http`). Kaki halamannya menyebut bahwa situs dan iklannya karangan.
2. Redmi Note 17 Pro (emulator tidak dipakai lagi sejak 7 Desember 2026; beri tahu pemilik sebelum memasang dan menjalankan tes di ponselnya), tema terang, status bar mode demo bila ROM mendukung (jam 10.00, baterai penuh, tanpa notifikasi):
   `adb shell settings put global sysui_demo_allowed 1` lalu `adb shell am broadcast -a com.android.systemui.demo -e command enter` (dan `clock -e hhmm 1000`, `battery -e level 100 -e plugged false`, `network -e wifi show -e level 4 -e fully true`, `network -e mobile hide`, `notifications -e visible false`).
3. Tangkapan: `./gradlew :app:installDevDebug :app:installDevDebugAndroidTest`, lalu
   `adb shell am instrument -w -e class com.ctbrowser.StoreShotsTest -e storeShots all com.ctbrowser.dev.test/androidx.test.runner.AndroidJUnitRunner`
   dan `adb pull /sdcard/Android/data/com.ctbrowser.dev/files/shots/. <raw>`. Tes ini dilewati di suite biasa (butuh jaringan) dan memakai build dev, yang tampilannya sama dengan prod. Untuk layar samaran, tes mencabut `FLAG_SECURE` sebentar.
4. Susun: `python3 -I tool/make_store_shots.py <raw> --brand-font <SpaceGrotesk[wght].ttf>` (font dari google/fonts, OFL, tidak di-commit) menulis `web/store/<locale>/1.jpg` sampai `5.jpg` dan `feature.jpg` (di-ignore git).
5. Unggah (atas kata pemilik): `python3 -I tool/play.py images web/store --with-listing --commit` mengganti screenshot dan feature graphic tiap bahasa dan mengirim judul serta deskripsinya dalam satu edit.

## iOS: App Store (7 Desember 2026)

Lima slide dengan judul yang sama, dari layar app iOS sungguhan. Pemilik meminta "buat screenshoot, header search dll seperti bishare" dan "kita buat locale jg di ios" (docs/decisions/2026-12-07-ios-rilis.md §4).

- **Ukuran**: 6.9" 1290×2796 (`APP_IPHONE_67`) dan 6.1" 1206×2622 (`APP_IPHONE_61`), seperti BIShare. App ini hanya untuk iPhone (`TARGETED_DEVICE_FAMILY` 1), jadi tanpa iPad. Kanvas iPhone lebih tinggi dari Play. Satu ponsel lebih lebar (860 px pada lebar 1080) dan tetap terpotong di tepi bawah. Sepasang ponsel diletakkan di tengah ruang di bawah judul. Sudut layar lebih bulat (13,5% lebar).
- **Aset kreatif**, mengikuti pola BIShare (`store/screens/creative.py`):
  - gambar hasil pencarian 3:2, 3840×2560
  - header halaman produk 21:9, 3840×1646

  Keduanya memakai latar navy, ikon, wordmark, kalimat sambutan app, klaim pendek, dan perbandingan "Blokir mati / Blokir aktif". Tanpa alamat situs, sesuai saran Apple untuk aset kreatif.
- **Klaim**: tanpa angka ukuran, karena ukuran unduhan App Store belum terukur. Kalimat ukuran di slide 5 dan klaim aset kreatif diganti teks `ios.sub5` dan `ios.badge` di `store-shots.json` ("No account. No analytics."). `ios.asc` adalah locale App Store.

### Cara membuat ulang (iOS)

1. `tool/ios_store_shots.sh <raw> [bahasa …]`. Skrip ini:
   - memakai simulator khusus "CTBrowser Shots" (iPhone 18 Pro Max, iOS 27.2), dibuat sekali bila belum ada;
   - tidak memakai simulator bersama, karena app lain di sana (BIShare) sempat menutupi layar dengan dialog izinnya;
   - mengatur region simulator ke en_US, supaya jam status bar 9:41 di semua bahasa;
   - mengatur status bar: Wi-Fi penuh, baterai penuh tanpa mengisi.
2. Skrip menjalankan `StoreShotsTests` sekali per bahasa (`xcodebuild test-without-building -testLanguage`). Tes ini:
   - memasang `BrowserViewController` asli di jendela;
   - mengunduh daftar filter asli di core baru, lalu menunggu daftar itu terkompilasi ke WebKit;
   - menyusun keadaan setiap layar.

   Untuk setiap gambar, tes menulis `<nama>.ready`. Skrip mengambil gambar dengan `simctl io screenshot`, jadi status bar adalah milik simulator sendiri. Tes ini dilewati di suite biasa: ia berjalan hanya bila `TEST_RUNNER_CT_STORE_SHOTS` diisi.
3. `python3 -I tool/make_store_shots.py <raw> --ios --brand-font <SpaceGrotesk[wght].ttf>` menulis file berikut (di-ignore git):
   - `web/store/ios/<locale App Store>/ios_phone/1.jpg` … `5.jpg`
   - `ios_phone_61/…`
   - `creative/search.jpg` dan `creative/header.jpg`

## Mac: Mac App Store (14 Desember 2026)

Lima slide dengan judul dan teks yang sama dengan iOS (termasuk `ios.sub5`, karena ukuran unduhan Mac App Store belum terukur), dari app desktop sungguhan. Desain dan keputusannya ada di docs/superpowers/specs/2026-12-14-desktop-mas-design.md.

- **Ukuran**: 2880×1800 (16:10, `APP_DESKTOP`), satu set per locale App Store; en-GB memakai set en-US.
- **Isi**:
  1. Panel situs di atas halaman berita demo, dengan jumlah yang diblokir.
  2. Halaman yang sama dengan blokir dimatikan untuk situs itu, lalu dinyalakan lagi: dua jendela berdampingan dengan label "Blokir mati" dan "Blokir aktif".
  3. Empat tab artikel dengan panel cari tab terbuka.
  4. Tab samaran baru. Di desktop tab samaran tinggal di jendela yang sama; halamannya menjelaskan apa yang tidak disimpan.
  5. Settings › Ad blocking.
- **Tampilan**: jendela app digambar ulang dari bagian-bagiannya (chrome, halaman, overlay) di kanvas 1440×900 CSS px yang digambar 2×. Jendela berlebar 1080 px, sudutnya bulat, dengan bayangan, dan terpotong di tepi bawah seperti ponsel. Tombol jendela merah-kuning-hijau digambar di posisi aslinya. Judul di tengah atas, dan latar gelap/terang bergantian seperti di Play dan iOS.
- **Tanpa layar pemilik**: jendela app tersembunyi (tidak tampil di layar, tanpa ikon Dock). Gambar diambil dari WebKit sendiri (`takeSnapshotWithConfiguration`), bukan tangkapan layar. Percobaan 14 Desember: webview di jendela tersembunyi memberi gambar 2× yang tidak kosong, jadi tidak perlu menaruh jendela di luar layar.

### Cara membuat ulang (Mac)

1. `tool/mac_store_shots.sh <raw> [bahasa …]` menjalankan mode e2e `shots` sekali per bahasa (`CT_DESKTOP_LOCALE`), masing-masing di folder data baru. Mode ini:
   - mengunduh daftar filter asli;
   - mengubah ukuran jendela ke 1440×900 dan memakai tema terang;
   - membuka `https://riverside-daily.pages.dev` dan menyusun keadaan tiap adegan.

   Hasilnya: per adegan, satu PNG per webview dan `frames.json` (letak tiap webview di jendela). Butuh jaringan.
2. `python3 -I tool/make_store_shots.py <raw> --mac --brand-font <SpaceGrotesk[wght].ttf>` menulis `web/store/mac/<locale App Store>/1.jpg` … `5.jpg` (di-ignore git).
3. Unggah (atas kata pemilik, setelah iOS 2.1 dijawab): `python3 -I tool/asc.py listing --platform mac --screenshots web/store/mac --commit`. Tanpa `--commit` hanya dry run.

## Temuan saat membuat

Di tab samaran, garis di belakang status bar tetap berwarna `paper` terang sementara ikonnya putih; sekarang garis itu mengikuti warna bar (`BrowserActivity.render`, tes `IncognitoTest.theStatusBarStripTakesTheIncognitoBarColour`).
