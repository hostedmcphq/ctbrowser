# Five features without a bigger app: design

Owner request (19 December 2026): add features that do not grow the app. The owner picked all
five proposals and approved this design as written ("ok sudah benar").

## Intent

More reasons to keep CTBrowser installed, at no cost in download size. Each feature uses an
OS API or the existing Rust core; no new library, crate or asset.

## Goals

1. **Read aloud** in reader mode (Android, iOS, macOS desktop).
2. **Filter lists update in the background** (Android, iOS; desktop while open).
3. **Procedural cosmetic filters** (`:has-text` and friends) on every platform.
4. **Swipe the address bar to switch tabs** (Android, iOS).
5. **User scripts per site** (Android, iOS, macOS desktop).

## Non-goals and anti-goals

- No new dependency of any kind. The APK, IPA and DMG grow by code and strings only; each
  release reports the size delta.
- Read aloud does not play in the background. iOS would need the `audio` background mode, which
  App Review rejected under 2.5.4 on 19 December 2026.
- User scripts are never fetched from a URL (App Review 2.5.2, code downloaded at run time).
- User scripts never run in incognito tabs.
- No GM_* APIs.
- No swipe on desktop: it has a tab strip, and two-finger swipe is back and forward.

## Approaches

- **Procedural filters.** Chosen: the Rust core adds the procedural rules and a small runner to
  `host_script()`, which every platform already injects at document start. Rejected: a native
  runner per platform, which is three copies of the same logic.
- **User scripts.** Chosen: stored and matched in the Rust core, injected by each platform next
  to the host script. Rejected: platform-only storage, which gives three formats and no shared
  tests.
- **Background update.** Chosen: OS schedulers (`JobScheduler`, `BGAppRefreshTask`). Rejected:
  WorkManager, a new dependency.

## Design

### 1. Read aloud

- A play/pause control in reader mode.
- Speeds 0.75×, 1× and 1.5×.
- The voice follows the page language.
- Reading stops when the app leaves the screen, and when the reader closes.
- Engines:
  - Android: `TextToSpeech`.
  - iOS: `AVSpeechSynthesizer`.
  - macOS desktop: the WebKit `speechSynthesis` API in the reader view. If that is missing in
    WKWebView, the builder reports it rather than adding a crate.
- When no voice or engine is available, the control is hidden.

### 2. Background filter update

- **Android:**
  - A `JobService` scheduled with `JobScheduler`, about once a day, on any network.
  - It runs the same due-and-download path as app start: Rust decides what is due and
    validates it (ADR-26).
- **iOS:**
  - `BGAppRefreshTask` downloads the due lists.
  - WebKit content rules are recompiled at the next app start, since compiling may exceed the
    background time.
  - `UIBackgroundModes` gains `fetch` and nothing else. `testNoBackgroundModes` changes to
    "fetch only" (my call: background refresh is the declared use).
- **Desktop:** checks every 6 hours while the app is open.

### 3. Procedural cosmetic filters

- `adblock-rust` 0.13.5 returns `procedural_actions` in `url_cosmetic_resources`; the core
  ignores them today.
- `AdblockService::host_script()` adds them, JSON-encoded, with an embedded runner script.
- **Operators:** `:has-text`, `:has`, `:upward`, `:matches-css` (and `-before`/`-after`),
  `:xpath`, `:min-text-length`, `:not`, `:matches-path`.
- **Actions:** hide (default), `:remove()`, `:style()`, `:remove-attr()`, `:remove-class()`.
- A `MutationObserver` re-applies the rules, throttled.
- The rules follow the existing cosmetic switch, the site exceptions and `generichide`.
- The runner is a single file under `rust/`, included with `include_str!`, written for this
  project (not copied). Budget: about 6 KB.

### 4. Swipe to switch tabs

- A horizontal swipe on the address bar moves to the next or previous tab on the same side
  (normal or incognito), in tab strip order.
- A short slide animation and a light haptic, which follows the haptics switch.
- A vertical scroll or a tap is never taken for a swipe.
- Nothing happens at the first or last tab, apart from a small bounce.

### 5. User scripts

- **Where:** Settings › "My scripts", next to My filters on each platform.
- **Adding a script:** paste one or import a `.user.js` file.
- **The `==UserScript==` header:** `@name`, `@match`, `@exclude-match`, `@include` (glob) and
  `@run-at` are read: `document-start`, or `document-end` (the default, and `document-idle`
  is treated the same way).
- **Each script** has an on/off switch, edit, and delete.
- **Storage:** a new SQLite table in the Rust core.
- **Matching:** Chrome match patterns, run in Rust. A core call returns the combined source
  for a URL, each script wrapped in its own `try` and in a function scope.
- **Injection:** the platforms add it next to the host script, in normal tabs only.

## Constraints

- 13 languages for every new string.
- Device tests run on the Redmi with the dev flavor.
- iOS tests run on the iPhone 17 simulator; desktop tests stay macOS only.
- Commits go on main, without a Claude trailer.

## Left to the builder

- Exact UI placement within each existing screen, following each platform's existing patterns.
- Throttle values, and the job's exact period.
- Test names.
