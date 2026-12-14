# Fase 0 · Baseline terukur

Tanggal: 3 November 2026 · Gate: G0 (08 §5) · Keputusan turunan: ADR-04 (terverifikasi), ADR-14, ADR-15, ADR-16, ADR-17

## 1. Lingkungan

| Hal | Nilai |
|---|---|
| Host | Mac Apple Silicon, rustc 1.94.1, Flutter 3.47.7, FRB 2.13.0, NDK 27.0.12077973 |
| Perangkat uji | Emulator `planvi-pixel`: arm64-v8a, Android 16, RAM 2 GB. CPU = CPU host (virtualisasi), jadi latensi lebih cepat dari ponsel kelas bawah; RAM mewakili kelas bawah |
| Alat | `rust/examples/fase0_spike.rs` (build, serialize, deserialize, latensi per request, CSS kosmetik, RSS dari `/proc/self/statm`) |
| Korpus | 4.614 URL subresource dari HTML statis 10 beranda (kompas, detik, tribunnews, liputan6, cnnindonesia, okezone, suara, sindonews, cnn, theguardian) lewat `tool/bench/extract_urls.py`, + 1.000 URL iklan/pelacak sintetis berpola nyata `tool/bench/ad_urls.tsv` |
| List | Diunduh 3 November 2026 dari URL katalog 09 §3.2, `!#include` di-resolve |

Korpus HTML statis tidak memuat request yang dibuat skrip, jadi persentase blokir di korpus beranda (2,5%) adalah batas bawah. Kecepatan per request tetap representatif.

## 2. Engine per preset (emulator arm64)

| Preset | List | Baris | `engine.dat` | Build | Puncak RSS build | `deserialize` | RSS engine |
|---|---|---|---|---|---|---|---|
| 3 list awal (EasyList, EasyPrivacy, ABPindo), host | 3 | 145.149 | 6,08 MB | 94 ms | — | 1,2 ms | — |
| Standar, `"z"` | 13 | — | 11,08 MB | 195 ms | + 25,8 MB | 27,1 ms (pertama, cache dingin) | 12,5 MB |
| Standar, `"s"` | 13 | — | 11,08 MB | 98 ms | + 25,9 MB | 7,6 ms | 12,3 MB |
| Standar + AdGuard Base, `"s"` | 14 | — | 14,90 MB | 121 ms | + 33,9 MB | 5,1 ms | 16,9 MB |
| Maksimal, `"z"` | 25 | — | 19,87 MB | 302 ms | + 44,7 MB | 8,0 ms | 21,8 MB |
| Maksimal, `"s"` | 25 | — | 19,87 MB | 160 ms | + 45,0 MB | 6,8 ms | 21,9 MB |
| Maksimal, hybrid (`"z"` + `adblock`/`regex-automata`/`memchr` di `3`) | 25 | — | 19,87 MB | 175 ms | — | 7,9 ms | 21,4 MB |
| Semua + URLhaus + phishing, host | 27 | 582.318 | 37,90 MB | 475 ms | + 188 MB | 7,7 ms | ± 77 MB (host, `ps`) |
| URLhaus saja, host | 1 | 109.585 | 14,71 MB | 129 ms | — | — | ± 30 MB (host) |

## 3. Latensi `check_network_request` (emulator arm64, setelah warm-up)

| Preset / profil | Korpus beranda p50 / p90 / p99 / max | URL iklan p50 / p99 | Diblokir (iklan) |
|---|---|---|---|
| Standar `"z"` | 9,1 / 14,0 / 21,2 / 102,5 µs | 5,4 / 12,6 µs | 96,7% |
| Standar `"s"` | 4,5 / 6,9 / 12,2 / 80,8 µs | 2,6 / 5,6 µs | 96,7% |
| Standar hybrid | 5,2 / 8,6 / 13,7 / 31,8 µs | 3,1 / 8,0 µs | 96,7% |
| Maksimal `"z"` | 11,2 / 16,3 / 28,0 / 160,2 µs | 6,5 / 13,8 µs | 100% |
| Maksimal `"s"` | 5,7 / 9,1 / 28,4 / 211,0 µs | 3,3 / 7,5 µs | 100% |
| Maksimal hybrid | 6,2 / 9,8 / 15,9 / 50,5 µs | 3,5 / 7,8 µs | 100% |

`url_cosmetic_resources` (kompas.com): Standar 586 µs `"z"` / 346 µs `"s"`, Maksimal 624 µs `"z"` / 488 µs `"s"`; ± 5.000–5.600 selector per host (sebagian besar selector generik kompleks yang selalu dikembalikan). Target p99 < 50 µs (09 §8.2) terpenuhi di semua varian; nilai max tunggal > 50 µs adalah kompilasi regex pertama atau jeda penjadwal.

## 4. Ukuran

`libbi_core.so` arm64 dengan probe `api/spike.rs` (adblock + SQLite bundled + FRB):

| Profil | Mentah | gzip -9 |
|---|---|---|
| `"z"` | 4.024.216 B | 1.877.462 B |
| `"s"` | 4.419.000 B | 1.871.982 B |
| hybrid | 4.420.248 B | 1.908.387 B |

APK release `--split-per-abi --obfuscate --tree-shake-icons`, `opt-level = "s"`:

| APK | `.so` tidak dikompresi (default AGP) | `useLegacyPackaging = true` + R8 |
|---|---|---|
| arm64-v8a | 18,49 MB | **8,46 MB** (libflutter 5,23 · libbi_core 1,79 · libapp 0,96 · dex 0,23) |
| armeabi-v7a | 14,63 MB | 7,70 MB |
| x86_64 | 19,94 MB | 8,71 MB |

Unduhan list (gzip -9, include di-resolve, tanpa regional): Standar 2,7 MB, Maksimal 5,2 MB. Teks mentah di disk: 9,3 / 18,1 MB.

## 5. Perangkat fisik: Redmi Note 8

`ginkgo`, Snapdragon 665 (Adreno 610), Android 11, RAM 3,7 GB, binary spike yang sama.

| Preset / profil | Build | `deserialize` | RSS engine | Beranda p50 / p90 / p99 | Iklan p50 / p99 | CSS kosmetik kompas.com |
|---|---|---|---|---|---|---|
| Standar `"z"` | 1.030 ms | 17,6 ms | 12,8 MB | 55 / 81 / 113 µs | 32 / 72 µs | 3,8 ms |
| Standar `"s"` | 505 ms | 14,0 ms | 12,8 MB | 30 / 44 / 70 µs | 18 / 39 µs | 2,0 ms |
| Maksimal `"z"` | 1.681 ms | 26,3 ms | 21,9 MB | 66 / 94 / 140 µs | 39 / 74 µs | 3,6 ms |
| Maksimal `"s"` | 863 ms | 26,1 ms | 21,8 MB | 36 / 52 / 90 µs | 22 / 42 µs | 2,1 ms |
| Maksimal hybrid | 834 ms | — | — | 40 / 57 / 94 µs | 23 / 44 µs | — |
| Maksimal `opt-level = 3` | 778 ms | — | — | 32 / 46 / 79 µs | 19 / 37 µs | — |

`Request::new` saja: p50 6,5 µs, p99 11,7 µs. `libbi_core.so` dengan `opt-level = 3`: 5.211.672 B mentah, 2.257.256 B gzip (+ 385 KB dari `"s"`).

FRB di perangkat: `integration_test/fase0_probe_test.dart` lulus (instal pertama ditolak MIUI dengan `INSTALL_FAILED_USER_RESTRICTED` sampai pemilik mengizinkan).

Cold start APK release arm64 scaffold (`am start -W`, `TotalTime`, setelah `force-stop`):

| Renderer | Hasil (ms) |
|---|---|
| Impeller (Vulkan gagal → GLES) | 3.331, 1.952, 2.465, 1.894, 1.910; ulang: 2.472, 1.853, 1.879, 1.871 |
| Skia (`EnableImpeller = false`) | 445, 463, 379, 438 |

`RustLib.init()` di dalam angka itu: 6 ms (sekali 19 ms dan 38 ms pada peluncuran pertama setelah instal).

## 6. Kesimpulan

1. G0 lulus di emulator dan di Redmi Note 8 setelah target latensi direvisi (ADR-16): FRB → Rust → adblock + SQLite jalan (`integration_test/fase0_probe_test.dart`), `Engine: Send + Sync` (`rust/tests/engine_sync.rs`), deserialize ≪ 150 ms, p99 ≪ 50 µs, APK 8,46 MB ≤ 10 MB.
2. `"s"` mengalahkan `"z"` dan hybrid: dua kali lebih cepat, gzip sama → ADR-14.
3. Memori dikendalikan oleh pilihan list, bukan oleh engine: URLhaus/phishing dikeluarkan dari preset, Maksimal tetap di bawah 25 MB RSS → ADR-15.
4. `!#include` uBO wajib di-resolve; tanpanya `filters.txt` uBO hanya header.
5. Perangkat fisik kira-kira 6× lebih lambat dari emulator. p99 50 µs tidak tercapai dengan flag apa pun yang masuk akal → ADR-16.
6. Cold start ditentukan renderer, bukan Rust: Impeller GLES 1,9 s vs Skia 0,4 s → ADR-17.
7. Belum diukur: latensi `shouldInterceptRequest` end-to-end (Fase 2/5), cold start app lengkap (Fase 2).
