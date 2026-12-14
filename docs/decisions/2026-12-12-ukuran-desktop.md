# Ukuran desktop: `opt-level` campuran (ADR-33)

12 Desember 2026 · diterima (permintaan pemilik "Ukuran kalo bisa tetap kecil", setelah P3 melewati anggaran DMG 4 MB sebanyak 21.995 B)

## Masalah

Desktop P3 menghasilkan DMG 4.021.995 B dan biner `ctbrowser` 8.930.192 B (09 §8.5), di atas anggaran 4 MB, sebelum P4. Pemilik ingin ukuran tetap kecil tanpa membuang fitur, jadi anggaran tidak dinaikkan.

## Yang diukur

Semua di macOS arm64, `cargo tauri build --bundles app,dmg` dengan LTO fat, `codegen-units = 1`, strip, `panic = "unwind"`. Hanya `opt-level` yang berubah.

| Profil | DMG | Biner `ctbrowser` |
|---|---|---|
| Semua `"s"` (P3) | 4.021.995 B | 8.930.192 B |
| Semua `"z"` | 3.657.033 B | 6.618.416 B |
| Dependency `"z"`, app `"s"`, jalur cek `"s"` | 4.016.340 B | 8.703.600 B |
| App dan Tauri `"z"`, jalur cek `"s"` (dipilih) | 3.792.959 B | 7.110.016 B |

"Jalur cek" adalah crate yang dilewati `AdblockService::check` dan konversi content rules: `ct_core`, `adblock`, `regex`, `regex-automata`, `memchr`, `aho-corasick`, `seahash`, `flatbuffers`, `smallvec`, `rustc-hash`, `idna`, `url`, `percent-encoding`. `libsqlite3-sys` juga `"s"`: di Windows dan Linux SQLite dikompilasi dari C (bundled); macOS memakai library sistem, jadi ukuran DMG tidak berubah.

Baris ketiga menunjukkan bahwa sebagian besar penghematan datang dari crate app sendiri. Dengan LTO fat, kode generik Tauri, wry, serde, dan objc2 diinstansiasi di crate app, jadi `opt-level` crate app menentukan ukuran kode itu.

Kecepatan diukur dengan biner bench yang dibangun seperti desktop: crate root `"z"`, jalur cek `"s"`, LTO fat (crate sementara di luar repo yang menjalankan `rust/examples/bench_check.rs`). Pembanding: build semua `"s"`. List `tool/.cache/std` (16 file), tiga putaran berselang-seling.

| Ukuran | Semua `"s"` | Dipilih | Semua `"z"` |
|---|---|---|---|
| `check`, `corpus.tsv` (4.614 request) p50 / p90 / p99 | 5,8–5,9 / 8,4–8,8 / 12,9–14,2 µs | 5,8 / 8,5–8,6 / 13,7–14,6 µs | 12,0–12,2 / 16,9–17,4 / 25,8–31,6 µs |
| `check`, `ad_urls.tsv` (1.000 request) p50 / p90 / p99 | 3,2–3,4 / 5,3–5,9 / 7,2–9,5 µs | 3,2–3,3 / 5,2–5,4 / 7,1–7,4 µs | 6,9 / 11,4–11,5 / 16,7–16,9 µs |
| Build engine + 1.000 cek (wall) | 0,21–0,22 s | 0,21–0,22 s | |
| Content rules WebKit, 306.280 aturan: konversi / tulis JSON | 307–320 / 125–140 ms | 309–329 / 100–114 ms | |

Semua `"z"` membuat `check` dua kali lebih lambat, sama dengan temuan ADR-14 di Fase 0. Profil yang dipilih sama cepatnya dengan semua `"s"`.

## Keputusan

`apps/desktop/src-tauri/Cargo.toml`: `[profile.release] opt-level = "z"`, ditambah `[profile.release.package.<crate>] opt-level = "s"` untuk jalur cek dan `libsqlite3-sys`. `rust/Cargo.toml` (Android, iOS) tetap `"s"` (ADR-14): anggaran ponsel tidak terlampaui.

## Konsekuensi

- DMG −229.036 B; sisa anggaran 4 MB untuk P4 sekitar 207 KB.
- Kode app, Tauri, dan wry di `"z"`: IPC, menu, dan overlay memakai inlining lebih sedikit. Tidak ada jalur panas yang diukur di sana; kerja berat halaman ada di engine sistem.
- Crate baru di jalur cek harus ditambahkan ke daftar `"s"`. Bila sebuah crate jalur cek diganti nama atau keluar dari pohon, cargo memberi peringatan profil.

## Ditinjau bila

- p50 `check` di desktop lebih dari 10% di atas build semua `"s"` (`bench_check`, `corpus.tsv`);
- cold start desktop melewati 1 s (G-DESKTOP, 08 §5);
- DMG kembali melewati 4 MB (pangkasan berikutnya atau ADR anggaran).
