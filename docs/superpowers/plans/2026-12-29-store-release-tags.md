# Store releases from two tags — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** a pushed `mobile-v<x.y.z>` tag publishes Android and iOS, a pushed `desktop-v<x.y.z>` tag
publishes macOS, Windows and Linux, each only after every build of that tag passed.

**Architecture:** per workflow, build jobs (checks, signed package as artifact, invisible uploads)
and one Ubuntu `publish` job that needs them all. `tool/asc_mac.py` splits Apple's release into an
`upload` step (macOS runner, `altool`) and a `finish` step (API only) for both platforms.

**Tech Stack:** GitHub Actions, Python 3 standard library tools in `tool/`, Gradle, Xcode/xcodegen,
snapcraft.

**Spec:** docs/superpowers/specs/2026-12-29-store-release-tags-design.md

## Global Constraints

- Tags: `mobile-v<major>.<minor>.<patch>` and `desktop-v<major>.<minor>.<patch>`.
- No store secret in a step that runs a build tool (`BUILDS` list in `tool/test_release_workflow.py`).
- No secret printed; new secrets `PLAY_SERVICE_ACCOUNT_JSON`, `ANDROID_UPLOAD_JKS_BASE64`,
  `ANDROID_KEY_PROPERTIES` in environment `store`, set by the owner.
- Play: track `production`, status `completed`, `--notes`. Snaps: `--release=edge,stable`.
- iOS What's New: `docs/marketing/app-store/<locale>/whats_new_ios.txt`; notes version:
  `docs/marketing/mobile-notes-version.txt`.
- Actions pinned by SHA, as in `desktop-release.yml`; Node 26; Rust 1.99.1; NDK 27.0.12077973.
- No tag push and no store write during this plan: dry runs only, on a temporary `ci/` branch.

## Review Focus

1. Another iOS or macOS version waiting for or in review: `finish` stops naming it, never edits it.
2. A `repeat` run for one platform: `publish` sends only what was built in that run.
3. A rerun of `finish` after a successful submit: nothing submitted twice.
4. A tag whose version differs from `versionName` or from the iOS version: stops before any build.
5. A branch dry run: no `altool` upload, no `--commit`, so build numbers are not used up.

---

### Task 1: Apple release in two steps, for macOS and iOS

**Files:**
- Modify: `tool/asc_mac.py`
- Test: `tool/test_asc_mac.py`

**Interfaces:**
- Produces:
  - `PLATFORMS = {"mac": ("MAC_OS", "macos"), "ios": ("IOS", "ios")}`;
  - `tag_version(tag: str, line: str = "desktop") -> str` for `desktop-v` and `mobile-v`;
  - `upload(pkg: str, platform: str, commit: bool) -> None` (validate and upload; a duplicate goes on);
  - `finish(version: str, build: str, platform: str, commit: bool, sleep=time.sleep) -> None`;
  - CLI `upload <pkg> --platform mac|ios [--commit]`, `finish --platform mac|ios --version V --build B [--commit]`, `tag-version <tag> [--line mobile]`; `mac-release` stays (upload, then finish).

- [ ] **Step 1: Failing tests** in `tool/test_asc_mac.py`, using its `FakeStore`:
  - `test_mobile_tag`: `tag_version("mobile-v1.0.7", "mobile") == "1.0.7"`; `tag_version("desktop-v1.0.7", "mobile")` exits.
  - `test_ios_finish_writes_ios_whats_new_and_keeps_its_review_notes`: an iOS update gets each locale's `whats_new_ios.txt` text, and no `appStoreReviewDetails` write.
  - `test_another_version_in_review_stops`: iOS 1.0.5 `WAITING_FOR_REVIEW`, finishing 1.0.7 exits with a message containing `1.0.5` and `WAITING_FOR_REVIEW`, and makes no write.
  - `test_finish_runs_no_altool`: `finish` with `subprocess.run` patched to fail the test.
  - `test_finish_twice_submits_once`: a second `finish` on a version already `WAITING_FOR_REVIEW` writes nothing.
- [ ] **Step 2: Run** `python3 -I tool/test_asc_mac.py` — expected: the five new tests fail or error.
- [ ] **Step 3: Implement**: `release()`'s body becomes `upload()` + `finish()`; `wait_valid`, `versions`, `submit` take the platform; `whats_new` reads `whats_new.txt` for mac and `whats_new_ios.txt` for ios; `copy_review_detail` runs for mac only. In-review states of another version: `WAITING_FOR_REVIEW`, `IN_REVIEW`, `PENDING_DEVELOPER_RELEASE`, `PROCESSING_FOR_APP_STORE` (`READY_FOR_REVIEW` too).
- [ ] **Step 4: Run** `python3 -I tool/test_asc_mac.py` — expected: all OK.
- [ ] **Step 5: Commit** `tool/asc_mac.py tool/test_asc_mac.py`: "feat(tool): App Store release in an upload and a finish step, for macOS and iOS".

### Task 2: Mobile release guard and Play's R8 mapping

**Files:**
- Create: `tool/mobile_release.py`, `tool/test_mobile_release.py`, `docs/marketing/mobile-notes-version.txt` (`1.0.6`)
- Modify: `tool/play.py`

**Interfaces:**
- Produces: `python3 -I tool/mobile_release.py check <tag> [--warn]` — exit 1 with each problem on its own line; `--warn` prints them and exits 0 (branch dry runs). `play.py bundle ... --mapping <mapping.txt>` uploads the deobfuscation file for the new versionCode in the same edit.

- [ ] **Step 1: Failing tests** in `tool/test_mobile_release.py` (temporary folders with fake files, `ROOT` patched):
  - tag `mobile-v1.0.7` with `versionName` 1.0.6: problem mentions both numbers;
  - iOS version different from Android's: problem;
  - `mobile-notes-version.txt` says 1.0.6 for tag 1.0.7: problem;
  - a Play locale's `release_notes.txt` missing, empty or over 500 characters: problem naming the locale;
  - an App Store locale folder without `whats_new_ios.txt`: problem naming the locale;
  - everything right: no problem; `--warn` with problems exits 0.
- [ ] **Step 2: Run** `python3 -I tool/test_mobile_release.py` — expected: fails (no module).
- [ ] **Step 3: Implement** `problems(tag: str) -> list[str]` and the CLI; versions read as `tool/check_ios_version.py` reads them. Add `--mapping` to `cmd_bundle` (`POST {UPLOAD}/edits/{edit}/deobfuscationFiles/{code}/proguard?uploadType=media`).
- [ ] **Step 4: Run** the new test and `python3 -I tool/mobile_release.py check mobile-v1.0.6 --warn` — expected: OK; the live check lists only the missing `whats_new_ios.txt` files.
- [ ] **Step 5: Commit** the four files: "feat(tool): a mobile tag's versions and notes are checked before it builds".

### Task 3: `mobile-release.yml`

**Files:**
- Create: `.github/workflows/mobile-release.yml`, `tool/test_mobile_workflow.py`
- Modify: `tool/check.sh` (`desktop` part runs `tool/test_mobile_workflow.py` next to `test_release_workflow.py`)

**Interfaces:**
- Consumes: Task 1 CLI (`upload --platform ios`, `finish --platform ios`, `tag-version --line mobile`), Task 2 CLI.
- Produces: jobs `guard`, `android`, `ios`, `publish`; `workflow_dispatch` input `repeat` (`android`, `ios`, `all`).

- [ ] **Step 1: Failing tests** in `tool/test_mobile_workflow.py` (same text helpers as `test_release_workflow.py`):
  - `on.push.tags` is `["mobile-v*"]`; `android` and `ios` need `guard`; `publish` needs both and its `if` holds `!cancelled()` and `!contains(needs.*.result, 'failure')`;
  - Play step has `--track production --status completed --notes` and `--mapping`, and `--commit` only under a tag condition; the iOS finish has `--commit` only under a tag condition;
  - the `ios` job's `upload --platform ios` step runs only on a tag;
  - no step with `secrets.` holds a `BUILDS` word (plus `gradlew`, `xcodebuild`);
  - each publish step is guarded by its build's `needs.<job>.result == 'success'`;
  - signing files are removed in an `if: always()` step in `android` and `ios`.
- [ ] **Step 2: Run** `python3 -I tool/test_mobile_workflow.py` — expected: fails (no file).
- [ ] **Step 3: Write the workflow.**
  - `guard` (Ubuntu): `mobile_release.py check`, with `--warn` off a tag.
  - `android` (Ubuntu, environment `store`): JDK 21, NDK 27.0.12077973 through `sdkmanager`, Rust 1.99.1 with the three Android targets, `cargo-ndk`, the `android` part of `tool/check.sh` (minus nothing), signing step writes `apps/android/upload.jks` and `key.properties` (umask 077), `bundleProdRelease`, artifacts AAB + `mapping.txt`.
  - `ios` (`macos-26`, environment `store`): Xcode version printed, Rust with `aarch64-apple-ios` and `aarch64-apple-ios-sim`, `brew install xcodegen`, `tool/check.sh ios` with `CT_IOS_SIMULATOR`/`CT_IOS_OS` picked from `xcrun simctl list`, ASC key and p12 into a temporary keychain, archive and export as docs/decisions/2026-12-07-ios-rilis.md, upload on a tag only, IPA artifact.
  - `publish` (Ubuntu, environment `store`): Play bundle from the artifact, then iOS `finish`; both with `--commit` on a tag only.
- [ ] **Step 4: Run** `python3 -I tool/test_mobile_workflow.py` and `actionlint .github/workflows/mobile-release.yml` — expected: OK, no findings.
- [ ] **Step 5: Commit** the three files: "ci: mobile-v tags release Android and iOS once both builds pass".

### Task 4: `desktop-release.yml` publishes on the tag

**Files:**
- Modify: `.github/workflows/desktop-release.yml`, `tool/test_release_workflow.py`

**Interfaces:**
- Consumes: Task 1 CLI (`upload --platform mac`, `finish --platform mac`).
- Produces: job `publish` replacing `promote`; inputs `msstore_commit` and `snap_stable` removed.

- [ ] **Step 1: Change the tests first**: `test_a_tag_push_sends_drafts_and_edge_only` becomes `test_build_jobs_publish_nothing` (`mas` has no `finish`, `snapstore` no `snapcraft upload`, `msstore` keeps `--no-commit`); `test_promotion_rebuilds_nothing` becomes `test_publish_rebuilds_nothing` (job `publish`: `--commit-pending`, `snapcraft upload` with `--release=edge,stable`, `finish --platform mac`, no `BUILDS` word); new `test_publish_needs_every_build` (needs `mas`, `msstore`, `snapstore`; `!contains(needs.*.result, 'failure')`; each step guarded by its job's result); `test_store_secrets_never_sit_next_to_a_build` covers `publish`.
- [ ] **Step 2: Run** `python3 -I tool/test_release_workflow.py` — expected: the changed tests fail.
- [ ] **Step 3: Edit the workflow**: `mas` runs `asc_mac.py upload --platform mac --commit`; `snapstore` drops its upload step; `promote` and its two inputs go; `publish` (Ubuntu, environment `store`) downloads the snap artifacts of this run.
- [ ] **Step 4: Run** `python3 -I tool/test_release_workflow.py` and `actionlint` on both workflows — expected: OK.
- [ ] **Step 5: Commit**: "ci: a desktop-v tag publishes all three stores once every build passed".

### Task 5: Store policy, record, dry run

**Files:**
- Create: `docs/decisions/2026-12-29-store-release-tags.md` (how to release each line; the owner's three `gh secret set` commands; the dry-run results)

- [ ] **Step 1:** add tag policy `mobile-v*` to environment `store` (`gh api -X POST .../deployment-branch-policies -f name='mobile-v*' -f type=tag`); list the policies — expected: `desktop-v*` and `mobile-v*`.
- [ ] **Step 2:** `tool/check.sh desktop` parts that are Python (the test files above) — expected: OK.
- [ ] **Step 3:** push all commits to `main` after the secret scan.
- [ ] **Step 4: BLOCKED ON OWNER for `android`**: the three Android secrets. Until they exist, the dry run covers `guard`, `ios` and the iOS dry `finish`.
- [ ] **Step 5:** dry run: temporary branch `ci/mobile-dry`, temporary branch policy for it, `workflow_dispatch` with `repeat=all`; expected: `guard` warns, `ios` builds and exports (no upload), `publish` dry steps pass or report the missing Android secrets. Delete the branch and its policy by exact ID after; list policies — expected: `desktop-v*`, `mobile-v*`.
- [ ] **Step 6:** write the decision record with the results; commit and push.
