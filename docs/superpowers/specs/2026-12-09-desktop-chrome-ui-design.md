# Desktop: UI closer to Chrome, and full mobile parity — design

Date: 9 December 2026. Status: approved by the owner ("Setuju, mulai P1"), 9 December 2026.

The owner added, while this was being written: "cek teliti fitur mobile nya jadi di desktop harus lengkap juga sama seperti mobile" (check the mobile features carefully; the desktop must be as complete as mobile). That replaces the earlier choice "packaging first, G4 backlog after". The full audit is in Part 2. Part 1 is the UI work, and it is phase 1 of the parity work.

## Why

The owner ran the week 35 release build and said:
- "simple sekali UI nya tidak seperti chrome" (the UI is too simple, not like Chrome);
- "tidak bisa full screen … maksudnya full size seperti chrome" (it cannot go full size like Chrome);
- "tidak ada modal ssl, ad blocker dll, semua kosong" (no SSL panel, no ad-blocker panel, all empty).

The desktop has the features of weeks 31–35, but it shows them in a bare way:
- a new tab is a white page;
- the omnibox has no suggestions;
- tabs show a letter, not the site's icon;
- the site button opens a three-line native menu, not a panel;
- the window keeps an empty title-bar row above the tab strip.

The owner wants the desktop to look and work like a full desktop browser before it goes to the stores. Week 36 (packaging) waits one week ("UI dulu").

## Owner's choices (9 December 2026)

Everything the owner picked, in their words:
- **Pages and omnibox:** new tab page, omnibox suggestions, site icons (favicons), bookmarks bar.
- **Toolbar and tab strip:** icons in the omnibox, a Downloads button, a richer tab strip, and the shield as a toolbar button of its own ("extension-style").
- **Window:** full size like Chrome.
- **Panels:** a site panel with the connection and certificate, and the ad blocker in it.
- **Order:** UI before packaging.

These come from earlier answers and still hold:
- packaging: Mac App Store, universal binary; Windows MSIX; Linux .deb and AppImage; no updater;
- the G4 backlog comes after packaging.

## Goals

1. **The window looks like a desktop browser's.**
   - macOS: the tab strip sits in the title bar, with the window buttons at its left. Double-clicking the strip zooms the window, and the green button gives full screen. The Window menu gets Zoom.
   - Windows and Linux: keep the system title bar for now (Ruling 1).
2. **New tab page.**
   - A blank tab that is not incognito shows the new tab page, drawn by the chrome as screens are.
   - It has a large search capsule and tiles of the sites visited most (`history.topSites`, as Android's NewTabView) with their icons. The tiles can be removed from the page.
   - It has no feed and no news (product rule).
3. **Omnibox suggestions.**
   - A list under the omnibox while typing, the best match first: history and bookmarks (`omnibox.localSuggestions`), then the search engine's suggestions when Search suggestions is on.
   - Inline completion of the top match.
   - Arrow keys, Enter and Escape work. Each row shows a site icon or a search icon.
   - Search suggestions get a switch in Settings → Search, on by default as on Android. They are never asked for in incognito.
4. **Site icons.**
   - Tabs, suggestions, the new tab page, History, Bookmarks and the bookmarks bar show the site's icon, else the letter as now.
5. **Bookmarks bar.**
   - A 28 px row under the toolbar with the top-level bookmarks (icon and title). Bookmarks that do not fit go to a » menu.
   - It shows on the new tab page always, and on every page when turned on. ⌘⇧B / Ctrl+Shift+B toggles it.
6. **Omnibox icons.**
   - A star at the right of the omnibox, filled when the page is bookmarked; a click adds or removes the bookmark.
   - A zoom icon while the tab is not at the default size; a click returns the tab to the default.
7. **Toolbar buttons.**
   - **Shield button:** the shield becomes a toolbar button with the blocked count as its badge.
   - **Downloads button:** it shows once the app has a download in this run, spins while one is running, and opens a downloads panel. The panel lists the last 5 downloads with Open and Show, plus "Show all", which opens the Downloads screen.
8. **Site panel** (Android `showSiteSheet`), opened from the site button in the omnibox and from the shield button:
   - **Connection:** "Connection is secure" or "Connection is not secure".
   - **Certificate:** issued to, issued by, valid until. macOS uses `WKWebView.serverTrust`; other systems say certificate details are not available.
   - **Ad blocking:** "N ads and trackers blocked on this page", blocked and trackers, and Block ads on this site.
   - **Cookies and site data:** the count, and Delete.
   - **Links:** Ad blocking settings, and Reload page after a change.
   - The panel uses Android's strings.
9. **Richer tab strip.**
   - Each tab shows the site icon, or a spinner while loading, and an audio icon while it plays sound.
   - × shows on the active tab and on hover.
   - Tabs shrink evenly down to the icon when many are open, and the strip scrolls past that.
   - A hover card shows the title and the address.

## Non-goals

These are not part of Part 1; Part 2 schedules them in later phases:
- tab groups and tab search;
- reading mode and the privacy report;
- site settings beyond the per-site ad switch;
- the app's own context menu for links and images (WebKit's stays until then).

The look of Chrome itself is out. The layout follows desktop-browser conventions; the colours, type, icons and motion stay DESIGN.md's. No Chrome brand or assets (docs/09 §11).

## Anti-goals

Any of these makes the work a failure even if it runs:
- a page that jumps, reflows or reloads when a panel or the suggestion list opens or closes;
- suggestions that reach the network in incognito, or while Search suggestions is off;
- a favicon fetch that leaves outside the page's own connection, which would bypass Secure DNS and the page's cookies jar rules;
- slower switching between tabs (G3: switching to a live tab within 100 ms).

## Constraints

- **Webview layering.** The chrome is an 88 px webview above the page webviews (multiwebview). Anything that opens over the page (suggestions, panels, hover card, downloads panel) needs its own surface on top of the page; the chrome cannot draw over the page.
- **Text and settings.**
  - Text comes from Android `strings.xml`.
  - Desktop-only text goes in `apps/desktop/strings` for 13 languages, only where Android has none, for example "Show all".
  - Settings live in the core: new fields such as `bookmarks_bar` need the core's struct and validation, as before.
- **Platforms.** macOS first. Linux and Windows code is written and checked (Docker clippy, wincheck), and tested on VMs later.
- **Size and dependencies.** Keep size flat, and add no new crate without a no-regret-stack check.
- **Tests.** e2e runs hidden and in the background. antislop applies in DURING mode.

## Approaches

### Surfaces over the page

- **A. One overlay webview per window (chosen).**
  - A second chrome-UI webview (`overlay-w<n>`, same bundle, chrome capability) sits above the page. It is resized to the panel's rectangle when something opens, and hidden when nothing is open.
  - It is brought to the top by re-adding it after page webviews are created.
  - Cost: z-order must be checked on all three OSes (spike first). Input focus moves between two webviews.
- **B. Grow the chrome webview over the page and hide the page while a panel is open.**
  - Simple, but the page disappears each time the omnibox gets focus, which breaks anti-goal 1.
  - Rejected.
- **C. Native menus and popovers only.**
  - Native menus already serve ⋮ and the tab menu. They cannot show live suggestions, icons, switches with text, or a certificate block in DESIGN.md's style.
  - Kept for ⋮, the tab menu and the » menu of the bookmarks bar; rejected for the rest.

### Site icons

- **A. Asked from inside the page (chosen).**
  - After a page loads, a page script finds `<link rel=icon>` (else `/favicon.ico`) and fetches it in the page's own context. That fetch goes through the same Secure DNS proxy and cookie jar as the page.
  - The script posts it to the app as a small data URL (at most 64 KB, through the existing `ct` message channel).
  - The app keeps it in memory, and on disk per host for normal tabs only, never for incognito. It hands it to the chrome as a data URL, which the CSP already allows.
  - Cross-origin icons that the page cannot read fall back to the letter.
- **B. The app fetches icons itself through the OS's HTTP.**
  - It reaches every icon, but it is a request outside the page: it bypasses Secure DNS and leaks names to the network's DNS.
  - Rejected (anti-goal 3).
- **C. A private WebKit API for the page's icon.**
  - Not allowed for the Mac App Store.
  - Rejected.

### Window on macOS

- **A. Title bar style Overlay, hidden title, traffic lights placed in the 36 px strip (chosen).**
  - The strip leaves 78 px at its left for them and is a drag region. The OS's own double-click action zooms the window.
- **B. Keep the Transparent style.**
  - It is what the owner called "not full size".
  - Rejected.

## How it is built

The design as decided, with the builder's calls marked.

### Overlay

- **Module:** `overlay.rs` keeps one overlay webview per window, made with the window.
- **Interface:**
  - `show(window, kind, rect)` sizes it, brings it to the top, shows it, and sends `overlay-open {kind, data}`. Kinds: `suggest`, `site`, `downloads`, `hover`.
  - `hide(window)`.
  - The chrome UI decides what to draw for each kind.
- **Closing:** a click outside it (the overlay tells the chrome on blur), Escape, a tab change and a window resize close it.
- **Focus:** the suggestion list never takes focus. Typing stays in the omnibox, and arrow keys move the highlight through messages. The site and downloads panels take focus, and Escape returns it to where it was.

### New tab page

- **Where:** `layout::chrome_fills` becomes true for a blank normal tab. The screens code draws `newtab`; it is not a `ctbrowser://` address, so the omnibox stays empty.
- **Tiles:** 8 per row, at most 16 (Android).
- **Removing a tile:** the tile's own × calls `history.deleteHistory` for that site's visits. That is Android's removal; the builder confirms against `NewTabView.kt`.

### Suggestions

- **Where:** `omnibox.ts` sends the text, and `suggest.ts` draws the overlay list.
- **Local:** `omnibox.localSuggestions` gives history and bookmarks.
- **Remote:**
  - Remote suggestions use `omnibox.suggestRequestUrl` and `parseRemoteSuggestions`, fetched through the OS's HTTP, with 150 ms debounce.
  - Remote suggestions are the one request outside a page. They go through the Secure DNS proxy while Secure DNS is on: the desktop fetch gains proxy support for this.
  - The builder picks NSURLSession `connectionProxyDictionary` on macOS and soup's proxy resolver on Linux. On Windows they wait (Ruling 2).
- **Incognito:** never asks the network.

### Icons

- **Where:** `pagekit/favicon.js`, the `favicon` message in `pagekit::on_message`, and `favicons.rs` for the memory and disk cache under `<data>/favicons/<host>`.
- **Chrome side:** the `tabs-changed` snapshot carries `favicon` for each tab (a data URL, or empty), and `favicon(host)` is a command for lists.
- **Limits:** the cache holds at most 500 hosts on disk, and drops the oldest past that.

### Bookmarks bar

- **Setting:** a new core setting `bookmarks_bar: bool`, off by default.
- **Height:** `layout::CHROME_H` becomes 88, or 116 with the bar. The page bounds move once, when the bar toggles. It always shows on the new tab page, which the chrome draws in full.

### Site panel

- **Commands:** `site_info(id)` returns the connection, the certificate where the OS gives one, the counts, the switch state and the cookie count. Delete cookies reuses `site_data.rs` for the site.

### Tab strip

- **Audio:** detection is a page-script message on media play and pause.
- **Hover card:** shows after 500 ms of hover in the overlay.

### Window

- **macOS:** `window.rs` sets Overlay, hidden title and `traffic_light_position(14, 18)`; the builder fixes the exact value by eye in the spike. The tab strip leaves 78 px at its left and becomes the drag region (`data-tauri-drag-region` and its permission). The Window menu gets Zoom.

### Windows and Linux

- Overlay, icons, suggestions, the bookmarks bar and panels are cross-platform UI.
- Certificate details are macOS only; the others say "Certificate details are not available".

## Rulings in this design

1. **Windows and Linux keep the system title bar for now.**
   - Why: a custom title bar there means drawing the window buttons, untestable before the VMs.
   - Cost if wrong: Windows and Linux look less like Chrome until then.
2. **Remote suggestions on Windows wait for proxy support in WinHTTP.**
   - Until then they are off on Windows while Secure DNS is on.
   - Cost if wrong: Windows users with Secure DNS get local suggestions only.
3. **The new tab page is drawn by the chrome, not a page.**
   - Why: no page can ask the app for history, as with screens.
   - Cost if wrong: none known.

## Left to the builder

- Exact sizes and spacing within DESIGN.md's tokens.
- Animation timings within MOTION 2.
- How the overlay is brought to the top on each OS, decided by the spike.

## Order of work (for the plan)

1. Spike: overlay z-order and focus on macOS, plus the window in the title bar.
2. Window (full size), overlay module.
3. Site icons.
4. Tab strip.
5. New tab page.
6. Suggestions.
7. Omnibox icons and toolbar buttons.
8. Site panel.
9. Downloads panel.
10. Bookmarks bar.
11. Docs, full suite, sizes.

About 1.5 weeks. Phases 2–4 follow (Part 2), then packaging.

---

# Part 2: Mobile parity audit

**Method:** read from the Android code, not from the docs alone. Each Android feature is put next to the desktop after week 35.

**Sources:**
- `Screens.kt` routes;
- every string `SettingsScreen.kt`, `PageActions.kt`, `TabSwitcherScreen.kt`, `TabGroups.kt`, `NewTabView.kt`, `Suggestions.kt`, `Trending.kt`, `Chrome.kt`, `SiteSettings.kt`, `PermissionBroker.kt`, `PrivacyReport.kt`, `UserAgentChoice.kt` and `ImagePolicy.kt` use;
- the ⋮ menu in `BrowserActivity`;
- `Sheets.kt` (`showSiteSheet`, `signInSheet`);
- the files of `browser/`, `tabs/`, `settings/`, `history/` and `bookmarks/`.

**iOS** is the second reference: where WebKit cannot do something on iOS, the macOS desktop usually cannot either.

**Status:** **ada** = works on desktop now; **P1–P4** = the phase that brings it; **tidak** = does not apply to a desktop, with the reason.

## Tabs (TabStore, TabSwitcherScreen, TabGroups)

| Android | Desktop |
|---|---|
| Tabs, new tab, close, incognito tabs | ada (31–33) |
| Tab switcher grid with thumbnails | tidak: the desktop's tab strip is its switcher |
| Swipe toolbar to switch tabs | tidak: mouse and keys (Ctrl+Tab, ⌘1–9) |
| Undo after closing a tab ("Tab closed", Undo) | P4: note with Undo in the toolbar, as Android's snack |
| Recent tabs, Reopen closed tab | ada (35) |
| Tab groups: name, 6 colours, collapse, New tab in group, Add to group, Remove from group, Ungroup, Close group | P4: groups in the tab strip (coloured label, collapse), from the tab menu and the link menu |
| Search your tabs | P4: tab search (button at the strip's end and ⌘⇧A) |
| Select tabs → Add to group, Bookmark, Close | P4: ⌘/Shift-click in the strip selects; the tab menu acts on the selection |
| Close all tabs, Close all incognito tabs | P4: tab menu and ⋮ |
| Tabs kept in memory (automatic or a number), frozen tabs reload when opened | P4: background tabs past the limit lose their webview and reload when picked |
| Session restore, Reopen tabs on start | ada (33–34) |

## Omnibox and new tab (Chrome, Suggestions, Trending, NewTabView)

| Android | Desktop |
|---|---|
| Local suggestions (history, bookmarks), search engine suggestions, inline completion | P1 |
| Search suggestions switch | P1 (Settings → Search) |
| Trending searches in the empty omnibox, switch | P1 (fetched like remote suggestions, through Secure DNS) |
| "Link you copied" (paste and go) | P1: first row when the clipboard holds a web address |
| "This page" card: Copy link, Share, Edit address | P1: first row while the omnibox is focused on a page |
| Search engine keywords (g, ddg, b, w) | ada (core) |
| Voice search | P4: macOS only (`SFSpeechRecognizer`); hidden elsewhere, as Android hides it without a recogniser |
| Scan QR code | tidak: no camera scanner on desktops |
| New tab page: search capsule, site tiles, "sites you visit often…", incognito explanation | P1 (the incognito page already exists, 33) |
| Rate CTBrowser card | P4: after the Mac App Store listing exists; review link then |
| Site button (connection, blocked count) | ada (32); becomes the site panel in P1 |

## Page (PageActions, PageProblem, StatusPage, Reader, ViewSource, PermissionBroker)

| Android | Desktop |
|---|---|
| Link menu: Open in new tab, in new tab in group, in incognito tab; Copy link address, Copy link text; Download link; Share link; Read later; Block link | P2: own native menu from the page's `contextmenu` (a page script finds the link, image and selection), shown at the pointer |
| Image menu: Open image in new tab, Download image, Copy image, Share image, Search image with <engine> | P2, same menu |
| Search selected text | P2, same menu |
| Find in page | ada (35) |
| Print | ada (35) |
| Share (page) | P2: macOS share picker (`NSSharingServicePicker`); Windows share UI; Linux copies the link |
| Download page (offline copy), opened offline | P2: macOS `.webarchive` (`createWebArchiveData`, as iOS), Linux MHTML (WebKitGTK `save`), Windows MHTML (DevTools `Page.captureSnapshot`) |
| Simplified view (reader, Readability 0.6.0) | P2: same `Readability.js` and reader styles, drawn by the chrome like a screen |
| View page source | P2: as Android/iOS (fetch with the tab's cookies through Secure DNS, numbered lines, find, wrap, copy) |
| Status pages (offline, not found, timed out, refused, redirect loop, Secure DNS failed, empty 404/5xx, renderer gone, certificate, no https, blocked by filters) | P2 (the blocked page exists, 32): the chrome draws them like the blocked page |
| HTTP sign-in (Basic/Digest) sheet | P2: the navigation delegate's challenge on macOS, WebKitGTK `authenticate`, WebView2 `BasicAuthenticationRequested` |
| Camera, microphone, location: Allow/Block sheet, remembered per site | P2: macOS `requestMediaCapturePermissionFor`, WebKitGTK `permission-request`, WebView2 `PermissionRequested`; location on Linux and Windows only (WebKit on macOS has no public location hook: pages there are refused) |
| DRM (protected content) sheet | tidak on macOS (WebKit FairPlay needs entitlements a third-party browser does not get); tidak on Windows either (P2 Task 12: WebView2's `CoreWebView2PermissionKind` has no protected-media kind, so the app is never told a site asks; playback is whatever the WebView2 runtime does on its own) |
| Picture-in-picture | ada (P2 Task 12): WebKit's own; e2e `pip` sees `document.pictureInPictureEnabled` and the presentation mode supported on a playing video; no app code |
| Video full screen | ada (engine) |
| File upload | ada on macOS (P2 Task 7's e2e: `runOpenPanel` still answered by wry); Linux and Windows checked in their VMs |
| Desktop site toggle, Desktop site by default | tidak: it is the desktop |
| Add to Home screen | tidak: no launcher shortcuts on desktops (P4 adds the Dock menu instead) |

## Privacy and site control (SiteSettings, PrivacyReport, ImagePolicy, UserAgentChoice, ElementPicker)

| Android | Desktop |
|---|---|
| Site panel: connection, certificate, blocked counts, per-site switch, cookies and site data, Site settings and Ad blocking links | P1 |
| Privacy report (blocked and other sites contacted, cookies one by one, storage by kind, delete) | ada (P3): a tab `ctbrowser://privacy/<page>` beside its tab, opened from the site panel; requests are a snapshot; cookies through Tauri's cookie store on every engine, and on macOS the open page is told to expire its own copy |
| Site settings screen: all sites, changed sites; per site Ad blocking, JavaScript, Pop-ups and redirects, Third-party cookies, Sound, Camera, Microphone, Location, Images, User agent; Reset site, Reset all sites | ada (P3): JavaScript per navigation (macOS `WKWebpagePreferences`, Linux at the document's answer, Windows restarts the navigation); sound by muting, as Android (macOS script, Linux `set_is_muted`, Windows `IsMuted`); images by a rule list (macOS), `auto-load-images` (Linux), refused image requests (Windows); no Third-party cookies row: no engine sets them per site |
| Always use secure connections (HTTPS-first) with its warning page | ada (P3): upgraded before the app loads an address and in the main-frame decision on all three engines |
| Send a "Do Not Track" request | ada (P3): on loads the app starts, as Android |
| Global Privacy Control, Block WebRTC | ada (P3): `Sec-GPC` like DNT, `no_webrtc.js` and the GPC script from Android's assets in every frame |
| Images: Always / Only on Wi-Fi / Never | ada (P3): Wi-Fi is the OS's metered or constrained flag, read at each navigation |
| Block element (picker), Block link | ada (P3): ⋮ › Block element, picker.js from Android's assets with a per-session token, a panel under the page, Undo on the note; Block link in P2's menu |
| My filters | ada (34) |
| Secure DNS | ada (35) |
| Clear browsing data, clear data on exit | ada (34) |
| Lock incognito tabs | P4: macOS Touch ID / password (`LAContext`, as iOS); Windows Hello later; hidden on Linux |
| Safe Browsing | ada (P3): macOS `fraudulentWebsiteWarningEnabled` on every page webview; Windows SmartScreen (`IsReputationCheckingRequired`); WebKitGTK none, said in Settings › Privacy and security |
| Dark mode for sites | tidak: WebKit has no darkening API (as iOS); WebView2's only follows the page's own dark style |

## Settings and system (SettingsScreen, Language, About)

| Android | Desktop |
|---|---|
| Groups: Ad blocking, Search, Privacy and security, Appearance, Tabs and browsing, Downloads, Accessibility, About | ada except Appearance (P4) |
| Make CTBrowser your default | ada on macOS (35); Linux and Windows with packaging |
| Appearance: Theme (same as device, light, dark), Language | P4 (Language reloads the chrome's strings) |
| Address bar top or bottom, Hide the toolbar when scrolling | tidak: desktop browsers keep the toolbar on top |
| Homepage (new tab page or an address), Home button | P4 |
| Toolbar button (New tab, Share, Bookmark, Voice, None) | P4 |
| Haptic feedback | tidak: no haptics on desktops |
| Force enable zoom | P4: trackpad pinch zoom (`allowsMagnification` on macOS) |
| Large files wait for Wi-Fi | P4 (the OS's expensive-network flag, as images) |
| Ask before downloading | ada (34) |
| Download progress and cancel | P1 (downloads panel) |
| Bookmarks, folders, import, export | ada (34) |
| Edit bookmark from the star | P1 (star opens the edit sheet when the page is saved) |
| Reading list (unread mark, Read later) | P4 |
| About, licences, list credits | ada (34) |
| Share diagnostics | P4 |
| First run (search engine, blocking level, regional lists) | P4 |
| Launcher shortcuts (New tab, New incognito tab) | P4: Dock menu on macOS, jump list on Windows |
| Search widget | tidak: no home screen widgets on desktops |
| Links to other apps (`mailto:`, `tel:`, app schemes) | P2: opened with the OS after a tap, asked first without one (as Android) |
| Translate, sync | backlog, as on the phones |

## Phases

| Phase | Content | Estimate |
|---|---|---|
| P1 | Part 1 (UI) plus paste and go, the "this page" card, trending, download progress and cancel, the bookmark edit sheet | 1.5 weeks |
| P2 | Page: own context menus, status pages, sign-in sheet, permission prompts, share, offline copy, reader, view source, links to other apps, PiP and file-upload checks, DRM on Windows | 1 week |
| P3 | Privacy and site control: privacy report, Site settings, HTTPS-first, DNT, GPC, WebRTC, images, element picker, Safe Browsing | 1 week |
| P4 | Tabs and settings: Undo close, groups, tab search, selection, close all, tabs in memory, Appearance, homepage and home button, toolbar button, force zoom, Wi-Fi wait, reading list, incognito lock, diagnostics, first run, Dock menu, voice search, rate card | 1 week |
| Then | Week 36 packaging (Mac App Store universal, MSIX, .deb and AppImage), week 37 release | as planned |

Each phase gets its own plan and runs like weeks 31–35: tests first, e2e hidden, one commit per task, and a report at the end. docs/09 §11.7's list is replaced by this table once P1 starts.
