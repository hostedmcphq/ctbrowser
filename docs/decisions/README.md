# Decisions

Catatan keputusan dan pengukuran yang terlalu panjang untuk 01 §11: baseline Fase 0, laporan ukuran per rilis (`size-<versi>.md`), hasil benchmark, spike, dan catatan migrasi (UI native, ADR-24). Catatan patch fork `flutter_inappwebview_android` (ADR-05) dulu ada di `third_party/*/BI_PATCHES.md`; fork dihapus 4 Desember 2026 dan catatannya ada di riwayat git (commit `8ad575a`). Satu file per catatan, nama `YYYY-MM-DD-<slug>.md`.

| Pilihan | Yang dipakai | Catatan | Diputuskan |
|---|---|---|---|
| Desktop | Tauri 2 (ADR-31) | [2026-12-07-desktop-tauri](2026-12-07-desktop-tauri.md) | 2026-12-07 |
| Engine halaman | Engine sistem: Android WebView, WKWebView, WebView2, WebKitGTK (ADR-32) | [2026-12-12-engine-halaman](2026-12-12-engine-halaman.md) | 2026-12-12 |
| Ukuran desktop | `opt-level` `"z"` untuk app dan Tauri, `"s"` untuk jalur cek (ADR-33) | [2026-12-12-ukuran-desktop](2026-12-12-ukuran-desktop.md) | 2026-12-12 |
| Mac App Store | App universal (arm64 dan x86_64) di App Sandbox; rilis lewat tag `desktop-v*` di CI | [2026-12-14-mac-app-store](2026-12-14-mac-app-store.md) | 2026-12-14 |
| DMG macOS | Kompresi lzma (ULMO) lewat `tool/build_dmg.sh`; anggaran 4 MB pada DMG ULMO (ADR-34) | [2026-12-19-dmg-lzma](2026-12-19-dmg-lzma.md) | 2026-12-19 |
| Situs ctbrowser.com | Next.js 16.5 static export di Worker `ctbrowser-site`; three.js 0.187.0 dan Lenis 1.3.30 sejak versi 2.0 | [2026-12-07-situs-ctbrowser](2026-12-07-situs-ctbrowser.md) | 2026-12-07, 2.0 pada 2026-12-14 |
| Rilis toko | Dua tag: `mobile-v*` (Play dan App Store) dan `desktop-v*` (Mac, Microsoft Store, Snap Store); terbit hanya setelah semua build tag lolos | [2026-12-29-store-release-tags](2026-12-29-store-release-tags.md) | 2026-12-29 |
