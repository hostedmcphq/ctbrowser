# 2026-12-05 · Minggu 25–26 bagian B: fitur halaman iOS, desain

Versi 1.1 · 5 Desember 2026 · bagian B selesai di simulator (§7); versi 1.0 — disetujui pemilik ("ok setuju"); rencana `docs/superpowers/plans/2026-12-05-ios-page-features.md`. Pendekatan Secure DNS dipilih pemilik ("ok 1"); pilihan lain di §2 adalah usulan saya. Urutan bagian A → B → C disetujui ("setuju"); bagian A selesai (`2026-12-05-minggu25-26-ios-layar-data.md`).

## 1. Tujuan

Bagian B membawa fitur halaman iOS ke paritas 09 §11.3 dan §11.4, kolom iOS bertanda "B":

- menu tekan lama untuk tautan dan gambar;
- find in page;
- print, dengan simpan PDF dari lembar print;
- mode baca (simplified view);
- simpan halaman untuk offline;
- info halaman;
- login HTTP (Basic, Digest);
- izin kamera dan mikrofon;
- HTTPS-first;
- Do Not Track;
- Safe Browsing;
- ukuran teks dan paksa zoom;
- Secure DNS;
- picture-in-picture;
- cari teks terpilih.

**Tambahan di luar daftar:** halaman kesalahan. iOS sekarang tidak menampilkan apa pun saat halaman gagal dimuat atau sertifikatnya tidak valid (tidak ada `didFailProvisionalNavigation` atau penanganan `serverTrust` di `TabWebViews.swift`). HTTPS-first butuh halaman peringatan "lanjut ke http", dan Secure DNS butuh halaman "tidak dapat mencari alamat". Karena itu halaman kesalahan ikut di bagian B (§3.1), mengikuti Android `Sheets.kt` dan 07 §4.2.

**Bukan tujuan:**

- grup tab: "Open in new tab in group" menyusul di C bersama grup;
- Add to Home screen: iOS tidak punya API untuk itu (09 §11.3);
- mode gelap situs: WKWebView tidak punya API penggelapan;
- izin lokasi per situs: WebKit menanyakannya sendiri.

Logika yang sudah ada di Rust dipakai apa adanya:

- `settings.*`: `https_first` (default on), `do_not_track`, `text_zoom` (50–300), `force_zoom`, `secure_dns` (default `off`; id resolver atau URL https, divalidasi core), `secure_dns_strict`;
- `sites.*`: izin per situs;
- `downloads.*`: catatan file.

Diuji di simulator saja.

## 2. Pendekatan

### 2.1 Secure DNS (dipilih pemilik)

1. **Dipilih: proxy lokal seperti Android, ditulis dalam Swift.** WebKit diarahkan ke proxy lewat `WKWebsiteDataStore.proxyConfigurations` (iOS 17). Proxy menerima `CONNECT host:port`, mencari alamat lewat DoH, lalu menyambung.
2. **Ditolak: pengaturan DNS sistem** (`NEDNSSettingsManager`). Butuh entitlement Network Extension, berlaku untuk seluruh perangkat, dan pengguna harus menyalakannya di Settings iOS.
3. **Ditolak: privacy context Network** (`nw_privacy_context_require_encrypted_name_resolution`). Ada di SDK, tetapi jaringan WebKit berjalan di proses lain dan tidak membaca context app.

**Hasil spike** (5 Desember 2026, simulator iPhone 17 iOS 27.2, kode dibuang):

- HTTPS datang sebagai `CONNECT example.com:443` dengan nama host, jadi DNS dicari proxy. Halaman termuat dalam 1747 ms.
- Proxy menjawab 407 (`Basic realm`). WebKit mengirim ulang dengan `Proxy-Authorization: Basic` dari `applyCredential(username:password:)`. Tiap host baru memakai 2 CONNECT; yang pertama mendapat 407.
- Berjalan untuk store `nonPersistent()` dan `WKWebsiteDataStore(forIdentifier:)`.
- `http://` juga datang sebagai `CONNECT neverssl.com:80`, tetapi halaman tidak termuat di spike (25 s, judul kosong). Belum diketahui sebabnya; tugas pertama Secure DNS di rencana menyelidikinya (§3.15).

### 2.2 Pilihan lain (usulan saya)

| Fitur | Usulan | Alternatif dan alasan ditolak |
|---|---|---|
| HTTPS-first | Logika sendiri seperti Android (`upgrade()`), berlaku untuk iOS 17 ke atas | `WKWebpagePreferences.UpgradeToHTTPSPolicy` hanya ada di iOS 18.2+; iOS 17–18.1 tanpa HTTPS-first, dan halaman peringatannya milik WebKit, bukan milik app |
| Find in page | Find navigator sistem (`isFindInteractionEnabled`, iOS 16) | Bar sendiri seperti Android: lebih banyak kode, terasa asing di iOS |
| Menu tekan lama | Menu konteks WebKit (`contextMenuConfigurationForElement`) berisi aksi kita, plus skrip kecil di content world terpisah yang mencatat tautan dan gambar di bawah jari | `WKContextMenuElementInfo` hanya memberi `linkURL`, tanpa teks tautan atau alamat gambar |
| Ukuran teks | `WKWebView.pageZoom` (iOS 14), sama dengan aA di Safari | `-webkit-text-size-adjust` lewat skrip: banyak situs mengabaikannya |
| Mode baca | Readability 0.6.0, file yang sama dengan Android (satu salinan di repo) | Reader Safari tidak tersedia untuk WKWebView |
| Simpan offline | `createWebArchiveData` → `.webarchive`, dibuka kembali di tab | PDF (`createPDF`): tautan dan teks halaman hilang |
| PiP | `allowsPictureInPictureMediaPlayback` plus background mode `audio` | Tanpa background mode, WebKit tidak menawarkan PiP |
| DNT | Header `DNT: 1` pada muatan yang dimulai app, sama dengan cakupan Android | Membatalkan dan mengulang tiap navigasi tautan dengan header: merusak POST dan riwayat |

## 3. Desain

Kode Android rujukan ada di `apps/android/app/src/main/kotlin/net/billiongroup/bibrowser/`. File iOS ada di `apps/ios/BIBrowser/`.

### 3.1 Halaman kesalahan (`Sheets.kt` sekitar baris 400–500, 07 §4.2)

- **View:** satu `PageErrorView` native menutup web view tab, sama polanya dengan `BlockedPageView`. Isinya judul, penjelasan, tombol utama, dan tombol teks opsional. Keadaannya disimpan di `Tab` (`error`, `certHost`, `httpWarning`), jadi berpindah tab tetap menampilkannya.
- **Gagal muat** (`didFailProvisionalNavigation`, selain `NSURLErrorCancelled` dan unduhan):
  - teks `check_your_connection_then_try_again` dengan tombol `try_again`;
  - bila Secure DNS menyala dan pencarian alamat gagal: teks `secure_dns_could_not_look_up`;
  - bila Secure DNS mati, halaman https, dan galatnya seperti blokir DNS (`NSURLErrorCannotFindHost`, `NSURLErrorDNSLookupFailed`, `NSURLErrorCannotConnectToHost`): tombol `turn_on_secure_dns`. Tombol ini menyetel `secure_dns` ke `cloudflare`, menunggu proxy siap, lalu memuat ulang (Android `secureDnsOffer`).
- **Sertifikat tidak valid** (`didReceive challenge`, `NSURLAuthenticationMethodServerTrust`, `SecTrustEvaluateWithError` gagal):
  - halaman `your_connection_is_not_private` dengan alasan dari galat trust (kedaluwarsa, nama lain, otoritas tidak dipercaya, lainnya `could_not_be_verified`);
  - tombol `go_back`, plus `continue_to_x_anyway`;
  - host yang diterima diingat selama app berjalan, untuk semua tab (Android `certBypass`);
  - omnibox dan info halaman menunjukkan sertifikat tidak valid.
- **HTTPS gagal pada percobaan HTTPS-first:** halaman `x_doesn_t_use_https` dengan tombol `go_back` dan `continue_to_site` (§3.10).

### 3.2 Menu tekan lama (`PageActions.kt`)

**Skrip.** `ElementAtTouch` berjalan di `WKContentWorld.defaultClient`, jadi halaman tidak bisa melihat atau mengubahnya. Pendengar `touchstart` (capture, passive) mencatat elemen di bawah jari:

- `href` dan teks tautan terdekat, paling banyak 200 karakter, dipangkas;
- `currentSrc` gambar.

Saat menu dibuka, app membaca catatan itu lewat `callAsyncJavaScript(in: .defaultClient)`. Bila `href` tidak sama dengan `linkURL`, catatan dianggap basi: hanya `linkURL` yang dipakai.

**Menu tautan**, urutan Android:

- Open in new tab (di tab incognito: Open in new incognito tab);
- Read later (bukan incognito);
- Open in incognito tab (bukan incognito);
- Copy link address (`mailto:` dan `tel:` dibuang);
- Copy link text (bila ada teks dan tautan itu bukan gambar);
- Download link (http/https);
- Share link.

**Menu gambar:**

- Open image in new tab (http/https);
- Download image (http/https/`data:`);
- Copy image;
- Share image;
- Search image with <mesin>, bila mesinnya mendukung (Android `imageSearch`: Google Lens, Bing).

**Tautan bergambar** mendapat kedua kelompok, dalam satu menu dengan pemisah.

**Aksi:**

- Membuka di belakang menampilkan snack `opened_in_new_tab` dengan `switch_to_tab`.
- Unduhan memakai `startDownload(using:)` di web view tab, jadi masuk alur `DownloadManager.take` bagian A.
- Copy image dan Share image mengambil byte gambar dengan `URLSession` ephemeral. Cookie situs disalin dari store tab, jadi incognito memakai store incognito. Proxy Secure DNS dipakai bila menyala. Bila gagal: snack `the_image_could_not_be_loaded`.

**Risiko:** WebKit mungkin tidak memanggil delegate untuk gambar tanpa tautan. Tugas pertama rencana memeriksanya. Bila benar tidak dipanggil, gambar tanpa tautan tetap memakai menu bawaan WebKit (Save to Photos, Copy, Share), dan catatannya masuk 09 §11.3.

### 3.3 Find in page

- `isFindInteractionEnabled = true` pada tiap web view.
- Menu → Find in page memanggil `findInteraction.presentFindNavigator(showingReplace: false)`.
- Jumlah cocok, naik/turun, dan tutup disediakan sistem.
- Shortcut keyboard ⌘F menyusul di bagian C.

### 3.4 Print (`PageActions.print`)

- Menu → Print membuka `UIPrintInteractionController` dengan `web.viewPrintFormatter()`. Nama job adalah judul halaman.
- PDF disimpan dari lembar print sistem (bagikan → Save to Files).
- Bila gagal: snack `this_page_could_not_be_printed`.

### 3.5 Mode baca (`Reader.kt`)

**File.** `Readability.js` dan `Readability-readerable.js` 0.6.0 diambil dari `apps/android/app/src/main/assets/js/readability/` sebagai resource di `project.yml`, jadi tetap satu salinan di repo. Lisensinya sudah ada di `licenses.json` lewat `make_licenses.py`; periksa bahwa iOS ikut mencantumkannya.

**Cek.** Setelah tiap halaman http(s) selesai dimuat, `isProbablyReaderable` dijalankan di `.defaultClient`, dibungkus fungsi seperti di Android. Hasilnya `tab.readerable`.

**Tampilan:**

- Omnibox menampilkan tombol mode baca (`show_simplified_view`) untuk halaman artikel.
- Menu → Simplified view selalu ada. Bila tidak ada artikel: snack `this_page_can_t_be_simplified`.

**`ReaderScreen`.** Layar didorong di atas browser dengan `WKWebView` sendiri:

- `allowsContentJavaScript = false`;
- CSP yang sama dengan Android `Reader.page`;
- warna paper/ink DESIGN.md, terang atau gelap mengikuti tema;
- satu kolom yang mudah dibaca;
- A−/A+ mengubah `pageZoom` layar baca, dengan langkah Android;
- tutup lewat back (`close_simplified_view`).

Tautan yang diketuk di layar baca menutupnya lalu membuka alamat itu di tab. Tab incognito memakai store incognito untuk gambar.

### 3.6 Simpan offline (`DownloadFlow.savePage`)

**Simpan.** Menu → Download page (`download_page`) hanya untuk halaman http(s):

- `createWebArchiveData` → `<judul ≤ 100>.webarchive` di folder Downloads bagian A;
- nama memakai `DownloadManager.clean` dan `unique`, cadangan namanya domain;
- batas 50 MB, sama dengan `MAX_PAGE_FILE` Android;
- dicatat `downloads.createDownload` dengan mime `application/x-webarchive`, lalu `Done` dengan `local_uri`;
- gagal atau terlalu besar: snack `x_could_not_be_saved`.

**Buka.** Membuka file `.webarchive` dari Downloads tidak memakai Quick Look:

- tab baru memuat `load(data, mimeType: "application/x-webarchive", …, baseURL:)` dengan alamat asli;
- JavaScript mati untuk salinan offline;
- omnibox menulis `offline_copy`.

### 3.7 Info halaman (`showSiteInfoSheet`, `Sheets.kt` 266+)

Ikon koneksi di omnibox menjadi tombol yang membuka lembar bawah berisi:

**Keadaan koneksi:**

- aman (`connection_is_secure`);
- tidak aman (`connection_is_not_secure`, untuk http);
- sertifikat tidak valid (`certificate_not_valid`, setelah dilewati §3.1).

**Sertifikat** dari `web.serverTrust`:

- `issued_to`: ringkasan subjek sertifikat daun;
- `issued_by`: ringkasan subjek sertifikat berikutnya di rantai;
- `valid_until`: hanya di iOS 18+ (`SecCertificateCopyNotValidAfterDate`); di iOS 17 baris ini disembunyikan;
- tanpa trust: `certificate_details_are_not_available_for`.

**Izin tersimpan** untuk situs (`sites.*`), dengan tautan ke Site settings situs itu.

**Sakelar iklan** untuk situs, sama dengan perisai.

**Cookies and site data:**

- jumlah cookie untuk host dan domain induknya (`WKHTTPCookieStore.allCookies`);
- Clear, dengan konfirmasi, menghapus cookie itu;
- penyimpanan origin halaman (localStorage, sessionStorage, IndexedDB, Cache Storage, service worker) dibersihkan dari dalam halaman seperti Android, lalu halaman dimuat ulang.

Record `WKWebsiteDataStore` tidak dipakai. WebKit mencatatnya per domain terdaftar, jadi subdomain dan port lain ikut terhapus (diubah setelah review akhir, lihat §7; 09 §11.3).

### 3.8 Login HTTP (07 §13)

**Tantangan.** `webView(_:didReceive:completionHandler:)` dengan `HTTPBasic` atau `HTTPDigest`, bukan proxy:

- tab aktif: lembar `sign_in` dengan `x_asks_you_to_sign_in` (host);
- `sign_in_not_private` bila halamannya `http://`;
- kolom pengguna dan `password`.

**Jawaban:**

- kredensial dipakai dengan persistence `.forSession`, tidak disimpan ke keychain;
- Cancel → `.cancelAuthenticationChallenge`;
- tab latar belakang membatalkan tantangan;
- percobaan gagal ke-3 (`previousFailureCount ≥ 3`) membatalkan.

Tantangan proxy Secure DNS tidak sampai ke app: `applyCredential` menjawabnya (spike).

### 3.9 Izin kamera dan mikrofon (`PermissionBroker.kt`)

**Permintaan.** `requestMediaCapturePermissionFor` (iOS 15) memetakan `type` ke `Camera`, `Microphone`, atau keduanya, lalu membaca keadaan situs dari `sites.*`:

- Allow → `.grant`;
- Block → `.deny`;
- Ask → lembar Allow/Block (`your_camera`, `your_microphone`, `your_camera_and_microphone`).

**Penyimpanan.** Jawaban diingat di `site_settings`. Incognito mewarisi Block dan tidak menyimpan jawaban.

**Info.plist** mendapat `NSCameraUsageDescription`, `NSMicrophoneUsageDescription`, `NSLocationWhenInUseUsageDescription`, dan (dari review akhir) `NSPhotoLibraryAddUsageDescription` untuk Save Image di lembar bagikan, diterjemahkan lewat `InfoPlist.xcstrings` (en, id). Lokasi tetap ditanya WebKit sendiri.

**Site settings** per situs mendapat baris Camera dan Microphone (Ask/Allow/Block), seperti Android `SiteSettings.kt`.

### 3.10 HTTPS-first (`TabWebViews.upgrade`, 09 §11.4)

**Aturan `upgrade(url)`, sama dengan Android:** hanya `http://` tanpa port, host publik (ada titik, bukan IP, bukan akhiran lokal), dan situs yang belum diizinkan http.

**Dipakai di dua tempat:**

- muatan yang dimulai app;
- `decidePolicyFor` frame utama: batalkan, lalu muat bentuk https.

`tab.httpsTry` menyimpan alamat http asli.

**Percobaan https gagal** bila:

- galat koneksi atau TLS pada host yang sama;
- trust tidak valid;
- redirect kembali ke `http://` host yang sama.

Hasilnya halaman peringatan §3.1. Continue mengizinkan http untuk domain terdaftar itu selama app berjalan, lalu memuat http.

**Setting:** Privacy → Always use secure connections (`https_first`).

### 3.11 Do Not Track

Bila `do_not_track` menyala, muatan yang dimulai app memakai `URLRequest` dengan header `DNT: 1`. Muatan itu: omnibox, bookmark, history, tab baru, dan halaman beranda. Tautan di dalam halaman tidak mendapat header; teks `send_do_not_track_explained` sudah menyebut batas ini.

**Setting:** Privacy → Send "Do Not Track".

### 3.12 Safe Browsing

`configuration.preferences.isFraudulentWebsiteWarningEnabled = true` disetel tegas pada tiap web view, dan tes mengunci nilainya. Tidak ada setting, sama dengan Android. Peringatannya halaman milik WebKit.

### 3.13 Ukuran teks dan paksa zoom

**Ukuran teks:**

- pilihan 50, 75, 90, 100, 115, 130, 150, 175, 200, 250, 300% (`x_percent`);
- `pageZoom = text_zoom / 100` pada tiap web view, langsung untuk tab hidup saat setting berubah.

`pageZoom` memperbesar tata letak seperti aA di Safari, bukan teks saja seperti `textZoom` Android. Perbedaan ini dicatat di 09 §11.3.

**Paksa zoom:** `force_zoom` → `configuration.ignoresViewportScaleLimits`. Nilai ini dibaca WebKit saat web view dibuat, jadi berlaku untuk web view yang dibuat sesudah perubahan.

**Setting:** bagian baru Accessibility (Text size, Force enable zoom), letaknya sama dengan Android.

### 3.14 Picture-in-picture dan cari teks terpilih

**PiP:**

- `allowsPictureInPictureMediaPlayback = true`;
- `UIBackgroundModes: [audio]`;
- `AVAudioSession` kategori `.playback` saat app mulai.

Tombol PiP pada pemutar layar penuh WebKit, dan PiP otomatis saat keluar app, diperiksa di simulator.

**Dicabut 19 Desember 2026.** App Review menolak 1.0.0 dengan Guideline 2.5.4: reviewer tidak bisa memutar suara saat app di latar belakang. Pemilik memilih menghapus `audio` dari `UIBackgroundModes`, karena tidak punya iPhone untuk merekam bukti. Akibatnya WebKit tidak lagi menawarkan PiP, dan suara halaman berhenti saat app keluar layar. Kategori `.playback` tetap dipakai, jadi suara halaman terdengar walau sakelar Ring/Silent di posisi senyap. `BrandTests.testNoBackgroundModes` menjaga keputusan ini.

**Cari teks terpilih:**

- `BrowserViewController.buildMenu(with:)` menambah aksi Search ke menu edit teks, memakai kunci string yang sama dengan ActionMode Android;
- teks diambil dengan `SELECTION_JS` Android (juga dari kolom teks) di `.defaultClient`;
- pencarian dibuka di tab baru, dengan mesin dari settings.

### 3.15 Secure DNS (ADR-22 tahap 1, 09 §10.4, `net/SecureDns.kt`)

File baru di `apps/ios/BIBrowser/Net/`.

**`DohClient`**, port langsung dari Android:

- RFC 8484 POST `application/dns-message`, A lalu AAAA;
- `URLSession` ephemeral tanpa proxy dan tanpa cache, timeout 5 s;
- cache TTL 30 s–1 jam, paling banyak 2000 nama, satu untuk tab normal dan satu untuk incognito;
- resolver yang gagal dilewati 30 s;
- resolver sama dengan `DOH_RESOLVERS` Android, atau URL https sendiri;
- pembacaan pesan DNS (pointer kompresi) di-port dari `DohClient.answers`.

Pencarian alamat berada di balik protokol `Resolver`, supaya tes bisa memetakan nama ke `127.0.0.1` tanpa internet.

**`SecureDnsProxy`:**

- `NWListener` pada `127.0.0.1`, port acak;
- hanya `CONNECT`, kepala permintaan ≤ 8 KB, validasi target sama dengan `SecureDnsProxy.target`;
- auth `Basic` dengan user `tab` atau `incognito` dan token 18 byte acak per proses (base64url); 407 paling banyak 2 kali pada koneksi yang sama;
- IP literal disambung langsung;
- strict dan tidak ada alamat → 502; tidak strict → DNS sistem (`NWConnection` ke nama host);
- sambung ke paling banyak 4 alamat, IPv4 dulu; alamat berikutnya dimulai 1 s setelah yang sebelumnya (langsung bila gagal), yang pertama tersambung dipakai; tidak ada dalam 10 s → 504 (semula 8 s per alamat, diubah setelah review akhir, lihat §7);
- lalu `200 Connection Established` dan salin dua arah.

**`SecureDns`** (`@MainActor`):

- `apply(choice:strict:)`:
  - off → `proxyConfigurations = []` di store default dan store incognito;
  - on → `ProxyConfiguration(httpCONNECTProxy: 127.0.0.1:port)` dengan `applyCredential` (`tab` untuk store default, `incognito` untuk store incognito);
- `excludedDomains = ["localhost", "127.0.0.1", "::1"]`;
- tab yang dipulihkan saat app mulai menunggu `whenReady` (listener `.ready`);
- `clearIncognito()` dipanggil saat incognito berakhir;
- **siklus hidup:** iOS dapat menutup socket listener saat app ditangguhkan. Saat kembali ke depan, listener yang `.failed` atau `.cancelled` dibuat ulang, dan konfigurasi dipasang lagi dengan port baru.

**Permintaan app sendiri:** sesi saran pencarian (`SuggestionsView`) dan pembaruan filter (`FilterUpdater`) memakai `URLSessionConfiguration.proxyConfigurations` yang sama selama Secure DNS menyala (user `tab`).

**`http://`.** Tugas Secure DNS pertama di rencana memeriksa tunnel `CONNECT host:80` dengan server lokal dan resolver palsu. Penyebab kegagalan di spike dicari dan diperbaiki sebelum fitur lain dibangun. `ProxyConfiguration` tidak bisa memilih skema, jadi tidak ada jalan "http langsung" seperti Android `MATCH_HTTPS`. Bila http tetap tidak bisa lewat proxy, saya kembali ke pemilik sebelum melanjutkan.

**Settings → Privacy:**

- Secure DNS (`secure_dns`): Off, Cloudflare, Quad9, AdGuard, Google, atau Custom (dialog `https://`, galat `secure_dns_address_must_start` dari core);
- Only Secure DNS (`only_secure_dns`), tampil bila tidak Off.

**Ukur:** waktu muat 5 halaman dengan Secure DNS off dan Cloudflare di simulator, dicatat di 09 §10.4 kolom iOS.

### 3.16 Menu dan Settings

**Menu, kelompok halaman,** urutan Android tanpa Add to Home screen:

- Find in page;
- Add to reading list;
- Simplified view;
- Download page;
- Print;
- Desktop site.

`ChromeTests` mengikuti urutan baru.

**Settings, Privacy:**

- Clear browsing data;
- Site settings;
- Always use secure connections;
- Secure DNS, Only Secure DNS;
- Send "Do Not Track".

**Settings, bagian baru Accessibility** di antara Appearance dan Tabs: Text size, Force enable zoom.

**Diagnostics** (About) menambah baris Android `About.kt` 247–248: secure DNS, https-first, do not track, text size.

## 4. Tes

XCTest di simulator. Server lokal (`LocalServer`) dan resolver palsu dipakai; tidak ada tes yang bergantung pada internet, kecuali pengukuran §3.15 yang dijalankan tangan.

| Fitur | Bukti |
|---|---|
| Halaman kesalahan | Port tertutup → `PageErrorView` dengan Try again. Sertifikat kedaluwarsa dari server TLS lokal dengan sertifikat buatan tes → peringatan; Continue → halaman termuat, dan omnibox menunjukkan tidak valid |
| Menu tekan lama | Isi menu untuk tautan, gambar, dan tautan bergambar di tab normal dan incognito; Copy link text dari catatan skrip; Download link membuat catatan unduhan |
| Find in page | `isFindInteractionEnabled`, dan navigator tampil |
| Print | Formatter dibuat, dan controller dipanggil dengan judul |
| Mode baca | Halaman artikel lokal → `readerable`; layar baca tanpa JavaScript, ada judulnya; halaman tanpa artikel → snack |
| Simpan offline | File `.webarchive` ada, catatan `Done`; dibuka di tab dengan `offline_copy` |
| Info halaman | Jumlah cookie host lokal; Clear menghapusnya |
| Login HTTP | Server lokal 401 Basic → lembar; jawaban benar → halaman; Cancel → 401 |
| Izin | Keadaan Allow/Block/Ask dipetakan ke `grant`/`deny`/lembar; incognito tidak menyimpan; Info.plist punya empat usage description |
| HTTPS-first | Unit `upgrade()` dengan kasus Android; percobaan https ke host tanpa TLS → peringatan → Continue → http, dan domain diingat |
| DNT | Server lokal mencatat `DNT: 1` pada muatan dari omnibox, tidak pada tautan |
| Safe Browsing, PiP, zoom | Nilai konfigurasi; `pageZoom` berubah langsung saat setting berubah |
| Secure DNS | Pesan DNS: encode dan parse dari byte tetap. Proxy: tanpa auth → 407, token salah → 407, `tab` dan `incognito` → resolver dengan cache yang benar. Halaman https lokal (sertifikat tes) dan `http://` lewat proxy dengan resolver palsu. Strict tanpa jawaban → `secure_dns_could_not_look_up`; tidak strict → DNS sistem. Off → `proxyConfigurations` kosong. Listener dibuat ulang setelah ditutup |

## 5. Risiko

- **App Review untuk background mode `audio`** (pedoman 2.5.4). Browser lain (Firefox, Brave) memakainya untuk media. Bila ditolak, PiP dimatikan dan mode itu dibuang.
- **Delegate menu gambar** mungkin tidak dipanggil (§3.2): fitur gambar tanpa tautan jadi terbatas.
- **`http://` lewat proxy** (§3.15): bisa menahan Secure DNS sampai sebabnya ditemukan.
- **Socket listener setelah app ditangguhkan:** diuji dengan menutup listener secara paksa. Perilaku di perangkat nyata belum diukur karena simulator saja.
- **Server TLS lokal untuk tes** (sertifikat buatan): bila terlalu mahal dibuat, tes sertifikat dan https memakai `NWListener` dengan identitas dari file `.p12` tes.

## 6. Diserahkan ke pembangun

- tata letak `PageErrorView` dan lembar info halaman, mengikuti DESIGN.md dan gaya lembar bagian A;
- ikon SF Symbols untuk item menu baru;
- langkah A−/A+ layar baca, diambil dari `Reader.kt`;
- kunci string yang belum ada di katalog: ditambahkan ke `apps/ios/strings/values{,-in}/strings.xml` lalu dibuat ulang dengan `make_ios_strings.py`;
- urutan tugas di rencana, dengan Secure DNS `http://` diperiksa lebih dulu.

## 7. Hasil bagian B

Selesai 5 Desember 2026 di simulator iPhone 17 (iOS 27.2), 13 tugas rencana. Tes: 166 tes XCTest unit (naik dari 94 di bagian A): 164 lulus, 2 `MeasureTests` dilewati tanpa `TEST_RUNNER_BI_MEASURE=1`. Ada juga 3 UI test (XCUITest) yang lulus, satu di antaranya kegagalan yang diharapkan: menu gambar tanpa tautan. Bukti per fitur ada di §4; tambahan di luar rencana: `PermissionTests.testSheetTexts` dan UI test `testSelectedTextMenuHasSearch`.

**Pengukuran Secure DNS** (09 §10.4): di jaringan uji, DNS jaringan menjawab `duckduckgo.com` dengan alias `trustpositif.moratelindo.io`. Tanpa Secure DNS, DuckDuckGo gagal tersambung (-1004) 3 dari 3; lewat Cloudflare termuat dalam 0,84 s (median). Selisih waktu muat di example.com, wikipedia.org, kompas.com dan github.com −0,04 sampai +0,57 s. Situs `http://` nyata (httpforever.com) termuat lewat proxy dengan Secure DNS strict, jadi risiko §5 tentang `http://` tidak terjadi.

**Keputusan yang mengubah desain:**

- **Menu gambar tanpa tautan (§3.2, risiko §5).** Di simulator iOS 27.2 WebKit memanggil `contextMenuConfigurationForElement` untuk tautan saja. Untuk gambar tanpa tautan tidak ada menu sama sekali, juga tanpa delegate. UI test-nya ditandai kegagalan yang diharapkan (tidak ketat), dan diperiksa ulang di perangkat.
- **Search di menu teks (§3.14).** WebKit membangun menu teks di `WKWebView` sendiri, dan `BrowserViewController.buildMenu(with:)` tidak pernah dipanggil (diukur). Item Search dipasang di subclass `PageWebView`. Pencarian memakai `omnibox.searchUrl` seperti Android, jadi teks yang mirip alamat tetap dicari. Item "Search Web" milik sistem tetap ada.
- **Copy image dan Share image (§3.2)** mengambil gambar lewat `WKDownload` dari web view tab, bukan `URLSession` app. `URLSession` app terikat ATS, sedangkan `WKDownload` membawa cookie tab dan proxy Secure DNS. Batasnya 10 MB, dan hanya untuk gambar http(s).
- **Catatan sentuhan (§3.2)** hanya berlaku 3 s setelah `touchstart`, dan hanya bila alamatnya sama dengan tautan yang ditekan. Dengan begitu catatan lama tidak mengisi menu tautan lain.
- **Mode baca (§3.5).** Snack "can't be simplified" muncul hanya bila Readability tidak mengembalikan apa pun, sama dengan Android. Readability mengembalikan percobaan terpanjangnya untuk halaman apa pun yang berteks.
- **Simpan offline (§3.6).** Salinan dimuat ulang tetap sebagai salinan tanpa skrip, dan tidak dicatat di History.
- **Info halaman (§3.7).** Sakelar iklan langsung berlaku di core; tab dimuat ulang saat lembar ditutup, dan hanya bila nilainya berubah.
- **Login HTTP (§3.8).** Cancel, tab latar, dan percobaan ke-3 menjawab `.performDefaultHandling`, jadi halaman 401 milik server tampil seperti `handler.cancel()` Android. Membatalkan challenge akan meninggalkan halaman kosong.
- **Izin (§3.9).** Tab yang tidak tampil ditolak tanpa lembar. Di incognito, Allow yang tersimpan ditanya ulang dan Block tetap berlaku. Hanya izin yang masih Default yang disimpan.
- **Secure DNS (§3.15).**
  - `acceptLocalOnly` mereset koneksi loopback, jadi tidak dipakai; `requiredLocalEndpoint` 127.0.0.1 sudah membatasi listener.
  - Strict tanpa jawaban terlihat di WebKit sebagai -1005.
  - Alasan sertifikat diambil dari rincian `SecTrustCopyResult`, karena kode -67901 Apple menutupi sebabnya.
- **Server tes** menjawab 400 lalu menutup koneksi untuk byte bukan HTTP, seperti server nyata. Tanpa itu, percobaan https HTTPS-first menunggu timeout WebKit.
- **Screenshot simulator** (Settings, halaman error, layar baca, info halaman) menemukan dua cacat, masing-masing diperbaiki dengan tes:
  - info halaman tidak menggambar nilai sertifikat, karena `ListScreen` hanya menggambar `value` pada baris yang bisa diketuk; nilainya kini di bawah judul;
  - judul besar layar baca memotong nama penerbit ("Wikimedia Foundation, I…"); kini kecil seperti di Android.

  Subjudul Settings › Site settings kini menyebut kamera dan mikrofon.

- **Review akhir (oleh penulis sendiri, tanpa reviewer baru).** Info.plist belum punya `NSPhotoLibraryAddUsageDescription`. Tanpa kunci itu, "Save Image" di lembar bagikan (Share image, atau gambar unduhan di Quick Look) menghentikan app. Kunci dan terjemahannya ditambahkan; `PermissionTests.testUsageDescriptionsPresent` memeriksanya.
- **Dua masalah kecil dari review akhir, diperbaiki atas permintaan pemilik.**
  - Proxy Secure DNS menunggu 8 s per alamat, jadi satu alamat mati menahan situs 8 s dan empat alamat mati 32 s. Kini alamat berikutnya dimulai 1 s kemudian, dengan batas total 10 s. Perbaikan ini juga di Android (`SecureDnsProxy.dial`). Tes: `SecureDnsTests.testDeadAddressDoesNotHoldUpALiveOne`, `testDeadAddressesGiveUpAtTheDeadline`, dan dua tes JVM Android dengan nama sama.
  - Clear di info halaman menghapus record WebKit per domain terdaftar, jadi penyimpanan subdomain dan port lain ikut hilang. Kini cara Android dipakai: per origin, dari dalam halaman. Tes: `PageInfoTests.testClearKeepsOtherOriginsStorage`.

**Diperiksa ulang di perangkat:** menu gambar tanpa tautan, `requestMediaCapturePermissionFor` (simulator tanpa kamera), PiP saat keluar app, listener Secure DNS setelah app ditangguhkan, dan App Review untuk background mode `audio`.

