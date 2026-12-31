# Rilis toko dari dua tag: `mobile-v` dan `desktop-v`

29 Desember 2026 · diterima (pemilik: "setiap push tag otomatis submit ke microsoft store, android, ios dan snapcraft", lalu "ya dua tag, jalankan" untuk desain `docs/superpowers/specs/2026-12-29-store-release-tags-design.md`)

## Masalah

Sampai 29 Desember hanya tag `desktop-v*` yang dikirim CI, dan itu pun setengah. Mac masuk review, sedangkan Microsoft Store berhenti sebagai draf dan snap di `edge`. Keduanya baru terbit lewat run `promote`. Android dan iOS dirilis dari Mac ini dengan skrip (`tool/play.py`, `tool/asc.py`). Pemilik ingin satu push tag mengirim semuanya.

## Pilihan

| Pilihan | Untung | Rugi |
|---|---|---|
| B. Dua tag, satu per jalur versi (dipilih) | Cocok dengan dua nomor versi dan dua workflow; perbaikan mobile tidak mengirim ulang desktop | Dua tag untuk rilis penuh |
| A. Satu tag untuk lima platform | Satu versi di mana-mana | Desktop melompat ke nomor mobile; setiap rilis membangun dan mengirim ulang lima platform. Ditolak pemilik |
| C. Satu tag per platform | Kendali paling besar | Lima tag per rilis penuh; Android dan iOS tidak punya gerbang bersama. Tidak ditawarkan |

## Keputusan

- **`mobile-v<x.y.z>`** menjalankan `.github/workflows/mobile-release.yml`.
  - `guard` (`tool/mobile_release.py check`) menghentikan run sebelum build bila salah satu syarat ini tidak terpenuhi:
    - versi tag sama dengan `versionName` Android;
    - versi iOS kedua target di `apps/ios/project.yml` sama, dengan build number dari rumus versionCode;
    - `docs/marketing/mobile-notes-version.txt` menyebut versi itu;
    - setiap locale punya catatan: Play maksimal 500 karakter, App Store maksimal 4000.
  - `android` menjalankan cek core dan Android, lalu membuat bundle yang ditandatangani upload key. Tag gagal bila key tidak ada atau bundle ditandatangani key debug (dicek dengan `keytool`).
  - `ios` menjalankan cek iOS di simulator iPhone terbaru, lalu archive dan export. Sertifikat tim (Apple Distribution dan Apple Development) masuk ke keychain sementara; profil diambil dengan kunci App Store Connect (`-allowProvisioningUpdates`). Build diunggah hanya pada tag.
  - `publish` jalan hanya bila tidak ada build yang gagal:
    - bundle ke Play `production`, `completed`, dengan catatan dan mapping R8;
    - build iOS ke review lewat `tool/asc_mac.py finish`.
  - Run manual di branch membangun dan menandatangani keduanya, tetapi tidak mengirim apa pun. Play hanya dibaca (`play.py check`), dan langkah App Store hanya melaporkan apa yang akan dilakukan.
- **`desktop-v<x.y.z>`** menjalankan `.github/workflows/desktop-release.yml`. Job `promote` serta input `msstore_commit` dan `snap_stable` dihapus.
  - Build Mac diunggah (`asc_mac.py upload --platform mac`) dan MSIX menjadi draf. Keduanya belum terlihat publik.
  - Setelah `mas`, `msstore`, dan `snapstore` lolos semua, `publish` melakukan tiga hal:
    - Mac ke review;
    - commit draf Microsoft Store;
    - snap ke `edge` dan `stable`.
- **Catatan rilis dulu, baru tag** (31 Desember, pemilik: "catatan rilis harus selalu di buat jadi push tag sudah siap dan submit"). Catatan ditulis bersama kenaikan versi, untuk semua toko dan bahasa.
  - Tag desktop berhenti di langkah pertama tiap job toko bila catatan versinya belum ada (`asc_mac.py tag-version`): `msstore/whats-new.json`, `app-store/<locale>/whats_new.txt`, dan `mac-notes-version.txt`. Tag mobile sudah diperiksa `guard`.
  - Deskripsi Microsoft Store dan snap ikut tag. Deskripsi App Store (`tool/asc.py listing`) dan Play (`tool/play.py listing`) dikirim terpisah, sebelum tag.
- **Pengulangan.** `repeat` pada tag membangun dan mengirim satu toko lagi. Di `publish`, langkah tiap toko jalan bila build toko itu jalan, walaupun langkah toko lain gagal.
  - `finish` yang diulang setelah submit berhasil tidak mengirim dua kali.
  - Versi lain yang sedang menunggu review atau sedang direview menghentikan `finish`, dan namanya disebut.
  - Rerun `publish` setelah commit Microsoft Store gagal dengan "not a draft". Rerun tidak pernah menerbitkan dua kali.
  - Microsoft Store yang masih memproses submission (atau belum pernah menerbitkan) hanya menahan Windows. `msstore_submit.py` keluar dengan kode 3 tanpa menulis apa pun, job `msstore` lolos dengan `draft=busy`, Mac dan snap tetap terbit, dan `publish` merah dengan pesan untuk menjalankan tag itu lagi dengan `repeat=windows`.
  - Build yang dibatalkan, termasuk yang kehabisan waktu, juga menahan `publish`, sama seperti build yang gagal.
  - Sejak 30 Desember `publish` hanya menghitung `success`: setiap build yang dipilih run itu harus sukses. Build yang tidak pernah dapat runner tidak dianggap `failure` maupun `cancelled` oleh `needs`, jadi daftar hitam hasil gagal tidak cukup.
- **Satu app saja** (30 Desember, pemilik: "push tag submit ke playstore", sementara iOS 1.0.5 masih menunggu review). `repeat=android` atau `repeat=ios` pada tag hanya memeriksa versi dan catatan app itu (`mobile_release.py check --only`). Push tag tetap memeriksa dan mengirim keduanya.
  - Tag untuk satu app dipasang di commit dengan `[skip ci]` di pesannya, jadi push tag tidak memulai run. Lalu run dimulai manual di tag itu dengan `repeat`.
  - Kalau run push tetap jalan, `guard` menghentikannya, karena versi iOS belum sama dengan tag. Tidak ada yang terkirim.
- **Secret.** Secret toko hanya ada di langkah yang tidak membangun. Satu pengecualian: langkah `xcodebuild` archive/export memegang `ASC_KEY_ID` dan `ASC_ISSUER_ID`, karena signing otomatis membutuhkannya, dan sertifikat tim menunggu di keychain sementara selama archive. Key Play hanya ada di job `publish`.
- **Environment `store`** hanya menerima tag `desktop-v*` (id 70917128) dan `mobile-v*` (id 73181510).

## Terukur (dry run di `ci/mobile-dry`, 29 Desember)

- **`guard`:** lolos dengan peringatan. iOS masih 1.0.5, Android 1.0.6, dan `whats_new_ios.txt` belum ada di 14 locale.
- **`ios`:** tiga masalah ditemukan dan diperbaiki. Archive, export, dan signing belum tercapai.
  - Teks iOS yang di-commit basi terhadap `strings.xml` (subjudul intro). Diperbaiki di `9b94228`.
  - Runner `macos-26` paling baru hanya punya Xcode 26.6 dengan simulator iOS 26.5, sedangkan Mac ini memakai 27.2. Xcode 26.6 gagal type-check satu ekspresi di `PageShotTests.swift`. Diperbaiki di `a810512`.
  - Run berikutnya duduk di tes iOS lebih dari 65 menit tanpa selesai, lalu dibatalkan. Kini setiap tes dibatasi 300 detik, log tes diunggah bila gagal, dan setiap job punya batas waktu (`ff0b05a`).
- **`android`:** dua masalah diperbaiki. Bundle dan signing belum tercapai.
  - `yes | sdkmanager` gagal karena pipefail. Diperbaiki di `2655e0b`.
  - `make_engine_icons.py --check` butuh fontTools: venv dengan `fonttools==4.69.1` (`0c38458`).
  - Tes core Rust lolos dan l10n ok.
- **`publish`:** belum tercapai.
- **Run berikutnya ditolak GitHub.** Pesannya: "recent account payments have failed or your spending limit needs to be increased". Kuota Actions org `hostedmcphq` habis; macOS dihitung 10 kali. Branch dan policy sementara (id 73181606) sudah dihapus.

## Terukur (30 Desember, repo public)

- **Repo dibuat public** (pemilik: "kita buat public saja repo nya kan free action"). Runner standar gratis untuk repo public, dan job langsung jalan. Sebelumnya: gitleaks bersih di 155 commit remote, email commit hanya noreply, tidak ada trigger dari fork.
- **Dry run `52645474446` (`repeat=all`):**
  - `guard` dan `android` lolos. AAB 1.0.6 (110006) ditandatangani upload key; fingerprint SHA-256-nya sama dengan `upload.jks`.
  - `ios`: semua tes lolos kecuali dua tes UI di simulator iOS 26.5 (Mac ini memakai 27.2):
    - `LongPressUITests.testSelectedTextMenuHasSearch`: menu edit iOS 26 memberi label `Forward` pada panah halamannya, iOS 27 memberi label `Next Page`. Tes kini mencari keduanya di baris menu itu. Hanya tes yang diubah.
    - `DataSaverUITests.testOneTapPlaysAFilmWhoeverTakesIt`, halaman `hidden`: **bug sungguhan di iOS sebelum 27** (target minimum iOS 17). Halamannya menyembunyikan video sampai datanya ada. Setelah tap, `give()` memulihkan `preload` dan `autoplay`, tetapi WebKit iOS 26.5 hanya memuat metadata lalu berhenti (event: `suspend` → `loadedmetadata`, networkState IDLE, tanpa `loadeddata`). Akibatnya video tidak pernah muncul. Perbaikan di `rust/src/app/video.js` (`resume`): video bisu yang autoplay-nya dipulihkan dimuat ulang dengan atribut asli halaman, hanya di WebKit (`!chromium`). Terbukti di probe CI iOS 26.5 dan di simulator 27.2.
  - Probe lain menunjukkan runner macOS lambat saat kapasitas GitHub terbatas: satu launch app sampai 83 detik, satu tes 484 detik. Karena itu batas per tes kini 900 detik, dan tes yang gagal diulang sekali (`CT_IOS_RETRY`). Bug sungguhan tetap gagal dua kali.
  - Archive, export, dan signing iOS belum tercapai, karena cek gagal lebih dulu.
- **Dry run `52666117053` (`e7e415f`):**
  - `android` lolos lagi. `publish` di branch membaca Play: `com.ctbrowser: access ok`, empat track. Key Play di CI berfungsi.
  - `ios` tidak pernah dapat runner ("The job was not acquired by Runner of type hosted even after multiple attempts"; GitHub: kapasitas macOS arm64 terbatas).
  - `publish` tetap jalan. Hasil `ios` bagi `needs` ternyata bukan `failure` maupun `cancelled`, jadi kondisi lama lolos. Di tag, ini berarti Android terbit tanpa iOS. Diperbaiki di kedua workflow: setiap build yang dipilih harus `success`. Workflow desktop memakai pola yang sama dan ikut diperbaiki.
- **Dry run desktop `52666120725` (`e7e415f`):** build Mac, Windows, dan snap amd64 + arm64 hijau. Ini termasuk e2e `savertaps datasaver` di Linux WebKitGTK untuk perubahan `video.js`.

- **Dry run 3 (`52668677224`):** `android` lolos. `ios` berhenti di dua tes yang menggantung di iOS 26.5: `PermissionTests.testAQuestionWaitsForASheetOnItsWayOut` dan `SheetTests.testClosedWithoutAnAnswer`.
  - **Sebab:** lembar yang sangat pendek bolak-balik antara dua tinggi tanpa henti, karena ruang bawahnya mengikuti safe area dan safe area mengikuti tingginya. Bug ini juga ada di iOS 27.2 (`testEveryHeightSettles` menggantung di kedua versi sebelum perbaikan).
  - **Perbaikan:** di `Sheet.swift`. 12 tes terkait lolos di 26.5 dan 27.2 di Mac ini. Archive, export, dan signing iOS masih belum terbukti di CI.

## Menunggu pemilik

1. **Billing Actions `hostedmcphq`.** Selesai 30 Desember: repo dibuat public, dan runner standar gratis untuk repo public. Catatan lama: Naikkan spending limit, atau tunggu kuota reset 1 Januari. Satu run mobile penuh memakan macOS 70 menit atau lebih (sekitar USD 0,062 per menit). Setelah itu dry run diulang: branch `ci/mobile-dry`, policy branch sementara, dan `repeat=all`.
2. **Tiga secret Android.** Selesai: pemilik memasangnya 30 Desember 2026 (00:18 UTC). Perintahnya, dijalankan dari root repo:
   ```
   gh secret set PLAY_SERVICE_ACCOUNT_JSON --env store -R hostedmcphq/ctbrowser < apps/android/play-service-account.json
   base64 -i apps/android/upload.jks | gh secret set ANDROID_UPLOAD_JKS_BASE64 --env store -R hostedmcphq/ctbrowser
   gh secret set ANDROID_KEY_PROPERTIES --env store -R hostedmcphq/ctbrowser < apps/android/key.properties
   ```
3. **Sebelum tag `mobile-v` pertama:**
   - iOS dinaikkan ke versi Android di `apps/ios/project.yml`;
   - `whats_new_ios.txt` diisi di 14 locale;
   - `docs/marketing/mobile-notes-version.txt` diisi.

   Selama iOS 1.0.5 masih direview, `finish` berhenti dan menyebut versi itu. Kerja iOS pemilik yang belum di-commit tidak ikut ke build CI.
4. **Signing iOS di CI belum terbukti.** Mac ini menandatangani dengan sertifikat "Apple Distribution" di keychain; runner tidak punya sertifikat itu. `APPLE_DIST_P12_*` adalah identitas Mac ("3rd Party Mac Developer Application") dan tidak bisa menandatangani iOS. Archive dengan `-allowProvisioningUpdates` harus membuat sertifikat development lewat kunci API (tiap runner baru bisa menambah satu sertifikat di tim 59T9LR42SG, yang juga dipakai BIShare), dan export butuh distribusi yang dikelola cloud (kunci dengan peran Admin, atau App Manager dengan akses sertifikat cloud). Archive dan export menjadi hal pertama yang dibuktikan di dry run berikutnya. Kalau gagal, cadangannya secret p12 "Apple Distribution" di keychain sementara, seperti `tool/build_mas.sh` untuk Mac.
   - **30 Des 2026, pemilik: "kunci appstore ada di bishare project, ambil disana".** p12 BIShare hanya ada di secret GitHub BIShare, dan secret tidak bisa dibaca balik. Identitas yang sama ada di keychain login Mac ini. Dua identitas diekspor dari situ dengan password acak, dicek bisa diimpor ke keychain sementara, lalu disimpan di environment `store`:
     - `IOS_DIST_P12_BASE64` / `IOS_DIST_P12_PASSWORD`: "Apple Distribution: PT BILLION JAYA GROUP (59T9LR42SG)", berlaku sampai 10 April 2027.
     - `APPLE_DEV_P12_BASE64` / `APPLE_DEV_P12_PASSWORD`: "Apple Development (QZ2WK458NG)", berlaku sampai 17 Maret 2027.
   - Job `ios` mengimpor keduanya ke keychain sementara setelah build tanpa secret dan sebelum archive, lalu menghapusnya di akhir job, apa pun hasilnya. Ini pola yang sama dengan CI BIShare. Karena identitas development sudah ada, Xcode tidak lagi membuat sertifikat baru di tiap runner. Archive dan export tetap belum terbukti sampai dry run berikutnya.
   - Sebelum Maret 2027, perbarui sertifikat development dan ganti kedua secret `APPLE_DEV_P12_*`.
5. **Snap belum terlihat publik.** API snap masih menjawab 404 ("No snap named 'ctbrowser' found"), walaupun rev 1 dan 2 sudah di `stable` sejak 29 Desember. Cek visibilitas di snapcraft.io/ctbrowser → Settings.
