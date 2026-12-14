# Desktop Mac App Store Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** CTBrowser for macOS as a sandboxed universal Mac App Store package. A pushed tag `desktop-v<version>` builds it, uploads it and submits it for review in GitHub Actions.

**Architecture:**
- Tauri builds an unsigned universal `.app` with an App Store config.
- `tool/build_mas.sh` signs the app and packages it with identities in a throwaway keychain.
- `tool/asc_mac.py` holds everything App Store Connect does for the Mac: certificates, the profile, and the release from upload to review.
- The workflow calls those two scripts. The same scripts run on this Mac.

**Tech Stack:**
- Tauri 2.13 (`=2.13.0`), Rust 1.99.1, objc2 0.6 / objc2-* 0.3.
- Python 3 standard library and `openssl`.
- Xcode command line tools: `codesign`, `productbuild`, `altool`.
- GitHub Actions on `macos-15`.

**Spec:** docs/superpowers/specs/2026-12-14-desktop-mas-design.md (owner's choices: 1 new Mac App Distribution certificate, 2 submit straight away, 3 first submission after the iOS 2.1 answer).

## Global Constraints

- **Dependencies:** no new crate, no private Apple API, Tauri stays `=2.13.0`. No new tool dependency: no fastlane, no PyYAML, no third-party Python.
- **Size:** the arm64 DMG stays ≤ 4,000,000 B. Before this plan: 3,973,139 B (26,861 B left). Measure with:
  `cd apps/desktop/src-tauri && CARGO_TARGET_DIR=$PWD/target-size CI=true nice -n 10 cargo tauri build --bundles app,dmg && stat -f %z target-size/release/bundle/dmg/CTBrowser_0.1.0_aarch64.dmg`
- **Account:** nothing of BIShare's is revoked, edited or deleted. The only profile a script may delete is "CTBrowser Mac App Store". No certificate is ever revoked.
- **Secrets:**
  - Never printed, never committed. Every push is public: scan the diff for keys, passwords, personal names and emails before pushing.
  - Signing files live in `~/.appstoreconnect/ctbrowser-mas/` (0700 directory, 0600 files).
- **Store writes:**
  - Every `--commit` against App Store Connect writes to the store.
  - Allowed in this plan: `mac-signing`, `mas-profile`, and GitHub secrets and environment changes.
  - Not allowed in this plan: `listing --platform mac --commit` and any tag. Both wait for the owner (spec "Order of work" 7).
- **This Mac:**
  - Never touch `/Applications/CTBrowser.app` (the iOS app) or `~/Applications/CTBrowser.app` (the owner's running build).
  - Never write into `~/Library/Containers/com.ctbrowser`; sandbox e2e uses `com.ctbrowser.e2e`.
  - Never change the default browser.
  - No screen capture.
- **e2e:** hidden, in the background: `CI=true nice -n 10 tool/desktop_e2e.sh …` with `run_in_background`.
- **Text:**
  - Android strings first.
  - A desktop-only string has all 13 languages in `apps/desktop/strings/values*/strings.xml`.
  - `python3 -I tool/make_desktop_strings.py --check` exits 0.
- **Language:**
  - Docs: decision record, docs/08 and docs/09 in Indonesian.
  - Plan, README and commits in English.
  - No `Co-Authored-By` trailer.
- **Commits:** on `main`; push after a secret scan; never push `private/*` and never push a tag.

## Review Focus

1. **A rerun of the same tag** (a failed job retried, or a manual run on the tag) must not upload twice or submit twice, and must end with a clear message. Pinned by `test_asc_mac.ReleaseRerun` (Task 6).
2. **altool printing `ERROR` but exiting 0** must count as a failure. A duplicate build number is the one exception. Pinned by `test_asc_mac.UploadResult` (Task 6).
3. **A failed build leaving a throwaway keychain behind, or a changed keychain search list.**
   - The trap must clean up on every exit path.
   - Pinned by Task 4 Step 4: a forced failure, then `security list-keychains -d user` compared with the list before.
4. **A secret in the workflow log:**
   - No `set -x`.
   - Passwords pass through `env`, never as an argument echoed by a step.
   - The p8 and p12 files are deleted at job end.
   - Pinned by Task 8 Step 2: a grep of the workflow for `set -x`, `echo "$` with a secret name, and `secrets.` inside `run:` lines.
5. **A profile that lacks the new app certificate or has expired** must be made again, not used. Pinned by `test_asc_mac.ProfileOk` (Task 3).

---

### Task 1: Permission texts in 13 languages

**Files:**
- Create: `tool/make_infoplist_strings.py`, `tool/test_make_infoplist_strings.py`, `apps/desktop/src-tauri/lproj/<tag>.lproj/InfoPlist.strings` (13, generated, committed)
- Modify:
  - `apps/desktop/strings/values*/strings.xml` (13): the new key `camera_usage_desktop`;
  - `apps/desktop/src-tauri/tauri.conf.json`: `bundle.macOS.files`, 13 entries;
  - `tool/check.sh` (desktop part).

**Interfaces:**
- Produces: `strings_for(tag: str) -> dict[str, str]`, with the keys `NSCameraUsageDescription`, `NSMicrophoneUsageDescription` and `NSSpeechRecognitionUsageDescription`. Also `render(entries: dict) -> str` and `--check`.
- The tags and `.lproj` names are the keys of `tool/locales.json` (`en`, `id`, `es-419`, `pt-BR`, `de`, `fr`, `ru`, `tr`, `ja`, `ko`, `hi`, `vi`, `ar`).

- [ ] **Step 1: Write the failing tests** in `tool/test_make_infoplist_strings.py` (unittest, the style of `tool/test_make_desktop_strings.py`):
  - `test_microphone_comes_from_ios`: `strings_for("id")["NSMicrophoneUsageDescription"] == "Situs yang Anda izinkan dapat memakai mikrofon, misalnya untuk panggilan dan pencarian suara."`
  - `test_camera_is_the_desktop_string`: `strings_for("en")["NSCameraUsageDescription"] == "Sites you allow can use the camera, for example for video calls."`, and the text has no "QR".
  - `test_render_escapes_quotes_and_backslashes`: `render({"K": 'a "b" \\ c'}) == '"K" = "a \\"b\\" \\\\ c";\n'`
  - `test_every_locale_has_three_keys`: all 13 tags, 3 non-empty values each.
  - `test_tauri_conf_lists_every_file`: `bundle.macOS.files` maps `Resources/<tag>.lproj/InfoPlist.strings` to `lproj/<tag>.lproj/InfoPlist.strings` for all 13 tags.
- [ ] **Step 2: Run** `python3 -I -m unittest tool/test_make_infoplist_strings.py`. Expected: FAIL, the module does not exist yet.
- [ ] **Step 3: Implement.**
  - Microphone and speech texts: read `apps/ios/CTBrowser/InfoPlist.xcstrings` (localization `stringUnit.value`).
  - Camera text: read `camera_usage_desktop` from `apps/desktop/strings/<folder>/strings.xml`, with the folder from `tool/locales.json`. Write that key in all 13 files: English is the line above; translate the other 12 from it, matching the iOS camera translations minus the QR clause.
  - Output: UTF-8 files `"Key" = "Value";`, keys sorted. `--check` exits 1 when a file is stale.
  - Add the 13 `files` entries to `tauri.conf.json`.
  - In `tool/check.sh desktop`, add the test and `make_infoplist_strings.py --check`.
- [ ] **Step 4: Run** the tests, `python3 -I tool/make_infoplist_strings.py`, then `--check`, then `python3 -I tool/make_desktop_strings.py --check`. Expected: OK; exit 0; exit 0.
- [ ] **Step 5: Commit:** `feat(desktop): Info.plist permission texts in 13 languages`

### Task 2: App Store config and entitlements

**Files:**
- Create: `apps/desktop/src-tauri/Entitlements.plist`, `apps/desktop/src-tauri/tauri.appstore.conf.json`, `tool/test_mas_config.py`
- Modify: `apps/desktop/src-tauri/Info.plist`, `.gitignore` (`apps/desktop/src-tauri/embedded.provisionprofile`)

**Interfaces:**
- Produces:
  - `Entitlements.plist` with exactly the spec table's ten keys: `app-sandbox`, `network.client`, `network.server`, `files.downloads.read-write`, `files.user-selected.read-write`, `device.camera`, `device.audio-input` and `print` set to true, plus `com.apple.application-identifier` `59T9LR42SG.com.ctbrowser` and `com.apple.developer.team-identifier` `59T9LR42SG`.
  - `tauri.appstore.conf.json`: `{"bundle":{"macOS":{"entitlements":"./Entitlements.plist","files":{"embedded.provisionprofile":"./embedded.provisionprofile"}}}}`. It is merged after the base config; check after Step 4 that the 13 `.lproj` entries survive the merge, and if they do not, repeat them here.
- Info.plist gains `LSApplicationCategoryType` `public.app-category.utilities` and `ITSAppUsesNonExemptEncryption` false.

- [ ] **Step 1: Write the failing tests** in `tool/test_mas_config.py`:
  - `test_entitlements_are_the_spec_table`: `plistlib.load` of the file, keys equal the set above, values as above.
  - `test_no_temporary_exception`: no key contains `temporary-exception`.
  - `test_info_plist_store_keys`: the two values above.
  - `test_appstore_conf_embeds_profile`.
- [ ] **Step 2: Run** `python3 -I -m unittest tool/test_mas_config.py`. Expected: FAIL.
- [ ] **Step 3: Write** the files and add the ignore line.
- [ ] **Step 4: Build check.** Run `cd apps/desktop/src-tauri && touch embedded.provisionprofile && CARGO_TARGET_DIR=$PWD/target-size CI=true nice -n 10 cargo tauri build --target universal-apple-darwin --bundles app --config tauri.appstore.conf.json; rm embedded.provisionprofile`.
  - Expected: the build passes.
  - The bundle has `Contents/embedded.provisionprofile` and `Contents/Resources/id.lproj/InfoPlist.strings`.
  - `lipo -info` names `x86_64 arm64`.
- [ ] **Step 5: Commit:** `feat(desktop): Mac App Store config and entitlements`

### Task 3: Signing material script, then the app certificate and profile

**Files:**
- Create: `tool/asc_mac.py`, `tool/test_asc_mac.py`
- Modify: `tool/check.sh` (desktop: the new tests)

**Interfaces:**
- Consumes from `tool/asc.py`: `call(method, path, body=None) -> dict` and `TEAM`. Import it as a module, as the scratch scripts did.
- Produces:
  - `SIGN_DIR = Path(os.environ.get("CT_MAS_DIR", ~/.appstoreconnect/ctbrowser-mas))`.
  - `KINDS = {"app": "MAC_APP_DISTRIBUTION", "installer": "MAC_INSTALLER_DISTRIBUTION"}`.
  - Files per kind: `<kind>.key/.csr/.cer/.pem/.p12/.p12.password`. The installer's already exist from 14 December.
  - `PROFILE = "CTBrowser Mac App Store"`; `BUNDLE_ID = "BPW8YMZ89L"`.
  - `needs_new(cer: Path, today: date) -> bool`: missing, or expiring within 30 days.
  - `profile_ok(profile: dict, app_cert_ids: set[str], today: date) -> bool`.
  - CLI: `mac-signing [--commit]`; `mas-profile <out> [--commit]` (without `--commit` it only fetches).

- [ ] **Step 1: Write the failing tests:**
  - `NeedsNew`: missing file → True; certificate expiring in 10 days → True; in 300 days → False. Make the test certificates with `/usr/bin/openssl req -x509 -days N` in a temporary `CT_MAS_DIR`.
  - `ProfileOk`:
    - state `INVALID` → False;
    - expired → False;
    - an app certificate id missing from the profile → False;
    - ACTIVE, every id present, future expiry → True.
  - `MasProfileFlow`, with `asc.call` replaced by a fake that records calls:
    - an existing bad profile named PROFILE is deleted (DELETE `/v1/profiles/<id>`) and recreated;
    - a profile with another name is never deleted;
    - the POST body's certificates are all DISTRIBUTION plus all MAC_APP_DISTRIBUTION ids;
    - the profile type is `MAC_APP_STORE`.
- [ ] **Step 2: Run** `python3 -I -m unittest tool/test_asc_mac.py`. Expected: FAIL.
- [ ] **Step 3: Implement** both commands.
  - `mac-signing` does what was done by hand on 14 December:
    - `/opt/homebrew/bin/openssl genrsa 2048` and `req -new`;
    - POST `/v1/certificates`;
    - the `.p12` built with `/usr/bin/openssl` (LibreSSL; its output imports with `security`);
    - a 32-character password from `openssl rand`;
    - `umask 077`.
  - It prints paths, the certificate's name and its expiry only. It never revokes.
  - `mas-profile` writes the profile content to `<out>`.
- [ ] **Step 4: Run** the tests. Expected: OK.
- [ ] **Step 5: Make the material (owner's choice 1).**
  - Run `python3 -I tool/asc_mac.py mac-signing`, a dry run. Expected: "app: would create MAC_APP_DISTRIBUTION"; "installer: valid until 2027-12-14".
  - Then run it with `--commit`.
  - Then run `python3 -I tool/asc_mac.py mas-profile /private/tmp/claude-501/s/804976838262/scratchpad/mas/p --commit`.
  - Expected: the profile is made again with 4 certificates, and `security cms -D` shows `59T9LR42SG.com.ctbrowser`.
  - Verify the app `.p12` in a throwaway keychain: `security find-identity -v` names "3rd Party Mac Developer Application: PT BILLION JAYA GROUP (59T9LR42SG)". Delete the keychain afterwards.
- [ ] **Step 6: Commit:** `feat(tool): Mac signing material and App Store profile through the API`

### Task 4: `tool/build_mas.sh`

**Files:**
- Create: `tool/build_mas.sh`

**Interfaces:**
- Consumes: `tool/asc_mac.py mas-profile <out> --commit` (Task 3); the configs from Task 2.
- Produces:
  - Usage: `tool/build_mas.sh <version> <build-number> [--unsigned]`.
  - Environment: `MAS_APP_P12`, `MAS_APP_P12_PASSWORD`, `MAS_INSTALLER_P12`, `MAS_INSTALLER_P12_PASSWORD`. Each defaults to `SIGN_DIR/{app,installer}.p12` and the content of `.p12.password`.
  - `CARGO_TARGET_DIR`: defaults to `apps/desktop/src-tauri/target-size`.
  - Last line `MAS_PKG=<abs path>`, with the `.pkg` at `$CARGO_TARGET_DIR/mas/CTBrowser-<version>-<build>.pkg`.
  - `--unsigned` stops after the universal `.app`, prints `MAS_APP=<path>` and the binary size, and needs no secret.

- [ ] **Step 1: Write the script** (`set -euo pipefail`, never `set -x`):
  1. Validate the arguments: version `^[0-9]+\.[0-9]+\.[0-9]+$`, build number `^[0-9]+$`; otherwise exit 2 with usage.
  2. `asc_mac.py mas-profile apps/desktop/src-tauri/embedded.provisionprofile --commit`.
  3. Make a throwaway keychain in `mktemp -d`.
     - `trap` on EXIT deletes the keychain and the profile copy, and restores the saved `security list-keychains -d user` list.
     - `import -A -T /usr/bin/codesign -T /usr/bin/productbuild`, then `set-key-partition-list -S apple-tool:,apple: -s -k ""`.
     - Read the two identity SHA-1s from `security find-identity -v "$KC"` by name prefix.
  4. `npm ci && npm run build` in `apps/desktop`.
  5. `cargo tauri build --target universal-apple-darwin --bundles app --config tauri.appstore.conf.json --config '{"version":"<v>","bundle":{"macOS":{"bundleVersion":"<b>"}}}'`, with no `APPLE_*` variables, so Tauri does not sign.
  6. `codesign --force --sign <app sha> --keychain "$KC" --entitlements Entitlements.plist <app>`.
  7. `xcrun productbuild --sign <installer sha> --keychain "$KC" --component <app> /Applications <pkg>`.
  8. The spec's checks:
     - `codesign --verify --deep --strict`;
     - `codesign -d --entitlements :- <app>` equals `Entitlements.plist`;
     - `pkgutil --check-signature` names "3rd Party Mac Developer Installer";
     - `lipo -info` names both architectures;
     - Info.plist `CFBundleShortVersionString` equals `<v>` and `CFBundleVersion` equals `<b>`.
- [ ] **Step 2: Run** `CI=true nice -n 10 tool/build_mas.sh 1.0.0 1` in the background.
  - Expected: every check passes.
  - Log the `.pkg` size, the binary size and the x86_64 slice size; they go in the docs (Task 9).
- [ ] **Step 3: Run** `tool/build_mas.sh 1.0.0 1 --unsigned`. Expected: `MAS_APP=` and no keychain made.
- [ ] **Step 4: Cleanup on failure (Review Focus 3).**
  - Save `security list-keychains -d user` to a file.
  - Run `MAS_INSTALLER_P12_PASSWORD=wrong tool/build_mas.sh 1.0.0 1`. Expected: it fails at import with a non-zero exit.
  - The keychain list equals the saved one, and no `mas.*keychain` file is left under `$TMPDIR`.
- [ ] **Step 5: Commit:** `feat(tool): build, sign and package the Mac App Store app`

### Task 5: In-process macOS APIs, then the full e2e inside the sandbox

**Files:**
- Modify:
  - `apps/desktop/src-tauri/src/ram.rs`, `apps/desktop/src-tauri/src/downloads.rs` (macOS paths);
  - `tool/desktop_e2e.sh`;
  - `apps/desktop/README.md` (the two switches);
  - any file a sandbox failure leads to.

**Interfaces:**
- `total_ram_mb()` on macOS uses `NSProcessInfo::processInfo().physicalMemory()`. The feature is already on, and the function keeps its signature.
- `open`/`reveal_path` on macOS use `NSWorkspace::sharedWorkspace()`: `openURL` for a file URL, and `activateFileViewerSelectingURLs` with one URL.
  - Both run on the main thread through `main_thread.rs`.
  - `open_command` and `reveal_command` stay for Windows and Linux. Their tests skip macOS, or assert the macOS branch is unused.
- `tool/desktop_e2e.sh`:
  - `CT_E2E_SANDBOX=1` wraps the binary in `target/e2e-sandbox/CTBrowser e2e.app`: `CFBundleIdentifier` `com.ctbrowser.e2e`, `CFBundleExecutable` `ctbrowser`, `LSMinimumSystemVersion` 14.0.
  - It signs ad hoc with entitlements derived from `Entitlements.plist`: the two profile keys removed, plus `com.apple.security.temporary-exception.files.absolute-path.read-write` = [the real path of `$TMPDIR` with a trailing `/`].
  - It runs `Contents/MacOS/ctbrowser`.
  - `CT_E2E_ARCH=x86_64` builds `--target x86_64-apple-darwin` and runs under `arch -x86_64`.

- [ ] **Step 1: Write the failing test** `ram::tests::physical_memory_is_read_in_process`. On macOS it asserts `total_ram_mb() > 1024` and that `ram.rs` has no `Command::new` (`include_str!("ram.rs")` contains no `"/usr/sbin/sysctl"`). Run it. Expected: FAIL on the second assertion.
- [ ] **Step 2: Implement** both macOS paths. Run `cargo test -q` in `src-tauri`, and `tool/desktop_e2e.sh download downloads dlpanel` outside the sandbox. Expected: all pass.
- [ ] **Step 3: Add the two switches** to `tool/desktop_e2e.sh`. Smoke check: `CT_E2E_SANDBOX=1 tool/desktop_e2e.sh block download` and `codesign -d --entitlements :-` on the e2e app. Expected: both pass; the app has `com.apple.security.app-sandbox`.
- [ ] **Step 4: Run the full list in the sandbox, arm64, in the background.**
  - The list is P4 Task 18's: `cache cache`, then every snake_case match arm of `e2e/mod.rs`, `features.rs` and `page.rs`, then the session pairs.
  - Expected: every line `"pass":true`.
  - For each failure, apply the spec's fix order (public API in both builds, then a MAS-only switch, never an exception entitlement in the MAS build). Ledger a ruling with its cost, fix test-first, and rerun the failed modes.
- [ ] **Step 5: Run the same list with `CT_E2E_ARCH=x86_64`** in the background. Expected: all pass. Then run the full list once outside the sandbox. Expected: all pass, so nothing regressed.
- [ ] **Step 6: Commit** in pieces, one per fix (`fix(desktop): <what> inside the App Sandbox`). The switches and the API change go in `feat(desktop): sandbox e2e and in-process macOS file and memory APIs`.

### Task 6: `mac-release`: upload, wait, attach, submit

**Files:**
- Modify: `tool/asc_mac.py`, `tool/test_asc_mac.py`

**Interfaces:**
- Produces:
  - `tag_version(tag: str) -> str`: `desktop-v1.2.3` → `1.2.3`; anything else raises `SystemExit`.
  - `upload_result(output: str) -> str`, one of `"ok"`, `"duplicate"` or `"error"`:
    - `"error"` when any line has `ERROR` or `*** Error`;
    - `"duplicate"` when the error is about a bundle version already used (`ENTITY_ERROR.ATTRIBUTE.INVALID.DUPLICATE`, or "has already been used");
    - `"ok"` when the output has "No errors uploading" or "UPLOAD SUCCEEDED".
  - `wait_valid(build: str, version: str, timeout: int = 3600, poll: int = 30, sleep=time.sleep, now=time.monotonic) -> str`: the build id.
  - `whats_new(locale: str) -> str | None`: from `docs/marketing/app-store/<locale>/whats_new.txt`.
  - `SKIP = {"WAITING_FOR_REVIEW", "IN_REVIEW", "PENDING_DEVELOPER_RELEASE", "PROCESSING_FOR_APP_STORE", "READY_FOR_SALE"}`.
  - CLI: `mac-release <pkg> --version V --build B [--commit]`.
- `mac-release` steps, without `--commit` printing each step as "would":
  1. Find or create the `MAC_OS` App Store version `V`, with `releaseType` `AFTER_APPROVAL`. If its state is in `SKIP`, print it and exit 0.
  2. `xcrun altool --validate-app` and then `--upload-app --type macos -f <pkg> --apiKey --apiIssuer`. Read the output with `upload_result`: `error` exits 1; `duplicate` prints a warning and continues.
  3. `wait_valid`.
  4. PATCH the version's build relationship.
  5. For each version localization: `whatsNew` from `whats_new()`. Required when the record already has a live macOS version; exit 1 naming the missing locales.
  6. Copy the `appStoreReviewDetail` fields (contact name, phone, email, notes) from the iOS version to the Mac version.
  7. Submit:
     - reuse an open `reviewSubmissions` for `MAC_OS`, or POST one (`platform` `MAC_OS`, relationship app `6844143599`);
     - POST `reviewSubmissionItems` with the version;
     - PATCH `submitted: true`.
  8. Apple refusing for missing metadata: print Apple's `errors[].detail` and exit 1.

- [ ] **Step 1: Write the failing tests:**
  - `TagVersion`: good tag; `desktop-v1.0`, `v1.0.0` and `desktop-v1.0.0-rc1` exit.
  - `UploadResult`: three real-shaped outputs, including `ERROR: ... ENTITY_ERROR.ATTRIBUTE.INVALID.DUPLICATE` with exit 0 → duplicate, and a generic ERROR → error.
  - `WaitValid`: a fake clock; PROCESSING twice, then VALID → the id; INVALID → exit 1; timeout → exit 1.
  - `ReleaseRerun`, with a fake `call`:
    - version state `WAITING_FOR_REVIEW` → no altool call and no POST, exit 0;
    - a duplicate upload, then a VALID build → the submission is made once;
    - an open submission is reused, not doubled.
  - `WhatsNewRequired`: an update with one locale missing its file exits 1 and names the locale.
- [ ] **Step 2: Run** the tests. Expected: FAIL.
- [ ] **Step 3: Implement.** `subprocess` for altool goes through one function the tests replace.
- [ ] **Step 4: Run** the tests. Expected: OK.
- [ ] **Step 5: Dry run.** Run `python3 -I tool/asc_mac.py mac-release <pkg from Task 4> --version 1.0.0 --build 1` with no `--commit`. Expected: it prints every step as "would", and nothing changes.
- [ ] **Step 6: Commit:** `feat(tool): Mac release from upload to review submission`

### Task 7: Mac listing: texts, screenshots, `listing --platform mac`

**Files:**
- Create:
  - `docs/marketing/app-store/<locale>/description_mac.txt` and `promotional_text_mac.txt` (14 listing locales);
  - `apps/desktop/src-tauri/src/e2e/shots.rs` (mode `shots`).
- Modify:
  - `tool/asc.py`: `editable_version(commit, platform="IOS")`, `cmd_listing` with `--platform {ios,mac}`;
  - `tool/check_listing.py`;
  - `tool/make_store_shots.py` (`--mac`);
  - `docs/marketing/store-shots.json` (a `mac` object per locale, only where iOS texts differ);
  - `docs/marketing/store-shots.md` (a Mac section, Indonesian);
  - `apps/desktop/src-tauri/Cargo.toml`: an `e2e` feature list enabling the snapshot bindings on the existing crates, so the release build does not change.

**Interfaces:**
- `listing --platform mac`:
  - Uses the `MAC_OS` version, created on `--commit` when there is none.
  - Reads texts from `description_mac.txt` and `promotional_text_mac.txt`; the keywords and URLs are the iOS files.
  - Screenshots: display type `APP_DESKTOP`, from `web/store/mac/<locale>/*.jpg`, 5 per locale, with `SHOTS_OF` as on iOS.
  - Never writes app info (shared, owned by iOS).
- `shots` mode:
  - Window 1440 × 900 points, hidden. Per scene `CT_DESKTOP_SHOTS/<n>_<name>/`, it writes `chrome.png`, `page.png`, `overlay.png` when the overlay shows, and `frames.json`: `{"window":[1440,900],"scale":2,"views":[{"name":..,"x":..,"y":..,"w":..,"h":..}]}`.
  - Snapshots come from `WKWebView takeSnapshotWithConfiguration:completionHandler:` of the app's own webviews.
- Scenes, from store-shots.md, Mac version:
  1. The site panel with the shield count on the demo news page.
  2. The same page with blocking off, then on: two captures, `2a` and `2b`.
  3. Four article tabs with the tab search panel open.
  4. A new incognito window.
  5. `ctbrowser://adblock`.
- `make_store_shots.py --mac`: composes each scene's views by `frames.json` into a window image, then the slide at 2880 × 1800 with the iOS headlines. Writes `web/store/mac/<App Store locale>/{1..5}.jpg` (untracked, like `web/store/ios`).

- [ ] **Step 1: Failing tests:**
  - in `tool/check_listing.py`'s checker (or a new `tool/test_check_listing.py` if it has none):
    - every locale has both Mac files;
    - description ≤ 4000 characters, promotional text ≤ 170;
    - no Mac text contains `iPhone`, `iPad` or `Face ID`;
  - in `tool/test_mas_config.py` (no network): `asc.cmd_listing` with a fake `call` and `--platform mac` writes no `appInfoLocalizations`, and asks for `filter[platform]=MAC_OS`.
  - Run them. Expected: FAIL.
- [ ] **Step 2: Write the Mac texts.**
  - English first, from the iOS description with each phone line rewritten for the Mac, line by line:
    - "for iPhone" → "for Mac";
    - "Face ID, Touch ID or your passcode" → "Touch ID or your password";
    - "stay on your phone" → "stay on your Mac".
    - Drop lines about features the desktop lacks. Check against the docs/09 §11 P1–P4 lists.
  - Then the other 13 locales, from their iOS files with the same edits.
  - Run `python3 -I tool/check_listing.py`. Expected: exit 0.
- [ ] **Step 3: Snapshot spike inside the `shots` mode.**
  - Snapshot the hidden window's page webview and check that the PNG is not blank (pixel variance > 0).
  - If hidden webviews give blank images: ruling (ledger) to order the window in at an origin off every screen (`NSScreen` frames), never visible, and say so in store-shots.md.
- [ ] **Step 4: Implement** `shots` and `--mac`.
  - Run `CT_DESKTOP_SHOTS=<scratch>/raw/<locale>` per locale. Use `CT_DESKTOP_LOCALE` as in the `i18n` mode, in the background.
  - Then run `python3 -I tool/make_store_shots.py <scratch>/raw --mac --brand-font <Space Grotesk path used for iOS>`.
  - Expected: 65 JPEGs at 2880 × 1800. Look at en-US 1–5 and ar 1 (right to left).
- [ ] **Step 5: Dry run.** Run `python3 -I tool/asc.py listing --platform mac --screenshots web/store/mac`.
  - Expected: "would create macOS version 1.0.0", 14 localizations, 14 × 5 screenshots, no app info.
  - Do NOT add `--commit`; that is the owner's step 7.
- [ ] **Step 6: Commit:** `feat: Mac listing texts and screenshots for the App Store`

### Task 8: The release workflow and its secrets

**Files:**
- Create: `.github/workflows/desktop-release.yml`

**Interfaces:**
- Consumes:
  - `tool/build_mas.sh` (Task 4);
  - `tool/asc_mac.py mac-release` and `tag_version` (Task 6);
  - `tool/check.sh desktop`.
- Workflow:
  - Triggers: `push: tags: ["desktop-v*"]`, and `workflow_dispatch` with an optional `build_number` input.
  - `permissions: contents: read`.
  - `concurrency: desktop-release-${{ github.ref }}`, not cancelled.
  - Job `build` (`if: github.ref_type != 'tag'`, `macos-15`):
    - checkout;
    - Rust 1.99.1 through the runner's `rustup`, with both Apple targets;
    - Node 26 through `actions/setup-node`, pinned to a commit SHA;
    - `cargo install tauri-cli --version 2.13.0 --locked`, cached with `actions/cache` pinned to a SHA;
    - `tool/check.sh desktop`;
    - `tool/build_mas.sh <tauri.conf version> <run_number> --unsigned`;
    - step summary: the sizes.
  - Job `mas` (`if: github.ref_type == 'tag'`, `environment: store`, `macos-15`), the same setup, then:
    - version from `tag_version`; build number = `inputs.build_number || github.run_number`;
    - the p8 to `~/.appstoreconnect/private_keys/AuthKey_$ASC_KEY_ID.p8`;
    - the p12 files to `$RUNNER_TEMP`, with `MAS_*` variables pointing at them;
    - `tool/build_mas.sh`;
    - `mac-release <pkg> --version --build --commit`;
    - upload the `.pkg` as an artifact;
    - an `always()` step deletes the p8 and p12 files.
  - No `set -x`. `::add-mask::` for each password.
- Secrets in environment `store`:
  - `ASC_KEY_ID`, `ASC_ISSUER_ID`, `ASC_API_KEY_P8`: from `~/.appstoreconnect`;
  - `APPLE_DIST_P12_BASE64`, `APPLE_DIST_P12_PASSWORD`: from `SIGN_DIR/app.p12` and its password;
  - the installer pair, already set.
  - Set them with `gh secret set --env store -R Caqil/ctbrowser` and `GH_TOKEN=$(gh auth token --user Caqil)`, values from stdin.
- Environment rule: delete the `v*` tag policy and add `desktop-v*`.

- [ ] **Step 1: Write the workflow.**
- [ ] **Step 2: Static checks (Review Focus 4):**
  - `grep -nE 'set -x|echo "?\$\{?(MAS_|ASC_|APPLE_)' .github/workflows/desktop-release.yml` → no output;
  - every `uses:` line is pinned to a 40-hex SHA;
  - no `secrets.` appears in a `run:` block (secrets only in `env:`);
  - `ruby -ryaml -e 'YAML.load_file(ARGV[0])'` on the file, if `ruby` exists; otherwise the push in Step 4 validates it.
- [ ] **Step 3: Set the secrets and the environment rule.**
  - Expected: `gh secret list --env store` shows 7 names.
  - The policy list shows `desktop-v* tag` only.
- [ ] **Step 4: Commit, scan, push, and prove the workflow.**
  - Commit: `ci: desktop release workflow for the Mac App Store`.
  - Scan: `git diff origin/main --stat` and a grep of the diff for `BEGIN`, `PRIVATE`, `password=` and personal names. Then `git push origin main`.
  - Run `gh workflow run desktop-release.yml --ref main -R Caqil/ctbrowser` and watch it.
  - Expected: job `build` green, `mas` skipped, sizes in the summary.

### Task 9: Docs and final size

**Files:**
- Create: `docs/decisions/2026-12-14-mac-app-store.md` (Indonesian), and its row in `docs/00-index.md`.
- Modify:
  - `docs/09-browser-design.md` §8.5: the MAS sizes from Task 4, and the arm64 DMG;
  - `docs/08-timeline.md`: week 36 row;
  - `README.md`: packaging and release sections, the spec's release checklist, renewal (`asc_mac.py mac-signing --commit`, then the secrets);
  - `apps/desktop/README.md`;
  - `CHANGELOG.md` (Unreleased: desktop Mac App Store packaging).

- [ ] **Step 1: Final size build** (Global Constraints). Expected: ≤ 4,000,000 B. Record the number and its delta from 3,973,139 B.
- [ ] **Step 2: Write the docs.**
  - The decision record covers: the universal choice and sizes; the entitlements; the signing material with every expiry date (installer 14 Dec 2027, app certificate's date, profile's date); the sandbox e2e; the workflow; the Rate card deferral.
  - It holds no key, no password, and no personal name.
- [ ] **Step 3: Checks.** Run `tool/check.sh docs desktop`. Expected: exit 0.
- [ ] **Step 4: Commit and push** after the scan: `docs: Mac App Store packaging and release`.

Task-done test command for every task:
`bash -c 'python3 -I -m unittest discover -s tool -p "test_*.py" 2>&1 | tail -1 | grep -q "^OK" && cd apps/desktop/src-tauri && cargo test -q 2>&1 | grep "test result"'`
