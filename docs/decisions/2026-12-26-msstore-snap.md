# Microsoft Store (MSIX) dan Snap Store: paket, satu app per data, rilis lewat tag yang sama

26 Desember 2026 · diterima (pemilik: "Mulai bagian 2 dan 3 sekarang", "akun microsoft dan snapcraft sama dengan bishare", "ok" untuk pendekatan C, "Fix billing, use CI" untuk snap amd64, lalu "ok" untuk desain `docs/superpowers/specs/2026-12-26-desktop-msstore-snap-design.md`)

## Masalah

Bagian 2 dan 3 dari paket minggu 36: CTBrowser untuk Windows di Microsoft Store dan untuk Linux di Snap Store, dirilis oleh tag `desktop-v*` yang sama dengan Mac. CI repo ini belum jalan (billing akun Caqil terkunci sejak 14 Desember), jadi rilis pertama dibangun dari Mac ini dengan skrip yang nanti dipakai CI.

## Pilihan

| Pilihan | Untung | Rugi |
|---|---|---|
| C. Skrip yang sama di lokal dan CI (dipilih) | Bisa mulai sekarang; CI mengambil alih setelah billing beres | Rilis pertama butuh VM di Mac ini |
| A. Lokal saja | Tidak menunggu billing | Snap amd64 lewat emulasi sangat lambat; tiap rilis butuh VM |
| B. CI saja | Sesuai keputusan 14 Desember | Tidak ada yang jalan sampai billing beres |

MSIX dibuat dengan `makeappx` (Windows SDK). Cross-build di Mac (`cargo-xwin`, `makemsix`) ditolak karena paketnya tetap harus dites di Windows. Snap dibangun dengan snapcraft di VM Ubuntu (UTM). Docker ditolak karena tidak punya snapd. Launchpad remote build juga ditolak, karena menerbitkan source dari repo yang privat.

## Keputusan

- **Satu app per folder data di Windows dan Linux** (`single.rs`, ditemukan oleh builder check). Start kedua menyerahkan alamatnya ke app yang jalan lalu keluar. Sebelumnya setiap start menjadi app kedua penuh di profil yang sama, yang memulihkan sesi lagi dan menulis file yang sama. Kalau CTBrowser jadi browser default, ini terjadi di setiap klik link.
  - Windows: named pipe dengan `FILE_FLAG_FIRST_PIPE_INSTANCE`.
  - Linux: socket Unix 0600 di `$XDG_RUNTIME_DIR`. Folder data tidak dipakai karena path socket maksimal 108 byte, sedangkan folder data snap panjang.
  - Tanpa crate baru: hanya fitur crate `windows`.
- **MSIX x64, Windows 10 2004 ke atas, full trust.**
  - Protokol `http`/`https` lewat `uap3:Protocol` dengan `Parameters="%1"`, supaya alamat masuk sebagai argumen.
  - Tidak ada tipe file `.html`: app hanya membuka alamat http(s).
  - Alias `ctbrowser.exe` untuk konsol dan tes pasang.
  - Logo dibuat dari `icons/icon.png` saat build; tidak ada aset baru.
  - Paket untuk Store tidak ditandatangani, karena Store yang menandatanganinya. Salinan tes ditandatangani sendiri untuk mesin tes saja.
- **Snap core24, extension `gnome`, confinement strict.**
  - WebKitGTK 4.1 berasal dari `gnome-46-2404`, tidak ikut di dalam snap.
  - Kamera dan mikrofon adalah plug yang disambungkan sendiri oleh pengguna.
  - Plug `network-status` wajib (ditemukan saat perbaikan review akhir). Tanpa plug itu, portal NetworkMonitor menolak snap ("not available inside the sandbox"), sehingga GIO dan proses jaringan WebKit menganggap tidak ada jaringan. Secure DNS pun tidak jalan di semua desktop yang portalnya berfungsi. Plug ini tersambung otomatis.
  - **Sandbox WebKit tidak aktif di dalam snap.** WebKitGTK sendiri melewatkan bubblewrap saat berjalan di snap: `WebKitWebProcess` dijalankan langsung oleh proses app, tanpa `bwrap` (dicek di VM). Proses halaman hanya dibatasi confinement snap (AppArmor dan seccomp), bukan juga oleh sandbox milik WebKit seperti di `.deb`. Ini konsekuensi keamanan dari paket snap; `WEBKIT_DISABLE_SANDBOX_THIS_IS_DANGEROUS` tidak dipakai karena memang tidak perlu.
- **Pengiriman:**
  - `tool/msstore_submit.py` mengikuti skrip BIShare (akunnya sama). Submission pertama dibuat manual di Partner Center, karena API hanya menyalin submission yang sudah terbit.
  - Snap naik ke `edge`, dan ke `stable` hanya atas kata pemilik (`snap_stable: yes`).
  - Microsoft Store menjadi draf kecuali `msstore_commit: yes`.
- **Listing Microsoft Store 13 bahasa** (`docs/marketing/msstore/`). Judulnya "CTBrowser" saja, karena Partner Center hanya menerima nama yang sudah direservasi.

## Terukur

- **Tes pasang snap di Ubuntu 24.04 arm64 (UTM):** 9 dari 9 mode lolos di dalam confinement, dengan portal desktop yang berfungsi (opened, downloads, securedns, adblock, profiles, single, permission, camera, quit).
  - Kamera dan mikrofon tidak disambungkan (dicek). `camera` meminta `getUserMedia` sungguhan dari situs yang diizinkan: halaman mendapat jawaban `OverconstrainedError`, dan app tetap menjawab.
  - Run pertama 8 dari 8 hanya lolos karena portal di VM rusak, sehingga GIO tidak bertanya ke portal. Begitu portal berfungsi, `securedns` dan `profiles` gagal sampai plug `network-status` ditambahkan.
  - Mesin tanpa sesi grafis tidak bisa menjalankan backend GTK portal, dan portal lalu macet di setiap panggilan. `tool/snap_smoke.sh` memakai portal tanpa backend (`default=none`) di mesin tes.
- **Snap rilis** start dalam 2 detik, dan datanya tersimpan di `~/snap/ctbrowser/<rev>/.local/share/com.ctbrowser/prod`.
  - GTK di dalam snap butuh `xdg-desktop-portal`. Tanpa portal, start memakan ±175 detik. Semua desktop punya portal ini; VM dan CI memasangnya.
- **Unit test `single.rs` di Linux:** 5 lolos. Kode Windows lolos type-check dan clippy untuk `x86_64-pc-windows-msvc`.
- **Ukuran:**
  - Snap rilis arm64 4.931.584 B (lzo); `.deb` arm64 4.752.148 B. Snap e2e 5.472.256 B.
  - MSIX belum terukur, menunggu run CI pertama; MSI x64 4.993.024 B.

## Menunggu pemilik

1. Billing GitHub Actions akun Caqil. Run pertama job `windows` dan `snap` sekaligus menjadi tes pasang MSIX dan run amd64 pertama app ini.
2. Partner Center: reservasi nama "CTBrowser" (nama identitas dicocokkan dengan `apps/desktop/src-tauri/msix/identity.json`), Store ID, dan nilai Entra (client secret baru dari app yang sama juga boleh; milik BIShare tidak diganti).
3. Snapcraft: daftarkan `ctbrowser`, lalu jalankan `snapcraft export-login --snaps ctbrowser --channels stable,edge --acls package_upload,package_release -`.
4. Submission Microsoft Store pertama dan unggahan snap pertama ke `edge`, atas kata pemilik.
