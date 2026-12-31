# CTBrowser

A small browser that blocks ads and trackers from the first page, on Android, iOS, macOS, Windows
and Linux. One Rust core does the blocking, the history, the bookmarks and the settings; each
platform draws its own interface on the system's web engine.

- Website: https://ctbrowser.com
- Android: [Google Play](https://play.google.com/store/apps/details?id=com.ctbrowser)
- Windows: [Microsoft Store](https://apps.microsoft.com/detail/9n46zg35f32t)
- Linux: [Snap Store](https://snapcraft.io/ctbrowser)
- iOS, Mac App Store: in review

## What it does

- **Blocks ads and trackers by default** with [adblock-rust](https://github.com/brave/adblock-rust)
  and standard filter lists (EasyList, EasyPrivacy and regional lists picked by country). It also
  hides empty ad slots, runs uBlock Origin scriptlets against anti-adblock walls, and keeps a
  per-site switch with a blocked-request count.
- **Privacy settings in plain view:** HTTPS-first, Global Privacy Control and Do Not Track, WebRTC
  IP leak protection, Secure DNS (DNS over HTTPS), cookie notices hidden, per-site permissions,
  clear data on exit, and a privacy report.
- **Incognito tabs** with their own storage. On the Mac they can lock behind Touch ID or the login
  password.
- **Everyday browsing:** tabs and tab groups, tab search, bookmarks, history, reading list, reader
  mode, find in page, downloads, offline pages, desktop-site mode, and per-site user agents.
- **13 languages:** English, Arabic, German, Spanish, French, Hindi, Indonesian, Japanese, Korean,
  Portuguese, Russian, Turkish and Vietnamese.
- **Small:** the macOS disk image is under 4 MB. Every feature is measured against a size budget
  (docs/09 §8).
- **No account, no analytics, no ads, no crash reporting service.** What the app sends, and to
  whom, is in the [privacy policy](https://ctbrowser.com/privacy).

## How it is built

| Part | Path | Stack |
|---|---|---|
| Core | `rust/` | Rust (`ct_core`): ad blocking, filter lists, history, bookmarks, omnibox, settings, SQLite |
| Android | `apps/android/` | Kotlin with platform Views on Android System WebView |
| iOS | `apps/ios/` | Swift and UIKit on WKWebView; the core as an XCFramework |
| Desktop | `apps/desktop/` | Tauri 2: a TypeScript interface, the core in process, WKWebView, WebView2 or WebKitGTK |
| Website | `web/ctbrowser/` | Next.js static site for ctbrowser.com |
| Tools | `tool/` | Local CI, release builds, list, string and licence generators |
| Docs | `docs/` | Architecture, design and decisions (mostly in Indonesian); `DESIGN.md` for the visual design |

On Android and Windows the core checks each request. On iOS, macOS and Linux it compiles the
filter lists into the engine's content rules. Why each choice was made is in the architecture
decision records in `docs/01-architecture.md` and `docs/decisions/`.

## Build

You need Rust (stable, see `docs/00-index.md` §3.1 for the versions in use).

### Core

```sh
cd rust
cargo test
```

### Android

Needs JDK 17+, the Android SDK and NDK r27, the Android Rust targets and
[`cargo-ndk`](https://github.com/bbqsrc/cargo-ndk).

```sh
cd apps/android
./gradlew :app:installDevDebug        # dev flavor on a connected device or emulator
./gradlew :app:assembleProdRelease    # release APKs per ABI (signing needs your own key.properties)
```

### iOS

Needs Xcode and [XcodeGen](https://github.com/yonaskolb/XcodeGen).

```sh
tool/build_apple.sh debug             # the core as apps/ios/Frameworks/ct_core.xcframework
cd apps/ios && xcodegen generate      # then open CTBrowser.xcodeproj
```

#### Play and App Store release

A pushed tag `mobile-v<version>` runs `.github/workflows/mobile-release.yml`
(docs/superpowers/specs/2026-12-29-store-release-tags-design.md). Its guard
(`tool/mobile_release.py check <tag>`) stops the run unless the tag's version is Android's
`versionName` and the iOS version of both targets in `apps/ios/project.yml` (build number from the
versionCode formula), `docs/marketing/mobile-notes-version.txt` names it, and every store locale has
its notes. Then both apps are checked, built and signed. Only when both built does the bundle go to
Play production (completed, with the notes and the R8 mapping) and the iOS build to App Store review.
A manual run on a branch builds and signs both and sends nothing; on the tag, `repeat: android` or
`repeat: ios` checks, builds and sends one app. To send only one app of a new version, tag a commit
with `[skip ci]` in its message, so the push starts nothing, and start that run by hand:
`gh workflow run mobile-release.yml --ref mobile-v<version> -f repeat=android`.

Release checklist (the owner's word starts step 3):

1. The same version in `apps/android/app/build.gradle.kts` and `apps/ios/project.yml`.
2. The notes in every locale: `docs/marketing/play/<locale>/release_notes.txt` (500 characters at
   most) and `docs/marketing/app-store/<locale>/whats_new_ios.txt` (4000); then the version in
   `docs/marketing/mobile-notes-version.txt`.
3. Push the tag `mobile-v<version>`.
4. Watch the run until Play shows the release in production and the iOS version is "Waiting for
   Review".

Secrets in the `store` environment: `PLAY_SERVICE_ACCOUNT_JSON`, `ANDROID_UPLOAD_JKS_BASE64`,
`ANDROID_KEY_PROPERTIES`, the App Store Connect key of the Mac release (`ASC_KEY_ID`,
`ASC_ISSUER_ID`, `ASC_API_KEY_P8`), which fetches the profiles (`-allowProvisioningUpdates`), and
the team's iOS identities in a throwaway keychain: `IOS_DIST_P12_BASE64` and
`IOS_DIST_P12_PASSWORD` (Apple Distribution, until 10 April 2027), `APPLE_DEV_P12_BASE64` and
`APPLE_DEV_P12_PASSWORD` (Apple Development, until 17 March 2027). Results and what is still open:
docs/decisions/2026-12-29-store-release-tags.md.

### Desktop

Needs Node.js and the [Tauri 2 prerequisites](https://tauri.app/start/prerequisites/) for your OS.

```sh
cd apps/desktop
npm ci && npm run build               # the interface
cd src-tauri && cargo run             # the app
cargo tauri build                     # a release package for this OS
```

More in [apps/desktop/README.md](apps/desktop/README.md).

#### Mac App Store release

One universal app (Apple silicon and Intel) in the App Sandbox. `tool/build_mas.sh <version>
<build>` builds, signs and packages it; `tool/asc_mac.py upload --platform mac` uploads it and
`tool/asc_mac.py finish --platform mac` sends it to review. CI does all three: a pushed tag
`desktop-v<version>` runs `.github/workflows/desktop-release.yml` (GitHub environment `store`, tags
`desktop-v*` only), whose `publish` job sends the Mac app to review, commits the Microsoft Store draft
and releases the snaps only once every package of the tag built. A manual run of the same workflow
on a branch builds the app unsigned after `tool/check.sh desktop`. Design:
docs/superpowers/specs/2026-12-14-desktop-mas-design.md and
docs/superpowers/specs/2026-12-29-store-release-tags-design.md.

Release checklist (the owner's word starts step 3):

1. Full e2e green on this Mac, outside and inside the sandbox:
   `tool/desktop_e2e.sh <modes>` and `CT_E2E_SANDBOX=1 tool/desktop_e2e.sh <modes>` (both arches,
   `CT_E2E_ARCH=x86_64` for Intel).
2. A CHANGELOG entry, and from the second version on `docs/marketing/app-store/<locale>/whats_new.txt`
   in every listing locale.
3. Push the tag `desktop-v<version>`.
4. Watch the workflow run until the Mac version is "Waiting for Review", the Microsoft Store
   submission is in certification and the snaps are on `stable`.

The listing (texts in `description_mac.txt` and `promotional_text_mac.txt`, screenshots from
`tool/mac_store_shots.sh`) goes up with `python3 -I tool/asc.py listing --platform mac --screenshots
web/store/mac --commit`.

Signing material lives outside the repo in `~/.appstoreconnect/ctbrowser-mas/` and in the `store`
environment's secrets. The certificates and the profile expire on 14 December 2027. Thirty days
before, `python3 -I tool/asc_mac.py mac-signing --commit` makes new ones and a new profile; then set
`APPLE_DIST_P12_BASE64`, `APPLE_DIST_P12_PASSWORD`, `APPLE_INSTALLER_P12_BASE64` and
`APPLE_INSTALLER_P12_PASSWORD` again with `gh secret set --env store`.

#### Microsoft Store and Snap Store release

The same `desktop-v<version>` tag also builds the Windows MSIX and the snaps
(docs/superpowers/specs/2026-12-26-desktop-msstore-snap-design.md). `tool/build_msix.ps1 -Version <v>`
packs the MSIX with `makeappx` (unsigned: the Store signs it; `-Test -Features e2e` makes a self-signed
copy for `tool/msix_smoke.ps1`), and `tool/msstore_submit.py` sends it to Partner Center as a draft,
which the `publish` job commits (`--commit-pending`). `snap/snapcraft.yaml` builds with
`snapcraft pack --destructive-mode` on Ubuntu 24.04 (`CT_VERSION`, `CT_SNAP_FEATURES=e2e` for
`tool/snap_smoke.sh`); `publish` uploads the snaps to `edge` and `stable`. A manual
run on a branch builds every package and runs the install tests; on amd64 it also runs the desktop
checks and the main e2e modes (`tool/desktop_e2e_main.txt`).

The Microsoft Store listing is in `docs/marketing/msstore/` (13 languages; `tool/msstore_listing.py`
fills a CSV exported from Partner Center), its release notes in `docs/marketing/msstore/whats-new.json`.
The first Store submission is made in Partner Center (the API only copies a published one).

Secrets in the `store` environment: `MSSTORE_TENANT_ID`, `MSSTORE_CLIENT_ID`, `MSSTORE_CLIENT_SECRET`,
`MSSTORE_SELLER_ID`, `MSSTORE_PRODUCT_ID` (the Partner Center account and Entra app BIShare uses; a new
client secret of that app, never BIShare's replaced) and `SNAPCRAFT_STORE_CREDENTIALS`
(`snapcraft export-login --snaps ctbrowser --channels stable,edge --acls package_upload,package_release -`).
Locally they live in `~/.appstoreconnect/ctbrowser-stores/` (0600). An Entra client secret expires:
make a new one before it does and set `MSSTORE_CLIENT_SECRET` again with `gh secret set --env store`.

### Website

```sh
cd web/ctbrowser
npm ci && npm run dev
```

## Tests

```sh
tool/check.sh                          # Rust, Android unit tests, lint, size budget, docs
tool/check.sh ios                      # XCTest on the iOS simulator
tool/check.sh desktop                  # tsc, rustfmt, clippy, unit tests
cd apps/desktop && npm test            # desktop interface tests
tool/desktop_e2e.sh block download     # desktop end-to-end modes, hidden windows
```

## Contributing

Bug reports, translations and pull requests are welcome. Read [CONTRIBUTING.md](CONTRIBUTING.md)
first: it covers the rules that keep the app small and consistent across platforms. Everyone
taking part follows the [Code of Conduct](CODE_OF_CONDUCT.md).

Security problems: please do not open a public issue. See [SECURITY.md](SECURITY.md).

## License

CTBrowser is licensed under the [Apache License 2.0](LICENSE). A few third-party files in this
repository keep their own licenses, among them adblock-rust (MPL-2.0), uBlock Origin's scriptlets
(GPL-3.0) and the Atkinson Hyperlegible Next fonts (OFL-1.1). [NOTICE](NOTICE) lists them all.

The CTBrowser name and logo are trademarks of PT Billion Jaya Group and are not covered by the
license. See [TRADEMARKS.md](TRADEMARKS.md).
