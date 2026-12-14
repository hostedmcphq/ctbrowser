# ctbrowser.com sinematik, multi-halaman · desain

Versi 2 · 14 Desember 2026. Menggantikan versi 1 (satu halaman, satu objek 3D, bar omnibox).

Riwayat permintaan pemilik, 14 Desember 2026:
- "kita perlu rombak web landing seperti https://spacering.net/ ... jangan di buat sama persis buat lebih modern lagi"
- Memilih arah "A" (3D sungguhan dengan three.js), dengan syarat "warna, teks dan pattern berdasarkan project kita".
- "buat mockup html lokal dulu biar ada revisi", lalu mockup di `spikes/landing-mockup/`.
- Revisi atas mockup:
  - "masa cuma 1 three js nya buat lebih modern, buruk sekali web nya"
  - "mana menu fitur page, security dll? buat lebih banyak page"
  - "downloads page dll juga ada karena kita cross platform"
- Persetujuan: "rapikan semua dan buat professional, modern dan premium lalu kerjakan webnya".

Reading this as: situs produk lintas platform untuk orang yang mencari browser tanpa iklan. Bahasa visual merek CTBrowser dibawa ke dunia 3D yang digerakkan scroll: C navy yang memeluk lubang kunci saffron, URL domain-dulu, dan badge jumlah blokir. Dial ENERGY 3 / RHYTHM 2 / MOTION 3.

## 1. Maksud

ctbrowser.com adalah halaman yang dibuka orang dari listing toko dan dari URL kebijakan privasi. Pemilik ingin situs itu terasa premium dan modern, setara spacering.net, tanpa meniru tampilannya.

Situs yang terasa premium menaikkan kepercayaan pada app kecil dari pembuat yang belum dikenal. Karena CTBrowser dibuat untuk Android, iOS, macOS, Windows dan Linux, situs juga perlu menu, halaman per topik, dan halaman unduh.

## 2. Sasaran, bukan sasaran, anti-sasaran

Sasaran:
- Halaman utama berupa perjalanan 3D. Satu dunia WebGL, dan kamera terbang di antara set piece saat halaman di-scroll:
  - logo kunci
  - ponsel dengan perisai yang menghancurkan iklan
  - pelacak yang benangnya diputus
  - menembus lubang kunci ke terowongan
  - mesin WebView
  - brankas privasi
  - kembali ke logo
- Lima halaman topik, masing-masing dengan set piece 3D sendiri: Pemblokir iklan, Keamanan, Penjelajahan pribadi, Fitur, Unduh.
- Menu di bar atas pada setiap halaman, footer lengkap, en (`/…`) dan id (`/id/…`).
- Semua teks adalah HTML biasa (SEO, pembaca layar, terjemahan). Setiap animasi menunjukkan fitur yang benar-benar ada, dengan angka yang benar-benar diukur.

Bukan sasaran:
- Tombol unduh sungguhan. Semua platform berstatus "Segera" sampai rilis di toko. Status itu bukan tautan mati (TODO pemilik tetap ada).
- Akun, formulir, analitik, atau permintaan ke pihak ketiga.

Anti-sasaran (gagal walau berjalan):
- Terlihat seperti spacering versi lain: angkasa biru-ungu, nebula, bintang, label monospace huruf besar, dial HUD.
- Halaman berat di ponsel murah, padahal janji produknya "di bawah 3 MB". Ponsel lemah, Save-Data, dan reduced motion harus mendapat halaman yang cepat dan lengkap.
- Klaim, angka, atau fitur karangan (antislop C-5, R-36), termasuk menyebut platform lain sudah tersedia.

## 3. Batasan

- Situs tetap Next.js 16.5 dengan static export di `web/ctbrowser`, dilayani Worker statis `ctbrowser-site`.
- CSP tidak dilonggarkan. Aset, font, tekstur dan skrip semuanya dari situs sendiri.
- `/privacy` tetap kebijakan privasi, karena itu URL yang dipakai Play. `/terms` tetap ketentuan layanan.
- Antislop berlaku:
  - tanpa em dash (R-02)
  - mobile sempurna (R-03)
  - glass hanya di satu elemen (R-10)
  - glow dibatasi (R-13)
  - setiap kontrol berfungsi (R-26)
  - klik satu per satu sebelum serah (R-35)
- Deploy produksi menunggu pemilik melihat pratinjau lokal.

## 4. Pendekatan

| | Pendekatan | Untung | Rugi |
|---|---|---|---|
| **A (dipilih pemilik)** | 3D sungguhan dengan three.js, beberapa set piece | Sinematik, interaktif, tajam di semua layar, bereaksi pada scroll per frame | JS tambahan sekitar 170 KB gzip yang dimuat setelah halaman tampil, berat di GPU murah, perlu jalur poster |
| B | SVG, CSS dan Canvas 2D tanpa library | Ringan | Jauh dari yang pemilik minta |
| C | Video render Blender yang diputar ikut scroll | Tampilan film | Aset 2 sampai 6 MB, buram saat di-scrub, tidak interaktif |

Versi 1 (satu objek 3D, satu halaman) ditolak pemilik setelah melihat mockup. Versi 2 memakai banyak set piece dan banyak halaman.

Dependensi (no-regret-stack, tingkat murah, dicek 14 Desember 2026):
- `three@0.187.0`: MIT, tanpa advisory. Instalasinya besar, tetapi yang dikirim hanya modul yang dipakai.
- `@types/three@0.187.0`: untuk dev.
- `lenis@1.3.30`: MIT, terawat, tanpa advisory.

Lenis dipakai untuk scroll halus dengan roda mouse dan trackpad. Di layar sentuh scroll tetap bawaan browser (bawaan Lenis), dan dimatikan saat reduced motion.

## 5. Bahasa visual dari proyek kita

Warna memakai token gelap DESIGN.md §3, tanpa warna baru.

| Token | Nilai | Peran |
|---|---|---|
| `paper` | `#0E141D` | Latar halaman dan ruang adegan |
| `navy` | `#0F1A2B` | Badan C 3D, teks di atas tombol terang |
| `field` | `#1A212C` | Kartu UI app, kapsul |
| `line` | `#252D38` | Garis kartu dan pemisah |
| `ink` | `#E7EAEF` | Teks utama, domain di URL, tombol utama |
| `ink-muted` | `#9AA3B0` | Path URL, keterangan, garis heksagon perisai |
| `saffron` | `#F5B301` | Hanya "CTBrowser bertindak": cahaya lubang kunci, kilat blokir, potongan benang pelacak, badge jumlah, satu frasa di judul hero, tanda centang |
| `alert` | `#F2B8B5` | Hanya pelacak (warna error di app) |

Aturan pakai:
- Saffron tidak dipakai untuk tombol atau dekorasi.
- Seluruh situs gelap, termasuk privasi dan ketentuan. Ini keputusan Claude.
  - Alasannya, saffron di atas putih hanya 1,85:1, dan bar serta footer baru dipakai di semua halaman.
  - Satu tema berarti satu set nilai kontras yang diuji.

Tipografi:
- Judul: Space Grotesk 700 (font wordmark).
- Teks: Atkinson Hyperlegible 400 dan 600 (font app).
- Tanpa font baru, tanpa monospace, tanpa label huruf besar yang direnggangkan (R-06).

Pola identitas:
1. **Logo kunci 3D.** Path SVG yang sama dengan ikon launcher (`lib/brand.tsx`) di-extrude: C navy logam dengan clearcoat, dan lubang kunci saffron yang memancarkan cahaya.
2. **URL domain-dulu** (DESIGN.md §2). Penanda di atas judul berbentuk `ctbrowser.com/ad-blocker`, dengan domain tebal dan path redup. Penanda itu adalah tautan sungguhan ke halaman topiknya. Pola yang sama dipakai di log request dan animasi parameter pelacak.
3. **Badge jumlah blokir.** Kapsul saffron dengan angka navy, seperti di app.
4. **Kartu UI app.** Lembar situs, pengaturan keamanan, dan tab, digambar ulang di HTML dan CSS dari layar dan string app. Kartu ini bukan ilustrasi karangan.

## 6. Peta situs

Path halaman sama untuk kedua bahasa, mengikuti pola `/id/privacy` yang sudah ada, jadi pindah bahasa selalu ke halaman yang sama.

| Halaman | en | id | Set piece 3D |
|---|---|---|---|
| Beranda | `/` | `/id` | Perjalanan penuh (§7) |
| Pemblokir iklan | `/ad-blocker` | `/id/ad-blocker` | Ponsel dengan perisai heksagon. Iklan dari halaman demo terbang dan pecah, badge naik sampai 10 |
| Keamanan | `/security` | `/id/security` | Lubang kunci besar. Scroll membawa kamera menembusnya ke terowongan cincin C |
| Penjelajahan pribadi | `/private-browsing` | `/id/private-browsing` | Brankas: ponsel di bawah kubah, ikon histori, bookmark dan pengaturan mengorbit di dalam, request dari luar meluncur di permukaan kubah |
| Fitur | `/features` | `/id/features` | Kartu tab dari tangkapan layar app terbang dari awan ke grid 3×3 |
| Unduh | `/download` | `/id/download` | Laptop dengan app desktop dan ponsel dengan app Android di lantai cermin |
| Kebijakan privasi | `/privacy` | `/id/privacy` | Tanpa adegan (halaman bacaan) |
| Ketentuan | `/terms` | `/id/terms` | Tanpa adegan |

Bar atas:
- Isi bar:
  - logo dan wordmark ke beranda
  - menu lima halaman topik (`aria-current` pada halaman aktif)
  - pindah bahasa
  - tombol "Unduh"
- Bar transparan di atas hero. Setelah scroll 40 px bar menjadi pekat dengan blur. Itu satu-satunya elemen glass.
- Di bawah 64rem menu pindah ke burger. Lembarnya ditutup dengan Escape, klik tautan, atau tombol yang sama.

Footer berisi kolom Produk (lima halaman), Legal (privasi, ketentuan), Bantuan (support@billiongroup.net), pindah bahasa, dan ucapan terima kasih untuk daftar filter.

## 7. Beranda: perjalanan

Satu `<canvas>` `position: fixed` di belakang konten, `aria-hidden`. Set piece ditempatkan sepanjang sumbu -z.

Setiap bab adalah `<section>` tinggi dengan panel teks yang menempel (sticky) di kiri atau kanan. Kamera memakai pose per bab. Penerbangan panjang di antara bab memakai titik bantu (Catmull-Rom), supaya kamera memutari benda, tidak menembusnya.

| # | Bab | Adegan | Elemen HTML |
|---|---|---|---|
| 0 | Hero | Logo kunci berputar masuk saat halaman dibuka, lalu menyala | Penanda platform, judul, lead, tombol Unduh dan "Lihat cara kerjanya", fakta |
| 1 | Iklan | Ponsel dengan tangkapan layar app. 10 iklan dari halaman demo menabrak perisai heksagon dan pecah jadi serpihan berwarna iklannya. Riak saffron muncul di titik tabrak. Layar berganti dari halaman beriklan ke halaman bersih | Kartu lembar situs. Badge dan baris log menyala sesuai tabrakan. Saklar "Blokir iklan di situs ini" benar-benar mematikan perisai, dan iklan lalu mendarat di layar |
| 2 | Bukti | Ponsel menghadap depan. Garis pindai saffron memutar ulang blokir mati lalu menyala | Penggeser yang mengatur layar yang sama dan menahannya sampai halaman di-scroll lagi |
| 3 | Pelacak | Lima pelacak bernama (gtag.js, beacon.js, pixel.gif, stats.gif, ?fbclid=) menarik data lewat benang alert. Benang putus satu per satu dengan percikan saffron | URL dengan `?fbclid=…` yang dicoret lalu hilang |
| 4 | Keamanan | Kamera menembus lubang kunci (layar sesaat penuh cahaya saffron), lalu masuk terowongan cincin C dengan lampu saffron | Daftar pengaturan keamanan dengan demo mikro per baris |
| 5 | Ukuran | Kisi besar Android System WebView. Logo kecil CTBrowser masuk dan menyalakannya | 2.926 KB dihitung naik sekali, sumber pengukuran di bawahnya |
| 6 | Privasi | Brankas | Daftar centang dan tautan ke halaman pribadi |
| 7 | Sisanya | Kembali ke logo, adegan meredup | Daftar fitur yang menaut ke `/features#…`, kartu penutup "Satu browser, di setiap perangkat Anda" dengan tombol ke halaman unduh |

Kejadian diskret (tabrakan iklan ke-n, benang ke-n putus) ditaruh di titik kemajuan yang tetap. Scroll ke atas memutar balik keadaan, dan badge selalu sesuai posisi scroll.

## 8. Halaman topik

Pola yang sama di setiap halaman topik:
1. Hero setinggi layar: panel teks di kiri dan set piece di kanan (di ponsel di atas). Set piece bergerak dengan jam, lalu dengan scroll.
2. Blok bergantian teks dan kartu UI app (kiri-kanan, lalu dibalik). Adegan meredup ke belakang saat blok lewat, jadi kontras teks tidak bergantung pada adegan.
3. Grid detail tiga kolom dengan garis 1 px, bukan kartu berbayang.
4. Penutup: tautan ke halaman topik berikutnya dan ke halaman unduh.

Isi per halaman hanya dari fitur yang ada di build rilis. Sumbernya string app (Android `strings.xml`, iOS, desktop `i18n`), listing Play, dan kebijakan privasi. Fitur yang hanya ada di sebagian platform disebut platformnya.

Halaman Unduh:
- Satu kartu per platform: Android, iOS, macOS, Windows, Linux.
- Isi kartu:
  - toko atau paket (Google Play, App Store, Mac App Store, Microsoft Store, .deb dan AppImage)
  - versi OS minimum, dari konfigurasi build
  - mesin halaman: Android System WebView, WKWebView, WebView2, WebKitGTK
  - status "Segera"
- Di bawahnya: apa yang sama di semua platform, dan ukuran unduhan Android yang terukur. Ukuran platform lain belum diukur, jadi tidak disebut.

## 9. Cara adegan digerakkan

- Fungsi `where()` mengubah posisi scroll menjadi kemajuan tiap bab dan langkah di antara dua bab. Fungsi ini murni, jadi diuji dengan `node --test`.
- Satu modul `world` dipakai semua halaman. Isinya:
  - renderer dengan NeutralToneMapping
  - lingkungan studio buatan sendiri (PMREM dari softbox, tanpa file HDR)
  - bloom lembut untuk cahaya yang bermakna
  - vignette dan grain tipis
  - kamera yang bisa menggeser subjek ke kiri atau kanan teks tanpa memindahkan subjek
- Set piece adalah modul terpisah (`mark`, `phone`, `ads`, `trackers`, `tunnel`, `engine`, `vault`, `devices`, `tabs`), masing-masing dengan `update()` yang menerima kemajuan dan waktu.
- Tangkapan layar di adegan memakai gambar per bahasa (`/shots/en`, `/shots/id`). Label di adegan digambar dengan font halaman setelah `document.fonts.ready`.
- Render berhenti saat tab tersembunyi.

## 10. Kinerja dan jalur cadangan

| Tingkat | Kapan | Isi |
|---|---|---|
| `full` | WebGL2 ada, layar lebar, perangkat cukup kuat | Semua, DPR maks 1,75, bloom setengah resolusi |
| `lite` | Layar sempit, CPU 4 inti atau kurang, atau memori 3 GB atau kurang | Partikel lebih sedikit, DPR maks 1,25, bloom 0,35 resolusi |
| `poster` | Tanpa WebGL2, `prefers-reduced-motion`, atau Save-Data | Tanpa WebGL. Logo diam dengan cahaya lubang kunci (CSS dan SVG). Kartu UI dan demo mikro langsung di keadaan akhir. Penggeser bukti tetap bekerja di atas dua gambar |

- Turun otomatis: bila frame lambat di 3 detik pertama, DPR diturunkan ke 1.
- Modul adegan dimuat dengan `import()` saat browser senggang, setelah halaman tampil. Teks tidak menunggu apa pun.
- `?tier=full|lite|poster` memaksa tingkat untuk pengujian.

Anggaran yang diukur sebelum serah:
- Chunk adegan (three dan modul kita) maksimal 200 KB gzip, dimuat terpisah dari JS halaman.
- JS awal halaman maksimal 10 KB gzip di atas sekarang, ditambah Lenis.
- Gambar baru (tangkapan desktop dan iklan demo) maksimal 120 KB per file.

## 11. Teks dan bahasa

- Teks semua halaman ada di `lib/copy.ts` (dan modul copy per halaman bila terlalu panjang), dalam en dan id.
- Sumber klaim:
  - listing Play
  - kebijakan privasi
  - string app ketiga platform
  - konfigurasi build (versi OS minimum)
  - pengukuran 7 Desember 2026 (2.926 KB, 10 request di halaman demo)
- Tanpa em dash.
- Contoh IP memakai rentang dokumentasi RFC 5737 (`203.0.113.42`), bukan IP siapa pun.

## 12. Aksesibilitas

- Semua isi ada di HTML. Canvas `aria-hidden`.
- Satu h1 per halaman, lalu h2 per bab atau blok.
- Fokus terlihat (garis saffron), target sentuh minimal 44 px, skip link.
- Saklar lembar situs adalah `<input type="checkbox" role="switch">` dan penggeser bukti adalah `<input type="range">` sungguhan.
- Kontras teks diukur di atas panel. Di ponsel panel punya latar pekat, dan di desktop ada bayangan sisi.

## 13. Verifikasi

- `node --test` untuk `where()` dan pemilihan tingkat.
- `npm run build` bersih.
- Playwright di pratinjau lokal, desktop 1440 dan ponsel 390:
  - tiap halaman, tiap tingkat
  - tanpa galat konsol, tanpa overflow horizontal
  - setiap tautan menu dan footer
  - pindah bahasa
  - saklar dan penggeser
  - burger
  - laporan klik satu per satu (R-35)
- Ukuran chunk sesuai §10.
- Header dan CSP tetap. `/privacy`, `/terms` dan 404 tetap seperti sekarang.

## 14. Keputusan Claude yang bisa ditolak pemilik

- Path halaman memakai nama Inggris untuk kedua bahasa (`/id/ad-blocker`), mengikuti `/id/privacy`.
- Seluruh situs gelap, termasuk privasi dan ketentuan.
- Lenis untuk roda mouse dan trackpad saja.
- Jalur poster tanpa gambar, hanya CSS dan SVG.
