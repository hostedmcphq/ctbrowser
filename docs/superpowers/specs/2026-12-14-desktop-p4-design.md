# Desktop P4: tabs and settings

Status: approved by the owner ("setuju"), 14 December 2026. Parent design: `docs/superpowers/specs/2026-12-09-desktop-chrome-ui-design.md` (approved 9 December 2026), whose parity table fixes what each item is. This document settles how P4 is built and what happens when the size budget runs out.

## Intent

P4 is the last parity phase before packaging (week 36): the desktop app gets the tab and settings features the phones have, so a person moving from the Android app to the Mac finds the same browser. It follows the desktop screens rules (DESIGN.md §5 "Layar desktop", 12 December 2026): desktop patterns, not phone layouts.

## Decisions the owner made

- **Size (14 December 2026, option B):** the DMG stays at most 4,000,000 B. If P4 goes over, trim first; if trimming is not enough, defer the most expensive features. No new budget ADR.
- **Order (14 December 2026, approach A):** one plan, tasks by value, the most deferrable last, the DMG measured after each group. Deferral order: voice search first, then diagnostics, then the incognito lock. Once the budget is reached, the remaining tail is deferred; no finished work is removed.

## Goals

- Group 1, tabs: Undo after closing a tab, Close all tabs and Close all incognito tabs, tab search, tab selection, tab groups in the strip, tabs kept in memory.
- Group 2, settings and system: Appearance (theme, language), homepage and Home button, toolbar button, trackpad pinch zoom, reading list, first run, Dock menu.
- Group 3, the deferrable tail, built in this order and stopped at the budget: incognito lock, diagnostics, voice search, large files wait for Wi-Fi.

## Non-goals

- **Rate card:** moved to packaging week. It links to a store listing that does not exist yet (parent design: "after the Mac App Store listing exists").
- **Windows jump list:** moved to packaging week, with default browser on Windows and Linux. All three need a second launch to hand its arguments to the running app (single instance), which the app does not have yet.
- Sync, translate, tab thumbnails, a tab grid: unchanged from the parent design.

## Anti-goals

- A new crate, a private Apple API, or anything the Mac App Store sandbox refuses.
- Diagnostics that leave the machine without the person sharing them, or that carry history, addresses or typed text.
- Voice search that sends audio to a server.
- A mobile layout on the desktop: no tab grid, no bottom sheets.
- Breaking the phones: core changes are additive fields with defaults.

## Constraints

- DMG ≤ 4,000,000 B (`target-size`, `CI=true cargo tauri build --bundles app,dmg`); 180,104 B were left after the screens redesign.
- UI text exactly from Android's strings.xml; a desktop-only string needs a ruling and all 13 languages (`tool/make_desktop_strings.py`).
- New commands registered in `main.rs`, `build.rs` and `capabilities/chrome.json`.
- e2e hidden, in the background, through `tool/desktop_e2e.sh`; a mode that changes settings puts them back; e2e never shows a system panel or prompt (Touch ID, microphone, file panel): it records the request and answers through an env var, as `save_panel.rs` does.
- macOS is built and tested; Windows is type-checked with `wincheck`; Linux waits for the owner (no Docker).
- Core settings already have `max_live_tabs`, `theme`, `homepage`, `toolbar_shortcut`, `force_zoom`, `download_wifi_only_mb`, `incognito_lock`, `onboarding_done`, `crash_reports`, `rate_card_done`. Only `language` is new.

## Approaches

- **A. One plan by value, deferrable tail last, size measured per group (chosen).** Cheapest in review and documents; the budget decides where to stop before any work is wasted.
- B. Two plans, P4a tabs and P4b settings: tabs reach the owner sooner, at the cost of two reviews and two sets of documents.
- C. Build everything, measure once, then cut: features already built might have to be pulled out.

## Design

### Group 1: tabs

- **Undo close.** Closing a tab (×, ⌘W, the tab menu, middle click) shows the toolbar note "Tab closed" with Undo for the note's usual time, as Android's snack. Undo reopens it in place (index, group, history) from the closed-tab store (`closed.rs`). Closing several at once (Close all, Close group, a selection) gives one note whose Undo brings back all of them; Close group says "Group closed".
- **Close all.** ⋮ gets Close all tabs in a normal window and Close all incognito tabs in an incognito window. All tabs of that window go and one new tab page stays, with the Undo note. The tab menu gets Close all tabs too.
- **Tab search.** A button at the strip's end and ⌘⇧A open an overlay panel (the P1 overlay webview) under the button: a search field ("Search your tabs"), the open tabs of every window (icon, title, domain), then Recent tabs. Typing filters by title and address; Enter or a click switches to the tab and its window; Escape closes. Incognito tabs show only when the panel is opened from an incognito window.
- **Selection.** ⌘-click (Ctrl on Windows and Linux) toggles a tab into the selection; Shift-click selects the range from the active tab. Selected tabs get the hover background plus an inset 2 px `accent` underline. The tab menu, opened on a selected tab, acts on the whole selection: Add to group, Bookmark (each page into the bookmarks top folder), Move to new window, Close (one Undo). A plain click or Escape in the strip clears it.
- **Groups.**
  - In the strip a group starts with a chip: its colour as a 12 px dot plus its name, or the dot alone when unnamed. Its tabs carry a 2 px bar of that colour along their bottom edge. Clicking the chip collapses the group to the chip and expands it again; a collapsed group keeps its active tab out of view only if another tab is picked.
  - The six colours and their names are Android's (`TabGroups.kt`), in the same order.
  - The tab menu: Add tab to new group, Add to group › each group, Remove from group. The link menu: Open in new tab in group, when the page's tab is in a group.
  - A click with the right button on the chip (or ⋮ in it) opens a small overlay panel: the name field ("Name this group"), the six colours, then New tab in group, Ungroup, Close group. A new group opens this panel with the field focused.
  - Dragging a tab into or out of a group's run of tabs adds or removes it. Groups are per window, as Android's are per profile; incognito tabs group among themselves.
  - Groups are saved in the session (`session.rs` already carries `group_id` and `groups`) and restored with it.
- **Tabs kept in memory.** Tabs and browsing gets the row Tabs kept in memory as a `select`: Automatic, from this device's memory (`max_live_tabs` 0, the count from `ram.rs`), or 2 to 20. Past the limit, the least recently used background tab loses its webview; it keeps its title, icon and address in the strip and loads again when picked, as a restored tab does today (`Tabs::webview`). Never dropped: the active tab of any window, an incognito tab, a tab playing sound, a tab with a sheet or a form being filled (a page that asked `beforeunload`).

### Group 2: settings and system

- **Appearance.** A new Settings group, Appearance, between Privacy and security and Tabs and browsing, as on Android:
  - Theme: Same as device, Light, Dark (`theme`). It sets every window's theme, so the chrome, the screens and the pages' `prefers-color-scheme` follow it.
  - Language: Device language, then the 13 languages in their own names (new core field `language`, "" = device). A change reloads the chrome's and the overlay's strings and rebuilds the native menus; open pages are untouched.
  - The address bar row stays phone-only.
- **Homepage and Home button.** Tabs and browsing gets Homepage: New tab page, or an address (a field row like Secure DNS Custom, saved only when it starts with http:// or https://). A Home button (⌂) sits between Reload and the omnibox and opens the homepage in the current tab; ⌘⇧H does the same. The button is always shown, as the phones' ⌂ is.
- **Toolbar button.** Appearance gets Toolbar button (`toolbar_shortcut`): Share, Voice search (macOS, once voice search exists), None. New tab and Bookmark are not offered on desktop, because the strip has its + and the omnibox its star; a stored `new_tab` (the core's default) or `bookmark` reads as None, so the desktop shows no extra button until one is picked. The chosen button sits before ⋮.
- **Pinch zoom.** Trackpad pinch zoom is always on: `allowsMagnification` on macOS, WebView2's pinch zoom on Windows. Desktop magnification ignores a page's `user-scalable=no`, so the Force enable zoom row is not shown on desktop.
- **Reading list.** The Bookmarks shell's sidebar gets Reading list (`ctbrowser://bookmarks/reading`): unread first, then read, each a 52 px row (site letter, title, domain) with ⋮ Mark as read or Mark as unread, and Delete. Opening an item marks it read. ⋮ in the toolbar: Add to reading list; the link menu: Read later. The core's reading list (`bookmarks.listReadingList` and friends) is used as on Android.
- **First run.** At the first start (`onboarding_done` false) the first window opens `ctbrowser://welcome` instead of a new tab: a centred column, max 560 px, with the brand mark and wordmark, the blocking level (Standard, Maximum), the search engine as a row of six tiles, and Start browsing. Regional lists follow the system language, as on Android. Start saves the choices, sets `onboarding_done`, and goes to the new tab page. Under e2e the page shows only in mode `welcome`.
- **Dock menu (macOS).** The Dock icon's menu: New tab and New incognito tab, in the front window, or in a new window when none is open. It is added to tao's application delegate at run time (`applicationDockMenu:`), with an action target made with objc2.

### Group 3: the deferrable tail (built in this order; stop at the budget)

- **Incognito lock (macOS).** Privacy and security: Lock incognito tabs when you leave (`incognito_lock`), shown on macOS only. Incognito windows lock when the screen locks, the Mac sleeps, the app is hidden or the window is minimised, as Safari's locked private windows. Leaving for another app does not lock them, because on a desktop that happens all the time. A locked window covers its page with Unlock incognito tabs; the button asks Touch ID or the login password (`LAContext`, device-owner authentication). On Windows and Linux the row is hidden.
- **Diagnostics.** About gets Share diagnostics: a page with the whole report first (Android's `Diagnostics`: versions, the settings that change loading, filter list health, the last 100 lines of the core's panic log with addresses cut to their host), then Share (the OS share, `share.rs`) and Copy.
- **Voice search (macOS).** A microphone in the omnibox and on the new tab page, and in the toolbar button choice. `SFSpeechRecognizer` with on-device recognition only; for a language without an on-device model the microphone is not shown. Recognition runs while the person speaks and puts the text in the omnibox; Enter is theirs. It needs the microphone and speech permissions (Info.plist strings, the sandbox's audio input).
- **Large files wait for Wi-Fi.** The Downloads group, as on Android: the threshold row (`download_wifi_only_mb`, off by default). On an expensive network (`network_cost.rs`), a download whose size, from a HEAD request through the app's own fetch, reaches the threshold is not started; it shows in Downloads as Paused, waiting for the network, and starts again from its tab's data store when the network is no longer expensive. A size the HEAD request does not give downloads at once.

### Size checkpoints

After group 1, after group 2, and after each tail item: build in `target-size` and record the DMG in the ledger. Over 4,000,000 B: trim without dropping a feature first (assets, duplicate scripts, opt-level of the new code); still over: stop, defer what is left of the tail, and report. If groups 1 and 2 alone cannot fit after trimming, stop and ask the owner.

### Tests

Each task brings its e2e mode first (hidden, background) and its unit tests (TS `node --test`, Rust `cargo test`). System prompts are recorded and answered by env var. The full e2e run at the end, then the self-review of the branch, as in P1–P3.

## Left to the builder

- Exact sizes of the strip's chip and the panels, within DESIGN.md §5 "Layar desktop".
- Which Android strings serve each label, and the rulings for any desktop-only string.
- The order of tasks inside a group.
- How the overlay panels for tab search and the group editor share code.
