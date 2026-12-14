# 2026-12-07 · Situs ctbrowser.com: Next.js static export di Cloudflare Workers

Versi 1.0 · 7 Desember 2026 · permintaan pemilik: "next js web untuk ctbrowser belum ada, buatkan dan publish", lalu "jgn terus bertanya, ambil keputusan terbaik saya mau tidur dan selesaikan semua". Keputusan di bawah diambil Claude atas izin itu; masing-masing bisa ditolak pemilik.

## Yang diputuskan pemilik

| | |
|---|---|
| Framework | Next.js (pemilik, 7 Desember 2026: "kan kita buat landing nanti menggunakan next js") |
| Tombol utama | "Segera di Google Play", tanpa tautan mati, sampai app terbit di Play |
| Anti-slop | Dipakai saat membangun (mode *during*) |
| Gaya | Situs produk modern sejiwa ublockorigin.com, anti-slop (memori rebrand) |

## Keputusan stack

```
Assuming: situs statis tanpa formulir, akun, atau analitik; en dan id; biaya 0 seperti situs kebijakan privasi sebelumnya; dioperasikan Claude atas perintah pemilik.

Decision: framework dan cara render
Pick: Next.js 16.5.0 (React 19), App Router, output: 'export' (HTML statis)
Why: Pemilik memilih Next.js. Semua halaman berubah hanya saat deploy, jadi export statis cukup dan tidak ada render per request yang ditagih. Kebijakan privasi dan ketentuan dirender dari dokumen yang sama (docs/marketing/*.md) saat build.
Runner-up: HTML dari tool/make_site.py (tanpa JavaScript sama sekali). Menang bila pemilik tidak meminta Next.js, atau bila JavaScript klien Next menjadi masalah.
Would change if: situs butuh konten per request (formulir, login, pencarian di server).
Revisit when: JavaScript klien halaman utama melebihi 250 KB terkompresi, atau build lebih dari 2 menit.
Measured: lihat §Pengukuran.

Decision: host
Pick: Cloudflare Workers, Worker khusus aset statis `ctbrowser-site` dengan custom domain ctbrowser.com dan www.ctbrowser.com di wrangler.jsonc
Why: Akun Cloudflare pemilik sudah memegang zona ctbrowser.com. Custom domain Worker dipasang dari CLI (wrangler membuat record DNS dan sertifikat), sedangkan domain proyek Pages hanya bisa dipasang di dashboard dan pemilik sedang tidur. _headers dan _redirects tetap didukung.
Runner-up: Cloudflare Pages proyek `ctbrowser` (rencana awal di docs/decisions/2026-12-07-rebrand-ctbrowser.md §6). Menang bila custom domain Worker gagal dipasang dari CLI.
Would change if: zona ctbrowser.com ternyata bukan di akun yang sama dengan wrangler.
Revisit when: perlu kode server (Worker script); request ke script dihitung kuota Workers, aset statis tidak.
Cost: 0. "Requests to static assets are free and unlimited" (developers.cloudflare.com/workers/platform/pricing, dibaca 7 Desember 2026). Batas paket gratis: 20.000 file per versi, 25 MiB per file (workers/platform/limits). Tidak ada Worker script, jadi kuota 100.000 request/hari tidak terpakai.
```

## Arah desain (antislop, R-31)

Reading this as: situs produk untuk pengguna Android yang mencari browser tanpa iklan, dalam bahasa visual "alat presisi yang tenang" dari DESIGN.md, dial ENERGY 2 / RHYTHM 2 / MOTION 1.

- ENERGY 2, bukan 1 seperti app: situs harus menyapa orang yang belum kenal CTBrowser, tetapi satu momen berani saja (bukti sebelum/sesudah di halaman demo).
- RHYTHM 2: bagian berganti bentuk sesuai isinya (bukti gambar, daftar definisi, paragraf), tanpa grid kartu.
- MOTION 1: hanya keadaan hover dan fokus. Janji produk adalah ringan; halaman tidak memakai animasi gulir.
- Warna: token DESIGN.md §3 (`paper`, `ink`, `ink-muted`, `line`, `field`, `accent`, `onAccent`). Satu aksen: saffron hanya di angka blokir dan satu kata judul di tema gelap, navy di tema terang.
- Huruf: Space Grotesk Bold untuk judul (font merek, DESIGN.md §4), Atkinson Hyperlegible Next untuk teks (file yang sama dengan app; URL tidak bisa disalahbaca).
- Motif identitas: URL domain-dulu (DESIGN.md §2), domain tebal dan sisanya redup, dipakai untuk menunjukkan parameter pelacak yang dibuang.
- Gambar: tangkapan layar app sungguhan dari StoreShotsTest di Redmi Note 17 Pro, halaman demo Riverside Daily, status bar dipotong. Per bahasa: halaman id memakai tangkapan berbahasa Indonesia.
- Tema: mengikuti sistem (`prefers-color-scheme`), sama seperti pilihan "Sistem" di app. Tanpa tombol tema, supaya halaman tetap jalan tanpa JavaScript.
- Tanpa testimoni, statistik pengguna, atau FAQ: belum ada data nyata (R-17, R-18, R-28).

## Privasi situs

Tanpa analitik, cookie, atau permintaan ke pihak ketiga. Font di-host sendiri (next/font mengunduh Space Grotesk saat build). `public/_headers`: CSP tanpa sumber luar sama sekali (`default-src 'none'`, skrip, gaya, font, dan gambar hanya `'self'`), `Referrer-Policy: no-referrer`, `nosniff`. Skrip inline diizinkan (`'unsafe-inline'`) karena Next menaruh data halaman di skrip inline yang berbeda tiap build; hash per halaman tidak bisa dipasang lewat `_headers` tanpa aturan yang saling bertumpuk. Risikonya kecil: situs statis tanpa masukan pengguna, jadi tidak ada jalan untuk menyisipkan skrip.

## Deploy

```
cd web/ctbrowser
npm ci && npm run build          # out/: HTML, _headers
wrangler deploy                  # Worker ctbrowser-site, custom domain ctbrowser.com dan www
```

`tool/make_site.py` dihapus: halaman kebijakan privasi dan ketentuan sekarang dibuat app Next dari dokumen yang sama. Proyek Pages lama `bibrowser` dibiarkan sampai pemilik menutupnya.

## Pengukuran

7 Desember 2026, MacBook (Apple silicon), Next.js 16.5.0 dengan Turbopack, TypeScript 7.0.2, Node 26.13.1:

| | Angka | Patokan |
|---|---|---|
| Build `next build` | ± 3 s (compile 1 s, TypeScript 1 s, 10 halaman statis) | revisit > 2 menit |
| JavaScript klien halaman utama | 6 file, 572 KB mentah, 176 KB gzip -9 (runtime React dan Next untuk hidrasi; halaman tidak memakainya, semua isi ada di HTML) | revisit > 250 KB gzip |
| HTML halaman utama | 32,7 KB, 7,6 KB gzip | |
| Gambar | 3 tangkapan layar per bahasa, WebP 720 × 1492, 45–60 KB masing-masing; hanya gambar pertama dimuat langsung | |

Dicek di `wrangler dev` dan di produksi: `/`, `/privacy`, `/terms`, `/id`, `/id/privacy`, `/id/terms` 200; alamat yang tidak ada 404 dengan halaman 404; `/id/` dialihkan ke `/id`; CSP terkirim. Playwright: desktop 1280 dan ponsel 390 px, terang dan gelap, tanpa overflow horizontal, tanpa galat konsol, fokus keyboard terlihat, semua tautan menuju halaman yang ada.

## Delivery Gate antislop (7 Desember 2026)

- Hard Gate: tanpa em dash (dicek di semua HTML keluaran); tanpa overflow di 390 px; angka hanya 2.926 KB (size_report) dan 10 request (store shot) dengan sumbernya; tanpa testimoni, FAQ, atau statistik pengguna; logo dan wordmark dari aset merek yang sudah disetujui; navigasi hanya ke halaman yang ada; kontras dari DESIGN.md §3 (teks redup 5,5 dan 7,3); "Segera di Google Play" adalah status dengan TODO, bukan tombol; fokus terlihat dan skip link; tema mengikuti sistem dan keduanya dicek; dibangun dan diklik.
- Purpose-Gate: tanpa gradien, glow, glassmorphism, ikon dekoratif, atau pola latar; satu pil (badge jumlah blokir, motif app); bayangan tidak dipakai; Space Grotesk karena font merek yang disetujui pemilik, bukan bawaan AI.
- Liveliness: dial ENERGY 2 / RHYTHM 2 / MOTION 1; satu fokus per layar (judul di hero, pasangan tangkapan layar, angka 2.926); satu aksen saffron; motif URL domain-dulu dan badge jumlah blokir.

## Versi 2.0 · 14 Desember 2026: situs sinematik

Permintaan pemilik: situs dirombak dalam semangat spacering.net (3D yang digerakkan scroll), tidak sama persis dan lebih modern, dengan warna, teks dan pola dari CTBrowser; lebih banyak halaman (pemblokir iklan, keamanan, privasi, fitur, unduhan) karena app lintas platform; "rapikan semua dan buat professional, modern dan premium lalu kerjakan webnya"; lalu "setelah semua selesai deploy langsung saja". Desain: [docs/superpowers/specs/2026-12-14-landing-sinematik-design.md](../superpowers/specs/2026-12-14-landing-sinematik-design.md), rencana: [docs/superpowers/plans/2026-12-14-landing-sinematik.md](../superpowers/plans/2026-12-14-landing-sinematik.md). Mockup lokal tetap di `spikes/landing-mockup/` dan tidak di-commit.

Yang berubah dari versi 1.0:

- Dial antislop menjadi ENERGY 3 / RHYTHM 2 / MOTION 3. Gerak adalah isi situs: setiap bab punya set piece three.js yang bereaksi pada scroll per frame. Seluruh situs gelap (tidak lagi mengikuti tema sistem) karena adegan 3D dirancang di atas `paper` gelap.
- Peta situs: `/`, `/ad-blocker`, `/security`, `/private-browsing`, `/features`, `/download`, `/privacy`, `/terms`, dan yang sama di bawah `/id`. Slug berbahasa Inggris di kedua bahasa. `/privacy` tetap URL kebijakan privasi untuk Play.
- Menu atas dengan burger di bawah 64rem (Escape menutup dan mengembalikan fokus), footer empat kolom, tombol Unduh ke `/download`.
- Paket baru: `three@0.187.0` dan `@types/three@0.187.0` (dev), `lenis@1.3.30` untuk scroll halus (dilewati saat reduced motion). Semua MIT, tanpa advisory saat dicek.
- Tier: `full` (DPR maksimal 1,75, bloom setengah resolusi), `lite` (layar di bawah 900 px, 4 core atau kurang, memori 3 GB atau kurang: DPR 1,25, partikel lebih sedikit), `poster` (reduced motion, Save-Data, atau tanpa WebGL2: tanpa canvas, demo DOM di keadaan akhirnya). `?tier=` memaksa tier untuk pengujian. Bila frame lambat, kualitas turun sendiri; bila WebGL gagal, halaman jatuh ke poster.
- Teks di halaman topik: setelah hero, adegan didorong ke belakang (campuran 0,95 ke warna `paper`, 0,72 untuk lorong keamanan yang hanya garis gelap) supaya teks tetap terbaca di atas set piece.
- Ponsel: panel bab berlatar padat di bawah adegan. Bab "halaman yang sama, dua kali" menahan panelnya di bawah layar supaya slider dan ponsel yang digerakkannya terlihat bersamaan.

### Pengukuran 2.0

14 Desember 2026, MacBook (Apple silicon), Next.js 16.5.0 dengan Turbopack, Node 26:

| | Angka | Patokan |
|---|---|---|
| Halaman statis | 20 | |
| JavaScript awal halaman utama | 8 file, 183 KB gzip -9; produksi versi 1.0 diukur hari yang sama 176 KB, jadi naik 7,7 KB (Lenis dan Stage) | revisit > 250 KB gzip |
| Chunk adegan (three dan modul adegan) | 666 KB mentah, 169 KB gzip -9, dimuat saat browser idle, tidak dimuat di tier poster | maksimal 200 KB gzip |
| Uji murni (`node --test lib/scene/`) | 5 lulus: pemetaan scroll `where()` dan pemilihan tier `pickTier()` | |

Dicek di `wrangler dev`: 16 rute 200, `/nope` 404 dengan halaman 404, CSP tidak berubah. Playwright: desktop 1440 tier full untuk halaman utama dan lima halaman topik tanpa galat konsol dan tanpa overflow; ponsel 390 tier lite tanpa overflow (grid daftar definisi diberi `minmax(0, 1fr)` supaya URL panjang tidak melebarkan halaman), burger buka dan tutup dengan Escape; tier poster tanpa canvas dan slider menggerakkan ponsel DOM; tanpa em dash di HTML keluaran; semua tautan internal 200 dan semua anchor ada.

### Delivery Gate antislop 2.0

- Hard Gate: angka tetap hanya 2.926 KB (size_report) dan 10 request (store shot) dengan sumbernya; status toko "Segera" tanpa tautan palsu (TODO pemilik di `lib/topics.tsx`); klaim per platform mengikuti fakta app ("Tidak tersedia di Linux" dan sejenisnya); tanpa testimoni, FAQ, atau statistik pengguna; IP contoh dari blok dokumentasi RFC 5737; setiap kontrol berfungsi (slider, sakelar lembar situs, pilihan level).
- Purpose-Gate: glassmorphism hanya di bar atas; glow hanya bloom dengan kekuatan 0,5 dan kilatan lubang kunci; tanpa gradien teks atau pola latar dekoratif.
- Liveliness: satu set piece per bab, satu aksen saffron, motif URL domain-dulu dan badge jumlah blokir tetap dipakai.
