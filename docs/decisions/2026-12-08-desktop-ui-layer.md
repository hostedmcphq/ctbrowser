# 2026-12-08 · Lapisan UI desktop: TypeScript polos

Versi 1.0 · 8 Desember 2026 · disetujui pemilik ("ok setuju"). Melengkapi ADR-31 (`docs/decisions/2026-12-07-desktop-tauri.md` §3, "Lapisan UI chrome").

```
Assuming: Claude menulis sebagian besar kode UI; desktop butuh ±20 layar seperti Android/iOS plus
strip tab, omnibox, dan menu; aturan proyek "tanpa dependency baru, ukuran datar" tetap berlaku
Decision: lapisan UI chrome app desktop (apps/desktop/ui)
Pick: TypeScript 7.0.2 polos, dikompilasi tsc ke ES module, tanpa bundler dan tanpa runtime; komponen
      sebagai Web Components plus helper DOM/state kecil milik sendiri
Why: nol dependency runtime, sesuai aturan proyek dan pola Android/iOS yang juga tanpa framework UI;
     TypeScript sudah dipakai di web/ctbrowser; webview sistem di tiga OS memuat ES module langsung
Runner-up: Svelte 5.60.2 + Vite 8.4.2, bila layar yang banyak membuat state tulisan tangan jadi sumber bug
Would change if: layar desktop jauh lebih banyak atau lebih dinamis daripada versi ponsel
Revisit when: kode UI di atas ±6.000 baris dengan bug sinkronisasi state berulang; JS chrome di atas
     150 KB; minggu kerja layar (minggu 34) melewati 2× estimasi
Not measured because: kedua pilihan kecil dibanding DMG 4,26 MB, dan chrome dimuat paralel dengan
     halaman pertama sehingga tidak berada di jalur cold start yang diukur gate 4
```

Fakta yang diperiksa 8 Desember 2026 (npm registry, deps.dev, OSV), semuanya terawat dan tanpa advisory:

- typescript 7.0.2 (Apache-2.0)
- svelte 5.60.2 (MIT)
- vite 8.4.2 (MIT)
- @sveltejs/vite-plugin-svelte 7.3.3 (MIT)
