# 2026-12-04 · Minggu 18: anggaran performa di ponsel (09 §8, gate G5)

## 1. Perangkat dan cara ukur

| Ponsel | SoC | Sistem | WebView | Sambungan |
|---|---|---|---|---|
| Redmi Note 8 | Snapdragon 665 (`trinket`): cpu0–3 Kryo 260 Silver ≤ 1,8 GHz, cpu4–7 Gold ≤ 2,0 GHz, semua turun sampai 300 MHz | PixelOS, Android 17 | 158.0.8127.46 | USB |
| REDMI Note 17 Pro (`2607DRA18G`) | SM6435 (`parrot`): cpu0–3 ≤ 1,8 GHz, cpu4–7 ≤ 2,4 GHz, lantai 691 MHz | HyperOS, Android 16 | 157.0.8103.50 | ADB nirkabel |

Build `assembleDevRelease` (R8 aktif) dengan `BuildConfig.MEASURE = true`: `core/Bench.kt` mencatat ke logcat `BI_BENCH`, dan `tool/bench/phone.py` menjalankannya lewat `am start --es bench …`. Hanya app dev (`net.billiongroup.bibrowser.dev`) yang dijalankan dan dihentikan; app pemilik tidak disentuh. Halaman digulir dengan `WebView.flingScroll` dari dalam app (HyperOS menolak `adb input`); Redmi Note 8 menerima `input swipe`, jadi satu putaran gesekan sungguhan ikut diukur di sana. Di build prod `MEASURE = false` dan R8 membuang `Bench`: DEX `prodRelease` arm64 tidak memuat string `BI_BENCH` (diperiksa 4 Desember 2026).

Pengukuran ulang dengan izin pemilik ("ya ukur semua"): Redmi Note 8 sesi penuh, lalu sesi singkat; Note 17 Pro sesi penuh setelah ADB nirkabel tersambung lagi.

## 2. Ringkasan terhadap 09 §8

| Metrik | Target | Redmi Note 8 | Note 17 Pro | Status |
|---|---|---|---|---|
| Cold start → frame pertama (`TotalTime`) | ≤ 400 ms | 617–809 ms (6 peluncuran); pertama setelah instal 1 841 ms | 620–972 ms (10 peluncuran); sesudah perbaikan 464–652 ms, median 476 (§4.1) | **Gagal** (§4) |
| Cold start → engine siap | ≤ 600 ms | 657–792 ms | 611–737 ms; pertama setelah instal 1 214 ms; sesudah perbaikan 420–565 ms (§4.1) | Lulus di Note 17 Pro sesudah perbaikan; Note 8 belum diukur ulang |
| Warm start | ≤ 150 ms | 55–68 ms | 100–117 ms, sekali 198 ms; sesudah perbaikan 104–150 ms | Lulus |
| `check` di Rust (layanan, korpus beranda) | p50 ≤ 50 µs, p99 ≤ 150 µs | p50 27,1–28,5, p99 51,5–57,0 µs (Standar) | engine saja: p50 11,5–12,1 / p99 25,7–27,8 µs (Standar), 15,3 / 31,9–33,0 µs (Maksimal) | Lulus |
| `shouldInterceptRequest` end-to-end | p95 ≤ 0,3 ms | p50 ± 0,30–0,35 ms, p95 0,8–9,6 ms | p50 0,24–0,31 ms, p95 2,3–3,6 ms | Gagal; kini informasi, bukan syarat (ADR-28, §3) |
| Waktu muat, adblock ON vs OFF (G5, ADR-28) | median ON ≤ OFF per situs | belum diukur | ON 2,8–5,6 kali lebih cepat di 5 situs (§3.4) | Lulus di Note 17 Pro |
| Build engine dari teks | ≤ 2 s | — | 233 ms (Standar), 440 ms (Maksimal) | Lulus |
| `deserialize` `engine.dat` | ≤ 150 ms | dimuat + dipasang 72–110 ms | 10–11 ms (Standar), 18 ms (Maksimal); dimuat + dipasang di app 96–124 ms | Lulus |
| Memori engine | ≤ 25 MB | — | 10,9 MB (Standar), 20,1 MB (Maksimal) | Lulus (§5) |
| Ukuran `engine.dat` | ≤ 22 MB | — | 9,44 MB (Standar), 18,11 MB (Maksimal) | Lulus |
| Frame janky dan deadline terlewat | ≤ 1% | 0–0,79% (15 putaran fling, 1 putaran gesekan 0,24%) | 0% (15 putaran fling); ulang sesudah perbaikan 0–0,04% | Lulus |
| Latensi input | ≤ 1% | tidak bermakna (§6) | — | Belum terukur |
| Pindah ke tab hidup | ≤ 100 ms | 23–33 ms | 14–27 ms | Lulus |
| Pindah ke tab beku, saran omnibox 50k history | | belum diukur | belum diukur | — |
| APK arm64 | ≤ 6 MB (07 §8) | 2,82 MiB (`prodRelease`) | | Lulus |

PSS seluruh proses setelah sesi (informasi, tanpa target): 205 MB (Note 8), 259 MB (Note 17 Pro).

## 3. `shouldInterceptRequest` (G5)

### 3.1 Angka

Live = memuat detik.com dan kompas.com. Replay = 2 000 request terakhir yang diperiksa, dijalankan lagi lewat `BiCore.check` di satu thread (`bench replay`): "rapat" berurutan tanpa jeda, "jarang" berjeda 3 ms seperti saat halaman dimuat. "JNI saja" = request yang sama sebagai frame utama, yang dijawab Rust sebelum engine (hanya lintas JNI dan string).

| Pengukuran | Note 8 p50 / p95 | Note 17 Pro p50 / p95 |
|---|---|---|
| Live, wall | ± 300–346 / 800–9 600 µs | 239–307 / 2 263–3 626 µs |
| Live, CPU thread | 280–305 / 620–911 µs | 215–267 / 569–701 µs |
| Replay rapat, JNI + Rust | 24,5–48,1 / 58–85 µs (core besar); 111,7 / 258,5 µs (core kecil) | 25,4–29,6 / 50,3–55,7 µs |
| Replay rapat, JNI saja | 3,6–4,0 / 4,1–4,8 µs (core besar); 10,6 / 17,0 µs (core kecil) | 1,8 / 2,4 µs |
| Replay jarang, JNI + Rust | 253 / 427 µs (core besar); 319 / 424 µs (core kecil) | 158–181 / 350–361 µs (core besar); 422–499 / 669–1 061 µs (core kecil) |
| Clock CPU saat replay (median) | rapat 1 804 MHz, jarang 1 305 MHz (core kecil) | rapat 2 400 MHz, jarang 691 MHz (kedua cluster) |

### 3.2 Temuan

- **JNI bukan penyebab.** Lintas JNI dan string 2–4 µs di core besar, 11 µs di core kecil Note 8.
- **Kode yang sama 5–10 kali lebih lambat saat thread banyak tidur.** Request, thread, dan core sama; hanya jeda yang berbeda. Clock terbaca turun ke lantai (691 MHz di Note 17 Pro) saat jeda 3 ms, dan cache dingin setelah tidur. Pola live sama dengan replay jarang. App tidak mengatur clock CPU (tanpa root); `PerformanceHintManager` (ADPF) ditujukan untuk loop frame app sendiri, bukan thread pool Chromium.
- **Pemanggilan paralel, bukan serial.** WebView memanggil dari thread `ThreadPoolForeg`, sampai 6 sekaligus (terukur). Biaya per request tidak menumpuk per halaman; tiap request mulai ± 0,3 ms lebih lambat.
- **Ekor adalah antrean CPU.** Wall p95 3–10 ms sementara CPU p95 0,6–0,9 ms: thread menunggu giliran saat halaman dimuat. Kunci di jalur `check` pendek (`page_exceptions` 16 entri, `stats.tabs` hanya saat diblokir).
- **`opt-level = "3"` tidak sepadan.** `bench_check` di Note 8, tiga putaran: `"s"` p50 28,1–28,5 µs, `"3"` 25,1–25,9 µs, `"2"` 25,1–25,9 µs; `libbi_core.so` gzip 2,26 → 3,03 MB (`"3"`) / 2,89 MB (`"2"`). −11% waktu untuk +34% ukuran; ADR-14 tetap.

Kesimpulan: target p95 ≤ 0,3 ms tidak tercapai di kedua ponsel, dan penyebabnya ada di penjadwal dan clock CPU, bukan di kode yang bisa dipercepat. Pemilik memilih mengukur G5 dari waktu muat halaman, adblock ON terhadap OFF (ADR-28, 08 §5).

### 3.3 Percobaan pertama waktu muat (emulator, tidak sah)

`phone.py --pageload 3` di emulator `bibrowser-test` (WebView 158.0.8127.46), 4 Desember 2026. Angkanya tidak dipakai untuk G5:

- Muat dengan adblock OFF melaporkan request diblokir (detik.com 7, cnn.com 27, cnnindonesia.com 2), padahal OFF harus 0.
- `onPageFinished` datang lebih cepat dari yang mungkin dengan cache kosong (cnn.com OFF 72 dan 98 ms) atau sebelum halaman tampil.
- 5 dari 30 muat tanpa `onPageFinished` dalam 45 detik.

Dugaan, belum dibuktikan: ON dan OFF situs yang sama dimuat berurutan, dan `onPageFinished` dari muat sebelumnya lolos pemeriksaan `Bench.ours()` yang hanya mencocokkan host, lengkap dengan hitungan blokirnya. Cara ukur diperbaiki (§3.4) dan G5 diukur ulang di ponsel.

### 3.4 Waktu muat di REDMI Note 17 Pro (sah)

`phone.py --pageload 3`, build dev, 4 Desember 2026 (izin pemilik: "coba test di redmi sekarang dan ukur"). Cara ukur sesudah perbaikan: tiap muat membuka tab baru dan menutup tab lain, dan `Bench` hanya menerima `onPageCommitVisible` dan `onPageFinished` dari tab itu (`Bench.loadTab`). ON dan OFF bergantian siapa yang lebih dulu. Hasil sah: muat OFF selalu 0 diblokir, dan 30 dari 30 muat sampai `onPageFinished`.

Median dari 3 muat per mode, ms. "Tampil" = `onPageCommitVisible`, "Selesai" = `onPageFinished`.

| Situs | Tampil ON | Tampil OFF | Selesai ON | Selesai OFF | Diblokir ON |
|---|---|---|---|---|---|
| detik.com | 324 | 211 | 2 872 | 16 172 | 27 |
| kompas.com | 486 | 300 | 1 591 | 6 836 | 10 |
| tribunnews.com | 601 | 336 | 800 | 2 255 | 4 |
| cnnindonesia.com | 410 | 252 | 4 683 | 13 436 | 17–31 |
| cnn.com | 560 | 684 | 5 983 | 19 872 | 20–22 |

**G5 lulus di Note 17 Pro:** Selesai ON lebih cepat dari OFF di kelima situs, 2,8 sampai 5,6 kali. Rentangnya lebar dengan 3 muat (cnn.com Selesai ON 3 950–8 454 ms, OFF 7 447–30 355 ms); angka per muat ada di keluaran `phone.py`. Redmi Note 8 belum diukur ulang.

Temuan di luar syarat G5: Tampil ON lebih lambat dari OFF di 4 dari 5 situs, +113 sampai +265 ms (median). Pengguna melihat halaman mulai tampil sedikit lebih lambat, walau halaman selesai jauh lebih cepat. Penyebab belum diselidiki (perlu trace).

Sesi penuh yang sama (informasi): intercept live wall p50 0,26–0,34 ms, p95 1,2–5,9 ms; `bench replay` rapat 944 request (5 situs) JNI + Rust p50 33–34 / p95 93–104 µs, JNI saja p50 2,0 / p95 4,0–4,3 µs. Korpus replay berbeda dari minggu 18 (2 000 request, 2 situs), jadi angkanya tidak dibandingkan langsung.

## 4. Cold start

Tanda waktu dev (`Bench.mark`, ms sejak proses mulai), Note 17 Pro, satu peluncuran (`TotalTime` 755 ms):

| Tanda | ms |
|---|---|
| `BiApp.onCreate` selesai (`initCore` + settings 34–40 ms) | 100 |
| `BrowserActivity.onCreate` mulai | 130 |
| setelah `secureDns.apply` (library WebView dimuat di jendela ini) | 289 |
| UI selesai dibangun | 348 |
| callback restore: WebView tab aktif dibuat | 379 → 417 |
| `onDraw` pertama | 497 |
| frame tampil (`Displayed`) | ± 678 |

Redmi Note 8, log satu peluncuran (`TotalTime` 805 ms): `libbi_core.so` dimuat +103 ms, `initCore` + settings 121 ms (selesai +204), `WebViewFactory` +244, library Chromium +429.

Temuan: WebView tab yang dipulihkan dibuat sebelum frame pertama. Antara `onDraw` pertama dan frame tampil ada ± 180 ms; dugaannya inisialisasi GPU Chromium untuk WebView yang ikut digambar (belum dibuktikan dengan trace). Saat app dibuka lewat link, WebView tab aktif lama tetap dibuat dulu, baru tab link. Di Note 8, `initCore` + settings memakan 121 ms di main thread (34–40 ms di Note 17 Pro). Era Flutter mencatat 486–601 ms di Note 8 (09 §8.1); app native kini lebih lambat di metrik ini. Perbaikan yang dikerjakan sesudah pengukuran ini:

- `HostScripts` tidak lagi menanyakan `WebViewFeature` di konstruktornya (pertanyaan itu memuat WebView di `onCreate`); kini lazy, saat WebView pertama dipasang.
- `BrowserActivity.createWebView` menunda WebView sampai frame pertama tampil (`watchFirstFrame`), lalu hanya untuk tab yang masih di depan. Dibuka lewat link: tab lama tidak lagi dibuatkan WebView.

Emulator `bibrowser-test`, enam cold start berurutan per build: `TotalTime` median 1 534 → 1 016 ms, `onDraw` pertama 653–1 069 → 365–783 ms, engine siap 1 074–1 990 → 669–1 285 ms. Emulator berisik (rentang ± 500 ms); angka ponsel diukur ulang nanti.

### 4.1 Sesudah perbaikan, REDMI Note 17 Pro

`phone.py` sesi penuh, 4 Desember 2026, lima cold start berurutan (`am force-stop`, lalu `am start -W`):

| Metrik | Minggu 18 | Sesudah perbaikan |
|---|---|---|
| `TotalTime` cold start | 620–972 ms | 652, 561, 475, 464, 476 ms (median 476) |
| Engine siap sejak proses mulai (Maksimal, 24 list) | 611–737 ms | 420–565 ms (median 442) |
| Warm start | 100–117 ms, sekali 198 ms | 104–150 ms (median 113) |

Engine siap kini lulus (≤ 600 ms). Cold start turun ± 30% tetapi masih di atas target ≤ 400 ms. Frame saat menggulir: janky dan deadline terlewat 0–0,04% (15 putaran; tribunnews.com putaran 1 hanya 3 frame karena halaman belum bisa digulir, tidak dihitung). Pindah ke tab hidup 13–31 ms. PSS seluruh proses 265 MB.

## 5. Memori engine

Di app, `rss_delta` di sekitar `adblock.loadEngine` memberi +16–17 MB (Note 8, Standar) dan +28–31 MB (Note 17 Pro, Maksimal). Angka itu batas atas: engine dimuat di thread latar bersamaan dengan inisialisasi WebView di proses yang sama. Diukur bersih dengan `fase0_spike check` di proses terpisah (cara Fase 0) di Note 17 Pro: 10,9 MB (Standar) dan 20,1 MB (Maksimal). Puncak saat build dari teks: +38,3 MB (Standar), +57,7 MB (Maksimal).

## 6. Frame dan latensi input

Note 8: 542–832 frame per putaran (60 Hz), janky dan deadline terlewat 0–0,79%, percentil durasi frame p50 10–32 ms, p99 14–36 ms (informasi). Note 17 Pro: 2 152–3 148 frame per putaran (120 Hz), 0%, p50 11–18 ms, p99 16–28 ms.

Kolom "High input latency" di `gfxinfo` memberi 0–200% di Note 8, juga pada putaran `input swipe` sungguhan (183%): jumlahnya melebihi frame, jadi tidak bisa dipakai sebagai persentase frame. `phone.py` tidak lagi mencetaknya. Target 09 §8.3 baris latensi input perlu cara ukur lain.

## 7. Ukuran

`tool/size_report.py` pada `prodRelease`: arm64 2,82 MiB (`libbi_core.so` 2,17, DEX 0,34, resource 0,23, aset 0,07: `licenses.json` minggu 18 masuk di aset), armeabi-v7a 2,63 MiB, x86_64 2,92 MiB.
