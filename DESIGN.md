# DESIGN.md · CTBrowser

Status: disetujui pemilik 3 November 2026 (mockup "CTBrowser UI"); revisi omnibox 3 November 2026 atas permintaan pemilik (lebih ringkas, gaya kapsul); revisi bar 3 November 2026 atas permintaan pemilik (satu baris di atas, mengikuti contoh Chrome dari pemilik); 2 Desember 2026 UI pindah ke View native Android (ADR-24) dengan arah visual yang sama, dan standar kelengkapan serta kerapian dinaikkan ke tingkat browser utama (§1, docs/09 §11); 7 Desember 2026 merek baru CTBrowser, arah **A · Kunci** pilihan pemilik ("ubah brand total jgn sama seperti BI", lalu "A bagus"; docs/decisions/2026-12-07-rebrand-ctbrowser.md): §1, §3, §4, §7 dan §9 ditulis ulang, tata letak dan fitur tetap; 7 Desember 2026 lembar situs dua tingkat dan halaman tab baru dengan tanda merek, suara, dan kartu minggu sejak hari pertama, atas permintaan pemilik ("dropdown ssl bisa di buat double agar tidak terlalu besar modal nya muncul, jadi lebih minimalis dan tetap modern, lalu ubah into home lebih modern lagi bukan hanya button seperti itu"), §5 dan §7; lalu Welcome baru dan splash tanpa petak putih ("intro blm di ubah? buat splash icon png jg karena sekarang background putih jelek lihatnya"), §7. Arah ini ditulis oleh AI atas permintaan pemilik ("modern, minimalis, premium, profesional"); arah buatan AI cenderung ke selera default AI, jadi setiap pilihan di bawah diberi alasan yang bisa ditolak satu per satu.

Dial: ENERGY 1 / RHYTHM 1 / MOTION 2

Reading this as: aplikasi browser Android untuk pengguna global di ponsel kelas bawah sampai menengah yang memasang browser demi halaman tanpa iklan, dalam bahasa visual "alat presisi yang tenang", dial ENERGY 1 / RHYTHM 1 / MOTION 2.

---

## 1. Identitas

CTBrowser adalah alat, bukan tontonan. Mereknya bicara soal privasi: huruf C yang memeluk lubang kunci, navy yang tenang dengan satu kilat saffron. Isinya adalah halaman web orang lain; chrome browser harus mundur. Kesan premium tidak datang dari dekorasi, tetapi dari tiga hal yang bisa dirasakan: teks URL yang mustahil salah baca, angka iklan terblokir yang terasa hidup, dan gerak yang menjawab sentuhan tanpa menunda.

Satu tempat untuk berani: **badge jumlah blokir di omnibox**, bidang navy dengan angka saffron (terbalik di tema gelap). Sisanya diam dan disiplin.

Standar kerapian (permintaan pemilik 2 Desember 2026: profesional, selengkap Chrome): setiap fitur browser utama Android ada dan bekerja dengan pola yang sudah dikenal (menu ⋮, tekan lama untuk menu konteks, usap untuk menutup, snack bar dengan Undo); setiap layar punya keadaan kosong, memuat, dan gagal; ritme baris dan sela sama di semua layar (docs/10 §2.3); tidak ada sakelar untuk fitur yang belum bekerja. Patokannya kelengkapan dan konsistensi Chrome, bukan tampilannya: tanpa merek, warna, atau aset Chrome.

## 2. Motif identitas: URL domain-dulu

Omnibox menampilkan domain terdaftar (`kompas.com`) dengan bobot tebal dan warna teks utama; subdomain dan path dalam warna redup; skema `https://` tidak ditampilkan. Ini dipakai di omnibox, kartu tab, saran, history, dan bookmark.

Alasan: anti-phishing. `paypa1-secure.com/paypal` terbaca sebagai domain `paypa1-secure.com`, bukan "paypal". Motif ini fungsional sekaligus menjadi ciri visual yang berulang di setiap layar.

## 3. Warna

Maksimal 2 warna inti + 1 aksen (R-29). Netral tidak dihitung.

| Token | Terang | Gelap | Peran | Alasan |
|---|---|---|---|---|
| `paper` | `#F4F5F7` | `#0E141D` | Latar chrome dan layar app | Abu kebiruan, serasi dengan navy; bukan putih murni, mengurangi silau di layar OLED murah |
| `ink` | `#0F1A2B` | `#E7EAEF` | Teks utama, domain di URL | Navy merek sebagai warna teks; kontras 16,0 (terang) dan 15,3 (gelap) terhadap `paper` |
| `ink-muted` | `#5B6472` | `#9AA3B0` | Path URL, keterangan | Kontras terukur: 5,5 dan 7,3 terhadap `paper`; 4,9 dan 6,3 terhadap `field` |
| `line` | `#DADDE3` | `#252D38` | Garis pemisah toolbar, outline kartu tab | Struktur, bukan dekorasi |
| `field` | `#E6E9EE` | `#1A212C` | Isi omnibox dan kotak input | Satu tingkat di atas `paper` tanpa bayangan |
| **`accent`** | `#0F1A2B` navy | `#F5B301` saffron | Badge jumlah blokir, garis progress, aksi utama, track sakelar yang hidup, chip terpilih | Pasangan navy dan saffron dari ikon; di tema gelap dibalik. Kontras 16,0 dan 10,0 terhadap `paper` |
| `onAccent` | `#F5B301` saffron | `#0F1A2B` navy | Isi bidang `accent`: angka badge, teks tombol, kenop sakelar | 9,4 terhadap `accent` di kedua tema |
| `accentPill` | `#D0D4DB` | `#303028` | Kapsul penghitung | `accent` 10 % di atas `field` |
| `alert` | `#B3261E` | `#F2B8B5` | Peringatan sertifikat, situs berbahaya | Fungsional (status), bukan bagian palet merek; kontras 6,0 dan 10,8 |
| `disabled` | `#AEB4BC` | `#5A6370` | Kontrol yang tidak bisa dipakai | Tidak pernah untuk teks |
| `incognito` | `#2B2D31` toolbar, teks `#E7EAEF` | sama | Toolbar tab incognito | Pembeda mode yang tidak bisa terlewat, tetap gelap di tema terang; bukan bagian merek |

Akibat yang disengaja: di tema terang `accent` sama dengan `ink`, jadi tombol teks seperti "Ad blocking settings" berwarna navy tebal dan dikenali sebagai tombol dari posisi dan ripple-nya. Saffron di atas putih hanya 1,85:1, jadi saffron tidak pernah dipakai sebagai teks di tema terang.

Tema: mengikuti sistem, dengan pilihan Terang / Gelap / Sistem di Pengaturan (R-21). Kedua tema wajib lulus kontras (R-34).

Perilaku tema lintas platform untuk audit:
- **Sistem:** saat OS beralih Terang/Gelap ketika browser masih terbuka, chrome browser ikut berubah tanpa pengguna menghentikan aplikasi. Android menerima perubahan `uiMode`, membandingkan palet baru, lalu membuat ulang Activity agar chrome dan WebView memakai tema yang sama. iOS memakai appearance sistem (`overrideUserInterfaceStyle = .unspecified`) dan warna dinamis UIKit. Desktop mengikuti `prefers-color-scheme` WebView; tema tetap dan Sistem berasal dari setelan aplikasi.
- **Terang/Gelap tetap:** perubahan sistem tidak boleh mengubah pilihan eksplisit. Perubahan pilihan di setelan aplikasi diterapkan segera.
- **Konten situs:** pergantian tema chrome tidak sama dengan memaksa semua situs menjadi gelap. Di Android, penggelapan halaman tanpa gaya gelap dikendalikan terpisah oleh setelan "Dark mode for sites".
- **Pemeriksaan:** uji kedua arah Sistem (Terang → Gelap dan Gelap → Terang) tanpa force-stop; ulangi dengan pilihan Terang dan Gelap tetap untuk memastikan keduanya tidak mengikuti perubahan OS.

## 4. Tipografi

Satu keluarga: **Atkinson Hyperlegible Next** (Braille Institute, lisensi OFL), dua berat saja: 400 dan 600.

Alasan: font ini dirancang supaya karakter yang mirip tetap berbeda (`l` / `I` / `1`, `O` / `0`, `rn` / `m`). Di browser, itu langsung berarti URL yang tidak bisa dipalsukan secara visual. Bentuknya yang sedikit tidak biasa juga membedakan CTBrowser dari browser lain yang memakai Roboto/SF. Biaya ukuran dibatasi: dua file statis, subset Latin + Latin Extended + Vietnam; target ≤ 120 KB di APK, diukur dengan `tool/size_report.py`. Bila melebihi 150 KB, keputusan ini ditinjau ulang.

Skala (dp/line-height), rasio 1,2:

| Gaya | Ukuran | Berat | Pakai |
|---|---|---|---|
| `title` | 22 / 28 | 600 | Judul layar (Pengaturan, Tab, Riwayat) |
| `body` | 16 / 24 | 400 | Daftar, isi |
| `url` | 16 / 22 | 600 domain + 400 sisanya | Omnibox |
| `label` | 14 / 20 | 600 | Tombol, judul kartu tab |
| `caption` | 13 / 18 | 400 | Keterangan, waktu |
| `count` | 13 / 16 | 600, angka tabular | Penghitung blokir |

Tanpa huruf kapital semua, tanpa label di atas judul, tanpa monospace.

**Font merek: Space Grotesk Bold** (OFL), hanya untuk wordmark, grafis store, dan situs ctbrowser.com. Di app wordmark tampil sebagai path vektor (`tool/make_wordmark.py`), jadi file fontnya tidak ikut dibundel. Teks app tetap Atkinson: Space Grotesk tidak membedakan `l` dan `I` sejelas Atkinson, dan di URL itu soal keamanan.

## 5. Tata letak

Chrome satu baris di atas layar (revisi pemilik, mengikuti Chrome; pilihan atas/bawah menyusul di Pengaturan Fase 3, ADR-19). Tetap, tidak disembunyikan saat menggulir: animasi sembunyi mengubah ukuran WebView tiap frame (ADR-21).

```
┌──────────────────────────────┐
│ ⌂ (🔒 kompas.com      ◖12◗) + ⋮│  ← beranda, omnibox, tab baru, menu; tinggi 52 dp
├──────────────────────────────┤  ← garis 1 dp `line`; progress `accent` 2 dp menimpanya
│                              │
│        halaman web           │
│                              │
└──────────────────────────────┘
```

- Omnibox: field tinggi 40 dp, radius 12 (revisi pemilik 20 Desember 2026: "fokus color nya jangan terlalu tebal dan round corner jangan terlalu banyak"; sebelumnya kapsul radius 20). Isi saat diam: satu tombol situs di kiri lalu host saja tanpa path (docs/decisions/2026-12-07-omnibox-satu-tombol.md). Tombol situs: ikon tune redup untuk https aman; ikon peringatan `alert` untuk http atau sertifikat bermasalah; jumlah blokir halaman ini sebagai badge kecil `accent` di sudut ikon (maksimal "99+", tidak tampil bila 0 atau blokir mati untuk situs). Ketuk membuka satu lembar situs dalam dua tingkat (revisi pemilik 7 Desember 2026: lembar yang muncul tidak terlalu besar). Tingkat pertama, ringkas: domain; koneksi sebagai satu baris (ikon dan nama keadaannya, chevron); baris "Block ads on this site" dengan jumlah blokir halaman ini sebagai kapsul `accent` berangka `onAccent` (warna badge omnibox) dan sakelar di balik garis tegak; laporan privasi; tampilan sederhana bila halaman artikel; izin yang disimpan; cookie; Site settings. Tingkat kedua terbuka di lembar yang sama: baris koneksi membuka penjelasannya dan sertifikat, baris blokir membuka angka besar, rincian iklan/pelacak, dan Ad blocking settings. Pergantian tingkat memudar sambil tepi panel mengikuti tinggi baru (180 ms); tombol kembali dan Back sistem kembali ke ringkasan sebelum menutup lembar. iOS: tingkat kedua didorong di navigasi sheet. Lembar situs tumbuh dari tepi bar (di bawah bar atas, di atas bar bawah) dengan warna `paper` yang sama, jadi terbaca sebagai bagian omnibox (revisi pemilik 4 Desember 2026). Saat fokus: field putih dengan cincin `accent` 1 dp, URL lengkap terseleksi.
- Tombol bar: target 48 dp, ikon saja dengan label aksesibilitas. "+" membuka halaman tab baru dengan field siap diketik; tombol jumlah tab bergabung di Fase 3 bersama tab sungguhan (tidak ada tombol mati).
- Menu ⋮ (revisi pemilik 4 Desember 2026: dropdown, bukan lembar bawah): menu popup di atas tombolnya seperti di pengalih tab, baris 48 dp. Baris ikon Back, Forward, Reload/Stop, bintang bookmark, Share di atas, lalu New tab, New incognito tab, Bookmarks, History, Downloads, Recent tabs, garis, aksi halaman, Desktop site (sakelar), garis, Ad blocking, Settings. Menu menggulir bila lebih tinggi dari ruang di antara status bar dan nav bar; dengan bar di bawah ia naik dari tombol. Tekan lama tombol tab membuka menu popup yang sama gayanya (New tab, New incognito tab, Reopen closed tab, Close tab). Ketuk di luar atau back sistem menutupnya.
- Fokus omnibox: tombol bar bergeser keluar dan memudar sementara field melebar (200 ms `easeOutCubic`); saran mengisi ruang di bawah field, kecocokan terbaik paling atas, paling dekat ke field. Ketuk di luar baris saran menutup mode edit. Baris pertama menyatakan apa yang dilakukan Enter (buka situs atau cari). Tanpa ketikan, kartu "halaman ini": judul, domain, Copy link, Share, Edit. Ikon saran dalam lingkaran 32 dp `field`. Saran riwayat dapat dihapus dengan menggeser barisnya; bookmark tidak ikut terhapus.
- Pengalih tab (revisi pemilik 3 November 2026: "kurang modern"): grid 2 kolom kartu `field` radius 20; kepala kartu 40 dp berisi lingkaran inisial situs, judul satu baris (13/600), tombol ×; thumbnail halaman (JPEG, disimpan di disk untuk tab normal) mengisi sisa kartu dengan radius dalam. Tab aktif: cincin 2 dp `accent` dengan celah 3 dp di luar kartu. Tombol "New tab" berbentuk pil di bawah tengah (jangkauan jempol). Tab normal dan incognito dipisah pil dua opsi di tengah kepala layar, dengan sorotan geser 180 ms. Masuk dan keluar dengan zoom (§6): halaman mengecil menjadi kartunya, kartu yang diketuk membesar menjadi halaman (240 ms). Revisi pemilik 4 Desember 2026 (seperti Chrome, lebih modern): di bawah kepala ada kolom "Search your tabs" yang selalu tampil (kapsul 48 dp `field`, ikon cari di kiri, × hapus saat berisi). Menu ⋮ adalah menu popup di atas tombolnya: kartu `field` radius 20, bayangan lembut, baris 52 dp dengan ikon 24 dp, tumbuh dari tombol (§6); ketuk di luar atau Back menutupnya. Isinya New tab, New incognito tab, New tab group, Select tabs, garis, Recent tabs, Close all tabs, Clear browsing data, Settings; sisi incognito hanya New incognito tab, Select tabs, Close all incognito tabs, Settings. Select tabs: grup terurai menjadi kartu tab, lingkaran centang menggantikan ×, kartu terpilih bercincin `accent`, usap dan tekan lama mati; pil New tab berganti bar pil `ink` selebar layar dengan "n selected" dan Add to group, Bookmark, Close (Close sekali Undo untuk semuanya); × di kepala atau Back keluar dari mode ini. New tab group membuka tab baru dalam grup sendiri lalu lembar nama dan warna.
- Halaman tab baru (revisi pemilik 3 November 2026: lebih premium): bar atas tanpa omnibox; kotak pencarian 56 dp radius 16 dengan ikon `accent` di ± 24% tinggi halaman; saat tergulir ke bawah bar, omnibox muncul di bar (pudar 150 ms). Situs yang sering dibuka dari riwayat nyata (maks 8) sebagai ubin 56 dp radius 18: ikon situs itu sendiri (30 dp di atas `field`) bila sudah tersimpan, selain itu huruf putih di atas tint per domain (8 tint redup, ≥ 4,5:1); nama pendek (domain terdaftar) di bawahnya, satu ubin per domain. Tekan lama ubin riwayat atau pintasan kustom membuka menu aksi seperti Chrome: buka tab baru, buka tab samaran bila didukung, atau hapus; hapus tetap meminta konfirmasi. Ikon diambil dari halaman yang baru selesai dimuat (apple-touch-icon, lalu `<link rel=icon>`, lalu /favicon.ico), langsung dari situs itu tanpa cookie dan tanpa layanan ikon pihak ketiga, paling sering seminggu sekali per domain, tidak untuk incognito. Kartu "This week" (`field`, radius 22): jumlah iklan dan pelacak diblokir 7 hari terakhir dari `stats_daily` dengan batang per hari (hari ini `accent`) dan level blokir (Standard/Maximum) dalam kapsul `accentPill`; ketuk membuka Ad blocking. Kosong: satu kalimat "Sites you visit often will show up here." Revisi pemilik 7 Desember 2026 ("lebih modern lagi bukan hanya button"): di atas kotak pencarian tanda merek (C dan lubang kunci 34 dp, digambar kode) dan wordmark 22 dp, di tengah, mengambil bagian ruang di atas kotak sehingga kotak tetap di ± 24%; jendela pendek (lanskap, layar terbagi) menjatuhkan tanda merek. Ikon mikrofon `inkMuted` di ujung kotak bila ponsel punya pengenal suara. Kartu "This week" tampil sejak hari pertama, termasuk angka 0: level sudah dipilih dan pemblokiran sudah menyala sebelum halaman pertama, jadi kartu itu data nyata, bukan hiasan.
- Ubin pintasan khusus tampil bersama situs yang sering dibuka; tombol `+` meminta nama dan alamat HTTP/HTTPS, sedangkan tekan lama pada pintasan khusus meminta konfirmasi sebelum menghapusnya. Pintasan disimpan di settings browser dan tidak tampil dalam mode samaran.
- Pengaturan (revisi pemilik 3 November 2026: polos): judul besar 32/600, baris selebar layar tanpa kartu dan tanpa padding samping, judul bagian 13/600 `accent`, ikon 24 dp `inkMuted` (baris utama `accent`), nilai pilihan di kanan sebelum chevron, garis tipis menjorok 56 dp.
- Bookmarks, History, Clear browsing data: gaya Pengaturan yang sama. Baris 64 dp: ikon situs 40 dp (favicon tersimpan atau huruf di atas tint, sama dengan ubin halaman tab baru) atau folder `accent` di atas `field`, judul satu baris, domain terdaftar redup di bawahnya. Bookmark: folder dulu, lalu situs; menu ⋮ per baris (Open in new tab, Edit, Delete); hapus bookmark langsung dengan Undo, hapus folder minta konfirmasi; back sistem naik satu folder. History: kolom cari kapsul `field`, judul hari 13/600 `accent` (Today, Yesterday, tanggal lengkap), jam di kanan dengan angka tabular, × menghapus halaman beserta semua kunjungannya; tekan lama membuka di tab baru. Halaman gagal dimuat tidak masuk riwayat. Clear browsing data: rentang waktu (Last hour default) dan tiga kotak centang; cookie dan cache WebView tidak punya tanggal, jadi teksnya menyebut keduanya selalu dihapus seluruhnya.
- Lembar bawah (revisi pemilik 19 Desember 2026: "lebih modern, jangan polos", satu widget `Sheet` per platform): mengambang 8 dp dari tepi layar dengan radius 30, judul 20/600. Baris 56 dp berada di dalam bidang radius 18 yang menjorok 8 dp; pilihan aktif berlatar `field`, tebal, dengan centang di atas lingkaran `accent`. Pertanyaan diawali lingkaran ikon 64 dp (tint `alert` bila menghapus), judul dan pesan di tengah, lalu tombol selebar lembar dengan aksi di atas Cancel. Formulir menaruh Cancel dan aksi berdampingan, bertumpuk bila labelnya butuh tempat. Tombol 52 dp radius 26. Lembar situs yang menggantung di bar alamat tidak berubah.
- Profil: avatar lingkaran berisi huruf pertama nama, putih di atas warna grup tab, 32 dp di kanan atas halaman tab baru (target 48 dp), tidak tampil di incognito. Lembarnya satu baris avatar 52 dp (mengecil bila lima avatar tidak muat di layar sempit) dengan nama dan jumlah tab; profil aktif bercincin `accent` 3 dp; "+" selama belum lima; lalu Manage profiles.
- Radius: 12 kontrol dan omnibox, 16 kotak pencarian halaman tab baru, 20 kartu tab, menu popup dan lembar situs, 30 lembar bawah. Pill hanya untuk elemen utama: kapsul penghitung, kolom cari pengalih tab, tombol New tab dan bar pilihan di pengalih.
- Bayangan hanya untuk lembar bawah dan menu (elevasi nyata). Blur/glass tidak dipakai.

### Layar desktop

Di desktop, ubin halaman tab baru juga mendukung pintasan kustom: tombol + menambahkan nama dan alamat HTTP(S). Klik kanan pintasan atau ubin riwayat membuka menu untuk membuka di tab baru, tab samaran, atau menghapus dengan konfirmasi. Di Android dan iOS, tekan lama membuka menu aksi yang sama; Android menyembunyikan aksi tab samaran bila WebView tidak mendukung profil terpisah. Penghapusan pintasan dan riwayat tetap meminta konfirmasi. Klik kanan saran riwayat di omnibox menghapus URL tersebut; saran bookmark tidak dihapus.

Revisi pemilik 12 Desember 2026 ("UI mobile dan desktop harus berbeda"): layar `ctbrowser://` di macOS, Windows, dan Linux tidak lagi meniru tata letak Android, tetapi mengikuti halaman setelan Chrome dan Edge (spesifikasi `docs/superpowers/specs/2026-12-12-desktop-screens-redesign-design.md`). Teks di atas untuk mobile tidak berubah.

```
┌───────────────────────────────────────────────────────────┐
│ Settings            ( 🔍 Search settings           )      │  ← kepala 56 px
├───────────────┬───────────────────────────────────────────┤
│ Ad blocking   │      Search                                │
│ Search        │      ┌──────────────────────────────────┐  │
│ Privacy and…  │      │ Search engine       [ Google  ▾ ] │  │  ← baris 40 px
│ …             │      │ Search suggestions        ( ●)   │  │
│               │      └──────────────────────────────────┘  │
│ ┌───────────┐ │                                            │
│ │ default   │ │         kolom isi maksimal 720 px          │
│ └───────────┘ │                                            │
└───────────────┴───────────────────────────────────────────┘
   sidebar 240 px
```

- **Shell:** kepala 56 px selebar jendela berisi nama layar (18/600) di atas lebar sidebar, kolom cari kapsul di tengah (tinggi 36, maksimal 560 px), dan aksi layar di kanan. Di bawahnya sidebar 240 px dan kolom isi maksimal 720 px di tengah sisa ruang (padding 24/32). Hanya kolom isi yang menggulir. Settings, History, dan Bookmarks punya sidebar; Downloads dan Laporan privasi memakai shell tanpa sidebar.
- **Sidebar:** item 36 px dengan ikon 20 px `inkMuted`, radius 8, jarak 4. Item terpilih berlatar `accentPill` dan tebal; hover memakai `ink` 4%. Folder bookmark menjorok 16 px per tingkat. Kaki sidebar Settings memuat ajakan "Make CTBrowser your default" sampai CTBrowser menjadi browser bawaan.
- **Jendela sempit:** di bawah 860 px sidebar menjadi laci. Tombol menu di kepala membukanya di atas isi; Escape, klik di luar, atau memilih item menutupnya.
- **Baris dan jarak:** kartu bergaris 1 px `line` dengan radius 12 dan tanpa bayangan; garis antarbaris penuh. Baris 40 px, atau 52 px bila ada subjudul (juga baris unduhan). Judul bagian 13/600 di atas kartu. Skala jarak hanya 4, 8, 12, 16, 24, 32.
- **Radius:** 12 untuk kartu dan dialog, 8 untuk kontrol dan item sidebar. Pill hanya untuk kolom cari di kepala (dan tombol hapusnya) serta jalur sakelar. Ubin kecil memakai radius sebanding supaya tetap terbaca kotak: huruf situs 16 px radius 4, ubin 20 px radius 6, tanda hasil cari radius 2.
- **Tanpa ikon di baris Settings:** ikon tinggal di sidebar. Baris situs (History, Recent tabs, Laporan privasi, Site settings) memakai huruf atau favicon situs 16 px.
- **Kontrol asli sistem:** pilihan satu dari beberapa memakai `<select>` asli di dalam baris; menu baris (⋮ dan klik kanan) memakai menu native sistem lewat command `screen_menu`, bukan popup HTML. Dialog hanya untuk mengetik (New folder, Edit bookmark), konfirmasi hapus, Move to, dan teks panjang.
- **History:** satu baris 40 px per kunjungan: jam (angka tabular, `inkMuted`, 56 px), huruf atau ikon situs 16 px, judul satu baris, lalu domain terdaftar redup (motif domain-dulu §2). Tombol hapus muncul saat baris disorot atau mendapat fokus. Clear browsing data menjadi halaman di sidebar History.
- **Downloads:** baris 52 px; saat berjalan ada progress `accent` 2 px di tepi bawah baris. Show in folder untuk unduhan selesai, lalu ⋮.
- **Cari Pengaturan:** kolom di kepala mencari judul baris di semua grup dan Ad blocking; kata yang cocok ditandai `accentPill`; tanpa hasil, satu kalimat "No settings match".

Tab dan setelan (desktop P4, 14 Desember 2026, desain `docs/superpowers/specs/2026-12-14-desktop-p4-design.md`), ukuran seperti dibangun:

- **Chip grup di strip tab:** sebelum tab pertama grup. Tinggi 24 px, paling lebar 180 px, radius 12, titik warna grup 12 px lalu nama yang terpotong elipsis. ⋮ (ikon 16 px) membuka panel grup; ia tersembunyi sampai chip disorot atau mendapat fokus, tetapi tetap memegang ruangnya supaya strip tidak bergeser. Enam warna grup; di tema gelap warnanya dicerahkan (`ui/src/groups.ts`).
- **Tab dalam grup:** garis bawah 2 px warna grupnya. Grup yang dilipat menyembunyikan tabnya, chip tetap.
- **Tab terpilih** (⌘-klik, Shift-klik): latar setengah jalan ke tab aktif (`paper` 50% dengan `field`) dan garis bawah 2 px `accent`, juga di tab dalam grup. Chip yang disorot memakai latar yang sama.
- **Cari tab:** panel overlay 360 × 480 dari tombol di ujung strip. Kolom cari di atas; kepala bagian 28 px (12/600 `inkMuted`); baris 48 px berisi ikon situs 16 px, judul 14 px, dan situs 12 px redup; baris yang disorot atau dipilih keyboard berlatar `field`.
- **Panel grup:** overlay 280 × 236 di bawah chip. Kolom nama 36 px, enam bulatan warna 24 px, lalu baris aksi 40 px dengan ikon 20 px `inkMuted`.
- **Kunci incognito:** saat tab incognito aktif di jendela yang terkunci, halamannya disembunyikan dan penutup berwarna incognito mengisi area halaman: ikon kunci 40 px, kalimat, dan satu tombol utama Unlock di tengah.
- **Halaman pertama:** kolom 560 px di tengah. Tanda merek 40 px dan wordmark 22 px digambar kode (geometri `BrandMark` Android, tanpa file gambar baru), judul 30/600, lead 16 px redup, level blokir sebagai pil dua pilihan setinggi 44 px (yang dipilih `accent`), mesin pencari sebagai huruf 48 px radius 14 di atas `accentPill` dalam grid tiga kolom (yang dipilih bercincin `accent` 2 px), lalu tombol Start 44 px.
- **Reading list:** baris 52 px; halaman yang belum dibaca membawa titik `accent` 8 px di ujung baris.
- **Diagnostik:** laporan sebagai teks monospace 12 px di atas `field` radius 12 yang bisa dipilih, lalu Share dan Copy all.
- **Mikrofon:** di ujung kapsul halaman tab baru, tombol bulat 36 px dengan ikon 24 px `inkMuted`. Saat mendengar, ikon mikrofon omnibox dan tombol toolbar Voice search berwarna `accent`.
- **Lembar** (19 Desember 2026, `ui/styles/sheet.css`): dialog di layar dan lembar kecil di overlay memakai rupa lembar bawah ponsel (§5) dalam ukuran desktop: radius 20, judul 16/600, baris 40 px radius 12, tombol kapsul 36 px, lingkaran ikon 44 px. Yang dipilih berlatar `field`, tebal, dengan centang di atas lingkaran `accent`.
- **Profil:** avatar 24 px di toolbar, tepat sebelum ⋮; tidak tampil selama tab incognito aktif. Lembarnya berisi profil dengan jumlah tab, tombol tambah, dan Manage profiles.
- **Dial ENERGY 1 / RHYTHM 1 / MOTION 1:** halaman setelan adalah alat. ENERGY 1: warna merek hanya pada sakelar, tombol utama, item terpilih, dan tanda hasil cari. RHYTHM 1: satu kolom isi dengan kartu yang sama rata, supaya mata langsung ke barisnya. MOTION turun dari 2 milik app menjadi 1: hanya keadaan hover dan fokus, tanpa transisi antarhalaman.

## 6. Gerak (MOTION 2)

| Gerak | Tujuan | Durasi |
|---|---|---|
| Penghitung blokir berguling (rolling digits) saat bertambah | Momen identitas: bukti adblock bekerja, terlihat tanpa mengganggu | 180 ms per perubahan, digabung maks 1×/250 ms |
| Halaman ↔ pengalih tab (thumbnail membesar/mengecil) | Menunjukkan tab mana yang dibuka | 240 ms `easeOutCubic` |
| Omnibox diam ↔ edit (tombol bar keluar/masuk, field melebar, saran memudar masuk) | Menunjukkan field yang sama berubah mode | 200 ms `easeOutCubic`, saran 150 ms |
| Progress 2 dp | Status muat | linear, pudar 120 ms di 100% |
| Menu popup tumbuh dari tombolnya (skala 0,85 → 1 dan pudar), keluar memudar | Menunjukkan menu milik tombol mana | 150 ms `easeOutCubic` masuk, 100 ms keluar |
| Kilat putih di atas halaman saat tangkapan layar halaman penuh dimulai (putih 85% memudar, satu kali) | Menunjukkan pengambilan sudah mulai, sebelum gambarnya jadi | 350 ms `easeOutCubic`, di Android sesudah menu tertutup |

Semua menjadi 0 ms bila sistem meminta animasi dikurangi.

**Haptic** (permintaan pemilik 7 Desember 2026: "di semua ada haptic kalo bisa"): setiap sentuhan yang menjalankan sesuatu terasa, satu haptic per sentuhan (baris dan switch di dalamnya tidak dobel, jeda 60 ms). Rasanya menurut jenis:

| Jenis | Dipakai untuk | Android (API 34+, sebelumnya) | iOS |
|---|---|---|---|
| Tap | tombol, ikon, baris | `VIRTUAL_KEY` | impact `light` |
| Pilih | satu pilihan di antara beberapa: level blokir, mesin pencari, warna grup, filter unduhan, memilih tab | `SEGMENT_TICK` (`CONTEXT_CLICK`) | `UISelectionFeedbackGenerator` |
| Switch | switch dan baris yang membaliknya, kotak centang | `TOGGLE_ON`/`TOGGLE_OFF` (`VIRTUAL_KEY`) | milik `UISwitch` sendiri |
| Konfirmasi | tombol utama berisi `accent`: Mulai menjelajah, Simpan, Masuk | `CONFIRM` dari API 30 (`VIRTUAL_KEY`) | impact `medium` |
| Ambang | gesek yang jadi: tutup tab, ganti tab di bar, tarik refresh, tutup sheet dengan seret (Android), kembali dari tepi (iOS) | `GESTURE_THRESHOLD_ACTIVATE` (`CONTEXT_CLICK`) | impact `rigid` |

Tekan lama memakai haptic framework (Android `performLongClick`, menu konteks iOS), slider, picker, menu, dan refresh control iOS memakai milik sistem. Ketukan latar untuk menutup menu, sheet, atau saran tidak bergetar. Setelan getaran sentuh di sistem tetap yang menentukan. Di Android semua klik lewat `whenTapped` (`ui/Haptics.kt`, dijaga `HapticsTest`); di iOS `HapticWindow` memutar haptic untuk setiap kontrol yang benar-benar bertindak saat jari diangkat, jadi gesekan yang berakhir di atas tombol tidak ikut.

## 7. Ikon

iOS (Fase 8): SF Symbols berat regular untuk ikon yang sama; perisai penghitung tetap digambar sendiri dengan bentuk yang sama. Selain ikon, iOS memakai token, font (file Atkinson yang sama) dan tata letak yang sama dengan Android (pilihan pemilik 4 Desember 2026: "Sama dengan Android").

Android: Material Symbols Rounded sebagai vector drawable Android (hanya ikon yang dipakai, tanpa font ikon), berat 400, ukuran 24. Alasan: ikon navigasi browser (kembali, maju, rumah, tab) harus langsung dikenali; ikon kustom di sini menambah beban belajar tanpa manfaat. Satu ikon kustom: perisai penghitung, digambar `Canvas` di View sendiri.

**Ikon app** (arah A · Kunci, pilihan pemilik 7 Desember 2026): huruf **C** navy `#0F1A2B` di atas putih, terbuka ke kanan ±34°, memeluk **lubang kunci** saffron `#F5B301` di ruang dalamnya. Di grid adaptive 108: cincin jari-jari 27 dan 15 berpusat di (54, 54), lubang kunci berkepala lingkaran r 6,2 di (54, 50) dan berkaki trapesium dari y 52 ke y 65; seluruh tanda diskalakan 2/3 di sekitar pusat, jadi C mengisi separuh petak launcher. Sumber: vector drawable `ic_launcher_foreground.xml` dan layer monokrom (C dan lubang kunci sebagai satu siluet) untuk themed icon Android 13; PNG Android 7, ikon Play 512 px, `AppIcon` iOS 1024 px, dan mark widget pencarian 120 px dari `tool/make_icons.py` (`--check` mengukur C = 0,47–0,53 lebar ikon bulat). iOS: terang (putih), gelap (latar navy, C putih, lubang kunci saffron), tinted (abu di atas hitam). Splash Android 12+ dan layar peluncuran iOS (revisi pemilik 7 Desember 2026: petak putih di splash "jelek lihatnya"): tanda tanpa petak di atas `paper` tema, C berwarna `ink` tema (navy di terang, `#E7EAEF` di gelap), lubang kunci saffron; C 128 dp dari ikon splash 288 dp. PNG dari `tool/make_icons.py --splash`: satu file xxxhdpi per tema (`drawable-xxxhdpi`, `drawable-night-xxxhdpi`, palet 64 warna, 8–10 KB) yang diperkecil di layar lain, dan iOS `LaunchMark` 3x terang dan gelap di atas warna `LaunchPaper`.

**Wordmark:** `CTBrowser` dalam Space Grotesk Bold, path vektor berwarna `ink` (`drawable/wordmark.xml`, iOS `Wordmark.imageset` template), tinggi 22 dp di Welcome, About, dan halaman tab baru, dibacakan "CTBrowser".

**Welcome** (revisi pemilik 7 Desember 2026: "lebih modern lagi bukan hanya button"): tanda merek 40 dp di samping wordmark, judul 30/600, lalu level blokir sebagai dua pilihan dalam satu kapsul `field` 52 dp dengan ibu jari `accent` yang bergeser 180 ms di bawah pilihan terpilih (teks `onAccent`), dan di bawahnya kalimat apa yang diblokir level itu. Mesin pencari sebagai ubin 3 × 2 seperti ubin situs halaman tab baru: logo mesin itu sendiri dalam warnanya, 54% lebar di atas `field` (48 dp; `tool/make_engine_icons.py`, 20 Desember 2026), nama di bawahnya; terpilih bercincin `accent` 2 dp berjarak 3 dp dan namanya `ink` tebal. Tombol Start browsing tetap di bawah.

**Tanda merek di app:** di halaman tab baru dan Welcome, C dan lubang kunci digambar kode dengan geometri ikon (`BrandMark` di Android, `BrandMarkView` di iOS): C berwarna `ink` tema (navy di terang, terang di gelap), lubang kunci saffron `#F5B301` di kedua tema seperti di ikon. Tanpa file gambar baru.

## 8. Teks

Bahasa Inggris sumber, Indonesia hasil terjemahan manusia. Kalimat pendek, kata kerja jelas. Contoh: "Block ads on this site", "Ads blocked on this page", "Clear browsing data". Tidak ada klaim kecepatan, persentase, atau "terbaik" tanpa data.

## 9. Yang tidak dipakai, dan kenapa

- Gradien, glow, glass, latar pola: tidak ada hierarki yang membutuhkannya.
- Kartu berbayangan di mana-mana: elevasi hanya untuk yang benar-benar melayang.
- Konsep merek **B · Potong** ("ct" hitam terbelah satu garis di atas kuning): paling mencolok di store, tapi kuning tidak bisa dipakai sebagai warna teks, jadi aksen app tidak punya pasangan yang terbaca.
- Konsep merek **C · Tab Bersih** (siluet tab browser di atas biru kobalt): biru sudah dipakai banyak browser lain, jadi tidak membedakan.
- Unsur merek lama (monogram "bi", hijau-tinta): tidak dipakai lagi; `tool/check_brand.py` menjaga supaya tidak muncul kembali.
