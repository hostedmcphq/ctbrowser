# 06 · Mobile App (Android, Kotlin)

Versi 1.20 · 31 Desember 2026 · berjalan (§18.1: laporkan situs rusak; versi 1.19 — §8.10: tangkapan layar halaman penuh; versi 1.18 — §8.9: hemat data; versi 1.17 — §8.8: profil di Android dan iOS; versi 1.16 — §8.7: setelan ala Via, docs/decisions/2026-12-07-setelan-via.md; versi 1.15 — rebrand CTBrowser, docs/decisions/2026-12-07-rebrand-ctbrowser.md: paket `com.ctbrowser`, `CtApp`, `CtCore`, target iOS `CTBrowser`, tag log `CT`; versi 1.14 — `SiteButton` dan `showSiteSheet` menggantikan `ShieldCounter`, `showShieldSheet` dan `showSiteInfoSheet`; iOS `ShieldPanel` dihapus; versi 1.13 — §8.7: laporan privasi dan view source, docs/decisions/2026-12-05-laporan-privasi.md; versi 1.12 — §9: halaman unduhan dengan tab jenis file, docs/decisions/2026-12-06-halaman-unduhan.md; versi 1.11 — §11: tata letak RTL bahasa Arab diuji pemilik di Redmi; versi 1.10 — halaman status menggantikan `ErrorView`, `CertificateView`, `InsecureSiteView` dan `BlockedPageView`, docs/decisions/2026-12-05-halaman-status.md; versi 1.9 — snack bar berupa kapsul, di pengalih tab di tempat tombol New tab; versi 1.8 — §16: `versionCode` 11001–11002 terpakai uji ukuran di internal testing, rumus baru 1.0.0 → 110000; `useLegacyPackaging = false`; versi 1.7 — §11: UI dalam 13 bahasa listing; versi 1.6 — minggu 16: grup tab, Reading list, mode baca, simpan offline, data situs, widget, PiP, cari teks terpilih; versi 1.5 — minggu 15: menu tekan lama, find in page, print, Add to Home screen, tab tertutup tersimpan, suara, paste and go, pintasan launcher §8.7; versi 1.4 — minggu 14: unduhan §9, Secure DNS §7, login situs, Site settings dan izin situs §8.7; versi 1.3 — kelas sesuai kode, tes instrumented, migrasi selesai; versi 1.2 — UI native Kotlin menggantikan Flutter, ADR-24; fitur halaman setara Chrome §8.7; versi 1.1 — Fase 0 selesai; versi 1.0 — 3 November 2026, draf)

Dokumen ini menjelaskan app Android: lapisan, fitur, Store, navigasi, integrasi WebView dan Rust, build release, pengujian, dan migrasi dari implementasi Flutter (selesai 4 Desember 2026). Desain perilaku browser (tab, adblock, omnibox) ada di 09; kontrak Rust di 03; arah visual di DESIGN.md.

---

## 1. Prinsip

1. **Frame dulu, sisanya nanti.** `CtApp.onCreate` hanya memuat `libct_core.so` dan memanggil `initCore` (sync, < 15 ms). `BrowserActivity` menggambar toolbar dan tab terakhir; engine adblock, saran, dan history dimuat sesudahnya di `CoreExecutor`.
2. **View tidak memanggil `Core`.** Alur: View → Store → `Core` → JNI. Pengecualian yang disengaja: `FastInterceptor` dan `HostScripts` memanggil fungsi JNI bertipe langsung karena berada di hot path (§8).
3. **Invalidasi sesempit mungkin.** Progress, penghitung blokir, dan omnibox adalah View sendiri yang hanya di-`invalidate` saat nilainya berubah; WebView tidak pernah dilepas dari hierarki karena state navigasi berubah.
4. **Tanpa pustaka berat.** Hanya `androidx.webkit`, `androidx.recyclerview`, `androidx.swiperefreshlayout` (00 §3.2). Dependensi baru menyebut biaya ukurannya (00 §1.3).
5. **UI thread tidak menunggu Rust.** Semua panggilan dispatcher (ADR-25) di `CoreExecutor`; hasil kembali lewat `Handler` main looper.

---

## 2. Lapisan

```mermaid
flowchart TB
  subgraph ui["ui + layar"]
    V[Activity / Screen / View kustom]
  end
  subgraph state["store"]
    S[Store per fitur<br/>listener ke View]
  end
  subgraph platform["adapter platform"]
    WV[TabWebView]
    INT[FastInterceptor]
    HS[HostScripts]
    DL[DownloadGateway]
    NET[FilterFetcher / Http]
    TH[ThumbnailStore]
  end
  CORE[core/Core.kt — JNI + CoreExecutor]
  V --> S --> CORE
  V --> platform
  INT --> CORE
  HS --> CORE
  NET --> S
```

| Lapisan | Boleh mengimpor | Tidak boleh |
|---|---|---|
| Layar dan View (`*/…Screen.kt`, `*/…View.kt`) | Store, `ui/`, adapter platform | `core/CtCore` (JNI mentah) |
| Store (`*/…Store.kt`) | `core/Core`, interface sumber data, Kotlin standar | `android.view`, `android.widget` |
| Adapter platform | `android.webkit`, `androidx.webkit`, `core/` | Store dan View |
| `core/` | `org.json`, `java.util.concurrent`, `android.os.Handler` | Semua di atas |

Aturan impor diperiksa `tool/check.sh android` (grep impor terlarang) sampai ada aturan lint sendiri.

---

## 3. Struktur fitur

Paket di bawah `com.ctbrowser` (01 §4):

| Paket | Isi |
|---|---|
| `core` | `CtCore` (deklarasi `external`), `Core` (dispatcher + `CoreException`; transport dan pemeriksa thread bisa diganti untuk tes JVM), `CoreExecutor` (pool, lane serial, main thread: `run`, `execute`, `serial`, `post`, `postDelayed`, `cancel`), `Http`, `DeviceInfo` (RAM, negara SIM, browser default, share, profil incognito), `Model.kt` (`DisplayUrl`, `EngineStatus`, `Format`) |
| `browser` | `BrowserActivity` (juga menu), `Chrome.kt` (`TopBar`, `OmniboxView`, `ProgressLine`, `SiteButton`, `TabCountButton`), `Suggestions.kt` (`OmniboxStore`, `SuggestionsView`), `TabWebViews` (WebView per tab, klien, pencatatan kunjungan, viewport desktop), `FastInterceptor`, `HostScripts`, `NewTabView`, `IncognitoIntroView`, `SiteIconView`, `Sheets.kt` (lembar shield dan info situs, `SiteData`, `confirmSheet`, `promptSheet`, `inputField`, `primaryButton`), `Screens` (layar per nama rute), `KeyboardFocus`, `PageActions.kt` (`PageActions`: menu tekan lama, print, Add to Home screen; `FindBar`), `PermissionBroker`, `DownloadFlow` (lembar unduh, unduhan dari halaman, simpan offline), `Reader.kt` (`Reader`, `ReaderScreen`, `Article`), `IncognitoLock`, `SearchWidget` (widget 4×1), `StatusPage` (halaman status), `ProblemPage` (isi halaman status per jenis), `PageProblem` (jenis kegagalan), `OnlineWatch` (muat ulang saat online). Fitur halaman §8.7 ada langsung di paket ini, tanpa subpaket |
| `tabs` | `TabStore` (`Tab`, `Liveness`, `TabGroup`, `ClosedTab`), `TabSwitcherScreen` (kartu tab dan grup, cari tab, menu popup, mode pilih), `TabGroups.kt` (`GroupStrip`, `groupSheet`, `nameGroupSheet`, `colorRow`, `addToGroupSheet` untuk satu atau beberapa tab, `GroupPreview`, `GROUP_COLORS`) |
| `adblock` | `FilterUpdateCoordinator` (unduh lewat `Http`), `AdblockStatusStore`, `AdblockScreens.kt` (`AdblockSettingsScreen`, `FilterListsScreen`) |
| `bookmarks` | `Bookmarks.kt` (`BookmarksStore`, `BookmarksScreen`, `editBookmark`, `folderPicker`, `bookmarkStar`). Impor/ekspor HTML Netscape ada di menu layar (`fileMenu`: `ACTION_OPEN_DOCUMENT`/`ACTION_CREATE_DOCUMENT`, Rust `importHtml`/`exportHtml`, file > 20 MB ditolak). `ReadingList.kt` (`ReadingListStore`, `ReadingListScreen`, `addToReadingList`; minggu 16) |
| `history` | `History.kt` (`HistoryStore`, `HistoryScreen`, `ClearDataScreen`, `RecentTabsScreen`) |
| `downloads` | Minggu 14: `DownloadGateway`, `DownloadsStore`, `DownloadsScreen` |
| `settings` | `SettingsStore`, `SettingsScreen`, `Language`, `SiteSettings.kt` (`SitePermission`, `SitePolicy`, `SiteSettingsScreen`, `SiteDetailScreen`), `About.kt` (`AboutScreen`, `LicencesScreen`, `LicenceScreen`, `ListCreditsScreen`, `DiagnosticsScreen`, `Diagnostics`) |
| `net` | Minggu 14: `SecureDnsProxy` (04 §10) |
| `onboarding` | `WelcomeScreen` |
| `ui` | `Theme` + `Palette` (token DESIGN.md §3–4), `Navigator` + `Screen`, `Widgets.kt` (`Sheet` overlay, `Snack`, `iconButton`, `text`), `PopupMenu` (menu yang menempel pada tombolnya, overlay seperti `Sheet`), `SettingsList.kt` (`ListScreen`, `SettingsTile`, `choiceSheet`) |

---

## 4. Store utama

Store adalah kelas Kotlin biasa: state `data class` tak berubah, aksi sebagai fungsi, `addListener`/`removeListener`. Tidak ada `androidx.lifecycle`.

| Store | Scope | State | Aksi penting |
|---|---|---|---|
| `TabStore` | proses | `tabs: List<Tab>` (id, runtimeId, liveness, incognito, desktop, parentId, url, title, scrollY, progress, loading, canGoBack, canGoForward, blocked, error, certHost, `pending` (URL yang dimuat saat WebView ada), `restoring` (muatan berikutnya memulihkan halaman yang sudah ada di history: tidak dicatat lagi)), `activeId`, `undo` (tab terakhir yang ditutup, untuk Undo); `liveLimit` dari RAM | `open`, `close`, `undoClose` (kembali di posisi semula, beku, dengan judul), `closeAll(incognito)`, `activate`, `neighbour`, `setDesktop`, `freezeBackground`, `setThumbnail`, `restore`, `saveSession`. Minggu 15–16: `reopenClosed` dari tab yang baru ditutup, grup |
| `OmniboxStore` | layar browser | `text`, `editing`, `suggestions`, `inlineCompletion` | `onChanged` (lokal tanpa debounce, jarak jauh 150 ms), `submit`, `clear` |
| `AdblockStatusStore` | proses | `EngineStatus`, `updating`, `lastError` | `start`, `update(force)`, `listsChanged` |
| `SettingsStore` | proses | `Settings` (03 §6.8) | `set*`, `reload` |
| `BookmarksStore` | layar Bookmarks | `path` (folder terbuka), `items` (folder dulu), `loaded`, `error` | `load`, `openFolder`, `up`, `addFolder`, `edit`, `delete`, `restore` (Undo) |
| `HistoryStore` | layar History | `entries` (satu baris per halaman per hari lokal, kunjungan terbaru; 03 §6.6), `query`, `hasMore`, `error` | `load`, `more`, `search` (jawaban lama dibuang lewat nomor generasi), `remove` |
| `DownloadsStore` | layar Downloads | daftar + status | `refresh` (1 detik selama ada yang berjalan), `cancel`, `open`, `remove` |
| (tanpa store) | layar Site settings | `SiteSettingsScreen` dan `SiteDetailScreen` memanggil `sites.*` lewat `CoreExecutor` langsung; nilai efektif dibaca `SitePolicy` (JNI bertipe) | `listSiteSettings`, `setSitePermission`, `resetSiteSettings` |
| `ReadingListStore` | layar Reading list | `items` (urutan dari Rust: belum dibaca dulu), `loaded` | `load`, `markRead`, `delete`, `restore` (Undo, tanda dibaca ikut); menambah lewat `addToReadingList` (menu, menu tautan) |

`Tab.web` memegang WebView tab hidup. WebView dibuat dan dihancurkan `TabWebViews` lewat `TabStore.Host` (`createWebView`, `destroyWebView`), bukan oleh Store, sehingga `TabStore` dites di JVM dengan host palsu.

---

## 5. Dependency injection

Manual (01 §6.1). `CtApp` membangun `AppGraph`; Store layar dibuat oleh layarnya dan dibuang saat layar ditutup.

```kotlin
class AppGraph(app: CtApp, settings: JSONObject, val totalRamMb: Int) {
    val executor = CoreExecutor()
    val core = Core(executor)                       // JNI + dispatcher (ADR-25)
    val http = Http("CTBrowser/${BuildConfig.VERSION_NAME} (+https://ctbrowser.com)")
    val settings = SettingsStore(core, settings)    // dibaca sekali di CtApp sebelum frame pertama
    val filters = FilterUpdateCoordinator(core, http)
    val adblock = AdblockStatusStore(core, filters)
    val genericScript: String = app.assets.open("js/generic_hide.js").bufferedReader().use { it.readText() }
    /** Scope proses: tab bertahan saat Activity dibuat ulang (ganti tema); WebView tidak. */
    val tabs = TabStore(core, totalRamMb, this.settings.maxLiveTabs, app.filesDir)
}
```

Tes JVM memakai `Core(executor, transport) { false }` dengan eksekutor sinkron dan transport palsu (`app/src/test/.../FakeCore.kt`).

---

## 6. Navigasi

Satu `BrowserActivity`. Layar lain adalah `Screen` (View + Store) yang didorong ke `Navigator` dengan nama rute (`Screens.open(activity, "settings")`) dan menutupi browser; browser tidak pernah dilepas dari hierarki supaya WebView tetap hidup. Setelah animasi masuk, view di bawah layar teratas disembunyikan (`INVISIBLE`) supaya tidak ikut digambar. Rute yang terbuka disimpan di `onSaveInstanceState` dan dibuka lagi tanpa animasi saat Activity dibuat ulang (ganti tema); deep link hanya dibuka bila `savedInstanceState == null`.

Lembar (`Sheet`) adalah overlay di `android.R.id.content`, bukan `Dialog` (jendela Dialog menggambar bar sistem hitam di targetSdk 36): panel dari bawah dengan scrim, tinggi maksimal 90% di bawah status bar, padding untuk nav bar dan keyboard, tarik ke bawah atau ketuk scrim untuk menutup, dan saudara-saudaranya disembunyikan dari TalkBack selama terbuka. `Snack` adalah kapsul di tengah yang menempel di atas nav bar dan keyboard; `replaces` memberinya tempat sebuah kontrol (tombol New tab di pengalih) yang memudar selama snack tampil, dan snack ikut hilang saat layar kontrol itu ditutup.

Back sistem (`onBackInvokedDispatcher` di API 33+, `onBackPressed` di bawahnya) ditangani urut: lembar terbuka → layar teratas (`Screen.onBack`, misalnya naik folder) → mode edit omnibox → layar penuh → riwayat WebView → tutup tab anak → halaman tab baru → keluar.

| Layar | Kelas | Catatan |
|---|---|---|
| Browser | `BrowserActivity` (root) | Selalu ada |
| Pengalih tab | `TabSwitcherScreen` | Zoom (DESIGN.md §6, `TabZoom`): gambar halaman (`PixelCopy`, API 26+) mengecil ke kartu tab aktif saat masuk dan kartu yang diketuk membesar ke halaman saat keluar, 240 ms `EASE_OUT`; halaman asli disembunyikan selama gerak. `Screen.enter`/`exit` memberi layar animasinya sendiri; tanpa gambar (API < 26, animasi sistem mati) dan untuk New tab, tab incognito baru, tutup semua, atau tab baru dalam grup dipakai geser biasa. Tutup tab memberi Snack "Tab closed" dengan Undo di tempat tombol New tab; snack itu hilang bersama pengalih. Menu ⋮ memakai `PopupMenu`; Back menutup menu popup lebih dulu (`BrowserActivity.back`), lalu mode pilih, lalu isi kolom cari. Mode pilih menutup tab lewat `TabStore.closeTabs` (satu Undo untuk semua) dan menyimpan bookmark lewat `bookmarkPages` (`isBookmarked` lalu `addBookmark` di executor). Keyboard kolom halaman ditutup saat tab aktif berganti |
| Onboarding | `WelcomeScreen` | Sekali, `onboarding_done` di Settings Rust. Setelah "Mulai menjelajah", Android menampilkan dialog sistem untuk menjadikan CTBrowser browser default (Android 10+, bila belum default; keputusan pemilik 19 Desember 2026). iOS tidak punya dialog itu: muncul peringatan "Jadikan CTBrowser browser default?" dengan tombol "Buka Pengaturan" (halaman Pengaturan app, baris Default Browser App), bila belum default |
| Bookmarks | `BookmarksScreen` | Mengembalikan `OpenUrl(url, newTab)` |
| History | `HistoryScreen` | Mengembalikan `OpenUrl` |
| Downloads | `DownloadsScreen` | Minggu 14 |
| Settings dan turunannya | `SettingsScreen`, `AdblockSettingsScreen`, `FilterListsScreen`, `ClearDataScreen` | Gaya daftar polos (DESIGN.md §5) |

Deep link: intent `ACTION_VIEW` http/https (CTBrowser bisa jadi browser default lewat `RoleManager` di API 29+) dan `ACTION_WEB_SEARCH` → tab baru. `onNewIntent` membuka tab baru di instance yang sama (`launchMode="singleTask"`).

---

## 7. Jaringan

Tidak ada backend. `Http` memakai `HttpURLConnection` (ADR-26): gzip otomatis, `User-Agent` app, timeout 20 detik untuk filter list (maks 3 paralel) dan 1,5 detik untuk saran pencarian (request lama dibatalkan saat pengguna mengetik lagi), favicon tanpa cookie (timeout 8 detik, ≤ 256 KB). Lihat 03 §9.

Secure DNS (09 §10.4): `AppGraph.secureDns` memasang proxy CONNECT lokal ke semua WebView lewat `ProxyController` sebelum halaman pertama; `SettingsStore.secureDns`/`secureDnsStrict` diterapkan ulang di `BrowserActivity.settingsChanged`. `Http` milik app (filter list, saran, favicon) memakai proxy yang sama untuk `https://` selama Secure DNS aktif (`SecureDns.proxyForApp`), jadi saran pencarian tetap jalan di jaringan yang memblokir mesin pencari lewat DNS; saat Secure DNS mati ia memakai DNS sistem.

---

## 8. Integrasi WebView

### 8.1 `TabWebViews`

Satu `WebView` per tab hidup (≤ batas ADR-08), semuanya anak dari satu `FrameLayout`; hanya tab aktif yang `VISIBLE`, tab latar `INVISIBLE` dan `onPause()`. Dibuat `TabWebViews` saat `TabStore` meminta (`Host.createWebView`), dihancurkan (`destroy()`) saat dibekukan atau ditutup. Di halaman tab baru WebView aktif `INVISIBLE`.

| Callback | Tindakan |
|---|---|
| `WebViewClient.shouldInterceptRequest` | `FastInterceptor` (§8.2), thread IO |
| `WebViewClient.shouldOverrideUrlLoading` | Skema selain `http`/`https`/`about` → sistem: langsung bila ada ketukan (`hasGesture`), tanpa ketukan snack "This page wants to open another app" + Open, atau `browser_fallback_url` `intent:` dimuat di tab; app tidak ada → halaman cadangan, else halaman Play paketnya (07 §4.2); frame utama → filter navigasi lalu `HostScripts.beforeNavigate`. Navigasi hanya dibatalkan lalu diulang dengan `loadUrl` untuk GET (POST tidak lewat sini) bila alamatnya berubah: HTTPS-first atau `removeparam`. `loadUrl` itu (juga halaman cadangan `intent:`) dijalankan setelah callback selesai (`TabWebViews.loadLater`): di dalam callback, navigasi pertama jendela baru (tautan `target=_blank` yang alamatnya dibersihkan filter) menghentikan WebView 158 dengan CHECK failure (crash tautan "Download on Google Play" di bishare.app, 5 Desember 2026); aturan yang memblokir halaman membatalkannya dan menampilkan halaman status "blocked by your filters" (`ProblemPage.blocked`, 09 §3.7). Tab yang dibuka halaman (`Tab.opener`, diisi di `onCreateWindow`) diperiksa dulu dengan `CtCore.checkPopup` pada alamat pertamanya dan pada navigasi tanpa gestur; iklan menutup tab lewat `BrowserActivity.closePopup` (juga dari `shouldInterceptRequest` frame utama dan `onPageStarted`, karena redirect alamat pertama pop-up hanya terlihat di sana). Selain itu navigasi tidak pernah diulang (mengulang mengubah POST menjadi GET dan memicu CAPTCHA Google) |
| `onPageStarted` | `PageState.loadStarted`, `CtCore.resetTab`, reset penanda error |
| `WebChromeClient.onProgressChanged` | `ProgressLine` |
| `onPageFinished` | Pulihkan `scrollY` tab beku, judul (`history.updateTitle` di lane serial), favicon (§8.6) |
| `doUpdateVisitedHistory` | URL tab, back/forward; kunjungan history dicatat di sini (judul kosong, diisi `onPageFinished`/`onReceivedTitle`), kecuali reload, muatan pemulihan (`Tab.restoring`: sesi, tab beku, Undo, renderer mati), halaman gagal, incognito, dan skema selain http/https |
| `onReceivedError` (frame utama) | Halaman status per jenis (`ProblemPage.failure`); tanpa jaringan → "You're offline" dan dimuat ulang sendiri saat online; kunjungan tidak dicatat |
| `onReceivedHttpError` (frame utama, ≥ 400) | Status disimpan bersama URL-nya; setelah `onPageFinished`, halaman kosong (termasuk `chrome-error://`) → halaman status "Page not found" / "*host* is having a problem"; halaman error milik situs tetap tampil |
| `onRenderProcessGone` | Halaman status "This page stopped working" + Try again |
| `onReceivedSslError` | Halaman status sertifikat (`ProblemPage.certificate`); lanjut sekali per host per sesi (07 §4.2). Hanya untuk halaman itu sendiri: selama tidak ada navigasi yang berjalan (`FastInterceptor.navigating`), request yang gagal hanya dibatalkan (30 Desember 2026, `StatusPageTest.onlyThePageItselfGetsTheCertificateWarning`) |
| `WebChromeClient.onCreateWindow` | Tab baru (`WebViewTransport`), hanya dari gestur pengguna. Tab itu langsung tampil sebagai halaman (`Tab.openedByPage`), bukan halaman tab baru, walau alamatnya baru diketahui di `onPageStarted` (laporan pemilik 4 Desember 2026; instrumented `AdblockPageTest.aLinkThatOpensATabShowsThePageNotTheNewTabPage`) |
| `onCloseWindow` | Tutup tab |
| `onRenderProcessGone` | Tab ditandai crash, tombol "Reload" (`restoring`, tanpa kunjungan baru); tidak menutup app |
| `setDownloadListener` | `DownloadGateway` (§9) |

### 8.2 `FastInterceptor`

```kotlin
override fun shouldInterceptRequest(view: WebView, request: WebResourceRequest): WebResourceResponse? {
    val url = request.url.toString()
    if (!url.startsWith("http")) return null                 // data:, blob:, file: tidak diperiksa
    if (request.isForMainFrame) { pages[view] = url; return null }
    val tab = tabs[view] ?: return null
    val accept = request.requestHeaders["Accept"]
    val verdict = CtCore.check(url, pages[view] ?: "", false, accept, tab)
        ?: return null                                       // null = izinkan
    return when {
        verdict.isNotEmpty() -> fromDataUrl(verdict)         // data: = redirect
        accept?.startsWith("text/html", ignoreCase = true) == true -> empty()   // bingkai
        else -> failed()                                     // "" = blokir
    }
}
```

**Request yang diblokir gagal sungguhan** (30 Desember 2026). Dulu dijawab `200` kosong, jadi `fetch` berhasil dan `onload` skrip iklan jalan; situs uji adblock menghitungnya "tidak diblokir" (3% di `adblock.turtlecute.org` dengan badge 99+). `failed()` memberi WebView respons yang `InputStream.available()`-nya melempar `IOException`: WebView menanyakan ukuran sebelum memakai jawabannya, lalu menggagalkan request (`net::ERR_FAILED`). Status 4xx tidak cukup, karena `fetch` `no-cors` tetap berhasil. Bingkai tetap dijawab kosong: bingkai yang gagal menampilkan halaman error WebView. Jumlah di badge dibaca lagi setelah halaman selesai dimuat, paling sering tiap 500 ms, dan saat pindah tab (`TabWebViews.onBlocked`). Instrumented: `AdblockPageTest.aBlockedRequestFailsAndCountsAfterThePageLoaded`, `whatATabBlockedInTheBackgroundShowsWhenItComesBack`.

Kode ini sudah berjalan sejak Fase 2 (ADR-21) dan dipindah apa adanya; `pages` dan `tabs` diisi `TabStore`, bukan lewat hook plugin.

### 8.3 Kosmetik: `HostScripts`

- Skrip per host di `DOCUMENT_START` lewat `WebViewCompat.addDocumentStartJavaScript(view, script, setOf(origin))`, didaftarkan sinkron sebelum navigasi frame utama ke host itu (dari `loadUrl`, `reload`, `shouldOverrideUrlLoading`). Sumber skrip dari Rust (`CtCore.hostScript`, JNI): CSS spesifik host dan scriptlet. Tidak ada round-trip, jadi iklan tidak berkedip dan scriptlet jalan sebelum skrip halaman.
- Satu skrip cadangan untuk semua origin, didaftarkan paling akhir, untuk redirect server ke origin baru (`www.tribunnews.com` → `m.tribunnews.com`): bila tidak ada skrip host yang jalan, ia meminta payload sinkron lewat `@JavascriptInterface` `__ctNative.cosmetic(url)` (JNI `cosmeticJson`). CSS selalu terpasang; scriptlet di jalur cadangan butuh `eval`, jadi halaman dengan CSP tanpa `unsafe-eval` hanya mendapat CSS.
- Satu skrip generik di `DOCUMENT_END` (`assets/js/generic_hide.js`) mengirim nama class/id lewat `WebViewCompat.addWebMessageListener` bernama `ctGeneric` (origin `http`/`https`); jawabannya CSS dari `hidden_selectors`, dipasang dengan `evaluateJavascript`.
- Semua skrip host dibuang (`ScriptHandler.remove`) saat engine baru dipasang atau sakelar situs berubah.
- Filter prosedural (19 Desember 2026, B2) ikut di sumber skrip host: `var R=[…]` lalu `procedural.js` dari core (09 §3.5). Tidak ada kode Kotlin tambahan.
- Skrip saya (19 Desember 2026, B6): `HostScripts.prepare` mendaftarkan semua user script aktif sekali per WebView tab biasa dengan origin `*` (`CtCore.call("scripts.allEnabled")`), sebelum pemeriksaan origin. Tiap skrip membawa penjaga alamatnya sendiri dari core. WebView incognito tidak pernah mendapatkannya, dan `reset()` membuangnya bersama skrip host.
- Validasi argumen dari halaman (07 §4.1): URL ≤ 2.048 karakter, ≤ 500 item per daftar, tiap nama ≤ 256 karakter. Kosmetik dilewati bila host ada di allowlist atau `cosmetic = false`.

### 8.4 Pengaturan WebView per mode

| Setelan | Normal | Incognito | Alasan |
|---|---|---|---|
| Profil (`WebViewCompat.setProfile`) | default untuk Utama, `ct_p_<id>` untuk profil lain (§8.8) | `ct_incognito` | ADR-23, ADR-35; dipanggil sebelum WebView memuat apa pun |
| `settings.cacheMode` | `LOAD_DEFAULT` | `LOAD_NO_CACHE` | |
| Cookie pihak ketiga (`CookieManager.setAcceptThirdPartyCookies`) | `false` | `false` | Privasi; sakelar per situs bila login pihak ketiga rusak (Fase 5) |
| Safe Browsing (`WebSettingsCompat.setSafeBrowsingEnabled`) | `true` | `true` | Lewat compat karena `minSdk` 24 |
| `settings.mediaPlaybackRequiresUserGesture` | `true` | `true` | Hemat data dan baterai. Video tanpa suara tetap mulai sendiri; itu ditahan Hemat data (§8.9) |
| `settings.setSupportMultipleWindows` | `true` | `true` | `target=_blank` → tab baru lewat `onCreateWindow` |
| `settings.javaScriptCanOpenWindowsAutomatically` | `false` | `false` | Blok pop-up |
| `settings.allowFileAccess` / `allowContentAccess` | `false` | `false` | 07 §4.2 |
| `settings.mixedContentMode` | `MIXED_CONTENT_NEVER_ALLOW` | sama | |
| `offscreenPreRaster` | `true` | `true` | Gulir lebih halus di GPU lemah (ADR-21) |
| `isVerticalScrollBarEnabled` | `false` | `false` | |
| Gelap algoritmik | sesuai tema (`WebSettingsCompat.setAlgorithmicDarkeningAllowed`) | sama | |
| User agent | default WebView; situs desktop per tab memakai UA desktop dan `useWideViewPort` | sama | Situs desktop juga memasang skrip document-start (`WebViewCompat.addDocumentStartJavaScript`) yang mengganti meta viewport menjadi `width=1024` dengan skala layar/1024, karena situs responsif tetap menampilkan tata letak mobile; berpindah mode memakai `loadUrl` (bukan `reload`, yang memulihkan skala lama) |
| `setWebContentsDebuggingEnabled` | dev/staging saja | sama | 07 §11 |

### 8.5 Thumbnail tab

Saat tab berhenti aktif dan sebelum dibekukan: `PixelCopy.request` dari `Window` untuk area WebView (API 26+), `View.draw` ke `Bitmap` di API 24–25; diskalakan ke lebar 320 px, JPEG kualitas 60. Tab normal ditulis ke `filesDir/thumbs/<tab_id>.jpg` oleh `ThumbnailStore` di thread latar; tab incognito hanya di memori (07 §3).

### 8.6 Favicon

Saat `onPageFinished` tab normal: `evaluateJavascript` mencari ikon terbaik halaman (apple-touch-icon, lalu `<link rel=icon>` non-SVG terbesar, lalu `/favicon.ico`), lalu `Http` mengunduhnya tanpa cookie, paling sering seminggu sekali per domain terdaftar, ke `filesDir/site_icons/<domain>`. Tidak untuk incognito, tidak lewat layanan ikon pihak ketiga (DESIGN.md §5).

### 8.7 Fitur halaman (minggu 15–16, 09 §11)

| Fitur | Implementasi |
|---|---|
| Menu tekan lama | Ada (minggu 15). `WebView.setOnLongClickListener` → `PageActions.onLongPress`: `hitTestResult` (`SRC_ANCHOR_TYPE`, `IMAGE_TYPE`, `SRC_IMAGE_ANCHOR_TYPE`); alamat, teks tautan dan `src` dari `requestFocusNodeHref`. Lembar dengan judul tautan dan alamat (domain dulu). Tautan: Open in new tab (tab di belakang + snack "Switch"), Open in incognito tab, Copy link address, Copy link text, Download link, Share link; `javascript:` tidak dapat menu. Gambar: Open image in new tab, Download image (alur unduhan biasa, juga `data:`), Copy image dan Share image (diunduh ulang lewat `Http` tanpa cookie dengan Referer halaman, ≤ 10 MB, jenis dari byte, ke `cacheDir/share`, URI `FileProvider`), Search image with Google/Bing bila mesin itu dipilih. Tes: `PageActionsTest` |
| Layar penuh | Ada. `onShowCustomView(view, callback)`: View video di atas semua, `WindowInsetsController.hide(systemBars())` (API 30+) atau flag lama; orientasi mengikuti video (minggu 15): `videoWidth`/`videoHeight` dari `document.fullscreenElement` (ditanya ulang hingga 6 × 150 ms karena WebView memanggil sebelum halaman menandai elemennya) → `SENSOR_LANDSCAPE` atau `SENSOR_PORTRAIT`, selain itu `SENSOR`; `onHideCustomView` mengembalikan. Back keluar layar penuh lebih dulu |
| PiP | Ada (minggu 16). Saat video layar penuh: API 31+ `setPictureInPictureParams` dengan `setAutoEnterEnabled(true)`, API 26–30 `enterPictureInPictureMode` di `onUserLeaveHint`; rasio dari ukuran video; manifest `supportsPictureInPicture="true"`. Jendela kecil ditutup (bukan diperbesar) → keluar layar penuh kembali ke halaman |
| Cari teks terpilih | Ada (minggu 16). `CtWebView.startActionMode` membungkus callback WebView dan menambah "Search" (item web search bawaan dimatikan lewat `disabledActionModeMenuItems`); teks terpilih → `omnibox.searchUrl` → tab baru sejenis (normal/incognito) tepat setelah tab ini, langsung tampil |
| Data situs (info halaman) | Ada (minggu 16). Baris "Cookies and site data" di lembar info situs (jumlah cookie dari `CookieManager.getCookie`) membuka laporan privasi di bagian Cookies (7 Desember 2026); hapus semua lewat Delete all site data di laporan → `SiteData.delete` (07 §13) lalu halaman dimuat ulang. Baris izin yang tersimpan dibaca dari `sites.getSiteSettings`. Tes: `ReadingTest` |
| Laporan privasi | Ada (7 Desember 2026). `browser/PrivacyReport.kt`: `PrivacyReportScreen` (`ListScreen`) dari `showSiteSheet` (baris Privacy report dan baris cookie); request dari `CtCore.call("adblock.tabRequests")`, jumlah blokir dari `tabStats`. `FastInterceptor` memanggil `CtCore.resetTab` saat request frame utama (dan `onPageStarted` bila belum), sehingga subresource halaman cepat tidak terhapus; `destroyWebView` juga. Cookie lewat `SiteCookies` (`CookieManager` profil incognito bila `multiProfile`; hapus satu cookie = `Max-Age=0` untuk tiap path dan domain induk). Storage dibaca dan dihapus dengan `evaluateJavascript` yang hasilnya ditaruh di slot `window` lalu dibaca tiap 100 ms (batas 3 detik). Laporan menutup diri bila URL tab berubah. Tes: `SiteCookiesTest`, `PrivacyReportTest`. iOS: `PrivacyReportScreen` dengan `WKHTTPCookieStore` tab dan `callAsyncJavaScript` di `.defaultClient`, `PrivacyReportTests` |
| View source | Ada (7 Desember 2026). `browser/ViewSource.kt`: `ViewSourceScreen` (RecyclerView, baris ≤ 2000 karakter, gutter nomor), `SourceHighlighter` satu lintasan per karakter lalu span per baris saat bind; ambil ulang lewat `Http.fetchText` (redirect manual sampai 10 dengan cookie per hop, proxy Secure DNS untuk https, gzip, charset dari header lalu `<meta>` lalu UTF-8, batas 2 MB). `view-source:` ditangani di `submit()` dan `navigate()`. Tes: `SourceHighlighterTest`, `ViewSourceTest`. iOS: `ViewSourceScreen` (UITableView, baris ≤ 2000 karakter saat wrap dan ≤ 500 tanpa wrap), `SourceFetch` (`URLSession` `SecureDns.shared.appSession`, `bytes(for:)` dengan delegate redirect untuk cookie per hop, `httpShouldHandleCookies = false`), `ViewSourceTests` |
| Unggah file | Ada (minggu 14). `BrowserActivity.chooseFiles`: `fileChooserParams.createIntent()` (+ `EXTRA_ALLOW_MULTIPLE` untuk `multiple`). Halaman yang menerima gambar (tanpa `accept`, `image/*`, atau ekstensi gambar) juga mendapat kamera: langsung bila `capture`, selain itu di pemilih sistem di samping file. Kamera menulis ke URI `FileProvider` `${applicationId}.files` di `cache/capture` (foto > 1 hari dihapus saat browser dibuka). Sejak `CAMERA` dideklarasikan untuk izin situs (minggu 14), `ACTION_IMAGE_CAPTURE` butuh izin itu: `chooseFiles` memintanya lebih dulu, dan bila ditolak pemilih tampil tanpa kamera. Hasil lewat `ValueCallback`, batal `null`. Hasil activity lewat `startForResult` (platform `onActivityResult`, tanpa AndroidX Activity) |
| Izin situs | Ada (minggu 14). `PermissionBroker` (04 §10): `getUserMedia` (kamera, mikrofon) dan geolokasi hanya untuk `https` atau `localhost`; Block situs → tolak; Allow → izin runtime Android lalu izinkan; Default → lembar "<situs> wants to use your camera" (Block/Allow) hanya untuk tab aktif, jawaban disimpan `set_site_permission` di tab normal. Incognito mewarisi Block, tidak mewarisi Allow, dan tidak menyimpan. Izin Android ditolak → snack dengan tombol ke setelan app |
| Site settings | Ada (minggu 14). `TabWebViews.applySite` sebelum frame utama dimuat (`load`, `reload`, `shouldOverrideUrlLoading`, dan `onPageStarted` untuk back/forward/redirect): `javaScriptEnabled`, `javaScriptCanOpenWindowsAutomatically`, `setAcceptThirdPartyCookies` per WebView, `WebViewCompat.setAudioMuted` (fitur `MUTE_AUDIO`; baris Sound disembunyikan bila tidak ada). `onCreateWindow` tanpa gestur hanya untuk situs dengan pop-up Allow. Pintu masuk: Settings → Site settings, dan baris "Site settings" di lembar info situs. Keluar dari layar situs memuat ulang tab bila situsnya sama. Tes: `SiteSettingsTest` |
| Login situs | Ada (minggu 14). `onReceivedHttpAuthRequest`: proxy Secure DNS dijawab otomatis; situs lain → `signInSheet` (nama pengguna, sandi, peringatan untuk `http://`) hanya untuk tab aktif; tidak disimpan (07 §13) |
| Find in page | Ada (minggu 15). `FindBar` menutupi bar (bar di bawahnya disembunyikan, juga untuk TalkBack): `findAllAsync` saat mengetik, naik/turun `findNext`, "n/m" dari `setFindListener` (merah bila 0 cocok), Enter = berikutnya; `clearMatches` saat ditutup. Ditutup oleh Back, tombol X, pindah tab, atau navigasi baru. Tes: `PageActionsTest` |
| Print / PDF | Ada (minggu 15). `PageActions.print`: `PrintManager.print(judul, webView.createPrintDocumentAdapter(judul), PrintAttributes)`; "Save as PDF" disediakan layar print sistem |
| Simpan offline | Ada (minggu 16). Menu → Download page → `DownloadFlow.savePage`: `webView.saveWebArchive(<cacheDir>/offline-<uuid>.mhtml, false, callback)`, ≤ 50 MB, lalu `DownloadGateway.saveBytes` (`multipart/related`, `MediaStore.Downloads` API 29+, file di Download API 24–28) sebagai `<judul>.mht` dan tercatat di Downloads. Membuka dari Downloads (`isOfflinePage`): `offlineCopy` menyalin ke `cache/offline/<id>.mht`, lalu tab baru memuat `file://`; `TabWebViews` menyalakan `allowFileAccess` hanya untuk file langsung di folder itu (`isOfflineCopy`: path didekode dan di-resolve), omnibox menulis "Offline copy". Tes: `ReadingTest` |
| Add to Home screen | Ada (minggu 15). Lembar dengan pratinjau ikon dan nama (bisa diubah), lalu `ShortcutManager.requestPinShortcut` dengan `Intent.ACTION_VIEW` URL eksplisit ke `BrowserActivity` (API 26+, ikon adaptif `createWithAdaptiveBitmap`); API 24–25 broadcast `com.android.launcher.action.INSTALL_SHORTCUT`. Ikon: ikon situs dari `site_icons/` di atas putih bila ≥ 48 px, selain itu huruf pertama di tint domain seperti halaman tab baru. Ikon yang dibuka selalu membuka tab normal |
| Mode baca | Ada (minggu 16). `assets/js/readability/` (Mozilla Readability 0.6.0, Apache 2.0, dengan `LICENSE.md`). Setelah tiap halaman `Reader.check` menjalankan `isProbablyReaderable` → `Tab.readerable` → ikon di omnibox; ketuk ikon atau Menu → Simplified view → `Reader.parse` (`Readability` pada `document.cloneNode`, skrip dibungkus fungsi tanpa global) → `ReaderScreen`: bar (tutup, situs, A−/A+, skala diingat selama app berjalan di atas Settings → Text size), WebView terpisah dengan HTML bergaya DESIGN.md (`loadDataWithBaseURL`, CSP, JavaScript/file/konten mati, tanpa gelap algoritmik); tautan menutup layar dan dibuka di tab. Tes: `ReadingTest` |
| Gestur toolbar | Ada (minggu 15). `GestureDetector` di `TopBar`: geser horizontal ≥ 48 dp → `TabStore.next/previous` dengan halaman tetangga bergeser (thumbnail); geser bawah ≥ 48 dp → pengalih tab. Tes perangkat `BarSwipeDeviceTest` (19 Desember 2026): geser kiri ke tab berikutnya, ketuk tetap mengedit alamat, geser lewat tab terakhir tidak pindah |
| Tab yang baru ditutup | Ada (minggu 15). `TabStore.close` menyimpan `ClosedTab` (id, URL, judul, waktu, riwayat back/forward `WebView.saveState` di memori) ke `closed` (25 di memori); `reopenClosed` membuka tab baru dengan `restoreState` bila ada, selain itu URL. 10 terbaru ikut `save_session` tanpa riwayat, dan kembali ke Recent tabs setelah app dibuka lagi (juga bila "buka tab terakhir" mati). Tab yang dibekukan (`freeze`) dan Undo juga memakai riwayat yang disimpan. Tes: `TabStoreTest`, `rust/tests/storage.rs` |
| Grup tab | Ada (minggu 16). `TabGroup` di `TabStore` (`openInGroup`, `newGroup`, `addToGroup`, `removeFromGroup`, `ungroup`, `closeGroup`, `updateGroup`; grup tanpa tab dibuang); `GroupStrip` di bawah toolbar (atas: setelah bar; bawah: di atas bar), `HorizontalScrollView` dengan nama grup + titik warna, chip ikon per tab (aktif bercincin warna grup) dan "+"; ketuk nama → `groupSheet` (ganti nama, 6 warna, daftar tab, New tab in group, Ungroup, Close group). Pengalih: grup satu kartu dengan pratinjau 2×2, tidak bisa diusap; tekan lama kartu tab → `addToGroupSheet`. Disimpan lewat `save_session`. Tes: `TabStoreTest`, `TabsTest` |
| Pencarian suara | Ada (minggu 15). Ikon mikrofon di omnibox saat kolom kosong (tombol hapus saat berisi): `RecognizerIntent.ACTION_RECOGNIZE_SPEECH` (`LANGUAGE_MODEL_WEB_SEARCH`) lewat `startForResult`; hasil pertama → `submit`. Ikon disembunyikan bila `queryIntentActivities` kosong (`<queries>` di manifest untuk Android 11+) |
| Paste and go | Ada (minggu 15). Saat omnibox difokuskan: baris "Link you copied". Android 12+: hanya `ClipDescription` dibaca (`getConfidenceScore(TYPE_URL)` ≥ 0,5 setelah klasifikasi sistem, klip `EXTRA_IS_SENSITIVE` dilewati), isi klip baru dibaca saat baris diketuk, jadi notifikasi "pasted from your clipboard" hanya muncul atas tindakan pengguna. Android 7–11: teks dibaca dan diklasifikasi `classify_input`, baris menampilkan domainnya. Alamat IP dengan port tidak dianggap URL oleh pengklasifikasi sistem |
| Pintasan launcher | Ada (minggu 15). `res/xml/shortcuts.xml` statis per flavor (`src/dev`, `src/prod`: `targetPackage` harus nama paket flavor), New tab dan New incognito tab dengan aksi `com.ctbrowser.action.NEW_TAB` / `NEW_INCOGNITO_TAB` ke `BrowserActivity` (`onCreate` dan `onNewIntent`); ikon adaptif `ic_shortcut_*`. Tanpa `MULTI_PROFILE` pintasan incognito membuka tab normal dengan snack penjelasan (pintasan statis tidak bisa dimatikan dari kode) |
| Widget | Ada (minggu 16). `browser/SearchWidget.kt` (`AppWidgetProvider`, `layout/search_widget.xml` 4×1, `xml/search_widget_info.xml` dengan `previewLayout`, bisa diubah lebarnya): kolom cari → `ACTION_NEW_TAB` (tab baru, omnibox fokus), mikrofon → `ACTION_VOICE_SEARCH` (disembunyikan bila tidak ada pengenal suara); `PendingIntent` eksplisit `FLAG_IMMUTABLE` |
| Kunci incognito | Ada (minggu 16). `IncognitoLock`: saat app kembali dari latar dengan tab incognito terbuka dan `incognito_lock`, tampilan incognito ditutup lapisan sampai `BiometricPrompt` (`BIOMETRIC_WEAK or DEVICE_CREDENTIAL`, API 30+; API 28–29 biometrik saja) berhasil |
| HTTPS-first | Ada (minggu 16). Navigasi frame utama `http://` dari tautan atau riwayat dicoba `https://` dulu (`TabWebViews.upgrade`; nama lokal, alamat IP dan port non-default tetap `http`); gagal TLS/koneksi → halaman status "This site doesn't support a secure connection" dengan "Continue to site"; domain terdaftar yang dilanjutkan diingat selama proses app berjalan (`httpAllowed`) |
| Do Not Track | Ada (minggu 16). `loadUrl(url, mapOf("DNT" to "1"))` untuk navigasi yang dimulai app; navigasi dari halaman tidak bisa diberi header (dijelaskan di Settings) |
| Ukuran teks, paksa zoom, mode gelap situs | Ada (minggu 16). `settings.textZoom`, `settings.setSupportZoom(true)` + `builtInControls` dengan `displayZoomControls = false` dan skrip yang menimpa `user-scalable=no`, `WebSettingsCompat.setAlgorithmicDarkeningAllowed` |
| Autofill | Ada (minggu 16). Default WebView (Autofill framework API 26+); `importantForAutofill = YES` pada WebView; tidak ada penyimpanan sandi sendiri. Di emulator `dumpsys autofill` menunjukkan sesi penyedia sistem untuk kolom login halaman; isi sandi tersimpan di 5 situs login diperiksa manual di ponsel sebelum rilis |
| Shortcut keyboard | Ada (minggu 16). `BrowserActivity.dispatchKeyEvent` untuk Ctrl+T/W/Shift+T/L/Tab/F/R dan Alt+panah |
| Skrip saya | Ada (19 Desember 2026, B6). `adblock/MyScripts.kt`: daftar dengan sakelar, editor, impor `.js` lewat pemilih dokumen (≤ 1 MB), hapus dengan Undo; pendaftaran di §8.3. Tes perangkat `UserScriptsTest` |
| Bacakan halaman | Ada (19 Desember 2026). `browser/ReadAloud.kt` (`TextToSpeech` bawaan, potongan teks dari core `reader.speechChunks`, bahasa dari artikel) dengan tombol putar/jeda dan kecepatan 1×/1,5×/0,75× di bar mode baca (`Reader.kt`). Berhenti di `onStop` dan saat mode baca ditutup; ikon jeda `res/drawable/ic_pause.xml` (vektor 0,5 KB). Tes perangkat `ReadAloudTest` |
| Update filter latar | Ada (19 Desember 2026, B7). `adblock/FilterUpdateJob.kt` (`JobScheduler`, 09 §7), dijadwalkan dari `BrowserActivity`; tes perangkat `FilterUpdateJobTest` |
| Filter saya, pemilih elemen | Ada (7 Desember 2026, setelan ala Via §5.1). `settings/MyFiltersScreen.kt` (editor, baris tidak sah ditandai), `browser/ElementPicker.kt` + `assets/js/picker.js` (panel bawah dengan selektor dan jumlah elemen, pesan dicek token sesi), Blokir domain/link di menu tekan lama; perubahan memanggil `BrowserActivity.myFiltersChanged` (skrip host dibangun ulang) |
| User agent per situs | Ada (7 Desember 2026, §5.2). `browser/UserAgentChoice.kt` (fungsi murni, tes JVM `UserAgentChoiceTest`), `TabWebViews.applySite`/`applyUa`: string, `UserAgentMetadata` dan viewport desktop; perubahan saat `shouldOverrideUrlLoading` memuat ulang lewat `loadLater` |
| Hapus data saat keluar | Ada (7 Desember 2026, §5.3). `settings/ClearOnExit.kt`: Menu → Exit (tampil bila nyala) lalu `finishAndRemoveTask`; cold start menghapus sebelum `startTabs` |
| GPC, blokir WebRTC | Ada (7 Desember 2026, §5.4). `TabWebViews.applyPrefs`: skrip document-start `GPC_JS` dan `assets/js/no_webrtc.js`; header `Sec-GPC` bersama `DNT` di `privacyHeaders()` |
| Gambar | Ada (7 Desember 2026, §5.5). `browser/ImagePolicy.kt` (tes JVM `ImagePolicyTest`), `browser/MeteredWatch.kt` (callback jaringan default), `TabWebViews.applyImages`/`imagesChanged` lewat `blockNetworkImage` |
| Toolbar sembunyi saat menggulir | Ada (7 Desember 2026, §5.6). `browser/BarVisibility.kt` (aturan murni, tes JVM `BarVisibilityTest`), `browser/BarHider.kt` (`translationY` selama gulir, margin negatif pada kotak bar setelah 150 ms tanpa gulir), dipanggil dari `OnScrollChangeListener` WebView aktif |

Izin manifest tambahan: `CAMERA`, `RECORD_AUDIO` + `MODIFY_AUDIO_SETTINGS` (WebRTC), `ACCESS_COARSE_LOCATION`, `ACCESS_FINE_LOCATION` (terpasang minggu 14; semuanya diminta runtime saat situs meminta, 07 §6; `uses-feature` kamera, mikrofon, lokasi dengan `required="false"` agar Play tidak menyaring perangkat tanpa kamera atau GPS. Karena `CAMERA` dideklarasikan, `ACTION_IMAGE_CAPTURE` untuk unggah file butuh izin itu: `chooseFiles` memintanya lebih dulu, dan pilihan kamera hilang dari pemilih bila ditolak), `USE_BIOMETRIC`, `com.android.launcher.permission.INSTALL_SHORTCUT` (`maxSdkVersion="25"`, terpasang minggu 15). `<queries>` untuk `android.speech.action.RECOGNIZE_SPEECH` (minggu 15). `FileProvider` dengan path hanya `cacheDir/share` dan `cacheDir/capture`; file di keduanya yang lebih tua dari sehari dihapus saat browser dibuka.

---

### 8.8 Profil (ADR-35)

Profil seperti di Chrome: login, cookie, cache, tab, riwayat, bookmark, daftar unduhan, dan izin situs terpisah; filter list, skrip, pengaturan, dan statistik bersama. Data lama menjadi profil Utama tanpa dipindahkan.

| Hal | Android | iOS |
|---|---|---|
| Daftar dan pindah | `profiles/Profiles.kt`, `BrowserActivity.switchProfile`, `TabStore.leaveProfile`/`enterProfile` | `Profiles/Profiles.swift`, `BrowserViewController.switchProfile`, `Browser.leaveProfile`/`enterProfile` |
| Data web | `ProfileStore`, `ct_p_<id>`; tanpa `MULTI_PROFILE` profil tidak ditawarkan | `WKWebsiteDataStore(forIdentifier:)`, Utama memakai `.default()` |
| Secure DNS | Proxy WebView berlaku untuk semua profil | `SecureDns.configure` memasang proxy ke setiap store, juga saat setelan berubah |
| Thumbnail | `profiles/<id>/thumbs/`, Utama tetap di `thumbs/` | sama, di folder data core |
| Hapus | Baris dan folder di core, lalu profil WebView. WebView hanya menghapus profil yang belum dipakai di proses itu, dan menghapus folder yang penuh menahan utas utama. Jadi profil itu dikosongkan sekarang (`WebStorageCompat.deleteBrowsingData` dan `clearCache(true)`), ditandai berkas `emptied.<nama>`, lalu foldernya dihapus tak lama sesudah start berikutnya (`sweep`) | Baris dan folder di core, lalu `WKWebsiteDataStore.remove(forIdentifier:)`, diperiksa lagi setengah detik kemudian karena proses jaringan WebKit bisa menulis foldernya kembali. Bila store masih dipakai, isinya dikosongkan dan store dihapus saat start (`sweep`) |
| Tampilan | Avatar 32 dp di kanan atas halaman tab baru, lembar avatar, Settings → Profiles | sama, 32 pt |

Urutan pindah: tab incognito terbuka → tanya dulu; simpan sesi profil lama, lepas semua WebView, tutup incognito, `profiles.switch`, muat tab profil baru. Tab yang ditinggal di proses ini selalu kembali; setelah app dibuka ulang mengikuti "Reopen tabs on start". Tab aktif yang tersimpan adalah halaman terakhir yang dipakai, juga bila pengguna pindah dari halaman tab baru atau tab incognito. Kunci incognito dan link yang menunggunya ikut hilang bersama tab incognito. Tampilan sederhana memuat gambar dengan data web profil tabnya, juga untuk tab incognito. Bila core menolak, tab lama dilanjutkan dan snack memberi tahu.

### 8.9 Hemat data (ADR-36)

Settings → Hemat data: Mati (bawaan), Saat memakai data seluler, Selalu. Selama menahan: gambar dari jaringan tidak dimuat, video tidak mulai atau memuat sendiri, dan list filter tidak diperbarui tanpa diminta. Aturan, batas, dan hasil ukur: docs/superpowers/specs/2026-12-19-data-saver-design.md.

| Hal | Android | iOS |
|---|---|---|
| Menahan sekarang | `TabWebViews.savesData`, jaringan dari `MeteredWatch` | `DataSaver.holds`, jaringan dari `NetworkCost` |
| Menu › Tampilkan semua di situs ini (hanya selama halaman ditahan; pesan dengan Undo) | `BrowserActivity.showEverything` | `BrowserViewController.showEverything` |
| Kotak gambar yang ditahan: ketukan memuat gambar itu saja (`ctImage`), tekan lama › Muat gambar | `TabWebViews.applyImages`, `showImage`, `FastInterceptor.hold` | `TabWebViews.showImage`, `ImageTaps` |
| Gambar | `applyImages` → `blockNetworkImage`; gambar yang ditahan muncul sendiri begitu jaringan atau pilihan berubah | daftar WebKit `images-v1`; gambar yang ditahan muncul saat halaman dimuat lagi |
| Video | skrip core lewat `addDocumentStartJavaScript` (`applyPrefs`) | skrip core lewat `WKUserScript` (`PrivacyScripts.current(metered:)`) |
| List filter | `FilterUpdateCoordinator` mengirim `metered` ke `filters.planUpdate` | `FilterUpdater` sama; bertanya ke sistem dengan `NetworkCost.now()`, karena update latar mulai sebelum sistem menyebut jaringannya. Bila dibatalkan sebelum ada jawaban, jaringan dianggap berbayar |
| Tampilan sederhana | `Reader.kt`: gambar mengikuti halaman asalnya; video dan audio tanpa `autoplay`, `preload="none"`, selalu dengan kontrol | sama (`Reader.swift`, `ReaderScreen`) |
| Tampilan | Lembar pilihan dengan penjelasan; Site settings → Images menulis "Ditahan oleh Hemat data" | sama |
| Tes | `DataSaverTest` dan `HeldVideoTest` (perangkat; yang kedua dengan sentuhan asli, juga saat ponsel terkunci), `FilterUpdateCoordinatorTest` | `DataSaverTests`, `DataSaverUITests` (sentuhan asli) |

Situs dengan Images › Izinkan tetap menampilkan gambarnya. Perubahan setelan atau jaringan berlaku untuk video mulai halaman berikutnya.

### 8.10 Tangkapan layar halaman penuh

Menu → Full-page screenshot menyimpan seluruh halaman sebagai satu JPEG di Downloads. Halaman digulir satu layar demi satu layar di balik gambar diamnya sendiri, dan tiap layar digambar di tempatnya dalam satu bitmap. Semua tunggu berakhir begitu yang ditunggu ada; tidak ada jeda tetap. Skrip dan ukuran dari core (03 §6.13). Aturan dan batas: docs/superpowers/specs/2026-12-20-full-page-screenshot-design.md.

| Hal | Android | iOS |
|---|---|---|
| Kelas | `browser/PageShot.kt` | `Browser/PageShot.swift` |
| Gambar satu layar | Android 10+: `HardwareRenderer` ke `ImageReader`, sama seperti di layar, disalin ke bitmap di utas lain; Android 7–9: `WebView.draw` | `WKWebView.takeSnapshot` |
| Setelah digulir | `postVisualStateCallback`, lalu jawaban `still` | 80 ms, lalu jawaban `still` |
| Batas piksel | 40 juta, dan sepertiga memori kosong | 40 juta, dan sepertiga dari `os_proc_available_memory()` |
| Berhenti | Cancel atau Back tanpa pesan; tab ditutup, halaman pindah, app ke latar, atau 40 detik: "x could not be saved" | sama, tanpa Back; juga saat layar lain menutup halaman |
| Baris menu mati | Halaman tab baru, sedang memuat, halaman status, tab incognito | sama |
| Tes | `PageShotTest` (perangkat) | `PageShotTests` |

## 9. Download

Kode: `downloads/Downloads.kt` (`DownloadGateway`, `DownloadReceiver`, `DownloadsScreen`) dan `browser/DownloadFlow.kt`. Detail perilaku: 09 §6.

| Langkah | Kelas | Isi |
|---|---|---|
| Halaman meminta unduhan | `TabWebViews` | `DownloadListener` → `DownloadFlow.start` |
| Nama | `DownloadFlow`, Rust `suggestFileName` | `http(s)`: dari URL dan `Content-Disposition`. `blob:`/`data:`: dari atribut `download` tautan (skrip document-start `DOWNLOAD_NAMES_JS` mencatat 20 klik terakhir, juga tautan yang tidak pernah masuk halaman seperti FileSaver.js), lalu dikirim ke Rust sebagai `filename*=UTF-8''…`; tanpa atribut, nama dari tipe |
| Konfirmasi | `DownloadFlow.confirm` | Lembar "Download file?": ikon, ukuran dan domain, kolom nama yang bisa diubah (dibersihkan seperti di Rust), catatan incognito, Cancel/Download. Settings → Downloads → "Ask before downloading" mati: nama usulan dipakai tanpa lembar; tab incognito tetap bertanya |
| Wi-Fi | `DownloadFlow.waitsForWifi` | Settings → Downloads → "Large files wait for Wi-Fi" (`download_wifi_only_mb`: mati, 20, 100, 500 MB): file `http(s)` yang ukurannya diketahui dan ≥ batas mendapat `setAllowedOverMetered(false)`; snack "… will download on Wi-Fi" bila jaringan aktif berbayar. Terukur di emulator: 25 MB di seluler "Waiting to start" tanpa request, mulai begitu Wi-Fi menyala |
| Izin | `DownloadFlow.withStorage` | API 24–28: `WRITE_EXTERNAL_STORAGE` (`maxSdkVersion` 28) diminta saat unduhan pertama; API 29+ tanpa izin |
| `http(s)` | `DownloadGateway.enqueue` | `DownloadManager.Request` dengan cookie profil tab (incognito dari `ProfileStore`), `User-Agent`, `Referer`, `VISIBILITY_VISIBLE_NOTIFY_COMPLETED`, `setDestinationInExternalPublicDir(DIRECTORY_DOWNLOADS, name)` → `createDownload` (Rust) → snack "Downloading …" dengan Show |
| `blob:`/`data:` | `DownloadFlow.readFromPage`, `DownloadGateway.saveBytes` | `fetch` → `FileReader` → data URL (maks 50 MB) lewat saluran `ctDownload` dengan token sekali pakai milik unduhan yang dikonfirmasi; base64 didekode di thread latar; API 29+ `MediaStore.Downloads`, API 24–28 file di Download + `addCompletedDownload` |
| Selesai | `DownloadReceiver` | `ACTION_DOWNLOAD_COMPLETE` (manifest, `goAsync`) → `DownloadGateway.completed` → status dari `DownloadManager` ke Rust → snack "Downloaded …" dengan Open bila browser terbuka |
| Nama akhir | `DownloadGateway.sync`/`saveBytes` | Sistem menambah "-1" atau " (1)" bila nama terpakai; nama dari `COLUMN_LOCAL_URI`/`DISPLAY_NAME` disimpan lewat `renameDownload` |
| Layar | `DownloadsScreen` | Baris "X used of Y" (unduhan selesai dibanding penyimpanan ponsel, `StatFs`), tab jenis file (`DownloadKind`: All, Images, Videos, Audio, Documents, APK, Archives, Pages, Other; hanya jenis yang ada), judul per hari, cari nama dan domain dari ikon di bar. Gambar dan video selesai tampil sebagai kartu dengan thumbnail (`DownloadGateway.thumbnail`: `BitmapFactory` dengan sampling, `MediaMetadataRetriever` untuk video, dibaca di thread sendiri); file lain sebagai baris. Berjalan: "x of y" dan tombol batal; selesai: "ukuran • domain", ketuk untuk membuka, menu Open / Delete file / Remove from list. Diperbarui tiap 1 detik hanya selama ada yang berjalan dan layar terbuka; bila hanya angka berubah, teks diperbarui di tempat (fokus, tekanan, dan pembaca layar tidak terganggu) |

Tes: `DownloadsTest` (instrumented) — file lewat `DownloadManager` dari server fixture tercatat, isinya sama, lalu terhapus; file buatan halaman tersimpan byte demi byte; nama dari atribut `download` tautan FileSaver.js sampai ke lembar.

---

## 10. Iklan, consent, IAP — tidak berlaku (ADR-12)

## 11. Lokalisasi

UI tersedia dalam 13 bahasa listing Play (5 Desember 2026): en, id, es-419, pt-BR, de, fr, ru, tr, ja, ko, hi, vi, ar. Daftarnya satu di `tool/locales.json`: tag BCP 47, folder `values-*` Android, dan kategori plural CLDR tiap bahasa. Sumber teks `values/strings.xml` (en), ± 490 kunci termasuk `plurals`. Folder Indonesia memakai kode lama Android `in`: `Locale` Android tetap memakai `in`, dan `values-id` tidak pernah cocok saat runtime (diuji 4 Desember 2026). Spanyol Amerika Latin dan Portugis Brasil ada di `values-es` dan `values-pt`, bukan `values-b+es+419` dan `values-pt-rBR`, supaya semua perangkat berbahasa Spanyol dan Portugis mendapatkannya. Terjemahan selain en dan id dibuat dengan bantuan mesin dan menunggu dibaca penutur asli, terutama hi, ar, ja dan ko; tiap file menyebutnya di komentar kepala. Tata letak RTL bahasa Arab diuji pemilik di Redmi pada 6 Desember 2026, termasuk halaman status: aman. Teks UI pendek dan polos ("Ads blocked", bukan istilah teknis); bahasa Indonesia memakai "Anda" dan istilah Chrome versi Indonesia (tab samaran, Histori, Setelan, mesin telusur); bahasa lain mengikuti istilah Chrome di bahasanya. Kalimat yang angkanya butuh kesesuaian kata tetapi bukan `plurals` ditulis "label: N" (ar `القواعد: %1$s`).

| Bagian | Isi |
|---|---|
| Kode | `ui/Strings.kt`: `t(R.string.x, args)` dan `tp(R.plurals.x, n)` membaca `Strings.res`, yang diisi `CtApp.onCreate` lalu `BrowserActivity.onCreate`, jadi Store dan model tanpa `Context` tetap bisa memakai teks. Kalimat dengan angka memakai `plurals` dengan semua kategori bahasanya (ru one/few/many/other, ar zero sampai other); kalimat tidak dirangkai dari potongan, kecuali alasan sertifikat ("Sertifikat %1$s %2$s.") yang urutannya bisa dipertahankan di tiap bahasa |
| Pemilih bahasa | Settings → Appearance → Language: Device language lalu 13 bahasa, masing-masing dengan namanya sendiri (`settings/Language.kt`, `Language.SUPPORTED`; `Language.supported` mencocokkan tag perangkat seperti `es-MX` ke `es-419`). API 33+: `LocaleManager.applicationLocales` (sistem menyimpan dan membuat ulang Activity; `res/xml/locales_config.xml` membuat app muncul di App languages sistem). API 24–32: pilihan di `SharedPreferences` `ct_ui`, dipakai di `attachBaseContext` `CtApp` dan `BrowserActivity`, lalu `recreate()`. Tab dimuat ulang setelah ganti bahasa |
| Build | `androidResources.localeFilters` (13 kode, `in` untuk Indonesia) di `apps/android/app/build.gradle.kts` membuang string pustaka bahasa lain; `bundle.language.enableSplit = false` karena bahasa bisa dipilih di app, jadi semua bahasa ikut tiap instalasi (`resources.arsc` 454 KB tanpa kompresi untuk 13 bahasa; 11 bahasa tambahan diperkirakan ± 330 KB di APK dan ± 110 KB unduhan; APK rilis arm64 3254 KB pada 5 Desember 2026). Locale baru ditambahkan di `tool/locales.json`, `values-*`, `localeFilters`, `locales_config.xml`, dan `Language.SUPPORTED` |
| Pemeriksaan | `tool/check_l10n.py` (bagian dari `tool/check.sh android`): kunci dan placeholder tiap `values-*/strings.xml` sama dengan `values/strings.xml`, tiap `plurals` punya tepat kategori bahasanya, dan folder, `locales_config.xml`, `localeFilters` serta `Language.SUPPORTED` menyebut bahasa yang sama dengan `tool/locales.json`. Lint `prodRelease` memeriksa kuantitas plural dan escape |
| iOS | `tool/make_ios_strings.py` membuat teks app (`CTBrowser/Strings/`: `strings-keys.txt` dan satu `strings-<tag>.txt` per bahasa, satu baris per nama, dibaca `Words` di `UI/Strings.swift`), `Localizable.xcstrings` widget, dan `InfoPlist.xcstrings` (teks izin dari `apps/ios/strings/*/infoplist.xml`) dalam 13 bahasa. App tidak memakai `.xcstrings` karena hasil kompilasinya mengulang semua nama di tiap bahasa (268 KB terkompresi, kini 106 KB). Plural menjadi `nama` (other) dan `nama.<kategori>`; `LP` memilih kategori CLDR lewat `pluralCategory` untuk bahasa yang dipakai bundle. `CFBundleLocalizations` di `project.yml` menyebut 13 tag; es-ES dan pt-PT jatuh ke es-419 dan pt-BR (StringsTests) |

## 12. Tema

Token DESIGN.md §3 ditulis sekali di `ui/Theme.kt` (set terang dan gelap). `ui/Theme` memilih set dari Settings (Terang / Gelap / Device; Device membaca `Configuration.uiMode`) dan View mengambil warna dari sana, jadi pilihan tema berlaku tanpa membuat ulang Activity dan tanpa AppCompat. Tema window platform `android:Theme.Material.Light.NoActionBar` hanya untuk splash dan bar sistem; warna bar sistem diatur dari `ui/Theme`. Tab incognito: toolbar gelap tetap (`incognito`), `FLAG_SECURE` pada window.

## 13. Flavor dan build

### 13.1 Flavor

| Flavor | `applicationId` | Nama |
|---|---|---|
| `dev` | `com.ctbrowser.dev` | CT Dev |
| `staging` | `com.ctbrowser.staging` | CT Staging |
| `prod` | `com.ctbrowser` | CTBrowser |

### 13.2 Gradle (release)

`apps/android/app/build.gradle.kts` (bentuk rencana, dikunci di minggu 9):

```kotlin
android {
    namespace = "com.ctbrowser"
    compileSdk = 37
    ndkVersion = "27.0.12077973"
    defaultConfig {
        applicationId = "com.ctbrowser"
        minSdk = 24
        targetSdk = 36
        versionName = "1.0.4"
        versionCode = 110004          // dihitung dari versionName (§16)
    }
    buildFeatures { buildConfig = true }   // BuildConfig.FLAVOR_NAME, MEASURE (core.Bench, hanya dev), VERSION_NAME (01 §8)
    androidResources { localeFilters += listOf("en", "id") }
    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
            signingConfig = signingConfigs.getByName("release")
        }
    }
    splits { abi { isEnable = true; reset(); include("arm64-v8a", "armeabi-v7a", "x86_64"); isUniversalApk = false } }
    packaging { jniLibs { useLegacyPackaging = false } }  // .so dimuat dari APK, tidak diekstrak: unduhan Play sama, terpasang lebih kecil (09 §8.4)
}
dependencies {
    implementation("androidx.webkit:webkit:1.18.0")
    implementation("androidx.recyclerview:recyclerview:1.4.0")
    implementation("androidx.swiperefreshlayout:swiperefreshlayout:1.2.0")
}
```

`proguard-rules.pro` mempertahankan `com.ctbrowser.core.CtCore` (metode `native`) dan semua metode `@JavascriptInterface`. `versionCode` mengikuti §16.

### 13.3 Langkah build

Prasyarat sekali:

```bash
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android
cargo install cargo-ndk --version 4.1.2 --locked
# Android SDK 36, NDK 27.0.12077973; JDK 17+
```

Pengembangan:

```bash
cd apps/android
./gradlew :app:installDevDebug          # buildRust (cargo ndk, profil dev) lalu APK debug
```

Release (dibungkus `tool/build_release.sh`):

```bash
cd apps/android
./gradlew :app:assembleProdRelease      # APK per ABI (sideload, uji ukuran)
./gradlew :app:bundleProdRelease        # AAB untuk Play
python3 ../../tool/size_report.py app/build/outputs/apk/prod/release/   # rincian per ABI → docs/decisions/size-<versi>.md
```

`mapping.txt` R8 per versi disimpan di `~/.config/ctbrowser/mapping/<versi>/` dan ikut AAB ke Play (de-obfuscate stack trace vitals, ADR-27).

---

## 14. Logging

`android.util.Log` dengan tag `CT` di dev; prod hanya peringatan dan error tanpa URL. Rust log ke logcat dengan tag `ct_core` lewat `__android_log_write` dari `liblog` NDK (`rust/src/platform/android/logcat.rs`, dipasang di `initCore`, level Info ke atas). Log ukur dev: `CT_FRAMES` (FrameMetrics per layar), `CT_FILTERS` (waktu engine siap). Tidak ada URL lengkap di log prod (07 §6).

## 15. Pengujian

| Jenis | Alat | Isi | Kapan |
|---|---|---|---|
| Rust unit + integrasi | `cargo test` | Adblock fixture, migrasi, omnibox, history, bookmark, kontrak dispatcher (`rust/tests/dispatch.rs`) | `tool/check.sh rust` |
| Rust benchmark | `rust/examples/bench_check.rs` | `check`, `deserialize`, build engine | Sebelum rilis |
| Kotlin unit | JUnit 4 + `org.json` di JVM (`app/src/test`) | `CoreTest` (jawaban ok/err, larangan UI thread), `TabStoreTest` (buka, tutup, Undo, beku, pulih, induk, sesi), `BookmarksStoreTest`, `HistoryStoreTest`, `SecureDnsTest` (format pesan DNS dan CNAME terkompresi, SERVFAIL, target dan kepala CONNECT); `FakeCore` dengan eksekutor sinkron. 23 tes per 4 Desember 2026. Berikutnya: `OmniboxStore` | `tool/check.sh android` |
| Instrumented | `androidx.test` (runner, ext-junit) di emulator `bibrowser-test`, flavor `dev` | `BridgeTest` (dispatcher ok/err, JNI bertipe, list fixture memblokir lewat `CtCore.check`, penghitung tab), `AdblockPageTest` (G2: halaman fixture dari `FixtureServer` loopback; skrip dan gambar `/ads/*` diblokir, CSS host dan generik menyembunyikan, scriptlet jalan sebelum skrip halaman), `IncognitoTest` (`FLAG_SECURE` hidup dan mati), `TabsTest` (G3: 30 tab dalam batas hidup, pindah ke tab hidup tergambar < 100 ms, tab beku pulih). Berikutnya: isolasi cookie incognito dua arah, alur bookmark/history/clear data | `tool/check.sh android-device` (hanya `emulator-*`) |
| Screenshot | Instrumented: tangkap layar per layar utama, terang dan gelap, skala font 1,0 dan 1,3, dibandingkan dengan baseline di `src/androidTest/screenshots/` (selisih piksel ≤ 0,5%) | Pengganti golden Flutter; belum ada, minggu 18 | `tool/check.sh android-device` |
| Performa | `dumpsys gfxinfo`, `am start -W`, `FrameMetrics` | Cold start, buka 10 tab, gulir halaman berat | Sebelum rilis, di perangkat fisik hanya dengan izin pemilik; angka di `docs/decisions/` |

Tes instrumented memakai flavor `dev` saja; menjalankan tes terhadap paket `prod` di perangkat pemilik dilarang (uninstall tes menghapus data pemilik).

## 16. Rilis

- Versi: `versionName` semver; `versionCode` = 100000 + major×10000 + minor×100 + patch (contoh 1.0.0 → 110000), dihitung `build.gradle.kts` dari `versionName`; minor dan patch di bawah 100. Rumus lama 10000 + major×1000 + minor×100 + patch (1.0.0 → 11000) diganti 5 Desember 2026 (persetujuan pemilik), lihat di bawah. Build Flutter memakai `1.0.0+N`; nilai N tertinggi yang pernah terpasang di perangkat uji adalah 2001, jadi build native selalu lebih tinggi dan terpasang sebagai pembaruan. 5 Desember 2026 dua AAB 1.0.0 diunggah ke internal testing sebagai draft untuk mengukur ukuran unduhan di Play (09 §8.4): `versionCode` 11001 (`.so` tanpa kompresi) dan 11002 (`.so` terkompresi, sama dengan repo). Kode itu terpakai permanen dan bertabrakan dengan rumus lama untuk 1.0.1 dan 1.0.2. Karena itu rumus digeser sebelum rilis publik pertama, dan 1.0.0 kini 110000. Rilis patch 17 Desember 2026: 1.0.1 (`versionCode` 110001), DNS aman aktif bawaan dengan Cloudflare.
- Unggah ke Play (internal, closed, production) **hanya atas perintah pemilik**.
- Aplikasi yang belum pernah dipublikasikan: rilis yang didorong lewat API tidak otomatis dikirim untuk review; kirim dari Play Console.
- Uji di perangkat memakai flavor `dev` (kunci debug, `adb install -r`, data tetap). Flavor `prod` release ditandatangani upload key sejak 4 Desember 2026, jadi tidak terpasang di atas app `prod` lama yang ditandatangani kunci debug; app dari Play ditandatangani kunci Play App Signing dan juga butuh uninstal app lama (ekspor bookmark dulu).
- Unggah lewat `tool/play.py` (service account, 01 §8): `listing` dan `bundle` tanpa `--commit` hanya memvalidasi lalu membuang edit.
- Checklist rilis: 07 §11.

## 17. Kepemilikan kode

| Area | Pemilik | Catatan |
|---|---|---|
| `rust/` | Pemilik (solo) | Perubahan `api/` wajib memperbarui dispatcher, 03 §6, dan tes kontrak |
| `apps/android/app/src/main/kotlin/com/ctbrowser/core/` | Pemilik | Perubahan perlu tes instrumented bridge |
| `apps/android/app/src/main/kotlin/com/ctbrowser/browser/` (`FastInterceptor`, `HostScripts`, `TabWebViews`) | Pemilik | Perubahan perlu tes fixture adblock |

## 18. Prompt rating

Tidak ada notifikasi pengingat. Settings → About punya baris "Rate CTBrowser" yang membuka listing Play (`market://details?id=com.ctbrowser`, juga dari build dev; tanpa Play Store, halaman `https://play.google.com/…` dibuka di tab baru). Sejak 19 Desember 2026 (keputusan pemilik), dialog rating bawaan Google Play (`com.google.android.play:review` 2.0.2, `ReviewPrompt`) menggantikan kartu "Rate CTBrowser" di halaman tab baru. Bintang diberikan di dalam app, tanpa pindah ke Play Store. Dialog diminta saat halaman tab baru terlihat dan semua syarat ini terpenuhi: app terpasang ≥ 3 hari (`firstInstallTime`); ≥ 100 request diblokir dalam 365 hari terakhir (`stats_daily`); app sudah di depan ≥ 2 menit sejak terakhir dibuka, jadi tidak saat peluncuran; dan permintaan terakhir ≥ 30 hari lalu (`SharedPreferences` `review/asked_at`). Play memakai kuotanya sendiri dan bisa tidak menampilkan apa pun; di luar Google Play tidak ada yang muncul. Setelan `rate_card_done` di core tidak dipakai lagi. Tes `ReviewPromptTest` dan `AboutTest.theNewTabPageAsksForARatingOnlyWhenDue`. iOS memakai `AppStore.requestReview(in:)` dengan syarat yang sama (Apple membatasi 3 kali per 365 hari).

### 18.1 Settings → About (minggu 18)

| Baris | Isi |
|---|---|
| Version, Android System WebView | `versionName (versionCode)` dan versi paket WebView; ketuk menyalin |
| Rate CTBrowser | Seperti di atas |
| Share diagnostics | `DiagnosticsScreen` menampilkan seluruh laporan lebih dulu, lalu tombol Share (`ACTION_SEND`, pengguna memilih aplikasinya). Isi: versi app, Android, perangkat, ABI, RAM, WebView, bahasa; setelan yang mengubah cara halaman dimuat; tiap list aktif dengan jumlah aturan, tanggal pembaruan dan galat; 100 baris terakhir `logs/panic.log` dan `panic.log.1`. Tanpa riwayat, bookmark, alamat halaman atau ketikan; URL di dalam galat dipotong menjadi skema dan host (di Rust saat ditulis dan di Kotlin saat dibaca) |
| Laporkan situs rusak | ⋮ › Laporkan situs rusak pada halaman http(s), juga yang gagal dimuat (31 Desember 2026, docs/superpowers/specs/2026-12-31-site-report-and-week-design.md): layar yang sama dengan dua baris tentang halaman itu di atas (situsnya, jumlah yang diblokir, blokir iklan dan hemat data di situs itu). Sakelar "Sertakan alamat lengkap", mati setiap kali dibuka, menaruh alamat penuh di sana. Yang dibagikan selalu teks di layar; nama dan sandi di alamat tidak pernah ikut |
| Open source licences | `assets/licenses.json` dari `tool/make_licenses.py`: crate Rust yang tertaut di `libct_core.so` (dependensi normal `ct_core` untuk `aarch64-linux-android`, tanpa proc-macro dan build script), SQLite, Public Suffix List, library Android dari classpath `prodRelease`, skrip uBlock Origin 1.75.2 dan Readability, font Atkinson Hyperlegible Next dan Material Symbols. Teks lisensi dibaca dari sumber tiap crate; tiap paragraf disimpan sekali dan teks adalah daftar nomor paragraf (643 → 168 KB mentah); grup Maven yang belum dikenal menghentikan skrip supaya lisensinya diperiksa orang. `tool/check.sh android` gagal bila file tertinggal (`--check`). +38 KB di APK |
| Filter list authors | Judul dan lisensi tiap list di `rust/assets/catalog.json` (ketuk membuka list di tab baru), lalu atribusi `starter.txt` (domainnya juga diblokir EasyList atau EasyPrivacy, GPLv3 atau CC BY-SA 3.0) |

Tes: `AboutTest` (grup lisensi, teks MPL `adblock`, penulis list, laporan diagnostik hanya menyimpan host dari URL di log galat).

## 19. Migrasi dari Flutter (minggu 9–13, selesai 4 Desember 2026)

### 19.1 Data

App native memakai `applicationId`, kunci upload, dan direktori data yang sama, jadi terpasang sebagai pembaruan (`adb install -r` atau Play) dan langsung membaca data build Flutter:

| Data | Lokasi | Pemilik |
|---|---|---|
| `ct.db` (history, bookmark, settings termasuk `onboarding_done`, sesi tab, statistik) | `filesDir` (`Context.getFilesDir()`, sama dengan `dataDir` channel lama) | Rust, tanpa perubahan |
| `filters/` (`engine.dat`, list) | `filesDir/filters` | Rust |
| Thumbnail | `filesDir/thumbs/<tab_id>.jpg` | `TabStore` |
| Ikon situs | `filesDir/site_icons/<domain>` | `TabWebViews` (§8.6) |
| Penanda incognito terbuka | `filesDir/incognito.open` | `TabStore` |
| Profil WebView `ct_incognito`, cookie default | Direktori WebView sistem | WebView |

Yang tidak dibawa: `shared_prefs` Flutter (tidak dipakai untuk state app), cache Flutter.

Terbukti 4 Desember 2026 di emulator: build Flutter prod (`versionCode` 2001, kunci sama) dengan satu halaman di history, mesin pencari Ecosia dan bar bawah diperbarui dengan `adb install -r` ke build native prod (`versionCode` 11000); app native membuka sesi tab yang sama, history berisi halaman itu, Settings menunjukkan Ecosia dan bar bawah, onboarding tidak muncul lagi.

### 19.2 Daftar paritas

Fitur yang harus ada di app native sebelum kode Flutter dihapus (G-PARITY, 08 §5): onboarding (preset, mesin pencari, list regional dari negara SIM); top bar (beranda, kapsul omnibox dengan gembok/host/penghitung, +, jumlah tab, menu) atas atau bawah; omnibox edit dengan saran lokal + jarak jauh dan kartu "halaman ini"; progress, pull-to-refresh; halaman tab baru (kolom cari di tengah yang pindah ke bar saat digulir, ubin favicon, kartu minggu ini); info situs, lembar shield dengan sakelar situs, peringatan sertifikat, halaman error; menu (Back, Forward, Reload/Stop, bintang, Share, New tab, New incognito tab, Bookmarks, History, Desktop site, Ad blocking, Settings); multi-tab dengan batas hidup per RAM, pembekuan LRU dan tekanan memori, sesi dan thumbnail; pengalih tab (kartu, pil normal/incognito di tengah, tombol New tab); incognito (profil terpisah, `FLAG_SECURE`, toolbar gelap, pembersihan); situs desktop per tab; browser default; Settings (default browser, Ad blocking, Search, Privacy, Appearance, Tabs); Ad blocking (ringkasan, sakelar, level, Filter lists berkelompok); Bookmarks, History, Clear browsing data; fokus keyboard fisik (Tab/panah memindah fokus yang terlihat).

### 19.3 Yang dihapus di minggu 13 (4 Desember 2026)

`lib/`, `test/`, `integration_test/`, `pubspec.yaml`, `pubspec.lock`, `analysis_options.yaml`, `flutter_rust_bridge.yaml`, `rust_builder/`, `third_party/` (fork `flutter_inappwebview`), `android/` (host Flutter), `ios/`, `macos/`, `windows/` (runner Flutter), `rust/src/frb_generated.rs`, atribut `#[frb]` dan dependensi `flutter_rust_bridge` di `rust/`, `tool/gen.sh`, bagian `dart` di `tool/check.sh`, `test_driver/`, `assets/` (font dan `generic_hide.js` sudah punya salinan di `apps/android`), serta simbol JNI host Flutter (`rust/src/platform/android/legacy.rs`). Ikon launcher dan resource splash dipindah ke `apps/android` lebih dulu (minggu 10); ikon Play Store ke `apps/android/app/src/main/ic_launcher-playstore.png` dan lisensi font ke `apps/android/licenses/OFL-AtkinsonHyperlegibleNext.txt`. `tool/build_release.sh`, `tool/size_report.py` dan `tool/make_icons.py` kini bekerja pada `apps/android`. Semua yang dihapus ada di riwayat git (commit `8ad575a`).
