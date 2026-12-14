# 2026-12-07 · Settings per kategori dan saklar getaran

Versi 1.0 · 7 Desember 2026 · disetujui pemilik ("setuju").

## Permintaan

Pemilik: "bisa kita reorganize settings agar lebih mudah di akses jangan di buat semua list muncul seperti general, security dll dan tambahkan jg enable haptic atau tidak".

Sebelumnya Settings adalah satu layar panjang: ± 35 baris di bawah 8 judul bagian. Dokumen 10 §5 sudah menulis "satu layar per kelompok", tetapi kodenya belum begitu.

## Keputusan

**Halaman utama Settings hanya berisi kelompok.** Setiap baris membuka layarnya sendiri, dan isi tiap layar sama dengan bagian lama, dengan urutan yang sama.

| Baris | Isi layarnya |
|---|---|
| Jadikan CTBrowser browser default | Hanya saat belum default; membuka pengaturan sistem seperti sebelumnya |
| Ad blocking | Layar Ad blocking yang sudah ada |
| Search (subjudul: mesin pencari) | Mesin pencari, saran pencarian, catatan pintasan |
| Privacy and security | Hapus data, hapus data saat keluar, setelan situs, koneksi aman, Secure DNS, Do Not Track, GPC, blokir WebRTC, kunci incognito |
| Appearance | Tema, bahasa, address bar, toolbar sembunyi saat menggulir, tombol toolbar, mode gelap situs (Android) |
| Tabs and browsing | Beranda, buka lagi tab saat mulai, tab di memori, situs desktop secara bawaan |
| Downloads | Daftar unduhan, tanya sebelum mengunduh, file besar menunggu Wi-Fi |
| Accessibility | Ukuran teks, paksa zoom, getaran sentuh |
| About CTBrowser | Layar About yang sudah ada |

Beranda dan "situs desktop secara bawaan" pindah dari Appearance ke Tabs and browsing.

**Getaran sentuh.** `Settings.haptics: bool`, nyala secara bawaan, tanpa migrasi SQL. Saklarnya ada di Accessibility, dengan teks "A light tap when you touch buttons and switches".
- **Android:** `HapticSwitch.on` menutup `HapticGate`, satu-satunya pintu haptic app (`whenTapped`, `Toggle`). WebView mendapat `isHapticFeedbackEnabled` dari setelan yang sama, sehingga tekan lama di halaman ikut diam.
- **iOS:** `Haptics.enabled` menghentikan `Haptics.play`.
- **Yang tetap bergetar:** getaran milik sistem sendiri, yaitu saklar `UISwitch` di iOS dan saklar getaran sentuh sistem di Android.

## Pendekatan yang ditolak

- **Bagian yang bisa dilipat dalam satu layar:** daftarnya tetap panjang begitu dibuka, dan pola ini tidak umum di Settings Android dan iOS.
- **Kotak cari di atas daftar:** daftarnya tetap penuh.

## Keputusan builder

- **Ikon kelompok** memakai ikon yang sudah ada: kunci, tema, tab, unduhan, kacamata (Android `ic_eyeglasses`), info. Getaran memakai `ic_smart_button` di Android dan SF Symbol `hand.tap` di iOS. Tidak ada aset baru.
- **Subjudul kelompok** berupa ringkasan isi, misalnya "Clear data, secure connections, Secure DNS". Subjudul Search adalah nama mesin pencari yang dipakai.
- **Pembukaan layar kelompok:** Android memakai `Screens.open("settings:<grup>")`, iOS memakai `Screen.settingsGroup(<grup>)`.
