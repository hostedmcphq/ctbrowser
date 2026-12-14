# 2026-12-06 · Halaman unduhan seperti halaman Download Chrome

Versi 1.0 · 6 Desember 2026 · disetujui, dikerjakan di Android dan iOS

Permintaan pemilik, dengan tangkapan halaman Download Chrome Android: "kita perlu buat seperti itu", lalu "ada tabs file seperti gambar, video, file, apk dll". Desain di bawah diusulkan Claude dan disetujui dengan tambahan tab jenis file.

## Sebelumnya

Daftar polos, terbaru di atas: ikon dalam lingkaran, nama, "ukuran, domain", ⋮ (Android `DownloadsScreen` di `Downloads.kt`, iOS `DownloadsScreen.swift`).

## Desain

```
←  Downloads                           🔍
581 MB used of 496 GB
[All] [Images] [Videos] [Documents] [APK] [Other]

4 Dec 2026
(📄) godownload.apk                     ⋮
     576 MB • static.okx.ac
16 Nov 2026
┌────────────────────────────────────┐
│        thumbnail video     ▶        │
├────────────────────────────────────┤
│ salted_egg.mp4                     ⋮│
│ 2.10 MB • raw.githubusercontent.com │
└────────────────────────────────────┘
```

| Bagian | Isi |
|---|---|
| Baris penyimpanan | Total ukuran unduhan selesai, dibanding kapasitas penyimpanan ponsel: "581 MB used of 496 GB" |
| Tab jenis file | Chip yang bisa digeser: All, Images, Videos, Audio, Documents, APK, Archives, Pages (halaman offline), Other. All selalu ada; chip lain hanya muncul bila ada file jenis itu. Chip terpilih: `ledger` dengan tanda centang |
| Jenis | Dari MIME, lalu ekstensi nama file: `image/*`, `video/*`, `audio/*`; dokumen (pdf, Office, OpenDocument, txt, csv, rtf, epub); APK (`application/vnd.android.package-archive`, `.apk`, `.xapk`, `.apks`); arsip (zip, rar, 7z, tar, gz, bz2, xz); halaman (`.mht`, `.mhtml`, `multipart/related`, `.webarchive`); sisanya Other |
| Kelompok tanggal | Judul per hari dengan format tanggal lokal (id "4 Des 2026", en "Dec 4, 2026"), terbaru di atas |
| Baris file | Ikon jenis dalam lingkaran `field`, nama, "ukuran • domain", ⋮ |
| Kartu gambar dan video | File selesai yang bisa dibaca: kartu radius 20 dengan thumbnail 16:9 dari sistem (Android `ContentResolver.loadThumbnail`, iOS `QLThumbnailGenerator`), tombol putar untuk video, lalu nama, "ukuran • domain", ⋮ di bawahnya. Tanpa thumbnail (file hilang, unduhan berjalan): baris biasa |
| Cari | Ikon cari di bar membuka kolom kapsul; menyaring berdasarkan nama file dan domain. Tanpa hasil: "No downloads match" |
| Tetap | Unduhan yang berjalan (status, batal), menu ⋮ (Open, Delete file, Remove from list), tap membuka file, palet BI, terang/gelap mengikuti sistem |

## Bukan tujuan

- Tombol setelan unduhan di bar (Chrome punya; app ini belum punya setelan unduhan).
- Kisi gambar ala galeri. Kartu satu kolom cukup untuk jumlah unduhan yang biasa.
- Memutar video di dalam app. Tap membuka app pemutar sistem, seperti sekarang.

## Pengujian

- Unit: penggolongan jenis (MIME dan ekstensi), kelompok tanggal.
- Android instrumented (`DownloadsTest`): chip hanya untuk jenis yang ada, chip menyaring, judul tanggal, pemisah "•", cari, kartu untuk gambar.
- iOS simulator (`DownloadsTests`): sama.
