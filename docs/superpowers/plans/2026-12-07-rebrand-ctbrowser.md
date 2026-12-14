# Rebrand CTBrowser Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** BI Browser menjadi CTBrowser sampai ke kode, dengan merek baru A · Kunci (ikon, wordmark, palet), tanpa sisa "BI" di aplikasi, store, dan situs.

**Architecture:** Rename mekanis berlapis: crate Rust, lalu Android (package + JNI), lalu iOS (C ABI + target). Setelah itu teks, token warna, ikon, wordmark, situs/listing, dan dokumen. Pengaman `tool/check_brand.py` ditulis pertama (merah), lalu dipasang ke `check.sh` setelah repo bersih.

**Tech Stack:** Kotlin Views (Android, tanpa AppCompat), Swift/UIKit + xcodegen (iOS), Rust (`cargo-ndk`, xcframework), Python tool (Pillow, fontTools di venv tool).

**Spec:** `docs/decisions/2026-12-07-rebrand-ctbrowser.md` (v1.1, disetujui)

## Global Constraints

- Nama tampilan `CTBrowser`; label dev `CT Dev`.
- Android `applicationId`/`namespace` `com.ctbrowser`; dev `com.ctbrowser.dev`.
- iOS bundle id `com.ctbrowser.dev`, `.widget`, `.tests`, `.uitests`; `CFBundleDisplayName` `CTBrowser`; URL scheme `ctbrowser://`.
- Crate `ct_core`; kelas `CtCore`, `CtApp`, `CtError`; C ABI berawalan `ct_`; header `ct_core.h`; modul Swift `CtCoreFFI`; xcframework `ct_core.xcframework`.
- Target iOS `CTBrowser`, `CTBrowserTests`, `CTBrowserUITests`, `CTBrowserWidget`; proyek `CTBrowser.xcodeproj`.
- UA Android `CTBrowser/<versionName> (+https://ctbrowser.com)`.
- `versionName` `1.0.0`; iOS `MARKETING_VERSION` `1.0.0`.
- Token `ledger`→`accent`, `onLedger`→`onAccent`, `ledgerPill`→`accentPill`, nilai sesuai tabel spec §4.3.
- Ikon: latar `#FFFFFF`, C `#0F1A2B` (r luar 27, dalam 15, bukaan ±34° ke kanan, pusat 54,54), lubang kunci `#F5B301` (kepala r 6,2 di 54,50; kaki trapesium y 52→65, setengah lebar 3,2→5) di grid 108.
- Font teks aplikasi tetap Atkinson; Space Grotesk Bold hanya sebagai path vektor (wordmark), store, dan situs. Tidak ada file font baru di aplikasi.
- Email dukungan tetap `support@billiongroup.net`.
- Tidak ada dependency aplikasi baru; fontTools 4.69.1 hanya di venv tool.
- Teks UI tanpa em dash. Dokumen dalam bahasa Indonesia, istilah kode dalam bahasa Inggris.
- Test instrumen Android hanya di `emulator-5554` (AVD `bibrowser-test`, namanya tidak diganti); iOS hanya simulator. Tidak menyentuh HP pemilik.
- Tidak ada deploy situs, upload store, atau push. Commit lokal di `native-apps`.
- `docs/decisions/` dan `docs/superpowers/` tidak diubah (catatan sejarah), kecuali file rencana ini.

## Review Focus

1. **Build release Android**: `proguard-rules.pro` menyimpan `CtCore` native methods; kalau masih nama lama, JNI hilang di release dan aplikasi crash saat start. Test debug tidak menangkapnya → Task 3 menjalankan `devRelease` di emulator dan membuka halaman.
2. **Shortcut statis**: `src/dev` dan `src/prod` `res/xml/shortcuts.xml` menulis `targetPackage`, `targetClass`, dan action secara literal. Kalau salah, shortcut "New tab" diam saja → Task 3 menambah test yang membaca shortcut XML dan mencocokkan `packageName` dan kelas activity.
3. **Proporsi ikon di launcher**: lembar pratinjau yang disetujui menggambar seluruh grid 108 sebagai lingkaran terlihat, padahal launcher hanya menampilkan 72 di tengah. Tanpa skala, C tampil 1,5× lebih besar dari yang disetujui → `GLYPH_SCALE = 2/3` dan Task 7 mengukur garis tengah C di mipmap round 192 px (≈ 50 % lebar).
4. **Themed icon dan tinted iOS**: lubang kunci harus tetap terlihat sebagai bentuk terpisah saat semua warna menjadi satu → Task 7 memeriksa layer `monochrome` dan `icon-tinted.png` secara visual di 48 px.
5. **Terjemahan**: 108 kemunculan "BI Browser" di 12 bahasa lain; semuanya ditulis Latin. Sisa satu saja tampil ke pengguna → `tool/check_brand.py` (Task 1) memindai `res/values-*` dan katalog iOS.

---

### Task 1: Pengaman sisa nama lama

**Files:**
- Create: `tool/check_brand.py`

**Interfaces:**
- Produces: `python3 -I tool/check_brand.py` → exit 0 dan cetak `brand ok` kalau bersih; exit 1 dan cetak `path:line: <kata>` per temuan. Task 12 memasangnya di `check.sh docs`.

- [ ] **Step 1: Tulis `tool/check_brand.py`.** Memindai file yang dilacak git (`git ls-files`), case-insensitive, pola `BI Browser|BIBrowser|BI Dev|billiongroup|bibrowser|bi_core|BiCore|BiApp|BiError|\bledger\b|onLedger|ledgerPill`. Abaikan file biner (gagal decode UTF-8), `docs/decisions/**`, `docs/superpowers/**`, `rust/Cargo.lock`. Pengecualian per baris: `support@billiongroup.net`, `bibrowser-test` (nama AVD), dan URL repo/riwayat yang memang harus tetap; daftar ditulis sebagai konstanta `ALLOWED` di skrip.
- [ ] **Step 2: Jalankan.** Run: `python3 -I tool/check_brand.py | tail -3; echo $?` Expected: banyak temuan, exit 1 (merah yang benar).
- [ ] **Step 3: Commit.** `git add tool/check_brand.py && git commit -m "tool: check_brand.py, the guard against BI leftovers"`

### Task 2: Crate Rust `ct_core`

**Files:**
- Modify: `rust/Cargo.toml` (`name = "ct_core"`), `rust/Cargo.lock`, `rust/examples/*.rs`, `rust/tests/*.rs` (`use ct_core::`), `rust/.cargo/config.toml` (komentar), `tool/check.sh` (`libct_core.so`, `ct_core_tests`, `for t in ct_core`), `tool/build_apple.sh` (`libct_core.a`, `ct_core.xcframework`), `apps/ios/project.yml` (`Frameworks/ct_core.xcframework`), `apps/android/app/src/main/kotlin/.../core/BiCore.kt` (`System.loadLibrary("ct_core")`), `apps/android/app/build.gradle.kts` (komentar), `tool/make_licenses.py`, `tool/make_psl.py`, `tool/make_resources.mjs`, `tool/bench/phone.py`.

**Interfaces:**
- Produces: library `libct_core.so` / `libct_core.a`, `apps/ios/Frameworks/ct_core.xcframework`. Nama simbol C dan JNI belum berubah.

- [ ] **Step 1: Ganti nama crate dan semua rujukan di atas.** Hapus `apps/ios/Frameworks/bi_core.xcframework` lama setelah build baru ada.
- [ ] **Step 2: Rust.** Run: `./tool/check.sh rust` Expected: `check ok: rust`.
- [ ] **Step 3: Android.** Run: `./tool/check.sh android` Expected: `check ok: android`, baris `libct_core.so` lolos.
- [ ] **Step 4: iOS.** Run: `./tool/check.sh ios > /tmp/ios.log 2>&1; grep -E "Executed|Test Case .* failed" /tmp/ios.log | tail -3` Expected: `Executed N tests, with 0 failures` (flaky `AdblockScreenTests.testGlobalOffReleasesListsInOpenTabs` boleh diulang sendiri).
- [ ] **Step 5: Commit.** `refactor: crate bi_core becomes ct_core`

### Task 3: Android `com.ctbrowser`

**Files:**
- Move: `apps/android/app/src/{main,test,androidTest}/kotlin/net/billiongroup/bibrowser/**` → `.../kotlin/com/ctbrowser/**` (`git mv`).
- Rename: `BiCore.kt`→`CtCore.kt` (object `CtCore`), `BiApp.kt`→`CtApp.kt` (class `CtApp`), kelas/berkas `BiError`→`CtError`.
- Modify: semua `package`/`import`/nama berkualifikasi penuh; `build.gradle.kts` (`namespace`, `applicationId` `com.ctbrowser`, `versionName = "1.0.0"`, `appLabel` `CT Dev`/`CTBrowser`); `AndroidManifest.xml` (`android:name` app); `proguard-rules.pro` (`-keep class com.ctbrowser.core.CtCore { native <methods>; }`); `src/dev/res/xml/shortcuts.xml` dan `src/prod/res/xml/shortcuts.xml` (`com.ctbrowser.action.NEW_TAB`, `com.ctbrowser.action.NEW_INCOGNITO_TAB`, `targetPackage` `com.ctbrowser.dev` / `com.ctbrowser`, `targetClass` `com.ctbrowser.browser.BrowserActivity`); `BrowserActivity.ACTION_NEW_TAB`/`ACTION_NEW_INCOGNITO_TAB`; `rust/src/platform/android/hot.rs` (`Java_com_ctbrowser_core_CtCore_*`, komentar); `tool/play.py`, `tool/check_l10n.py`, `tool/bench/*` (package).
- Test: `apps/android/app/src/androidTest/kotlin/com/ctbrowser/BrandTest.kt`

**Interfaces:**
- Consumes: `ct_core` (Task 2).
- Produces: `com.ctbrowser.core.CtCore`, `com.ctbrowser.CtApp`, `com.ctbrowser.core.CtError`; app id `com.ctbrowser(.dev)`.

- [ ] **Step 1: Tulis `BrandTest` (gagal dulu).**

```kotlin
@RunWith(AndroidJUnit4::class)
class BrandTest {
    private val app = ApplicationProvider.getApplicationContext<CtApp>()

    @Test fun thePackageIsCtbrowser() = assertEquals("com.ctbrowser.dev", app.packageName)

    @Test fun theDevLabelIsCtDev() =
        assertEquals("CT Dev", app.packageManager.getApplicationLabel(app.applicationInfo).toString())

    @Test fun theShortcutsOpenThisApp() {
        val xml = app.resources.getXml(R.xml.shortcuts)
        val targets = mutableListOf<Pair<String, String>>()
        while (xml.next() != XmlPullParser.END_DOCUMENT) if (xml.eventType == XmlPullParser.START_TAG && xml.name == "intent")
            targets += xml.getAttributeValue(ANDROID, "targetPackage") to xml.getAttributeValue(ANDROID, "targetClass")
        assertEquals(2, targets.size)
        targets.forEach { (pkg, cls) -> assertEquals(app.packageName, pkg); assertEquals(BrowserActivity::class.java.name, cls) }
    }
    companion object { const val ANDROID = "http://schemas.android.com/apk/res/android" }
}
```

- [ ] **Step 2: Lakukan rename di atas, lalu jalankan test.** Run: `ANDROID_SERIAL=emulator-5554 ./gradlew :app:connectedDevDebugAndroidTest "-Pandroid.testInstrumentationRunnerArguments.class=com.ctbrowser.BrandTest"` (dari `apps/android`) Expected: 3 tests, 0 failures.
- [ ] **Step 3: Release di emulator (Review Focus 1).** Run: `ANDROID_SERIAL=emulator-5554 ./gradlew :app:installDevRelease` lalu buka `https://en.wikipedia.org/wiki/Web_browser` lewat `am start -a android.intent.action.VIEW -d <url> com.ctbrowser.dev` dan ambil screenshot. Expected: halaman tampil, tombol situs dengan badge; `adb logcat -d | grep -c UnsatisfiedLinkError` = 0.
- [ ] **Step 4: Suite.** Run: `./tool/check.sh rust android && ANDROID_SERIAL=emulator-5554 ./tool/check.sh android-device` Expected: `check ok` (flaky `ViewSourceTest.theMenuOpensTheSourceAndSearchCounts` boleh diulang sendiri).
- [ ] **Step 5: Commit.** `refactor(android): package com.ctbrowser, CtCore, CtApp`

### Task 4: iOS `CTBrowser`

**Files:**
- Move: `apps/ios/BIBrowser` → `CTBrowser`, `BIBrowserTests` → `CTBrowserTests`, `BIBrowserUITests` → `CTBrowserUITests`, `BIBrowserWidget` → `CTBrowserWidget`, `apps/ios/BiCore` → `apps/ios/CtCore`, `include/bi_core.h` → `include/ct_core.h`, `Core/BiCore.swift` → `Core/CtCore.swift`.
- Modify: `apps/ios/project.yml` (nama proyek, target, skema, bundle id, `PRODUCT_NAME`, `CFBundleDisplayName` `CTBrowser`, `CFBundleURLName` `com.ctbrowser.web`/`com.ctbrowser`, `CFBundleURLSchemes: [ctbrowser]`, `MARKETING_VERSION: 1.0.0`, komentar); `module.modulemap` (`module CtCoreFFI`, `header "ct_core.h"`); `rust/src/platform/apple.rs` (10 fungsi `bi_*` → `ct_*`, termasuk `ct_string_free`); semua `BiCore`/`BiError`/`BiCoreFFI` di Swift; `AppLink.swift`, `QuickActions.swift` (`prefix = "com.ctbrowser."`, `ctbrowser://`), Logger subsystem `com.ctbrowser`, `UIMenu.Identifier("com.ctbrowser.search")`, suite test UserDefaults; `AppLinkTests` (`ctbrowser://`); `tool/check.sh` (`CTBrowser.xcodeproj`, `-scheme CTBrowser`), `tool/make_ios_strings.py`, `tool/make_licenses.py`, `tool/make_icons.py` (path), `tool/build_apple.sh` (`-headers apps/ios/CtCore/include`).
- Test: `apps/ios/CTBrowserTests/BrandTests.swift`

**Interfaces:**
- Consumes: `ct_core.xcframework` (Task 2).
- Produces: enum `CtCore`, struct `CtError`, modul `CtCoreFFI`, C ABI `ct_init`, `ct_call`, `ct_check_navigation`, `ct_check_popup`, `ct_cosmetic_json`, `ct_host_script`, `ct_apply_include`, `ct_apply_list`, `ct_reset_tab`, `ct_string_free`.

- [ ] **Step 1: Tulis `BrandTests` (gagal dulu).**

```swift
final class BrandTests: XCTestCase {
    func testBundleAndName() {
        XCTAssertEqual(Bundle.main.bundleIdentifier, "com.ctbrowser.dev")
        XCTAssertEqual(Bundle.main.object(forInfoDictionaryKey: "CFBundleDisplayName") as? String, "CTBrowser")
        XCTAssertEqual(Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String, "1.0.0")
    }
    func testQuickActionsUseTheNewScheme() {
        XCTAssertEqual(AppLink.parse(URL(string: "ctbrowser://new-tab")!), .newTab)
        XCTAssertNil(AppLink.parse(URL(string: "bibrowser://new-tab")!))
    }
}
```

(Pakai nama fungsi parse yang dipakai `AppLinkTests` sekarang.)
- [ ] **Step 2: Lakukan rename di atas.**
- [ ] **Step 3: Suite.** Run: `./tool/check.sh rust ios > /tmp/ios.log 2>&1; grep -E "Executed|Test Case .* failed|check ok" /tmp/ios.log | tail -4` Expected: 0 failures (flaky di Task 2 boleh diulang sendiri), `BrandTests` lulus.
- [ ] **Step 4: Commit.** `refactor(ios): CTBrowser targets, CtCore, ct_ C ABI, ctbrowser://`

### Task 5: Teks dan user agent

**Files:**
- Modify: `apps/android/app/src/main/res/values*/strings.xml` (semua "BI Browser" → "CTBrowser"; key: `make_bi_browser_your_default`→`make_ctbrowser_your_default`, `bi_browser_has_no_permission_for_x`→`ctbrowser_has_no_permission_for_x`, `about_bi_browser`→`about_ctbrowser`, `rate_bi_browser`→`rate_ctbrowser`, serta pemakaiannya di Kotlin dan Swift); `apps/ios/strings/**`; `apps/ios/CTBrowser/Localizable.xcstrings` dan `InfoPlist.xcstrings` (dibuat ulang); `CtApp.kt` UA; `onboarding/WelcomeScreen.kt:56` label sementara `"CTBrowser"` (wordmark di Task 8); `rust/assets/exceptions.txt`, `rust/assets/starter.txt` (`! Title: CTBrowser …`), `rust/src/domain/model.rs:413` (komentar); `tool/make_starter.py`; `web/demo/**`.
- Test: `apps/android/app/src/test/kotlin/com/ctbrowser/UserAgentTest.kt`

**Interfaces:**
- Produces: `fun userAgent(versionName: String): String` di `com.ctbrowser.CtApp` companion, dipakai `Http(...)`.

- [ ] **Step 1: Tulis `UserAgentTest` (JVM, gagal dulu).**

```kotlin
class UserAgentTest {
    @Test fun theAgentNamesCtbrowserAndItsSite() =
        assertEquals("CTBrowser/1.0.0 (+https://ctbrowser.com)", CtApp.userAgent("1.0.0"))
}
```

- [ ] **Step 2: Run.** `cd apps/android && ./gradlew -q :app:testDevDebugUnitTest --tests com.ctbrowser.UserAgentTest` Expected: FAIL (`userAgent` belum ada).
- [ ] **Step 3: Tambah `CtApp.userAgent` dan pakai di `Http(...)`; ganti semua teks dan key di atas; jalankan `python3 -I tool/make_ios_strings.py`.**
- [ ] **Step 4: Run.** `./tool/check.sh android ios` dan unit test di Step 2. Expected: PASS, `check ok`. Lalu `python3 -I tool/check_brand.py | grep -c -E "strings.xml|xcstrings"` Expected: `0`.
- [ ] **Step 5: Commit.** `feat: the app calls itself CTBrowser in 13 languages`

### Task 6: Palet A · Kunci

**Files:**
- Modify: `apps/android/app/src/main/kotlin/com/ctbrowser/ui/Theme.kt` (`Palette`: field `accent`, `accentPill`, `onAccent`; nilai `LIGHT`/`DARK` dari spec §4.3); semua pemakaian `p.ledger`/`p.onLedger`/`p.ledgerPill`/`palette.ledger` di Kotlin; `apps/ios/CTBrowser/UI/Theme.swift` (`Token`: `accent`, `accentPill`, `onAccent`; nilai sama); semua `.ledger`/`.onLedger`/`.ledgerPill` di Swift; `apps/ios/CTBrowserTests/ThemeTests.swift`; `tool/make_site.py` `STYLE` (`--paper`, `--ink`, `--muted`, `--line`, `--accent` terang/gelap); `tool/make_store_shots.py` (warna `STYLE`, tanda `mark`); variabel CSS `--ledger` → `--accent`.
- Test: `apps/android/app/src/test/kotlin/com/ctbrowser/ui/PaletteTest.kt`

**Interfaces:**
- Produces: `Palette.accent`, `Palette.accentPill`, `Palette.onAccent`; iOS `Theme.Token.accent`, `.accentPill`, `.onAccent`. `accentPill` = `accent` 10 % di atas `field`: terang `#D0D4DB`, gelap `#303028` (rumus yang sama memberi nilai lama `#D3DDD9`).

- [ ] **Step 1: Tulis `PaletteTest` (JVM, gagal dulu).**

```kotlin
class PaletteTest {
    @Test fun lightIsNavyWithSaffron() {
        assertEquals(0xFF0F1A2B.toInt(), Palette.LIGHT.accent)
        assertEquals(0xFFF5B301.toInt(), Palette.LIGHT.onAccent)
        assertEquals(0xFFF4F5F7.toInt(), Palette.LIGHT.paper)
    }
    @Test fun darkTurnsThePairAround() {
        assertEquals(0xFFF5B301.toInt(), Palette.DARK.accent)
        assertEquals(0xFF0F1A2B.toInt(), Palette.DARK.onAccent)
        assertEquals(0xFF0E141D.toInt(), Palette.DARK.paper)
    }
    @Test fun mutedTextKeepsItsContrast() {
        assertTrue(contrast(Palette.LIGHT.inkMuted, Palette.LIGHT.field) >= 4.5)
        assertTrue(contrast(Palette.DARK.inkMuted, Palette.DARK.field) >= 4.5)
        assertTrue(contrast(Palette.INCOGNITO.accent, Palette.INCOGNITO.paper) >= 4.5)
    }
}
```

(`contrast` = rasio WCAG, helper di file test.) iOS: ubah `ThemeTests` agar menegaskan nilai yang sama untuk `.accent`/`.onAccent`/`.paper`.
- [ ] **Step 2: Run** unit test → FAIL (field belum ada).
- [ ] **Step 3: Ganti nama token dan nilai di kedua platform dan kedua tool.** `INCOGNITO` tetap `DARK.copy(paper = 0xFF2B2D31, field = 0xFF3A3D42, editField = 0xFF3A3D42)`.
- [ ] **Step 4: Run.** `./tool/check.sh android ios && ANDROID_SERIAL=emulator-5554 ./tool/check.sh android-device` Expected: `check ok`. Screenshot emulator terang dan gelap: omnibox dengan badge, lembar situs dengan toggle, Welcome. Expected: navy+saffron di terang, saffron+navy di gelap.
- [ ] **Step 5: Commit.** `feat: palette A Kunci, ledger becomes accent`

### Task 7: Ikon lubang kunci

**Files:**
- Modify: `.gitignore` (tambah `/.venv/`: venv tool tidak pernah di-commit).
- Modify: `tool/make_icons.py` (fungsi `mark(size, shape, bg, c, keyhole)` menggantikan `monogram`; `GLYPH_SCALE = 2 / 3`; warna `WHITE`, `NAVY = #0F1A2B`, `SAFFRON = #F5B301`; varian iOS: terang = latar putih; gelap = latar navy, C putih, lubang kunci saffron; tinted = latar hitam, C dan lubang kunci abu); `apps/android/app/src/main/res/drawable/ic_launcher_foreground.xml` dan `ic_launcher_monochrome.xml` (path C dan lubang kunci, `<group>` skala 0,6667 di 54,54); `values/colors.xml` (`ic_launcher_background` `#FFFFFFFF`); mipmap PNG, `ic_launcher-playstore.png`, `apps/ios/CTBrowser/Assets.xcassets/AppIcon.appiconset/*`, mark widget 120 px.

**Interfaces:**
- Produces: `ic_launcher-playstore.png` 512 px (dipakai `make_store_shots.py`).

- [ ] **Step 1: Tambah pemeriksaan proporsi (Review Focus 3) ke `make_icons.py --check`:** buka `mipmap-xxxhdpi/ic_launcher_round.png`, ukur lebar bounding box piksel navy pada baris tengah; gagal kalau di luar 0,47–0,53 dari lebar gambar. Run: `.venv/bin/python -I tool/make_icons.py --check` (venv di root repo sesuai docstring, dengan `pillow` dan `fonttools==4.69.1`; buat kalau belum ada) Expected: FAIL pada ikon "bi" lama.
- [ ] **Step 2: Tulis bentuk baru, jalankan `make_icons.py` dan `make_icons.py --ios`.**
- [ ] **Step 3: Run `--check`.** Expected: PASS. Lalu lihat `ic_launcher_round.png` 192 dan 48 px, `icon-dark.png`, `icon-tinted.png`, serta layer monochrome dirender di emulator (Settings → Wallpaper → Themed icons, atau render XML lewat screenshot launcher). Expected: lubang kunci terbaca di semua varian (Review Focus 4).
- [ ] **Step 4: `./tool/check.sh android ios`.** Expected: `check ok`, selisih APK dicatat.
- [ ] **Step 5: Commit.** `feat: the keyhole icon`

### Task 8: Wordmark vektor

**Files:**
- Create: `tool/make_wordmark.py` (fontTools: glyph "CTBrowser" dari `SpaceGrotesk[wght].ttf` instance wght 700, kerning dari GPOS diabaikan kecuali pasangan yang ada di `kern`; keluaran path SVG yang sama untuk kedua platform; font dibaca dari path argumen, tidak di-commit).
- Create: `apps/android/app/src/main/res/drawable/wordmark.xml` (vector, `fillColor` `#FF000000`, diwarnai `ink` lewat `imageTintList`), `apps/ios/CTBrowser/Assets.xcassets/Wordmark.imageset/{wordmark.svg,Contents.json}` (`template-rendering-intent: template`, `preserves-vector-representation: true`).
- Modify: `onboarding/WelcomeScreen.kt` (ImageView wordmark tinggi 22 dp, `contentDescription` `CTBrowser`, menggantikan label teks Task 5); `settings/About*` Android; iOS `WelcomeScreen.swift` dan `AboutScreen.swift` (UIImageView template, tint `ink`, `accessibilityLabel` `CTBrowser`).
- Test: tambah ke `BrandTest` (Android) dan `BrandTests` (iOS).

- [ ] **Step 1: Test dulu.** Android: `@Test fun welcomeShowsTheWordmark()`: buka `WelcomeScreen`, cari view dengan `contentDescription == "CTBrowser"`, tegaskan `ImageView` dengan `drawable != null` dan tinggi `dp(22)`. iOS: `testWelcomeShowsTheWordmark`: `UIImage(named: "Wordmark") != nil` dan Welcome memuat `UIImageView` dengan `accessibilityLabel == "CTBrowser"`. Run → FAIL.
- [ ] **Step 2: Pastikan `.venv/bin/pip install fonttools==4.69.1` (venv Task 7); tulis `make_wordmark.py`; unduh Space Grotesk dari google/fonts (OFL) ke direktori scratch sendiri; jalankan.**
- [ ] **Step 3: Pasang wordmark di Welcome dan About kedua platform.**
- [ ] **Step 4: Run test Step 1 dan `./tool/check.sh android ios`.** Expected: PASS, selisih APK < +5 KB total rebrand sejauh ini.
- [ ] **Step 5: Commit.** `feat: CTBrowser wordmark as a vector`

### Task 9: Situs, listing, dan screenshot store

**Files:**
- Modify: `docs/marketing/privacy-policy.md`, `docs/marketing/terms.md` (nama, URL `https://ctbrowser.com/privacy` dan `/terms`), `tool/make_site.py` (docstring `--project-name ctbrowser`), `docs/marketing/play/*/title.txt` dan `full_description.txt` (13 bahasa), `docs/marketing/play-listing.md`, `tool/check_listing.py` (pola judul `"<phrase>: CTBrowser"`, docstring), `tool/make_store_shots.py` (teks mark `CTBrowser`, wordmark Space Grotesk untuk feature graphic lewat `@font-face` dari path font argumen), `docs/marketing/store-shots.md`.

- [ ] **Step 1: Ubah `check_listing.py` dulu ke judul `: CTBrowser`.** Run: `python3 -I tool/check_listing.py` Expected: FAIL di 13 bahasa.
- [ ] **Step 2: Ubah teks listing dan dokumen marketing.** Run lagi. Expected: `listing ok: 13 locales`.
- [ ] **Step 3: `python3 -I tool/make_site.py`; buka `web/site/privacy.html` dan `web/site/id/privacy.html` di Playwright (terang dan gelap).** Expected: nama CTBrowser, warna palet baru, tanpa "BI".
- [ ] **Step 4: Screenshot store** sesuai `docs/marketing/store-shots.md` di `emulator-5554` (`StoreShotsTest` dengan `storeShots=all`), lalu `make_store_shots.py`. Expected: `web/store/<locale>/{1..5}.jpg` dan `feature.jpg` dengan ikon, wordmark, dan palet baru; periksa en-US dan id secara visual. (Folder ini di-ignore git; tidak ada upload.)
- [ ] **Step 5: Commit.** `docs: listing, privacy policy and terms for CTBrowser on ctbrowser.com`

### Task 10: Dokumen hidup

**Files:**
- Modify: `DESIGN.md` (judul; §1 identitas: privasi dulu, satu momen berani = badge blokir navy+saffron; §3 tabel token baru dengan kontras dari spec; §4 Atkinson untuk teks, Space Grotesk untuk merek; §7 ikon lubang kunci; §9 alasan menolak B dan C), `README.md`, `docs/00-index.md` sampai `docs/11-asset-prompts.md` (nama, id, crate, path, token, URL; naikkan baris versi tiap dokumen yang berubah).

- [ ] **Step 1: Perbarui dokumen.**
- [ ] **Step 2: Run.** `./tool/check.sh docs` Expected: `check ok: docs`.
- [ ] **Step 3: Commit.** `docs: CTBrowser in the living docs`

### Task 11: Bersih total dan pengaman dipasang

**Files:**
- Modify: sisa temuan `tool/check_brand.py`; `tool/check.sh` (bagian `docs` memanggil `python3 -I tool/check_brand.py`).

- [ ] **Step 1: Run** `python3 -I tool/check_brand.py`. Perbaiki tiap temuan atau, kalau memang harus tetap (misalnya `support@billiongroup.net`), tambahkan ke `ALLOWED` dengan komentar alasan.
- [ ] **Step 2: Pasang ke `check.sh docs`.** Run: `./tool/check.sh docs` Expected: `brand ok` lalu `check ok: docs`.
- [ ] **Step 3: Suite penuh.** Run: `./tool/check.sh rust android ios docs && ANDROID_SERIAL=emulator-5554 ./tool/check.sh android-device rust-device` Expected: `check ok` di semua bagian (flaky yang dikenal boleh diulang sendiri dan dicatat). Catat ukuran APK dibanding 2909 KB.
- [ ] **Step 4: Commit.** `tool: check_brand runs with the docs check`

---

## Self-review

- **Cakupan spec:**
  - §4.1 ikon → Task 7.
  - §4.2 wordmark → Task 8; font UI tetap → Global Constraints.
  - §4.3 → Task 6. §5 → Task 2, 3, 4, dan 5. §6 → Task 9. §7 dokumen → Task 10. §8.6 → Task 1 dan 11.
  - Email tetap → Global Constraints dan Task 11.
  - `versionName` → Task 3; `MARKETING_VERSION` → Task 4.
- **Konsistensi nama:**
  - `CtCore`/`CtApp`/`CtError`/`CtCoreFFI`/`ct_*` sama di Task 2, 3, 4, dan 5.
  - `accent`/`onAccent`/`accentPill` sama di Task 6 dan 8.
- **Review Focus:** baris 1 → Task 3 Step 3. Baris 2 → `theShortcutsOpenThisApp`. Baris 3 → `make_icons.py --check`. Baris 4 → Task 7 Step 3. Baris 5 → Task 1 dan Task 5 Step 4.
