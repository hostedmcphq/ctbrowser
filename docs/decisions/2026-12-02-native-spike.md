# 2026-12-02 · Spike native Android (minggu 9, G-NATIVE)

Perangkat: REDMI Note 17 Pro 5G (Android 16, layar 120 Hz), USB. Redmi Note 8 belum terhubung; bagiannya menyusul. App native: `apps/android`, flavor `dev`, build release (R8, `libbi_core.so` profil release). App Flutter: build prod minggu 8 yang terpasang di perangkat yang sama.

## Ukuran (APK split, release)

| | Native | Flutter |
|---|---|---|
| arm64-v8a | 2.519.945 B (2,52 MB) | 11.637.465 B (11,64 MB) |
| armeabi-v7a | 2.311.255 B | — |
| x86_64 | 2.639.614 B | — |

Isi APK native arm64 (terkompresi): `libbi_core.so` 2,34 MB (5,69 MB mentah), `classes.dex` 0,08 MB, font 19 KB, ikon dan resource ± 0,05 MB. Spike berisi satu tab; DEX akan naik dengan layar lain.

## Start dan filter

| Ukuran | Native | Cara |
|---|---|---|
| Peluncuran pertama setelah instal | 841 ms | `am start -W`, `TotalTime` |
| Cold start | 587 / 543 / 563 ms | `am force-stop` lalu `am start -W`, 3 kali |
| `System.loadLibrary` + `initCore` | 35 ms | log `BI_START` |
| First run: 25 list diunduh, divalidasi, engine dibangun | 5,0 s | log `BI_FILTERS` |
| detik.com | 21 request diblokir, tanpa iklan terlihat | screenshot |

Cold start Flutter tidak diukur dengan cara yang sama hari ini (peluncuran pertama setelah instal 906 ms). Target 09 §8.1 (≤ 250 ms kelas atas) belum tercapai di spike; dicatat untuk Fase 5.

## Frame saat menggulir detik.com

Gesekan manual oleh pemilik, 12 per putaran (8 ke bawah, 4 ke atas). Adb tidak bisa menyuntik sentuhan di HyperOS (`INJECT_EVENTS`), dan opsi "USB debugging (Security settings)" tidak ada di perangkat ini.

`dumpsys gfxinfo` tidak sebanding antar app: lapisan Flutter digambar di `SurfaceView` di luar HWUI, jadi `gfxinfo` Flutter hanya menghitung frame Android View (594–698 frame, janky 1,2–1,4%). Pembanding dipakai `dumpsys SurfaceFlinger --timestats` per lapisan app:

| App | Putaran | Frame | Janky (SurfaceFlinger) | Rata-rata fps | Saat bergerak: tampil di 120 Hz / 60 Hz / ≥ 24 ms |
|---|---|---|---|---|---|
| Flutter | 2 | 501 | 218 (43,5%) | 42 | 59% / 31% / 11% |
| Flutter | 3 | 970 | 346 (35,7%) | 54 | 65% / 28% / 7% |
| Native | 1 | 939 | 7 (0,7%) | 95 | 99% / 0% / 1% |
| Native | 2 | 1.063 | 4 (0,4%) | 102 | 99% / 1% / 1% |

`gfxinfo` native, 3 putaran manual: janky 0,06% / 0,78% / 0,14%, deadline terlewat 3 / 15 / 2; p50 8 ms, p90 12–14 ms. Uji `flingScroll` dari dalam app (dev, `--es bench scroll`): janky 0,05% / 0% / 0%.

## Redmi Note 8 (PixelOS Android 17, WebView 157, layar 60 Hz, RAM 3,7 GB)

Uji otomatis lewat `adb shell input swipe` (PixelOS mengizinkan), 12 gesekan × 3 putaran di detik.com. App Flutter diuji dari build Flutter flavor `dev` (paket yang sama dengan native dev, dipasang bergantian; app prod pemilik tidak disentuh).

| App | Putaran | Janky SurfaceFlinger (lapisan yang menggambar) | Tepat 60 Hz saat bergerak | ≥ 24 ms |
|---|---|---|---|---|
| Native | 1 / 2 / 3 | 1,2% / 1,0% / 0,0% | 95% / 94% / 94% | 1% / 1% / 1% |
| Flutter (lapisan `SurfaceView`) | 1 / 2 / 3 | 0,0% / 0,0% / 0,0% | 90% / 91% / 89% | 8% / 7% / 8% |

`gfxinfo` native: janky 1,31% / 1,36% / 1,23%. Di layar 60 Hz SurfaceFlinger tidak menandai frame Flutter yang lambat sebagai janky (deadline sendiri), jadi pembanding yang dipakai adalah porsi frame yang tampil tepat 60 Hz dan yang ≥ 24 ms: native 94–95% tepat dan 1% lambat, Flutter 89–91% tepat dan 7–8% lambat.

| Start | Native | Flutter |
|---|---|---|
| Peluncuran pertama setelah instal | 2.674 ms | — |
| Cold start (3 kali) | 740 / 654 / 570 ms | 1.070 / 772 / 790 ms |
| `initCore` (first run, termasuk migrasi dan katalog) | 286 ms | — |
| First run: 13 list (preset Standar, RAM ≤ 4 GB) diunduh + engine | 6,4 s | 7,0 s (Fase 2, MIUI) |

## Kesimpulan

- Ukuran: lulus (≤ 6 MB), 2,52 MB vs 11,64 MB.
- Frame di REDMI Note 17 Pro: lulus kriteria revisi (janky berbasis deadline ≤ 1%, tidak lebih buruk dari Flutter): native 0,4–0,7% janky di SurfaceFlinger dengan 99% frame tepat 120 Hz, Flutter 36–44% janky.
- Adblock dan kosmetik berjalan di app native (filter penuh, detik.com bersih).
- Redmi Note 8: frame lebih baik dari Flutter (lambat 1% vs 7–8%), janky di batas 1% (`gfxinfo` 1,2–1,4%, SurfaceFlinger 0–1,2%). Cold start 570–740 ms, lebih cepat dari Flutter (772–1.070 ms) tetapi **gagal** target ≤ 400 ms. Cold start masuk pekerjaan Fase 5 (start lazy `initCore`, tampilan pertama tanpa menunggu WebView); kriteria G-NATIVE untuk cold start dinilai relatif terhadap Flutter (lebih cepat: lulus), target absolut tetap di 09 §8.1.
- Belum: fixture adblock instrumented di emulator.
