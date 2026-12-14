# 2026-12-05 · Laporan privasi per halaman dan view source, desain

Versi 1.1 · 6 Desember 2026 · disetujui pemilik beserta keputusan §7 ("ya setuju"), dijeda atas permintaan pemilik sebelum rencana kerja dibuat. Pendekatan A dipilih Claude atas permintaan pemilik ("pilih yg terbaik"). Dikerjakan setelah bugfix omnibox/crash dan error page modern.

## 1. Tujuan

Pemilik bertanya: "tidak ada fitur view source, cookies liat dll yg lebih lengkap drpd chrome?" Sasarannya: "untuk pengguna yg butuh privacy".

Shield sekarang hanya memberi angka (misalnya "15"). Lembar info situs memberi jumlah cookie dan satu tombol hapus semua. Chrome Android tidak lebih baik: Site settings hanya menunjukkan ukuran data dan "Clear & reset", dan `view-source:` di omnibox. Tidak ada browser besar di Android yang menunjukkan kepada orang awam **siapa** yang dihubungi sebuah halaman dan **apa** yang disimpannya, lalu membiarkan dia menghapus satu per satu.

Laporan privasi menjawab tiga pertanyaan pengguna, dengan bahasa awam:

1. Siapa yang mencoba melacak saya di halaman ini, dan apakah sudah diblokir?
2. Ke situs mana saja halaman ini mengirim permintaan?
3. Apa yang disimpan situs di HP saya (cookie, penyimpanan), dan bisakah saya menghapus pelacaknya saja tanpa logout?

Sukses berarti:
- Dari shield, dua tap sampai daftar pelacak yang diblokir.
- Satu cookie pelacak (misalnya `_ga`) bisa dihapus tanpa menghapus cookie login.
- Fitur jalan di Android dan iOS dengan logika bersama di Rust.

## 2. Sasaran, bukan sasaran, anti-sasaran

**Sasaran.** Laporan per halaman: pelacak dan permintaan yang diblokir, situs lain yang dihubungi, cookie, penyimpanan situs. View page source. Pintu masuk dari shield, info situs, menu halaman, dan omnibox (`view-source:`).

**Bukan sasaran (bisa menyusul):**
- Nama perusahaan di samping domain (pendekatan C, §4). Butuh dataset pemetaan domain ke perusahaan dari pihak ketiga; lisensinya dicek dulu.
- Memblokir satu domain dari laporan. Butuh aturan filter milik pengguna, yang belum ada di core.
- Mengubah nilai cookie atau penyimpanan. Hanya lihat dan hapus.
- Header, isi respons, console, atau alat developer lain.
- Penyimpanan milik iframe pihak ketiga. Hanya penyimpanan origin halaman yang terlihat dari frame utama.
- Menyimpan, membagikan, atau mengekspor laporan.

**Anti-sasaran (gagal walau jalan):**
- Data laporan keluar dari HP. Semuanya di memori dan di layar; tidak ada yang dikirim atau ditulis ke disk.
- Permintaan jaringan tambahan tanpa tindakan pengguna. Satu-satunya permintaan baru adalah view source, dan hanya saat pengguna membukanya.
- Halaman jadi lebih lambat. Pencatatan ada di hot path `check` (§5.1, anggaran ADR-16).
- Laporan yang menyesatkan. Angka iOS adalah perkiraan dan diberi label. Cookie pihak ketiga yang diblokir tidak ditampilkan seolah ikut terkirim.
- Dependency baru. Penyorot sintaks view source ditulis sendiri.

## 3. Batas platform

| Hal | Android (WebView) | iOS (WKWebView) |
|---|---|---|
| Permintaan halaman | Semua subresource lewat `shouldInterceptRequest` → `BiCore.check` | Perkiraan: skrip halaman (`Shield.script`) mengumpulkan alamat elemen, `fetch`, XHR, beacon → `adblock.checkRequest`. CSS, font, dan frame lain tidak terlihat |
| Cookie situs | `CookieManager.getCookie(url)`: hanya `nama=nilai` untuk alamat itu, tanpa domain, path, expiry, `Secure`, `HttpOnly` | `WKHTTPCookieStore.allCookies()`: atribut lengkap |
| Hapus satu cookie | `setCookie` kedaluwarsa untuk host, domain induk, dan path (cara `SiteData.deleteCookies` sekarang) | `deleteCookie(_:)` |
| Cookie pihak ketiga | Diblokir bawaan (`setAcceptThirdPartyCookies` `false`, 06 §5); per situs bisa Allow | Perilaku WebKit di WKWebView app dicek di simulator saat membangun |
| `view-source:` | Tidak didukung WebView | Tidak didukung WKWebView |
| Penyimpanan | JS di frame utama | JS di dunia `.defaultClient`, seperti info halaman (25–26 B) |

## 4. Pendekatan

1. **A, dipilih: laporan privasi per halaman.** Rust mencatat domain setiap permintaan per tab di jalur yang sudah dilewati kedua platform. Satu layar laporan berisi diblokir, situs lain, cookie, dan penyimpanan. View source sebagai layar sendiri. Biaya: perubahan Rust (hot path) plus layar baru di dua platform.
2. **B: hanya memperluas lembar info situs** dengan daftar nama cookie dan key penyimpanan. Paling murah, tapi tidak menjawab "halaman ini bicara dengan siapa". Itu justru nilai utama untuk pengguna privasi dan yang tidak dimiliki Chrome. Ditolak.
3. **C: A ditambah nama perusahaan.** Paling informatif, tapi bergantung dataset pihak ketiga yang lisensi dan ukurannya belum dicek. Ditunda sampai A jalan.

## 5. Desain

### 5.1 Log permintaan per tab (Rust, bersama)

`AdblockService::check` mencatat setiap permintaan non-main-frame: host, diblokir atau tidak, dan `ResourceKind::is_tracker_like`. Pencatatan juga terjadi saat blocking mati untuk situs itu, saat halaman dikecualikan (`page_excepted`), dan saat engine belum dimuat. Laporan tetap bisa menunjukkan situs yang dihubungi walau iklan tidak diblokir.

Pop-up yang ditutup `check_popup` tercatat sebagai diblokir di tab pembukanya.

**Penyimpanan di memori:**
- Per tab: host → `{allowed, blocked, tracker_like}`.
- Paling banyak 500 host per tab. Host berikutnya hanya menambah penghitung `overflow`.
- Domain terdaftar dihitung saat laporan dibaca, bukan di hot path.
- Dihapus oleh `reset_tab_stats`, yang sudah dipanggil di setiap navigasi main-frame (Android `TabWebViews.kt`, iOS `TabWebViews.swift`). Builder memastikan tab yang ditutup juga dihapus.

**Anggaran:** p99 `check` tetap ≤ 150 µs (ADR-16). Pencatatan sendiri ≤ 2 µs p99, diukur dengan `bench replay` sebelum dan sesudah. Pengukuran di HP pemilik hanya dengan izinnya.

**API baru `adblock.tabRequests { tab_id, page_url }`** (JSON door, 03 §6.2):

```
TabRequests {
  page_site: String,
  sites: [SiteRequests { site, allowed, blocked, tracker_like, third_party }],
  overflow: u32,
}
```

- `site` adalah domain terdaftar.
- `third_party` berarti `site` bukan situs halaman.
- Urutan: `blocked` turun, lalu `allowed` turun, lalu nama.

### 5.2 Pintu masuk

- **Lembar shield:** baris "Privacy report" di bawah angka. Baris ini tetap ada saat blocking mati untuk situs itu.
- **Lembar info situs:** baris "Cookies and site data" membuka laporan di bagian Cookie, menggantikan dialog hapus langsung. Hapus semua tetap ada di dalam laporan.
- **Menu halaman:** "View page source" untuk halaman `http(s)`.
- **Omnibox:** `view-source:https://…` membuka penampil sumber untuk alamat itu, seperti Chrome.
- **Incognito:** sama, dengan aturan tidak ada yang disimpan.

### 5.3 Layar laporan

Satu layar penuh, gaya `ListScreen` (Android) dan list layout (iOS), mengikuti DESIGN.md dan docs/10. Isinya snapshot saat dibuka; membuka ulang membaca data baru.

```
←  Privacy report
   detik.com
   15 blocked · 23 other sites contacted
   (iOS) Estimate: some requests aren't visible on iPhone

BLOCKED
   doubleclick.net                8 requests, 5 tracking
   facebook.net                   4 requests, 4 tracking

OTHER SITES CONTACTED
   cdn.detik.net.id               31 requests
   googleapis.com                  3 requests

COOKIES
   Deleting a cookie can sign you out of this site.
   This site
     _ga        GA1.1.18273…                         🗑
     session    a91f…   (iOS: Expires 12 Mar · Secure)  🗑
   Other sites: Third-party cookies are blocked on this site.  [Site settings]
   [Delete all cookies]

SITE STORAGE
   Local storage                  12 items   ›
   Session storage                 3 items   ›
   Databases                       2         ›
   Cache storage                   1         ›
   [Delete all site data]
```

**Diblokir.** Baris: situs dan subjudul jumlah permintaan, ditambah jumlah pelacak bila ada. Kosong: "Nothing was blocked on this page."

**Situs lain yang dihubungi.** Hanya situs pihak ketiga yang diizinkan. Kosong: "This page didn't contact other sites."

**Cookie.**
- Kelompok "This site": satu baris per cookie, berisi nama dan cuplikan nilai satu baris (tap untuk melihat utuh). iOS juga menampilkan expiry dan flag.
- Tombol hapus per baris langsung menghapus, tanpa undo. Android tidak bisa mengembalikan cookie dengan domain dan path aslinya. Peringatan logout ada di atas daftar.
- Cookie pihak ketiga: bila Site settings situs ini memblokirnya (bawaan), tampil satu kalimat dan tautan ke Site settings. Bila diizinkan, cookie tiap situs pihak ketiga yang dihubungi tampil per kelompok:
  - Android: `getCookie("https://<site>/")`, jadi cookie dengan path lain tidak terlihat.
  - iOS: `allCookies()` disaring per domain.
- "Delete all cookies" menghapus cookie situs ini saja.

**Penyimpanan situs.**
- Jumlah item `localStorage`, `sessionStorage`, database IndexedDB, Cache Storage, dan service worker. Dibaca dengan JS di halaman tab. Baris tidak ditampilkan bila jumlahnya nol.
- Tap membuka daftar: key dan ukuran. Tap item menampilkan cuplikan nilai (≤ 200 karakter). Ada hapus per item.
- "Delete all site data" memakai alur yang ada (`SiteData.delete` Android, info halaman iOS), dengan konfirmasi, lalu memuat ulang halaman.

**Sumber data:** permintaan dari `adblock.tabRequests`, cookie dari platform, penyimpanan dari JS. Laporan hanya untuk tab aktif yang halamannya sama dengan saat dibuka. Bila tab pindah halaman, layar menutup.

### 5.4 View source

**Mengambil.**
- `GET` alamat halaman sekali lagi, dengan cookie tab (profil normal atau incognito), User-Agent tab, dan Accept-Language.
- Jalurnya sama dengan unduhan dan Copy image, jadi Secure DNS berlaku:
  - iOS: `WKDownload` dari web view tab (09 §11.4).
  - Android: builder memilih jalur yang memakai Secure DNS app.
- Batas 2 MB; sisanya dipotong dengan catatan "Showing the first 2 MB".
- Charset dari `Content-Type`, lalu `<meta charset>`, lalu UTF-8.
- Status bukan 200 atau isi bukan teks: "Source isn't available for this page."

**Menampilkan.**
- Layar penuh, judul domain. Satu kalimat di atas: "This is what the site sends. Scripts can change the page after it loads."
- Monospace dengan nomor baris.
- Penyorot sederhana buatan sendiri untuk tag, nama atribut, string, dan komentar, dikerjakan per baris yang terlihat.
- Wrap hidup bawaan, bisa dimatikan dari menu layar.
- Cari dengan hitungan dan langkah, seperti find in page.
- Teks bisa diseleksi untuk disalin.

**Anggaran:** sumber 1 MB terbuka ≤ 1 s di Redmi Note 8 (Android) dan di simulator (iOS), diukur.

### 5.5 Teks

String baru masuk `values/strings.xml` dan 12 bahasa lain. Terjemahan mesin ditandai untuk ditinjau penutur asli, seperti 06 §11. iOS lewat `tool/make_ios_strings.py`. Bahasa awam: "tracking", bukan "beacon/XHR"; "site storage", bukan "origin storage".

### 5.6 Tes

- **Rust:**
  - Pencatatan diizinkan, diblokir, dan pelacak.
  - Situs dengan blocking mati tetap tercatat.
  - Batas 500 host dan `overflow`.
  - Reset per navigasi.
  - Pengelompokan per domain terdaftar dan `third_party`.
  - Urutan.
- **Android (emulator `bibrowser-test` saja), memakai fixture `FixtureServer`:**
  - Halaman dari `127.0.0.1` memuat skrip dari `localhost` (pihak ketiga) dan `/ads/` yang diblokir. Laporan menampilkan keduanya di bagian yang benar.
  - Cookie dari `Set-Cookie` tampil, dan satu bisa dihapus tanpa menghapus yang lain.
  - Key `localStorage` tampil dan terhapus.
  - View source menampilkan HTML fixture, dan cari menemukan teks.
  - `view-source:` dari omnibox membuka penampil.
- **iOS (simulator saja):** tes yang sama dengan `LocalServer`. Label perkiraan tampil.
- **Ukur:** `bench replay` sebelum dan sesudah (§5.1). Waktu buka sumber 1 MB (§5.4).

### 5.7 Dokumen

- 09 §11.4: baris "Laporan privasi" dan "View source", kolom Android dan iOS.
- 06: bagian Android.
- 03 §6.2: `adblock.tabRequests` dan pencatatan di `check`.
- 07: data laporan tidak keluar dari HP; view source mengambil ulang halaman atas tindakan pengguna.
- docs/10: layar laporan.
- 08: catatan jadwal.

## 6. Diserahkan ke builder

- Jarak, ikon (dari set yang ada, misalnya `ic_cookie`), dan susunan persis per docs/10.
- Nama struktur Rust dan tempatnya (`StatsService` atau modul baru), selama API §5.1 tetap.
- Jalur fetch view source di Android yang memakai Secure DNS.
- Penyorot sintaks: aturan token dan cara render per baris.
- Daftar penyimpanan: tampilan per jenis (key, nama database, nama cache).

## 7. Keputusan Claude yang perlu dicek pemilik

1. Pendekatan A (pemilik: "pilih yg terbaik"). Nama perusahaan (C) ditunda.
2. Hapus satu cookie tanpa undo, dengan peringatan logout di atas daftar.
3. Cookie pihak ketiga hanya ditampilkan bila situs mengizinkannya. Kalau tidak, satu kalimat bahwa cookie itu diblokir.
4. View source mengambil ulang halaman (satu permintaan tambahan saat dibuka), bukan DOM yang sudah diubah skrip.
5. Layar laporan berbahasa Inggris dulu di kode, dengan terjemahan mesin 12 bahasa ditandai untuk ditinjau.
6. Urutan kerja: bugfix omnibox/crash → error page modern → laporan privasi.
