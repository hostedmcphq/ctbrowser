# Five features without a bigger app: implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Read aloud, background filter updates, procedural cosmetic filters, bar swipe on Android, and per-site user scripts, with no new dependency.

**Architecture:** Shared logic lives in the Rust core (`rust/`). The core adds procedural rules to `host_script()`. It stores and matches user scripts, and it splits reader HTML into speech chunks. Each platform adds only OS glue and UI:
- Android: `TextToSpeech`, `JobScheduler`.
- iOS: `AVSpeechSynthesizer`, `BGTaskScheduler`.
- Desktop: `speechSynthesis` in the chrome webview, plus a timer thread.

**Tech Stack:**
- Rust core (adblock-rust 0.13.5, rusqlite, serde_json).
- Android: Kotlin, AGP 9.5.3, compileSdk 37, androidx.webkit.
- iOS: Swift, UIKit, WebKit.
- Desktop: Tauri 2.13.0 on macOS, TypeScript chrome UI.

**Spec:** `docs/superpowers/specs/2026-12-19-five-features-design.md`

## Global Constraints

- No new dependency, crate, pod, npm package or asset; code and strings only. Report the APK, IPA and DMG size delta at the end.
- Every new string is added in the 13 locales of `apps/android/app/src/main/res/values*/strings.xml` (en, ar, de, es, fr, hi, in, ja, ko, pt, ru, tr, vi). iOS and desktop strings are then regenerated with `tool/make_ios_strings.py` and `tool/make_desktop_strings.py`. `tool/check_l10n.py` must pass.
- Read aloud never plays in the background. It stops when the app leaves the screen and when the reader closes. iOS `UIBackgroundModes` may hold `fetch` only.
- User scripts are never fetched from a URL, never run in incognito, and get no `GM_*` API.
- Speeds are 0.75×, 1× and 1.5×.
- Desktop: no swipe gesture, no Docker. Tests are macOS only and run hidden in the background (`CI=true nice -n 10`).
- Android device tests use the Redmi (`ANDROID_SERIAL='adb-4c5b101a-mVNrp9._adb-tls-connect._tcp'`) and the dev flavor only: `connectedDevDebugAndroidTest -Pandroid.testInstrumentationRunnerArguments.class=…`. Never turn the Redmi's Wi‑Fi or data off.
- iOS tests run on the iPhone 17 simulator.
- Commits go on main with no Co-Authored-By trailer. Run the secret scan before every push. No store upload.

## Review Focus

1. **A user script with a syntax error, or one that throws.** Other scripts and the page keep working. Covered by a test in Task 2.
2. **A URL with a port, IDN host or query string against `*://*.example.com/*`.** A match pattern matches the host and its subdomains, and nothing else. Covered by Task 2 tests.
3. **A procedural rule on a site the user turned protection off for.** Nothing is hidden. Covered by Task 1 tests.
4. **Reader text with entities, `<script>`, or a 10 000-character paragraph.** Speech gets clean text in chunks of at most 1000 chars. Covered by Task 3 tests.
5. **A vertical page scroll that starts on the bar, or a tap on the address field.** Neither switches tabs. Covered by Task 7's `BarSwipeTest`.

---

### Task 1: Procedural cosmetic filters in the core

**Files:**
- Create: `rust/src/app/procedural.js`
- Modify: `rust/src/app/adblock.rs` (`CosmeticPayload`, `cosmetic()`, `host_script()`)
- Modify: `rust/src/api/dto.rs`, only if `CosmeticPayload` lives there.
- Test: `rust/tests/adblock.rs`
- Device tests:
  - `apps/android/app/src/androidTest/kotlin/com/ctbrowser/MyFiltersTest.kt`
  - `apps/ios/CTBrowserTests/CosmeticsTests.swift`, or the file holding the cosmetic tests.

**Interfaces:**
- Produces: `CosmeticPayload.procedural: Vec<String>`, the JSON strings from `UrlSpecificResources.procedural_actions` of the main and user engines, sorted and deduplicated.
- `host_script(url)` is non-empty when `procedural` is non-empty. It appends `(function(){var R=<json array of the JSON strings>;` then the runner source and `})();`.

- [ ] **Step 1: Write failing tests** in `rust/tests/adblock.rs`.
  - `procedural_rules_reach_the_host_script`:
    - My filters `example.com##div:has-text(Sponsored)`.
    - `host_script("https://example.com/")` contains `has-text` and `Sponsored`.
  - `procedural_rules_follow_the_cosmetic_switch`: with cosmetic off, `host_script` is `""`.
  - `procedural_rules_skip_excepted_sites`: with the site's protection off, `host_script` is `""`.
- [ ] **Step 2: Run** `cd rust && cargo test --test adblock procedural`. Expected: FAIL.
- [ ] **Step 3: Implement.**
  - Collect `res.procedural_actions` and `mine.procedural_actions` in `cosmetic()`.
  - Write `procedural.js`, about 6 KB, by hand. It reads `R` and parses each item as `{selector:[{type,arg}], action:{type,arg}|null}`. Operators:
    - `css-selector`: `querySelectorAll`, or `matches` when chained;
    - `has-text`: substring, or `/re/flags`;
    - `matches-attr`, `matches-css`, `matches-css-before`, `matches-css-after`, `matches-path`, `min-text-length`, `upward` (a number or a selector), `xpath`.
  - `:has` and `:not` arrive as css-selector text, so `matches` handles them.
  - Actions:
    - `null` hides with `style.setProperty('display','none','important')`;
    - `remove`, `style` (cssText append), `remove-attr`, `remove-class`.
  - Apply at `DOMContentLoaded`. Re-apply from a `MutationObserver` on `documentElement`, throttled to one run per 300 ms.
  - Wrap each rule in try/catch, so a bad rule drops only itself.
- [ ] **Step 4: Run** `cargo test --test adblock`. Expected: PASS.
- [ ] **Step 5: Android device test.** Add `aProceduralRuleHidesAnElement` to `MyFiltersTest`:
  - FixtureServer page `<div id=a>Sponsored</div><div id=b>News</div>`;
  - My filters `<fixture host>##div:has-text(Sponsored)`;
  - `#a` computed display is `none`; `#b` is not.
  - Watch it fail with the runner disabled (return `""`), then pass.
- [ ] **Step 6: iOS test.** The same case in the cosmetics test file. Expected: PASS on the iPhone 17 simulator.
- [ ] **Step 7: Commit** `feat(core): procedural cosmetic filters in the host script`.

### Task 2: User scripts in the core

**Files:**
- Create:
  - `rust/src/infra/sqlite/migrations/0007_user_scripts.sql`
  - `rust/src/infra/sqlite/script_repo.rs`
  - `rust/src/app/user_scripts.rs`
  - `rust/src/api/scripts.rs`
  - `rust/tests/user_scripts.rs`
- Modify:
  - `rust/src/infra/sqlite/mod.rs`: `MIGRATIONS` and `SCHEMA_VERSION = 7`.
  - The context struct that holds `my_filters`, to add `scripts`.
  - `rust/src/api/mod.rs`
  - `rust/src/platform/dispatch.rs`: `METHODS` and `route`.
  - `rust/tests/dispatch.rs`

**Interfaces (core calls, JSON):**
- `scripts.list` → `[UserScript]`, where `UserScript = {id: i64, name: String, matches: [String], excludes: [String], run_at: "start"|"end", enabled: bool, source: String}`.
- `scripts.save {id?: i64, source}` → `UserScript`. Returns `InvalidInput` when the header has no `@match` and no `@include`. Re-parses the header on each save.
- `scripts.setEnabled {id, enabled}` → `null`.
- `scripts.delete {id}` → `null`.
- `scripts.forUrl {url}` → `String`:
  - `""` when nothing could match the URL's scheme and host;
  - otherwise one source for document start.
  - Each script becomes `(function(){try{<guard>…}catch(e){console.error(e)}})();`, where the guard re-checks `location.href` against the script's patterns as JS RegExps built in Rust.
  - `end` scripts run inside a `DOMContentLoaded` listener, or at once when `document.readyState!=='loading'`.

**Table:**

```sql
CREATE TABLE user_scripts(
  id INTEGER PRIMARY KEY,
  source TEXT NOT NULL,
  enabled INTEGER NOT NULL DEFAULT 1,
  created_ms INTEGER NOT NULL
)
```

The header fields are parsed on read, not stored.

**Matching:**
- Chrome match patterns `scheme://host/path`:
  - scheme `*` means `http` or `https`;
  - host `*` means any host; `*.x.com` means `x.com` and its subdomains;
  - `*` in the path is a wildcard; `<all_urls>` means http and https.
- `@include` and `@exclude` are globs over the whole URL, with `*` as the only wildcard.
- The query string is part of the path.
- The port is ignored by the host part.

- [ ] **Step 1: Write failing tests** in `rust/tests/user_scripts.rs`:
  - `header_fields_are_read`: name, matches, excludes and run_at from a `==UserScript==` block. `document-idle` gives `end`; no `@run-at` gives `end`.
  - `save_without_match_is_refused`: returns `InvalidInput`.
  - `match_patterns`:
    - `*://*.example.com/*` matches `https://example.com/`, `http://a.b.example.com:8080/x?q=1`;
    - it does not match `https://notexample.com/`, `https://example.com.evil.net/`, `ftp://example.com/`.
  - `include_globs_and_excludes`: an `@exclude-match` wins over a match.
  - `for_url_wraps_each_script`: two scripts give two `try{` blocks. A disabled script is absent. A non-matching host gives `""`.
  - `end_scripts_wait_for_the_dom`: the output contains `DOMContentLoaded` for an `end` script only.
  - `scripts_survive_a_reopen`: save, reopen the store, list.
- [ ] **Step 2: Run** `cargo test --test user_scripts`. Expected: FAIL (module missing).
- [ ] **Step 3: Implement** the migration, repo, service and API, following `bookmark_repo.rs` / `app/bookmarks.rs` / `api/bookmarks.rs`. Add the five methods to dispatch and to `rust/tests/dispatch.rs`.
- [ ] **Step 4: Run** `cargo test` (the whole core). Expected: PASS, including `every_method_routes_and_answers_json`.
- [ ] **Step 5: Commit** `feat(core): user scripts stored, matched and wrapped per URL`.

### Task 3: Speech chunks in the core

**Files:**
- Create: `rust/src/app/speech.rs`, `rust/tests/speech.rs`
- Modify: `rust/src/api/` (a `reader` module, or `scripts.rs` if no better home), dispatch, `rust/tests/dispatch.rs`

**Interfaces:**
- `reader.speechChunks {html}` → `[String]`.
- Rust: `ct_core::app::speech::chunks(html: &str) -> Vec<String>`.

Paragraph breaks come from closing `p`, `h1`–`h6`, `li`, `blockquote`, `pre`, `figcaption`, `td` and `div` tags, and from `<br>`. The contents of `script`, `style`, `noscript` and `svg` are dropped. Entities are decoded (named basics and numeric). Whitespace is collapsed. A chunk holds at most 1000 chars and splits at `. ! ? 。` and then at a space.

- [ ] **Step 1: Failing tests**:
  - `paragraphs_become_chunks`;
  - `entities_are_decoded` (`&amp; &#8217; &#x2014; &nbsp;`);
  - `scripts_and_styles_are_silent`;
  - `long_paragraph_splits_under_1000_at_sentences`;
  - `empty_html_gives_nothing`.
- [ ] **Step 2: Run** `cargo test --test speech`. Expected: FAIL.
- [ ] **Step 3: Implement** a single-pass tag scanner, with no new crate.
- [ ] **Step 4: Run** `cargo test`. Expected: PASS.
- [ ] **Step 5: Commit** `feat(core): speech chunks from reader HTML`.

### Task 4: Android user scripts

**Files:**
- Modify:
  - `apps/android/app/src/main/kotlin/com/ctbrowser/browser/HostScripts.kt`: incognito-aware; adds `CtCore.call("scripts.forUrl")` output next to the host script for normal tabs; reset when scripts change.
  - `adblock/AdblockScreens.kt`: a "My scripts" row next to My filters.
  - `values*/strings.xml`
- Create:
  - `apps/android/app/src/main/kotlin/com/ctbrowser/adblock/MyScriptsScreen.kt`. It lists scripts with a switch each. A tap opens an editor (the same editor pattern as `MyFiltersScreen`) with Save and Delete. "Add script" opens the editor with a template header. "Import .user.js file" uses `ACTION_OPEN_DOCUMENT` and reads the file as text, rejecting anything over 1 MB.
  - `apps/android/app/src/androidTest/kotlin/com/ctbrowser/UserScriptsTest.kt`

**New strings** (13 locales):
- `my_scripts` "My scripts"
- `my_scripts_summary` "Your own scripts for the sites you choose"
- `add_script` "Add script"
- `import_user_js` "Import .user.js file"
- `no_scripts_yet` "No scripts yet"
- `script_needs_match` "Add a @match or @include line to choose its sites"
- `scripts_not_in_incognito` "Scripts run in normal tabs only, never in incognito"

- [ ] **Step 1: Failing device tests** in `UserScriptsTest`:
  - `aScriptRunsOnItsSite`:
    - save `// ==UserScript==\n// @match http://<fixture host>/*\n// ==/UserScript==\ndocument.documentElement.dataset.us='1'`;
    - load the fixture; `dataset.us == "1"`.
  - `aScriptSkipsOtherPathsAndIncognito`: an `@match` on `/a*` does not run on `/b`, and does not run in an incognito tab.
  - `aDisabledScriptDoesNotRun`.
  - `aThrowingScriptLeavesTheNextOneRunning`.
- [ ] **Step 2: Run** `connectedDevDebugAndroidTest` with `class=com.ctbrowser.UserScriptsTest`. Expected: FAIL.
- [ ] **Step 3: Implement** the injection, the screen and the strings.
- [ ] **Step 4: Run** the test again, plus `MyFiltersTest` and `IncognitoTest`. Expected: PASS.
- [ ] **Step 5: Commit** `feat(android): my scripts, per site and never in incognito`.

### Task 5: Android read aloud

**Files:**
- Modify:
  - `apps/android/app/src/main/kotlin/com/ctbrowser/browser/Reader.kt` (`ReaderScreen`): a play/pause button and a speed button (cycles 1× → 1.5× → 0.75×) in its bar.
  - `BrowserActivity.onStop`: stop speech.
  - `AndroidManifest.xml`: `<queries><intent><action android:name="android.intent.action.TTS_SERVICE"/></intent></queries>`, which binding needs from API 30.
  - `values*/strings.xml`
- Create:
  - `apps/android/app/src/main/kotlin/com/ctbrowser/browser/ReadAloud.kt`. It wraps `TextToSpeech`: `start(chunks: List<String>, lang: String?)`, `pause()`, `stop()`, `speed: Float`, and `available: Boolean` (false when init fails or no engine). It queues with `QUEUE_ADD`, and pause remembers the chunk index.
  - `apps/android/app/src/androidTest/kotlin/com/ctbrowser/ReadAloudTest.kt`

**New strings:** `read_aloud` "Read aloud", `pause_reading` "Pause reading", `reading_speed` "Reading speed".

- [ ] **Step 1: Failing device tests**:
  - `readerShowsReadAloudWhenAnEngineExists`: opens the reader on the article fixture. Asserts the button is visible when `TextToSpeech` initialises with SUCCESS, else gone.
  - `closingTheReaderStopsSpeech`: start, close, then `isSpeaking == false` within 1 s.
  - `speedCycles`: 1 → 1.5 → 0.75 → 1.
- [ ] **Step 2: Run.** Expected: FAIL.
- [ ] **Step 3: Implement.** Chunks come from `reader.speechChunks`; the title is spoken first. The language comes from `Article.lang`, falling back to the device locale when unavailable.
- [ ] **Step 4: Run** with `ReadingTest`. Expected: PASS.
- [ ] **Step 5: Commit** `feat(android): read aloud in reader mode`.

### Task 6: Android background filter update

**Files:**
- Create:
  - `apps/android/app/src/main/kotlin/com/ctbrowser/adblock/FilterUpdateJob.kt`: a `JobService`, with `companion fun schedule(context)`, `JOB_ID = 4201`, period 24 h, `NETWORK_TYPE_ANY`, `setRequiresBatteryNotLow(true)` and `setPersisted(false)` (no boot permission). It schedules only when no pending job has the same period.
  - `apps/android/app/src/androidTest/kotlin/com/ctbrowser/FilterUpdateJobTest.kt`
- Modify:
  - `AndroidManifest.xml`: `<service android:name=".adblock.FilterUpdateJob" android:permission="android.permission.BIND_JOB_SERVICE" android:exported="false"/>`.
  - `FilterUpdateCoordinator.update(force, done: (() -> Unit)? = null)`: `done` runs after the run on the worker, and also when a run is already going.
  - `CtApp`: calls `FilterUpdateJob.schedule` after the first frame path, where the engine starts.

`onStartJob` calls `graph.adblock` filters `update(force = false) { jobFinished(params, false) }` and returns true. `onStopJob` returns true.

- [ ] **Step 1: Failing tests**:
  - `theJobIsScheduledDaily`: after launch, `JobScheduler.getPendingJob(4201)` has `intervalMillis == 24h`, `networkType == NETWORK_TYPE_ANY` and `isRequireBatteryNotLow`.
  - `theJobRunsTheUpdate`: runs the job with `adb shell cmd jobscheduler run -f com.ctbrowser.dev 4201` from the test (UiAutomation shell) and waits for `CT_FILTERS` in logcat, or for the planned count from a fixture.
- [ ] **Step 2: Run.** Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run.** Expected: PASS.
- [ ] **Step 5: Commit** `feat(android): daily background update of the filter lists`.

### Task 7: Android bar swipe

**Files:**
- Create:
  - `apps/android/app/src/main/kotlin/com/ctbrowser/browser/BarSwipe.kt`: `object BarSwipe { enum class Action { NEXT, PREVIOUS, SWITCHER }; fun decide(dx: Float, dy: Float, barAtBottom: Boolean, distance: Float): Action? }`, with the same rule as iOS `BarSwipe.swift`: 48 dp sideways and twice the vertical move.
  - `apps/android/app/src/test/kotlin/com/ctbrowser/browser/BarSwipeTest.kt`
  - `apps/android/app/src/androidTest/kotlin/com/ctbrowser/BarSwipeDeviceTest.kt`
- Modify:
  - The address bar view in `BrowserActivity.buildUi`: an `onInterceptTouchEvent` or touch listener that never consumes a tap and never consumes a drag that starts in the focused field.
  - `BrowserActivity`: `barSwiped(action)` mirrors iOS `barSwiped`. It moves to the next or previous tab of the same kind in list order, slides the page 30 % in 200 ms (skipped when animations are off), plays a light haptic through the existing haptics switch, and gives a 12 dp bounce at either end.

- [ ] **Step 1: Failing unit test** `BarSwipeTest`, with the same cases as iOS `BarSwipeTests.swift`, run by `./gradlew :app:testDevDebugUnitTest --tests '*BarSwipeTest'`. Expected: FAIL.
- [ ] **Step 2: Implement `BarSwipe.decide`.** Run. Expected: PASS.
- [ ] **Step 3: Failing device test** `BarSwipeDeviceTest`:
  - with two tabs, a left swipe across the bar activates the second;
  - a tap on the bar focuses the field and keeps the tab;
  - a swipe on the last tab keeps it.
- [ ] **Step 4: Implement the wiring.** Run with `TabsTest` and `OmniboxKeysTest`. Expected: PASS.
- [ ] **Step 5: Commit** `feat(android): swipe the address bar to switch tabs`.

### Task 8: iOS user scripts, read aloud and background refresh

**Files:**
- Modify:
  - `apps/ios/CTBrowser/Adblock/Cosmetics.swift`: `prepare(_:for:incognito:)` appends `scripts.forUrl` to the host script for normal tabs; every caller passes the tab's incognito flag.
  - The ad blocking settings screen: a "My scripts" row.
  - `apps/ios/CTBrowser/Screens/ReaderScreen.swift`: a play/pause item and a speed item in the nav bar.
  - `AppDelegate`: register `com.ctbrowser.filters` in `didFinishLaunching`; schedule a `BGAppRefreshTaskRequest` (earliest 12 h) on entering the background.
  - `apps/ios/project.yml`: `UIBackgroundModes: [fetch]`, `BGTaskSchedulerPermittedIdentifiers: [com.ctbrowser.filters]`.
  - The `testNoBackgroundModes` test, which becomes "fetch only".
- Create:
  - `apps/ios/CTBrowser/Screens/MyScriptsScreen.swift`: a list, `UISwitch` per row, editor, template, import via `UIDocumentPickerViewController` for `.javascript` / `.plainText`, 1 MB cap.
  - `apps/ios/CTBrowser/Browser/ReadAloud.swift`: `AVSpeechSynthesizer`. The voice comes from `AVSpeechSynthesisVoice(language:)`, with rate × speed. The audio session is `.playback` / `.spokenAudio` only while speaking and is deactivated on stop. Speech stops on `didEnterBackground` and `viewWillDisappear`.
  - `apps/ios/CTBrowserTests/UserScriptsTests.swift`, `ReadAloudTests.swift`, `BackgroundRefreshTests.swift`

The background task runs `FilterUpdater().run(force: false)`, then reschedules itself, and its expiration handler cancels the run. If the content-rule identifier does not change after a core rebuild, the next start compiles the rules through the existing `AdblockService` path; that check is in Step 3.

- [ ] **Step 1: Failing tests**:
  - the user-script cases of Task 4 against `LocalServer` (runs, other path, incognito, disabled, throwing);
  - `readerOffersReadAloud`;
  - `speechStopsWhenTheReaderCloses`;
  - `speedCycles`;
  - `onlyFetchBackgroundMode`;
  - `filtersTaskIsPermitted`.
- [ ] **Step 2: Run** `xcodebuild test` on the iPhone 17 simulator for these classes. Expected: FAIL.
- [ ] **Step 3: Implement.** Regenerate strings with `python3 -I tool/make_ios_strings.py`. Check that a core rebuild in the background leads to a content-rule recompile at next start: read `AdblockService` and record a ruling.
- [ ] **Step 4: Run** these classes plus `CosmeticsTests`, `ReaderTests` (or the file holding them) and `BrandTests`. Expected: PASS.
- [ ] **Step 5: Commit** `feat(ios): my scripts, read aloud and background filter refresh`.

### Task 9: Desktop user scripts, read aloud and the 6-hour update

**Files:**
- Modify:
  - `apps/desktop/src-tauri/src/pagekit.rs`: `page_scripts(url, post, incognito)` appends `scripts::for_url` under the same `guard()` for normal tabs; all callers pass the tab's incognito flag.
  - `apps/desktop/ui/src/screens/adblock.ts`: a "My scripts" section like `myFilters()`, with a list, switches, a textarea editor and an import button (`<input type=file accept=".js">`, 1 MB cap). It uses `core("scripts.list")` and the other calls.
  - `apps/desktop/src-tauri/src/tabs.rs` / `commands.rs`: a command `reader_speech(tab) -> Vec<String>` from the tab's `Reading` article via `speech::chunks`.
  - `apps/desktop/ui/src/toolbar.ts`: when reading, show a read-aloud button and a speed button. It uses `speechSynthesis` with `SpeechSynthesisUtterance` per chunk, `lang` from the article, and `rate` = speed. The buttons are hidden when `'speechSynthesis' in window` is false or `getVoices()` stays empty after `voiceschanged` or 1 s. Speech stops on reader exit, tab switch and window blur.
  - `apps/desktop/src-tauri/src/updater.rs` or startup: a thread that sleeps 6 h, then calls `run(app, false)`, in a loop.
  - Strings: `python3 -I tool/make_desktop_strings.py`.
- Test:
  - Rust unit tests in `pagekit.rs`: `page_scripts` includes the user script for a normal tab and not for incognito.
  - A UI test if the chrome has a test runner; otherwise a ruling.
  - The desktop e2e through `tool/desktop_e2e.sh`, hidden: the user script runs on a fixture page, and a procedural rule hides an element.

- [ ] **Step 1: Failing tests** in pagekit: `user_scripts_join_normal_tabs_only`. Plus the e2e cases.
- [ ] **Step 2: Run** `cd apps/desktop/src-tauri && cargo test pagekit`. Expected: FAIL.
- [ ] **Step 3: Implement.** Check `speechSynthesis` in the WKWebView chrome with a one-off log; if it is missing, record a ruling and hide the control.
- [ ] **Step 4: Run** `cargo test`, the UI type check (`npm run check` or the project's script), and the hidden e2e. Expected: PASS.
- [ ] **Step 5: Commit** `feat(desktop): my scripts, read aloud and a 6-hour list update`.

### Task 10: Docs, checks, size, push

**Files:**
- `docs/06-mobile-app.md`, `docs/01-architecture.md` and `docs/09` sections that list features:
  - My scripts;
  - read aloud;
  - the background job;
  - bar swipe on Android;
  - procedural filters.

  Write them in Indonesian, as those docs are.
- `docs/08-timeline.md`: tick B2 (procedural), B6 (user scripts) and B7 (background update).

- [ ] **Step 1: Run** `tool/check.sh android`, `tool/check.sh ios` (or the project's iOS check), the desktop check, and `python3 -I tool/check_l10n.py`. Expected: all ok.
- [ ] **Step 2: Measure the size.** Compare the arm64 APK with 2888 KB, and the DMG with ≤ 4,000,000 B. Note the IPA size.
- [ ] **Step 3: Commit the docs**, run the secret scan, and push main.
