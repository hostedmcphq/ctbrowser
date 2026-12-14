# Desktop packaging, part 1: Mac App Store — design

14 December 2026. Owner: "ok mulai" (start week 36 packaging), then "ok universal" after seeing the
measured universal size. Later the same day the owner widened the goal: every desktop release is a
pushed tag, and CI builds, uploads and submits to each store (Mac App Store, Microsoft Store, Snap
Store), the way BIShare releases. Signing: "Lanjut dengan opsi 2" (new certificates through the
API, nothing of BIShare touched). Parent plan: docs/08 week 36; owner decisions of 9 December 2026
(MAS universal with sandbox, Microsoft Store MSIX, `.deb` + AppImage, no updater).

## Intent

Put CTBrowser for macOS in the Mac App Store, as one universal app (Apple silicon and Intel)
that runs in the App Sandbox with every P1–P4 feature still working, and make each later release
one command: push a tag, and CI builds, signs, uploads and submits it for review. Android is live
on Play; the Mac listing is the next store. Microsoft Store and Snap Store follow as parts 2 and 3
in the same workflow.

## Goals

1. A MAS build: `cargo tauri build --target universal-apple-darwin` with an App Store config
   (`src-tauri/tauri.appstore.conf.json`) that adds the entitlements, the provisioning profile and
   the App Store Info.plist keys. The direct-download DMG build stays as it is.
2. Every feature works inside the sandbox, proven by the full e2e run inside the sandbox.
3. The Info.plist permission texts in all 13 languages.
4. One build script, `tool/build_mas.sh`, that builds, signs and packages `CTBrowser.pkg`. CI and
   a local run use the same script.
5. A release workflow, `.github/workflows/desktop-release.yml`: a pushed tag `desktop-v<version>`
   builds the package, uploads it, waits for Apple's processing and submits the version for
   review.
6. The Mac listing (texts and screenshots), so the first submission can pass.
7. Sizes measured and recorded; docs updated (docs/08, docs/09 §8.5, a decision record, README).

## Non-goals

- Microsoft Store and Snap Store jobs (parts 2 and 3, the same workflow file; their packages and
  tests wait for the owner).
- Moving the data of the non-sandboxed CTBrowser in ~/Applications into the sandbox container.
- An updater (owner: none).
- Running the e2e suite in CI. It stays local and hidden; it is a step of the release checklist
  before a tag.

## Anti-goals

- No private Apple API, no new crate, Tauri stays `=2.13.0`. No new tool dependency for the
  release (no fastlane): `tool/asc.py` already talks to App Store Connect with the standard
  library and `openssl`.
- Nothing of BIShare's is touched: no certificate or profile revoked or edited. The account
  (team `59T9LR42SG`) and the App Store Connect API key are shared with BIShare.
- No test writes into `~/Library/Containers/com.ctbrowser`: that container belongs to the iOS app
  the owner runs on this Mac through TestFlight. Local sandbox runs use `com.ctbrowser.e2e`.
- No test changes the system default browser.
- The repository is public. No secret reaches a job that runs for a pull request, a fork or a
  branch push. No tag is pushed without the owner's word: a tag is a store submission.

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
- GitHub-hosted macOS runners are free for public repositories.
- The iOS record's state (read-only API, 14 December 2026): iOS 1.0.0 is `REJECTED`, with a
  Guideline 2.1 request for information open since 8 December. The app's name, subtitle, privacy
  answers and age rating are shared by both platforms, so the Mac app cannot have a subtitle of
  its own.
- This Mac runs the iOS app as `/Applications/CTBrowser.app` (an iOS wrapper, bundle
  `com.ctbrowser`). A store or TestFlight install of the Mac app has the same bundle id and would
  replace it, so the store-signed Mac build is not installed on this Mac. Possible effect, not
  confirmed: once the record has a Mac app, the iPhone and iPad app may no longer be offered on
  Apple silicon Macs.

## Approaches

Packaging:

- **A. Tauri's bundler with an App Store config, then `productbuild` (picked).** Tauri's own MAS
  route (tauri.app/distribute/app-store): `tauri.appstore.conf.json` merged at build time with
  `bundle.macOS.entitlements` and `bundle.macOS.files` (`embedded.provisionprofile`), Tauri signs
  the app with the distribution identity, `xcrun productbuild --sign` makes the `.pkg`, and
  `xcrun altool --upload-app` uploads it. One build system, the one already in use.
- **B. An Xcode wrapper project** (archive and export the Tauri binary through `xcodebuild`, as
  iOS does). Gives automatic signing but duplicates the build, the bundle layout and Info.plist.
  Rejected: two sources of truth for the same app.
- **C. arm64 only.** Keeps the package near 3.9 MB but drops Intel Macs on macOS 14 and later.
  Rejected by the owner.

Release automation:

- **A. GitHub Actions on a macOS runner, calling `tool/build_mas.sh` and `tool/asc.py` (picked).**
  The BIShare pattern (`release.yml` on tags), with the submission step moved into CI as the owner
  asked. The same scripts run locally, so a failed CI run can be reproduced on this Mac.
- **B. fastlane** (`deliver`, `pilot`). Does upload and submission in one tool, but adds Ruby and
  a large dependency for what `tool/asc.py` already does. Rejected.
- **C. Xcode Cloud.** Needs an Xcode project (packaging approach B). Rejected.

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
| `com.apple.application-identifier`, `com.apple.developer.team-identifier` | Required with a provisioning profile (`59T9LR42SG.com.ctbrowser`, `59T9LR42SG`); the profile carries exactly these |

No location entitlement: the Mac has no location permission (docs/09 §11.8). Anything a feature
needs beyond this table is found by the sandbox e2e run and decided then (ruling, cost).

### Info.plist for the App Store

Through `tauri.appstore.conf.json` and the existing `src-tauri/Info.plist`:

- `LSApplicationCategoryType` `public.app-category.utilities` (the listing's primary category,
  docs/marketing/app-store-listing.md).
- `ITSAppUsesNonExemptEncryption` false (as iOS: only the system's HTTPS and DoH). This answers
  export compliance, so no build needs a manual answer in App Store Connect.
- Version: `CFBundleShortVersionString` comes from the tag (`desktop-v1.0.0` → `1.0.0`; the first
  release is 1.0.0, like Android's `versionName`). `CFBundleVersion` is the workflow's run
  number, which grows with every run; a manual run may override it.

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

### Signing material

State on 14 December 2026, after the owner chose option 2:

- **Installer: done.** A new Mac Installer Distribution certificate, created through the API
  ("3rd Party Mac Developer Installer: PT BILLION JAYA GROUP (59T9LR42SG)", valid until
  14 December 2027). Its private key was made on this Mac and is kept, with the `.p12` and its
  password, in `~/.appstoreconnect/ctbrowser-mas/` (0600, outside the repository). The `.p12`
  signed a test package in a throwaway keychain (`pkgutil --check-signature` named the identity).
  The older installer certificate (BIShare's, key not on this Mac) is untouched.
- **Profile: done.** "CTBrowser Mac App Store" (`MAC_APP_STORE`, `com.ctbrowser`, platform OSX),
  with the team's three Apple Distribution certificates, valid until 9 September 2027. Its
  entitlements are `com.apple.application-identifier` `59T9LR42SG.com.ctbrowser`,
  `com.apple.developer.team-identifier` and `keychain-access-groups`. CI does not store it: the
  build downloads it by name through the API, and creates it again if it is missing or invalid.
- **App signing for CI: a new Mac App Distribution certificate** (owner's choice 1 below):
  "3rd Party Mac Developer Application", a type the team has none of, so no limit is near, made
  through the API the installer's way and added to the profile by making the profile again
  (ours, not BIShare's). The keychain's Apple Distribution (expires 10 April 2027) is not used.
- **Renewal.** Certificates last one year. `tool/asc.py mac-signing [--commit]` does what was done
  by hand on 14 December: key and CSR with `openssl`, certificate through the API, `.p12`, profile.
  It never revokes. The new `.p12` then replaces the GitHub secret (command in the README).

### Build script (`tool/build_mas.sh <version> <build-number>`)

1. Writes the profile (`tool/asc.py mas-profile <path>`, fetch or create).
2. Imports the two `.p12` files into a throwaway keychain (`security create-keychain`, `import -A`,
   `set-key-partition-list`; without `-A` productbuild hangs, a BIShare lesson). The paths and
   passwords come from the environment: in CI from the secrets, locally from
   `~/.appstoreconnect/ctbrowser-mas/`. The login keychain is never changed, and the throwaway
   keychain is deleted on exit, also on failure.
3. `npm run build`, then `cargo tauri build --target universal-apple-darwin --bundles app --config
   src-tauri/tauri.appstore.conf.json` with the version and build number passed in, and
   `APPLE_SIGNING_IDENTITY` set to the app identity.
4. `productbuild --sign` with the installer identity, then the checks below. It prints the
   `.pkg` path and size. Locally it runs `CI=true`, `nice`, in `target-size`. It never uploads.

### Checks before upload (builder check, Claude's call)

The distribution-signed app runs only after a store install. Before upload: `codesign --verify
--deep --strict` passes, the signed app's entitlements match `Entitlements.plist` and the profile,
`pkgutil --check-signature` names the installer identity, and both slices are present
(`lipo -info`). In CI, `xcrun altool --validate-app` runs first, after the macOS version exists on
the app record.

### Release workflow (`.github/workflows/desktop-release.yml`)

- **Trigger.** A pushed tag `desktop-v*` (Claude's call: a prefix keeps Android and iOS, released
  by local scripts today, out of it). A manual run on a tag repeats a release; a manual run on a
  branch builds an unsigned universal app and reports the size only.
- **Secrets.** All store secrets live in the GitHub environment `store`, whose deployment rule
  admits tags `desktop-v*` only (made on 14 December with `v*`; the build narrows it). Fork pull
  requests never see secrets, and no job uses `pull_request_target`. The workflow asks for
  `contents: read` only, and third-party actions are pinned to a commit. Secrets:
  - `APPLE_INSTALLER_P12_BASE64`, `APPLE_INSTALLER_P12_PASSWORD` (set on 14 December);
  - `APPLE_DIST_P12_BASE64`, `APPLE_DIST_P12_PASSWORD` (after the owner's choice above);
  - `ASC_KEY_ID`, `ASC_ISSUER_ID`, `ASC_API_KEY_P8` (from this Mac's
    `~/.appstoreconnect`, never printed).
- **Job `mas`** on `macos-15`: checkout; Rust with both Apple targets; Node; tests that need no
  window (`cargo test`, `tool/check.sh`); `tool/build_mas.sh`; then `tool/asc.py mac-release
  <pkg> --commit`:
  1. find or create the macOS App Store version for the tag's version. The first one is made
     earlier, by the listing step; for later ones App Store Connect copies the previous version's
     texts and screenshots;
  2. `altool --validate-app`, then `altool --upload-app --type macos`. altool can print `ERROR`
     and still exit 0, so the output is read; a duplicate build is a warning, so a rerun goes on;
  3. wait until the build is `VALID` (polling, at most 60 minutes);
  4. attach the build to the version, fill "What's New" from the listing files (from the second
     version on), copy the review contact and notes from the iOS version (Claude's call: the
     reviewer asks the same questions of both), then create the review submission, add the
     version and submit it. Release is automatic after approval (Claude's call: the owner asked
     for no manual step);
  5. a version already waiting for review or in review is reported and left alone.
  The package is kept as a workflow artifact. Logs never contain secret values.
- **Parts 2 and 3** add jobs `msstore` (Partner Center API, the BIShare `msstore_submit.py`
  pattern) and `snap` (`snapcore/action-build` and `action-publish`) to the same workflow, each
  with its own design.

### Mac listing

The first submission needs the macOS version's texts and screenshots; the app's privacy answers,
age rating, price and category are shared with the iOS record.

- Texts: the iOS listing (`docs/marketing/app-store/<locale>/`), checked by
  `tool/check_listing.py`. Text that is untrue on a Mac (for example a phone-only feature) gets a
  Mac file next to the iOS one, decided per line.
- Screenshots: 2880 × 1800, five per App Store locale, made by `tool/make_store_shots.py --mac`
  from raw captures of the app's own window (an e2e mode that renders its own window; never the
  screen, no screen-recording permission).
- `tool/asc.py listing --platform mac --commit` writes them, the same way the iOS listing was
  written. It runs once, locally, on the owner's word, before the first tag; it creates the
  macOS version, which adds the macOS platform to the record (Claude's call: later versions
  inherit texts and screenshots, so CI never needs the screenshots and never overwrites edits
  made in App Store Connect). "What's New" for later versions: one file per locale next to the
  listing, the only listing text CI writes.
- The submission step stops with Apple's own reason if anything is missing, before submitting.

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

### Release checklist (README, for the owner)

1. Full e2e, outside and inside the sandbox, green on this Mac.
2. CHANGELOG entry and "What's New" files for the version.
3. The owner says the word; the tag `desktop-v<version>` is pushed.
4. The workflow run is watched until the version is "Waiting for Review".

### Docs

- docs/decisions/2026-12-14-mac-app-store.md (Indonesian): universal choice and size, entitlements,
  signing material and its expiry dates, sandbox e2e, the release workflow.
- docs/09 §8.5: the MAS sizes; the 4 MB rule applies to the arm64 DMG.
- docs/08 week 36 row; README packaging and release section.

### Rate card (deferred again, Claude's call)

P4 moved the Rate card to packaging week. It needs the live Mac listing's link, and the arm64
DMG has 26,861 B left. It waits until the Mac listing is live and is listed as deferred in
docs/08 and the decision record.

## Order of work

1. App Store config, entitlements, permission texts, `tool/build_mas.sh` (local, signed `.pkg`).
2. Sandbox e2e and the fixes it finds.
3. `tool/asc.py` commands: `mas-profile`, `mac-signing`, `mac-release`, `listing --platform mac`.
4. Mac screenshots and listing texts.
5. The workflow, the remaining secrets, the environment rule narrowed to `desktop-v*`.
6. A manual run on a branch (unsigned build) proves the workflow.
7. On the owner's word: the Mac listing is written (step 4's command), then the first tag.

## Owner's choices

Asked on 14 December 2026; the owner answered "pilih yang terbaik" (take the best), so Claude's
picks stand:

1. App signing for CI: a new Mac App Distribution certificate through the API, added to the
   profile by making the profile again. Not the keychain's Apple Distribution export.
2. The first tag submits straight away; App Review is the first to launch the store-signed app.
   No TestFlight stop.
3. The first Mac submission waits until the iOS Guideline 2.1 request is answered, so the review
   notes the Mac version copies already carry those answers. The first tag waits for that and
   for the owner's word.

## Left to the builder

File names inside the scripts, the generator's name and output folder, the e2e switch's and the
screenshot mode's implementation, test names, and the polling interval.
