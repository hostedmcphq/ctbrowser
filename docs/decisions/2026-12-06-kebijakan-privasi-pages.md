# 2026-12-06 · Kebijakan privasi di Cloudflare Pages (`bibrowser.pages.dev`)

> Digantikan 7 Desember 2026 oleh docs/decisions/2026-12-07-situs-ctbrowser.md: situs ctbrowser.com dibuat Next.js di `web/ctbrowser`, `tool/make_site.py` dihapus. Proyek Pages `bibrowser` dibiarkan sampai pemilik menutupnya.

Versi 1.2 · 6 Desember 2026 · kebijakan privasi live di `https://bibrowser.pages.dev/privacy` (pemilik: "ya deploy"); ketentuan layanan live di `https://bibrowser.pages.dev/terms` (pemilik: "ya deploy")

Permintaan pemilik: "bisa buatkan privacy policy menggunakan pages.dev cloudflare saja?". Play mewajibkan URL kebijakan privasi untuk Data safety (07 §6.1), dan `browser.billiongroup.net` belum online.

## Keputusan

| | |
|---|---|
| Host | Cloudflare Pages, proyek `bibrowser`, akun Cloudflare pemilik. Host ini sudah direncanakan di 01 (biaya: "halaman statis di Cloudflare Pages/Workers gratis"); yang berubah hanya alamatnya, `*.pages.dev` sebagai pengganti domain sendiri |
| Alamat | `https://bibrowser.pages.dev/privacy` dan `/terms` (en), `/id/privacy` dan `/id/terms` (id). `/` dan `/id` dialihkan ke kebijakan privasi (302) |
| Biaya | 0. Paket gratis Pages: request ke aset statis gratis dan tanpa batas, 500 deploy per bulan, 20.000 file per situs (developers.cloudflare.com/pages/platform/limits, dibaca 6 Desember 2026). Halaman ini tidak memakai Functions, jadi kuota Workers tidak terpakai |
| Isi | Dibuat `tool/make_site.py` dari dua blok teks (en, id) di `docs/marketing/privacy-policy.md` dan `docs/marketing/terms.md` (pemilik: "buatkan saja TOS nya", untuk trader status per app di Play), jadi halaman tidak bisa menyimpang dari dokumen. Tiap halaman menautkan dokumen lainnya di kakinya. Keluarannya, `web/site/`, di-ignore git dan selalu dibuat ulang sebelum deploy |
| Tampilan | Token DESIGN.md (`paper`, `ink`, `ink-muted`, `line`, `ledger`), terang dan gelap mengikuti sistem, Atkinson Hyperlegible Next 400 dan 600 (file yang sama dengan app, dengan `fonts/OFL.txt`). Kolom 40 rem, teks 17 px |
| Privasi halaman | Tanpa skrip, analitik, atau permintaan ke pihak ketiga. `_headers`: CSP `default-src 'none'` (hanya gaya, font, dan gambar dari situs sendiri), `Referrer-Policy: no-referrer`, `nosniff`. Web Analytics Cloudflare tidak dinyalakan |

Keputusan ini murah dibatalkan: URL kebijakan privasi di Play Console bisa diganti kapan saja, app tidak menautkannya, dan `browser.billiongroup.net` bisa dipasang ke proyek Pages yang sama sebagai domain sendiri.

## Deploy

```
python3 -I tool/make_site.py
wrangler pages deploy web/site --project-name bibrowser --branch staging   # preview: staging.bibrowser.pages.dev
wrangler pages deploy web/site --project-name bibrowser --branch main      # live: bibrowser.pages.dev, hanya atas kata pemilik
```

Setelah teks berubah: perbarui tanggal berlaku di kedua bahasa, buat ulang, deploy ke `staging`, lalu ke `main` setelah pemilik setuju.

## Ditinjau lagi bila

- Halaman produk `browser.billiongroup.net` dibuat. Pasang domain itu ke proyek `bibrowser`, lalu ganti URL kebijakan privasi di Play.
- Cloudflare mengubah paket gratis Pages, atau mengumumkan Pages digantikan Workers static assets. Isinya statis, jadi pindah host cukup dengan `wrangler deploy`.
