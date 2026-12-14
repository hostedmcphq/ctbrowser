# 2026-12-12 · Engine halaman: tetap engine sistem

Versi 1.0 · 12 Desember 2026 · disetujui pemilik. Urutan percakapannya:

1. Pemilik bertanya, "apa bisa kita buat engine webview sendiri? jadi tidak perlu menggunakan pihak ketiga seperti webview android, wkwebview ios dll?"
2. Pemilik meminta, "jalankan keputusan teknologi lengkap dulu".
3. Alasan yang dipilih pemilik: kontrol dan fitur, tampilan sama di semua OS, lepas dari Google/Apple. Batas ukuran: "Tetap kecil (aturan sekarang)".
4. Pemilik menutup dengan "ok jadi tetap engine sekarang saja".

Dicatat sebagai ADR-32 (01 §11).

## Keputusan

```
Assuming: tim tetap pemilik + Claude; 5 platform (Android, iOS, macOS, Windows, Linux); ekstensi
     browser belum jadi syarat produk; engine sistem tetap diperbarui vendornya (Play, OS, WebView2
     Evergreen, distro)

Decision: engine halaman CTBrowser
Pick: tetap engine sistem: Android System WebView, WKWebView (iOS, macOS), WebView2 (Windows),
     WebKitGTK 4.1 (Linux)
Why: pemilik menetapkan ukuran app tetap kecil, dan setiap engine yang dibawa sendiri menambah
     40–260 MB, puluhan kali anggaran DMG 4.000.000 B dan APK ±2,5 MB. Kontrol pemblokiran sudah
     dipegang core Rust di semua OS. Tampilan sama di semua OS tidak bisa dicapai karena iOS wajib
     WebKit. Lepas dari Google/Apple tidak tercapai dengan pilihan ini; itu harga ukuran kecil.
Runner-up: Servo 0.9.0 (MPL-2.0, crate `servo`): satu engine independen untuk Android dan desktop,
     sejalan dengan stack Rust/Tauri. Menang bila aturan ukuran dilonggarkan dan Servo mencapai 1.0.
     Untuk Android saja, GeckoView lebih matang dan membawa ekstensi (uBlock Origin).
Would change if: aturan ukuran boleh dilonggarkan untuk engine; ekstensi browser menjadi syarat produk
Revisit when: crate `servo` mencapai 1.0; AAR Android arm64 Servo ≤ 10 MB (sekarang 40,3 MB); ada
     browser non-WebKit yang benar-benar rilis di iOS (EU atau Jepang); Android WebView atau WKWebView
     mencabut pencegatan request atau content rule list yang dipakai ct_core
Measured: ukuran rilis upstream, 12 Desember 2026, dari HTTP HEAD dan direktori zip (belum dipasang
     di app kita), lihat tabel di bawah
```

Pilihan ini tidak membawa tagihan bulanan.

## Ukuran (12 Desember 2026)

| Engine | Versi (tanggal rilis) | Android arm64 | macOS arm64 | Windows | Linux |
|---|---|---|---|---|---|
| GeckoView | 162.0.20261204170453 (4 Des) | ≈ 94 MB terkompresi: lib native 77,5 MB + omni.ja 15,0 MB + kelas 1,5 MB (AAR 4 ABI: 251 MB) | — | — | — |
| CEF (Chromium 156.0.8078.129) | 156.0.34 (5 Des) | — | minimal 105,6 MB | minimal 143,0 MB | minimal 262,4 MB |
| Servo | 0.9.0 (11 Des) | AAR 40,3 MB | DMG 111,8 MB | zip 103,8 MB | tar.gz 48,7 MB |
| CTBrowser sekarang | — | APK 2,52 MB (spike 2 Des) | DMG 3.882.039 B (P2) | — | — |

Cara ukur: GeckoView dari direktori zip AAR di maven.mozilla.org (Range request, isi `jni/arm64-v8a`, `assets/omni.ja`, `classes.jar`); CEF dari `cef-builds.spotifycdn.com/index.json` (rilis stable terbaru); Servo dari aset rilis GitHub `servo/servo`. Spike tidak dibuat: ukuran saja sudah menggugurkan semua kandidat di bawah aturan pemilik, dengan selisih puluhan kali lipat.

## Fakta lain

- **iOS.** Engine non-WebKit hanya boleh di EU (iOS 17.4+) dan Jepang (iOS 26.2+), dengan entitlement dan syarat keamanan Apple. Menurut Mozilla belum ada browser non-WebKit yang rilis di iOS. Sumber: developer.apple.com/support/alternative-browser-engines dan …-jp; blog.mozilla.org "Why there are still no non-WebKit browsers on iOS".
- **Engine buatan sendiri.** Pembandingnya Ladybird: dibangun dari nol oleh tim penuh waktu yang didanai yayasan nirlaba, alpha 23 November 2026 (macOS dan Linux), beta direncanakan 2027, stabil 2028. Tidak realistis untuk tim dua orang.
- **Platform per engine.** GeckoView hanya Android. CEF hanya desktop. Servo punya build Android, macOS, Windows, Linux, dan OpenHarmony, tetapi belum 1.0.
- **Lisensi.** Servo dan GeckoView MPL-2.0, CEF BSD.

## Ditolak

- **Engine buatan sendiri:** butuh tim penuh waktu bertahun-tahun (Ladybird), dan engine itu harus terus menerima patch keamanan.
- **CEF di desktop:** ukuran 105–262 MB, dan tetap Chromium (tidak lepas dari Google).
- **GeckoView di Android:** ≈ 94 MB per ABI. Runner-up untuk Android bila ukuran dilonggarkan.
