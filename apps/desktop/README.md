# CTBrowser desktop (Tauri 2)

macOS, Windows and Linux in one app (ADR-31, `docs/decisions/2026-12-07-desktop-tauri.md`): the
chrome UI in TypeScript (`ui/`, tsc into ES modules, no bundler), ct_core in process, ad blocking per
OS in `src-tauri/src/engine/`. Plan and status: `docs/superpowers/plans/2026-12-08-desktop-app.md`;
screens and languages: `docs/superpowers/plans/2026-12-09-desktop-screens.md` (docs/09 §11.6).

```
npm ci && npm run build                    # the chrome UI (ui/dist, ui/fonts) and what the app carries of it (build/ui)
cd src-tauri && cargo run                  # the app
tool/check.sh desktop                      # tsc, fmt, clippy, unit tests (from the repo root)
CT_DESKTOP_CHECK=<mode> cargo run --features e2e   # end-to-end checks, see src/e2e/mod.rs
cargo tauri build --bundles dmg            # release package (macOS)
python3 -I tool/make_desktop_strings.py    # ui/i18n/<locale>.json from strings.xml (after new t()/tr() keys)
python3 -I tool/make_licenses.py --desktop # ui/licences.js for About (after dependency changes)
```

Text: every string the UI shows goes through `t("key")`/`plural()` in TypeScript or `tr("key")`/
`tr_args`/`tr_plural` in Rust, with a literal key from Android's strings.xml; desktop-only text is in
`strings/values*/strings.xml`, in all 13 languages.

Screens are tabs at `ctbrowser://settings`, `adblock`, `history`, `bookmarks`, `downloads`,
`about` and `recent`, drawn by the chrome (`ui/src/screens/`); a blank tab shows the new tab page.

Each window has three kinds of webview: the chrome (`chrome-w<n>`, tab strip, toolbar and the
bookmarks bar, 88 or 116 px over a page), one page webview per tab (`tab-<id>`), and the overlay
(`overlay-w<n>`, `overlay.html`): suggestions, the site panel, the bookmark sheet, the downloads
panel and tab hover cards, shown over the page (`src-tauri/src/overlay.rs`; P1 UI,
`docs/superpowers/plans/2026-12-09-desktop-p1-ui.md`, docs/09 §11.8).

Every menu item maps to one `menu::Action`; `menu::keys` holds each OS's shortcut (table in
docs/09 §11.7). Secure DNS is `src-tauri/src/secure_dns/` (the proxy and DoH, then one file per
OS that points the webviews at it).

e2e modes: `block`, `cache` (run twice on one `CT_DESKTOP_DATA`), `tabs`, `last-tab`, `schemes`,
`omnibox`, `ui`, `clicks`, `hardening`, `quit`, `cosmetic`, `frames`, `shield`, `blocked`,
`geometry`, `site`, `popup`, `windows`, `incognito`, `download`, `g3`, `i18n` (booted in
Indonesian), `screens`, `adblock`, `filters`, `history`, `bookmarks`, `downloads`, `about`, `menus`,
`recent`, `find`, `zoom`, `securedns` (the fixture answers DoH for `*.e2e.test`), `opened`, `single`
(Windows and Linux: a second start on the same data folder hands over its link and exits), the P1
UI modes `overlay`, `window`, `favicons`, `tabstrip`, `newtab`, `suggest` (the fixture stands in for
DuckDuckGo's suggestions and ctbrowser.com's trending), `toolbar`, `sitepanel`, `dlpanel` (a download
that grows over 4 s) and `bookmarksbar`, the P2 page modes `share`, `pagemenu`, `status`, `signin`,
`permission`, `applinks`, `offline`, `reader`, `source` (in `src/e2e/page.rs`), `pageshot` and
`pageshot-stop` (full-page screenshots, and how they end early; in `src/e2e/page_shot.rs`) and `pip`, the P3
privacy modes `sitepolicy`, `sitemedia`, `httpsfirst`, `privacysignals`, `privacyreport`, `picker`
(in `src/e2e/page.rs`), `sitesettings` and `safebrowsing`, `datasaver` (what a page still asks the
fixture for while the data saver holds, and the lists that wait with it) and `savertaps` (real mouse
clicks on held videos: the browser's button, the page's own, a cover, a frame, a link), both in
`src/e2e/page.rs`, the screens modes `shell` (the sidebar
item each address selects, and the drawer in a 640 px window) and `settingsrows` (selects, Secure DNS, the default
browser foot, settings search; settings it flips are put back), the P4 tabs and settings modes
`undo`, `tabsearch`, `selection`, `groups`, `groupeditor`, `memory`, `appearance`, `home`, `pinch`,
`welcome` (the first run page shows only in this mode), `dock` (macOS), `lock` (Touch ID answers
through a switch in the e2e build), `diagnostics`, `wifiwait` (the network is forced expensive and
the fixture serves a 21 MB file), and in `src/e2e/page.rs` `shortcut`, `reading` and `voice` (only
this mode has voice search; it hears "hello world" and opens no microphone), `profiles` (it also
times a switch with 12 open pages on each side) and `profiles-left` (what a switch, a closed tab or
a closed window leaves behind: downloads, files waiting for Wi-Fi, searches, Clear browsing data),
and the session pairs, each in order on one
`CT_DESKTOP_DATA` (sessions are saved only in `session*` and `profiles*`):
`session-save` then `session-restore` then `session-last`, `session-clear` then `session-cleared`,
`session-off` then `session-norestore`. Each prints `CT_DESKTOP {json}` with `"pass"`. With `CT_DESKTOP_CHECK` set
the windows stay hidden and the app has no Dock icon; downloads go to `CT_DESKTOP_DOWNLOADS`.
`tool/desktop_e2e.sh <modes>` runs several in a row on one temporary data folder, with downloads
in its `downloads/`. `CT_E2E_SANDBOX=1` runs them inside the App Sandbox, as the Mac App
Store build runs (an ad hoc signed `CTBrowser e2e.app`, id `com.ctbrowser.e2e`, with
`Entitlements.plist` plus access to `$TMPDIR`, and the app's own `Info.plist`); `CT_E2E_ARCH=x86_64`
builds for Intel and runs under Rosetta. The mode `shots` (`src/e2e/shots.rs`) is not a check but
the Mac App Store screenshots: `tool/mac_store_shots.sh <raw dir>` runs it per language
(docs/marketing/store-shots.md).

Page logic shared by the three engines (scripts, the main-frame decision, `ct` messages) is in
`src-tauri/src/pagekit.rs`; how each OS plugs it in is in docs/09 §3.8.

Linux builds and checks run in `tool/linux_dev.sh` (Docker, Xvfb); Windows is type-checked from the
Mac in `wincheck/`. Both are tested on VMs once the macOS app is complete.

`preview/` shows the chrome UI in a browser with a fake app behind it (`python3 -m http.server -d
apps/desktop`, then `/preview/`), for looking at light, dark and incognito without the app.

## Packages

- macOS: `tool/build_mas.sh` (Mac App Store) and `tool/build_dmg.sh` (direct download).
- Windows: `tool/build_msix.ps1 -Version <v>` (Microsoft Store MSIX; `-Test -Features e2e` for the
  install test `tool/msix_smoke.ps1`).
- Linux: `snap/snapcraft.yaml` (`snapcraft pack --destructive-mode` on Ubuntu 24.04; install test
  `tool/snap_smoke.sh`; the throwaway test VM in `tool/vm/linux/`), and `npx @tauri-apps/cli build
  --bundles deb`.
- The main e2e mode list, for local and CI runs: `tool/desktop_e2e_main.txt`.
