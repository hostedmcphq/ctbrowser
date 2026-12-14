# 2026-12-07 · Omnibox satu tombol situs, desain singkat

Versi 1.2 · 7 Desember 2026 · disetujui pemilik beserta keputusan Claude ("ya setuju"); revisi dua tingkat di bawah. Dikerjakan sebelum rebrand CTBrowser, supaya screenshot store yang diambil ulang saat rebrand sudah memakai omnibox baru.

## Tujuan

Pemilik: "bisa kita gabungkan saja jadi filter icon ssl, ads dan mode baca jadi 1 jadi omnibox tidak penuh?" lalu "icon gembok di ubah jadi icon filter list seperti chrome mobile lalu ada modal muncul".

Sekarang omnibox memuat tiga tombol di samping alamat:
- ikon kunci, 38 dp;
- ikon mode baca, 40 dp;
- shield dengan angka, sekitar 45 dp.

Di layar 393 dp (Redmi Note 8), alamat hanya mendapat sekitar 78 dp. Setelah digabung, alamat mendapat sekitar 85 dp lagi.

## Pendekatan

- **Dipilih (permintaan pemilik):** satu tombol situs di kiri alamat dengan ikon tune seperti Chrome. Tap membuka satu bottom sheet gabungan.
- **Ditolak:** hanya kunci dan shield yang digabung, mode baca tetap di omnibox. Omnibox tetap terlalu penuh.

## Desain

**Omnibox.** Isinya `[tombol situs] [alamat]`. Ikon mode baca dan shield dengan angka keluar dari omnibox.

**Ikon tombol situs:**
- Halaman https yang aman memakai ikon tune: `ic_tune` di Android (sudah ada), SF Symbol `slider.horizontal.3` di iOS. Warnanya `inkMuted`.
- Halaman http, sertifikat yang dilewati, dan halaman error memakai ikon peringatan yang ada sekarang dengan warna `alert`, seperti Chrome. Keadaan tidak aman tidak boleh disembunyikan di balik ikon netral.
- Halaman lain (halaman tab baru, file) tidak punya tombol situs, sama seperti ikon kunci sekarang.

**Badge.** Jumlah yang diblokir tampil sebagai badge kecil di sudut atas ikon. Warnanya `ledger`, muncul hanya kalau jumlahnya lebih dari 0, dan dibatasi `99+`. Badge tidak menambah lebar.

**Label pembaca layar.** Label tombol sekarang ditambah jumlah blokir, contohnya "Koneksi aman, informasi situs, 12 diblokir".

**Bottom sheet gabungan.** Isinya urut dari atas:
1. Domain dan status koneksi, seperti lembar info situs sekarang.
2. Pemblokir:
   - "Iklan dan pelacak diblokir: N", dengan saklar untuk situs ini;
   - Laporan privasi.

   Isinya sama dengan lembar shield sekarang.
3. "Tampilan sederhana", hanya kalau halaman bisa dibaca.
4. Sisa isi lembar info situs: Cookie dan data situs, izin, Setelan situs.

Di Android ini berarti `showSiteInfoSheet` dan `showShieldSheet` menjadi satu. Di iOS, `PageInfoScreen` (sheet medium/large) menerima isi `ShieldPanel`, lalu `ShieldPanel` dihapus. Mengubah saklar pemblokir tetap membangun ulang skrip halaman seperti sekarang.

**Mode baca.** Tetap ada di menu ⋮ (sudah ada di kedua platform) dan di sheet. Dari omnibox, mode baca sekarang butuh 2 tap, bukan 1.

**Bar di bawah.** Bar yang dipasang di bawah mendapat perubahan yang sama.

**Ukuran.** Tidak ada aset baru. Yang diharapkan: kode bersih berkurang.

**Test.** Test yang memeriksa ikon kunci, tombol mode baca, atau penghitung shield di omnibox ikut diubah. Test baru:
- ikon tune untuk https dan ikon peringatan untuk http;
- badge muncul kalau ada yang diblokir;
- sheet memuat saklar pemblokir, dan Tampilan sederhana hanya di halaman yang bisa dibaca.

**Dokumen.** 09 (omnibox dan lembar situs), 06, dan 10 diperbarui.

## Keputusan Claude yang perlu dicek pemilik

1. Ikon peringatan tetap dipakai untuk http dan sertifikat bermasalah. Ikon tune hanya untuk halaman aman.
2. Jumlah blokir tetap terlihat sebagai badge kecil di ikon.
3. Dikerjakan sebelum rebrand.

## Revisi 7 Desember 2026: lembar dua tingkat

Pemilik, setelah mencoba di Redmi: "untuk dropdown ssl bisa di buat double agar tidak terlalu besar modal nya muncul, jadi lebih minimalis dan tetap modern".

Lembar gabungan terlalu tinggi saat muncul: penjelasan koneksi, kotak sertifikat, angka besar, dua kotak rincian, dan tombol pengaturan tampil sekaligus. Revisinya mengikuti pola page info Chrome: tingkat pertama ringkas, detail di tingkat kedua dalam lembar yang sama.

- **Ringkasan:** domain; koneksi sebagai satu baris; baris "Block ads on this site" dengan jumlah halaman ini dalam kapsul warna badge omnibox dan sakelar di balik garis tegak; laporan privasi; tampilan sederhana bila artikel; izin yang disimpan; cookie; Site settings.
- **Tingkat kedua:** baris koneksi membuka penjelasan dan sertifikat. Bagian teks baris blokir membuka angka besar, rincian iklan dan pelacak, catatan "Turn off if the page looks broken.", dan Ad blocking settings. Sakelar tetap di ringkasan, jadi mematikan blokir tetap satu ketukan.
- **Kembali:** tombol kembali di kepala tingkat kedua, dan Back sistem, kembali ke ringkasan; Back berikutnya menutup lembar. Pintasan launcher tetap menutup lembar langsung.
- **iOS:** tingkat kedua didorong di navigasi sheet `PageInfoScreen`.
- **Teks:** tanpa string baru; semua label sudah ada di 13 bahasa.

Keputusan Claude: sakelar dipisah dari bagian yang membuka tingkat kedua (pola baris Wi-Fi di Pengaturan Android), bukan seluruh baris yang menyalakan sakelar, supaya rincian blokir tetap bisa dicapai tanpa mengubah setelan.
