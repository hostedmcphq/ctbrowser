# 11 · Asset Prompts

Versi 1.3 · 7 Desember 2026 · berjalan (rebrand CTBrowser, docs/decisions/2026-12-07-rebrand-ctbrowser.md: ikon lubang kunci, wordmark, screenshot dari Redmi; versi 1.2 — §4: screenshot dan feature graphic 13 bahasa dibuat dari app nyata dan diunggah, docs/marketing/store-shots.md; versi 1.1 — ikon monogram pilihan pemilik, aset di app native, palet DESIGN.md; versi 1.0 — 3 November 2026, draf)

CTBrowser hampir tanpa aset raster di dalam app (ukuran, 09 §8.4): ikon UI adalah vector drawable Material Symbols, perisai penghitung digambar `Canvas`, satu font (Atkinson Hyperlegible Next, dua berat). Aset di dokumen ini adalah ikon app, splash, dan grafis store. Palet dan alasan di DESIGN.md §3; ikon app di DESIGN.md §7.

---

## 1. Alat dan alur kerja

| Langkah | Alat |
|---|---|
| Ikon app | Ikon lubang kunci (C navy dan lubang kunci saffron, DESIGN.md §7) digambar sebagai vector drawable (`ic_launcher_foreground.xml`, `ic_launcher_monochrome.xml`); PNG launcher Android 7, ikon Play 512 px, dan ikon iOS dibangkitkan `tool/make_icons.py` (Pillow, venv `.venv`) dari bentuk yang sama |
| Wordmark | `tool/make_wordmark.py` (fontTools 4.69.1, venv `.venv`) mengubah "CTBrowser" dalam Space Grotesk Bold menjadi path: `drawable/wordmark.xml` dan iOS `Wordmark.imageset`; font dari google/fonts (OFL), tidak di-commit |
| Screenshot store | Redmi Note 17 Pro (emulator tidak dipakai lagi sejak 7 Desember 2026), build dev (tampilan sama dengan prod), halaman demo `https://riverside-daily.pages.dev` (`web/demo/`); tangkapan dari `StoreShotsTest`, disusun `tool/make_store_shots.py` (HTML, Chrome headless, judul Space Grotesk lewat `--brand-font`), diunggah `tool/play.py images`. Langkah lengkap di docs/marketing/store-shots.md |
| Feature graphic | Disusun `tool/make_store_shots.py` dari ikon, wordmark, dan teks |
| Kompresi | `oxipng -o 4`, WebP kualitas 80 untuk grafis store |

## 2. Gaya jangkar

Arah A · Kunci (docs/decisions/2026-12-07-rebrand-ctbrowser.md §4): huruf C navy `#0F1A2B` di atas putih, terbuka ke kanan, memeluk lubang kunci saffron `#F5B301`. Datar, tanpa gradien, tanpa teks di ikon, terbaca di 48 px. Grafis store memakai navy sebagai latar gelap dan saffron sebagai satu aksen, `field` terang sebagai latar terang, judul Space Grotesk Bold, sama dengan app.

## 3. Aset bersama

| Aset | File tujuan | Spesifikasi | Status |
|---|---|---|---|
| Ikon adaptif Android | `res/drawable/ic_launcher_foreground.xml`, `ic_launcher_monochrome.xml`, `res/mipmap-anydpi-v26/ic_launcher*.xml`, `res/values/colors.xml` (`ic_launcher_background` `#FFFFFF`) | Kanvas 108, grup skala 2/3 (C mengisi separuh 72 unit yang tampil); monokrom untuk ikon bertema Android 13+ | Ada, lubang kunci sejak 7 Desember 2026 |
| PNG launcher (Android 7) | `res/mipmap-*/ic_launcher.png`, `ic_launcher_round.png` | Dari `tool/make_icons.py` | Ada; ikut dipindah minggu 10 |
| Splash | Android 12+: `windowSplashScreenBackground` `paper`, ikon = foreground di atas putih (`values-v31/themes.xml`, `values-night-v31`); Android 7–11: `windowBackground` `paper` | Tanpa animasi | Ada; ikut dipindah minggu 10 |
| Ikon iOS/macOS | `apps/ios/.../AppIcon.appiconset`, `apps/desktop/src-tauri/icons/` (desktop Tauri, ADR-31) | Dari bentuk yang sama, 1024 px tanpa transparansi; terang, gelap (navy), tinted | iOS ada (7 Desember 2026); macOS Fase 8 |
| Ikon Windows dan Linux | `apps/desktop/src-tauri/icons/` (`icon.ico`, PNG 32–512 px; `tauri icon`) | 16–512 px | Fase 9 |

## 4. Aset store (Google Play)

| Aset | Ukuran | Isi | Arahan |
|---|---|---|---|
| Ikon store | 512×512 PNG 32-bit | Ikon lubang kunci | Ada: `apps/android/app/src/main/ic_launcher-playstore.png` (7 Desember 2026) |
| Feature graphic | 1024×500 | Ikon kiri; wordmark, kalimat sambutan, dan angka terukur di kanan; latar navy | Tata letak baru siap (7 Desember 2026); dibuat ulang bersama screenshot |
| Screenshot ponsel (5) | 1080×1920 (Play menolak rasio di atas 2:1; tangkapan 1080×2400 masuk ke bingkai) | Urutan di 10 §12 | Perlu ditangkap ulang dari app dengan palet baru (Redmi) |
| Screenshot tablet 7"/10" | Fase 6, bila layout tablet siap (B8) | | |

Screenshot tidak boleh memperlihatkan merek situs pihak ketiga secara jelas; halaman demo adalah koran karangan "Riverside Daily" dengan iklan palsu (docs/marketing/store-shots.md).

## 5. Checklist penerimaan

- [ ] Ikon terbaca di 48 px dan 24 px (status bar notifikasi unduhan memakai versi monochrome)
- [ ] Ikon monochrome Android 13+ tersedia
- [x] Tidak ada teks di ikon (hanya C dan lubang kunci)
- [x] Feature graphic: teks utama tidak di 15% tepi (dipotong di beberapa tampilan Play)
- [x] Screenshot memakai data demo; build dev dengan tampilan yang sama dengan prod (keputusan 6 Desember 2026: hanya build dev yang bisa dikendalikan tes instrumented)
- [ ] Total aset di dalam APK selain ikon launcher (vector drawable, font) ≤ 300 KB (09 §8.4)
