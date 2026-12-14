# Mac App Store: app universal di App Sandbox, rilis lewat tag

14 Desember 2026 · diterima (pemilik: "ok mulai" untuk paket minggu 36, "ok universal" setelah melihat ukuran universal, lalu "pilih yang terbaik" untuk desain `docs/superpowers/specs/2026-12-14-desktop-mas-design.md`, dengan pilihan 1a, 2a dan 3b di bawah)

## Masalah

Minggu 36 (08) memaketkan desktop per OS, Mac App Store lebih dulu. App harus berjalan di App Sandbox, ditandatangani untuk Mac App Store, lalu diunggah dan dikirim ke review tanpa langkah manual, seperti rilis iOS dan Android. Bundle ID `com.ctbrowser` sudah terdaftar sebagai UNIVERSAL (docs/decisions/2026-12-07-ios-rilis.md), jadi app Mac masuk ke record app iOS (universal purchase).

## Pilihan

| Pilihan | Untung | Rugi |
|---|---|---|
| Universal: arm64 dan x86_64 (dipilih) | Mac Intel dengan macOS 14 tetap bisa memasang | Mac App Store tidak memangkas app Mac: setiap pembeli mengunduh dua slice |
| arm64 saja | Paket kira-kira separuh | Mac Intel tidak bisa memasang |

Pilihan pemilik di desain:

- 1a: sertifikat Mac App Distribution baru dibuat lewat API;
- 2a: tag pertama langsung mengirim ke review;
- 3b: pengiriman Mac pertama menunggu jawaban permintaan Guideline 2.1 untuk iOS (terbuka sejak 8 Desember).

## Ukuran

Build bertanda tangan 1.0.0 (1) dari `tool/build_mas.sh`:

| Ukuran | Byte |
|---|---|
| Biner universal `ctbrowser` | 16.125.328 B |
| Slice x86_64 | 8.683.160 B |
| `.pkg` bertanda tangan | 7.704.495 B |

Paket Mac App Store tidak punya batas keras; ukurannya diukur dan dilaporkan. Anggaran 4.000.000 B (ADR-33) tetap berlaku untuk DMG arm64 unduhan langsung: 3.975.833 B, +2.694 B dari P4, 24.167 B di bawah anggaran (09 §8.5).

## Entitlements

`apps/desktop/src-tauri/Entitlements.plist`, hanya build Mac App Store (`tauri.appstore.conf.json`):

| Entitlement | Alasan |
|---|---|
| `com.apple.security.app-sandbox` | Wajib di Mac App Store |
| `com.apple.security.network.client` | Halaman, filter list, Secure DNS, cek ukuran unduhan |
| `com.apple.security.network.server` | Proxy Secure DNS mendengarkan di 127.0.0.1 |
| `com.apple.security.files.downloads.read-write` | Unduhan masuk ke folder Downloads |
| `com.apple.security.files.user-selected.read-write` | Unggah file, Simpan halaman, Tanya lokasi simpan |
| `com.apple.security.device.camera` | Situs yang diizinkan pengguna |
| `com.apple.security.device.audio-input` | Situs yang diizinkan pengguna, pencarian suara |
| `com.apple.security.print` | Cetak |
| `com.apple.application-identifier`, `com.apple.developer.team-identifier` | Wajib bersama provisioning profile |

Tanpa entitlement lokasi (Mac tidak punya izin lokasi, 09 §11.8) dan tanpa temporary exception (App Review menolaknya). Info.plist berisi `ITSAppUsesNonExemptEncryption` false, kategori Utilities, teks izin dalam 13 bahasa, dan sejak e2e sandbox `NSAppTransportSecurity` dengan `NSAllowsArbitraryLoadsInWebContent` (lihat di bawah).

## Material tanda tangan

Semuanya di luar repo, di `~/.appstoreconnect/ctbrowser-mas/` dan di secret environment GitHub `store`. Tidak ada kunci atau kata sandi di repo.

| Material | ID App Store Connect | Berlaku sampai |
|---|---|---|
| Sertifikat Mac App Distribution (app), dibuat lewat API (1a) | `GZ6SDASF57` | 14 Desember 2027 |
| Sertifikat Mac Installer Distribution | `UHB5A2QMZM` | 14 Desember 2027 |
| Profil Mac App Store `com.ctbrowser` | `B92A4H7N4Z` | 14 Desember 2027 |

Build mengunduh profil lewat API berdasarkan nama, dan membuatnya lagi bila hilang atau tidak valid. Tiga puluh hari sebelum 14 Desember 2027: `python3 -I tool/asc_mac.py mac-signing --commit` membuat sertifikat dan profil baru, lalu `APPLE_DIST_P12_BASE64`, `APPLE_DIST_P12_PASSWORD`, `APPLE_INSTALLER_P12_BASE64` dan `APPLE_INSTALLER_P12_PASSWORD` diisi ulang dengan `gh secret set --env store` (README, "Mac App Store release").

Environment `store` berisi tujuh secret: empat di atas, ditambah `ASC_API_KEY_P8`, `ASC_ISSUER_ID` dan `ASC_KEY_ID`. Aturan deployment environment hanya mengizinkan tag `desktop-v*`.

## E2E di sandbox

`CT_E2E_SANDBOX=1 tool/desktop_e2e.sh` membungkus biner e2e menjadi `CTBrowser e2e.app` (`com.ctbrowser.e2e`) dengan Info.plist app sendiri, menandatanganinya ad hoc dengan entitlements Mac App Store tanpa kunci profil ditambah pengecualian `$TMPDIR`, lalu menjalankan mode yang sama dari dalam bundle. `CT_E2E_ARCH=x86_64` menjalankan slice Intel di Rosetta. Hasil terakhir: arm64 89/89 dan x86_64 89/89, keduanya dengan jendela tersembunyi; di luar sandbox juga 89/89.

Sebelum e2e sandbox, dua pemanggilan proses diganti API di dalam proses untuk kedua build: `NSWorkspace` menggantikan `/usr/bin/open` untuk membuka dan menampilkan unduhan, `sysctlbyname` menggantikan `/usr/sbin/sysctl` untuk ukuran memori.

E2e sandbox menemukan dua bug yang tidak terlihat di biner e2e tanpa bundle:

1. Situs `http://` berdasarkan nama gagal dengan NSURLErrorDomain -1022 (App Transport Security) di setiap build ber-bundle, DMG maupun Mac App Store, karena Info.plist desktop tidak punya `NSAppTransportSecurity`. Perbaikan: `NSAllowsArbitraryLoadsInWebContent`, hanya untuk konten web, sama dengan iOS.
2. Salinan offline (web archive) tampil kosong di sandbox lewat `loadFileURL:allowingReadAccessToURL:`. Perbaikan: file dibaca app lalu dimuat dengan `loadData:MIMEType:characterEncodingName:baseURL:` (MIME `application/x-webarchive`, base URL file), jadi proses web tidak perlu akses file.

Yang tidak tercakup e2e dan dicek manual: Jadikan browser default di sandbox, buka kunci Touch ID, pencarian suara dengan mikrofon sungguhan, dan app bertanda tangan distribusi (hanya jalan setelah dipasang dari store).

## Rilis

- `tool/build_mas.sh <versi> <build> [--unsigned]`: build universal, keychain sementara, `codesign` dengan entitlements, `productbuild` bertanda tangan sertifikat installer. Dijalankan lokal dengan `CI=true` dan `nice` di `target-size`; tidak pernah mengunggah.
- `tool/asc_mac.py mac-release`: validasi dan unggah, tunggu pemrosesan, buat atau pakai versi macOS, pasang build, kirim ke review.
- `tool/asc.py listing --platform mac`: teks `description_mac.txt` dan `promotional_text_mac.txt` (14 locale, diperiksa `tool/check_listing.py`), kata kunci iOS, lima screenshot `APP_DESKTOP` per locale dari `tool/mac_store_shots.sh`. Nama, subtitle, jawaban privasi dan rating usia dipakai bersama iOS, jadi listing Mac tidak menulis app info.
- `.github/workflows/desktop-release.yml`: run manual membangun app universal tanpa tanda tangan setelah `tool/check.sh desktop`; tag `desktop-v<x.y.z>` di environment `store` membangun, menandatangani, mengunggah dan mengirim ke review (2a), menyimpan `.pkg` sebagai artifact, lalu menghapus kunci dan file `.p12`. Action dipatok ke SHA commit; secret hanya lewat `env`.

Status 14 Desember 2026: run manual pertama tidak mulai karena akun GitHub terkunci akibat masalah billing. Run manual diulang setelah billing beres, sebelum tag pertama.

## Ditunda

- Rate card: butuh tautan listing Mac yang sudah tayang, dan DMG arm64 hanya punya 24.167 B tersisa. Menunggu listing Mac tayang.
- `listing --platform mac --commit` dan tag pertama: menunggu kata pemilik dan jawaban Guideline 2.1 (3b).
- Microsoft Store (MSIX) dan Snap Store: rencana sendiri; tes Linux dan Windows menunggu pemilik (tanpa Docker).

## Konsekuensi

- Setiap pembeli mengunduh dua slice (paket 7,7 MB).
- Build Mac bertanda tangan store tidak dipasang di Mac pengembang: bundle ID-nya sama dengan app iOS yang terpasang di `/Applications/CTBrowser.app` dan akan menggantikannya.
- Mungkin, belum dipastikan: setelah record punya app Mac, app iPhone dan iPad tidak lagi ditawarkan di Mac Apple silicon.
- App Review bisa menanyakan alasan ATS; jawabannya sama dengan iOS: browser memuat situs apa saja.

## Ditinjau bila

- sertifikat atau profil mendekati 14 Desember 2027;
- versi minimum macOS naik ke versi yang tidak lagi mendukung Mac Intel (arm64 saja);
- DMG arm64 melewati 4.000.000 B;
- App Review menolak sebuah entitlement atau kunci ATS.
