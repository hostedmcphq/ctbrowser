# Listing Microsoft Store · CTBrowser untuk Windows

Versi 1.0 · 26 Desember 2026 · desain: docs/superpowers/specs/2026-12-26-desktop-msstore-snap-design.md

13 bahasa, satu folder per bahasa listing Partner Center: `en-us ar de es-419 fr hi id ja ko pt-br ru tr vi`.
Setiap folder berisi `short_description.txt`, `description.txt`, `features.txt` (satu fitur per baris) dan
`keywords.txt` (satu kata kunci per baris). Catatan rilis ada di `whats-new.json` (`tool/msstore_submit.py`).

## Asal teks

Diturunkan dari deskripsi Play (`docs/marketing/play/<locale>/full_description.txt`) dengan kata-kata Windows.
Setiap klaim dicek terhadap app desktop, bukan Android:

| Play (Android) | Microsoft Store (Windows) | Dasar |
|---|---|---|
| "about 3 MB"; Android System WebView | Microsoft Edge WebView2, bagian dari Windows; tanpa angka ukuran | MSI 4,99 MB |
| Kunci incognito dengan sidik jari | Dihapus | Kunci incognito hanya di macOS (`incognito_lock.rs`) |
| Dark mode untuk situs, tambah ke layar utama | Dihapus | Belum ada di desktop |
| Tab dalam grid | Tab dan grup tab, cari tab, profil | P4 desktop |
| — | Setelan situs, bilah bookmark, gambar-dalam-gambar, screenshot halaman, backup | e2e Windows lolos 22–25 Des 2026 |

## Aturan (`tool/msstore_listing.py`, `tool/test_msstore_listing.py`, bagian `desktop` di `tool/check.sh`)

- Judul selalu "CTBrowser": Partner Center hanya menerima nama yang sudah direservasi.
- Deskripsi pendek ≤ 1000, deskripsi ≤ 10 000 karakter tanpa URL, 1–20 fitur ≤ 200, ≤ 7 kata kunci ≤ 30 karakter
  dan total ≤ 21 kata (bahasa Vietnam menghitung tiap suku kata).
- Tidak menyebut "Android", "iPhone", "iPad", "App Store", "Google Play", "WebKit".
- Jumlah fitur setiap bahasa sama dengan bahasa Inggris.

## Impor

Tag `desktop-v*` mengirim deskripsi, fitur dan catatan rilis dari folder ini bersama paketnya (`tool/msstore_submit.py`,
sejak 31 Desember 2026), jadi suntingan tangan di Partner Center untuk tiga isi itu tertimpa. Sisanya lewat CSV:

Partner Center › Store listings › Import and export: ekspor CSV, lalu
`python3 tool/msstore_listing.py <ekspor.csv> <impor.csv> --version <x.y.z>`, lalu impor. Sel lain (screenshot,
logo, hak cipta) tidak diubah. URL privasi `https://ctbrowser.com/privacy` dan dukungan `https://ctbrowser.com`
diisi di halaman Properties produk, bukan di CSV.
