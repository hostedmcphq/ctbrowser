# Desktop packaging, part 1: Mac App Store — design

14 December 2026. Owner: "ok mulai" (start week 36 packaging), then "ok universal" after seeing the
measured universal size. Parent plan: docs/08 week 36; owner decisions of 9 December 2026
(MAS universal with sandbox, Microsoft Store MSIX, `.deb` + AppImage, no updater).

## Intent

Put CTBrowser for macOS in the Mac App Store, as one universal app (Apple silicon and Intel)
that runs in the App Sandbox with every P1–P4 feature still working. Android is live on Play; the
Mac listing is the next store. This part ends with a signed `.pkg` ready to upload. Uploading and
submitting happen only on the owner's word.

## Goals

1. A MAS build: `cargo tauri build --target universal-apple-darwin` with an App Store config
   (`src-tauri/tauri.appstore.conf.json`) that adds the entitlements, the provisioning profile and
   the App Store Info.plist keys. The direct-download DMG build stays as it is.
2. Every feature works inside the sandbox, proven by the full e2e run inside the sandbox.
3. The Info.plist permission texts in all 13 languages.
4. A script that builds, signs and packages: `tool/build_mas.sh` → `CTBrowser.pkg`, signed with
   the Mac Installer Distribution certificate of team `59T9LR42SG`.
5. Sizes measured and recorded; docs updated (docs/08, docs/09 §8.5, a decision record).

## Non-goals

- Uploading, submitting, App Store Connect listing text and Mac screenshots (owner's word, later).
- Microsoft Store and Linux packages (part 2 and 3; their tests wait for the owner).
- Moving the data of the non-sandboxed CTBrowser in ~/Applications into the sandbox container.
- An updater (owner: none).

## Anti-goals

- No private Apple API, no new crate, Tauri stays `=2.13.0`.
- Nothing of BIShare's is touched: no certificate or profile revoked or edited. The account
  (team `59T9LR42SG`) and the App Store Connect API key are shared with BIShare.
- No test writes into `~/Library/Containers/com.ctbrowser`: that container belongs to the iOS app
  the owner runs on this Mac through TestFlight. Local sandbox runs use `com.ctbrowser.e2e`.
- No test changes the system default browser.

## Constraints

- macOS 14 minimum (ADR-30). Bundle ID `com.ctbrowser`, already registered as UNIVERSAL in the
  developer account (docs/decisions/2026-12-07-ios-rilis.md), so the Mac app joins the iOS app's
  record (universal purchase).
- Size: the arm64 DMG stays ≤ 4,000,000 B (ADR-33's gate, the direct download). The MAS universal
  package has no hard cap; it is measured and reported. Measured today (unsigned, `cd053be`):
  universal binary 16,125,328 B (x86_64 slice 8,687,264 B), `.pkg` 7,629,332 B, universal DMG
  7,757,461 B. The Mac App Store does not thin Mac apps: every buyer downloads both slices. The
  owner accepted this ("ok universal").
- Text rules as before: Android strings first; desktop-only text gets a ruling and 13 languages.

## Approaches

- **A. Tauri's bundler with an App Store config, then `productbuild` (picked).** Tauri's own MAS
  route (tauri.app/distribute/app-store): `tauri.appstore.conf.json` merged at build time with
  `bundle.macOS.entitlements` and `bundle.macOS.files` (`embedded.provisionprofile`), Tauri signs
  the app with the Apple Distribution identity, `xcrun productbuild --sign` makes the `.pkg`, and
  `xcrun altool --upload-app` uploads it later. One build system, the one already in use.
- **B. An Xcode wrapper project** (archive and export the Tauri binary through `xcodebuild`, as
  iOS does). Gives automatic signing but duplicates the build, the bundle layout and Info.plist.
  Rejected: two sources of truth for the same app.
- **C. arm64 only.** Keeps the package near 3.9 MB but drops Intel Macs on macOS 14 and later.
  Rejected by the owner.

## Design

### Entitlements (`src-tauri/Entitlements.plist`, MAS build only)

| Entitlement | Why |
|---|---|
| `com.apple.security.app-sandbox` | Required by the Mac App Store |
| `com.apple.security.network.client` | Pages, filter lists, Secure DNS, HEAD size checks |
| `com.apple.security.network.server` | The Secure DNS proxy listens on 127.0.0.1 (`secure_dns/proxy.rs`) |
| `com.apple.security.files.downloads.read-write` | Downloads go to the Downloads folder |
| `com.apple.security.files.user-selected.read-write` | File upload, Save page, Ask where to save |
| `com.apple.security.device.camera` | Sites the person allows |
| `com.apple.security.device.audio-input` | Sites the person allows, voice search |
| `com.apple.security.print` | Print |
| `com.apple.application-identifier`, `com.apple.developer.team-identifier` | Required with a provisioning profile (`59T9LR42SG.com.ctbrowser`, `59T9LR42SG`) |

No location entitlement: the Mac has no location permission (docs/09 §11.8). Anything a feature
needs beyond this table is found by the sandbox e2e run and decided then (ruling, cost).

### Info.plist for the App Store

Through `tauri.appstore.conf.json` and the existing `src-tauri/Info.plist`:

- `LSApplicationCategoryType` `public.app-category.utilities` (the listing's primary category,
  docs/marketing/app-store-listing.md).
- `ITSAppUsesNonExemptEncryption` false (as iOS: only the system's HTTPS and DoH).
- Version: `1.0.0` like Android's `versionName`; `CFBundleVersion` is a build number that the
  build script takes as an argument and that must grow with each upload.

### Permission texts in 13 languages

`InfoPlist.strings` per language in `<lang>.lproj`, copied into `Contents/Resources` through
`bundle.macOS.files`, for every build (the DMG gets them too). The language folder names follow
the iOS app (`en`, `ar`, `de`, `es-419`, `fr`, `hi`, `id`, `ja`, `ko`, `pt-BR`, `ru`, `tr`, `vi`).

- Microphone and Speech: the iOS app's texts (apps/ios/CTBrowser/InfoPlist.xcstrings), which are
  word for word the desktop's English.
- Camera: the iOS text starts with "Scans QR codes", which the desktop cannot do. The desktop
  English stays "Sites you allow can use the camera, for example for video calls." This is a
  desktop-only string (ruling) with all 13 languages in apps/desktop/strings.
- A generator writes the files from those two sources, with `--check` like
  `tool/make_desktop_strings.py`.

### Signing material (needs the owner's OK)

What the account holds (read-only API check, 14 December 2026):

- The App Store Connect record "Ad Blocker Browser: CTBrowser" (`com.ctbrowser`, iOS) exists. The
  Mac app joins it. Adding the macOS platform to it is a store write, done with the upload.
- One **Mac Installer Distribution** certificate (PT BILLION JAYA GROUP, valid until 9 September
  2027) exists on the account. Its private key is not in this Mac's keychain, so it was made
  elsewhere, probably for BIShare.
- No **Mac App Store** provisioning profile exists. One `MAC_APP_DIRECT` profile exists (not ours).

Needed:

- App: the existing "Apple Distribution: PT BILLION JAYA GROUP (59T9LR42SG)" identity, in the
  keychain.
- Package: an installer identity with its private key on this Mac. Either the existing
  certificate exported as `.p12` from the Mac that made it, or a new certificate created through
  the API key the iOS release uses (`tool/asc.py`, a CSR made with `openssl`, the private key
  imported into the login keychain, temporary files deleted). A new one revokes nothing, but
  Apple may refuse it if the team's limit is reached. The owner chooses.
- Profile: a Mac App Store profile for `com.ctbrowser` with the Apple Distribution certificate,
  created through the API (a write, owner's OK), kept outside the repo.
- Until both exist the script stops before signing with a clear message; everything else is
  built and tested.

### Checks before "ready to upload" (builder check, Claude's call)

The distribution-signed app runs only after a store install. Ready to upload means: `codesign
--verify --deep --strict` passes, the signed app's entitlements match `Entitlements.plist` and the
profile, `pkgutil --check-signature` names the installer identity, and both slices are present
(`lipo -info`). Apple's own validation (`xcrun altool --validate-app`) needs the macOS platform on
the app record, a store write, so it runs with the upload, on the owner's word.

### Build script (`tool/build_mas.sh <build-number>`)

`npm run build`, then `cargo tauri build --target universal-apple-darwin --bundles app --config
src-tauri/tauri.appstore.conf.json` with `APPLE_SIGNING_IDENTITY` set to the Apple Distribution
identity, then `productbuild --sign` with the installer identity. It prints the `.pkg` path and
size. It runs `CI=true` and `nice`, in `target-size` (release experiments stay there). It never
uploads; the upload command goes in the README for the owner.

### Sandbox e2e

Spike result (14 December 2026): an unbundled sandboxed binary dies in `_libsecinit_appsandbox`
(SIGTRAP). The same e2e binary inside an `.app` with id `com.ctbrowser.e2e`, signed ad hoc with
the MAS entitlements plus a temporary exception for `$TMPDIR` (e2e only, the data folder is a
`mktemp -d`), passed `block` and `download` inside the sandbox.

- `tool/desktop_e2e.sh` gains a sandbox switch (`CT_E2E_SANDBOX=1`): it wraps
  `target/debug/ctbrowser` into `target/e2e-sandbox/CTBrowser e2e.app`, signs it ad hoc with
  `Entitlements.plist` minus the profile keys plus the `$TMPDIR` exception, and runs the same
  modes from inside the bundle.
- Gate: the full e2e list passes inside the sandbox, as it does outside, for both halves of the
  universal app: the arm64 e2e build natively, then an x86_64 e2e build
  (`--target x86_64-apple-darwin`) under Rosetta (`arch -x86_64`), both hidden, `nice`, in the
  background (builder check, Claude's call: every buyer downloads the Intel half).
- A feature the sandbox breaks does not stop the work (the owner's rule: after approval, build to
  the end). Order of fixes, each ledgered as a ruling with its cost (Claude's call):
  1. an in-process public API used by both builds, for example `NSWorkspace` instead of starting
     `/usr/bin/open` (`downloads.rs`), `sysctlbyname` instead of starting `/usr/sbin/sysctl`
     (`ram.rs`);
  2. a MAS-only switch, only when no public API exists;
  3. never a temporary-exception entitlement in the MAS build (App Review rejects them).
- Not covered by e2e (manual, listed in the final message): Set as default browser under the
  sandbox, Touch ID unlock, voice search with the real microphone, a distribution-signed app
  (it runs only after a store install).

### Docs

- docs/decisions/2026-12-14-mac-app-store.md (Indonesian): universal choice and size, entitlements,
  signing material, sandbox e2e.
- docs/09 §8.5: the MAS sizes; the 4 MB rule applies to the arm64 DMG.
- docs/08 week 36 row; README packaging section.

### Rate card (deferred again, Claude's call)

P4 moved the Rate card to packaging week. It needs the live Mac listing's link, and the arm64
DMG has 26,861 B left. It waits until the Mac listing is live and is listed as deferred in
docs/08 and the decision record.

## Left to the builder

File names inside the script, the generator's name and output folder, the e2e switch's
implementation, the order of tasks, and test names.
