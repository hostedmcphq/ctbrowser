# Halaman status: halaman yang tampil saat situs tidak ditampilkan

Versi 1.2 · 6 Desember 2026 · selesai di Android dan iOS, diuji pemilik di Redmi

Permintaan pemilik: "buat jg custom 404, error ssl dll biar lebih modern". Pemilik lalu menyerahkan desainnya ("ya kerjakan mana yg bagus"). Semua keputusan di bawah adalah keputusan Claude.

## 1. Masalah

Ada empat overlay: gagal dimuat, sertifikat, situs tanpa HTTPS, dan diblokir filter (`Sheets.kt`, `PageErrorView.swift`, `BlockedPageView.swift`). Masalahnya:

- Isinya hanya judul, satu kalimat, dan tombol. Di Android blok itu menempel di bawah layar, di iOS di atas.
- Semua kegagalan jaringan memakai judul yang sama, "This page did not load". Kode mentah seperti `net::ERR_NAME_NOT_RESOLVED` ikut masuk ke kalimatnya.
- Gagal dimuat tidak punya ikon.

## 2. Keputusan

**404 milik situs tetap tampil.** Halaman 404 dan 5xx yang berisi tetap ditampilkan apa adanya, seperti Chrome, karena menu dan kotak cari situs itu berguna. Halaman status kita hanya muncul untuk status HTTP ≥ 400 yang badan halamannya kosong: tanpa teks, gambar, video, iframe, canvas, atau svg.

**Satu tata letak untuk semua jenis** (Android `StatusPage`, iOS `StatusPageView`), dari atas ke bawah:

| Bagian | Isi |
|---|---|
| Ubin status | 64 dp, `field`, radius 20 (motif ubin situs di halaman tab baru); ikon 32 dp |
| Judul | 22 tebal `ink`, menyebut host bila relevan; heading untuk pembaca layar |
| Penjelasan | 16 `inkMuted`, satu atau dua kalimat |
| Kode teknis | 13 `inkMuted`, mis. `ERR_NAME_NOT_RESOLVED`, `NSURLErrorDomain -1003`, `HTTP 404`, untuk bantuan dan laporan |
| Tombol | Di bawah layar, mudah dijangkau jempol: tombol utama `ledger` selebar kolom, tombol kedua berupa tombol teks |

Blok teks berada sekitar 40% dari atas. Kolom maksimal 520 dp di tablet, dan halaman bisa digulir di layar pendek. Halaman muncul dengan fade 150 ms, dan tanpa animasi bila sistem meminta animasi dikurangi. Teks rata kiri, atau rata kanan di RTL.

**Jenis, judul, dan tombol:**

| Jenis | Android (deskripsi Chromium) | iOS (`NSURLErrorDomain`) | Ikon | Judul | Tombol |
|---|---|---|---|---|---|
| Offline | `ERR_INTERNET_DISCONNECTED`, `ERR_NETWORK_IO_SUSPENDED` | −1009, −1018, −1020 | wifi off | You're offline | Try again; dimuat ulang sendiri saat jaringan kembali |
| Situs tidak ditemukan | `ERR_NAME_NOT_RESOLVED`, `ERR_NAME_RESOLUTION_FAILED` | −1003, −1006 | globe-cari | Can't find *host* | Try again, + Turn on Secure DNS (aturan lama) |
| Terlalu lama | `ERR_TIMED_OUT`, `ERR_CONNECTION_TIMED_OUT` | −1001 | jam | *host* took too long to respond | Try again, + Secure DNS |
| Ditolak | `ERR_CONNECTION_REFUSED/RESET/CLOSED/ABORTED/FAILED`, `ERR_EMPTY_RESPONSE`, `ERR_ADDRESS_UNREACHABLE` | −1004, −1005, −1014 | server | *host* refused to connect | Try again, + Secure DNS |
| Redirect berulang | `ERR_TOO_MANY_REDIRECTS` | −1007 | putar ulang | *host* redirected you too many times | Clear cookies and try again, Go back |
| Secure DNS, nama tidak ada (Android 30 Desember 2026, iOS dan desktop 31 Desember 2026: proxy mengingat nama yang tidak dikenal DNS mana pun, kecuali di mode strict) | `ERR_TUNNEL_CONNECTION_FAILED` → `ERR_NAME_NOT_RESOLVED` | −1005 → −1003 | server | Can't find … | Try again |
| Secure DNS gagal | `ERR_TUNNEL_CONNECTION_FAILED` | `lookup` (aturan lama) | server | This page did not load | Try again |
| Lainnya | selain di atas | selain di atas | peringatan | This page did not load | Try again, + Secure DNS |
| HTTP 404/410 kosong | status dari `onReceivedHttpError` | `decidePolicyFor navigationResponse` | halaman-cari | Page not found | Go to *host* (beranda situs; Try again bila sudah di beranda), Go back |
| HTTP 5xx kosong | | | server | *host* is having a problem | Try again |
| HTTP lain ≥ 400 kosong | | | peringatan | This page did not load | Try again |
| Renderer mati (Android) | `onRenderProcessGone` | tidak ada: iOS memuat ulang | peringatan | This page stopped working | Try again |
| Sertifikat | sama dengan sebelumnya | | perisai silang, `alert` | Your connection is not private | Go back, Continue to *host* anyway (`alert`) |
| Tanpa HTTPS | sama | | perisai tanya, `alert` | This site doesn't support a secure connection | Go back, Continue to site (`alert`) |
| Diblokir filter | sama | | perisai, `ledger` | This page is blocked by your filters | Go back, Open anyway |

"+ Secure DNS" mengikuti aturan lama: halaman https, Secure DNS mati, dan kegagalan yang mirip blokir DNS (ADR-20, ADR-22).

**Redirect berulang:** tombol utamanya Clear cookies and try again, bukan Try again. Mencoba lagi saja akan bertemu loop yang sama, dan cookie situs adalah penyebab yang paling sering.

**Offline turunan.** Tanpa jaringan sama sekali, Chromium dan WebKit sering melaporkan kegagalan lookup atau koneksi, bukan "tidak ada internet". Karena itu jenis Situs tidak ditemukan, Terlalu lama, Ditolak, Secure DNS gagal, dan Lainnya ditampilkan sebagai Offline bila saat gagal tidak ada jaringan aktif (Android `activeNetwork == null`, iOS status `NWPath` `.unsatisfied`). Status jaringan dibaca sekali, saat halaman status dibuat (Android) atau saat halaman gagal (iOS), bukan setiap kali layar digambar ulang.

**Kode teknis.** Android menampilkan kode `ERR_…`. iOS menampilkan domain dan kode error, mis. `NSURLErrorDomain -1004`, atau `WebKitErrorDomain 103` untuk port yang ditolak WebKit. Halaman HTTP menampilkan `HTTP 404`. Sertifikat, HTTPS-first, dan halaman diblokir tidak punya kode.

**Halaman kosong.** Skrip yang sama di dua platform memeriksa halaman setelah selesai dimuat: tidak ada `body`, atau tidak ada teks dan tidak ada gambar, media, frame, canvas, svg, maupun kolom isian. Di Android, WebView mengganti badan error yang kosong dengan halaman `chrome-error://chromewebdata/` yang berisi teks. Halaman dengan protokol `chrome-error:` itu dihitung kosong.

**Renderer mati.** Di Android, `onRenderProcessGone` kini menampilkan halaman status "This page stopped working" dengan Try again. Di iOS, `webViewWebContentProcessDidTerminate` tetap memuat ulang halaman, seperti Safari. iOS sering mematikan proses konten di latar belakang karena memori, dan halaman error untuk kasus itu hanya akan mengganggu.

**Muat ulang otomatis saat online.** Selama halaman offline tampil di tab aktif, app memantau jaringan (Android `ConnectivityManager`, iOS `NWPathMonitor`). Halaman dimuat ulang sekali, saat jaringan tervalidasi muncul setelah sebelumnya tidak ada. Bila jaringan sudah ada ketika pemantauan dimulai, app menunggu jaringan itu hilang lalu kembali dulu, supaya tidak terjadi loop muat ulang.

**Clear cookies and try again** menghapus cookie host beserta domain induknya, lalu memuat ulang. Android juga menghapus penyimpanan origin, memakai jalur "Cookies and site data" yang sudah ada (`SiteData.delete`). iOS hanya menghapus cookie (`Browser.clearCookiesAndRetry`). Data WebKit dikelompokkan per domain terdaftar, jadi menghapus record-nya ikut menghapus semua subdomain dan port lain. Penyimpanan di dalam halaman juga tidak bisa dibersihkan, karena halamannya tidak pernah termuat.

**Teks.** Ada 21 key baru di 13 bahasa. Tiga key lama tidak dipakai lagi dan dihapus: `check_your_connection_then_try_again`, `secure_dns_could_not_look_up`, `the_page_stopped_working_reload_to`.

## 3. Bukan tujuan

- Mengganti halaman 404/5xx yang berisi milik situs.
- Ilustrasi atau aset gambar baru. Ikon diambil dari set yang sudah dipakai: Material Symbols Rounded di Android (ditambah `wifi_off`) dan SF Symbols di iOS.
- Permainan offline.
- Cari otomatis untuk host yang tidak ditemukan. Tombol kedua dipakai untuk tawaran Secure DNS, yang lebih sering menolong di jaringan yang memblokir DNS.

## 4. Pengujian

- Pemetaan jenis dan aturan offline turunan: unit test di Android (`PageProblemTest`, `ProblemPageTest`) dan iOS (`PageErrorTests.testProblemKinds`).
- Android, instrumented di emulator (`StatusPageTest`): port tertutup → "refused to connect" dengan kode `ERR_CONNECTION_REFUSED`; host `.invalid` → "Can't find"; 404 kosong → "Page not found", `HTTP 404`, lalu Go to *host* membuka beranda; 404 berisi → halaman situs tampil. Tes kedua mematikan Wi-Fi dan data emulator: muncul "You're offline", lalu halaman termuat sendiri setelah jaringan kembali.
- iOS, simulator (`PageErrorTests`): kasus yang sama, kecuali offline. Simulator tidak bisa mematikan jaringan, jadi logika pemantau diuji lewat `OnlineWatch.update(satisfied:)`: muat ulang sekali, tidak memuat ulang bila jaringan sudah ada sejak awal, dan tidak memuat ulang setelah `stop()`.
- Tes lama untuk sertifikat, HTTPS-first, dan halaman diblokir tetap lulus.
- Pemilik menguji build devRelease di Redmi (6 Desember 2026), termasuk tata letak RTL bahasa Arab: aman.
