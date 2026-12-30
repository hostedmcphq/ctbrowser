# Store releases from two tags — design

Owner, 29 December 2026: "setiap push tag otomatis submit ke microsoft store, android, ios dan
snapcraft", then "ya dua tag, jalankan" to the design below.

## Intent

One pushed tag releases a whole product line to its stores with nobody at the Mac: CI builds,
tests, signs, and submits. Two lines, because they have two version numbers today:

- `mobile-v<x.y.z>`: Android (Google Play, production) and iOS (App Store, sent to review).
  Android and iOS share one version (`tool/check_ios_version.py`).
- `desktop-v<x.y.z>`: macOS (Mac App Store), Windows (Microsoft Store), Linux (Snap Store). The
  workflow exists (`.github/workflows/desktop-release.yml`); today a tag sends the Mac to review
  but leaves Windows as a draft and the snaps on `edge` until a second run (`promote`).

## Goals

1. A tag push needs no second step: Play production `completed`, App Store and Mac App Store
   submitted for review, Microsoft Store submission committed, snaps released to `stable`.
2. Nothing is published unless every build of that tag passed its checks. Each line has build jobs
   (tests, lint, size budget, signed package as an artifact) and one `publish` job that needs them
   all. Uploading a build to App Store Connect and writing a Microsoft Store draft happen in the
   build jobs: neither is visible to anyone, and Apple's processing time is spent there.
3. Release notes for that version must exist, or the run stops before building:
   - mobile: `docs/marketing/play/<locale>/release_notes.txt` (13) and
     `docs/marketing/app-store/<locale>/whats_new_ios.txt` (every App Store locale), with
     `docs/marketing/mobile-notes-version.txt` holding the version they were written for;
   - desktop: as today (`whats-new.json` for Windows, `whats_new.txt` for the Mac).
4. A run that stopped can be repeated for one platform: `workflow_dispatch` on the tag with
   `repeat` (`android`, `ios`, `all` / `mac`, `windows`, `snap`, `all`); `publish` then sends only
   the platforms whose build ran and passed.
5. The tag's version must equal the code's: `versionName` in `apps/android/app/build.gradle.kts` and
   the iOS version in `apps/ios/project.yml` for mobile; the tag alone sets the desktop version.

## Non-goals

- No version bump or notes written by CI; they stay commits made before the tag.
- No staged rollout on Play, no phased release on the App Store (both can come later).
- No change to what the apps contain; the size rule (no growth) is unaffected.

## Anti-goals

- A store secret in a step that runs a build tool (rule in `tool/test_release_workflow.py`).
- A secret printed in a log. Values reach CI only through `gh secret set` run by the owner.
- A half release: Android published while iOS failed its tests in the same run.

## Constraints

- Repository private: macOS minutes count ten times. The iOS build and test run on `macos-26`;
  waiting for Apple's processing and submitting run on Ubuntu (App Store Connect API, Python
  standard library and `openssl`, as `tool/asc.py` does today).
- Apple takes one version per platform at a time. When another iOS (or macOS) version is waiting
  for or in review, `publish` stops for that platform with a message naming it; the build stays
  uploaded and a later `repeat` sends it.
- Environment `store` allows tags `desktop-v*`; `mobile-v*` is added.
- New secrets in `store`, set by the owner: `PLAY_SERVICE_ACCOUNT_JSON`,
  `ANDROID_UPLOAD_JKS_BASE64`, `ANDROID_KEY_PROPERTIES`. iOS uses the App Store Connect key the
  Mac job already has (`ASC_*`); its certificates and profiles come from
  `xcodebuild -allowProvisioningUpdates` with that key (docs/decisions/2026-12-07-ios-rilis.md).
  Correction, 29 December 2026: `APPLE_DIST_P12_*` holds the Mac App Distribution identity
  ("3rd Party Mac Developer Application"), which cannot sign iOS. If automatic signing with the
  key fails in CI, an "Apple Distribution" p12 secret in a throwaway keychain (as
  `tool/build_mas.sh` does for the Mac) is the fallback.
  Owner, 30 December 2026: take the key BIShare uses. The ios job now imports the team's Apple
  Distribution and Apple Development identities (`IOS_DIST_P12_*`, `APPLE_DEV_P12_*`, exported
  from this Mac's login keychain) into a throwaway keychain, as BIShare's CI does.

## Approaches

- **A. One tag for all five platforms.** One version everywhere; the desktop would jump to the
  mobile number and every release would rebuild and resubmit all five. Rejected by the owner.
- **B. Two tags, one per version line (picked).** Matches the two version numbers and the two
  workflows; a mobile fix does not resubmit the desktop.
- **C. A tag per platform.** Most control, five tags per full release, and no shared gate between
  Android and iOS. Not offered: the owner wants one push per line.

## The how, as decided

- New `.github/workflows/mobile-release.yml`: jobs `android` (Ubuntu: `tool/check.sh android`
  parts, signed `bundleProdRelease`, size budget, AAB and R8 mapping as artifacts), `ios`
  (`macos-26`: `tool/check.sh ios`, archive and export, `altool` upload), `publish` (Ubuntu:
  `tool/play.py bundle --track production --status completed --notes --commit` plus the mapping,
  then the App Store version, build, What's New and review submission).
- `desktop-release.yml`: `promote` and its inputs go; `mas` uploads only; `snapstore` packs only;
  a `publish` job commits the Microsoft Store draft, uploads the snaps to `edge,stable`, and
  finishes the Mac version.
- `tool/asc_mac.py` release logic serves both platforms: an upload step for macOS runners and a
  finish step (wait for `VALID`, attach, What's New, review notes, submit) with no `altool`.

## Left to the builder

Runner details (JDK, NDK 27.0.12077973 and `cargo-ndk`, the simulator the runner has, Xcode
version), job names, caching, and the exact text of messages. A dry run on a temporary branch
(store policy opened for that branch only, restored after) proves both workflows before any tag.
