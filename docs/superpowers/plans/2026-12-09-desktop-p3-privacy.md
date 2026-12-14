# Desktop P3: Privacy and Site Control — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Give the desktop app the phones' privacy and site controls:
- Site settings (defaults for every site, and per site: ads, JavaScript, pop-ups, sound, images, user agent, camera, microphone, location), enforced by each engine;
- Always use secure connections (HTTPS-first) with its warning page;
- Do Not Track, Global Privacy Control and Block WebRTC;
- the privacy report of a page;
- Block element (the picker);
- Safe Browsing where the engine has it.

This is phase P3 of the approved parity design.

**Architecture:**
- **One decision per navigation.** Every engine already asks `pagekit::decide` for each main-frame navigation. P3 adds what the page about to load may do: a pure `site_policy::Policy` read from the core (`sites.sitePermission`, the site's user agent, Settings, the network's cost). Each engine applies it before the page's first script runs.
- **Pure Rust first.** `site_policy.rs`, `https_first.rs`, `privacy.rs` and `picker.rs` hold the rules and are unit tested. Engine files only apply them.
- **What the chrome draws:** Site settings and the privacy report are screens (`ctbrowser://site-settings`, `ctbrowser://privacy/<url>`), the HTTPS warning is a status page (`problem`), and the picker's panel is a sheet in the overlay.
- **Page scripts:** GPC, Do Not Track, `no_webrtc.js` and the macOS mute script are document-start scripts in every frame. `picker.js` runs only when the person asks for it.

**Tech Stack:**
- Tauri 2.13 multiwebview, wry 0.58;
- Rust; objc2 0.6 (AppKit, WebKit, Foundation), block2;
- webkit2gtk 3.1, webview2-com 0.39, windows 0.62;
- TypeScript Web Components;
- Android's `no_webrtc.js` and `picker.js` (one source with the phones, `include_str!`).

**Spec:** `docs/superpowers/specs/2026-12-09-desktop-chrome-ui-design.md`, Part 2, "Privacy and site control" rows marked P3.

Android sources are the behaviour and copy reference:
- `settings/SiteSettings.kt` (both screens), `settings/SettingsScreen.kt` (`privacy()`);
- `browser/TabWebViews.kt` (`applySite`, `applyImages`, `upgrade`, `httpsFailed`, `GPC_JS`, `DO_NOT_TRACK_JS`, the `DNT` and `Sec-GPC` headers);
- `browser/PrivacyReport.kt`, `browser/ElementPicker.kt`, `browser/ImagePolicy.kt`, `browser/ProblemPage.kt` (`noHttps`).

iOS counterparts are used where they are closer to WebKit: `TabWebViews.swift` (`applySite`, `applyRules`, `upgrade`), `ImageRules.swift`, `PrivacyScripts.swift`, `ElementPicker.swift`, `PrivacyReportScreen.swift`, `SiteSettingsScreen.swift`.

## Global Constraints

- **Platforms:** macOS first. Write the Linux and Windows code.
  - **Linux:** a task that changes Linux code ends with `nice -n 19 tool/linux_dev.sh` (clippy plus unit tests) on a detached worktree of the task's commit. Start Docker with `open -g -a Docker`; quit it after with `osascript -e 'quit app "Docker"'`.
  - **Windows:** a task that changes `engine/windows.rs`, `pagekit.rs` or other Windows code ends with the `apps/desktop/wincheck` check (`cargo check --target x86_64-pc-windows-msvc`).
  - Both are tested on VMs later.
- **Dependencies:** no new crate in the dependency tree. Turning on more features of a crate already in the tree is fine (`objc2-web-kit`, `windows`, `webkit2gtk`, `gio`); give each one a ledger line. No private Apple API: the Mac App Store comes next.
- **Look:** DESIGN.md tokens, type, icons (Android drawables) and MOTION 2. antislop is active in DURING mode for every UI edit.
- **Text:**
  - UI text comes from Android `strings.xml` exactly, found by `tool/make_desktop_strings.py` from `t("…")` and `tr("…")` calls with literal keys. `python3 -I tool/make_desktop_strings.py --check` passes in every task's tests.
  - New desktop strings only by a ledgered ruling, in `apps/desktop/strings`, in all 13 languages. This plan has one: Task 8's Linux Safe Browsing note.
- **Commands:** every new command is registered in `main.rs`, `build.rs` and `capabilities/chrome.json`.
- **Only what desktop does shows.** A setting the engine cannot honour has no row (as iOS hides Sound and Third-party cookies). Third-party cookies and Protected content have no row on desktop; Location has none on macOS.
- **Privacy:**
  - Site settings are kept per registrable domain in the core and apply in incognito tabs too. Nothing an incognito tab does is saved.
  - The privacy report reads the jar of its own tab kind only (incognito tabs share one non-persistent store on macOS).
  - Nothing new reaches the network: P3 adds no app fetch.
- **e2e:**
  - Hidden and in the background (`nice -n 10 tool/desktop_e2e.sh <modes>`, `run_in_background`).
  - It never writes to the owner's real folders and never touches the owner's system. A mode that changes a setting or a site's row puts it back.
  - New modes go in `e2e/page.rs` (page behaviour) or `e2e/features.rs` (screens). Every task's e2e runs together with `screens menus blocked status schemes`.
  - Fixture hosts: `127.0.0.1` and `localhost` are two different sites on the same fixture server.
- **Size:** keep it flat. Baseline after P2: DMG 3,882,039 B, binary 8,615,248 B. The DMG budget is 4,000,000 B, so P3 and P4 share about 118 KB. Task 8 reports the delta; a task that would add more than 30 KB to the DMG gets a ledger line first.
- **Commits:** local on `native-apps`, one or more per task, with the session's attribution trailer. No push, no merge.

## Review Focus

1. **A site's setting holds from the page's first script and never leaks to the next site in the same tab.** Going from a site with JavaScript blocked to another site runs that site's scripts; Back returns to no scripts. Task 1 e2e: `127.0.0.1` blocked, a link to `localhost`, then Back.
2. **HTTPS-first never strands a page.** An http-only site shows the warning (not a bare error) and Continue opens it over http for the rest of the run; a local name, an IP address, an address with a port, and an offline network are never upgraded or blamed on the site. Task 4 unit tests on `https_first::upgrade` and `https_first::failed`, and e2e `httpsfirst`.
3. **A changed site setting reaches every open tab of that site, and only those.** Leaving the site's screen reloads its tabs; Reset all sites returns every tab to the defaults on its next load. Task 3 e2e: two tabs on `127.0.0.1`, one on `localhost`; only the first two reload.
4. **A page cannot drive the picker or the report.** A `picker` message with a wrong or missing token, or one sent while no session is open, changes nothing; a rule is stored only on the person's Block; the report's deletes act on the report's own site, also after its tab moved on. Task 7 unit test `a_forged_pick_changes_nothing`; Task 6 e2e deletes after the opener navigated.
5. **Privacy scripts reach every frame, and switching them off needs no restart.** GPC, Do Not Track and no WebRTC hold in an iframe of another origin; after the switch goes off, the next page has `RTCPeerConnection` again. Task 5 e2e: a page with an iframe on the other fixture host.

---

### Task 1: Site policy per navigation (JavaScript, pop-ups, user agent)

**Files:**
- Create: `src-tauri/src/site_policy.rs`
- Modify: `main.rs` (module), `engine/macos/nav.rs`, `engine/macos/mod.rs`, `engine/linux/nav.rs`, `engine/linux.rs`, `engine/windows.rs`, `wincheck/ct_core_stub/src/lib.rs`, `e2e/fixture.rs`, `e2e/page.rs`
- Test: `site_policy.rs` unit tests, e2e mode `sitepolicy`

**Interfaces:**
- Produces:
  - `pub struct Policy { pub javascript: bool, pub popups: bool, pub user_agent: Option<String> }` (`Debug, Clone, PartialEq, Eq`). `Policy::default()` is JavaScript on, pop-ups off, no user agent: what a page that is not on the web gets.
  - `pub fn site_policy::for_url(url: &str) -> Policy`: reads `ct_core::api::sites::site_permission` (Javascript, Popups) and the site's `user_agent` (`get_site_settings`). Pop-ups are on only for `Allow`.
  - `pub fn site_policy::user_agent(choice: &str, presets: &serde_json::Value) -> Option<String>`: `""` and `desktop` give `None` (the desktop's own), `iphone` and `android` the core's presets, `custom:<text>` the text.
  - Task 2 adds `sound` and `images` to `Policy`.

**Behaviour:**
- Each engine applies the policy in its main-frame navigation decision, after `Decision::Allow`, before the load goes on:
  - **macOS:** `CtNavigation` implements `webView:decidePolicyForNavigationAction:preferences:decisionHandler:` and sets `preferences.allowsContentJavaScript`; `configuration.preferences.javaScriptCanOpenWindowsAutomatically`; `customUserAgent`. A changed user agent starts the navigation again once (a load already asked for keeps the old string), as the filter lists do.
  - **Linux:** the view's `WebKitSettings`: `enable-javascript`, `javascript-can-open-windows-automatically`, `user-agent` (the view's first string is kept for `None`).
  - **Windows:** `IsScriptEnabled` and `ICoreWebView2Settings2::UserAgent`; when either changes, `NavigationStarting` cancels and navigates again once. `NewWindowRequested` without `IsUserInitiated` is refused unless pop-ups are allowed.
- Frames follow the page: the policy is the top page's site's.
- **Third-party cookies** (ruling for the ledger): no engine can set them per site, so there is no row. macOS: WebKit blocks them itself. Linux: both cookie managers get the accept policy `NoThirdParty` when the engine starts. Windows: WebView2's default stays (it has no switch for them).
- The app's own evaluations (find, favicon, reader check) are not page scripts; where the engine stops them too, their features do nothing on that page.

- [ ] **Step 1: Write the failing tests** in `site_policy.rs`:
  - `the_desktop_choice_is_the_browser_s_own`: `user_agent("", p)` and `user_agent("desktop", p)` are `None`.
  - `presets_and_custom_strings`: `iphone` and `android` give the presets; `custom:Foo/1.0` gives `Foo/1.0`; `custom:` and an unknown name give `None`.
  - `a_page_off_the_web_gets_the_defaults`: `for_url("about:blank")` and `for_url("file:///x")` equal `Policy::default()`.
- [ ] **Step 2: Run** `cargo test site_policy`. Expected: FAIL (module missing).
- [ ] **Step 3: Implement** `site_policy.rs`, then the three engines.
- [ ] **Step 4: e2e `sitepolicy`** (macOS).
  - Fixture `/policy.html`: a script sets `document.title = "js"`, calls `window.open("/popup.html")` at load and writes the result (`opened` or `refused`) into `#popup`; `<noscript>` holds `no script`; a link goes to the same page on the other host.
  - Defaults: title `js`, `#popup` says `refused`.
  - `127.0.0.1` with JavaScript Block: the title stays the fixture's own and no tab opened. The link to `localhost` runs the script (title `js`). Back: no script again.
  - Pop-ups Allow for `127.0.0.1`: `#popup` says `opened`, and one more tab exists.
  - User agent `android` for `127.0.0.1`: `navigator.userAgent` is the core's Android preset there and the default on `localhost`.
  - The rows are reset at the end.
- [ ] **Step 5: Run** `cargo test`, `npm test`, the strings check, e2e `sitepolicy screens menus blocked status schemes`, then the Linux check and wincheck. Expected: PASS.
- [ ] **Step 6: Commit** `feat(desktop): site policy per navigation`.

### Task 2: Sound and images

**Files:**
- Create: `src-tauri/src/network_cost.rs`, `src-tauri/src/pagekit/mute.js`
- Modify: `site_policy.rs`, `pagekit.rs`, `main.rs` (`settings_applied`), `engine/macos/mod.rs` (the image list), `engine/macos/nav.rs`, `engine/linux/nav.rs`, `engine/windows.rs`, `Cargo.toml` (`windows` feature `Networking_Connectivity`, if not on), `e2e/fixture.rs`, `e2e/page.rs`
- Test: `site_policy.rs`, `pagekit.rs` unit tests, e2e mode `sitemedia`

**Interfaces:**
- Consumes: `Policy`, `for_url` (Task 1).
- Produces:
  - `Policy` gains `pub sound: bool` and `pub images: bool` (both `true` by default).
  - `pub fn site_policy::images_allowed(state: PermissionState, expensive: bool) -> bool`: `Block` no, `Allow` yes, `Default` (Only on Wi-Fi) yes unless the network is expensive.
  - `pub fn network_cost::expensive() -> bool` and `pub fn network_cost::start(app: &AppHandle)`. macOS: Network.framework's path monitor (`nw_path_is_expensive` or `nw_path_is_constrained`), through `extern "C"` and block2. Linux: `gio::NetworkMonitor` `network-metered`. Windows: `NetworkInformation` connection cost other than `Unrestricted`. In the e2e build `network_cost::set(bool)` replaces the monitor.
  - `pub fn pagekit::frame_scripts(url: &str) -> Vec<String>`: document-start scripts for every frame. Task 2 puts `mute.js` there when the page's sound is blocked (macOS only); Task 5 adds the privacy scripts.

**Behaviour:**
- **Images:**
  - macOS: one rule list `images-v1` (iOS `ImageRules.source`), compiled once in the engine's store, added to the tab's controller with the filter lists while the page's images are blocked. A change starts the navigation again once.
  - Linux: `WebKitSettings` `auto-load-images`.
  - Windows: `WebResourceRequested` answers image requests (`COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE`) with an empty response while the tab's page has images blocked.
  - `data:` images stay (they use no network).
  - A change of the Images setting or of the network's cost holds from each page's next load.
- **Sound:**
  - Linux: `webkit_web_view_set_is_muted`. Windows: `ICoreWebView2_8::IsMuted`.
  - macOS has no public mute: `mute.js` mutes every media element when it starts or changes its volume, and suspends each `AudioContext` the page makes or resumes.
  - Ruling for the ledger: the spec says "by pausing media"; the page is muted instead, as Android (`setAudioMuted`), so a silent video keeps playing.
  - The tab strip's audio icon does not show for a muted page.

- [ ] **Step 1: Write the failing tests.**
  - `site_policy.rs` `images_follow_the_site_then_the_network`: `(Block, false)` false; `(Allow, true)` true; `(Default, true)` false; `(Default, false)` true.
  - `pagekit.rs` `only_a_muted_page_gets_the_mute_script`: `frame_scripts` holds `mute.js` for a site with Sound Block on macOS and not for a default site.
- [ ] **Step 2: Run** `cargo test images_follow only_a_muted`. Expected: FAIL.
- [ ] **Step 3: Implement** the module, the script and the engines. macOS adds the frame scripts with `forMainFrameOnly: false`; the page scripts stay main-frame only.
- [ ] **Step 4: e2e `sitemedia`** (macOS).
  - Fixture `/media.html`: `<img id="net" src="/pixel.png">`, `<img id="data" src="data:…">`, a `<video>` playing a canvas stream with an audio track, and the same video inside an iframe on the other host.
  - Defaults: `net.naturalWidth > 0`, the video is not muted.
  - Images Block for `127.0.0.1`: `net.naturalWidth` is 0, `data.naturalWidth > 0`. On `localhost` the image loads.
  - Settings Images `wifi` with `network_cost::set(true)`: 0; with `set(false)`: loads. Settings `never` and the site at Allow: loads.
  - Sound Block for `127.0.0.1`: the page's video and the iframe's video are `muted`, and the page setting `muted = false` is muted again.
  - Settings and rows are put back.
- [ ] **Step 5: Run** the suites, e2e `sitemedia sitepolicy screens menus blocked status schemes`, then the Linux check and wincheck. Expected: PASS.
- [ ] **Step 6: Commit** `feat(desktop): sound and images per site`.

### Task 3: Site settings screens

**Files:**
- Create: `ui/src/screens/sitesettings.ts`, `ui/src/sitesettings.ts` (the testable part)
- Modify: `screens.rs` (root `site-settings`), `ui/src/screens/screen.ts`, `ui/src/screens/settings.ts` (Privacy row), `ui/src/sitepanel.ts` (Site settings row), `commands.rs` (`site_changed`, `chrome_action` gains `site-settings`), `tabs.rs` (`reload_site`), `menu.rs` (`run` for `site-settings`), `ui/src/styles/screens.css` if a rule is missing, `e2e/features.rs`
- Test: `ui/test/sitesettings.test.mjs`, `screens.rs` unit test, e2e mode `sitesettings`

**Interfaces:**
- Consumes: the core's `sites.*` methods through `core()` (`getSiteSettings`, `listSiteSettings`, `setSitePermission`, `setSiteUserAgent`, `resetSiteSettings`, `resetAllSiteSettings`), `adblock.setSiteEnabled`, `settings.saveSettings`.
- Produces:
  - Screens `ctbrowser://site-settings` (All sites, Changed sites) and `ctbrowser://site-settings/<site>` (one site); tab title `site_settings`.
  - Command `site_changed(site: String)`: reloads every web tab whose page is on `site` (registrable domain); `""` reloads every web tab. `Tabs::reload_site(app, site: Option<&str>)`.
  - `ui/src/sitesettings.ts`: `PERMISSIONS` (name, setting, title key, icon, `asks`), `summary(site, t)` (Android `summary`: "Ads allowed, JavaScript blocked"), `stateLabel(permission, state, settings, t)` (Android `label` and `defaultLabel`), `shown(permission, os)`.

**Behaviour:**
- **All sites** (Android `SiteSettingsScreen`): switches JavaScript (`javascript_explained`), Pop-ups and redirects (`pop_ups_explained`), Sound (`sound_explained`); Images as a choice (`always`, `only_on_wi_fi`, `never`); the note `camera_microphone_location_ask`.
- **Changed sites:** each site with its summary, opening the site's screen; `sites_you_change_show_here` when none; Reset all sites behind a confirm (`reset_all_sites_question`, `reset_all_sites_explained`, `reset`).
- **One site** (Android `SiteDetailScreen`):
  - Block ads on this site (`turn_off_if_the_page_looks_2`).
  - User agent: `ua_default`, iPhone, Android, `ua_custom` (a prompt titled `custom_user_agent`; a refused value notes `user_agent_not_valid`). Ruling for the ledger: no Desktop site choice, it is the desktop's default; a stored `desktop` shows as the default.
  - Permissions: JavaScript, Pop-ups and redirects, Sound, Camera, Microphone, Location (not on macOS), Images. Each is a choice of the default's label, `allow`, `block`.
  - The note `site_changes_apply_on_reload`; Reset site behind a confirm (`reset_x_question`, `reset_site_explained`).
- **Leaving:** a site's screen that changed something calls `site_changed(site)` when it is left or its tab closes; Reset all calls `site_changed("")`.
- **Ways in:** Settings → Privacy and security gets Site settings (`site_settings_explained`) after Clear browsing data; the site panel gets a Site settings button beside Ad blocking settings, opening the page's site.

- [ ] **Step 1: Write the failing tests.**
  - `sitesettings.test.mjs`: `summary` of a site with ads allowed, JavaScript Block and Camera Allow is `Ads allowed, JavaScript blocked, Camera allowed`; a default site gives `""`; `stateLabel` for Camera Default is `ask_default`, for Images Default follows Settings (`allowed_default`, `only_on_wi_fi_default`, `blocked_default`); `shown("ThirdPartyCookies", os)` and `shown("ProtectedMedia", os)` are false everywhere, `shown("Location", "macos")` is false.
  - `screens.rs` `a_site_screen_keeps_its_site`: `ctbrowser://site-settings/news.example` is a screen with root `site-settings`.
- [ ] **Step 2: Run** `npm test` and `cargo test a_site_screen`. Expected: FAIL.
- [ ] **Step 3: Implement** the screens with the kit's `card`, `row`, `choose`, `prompt` and the existing confirm pattern.
- [ ] **Step 4: e2e `sitesettings`.**
  - The JavaScript switch in All sites changes the core's setting, and back.
  - Two tabs on `127.0.0.1` and one on `localhost` are open. In `ctbrowser://site-settings/127.0.0.1`, JavaScript is set to Block; on leaving, the two `127.0.0.1` tabs reload without script and the `localhost` tab's load count does not change.
  - Changed sites lists `127.0.0.1` with `JavaScript blocked`.
  - Reset site: the row is gone and the tabs run script again.
  - The site panel's Site settings button opens that site's screen.
- [ ] **Step 5: Run** the suites and e2e `sitesettings sitepolicy screens menus blocked status schemes`. Expected: PASS.
- [ ] **Step 6: Commit** `feat(desktop): site settings`.

### Task 4: Always use secure connections (HTTPS-first)

**Files:**
- Create: `src-tauri/src/https_first.rs`
- Modify: `main.rs`, `pagekit.rs` (`decide` gets the tab), `problem.rs` (`Kind::NoHttps`), `tabs.rs` (`failed`, `problem_action`, the load-finished path), the three engines' `decide` calls, `wincheck` stubs, `ui/src/problem.ts`, `ui/src/screens/settings.ts`, `e2e/page.rs`
- Test: `https_first.rs`, `pagekit.rs`, `ui/test/problem.test.mjs`, e2e mode `httpsfirst`

**Interfaces:**
- Produces:
  - `pub fn https_first::upgrade(url: &str) -> Option<String>`: the https form of an http address on the default port whose host is public and whose site was not let through; else `None`. Public as Android `publicHost`: has a dot, is not an IP address, and does not end in `.local`, `.localhost`, `.internal`, `.lan`, `.home.arpa`, `.test`.
  - `pub fn https_first::begin(tab: u32, original: &str)`, `pub fn https_first::landed(tab: u32)`, `pub fn https_first::forget(tab: u32)`.
  - `pub fn https_first::failed(tab: u32, url: &str, kind: Kind) -> Option<String>`: the original http address when the failed load is the tab's https try on the same host and the failure is not `Offline`.
  - `pub fn https_first::allow(url: &str)`: http for that site until the app quits.
  - `pagekit::decide(url, kind, get, tab: u32)`; `Decision::NoHttps(String)`.
  - `problem::Kind::NoHttps`; status page action `proceed` for it.

**Behaviour** (Android `upgrade` and `httpsFailed`):
- With the setting on, a main-frame GET to an upgradable address (typed, a link, a redirect; not Back, Forward or Reload) is rewritten to https (`Decision::Rewrite`), and the tab remembers the http address as its try.
- The try ends well when the https page loads.
- The try has failed when:
  - the https load fails for a reason other than offline (also a certificate that does not fit);
  - or the https page sends the tab back to http on the same host (`decide` answers `Decision::NoHttps`).
- A failed try shows the status page `NoHttps` for the http address: the alert icon `gpp-maybe`, `this_site_doesn_t_support_a_secure_connection`, `x_doesn_t_use_https` with the host, Go back (primary), `continue_to_site` (alert).
- Continue lets the site through for the run and loads the http address. Go back is the status pages' Back.
- Settings → Privacy and security gets the switch `always_use_secure_connections` (`always_use_secure_connections_explained`) above Secure DNS.
- In the e2e build `https_first::any_host(true)` lifts the public-host and port rules, so the fixture (plain http on a port) can stand in for a site without https.

- [ ] **Step 1: Write the failing tests.**
  - `https_first.rs`:
    - `only_public_http_on_the_default_port_is_upgraded`: `http://news.example/a?b#c` gives `https://news.example/a?b#c`; `https://…`, `http://news.example:8080/`, `http://192.168.1.1/`, `http://[::1]/`, `http://printer/`, `http://nas.local/`, `http://app.test/`, `http://x.home.arpa/` and `ftp://news.example/` give `None`.
    - `a_site_let_through_stays_on_http`: after `allow("http://m.news.example/")`, `upgrade("http://news.example/")` is `None`.
    - `a_failed_try_names_the_http_address`: after `begin(7, "http://news.example/a")`, `failed(7, "https://news.example/a", Kind::Refused)` is the http address and a second call is `None`; `Kind::Offline` gives `None` and keeps the try; another host gives `None`; tab 8 gives `None`.
    - `a_page_that_loaded_ends_the_try`: after `landed(7)`, `failed(7, …)` is `None`.
  - `pagekit.rs` `https_sent_back_to_http_is_no_https`: with a try for `news.example` on tab 7, `decide("http://news.example/", Other, true, 7)` is `Decision::NoHttps`.
  - `problem.test.mjs`: the `noHttps` page has the two actions `back` and `proceed`, `proceed` as alert.
- [ ] **Step 2: Run** `cargo test https_first https_sent_back` and `npm test`. Expected: FAIL.
- [ ] **Step 3: Implement.** `tabs::failed` asks `https_first::failed` first; `Tabs::close` calls `forget`.
- [ ] **Step 4: e2e `httpsfirst`** (macOS), with `any_host(true)`.
  - Setting off: `http://localhost:<port>/page.html` loads as it is.
  - Setting on: the same address shows the `NoHttps` status page (the fixture speaks no TLS), and the omnibox keeps the http address.
  - Continue: the page loads over http; loading it again brings no warning.
  - Go back on a fresh try returns to the page before.
  - The setting is put back.
- [ ] **Step 5: Run** the suites, e2e `httpsfirst status blocked screens menus schemes`, then the Linux check and wincheck. Expected: PASS.
- [ ] **Step 6: Commit** `feat(desktop): always use secure connections`.

### Task 5: Do Not Track, Global Privacy Control, Block WebRTC

**Files:**
- Create: `src-tauri/src/privacy.rs`
- Modify: `main.rs` (`settings_applied`), `pagekit.rs` (`frame_scripts`), `engine/mod.rs` (`Engine::load`), `engine/macos/mod.rs`, `engine/linux.rs`, `engine/linux/nav.rs`, `engine/windows.rs`, `tabs.rs` and `page.rs` (loads the app starts), `ui/src/screens/settings.ts`, `e2e/fixture.rs`, `e2e/page.rs`
- Test: `privacy.rs`, `pagekit.rs` unit tests, e2e mode `privacysignals`

**Interfaces:**
- Consumes: `pagekit::frame_scripts` (Task 2).
- Produces:
  - `pub fn privacy::headers(s: &Settings) -> Vec<(&'static str, &'static str)>`: `("DNT", "1")` with `do_not_track`, `("Sec-GPC", "1")` with `gpc`.
  - `pub fn privacy::scripts(s: &Settings) -> Vec<&'static str>`: Android's `DO_NOT_TRACK_JS` with `do_not_track`, `GPC_JS` with `gpc`, `no_webrtc.js` with `block_webrtc` (`include_str!` from Android's assets).
  - `fn Engine::load(&self, webview: &tauri::Webview, url: &Url, headers: &[(&str, &str)]) -> Result<(), String>`; the default navigates without headers.

**Behaviour:**
- **Headers** go on the loads the app starts (typed address, bookmark, history, new tab with an address, the status pages' Retry), as Android: a link the page follows carries none. macOS: `NSMutableURLRequest` and `loadRequest`. Linux: `WebKitURIRequest` headers and `load_request`. Windows: `NavigateWithWebResourceRequest`.
- **Scripts** run at document start in every frame. macOS and Linux read the settings at each main-frame navigation. Windows sets them once per tab, so `settings_applied` replaces them on every tab (`RemoveScriptToExecuteOnDocumentCreated`, then add).
- A changed switch holds from the next page on; no restart.
- **Settings → Privacy and security** gets, after Secure DNS (Android's order and icons): `send_do_not_track` (`send_do_not_track_explained`), `ask_sites_not_to_sell_my_data` (`global_privacy_control`), `block_webrtc` (`block_webrtc_explained`).

- [ ] **Step 1: Write the failing tests.**
  - `privacy.rs` `headers_follow_the_two_switches`: none by default; both on gives `DNT: 1` and `Sec-GPC: 1` in that order.
  - `privacy.rs` `scripts_follow_their_switches`: default settings give none; `block_webrtc` gives one script that names `RTCPeerConnection`; `gpc` gives one that names `globalPrivacyControl`.
  - `pagekit.rs` `frame_scripts_carry_the_privacy_scripts`: with `gpc` on, `frame_scripts("https://a.example/")` holds the GPC script.
- [ ] **Step 2: Run** `cargo test privacy frame_scripts_carry`. Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: e2e `privacysignals`** (macOS).
  - Fixture `/signals.html` writes the request's `DNT` and `Sec-GPC` headers into the page, and holds an iframe of `/signals-frame.html` on the other host; both report `navigator.globalPrivacyControl`, `navigator.doNotTrack` and `typeof RTCPeerConnection`.
  - All off: no header, `globalPrivacyControl` undefined, `RTCPeerConnection` a function.
  - All three on, address typed: both headers `1`; in the page and in the iframe GPC is `true`, `doNotTrack` is `"1"`, `RTCPeerConnection` is `undefined`.
  - A link clicked in the page carries no `DNT` header (as Android).
  - All off again: the next page has `RTCPeerConnection`.
- [ ] **Step 5: Run** the suites, e2e `privacysignals httpsfirst screens menus blocked status schemes`, then the Linux check and wincheck. Expected: PASS.
- [ ] **Step 6: Commit** `feat(desktop): do not track, global privacy control, block webrtc`.

### Task 6: Privacy report

**Files:**
- Create: `src-tauri/src/report.rs`, `ui/src/screens/privacy.ts`, `ui/src/report.ts` (the testable part)
- Modify: `main.rs`, `screens.rs` (root `privacy`), `ui/src/screens/screen.ts`, `tabs.rs` (`open_report`; the source tabs' opener map serves both), `commands.rs` (`privacy_report`, `privacy_storage`, `privacy_delete`), `site_info.rs` (one cookie by name), `ui/src/sitepanel.ts` (the row), `ui/src/styles/screens.css`, `e2e/fixture.rs`, `e2e/page.rs`
- Test: `report.rs`, `ui/test/report.test.mjs`, e2e mode `privacyreport`

**Interfaces:**
- Consumes: `ct_core::api::adblock::tab_requests`, `tab_stats`; `source::pairs` (cookies of a URL from the jar); `site_info::delete_cookies`; `Tabs::source_webview` (the opener's webview, else one of the same kind).
- Produces:
  - `Tabs::open_report(app, tab: u32) -> Result<u32, String>`: a tab next to `tab`, in its incognito state, at `ctbrowser://privacy/<url>`, remembering its opener.
  - Command `privacy_report(id) -> Report { site, blocked: u32, blocked_sites: Vec<SiteRow>, other_sites: Vec<SiteRow>, overflow: u32, cookies: Vec<Cookie { name, value }>, same_page: bool }`. `SiteRow { site, count, trackers }`. `same_page` is false once the opener shows another page.
  - Command `privacy_storage(id) -> Option<Storage>`: Android's `readJs` evaluated in the opener's page (`{local, session, idb, caches, sw}`), `None` when the page does not answer in 3 s or `same_page` is false.
  - Command `privacy_delete(id, what: Delete)`: `Cookie { name }`, `Cookies`, `Item { kind, key }` (Android `deleteJs`), `SiteData`.
  - `report::rows(requests: &TabRequests) -> (Vec<SiteRow>, Vec<SiteRow>)`: Android's split and order (blocked sites; other sites contacted, most requests first, then by name).

**Behaviour** (Android `PrivacyReportScreen`):
- The site as the heading, then `blocked_x_other_sites_x`.
- `blocked_section`: each site with its requests (`requests_count`) and `x_requests_x_tracking` when some were tracker-like; `nothing_was_blocked_on_this_page` when none.
- `other_sites_contacted`: each site with its requests; `this_page_didn_t_contact_other_sites` when none; `requests_not_listed_x` for the overflow.
- `cookies`: `deleting_a_cookie_can_sign_you_out`; `this_site` with each cookie (name, the value on one line, a delete button labelled `delete_item_x`), `no_cookies` when none; `delete_all_cookies` behind a confirm. On macOS and Linux the line `third_party_cookies_are_blocked_here` (the engine blocks them).
- `site_storage`: Local storage, Session storage, Databases, Cache storage, Service workers, each with its items and a delete per item; `nothing_stored` when empty; `delete_all_site_data` behind a confirm (`delete_data_for_x`, `delete_site_data_explained`).
- Values are text nodes, never HTML.
- The report is a snapshot. When the opener moved on, storage is not read, and deletes still act on the report's own site.
- **Way in:** the site panel gets Privacy report (icon `fingerprint`) for web pages.

- [ ] **Step 1: Write the failing tests.**
  - `report.rs` `rows_split_blocked_from_other_sites`: three sites (blocked first-party tracker, third-party allowed 5, third-party allowed 2) give one blocked row and two other rows ordered 5 then 2; a first-party allowed site is in neither.
  - `report.rs` `storage_is_read_as_data`: `storage(json)` reads sizes and at most 200 characters of each value, drops rows past 500 per kind, and gives `None` for text that is not the expected object.
  - `report.test.mjs`: `requestsText(n, trackers, t)` gives the plural and the tracking form.
- [ ] **Step 2: Run** `cargo test report` and `npm test`. Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: e2e `privacyreport`** (macOS).
  - Fixture `/report.html` sets two cookies and a `localStorage` item, loads an ad the fixture's list blocks and an image from the other host.
  - The report tab lists the blocked site, the other host with 1 request, both cookies and the storage item.
  - Deleting one cookie leaves the other, in the report and in the page's `document.cookie`.
  - The opener goes to another page: a second delete still removes the cookie of the report's site, and storage shows `nothing_stored`.
  - An incognito tab's report shows none of the normal tab's cookies.
- [ ] **Step 5: Run** the suites, e2e `privacyreport source screens menus blocked status schemes`, then the Linux check and wincheck. Expected: PASS.
- [ ] **Step 6: Commit** `feat(desktop): privacy report`.

### Task 7: Block element (the picker)

**Files:**
- Create: `src-tauri/src/picker.rs`, `ui/src/picker.ts`
- Modify: `main.rs`, `pagekit.rs` (message `picker`, `Reply::Picked`), `tabs.rs` (the reply; the picker ends when the tab navigates, hides or closes), `menu.rs` (`Action::BlockElement` in ⋮ after Find, `note_undo`), `commands.rs` (`picker_step`, `picker_stop`, `picker_block`, `filter_undo`), `overlay.rs` and `ui/src/overlay.ts` (the panel), `ui/src/toolbar.ts` (the note's Undo), `ui/src/styles`, `e2e/fixture.rs`, `e2e/page.rs`
- Test: `picker.rs`, `pagekit.rs`, `ui/test/picker.test.mjs`, e2e mode `picker`

**Interfaces:**
- Consumes: `ct_core::api::adblock::{add_my_filter, remove_my_filter}`, the engine's `refresh`, the overlay's sheet pattern (`appsheet.ts`).
- Produces:
  - `pub fn picker::start(app, tab: u32) -> Result<(), String>`: a session with a fresh 128-bit token; evaluates `(picker.js)(post, token)` in the page, `post` being the engine's `ct` post with `k: "picker"`.
  - `pub fn picker::picked(tab: u32, token: &str, selector: &str, count: u32) -> Option<Pick>`: `None` without a session, with another token, or with a selector that is empty or longer than 1,000 characters.
  - `pub fn picker::rule(page_url: &str, selector: &str) -> Option<String>`: `<host>##<selector>`, the host without `www.`.
  - Commands: `picker_step(id, how)` (`smaller` or `larger`), `picker_stop(id)`, `picker_block(id)`, `filter_undo(rule)`.
  - Overlay event `picker` `{ id, selector, count }`; `picker.ts` `spec(selector, count, t)`.

**Behaviour** (Android `ElementPicker`):
- ⋮ → `block_element`, enabled on a web page that is not loading.
- A panel at the bottom of the page: `tap_the_part_to_block` until something is picked, then the selector (one line) and `matches_x`; buttons `smaller`, `larger`, `cancel` and `block` (primary). Smaller and Larger are disabled before a pick.
- The panel stays on overlay blur (the person clicks in the page); Escape, Cancel, switching tabs, a navigation or closing the tab end the session (`__ctPicker.stop()`).
- Block: stores the rule in My filters, refreshes the engine's lists, hides the matches at once (`__ctPicker.hide()`), and notes `element_blocked` with `undo`. Undo takes the rule out, refreshes, and shows the matches again (`__ctPicker.undo()`).
- A rule the core refuses notes the core's message and stores nothing.

- [ ] **Step 1: Write the failing tests.**
  - `picker.rs` `a_forged_pick_changes_nothing`: no session gives `None`; a session for tab 3 with token T gives `None` for tab 4, for token `T2`, for an empty selector and for one of 1,001 characters, and `Some` for `(3, T, "#ad", 2)`.
  - `picker.rs` `the_rule_names_the_host`: `rule("https://www.news.example/a", "#ad")` is `news.example###ad`; a page off the web gives `None`.
  - `pagekit.rs` `a_picker_message_is_read`: `{"k":"picker","token":"t","selector":"#ad","count":2}` gives `Reply::Picked`; `count` past 100,000 is capped.
  - `picker.test.mjs`: `spec("", 0, t)` shows the hint with Smaller, Larger and Block disabled; `spec("#ad", 2, t)` shows the selector and `matches_x` with all enabled.
- [ ] **Step 2: Run** `cargo test picker a_picker_message` and `npm test`. Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: e2e `picker`** (macOS).
  - Fixture `/picker.html`: `<div id="ad-box"><p class="inner">x</p></div>` and text.
  - Block element opens the panel with the hint.
  - A click the test dispatches on `.inner` shows a selector and `1`; Larger shows `#ad-box`.
  - A `ct` message with a wrong token leaves the panel as it is.
  - Block: My filters holds `127.0.0.1###ad-box`, the box is hidden, the note has Undo. Undo: the line is gone and the box shows.
  - Starting again and navigating closes the panel.
- [ ] **Step 5: Run** the suites, e2e `picker pagemenu screens menus blocked status schemes`, then the Linux check and wincheck. Expected: PASS.
- [ ] **Step 6: Commit** `feat(desktop): block element`.

### Task 8: Safe Browsing, docs, sizes

**Files:**
- Modify: `engine/macos/mod.rs`, `engine/windows.rs`, `ui/src/screens/settings.ts`, `apps/desktop/strings/*` (13 languages), `commands.rs` (`about_info` or the settings' platform flag, if the chrome does not know the OS yet), `e2e/features.rs`, `docs/09-browser-design.md`, `docs/08-timeline.md`, `apps/desktop/README.md`, the spec's P3 rows
- Test: e2e mode `safebrowsing`, the full e2e run

**Behaviour:**
- **macOS:** `WKPreferences.fraudulentWebsiteWarningEnabled` is set on for every page webview.
- **Windows:** `ICoreWebView2Settings8::IsReputationCheckingRequired` is set on (SmartScreen).
- **Linux:** WebKitGTK has none. Settings → Privacy and security shows a note there, the plan's one desktop string `safe_browsing_not_on_linux` ("Safe Browsing isn't available on Linux."), in 13 languages.
- No switch on any system (Android has none: Safe Browsing is always on).

- [ ] **Step 1: e2e `safebrowsing`** (macOS): a page webview's `fraudulentWebsiteWarningEnabled` is true. Run it. Expected: FAIL until Step 2 sets it explicitly (the mode also checks the engine's own record that it set it).
- [ ] **Step 2: Implement** the two engine settings and the Linux note.
- [ ] **Step 3: Run** the suites, the strings check, the Linux check and wincheck. Expected: PASS.
- [ ] **Step 4: Full e2e** in the background (every mode of `apps/desktop/README.md` plus P3's). Expected: every mode passes; the first `cache` run is the filler.
- [ ] **Step 5: Sizes.** Build the release DMG hidden (`CI=true`), and report DMG and binary against P2 (3,882,039 B and 8,615,248 B) and the 4,000,000 B budget.
- [ ] **Step 6: Docs.** `docs/09` §11.8 gets a P3 block (each feature, its engine notes and rulings) and the status list moves the P3 rows to "Ada"; §8.5 gets the sizes; `docs/08-timeline.md` the P3 row; the README the new e2e modes; the spec's P3 rows say what each engine does.
- [ ] **Step 7: Commit** `feat(desktop): safe browsing` and `docs: desktop P3`.
