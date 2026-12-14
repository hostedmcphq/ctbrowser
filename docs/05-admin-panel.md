# 05 · Admin Panel

Versi 1.1 · 7 Desember 2026 · draf (rebrand CTBrowser, docs/decisions/2026-12-07-rebrand-ctbrowser.md: mirror filter `filters.ctbrowser.com`; versi 1.0 — 3 November 2026)

**Tidak ada panel admin di MVP.** CTBrowser tidak punya backend, akun, iklan, atau konten yang dikurasi (ADR-12). Semua konfigurasi ada di app (dokumen 03 §6.8) dan filter list diambil langsung dari penyedianya (03 §9.1).

Bagian bernomor template blueprint dipertahankan supaya penomoran stabil bila panel ditambahkan.

---

## 1. Stack dan deployment — tidak berlaku di MVP

Bila dibutuhkan (lihat §10), stack default pemilik: Next.js 15 + React 19 di Cloudflare (`@opennextjs/cloudflare`) di belakang Cloudflare Access, shadcn/ui, TanStack Query + Table.

## 2. Autentikasi — tidak berlaku

## 3. Navigasi dan tata letak — tidak berlaku

## 4. Halaman — tidak berlaku

## 5. Komponen bersama — tidak berlaku

## 6. State dan data — tidak berlaku

## 7. Struktur folder — tidak berlaku

## 8. Keamanan — tidak berlaku

## 9. Pengujian — tidak berlaku

## 10. Roadmap

Panel admin baru masuk akal bersama mirror filter `filters.ctbrowser.com` (backlog 08 §8, butir B3). Isi minimal saat itu:

| Halaman | Fungsi |
|---|---|
| Filter sources | Daftar list yang dimirror, status fetch terakhir, ukuran, jumlah aturan, tombol "refresh now" |
| Remote config | JSON yang dibaca app saat startup (maks sekali per 24 jam): list default per locale, `min_supported_version`, sakelar fitur (misal `native_interceptor`) |
| Exceptions | Aturan pengecualian darurat (`@@||situs.example^$document`) bila filter upstream merusak situs populer di Indonesia sebelum upstream memperbaikinya |

Sampai butir B3 diputuskan, ketiga fungsi di atas ditangani dengan rilis app.
