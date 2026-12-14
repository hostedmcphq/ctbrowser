# Fase 2 · antislop Delivery Gate

Versi 1.0 · 3 November 2026

Mode antislop: DURING (pilihan pemilik di sesi ini). Arah: `DESIGN.md` (disetujui pemilik, ditulis AI atas permintaan pemilik). Bukti dari build release arm64 di Redmi Note 8 (Android 11), 3 November 2026.

## Blok 1 · Hard Gate

| Aturan | Hasil | Bukti |
|---|---|---|
| R-02 em dash | PASS | `grep "—"` di `lib/` dan `assets/js/` tanpa komentar: 0 di teks UI |
| R-03 mobile | PASS | 20 situs + halaman tab baru, pengaturan, lembar di layar 1080 × 2340: tanpa overflow (screenshot uji G2) |
| R-17 angka | PASS | Satu-satunya angka: jumlah blokir dari `stats_daily`/`tab_stats` nyata (611 minggu ini saat uji); disembunyikan bila 0 |
| R-18 testimoni | PASS | Tidak ada |
| R-23 aset | PASS | Tanpa logo atau gambar buatan; ikon situs = huruf awal domain |
| R-24 tautan mati | PASS | Menu: Ad blocking, Settings, Back, Forward, Reload/Stop, Share semuanya berfungsi |
| R-25 kontras | PASS | Token DESIGN.md §2 diuji ≥ 4,5:1 (teks) di terang dan gelap |
| R-26 kontrol mati | PASS | `grep` `onPressed: () {}`/`TODO`: 0. Tombol tab disembunyikan sampai Fase 3 |
| R-27 state | PASS | Kosong (halaman tab baru tanpa riwayat), muat (progress), error (halaman gagal, sertifikat) |
| R-32 keyboard | PASS (4 November 2026) | Tab berpindah Home → + → tab → menu, Enter mengaktifkan, Escape menutup omnibox; cincin fokus terlihat di Redmi Note 8. Akar masalah: Flutter tetap di mode sorotan sentuh untuk key event dengan `source=0`; `lib/core/platform/keyboard_focus.dart` menyalakan sorotan saat Tab/panah dan mematikannya saat layar disentuh |
| R-33 patch luar | PASS | Semua di source; patch plugin tercatat di `third_party/*/BI_PATCHES.md` |
| R-34 tema | PASS | Terang dan gelap dicek di perangkat (Fase 2) |
| R-35 dijalankan | PASS | Build release dipasang; klik omnibox, saran, shield, info situs, menu, onboarding, Pengaturan, Ad blocking, daftar filter |
| R-36 klaim | PASS | Onboarding hanya menyebut sumber list (uBlock Origin, EasyList, AdGuard) yang memang dipakai |
| R-37 arah | PASS | `DESIGN.md` |
| R-38 konten palsu | PASS | Tidak ada |

## Blok 2 · Purpose-Gate

Kapsul omnibox (field utama chrome, DESIGN.md §5), kapsul penghitung (momen identitas adblock), bayangan hanya pada lembar (elevasi nyata), gerak: penghitung berguling, bar edit/diam, saran memudar (DESIGN.md §6). Tanpa gradien, glow, glass, pola latar, panah dekoratif, badge.

## Blok 3 · Liveliness

Dial ENERGY 1 / RHYTHM 1 / MOTION 2 (DESIGN.md). Tuas: domain tebal sebagai motif (anti-phishing), warna `ledger` hanya untuk aksi dan bukti blokir, penghitung berguling.

## Blok 4 · Craftsmanship

C-1 alasan tertulis di DESIGN.md; C-2 semua kontrol berfungsi; C-3 halaman tab baru hanya berisi data nyata; C-4 state kosong/muat/error ada, tema terang/gelap; C-5 angka hanya dari data perangkat.

## Status

Semua item PASS (R-32 ditutup 4 November 2026).
