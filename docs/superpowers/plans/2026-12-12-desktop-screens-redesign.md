# Desktop Screens Redesign Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Every `ctbrowser://` screen on desktop is drawn in a desktop shell instead of Android's list layout:
- a header with the screen's name and search box;
- a sidebar where the screen has sections;
- outlined cards with 40 px rows;
- native `<select>` dropdowns and native row menus.

**Architecture:**
- `screens/shell.ts` holds a pure `placeOf(root, sub)` that maps an address to its shell and sidebar item, and `buildShell` for the DOM.
- `screen.ts` wraps every screen except the new tab page and View page source in its shell, then lets the screen's renderer fill the content column.
- The kit (`kit.ts`) gains `selectRow`, `headerSearch`, `setHeaderActions`, `setSidebarItems`, `setSidebarFoot` and `rowMenu`.
- `rowMenu` is backed by a new Rust command `screen_menu` that pops a native menu and answers through a `screen-menu` event, the same way the page menu's `pm-<n>` ids work.
- The look is CSS only (`styles/screens.css`). The class names e2e uses today (`.row`, `.row-title`, `.row-wrap`, `.row-actions`, `.card`, `dialog.sheet`) stay.

**Tech Stack:** TypeScript Web Components (tsc, no bundler), CSS custom properties from `styles/tokens.css`, Tauri 2.13 menus (`MenuBuilder`, `Window::popup_menu`), Rust e2e modes.

**Spec:** `docs/superpowers/specs/2026-12-12-desktop-screens-redesign-design.md` (approved by the owner 12 December 2026, "setuju").

## Global Constraints

- **Scope:**
  - Desktop only: `apps/desktop/ui`, plus the new Rust command and the e2e. Android and iOS are untouched.
  - The tab strip, toolbar, overlay, new tab page and View page source keep their look.
- **No new features:** same settings, actions and texts. Bookmarks gets no search.
- **Spec corrections (ledger them as rulings):**
  - The spec's "existing `highlight.ts` mark" does not exist: `highlight.ts` colours page source. Task 3 adds `find.ts`.
  - The spec's unit test for the search text across a redraw is an e2e check here (Task 3), because the redraw needs the real screen.
- **Text:**
  - UI text comes from Android `strings.xml`, with literal keys in `t()`.
  - New desktop strings only in `apps/desktop/strings`, in all 13 languages. This plan adds exactly two: `search_settings` ("Search settings") and `no_settings_match` ("No settings match").
  - `python3 -I tool/make_desktop_strings.py --check` exits 0 in every task.
- **Look (DESIGN.md tokens only):**
  - Dials ENERGY 1 / RHYTHM 1 / MOTION 1: hover and focus states only, no page transitions.
  - Spacing comes only from the scale 4, 8, 12, 16, 24, 32 px.
  - Radii: 12 for cards and dialogs; 8 for controls, buttons and sidebar items; pill only for the header search box.
  - No shadows except dialogs.
  - antislop DURING for every UI edit.
- **Commands:** a new command is registered in `main.rs`, `build.rs` and `capabilities/chrome.json`.
- **Dependencies:** no new crate, no npm package.
- **e2e:**
  - Hidden and in the background: `nice -n 10 tool/desktop_e2e.sh <modes>` with `run_in_background`.
  - A mode that changes a setting, a bookmark or a download puts it back.
  - Every task runs its own modes plus `screens menus`.
- **Size:**
  - The DMG budget is 4,000,000 B, and after ADR-33 the DMG is 3,792,959 B.
  - Task 8 measures and reports the new size.
  - A task whose UI adds more than 15 KB gzip to `ui/dist` gets a ledger line.
- **Visual check:**
  - Each UI task ends with a look at the screens it changed, in `apps/desktop/preview` (Task 1 extends its mock). Serve it with `python3 -I -m http.server -d apps/desktop`.
  - Take Playwright screenshots at 640 and 1280 px, light and dark, and save them in the plan's workspace.
  - Never capture the owner's screen.
- **Platforms:** macOS checks only (no Docker; Linux and Windows tests wait for the owner). `apps/desktop/wincheck` must still pass (`cargo check -q --target x86_64-pc-windows-msvc`).
- **Commits:** local on `native-apps` with the session's attribution trailer. No push, no merge.

## Review Focus

1. **The search text across a redraw.** The person types in Search settings, then flips a switch in the results. The box keeps its text, its focus and the results; it is not emptied and the list does not jump. (Task 3 test `search_survives_redraw`.)
2. **The window at its minimum, 640 px.** No screen scrolls sideways and no text spills its row. The drawer opens, closes with Escape and gives focus back to the Menu button. (Task 1 e2e `shell` checks every address.)
3. **A `<select>` changed by keyboard.** Arrow keys on a focused select save the new choice once, not once per key-up, and a select reached by Tab saves nothing. (Task 2 e2e: focus, blur, then the setting is unchanged.)
4. **A row menu closed without a choice.** Escape on the native menu, then another row's menu: the second choice acts on the second row, never on the first. (Task 5 Rust unit test `screen_menu_answers_the_last_menu_only`.)
5. **Secure DNS Custom with a bad address.** The error shows under the field, the stored setting keeps its old value, and the select still shows Custom until the person picks another option. (Task 2 e2e.)

---

### Task 1: Shell, routing and the desktop kit

**Files:**
- Create: `apps/desktop/ui/src/screens/shell.ts`
- Modify: `apps/desktop/ui/src/screens/screen.ts` (draw the shell, keep scroll on `.shell-content`)
- Modify: `apps/desktop/ui/src/screens/kit.ts` (`page()`, `headerSearch`, `setHeaderActions`, `setSidebarItems`, `setSidebarFoot`, `selectRow`, `plainPage`)
- Modify: `apps/desktop/ui/src/icons.ts` (add Material `menu`, the three-line icon)
- Modify: `apps/desktop/preview/mock.js`:
  - `?url=<address>` makes the active tab that screen;
  - fixed answers for the core calls the screens make: default settings, `about_info`, `default_browser` `{supported: true, is_default: false}`, an engine status, three history visits, a folder with two bookmarks, two downloads (one finished, one failed).
- Rewrite: `apps/desktop/ui/styles/screens.css`
- Test: `apps/desktop/ui/test/shell.test.mjs`; e2e mode `shell` in `apps/desktop/src-tauri/src/e2e/features.rs`; update the `screens` mode in `e2e/mod.rs`

**Interfaces:**
- Produces (`shell.ts`):
  - `type ShellKind = "settings" | "history" | "bookmarks" | "downloads" | "privacy" | "none"`
  - `interface Place { shell: ShellKind; item: string | null }`
  - `function placeOf(root: string, sub: string): Place`
  - `interface SidebarItem { id: string; label: string; icon: string; url: string; depth?: number }`
  - `function sidebarItems(shell: ShellKind): SidebarItem[]`: the static items of Settings and History; Bookmarks gets only its top item here.
  - `function shellName(shell: ShellKind): string`
  - `function buildShell(place: Place): ShellParts`, where `ShellParts = { root, header, name, search, actions, sidebar, foot, content }` (HTMLElements, `search` an empty slot).
- Produces (`kit.ts`):
  - `headerSearch(o: { placeholder: string; value: string; onInput: (q: string) => void }): HTMLInputElement`
  - `setHeaderActions(...nodes: Node[]): void`
  - `setSidebarItems(items: SidebarItem[], current: string | null): void`
  - `setSidebarFoot(node: Node | null): void`
  - `selectRow(o: { title: string; subtitle?: string; value: string; options: [string, string][]; onChange: (v: string) => void | Promise<void>; disabled?: boolean }): HTMLElement`
  - `plainPage(): HTMLElement`: a page section without a heading, for shells whose header name is the h1.
  - `page(title, back?)` keeps its signature.

- [ ] **Step 1: Write the failing unit tests** in `test/shell.test.mjs`, importing `placeOf` from `../dist/screens/shell.js` with the same `HTMLElement`/`customElements` stubs as `screens.test.mjs`. Every row of the spec's table:

```js
const cases = [
  ["settings", "", "settings", "adblock"], ["settings", "search", "settings", "search"],
  ["settings", "privacy", "settings", "privacy"], ["settings", "tabs", "settings", "tabs"],
  ["settings", "downloads", "settings", "downloads"], ["settings", "accessibility", "settings", "accessibility"],
  ["settings", "nope", "settings", "adblock"], ["adblock", "", "settings", "adblock"],
  ["adblock", "lists", "settings", "adblock"], ["adblock", "my-filters", "settings", "adblock"],
  ["site-settings", "", "settings", "privacy"], ["site-settings", "news.example", "settings", "privacy"],
  ["about", "licences", "settings", "about"], ["history", "", "history", "history"],
  ["history", "clear", "history", "clear"], ["history", "x", "history", "history"],
  ["recent", "", "history", "recent"], ["bookmarks", "", "bookmarks", "root"],
  ["bookmarks", "12", "bookmarks", "12"], ["bookmarks", "x", "bookmarks", "root"],
  ["downloads", "", "downloads", null], ["privacy", "https://a.example/", "privacy", null],
  ["source", "https://a.example/", "none", null], ["newtab", "", "none", null],
];
test("place_of_every_address", () => { for (const [r, s, shell, item] of cases) assert.deepEqual(placeOf(r, s), { shell, item }, `${r}/${s}`); });
test("settings_sidebar_follows_android_order", () => assert.deepEqual(sidebarItems("settings").map((i) => i.id), ["adblock", "search", "privacy", "tabs", "downloads", "accessibility", "about"]));
test("history_sidebar", () => assert.deepEqual(sidebarItems("history").map((i) => i.url), ["ctbrowser://history", "ctbrowser://recent", "ctbrowser://history/clear"]));
```

- [ ] **Step 2: Run and see it fail.** Run `cd apps/desktop && npm test 2>&1 | tail -5`. Expected: FAIL, `Cannot find module …/dist/screens/shell.js`.

- [ ] **Step 3: Implement `shell.ts`.**
  - **Settings items:** ad_blocking/`shield` → `ctbrowser://adblock`, search/`search`, privacy_and_security/`lock`, tabs_and_browsing/`tab`, downloads/`download`, accessibility/`eyeglasses` → `ctbrowser://settings/<id>`, then about_ctbrowser/`info` → `ctbrowser://about`.
  - **History items:** history/`history`, recent_tabs/`tab`, clear_browsing_data/`delete-sweep`.
  - **Shell names:** settings, history, bookmarks, downloads, privacy_report.
  - **Header:** `.shell-menu` (an icon button labelled `t("menu")`), `.shell-name`, the `.shell-search` slot and `.shell-actions`.
  - **Name and h1:** `.shell-name` is an `h1` for the downloads and privacy shells and a `span` elsewhere.
  - **Sidebar and content:** a `nav.shell-sidebar` labelled with the shell name, holding `button.shell-item` (icon and label) with `aria-current="page"` on the current item and `--depth` set from `depth`, then a `.shell-foot`; a `.shell-content` that holds a `.screen-body`.
  - **Drawer:**
    - `.shell-menu` toggles `data-drawer="open"` on the root.
    - Escape, a click outside `.shell-sidebar` or picking an item closes it.
    - Opening focuses the current item; closing focuses `.shell-menu`.

Window width:
- The window cannot get narrower than 640 px (`window.rs`, `min_inner_size(640.0, 480.0)`).
- So the spec's 480 px case and its "hide the header name below 600 px" rule can never occur and are not built.
- Ledger this as a ruling.

- [ ] **Step 4: Wire `screen.ts`.**
  - `draw()` builds `buildShell(placeOf(root, sub))` for every root except `newtab` and `source`, hands it to the kit, and passes `parts.content.querySelector(".screen-body")` to the renderer as `host`.
  - Scroll is kept on `.shell-content`.
  - If the old header search input had focus, the new one gets focus with the same selection.
  - Focus on navigation goes to the first `h1` (header or content), as now.
  - A content h1 whose text equals the shell name (History, the Bookmarks top) gets the `visually-hidden` class.

- [ ] **Step 5: Kit and CSS.** Rewrite `screens.css` to the spec's sizes:

  | Part | Values |
  |---|---|
  | Header | 56 px, 1 px `line` under it |
  | Name | 18/600 in a block 240 px wide |
  | Search pill | 36 px high, up to 560 px, `field`, `search` icon, × clear (`clear_search`) |
  | Sidebar | 240 px; items 36 px, radius 8, icon 20, label 14 (600 and `accent-pill` behind when current); `padding-inline-start: calc(12px + var(--depth, 0) * 16px)` |
  | Content | max 720 px, centred, padding 24 px top and 32 px sides; `.shell-content` scrolls, header and sidebar stay |
  | Card | transparent, 1 px `line`, radius 12, full-width 1 px dividers, 16 px between cards |
  | Section title | 13/600 `ink-muted`, 20 px above and 8 px under |
  | Row | min 40 px, padding 8 px 16 px, title 14/20, subtitle 12.5/18 `ink-muted` |
  | Row states | hover `ink` 4 %; `:focus-visible` 2 px `accent` inset |
  | Row icon | `.row-icon` 20 px |
  | `select.select` | 32 px, 160–280 px, radius 8, `field`, 1 px `line`, `appearance: none`, `expand-more` icon |
  | Buttons in `ct-screen` and `dialog.sheet` | 32 px, radius 8, 13.5/600; secondary outlined; primary `accent` and `on-accent` |
  | `ct-screen .field` | 32 px, radius 8 |
  | `dialog.sheet` | 420 px wide, radius 12, padding 20 px 24 px, title 16/600 |
  | `.row-actions` buttons | hidden until `.row-wrap:hover` or `:focus-within`, and always reachable by Tab (`opacity`, not `display`) |

  - **Narrow windows:** `@media (max-width: 859px)` takes the sidebar out of the grid. It becomes a fixed drawer (`paper`, 1 px `line` edge) shown only with `[data-drawer=open]`, and `.shell-menu` shows.
  - **Spacing:** every gap and padding comes from the scale.
  - **Kit:** `selectRow` puts a `select.select` labelled with the title into a `div.row`. It saves on `change` only, never on `input` or `focus`.

- [ ] **Step 6: Run the unit tests.** Run `npm test 2>&1 | grep -E "^ℹ (pass|fail)"`. Expected: `ℹ fail 0`.

- [ ] **Step 7: Write e2e mode `shell`** in `features.rs`, and change the `screens` mode in `mod.rs`.
  - **`shell`, for each address of the Step 1 table except `source` and `newtab`** (use `fixture` pages for `privacy/<url>`), navigate the blank tab and check:
    - `.shell-item[aria-current=page]` has the label of the expected item;
    - `downloads` and `privacy` have no `.shell-sidebar`.
  - **`shell` at the window minimum:** set the window to 640×600 with `set_size(LogicalSize)`, then for every address:
    - `ct-screen .shell-content` has `scrollWidth <= clientWidth`;
    - `.shell-sidebar` is not visible;
    - clicking `.shell-menu` makes it visible and moves focus into it;
    - dispatching Escape hides it and puts focus back on `.shell-menu`.
  - **`shell` at 1280×800:** `.shell-sidebar` is visible and `.shell-menu` is hidden. Put the window size back afterwards.
  - **`screens` mode:** the Task 3 part of it now expects the sidebar labels (`.shell-item` text, the seven groups) instead of hub rows. It opens Tabs and browsing by clicking its `.shell-item`.

- [ ] **Step 8: Run e2e.** Run `nice -n 10 tool/desktop_e2e.sh shell screens menus` in the background. Expected: three lines with `"pass":true`, exit 0.

- [ ] **Step 9: Run the checks.** Run:
  - `cd apps/desktop/src-tauri && cargo fmt && cargo test -q && cargo clippy -q --all-targets -- -D warnings && cargo clippy -q --all-targets --features e2e -- -D warnings`;
  - `python3 -I tool/make_desktop_strings.py --check`.
  Expected: all exit 0.

- [ ] **Step 10: Commit** `feat(desktop): screen shell with header and sidebar`.

### Task 2: Settings groups on desktop rows

**Files:**
- Modify: `apps/desktop/ui/src/settings.ts` (`secureDnsChoice`)
- Modify: `apps/desktop/ui/src/screens/settings.ts`
- Modify: `apps/desktop/ui/src/screens/adblock.ts` (export the main page renderer)
- Test: `apps/desktop/ui/test/settings.test.mjs`; e2e `screens` and `securedns` modes, and new mode `settingsrows` in `features.rs`

**Interfaces:**
- Consumes: Task 1's `selectRow`, `setSidebarFoot`, `placeOf`.
- Produces:
  - `type Group = "search" | "privacy" | "tabs" | "downloads" | "accessibility"`
  - `GROUP_RENDERERS: Record<Group, (s: Settings) => Promise<HTMLElement[]>>` in `settings.ts`, returning that group's cards.
  - `renderAdblockMain(host: HTMLElement): Promise<void>` exported from `adblock.ts`.
  - Task 3 calls both of these for the search.

- [ ] **Step 1: Failing unit test** in `settings.test.mjs`: `secureDnsChoice` maps the stored value to what the select shows.

```js
test("secure_dns_select_value", () => {
  assert.equal(secureDnsChoice("off"), "off");
  assert.equal(secureDnsChoice("cloudflare"), "cloudflare");
  assert.equal(secureDnsChoice("https://dns.example/dns-query"), "custom");
});
```

  Export `secureDnsChoice(stored: string): string` from `apps/desktop/ui/src/settings.ts`; the test imports `../dist/settings.js`. Run `npm test`. Expected: FAIL, `secureDnsChoice is not a function`.

- [ ] **Step 2: Implement.**
  - **`settings.ts` renders:**
    - sub `""` (and unknown subs) → `renderAdblockMain`;
    - each group → `page(groupTitle)` followed by `GROUP_RENDERERS[group](s)`.
    - Settings rows lose their `icon`.
  - **Selects:**
    - Search engine → `selectRow` over `ENGINES`.
    - Text size → `selectRow` over `textSizes()`.
    - Secure DNS → `selectRow` over off, `RESOLVERS` and custom.
  - **Secure DNS Custom:**
    - The row below holds a `.field` (placeholder `custom_resolver_hint`) and a `use_address` button, plus `p.problem` for `secure_dns_address_must_start` when `resolverAddressOk` fails.
    - It saves only a valid address. The select keeps "custom" while the field shows.
    - A saved custom address shows the field filled.
    - `secure_dns_next_start` still notifies.
  - **Default browser:** when `showDefaultTile(browser)` holds, `setSidebarFoot` gets a `.shell-default` block: `links_from_other_apps_open_here` in muted text, then a secondary button `make_ctbrowser_your_default`. The button calls `default_browser_set` and then `redraw()`. The old top card goes.
  - **Linux:** the Linux Safe Browsing note stays at the end of Privacy and security.
  - **Ad blocking page:** `adblock.ts` main page in the new rows. This week's count stays the one 40/600 number. The segmented control is 32 px. The Filter lists and My filters rows keep their chevrons.

- [ ] **Step 3: Unit tests pass.** Run `npm test 2>&1 | grep -E "^ℹ fail"`. Expected: `ℹ fail 0`.

- [ ] **Step 4: e2e.**
  - **`settingsrows` mode** (puts everything back):
    1. Open `ctbrowser://settings/search`. Set the Search engine select to a different engine by assigning `value` and dispatching `change`. The core's `search_engine` changes, then put it back.
    2. Focus the select, dispatch `blur` without `change`: the setting is unchanged.
    3. Open `ctbrowser://settings/privacy` and set Secure DNS to `custom`. The field shows; type `dns.example` and press the `use_address` button.
       - `.problem` shows `secure_dns_address_must_start`.
       - The core's `secure_dns` is still the old value.
       - The select still reads `custom`.
       - Put the old value back.
    4. On macOS (a dev build is never the default), `.shell-sidebar .shell-default` exists and `.screen-body` has no `make_ctbrowser_your_default` text.
  - **`securedns` mode:** read the select's selected option text instead of `.row-value`.
  - **`screens` mode:** keep the switch flip (`reopen_tabs_on_start` under Tabs and browsing).

- [ ] **Step 5: Run e2e.** Run `nice -n 10 tool/desktop_e2e.sh settingsrows securedns screens menus shell` in the background. Expected: all `"pass":true`.

- [ ] **Step 6: Checks** as in Task 1 Step 9, then commit `feat(desktop): settings groups as desktop rows`.

### Task 3: Search settings

**Files:**
- Create: `apps/desktop/ui/src/screens/find.ts` (matcher and marking, pure)
- Modify: `apps/desktop/ui/src/screens/settings.ts` (header search, results)
- Modify: `apps/desktop/strings/values*/strings.xml` (13 files: `search_settings`, `no_settings_match`); regenerate with `python3 -I tool/make_desktop_strings.py`
- Test: `apps/desktop/ui/test/find.test.mjs`; e2e mode `settingsrows` (more checks)

**Interfaces:**
- Consumes: Task 2's `GROUP_RENDERERS`, `renderAdblockMain`; Task 1's `headerSearch`.
- Produces:
  - `matches(text: string, query: string): boolean`: every word of `query` is in `text`, ignoring case and accents (NFD, marks stripped).
  - `marked(text: string, query: string): (string | HTMLElement)[]`: the text with each matched word in a `mark`, as text nodes only.

- [ ] **Step 1: Failing tests** in `find.test.mjs`:

```js
test("matches_case_and_accents", () => { assert.ok(matches("Sécure DNS", "secure dns")); assert.ok(matches("Always use secure connections", "SECURE always")); });
test("matches_every_word", () => assert.equal(matches("Search engine", "search tabs"), false));
test("blank_query_matches_nothing", () => assert.equal(matches("Search engine", "  "), false));
test("marked_keeps_text", () => assert.equal(marked("Search engine", "eng").map((p) => typeof p === "string" ? p : `[${p.textContent}]`).join(""), "Search [eng]ine"));
```

  `marked` needs `document`. Give the test a minimal `globalThis.document = { createElement: (t) => ({ tagName: t, textContent: "", append(x) { this.textContent += x; } }) }`. Run `npm test`. Expected: FAIL, module not found.

- [ ] **Step 2: Implement `find.ts`, then the search in `settings.ts`.**
  - **Box:** `headerSearch({ placeholder: t("search_settings"), value: query, onInput })`. `query` is a module variable, so a `redraw()` keeps it.
  - **Results** (query not blank, on any settings-shell address):
    - The content shows, for the Ad blocking main page and each `Group` in sidebar order, the rows of that group whose `.row-title` plus `.row-sub` text `matches`.
    - Each group with hits gets an `h2.section-title` with the group name and one card.
    - Titles are re-rendered with `marked`.
    - No hits: `p.screen-empty` with `no_settings_match`.
    - No sidebar item is current while results show.
  - **Clearing:** Escape in the box, or its ×, clears `query` and redraws the page the address names.
  - **Strings:** add the two strings to all 13 `values*/strings.xml` with real translations, matching each file's existing tone, then regenerate.

- [ ] **Step 3: Unit tests pass**, and `python3 -I tool/make_desktop_strings.py --check` exits 0.

- [ ] **Step 4: Failing e2e first** (Review Focus 1). In `settingsrows`, type `a` into `.shell-search input` (set `value`, dispatch `input`) on `ctbrowser://settings/tabs`, then check:
  - at least 2 `h2.section-title` in the results;
  - the text includes `tr("search_engine")` and `tr("always_use_secure_connections")`.

  `search_survives_redraw`:
  1. Click the `reopen_tabs_on_start` switch inside the results.
  2. The input still has `a`, `document.activeElement` is not `body`, the results still show, and the setting flipped. Put it back.

  Then type `zzqx`: `no_settings_match` shows. Escape: the Tabs and browsing page shows with its sidebar item current. Run `nice -n 10 tool/desktop_e2e.sh settingsrows` before Step 2's settings part exists to see it fail, then after it to see it pass.

- [ ] **Step 5: Run e2e.** Run `nice -n 10 tool/desktop_e2e.sh settingsrows screens menus` in the background. Expected: all pass.

- [ ] **Step 6: Checks** as in Task 1 Step 9, then commit `feat(desktop): search settings`.

### Task 4: Ad blocking pages, Site settings and About in the Settings shell

**Files:**
- Modify: `apps/desktop/ui/src/screens/adblock.ts` (My filters), `lists.ts`, `sitesettings.ts`, `about.ts`
- Test: `apps/desktop/ui/test/sitesettings.test.mjs` (existing, must stay green); e2e modes `adblock`, `filters`, `about`, `sitesettings`

**Interfaces:**
- Consumes: Task 1's `selectRow`, `page(title, back)`.
- Produces: nothing new.

- [ ] **Step 1: Change the e2e first** (they fail until Step 2). `sitesettings` (`features.rs` around the `click_in_sheet(".choice", …)` calls) sets the permission, Images and User agent `select` instead of picking in `dialog.sheet .choice`. Run `nice -n 10 tool/desktop_e2e.sh sitesettings`. Expected: FAIL, the select is not found.

- [ ] **Step 2: Implement.**
  - **Site settings:**
    - Images, User agent and each permission become `selectRow` with today's options and labels (`stateLabel`, `agentChoice`). The three `choose()` calls in `sitesettings.ts` go.
    - Site rows keep their site letter or icon (20 px).
    - "Reset" stays a confirm dialog.
  - **Filter lists:** the folding groups stay, with rows 40/52 px and outlined cards.
  - **My filters:** the editor keeps its monospace `textarea`.
  - **About:** rows without icons. Licences and list authors are sub-pages with back.
  - **Headers:** every sub-page uses `page(title, back)`.

- [ ] **Step 3: Unit tests.** Run `npm test`. Expected: `ℹ fail 0`.

- [ ] **Step 4: Run e2e.** Run `nice -n 10 tool/desktop_e2e.sh sitesettings adblock filters about screens menus` in the background. Expected: all pass (update a selector only where a check read a removed `.row-icon` or `.choice`).

- [ ] **Step 5: Checks**, then commit `feat(desktop): ad blocking, site settings and about in the settings shell`.

### Task 5: Native row menus and Downloads

**Files:**
- Modify: `apps/desktop/src-tauri/src/menu.rs` (`ScreenMenuShown`, `SCREEN_MENU`, `screen_menu`, `screen_menu_target`, `screen_menu_pick`, `sm-` in `handle`)
- Modify: `apps/desktop/src-tauri/src/commands.rs` (command `screen_menu`), `main.rs`, `build.rs`, `capabilities/chrome.json` (`allow-screen-menu`)
- Modify: `apps/desktop/ui/src/screens/kit.ts` (`rowMenu`), `apps/desktop/ui/src/screens/downloads.ts`
- Test: Rust unit tests in `menu.rs`; e2e `downloads` mode in `e2e/mod.rs`

**Interfaces:**
- Produces (Rust):
  - `pub struct ScreenMenuItem { pub id: String, pub label: String }` (Deserialize)
  - `#[tauri::command] pub async fn screen_menu(app: AppHandle, webview: Webview, key: String, items: Vec<ScreenMenuItem>) -> Result<(), String>`
  - `fn screen_menu_target(shown: &ScreenMenuShown, menu_id: &str) -> Option<(u32, String, String)>` returns `(window, key, item id)` for `sm-<n>`.
  - `#[cfg(feature = "e2e")] pub fn screen_menu_pick(app: &AppHandle, index: usize)`
  - The event `screen-menu` with `{ key: string, id: string }` goes to `window::chrome(n)`.
- Produces (TS): `rowMenu(items: { id: string; label: string }[], run: (id: string) => void): void`. It registers one `listen("screen-menu")` for the module. Each call makes a fresh random `key`, so only the last menu's `run` can fire.

- [ ] **Step 1: Failing Rust tests** in `menu.rs`'s test module:

```rust
#[test]
fn screen_menu_answers_the_last_menu_only() {
    let shown = ScreenMenuShown { window: 2, key: "k2".into(), ids: vec!["open".into(), "remove".into()] };
    assert_eq!(screen_menu_target(&shown, "sm-1"), Some((2, "k2".into(), "remove".into())));
    assert_eq!(screen_menu_target(&shown, "sm-2"), None);
    assert_eq!(screen_menu_target(&shown, "pm-1"), None);
    assert_eq!(screen_menu_target(&shown, "sm-x"), None);
}
```

  Run `cargo test -q screen_menu`. Expected: FAIL, `cannot find struct ScreenMenuShown`.

- [ ] **Step 2: Implement the Rust side.**
  - **`screen_menu`:**
    - Builds a `MenuBuilder` with `sm-<i>` items.
    - Stores `ScreenMenuShown { window, key, ids }` (replacing any older one).
    - Under `e2e`, records `"screenmenu"` as the labels joined with `|` and does not pop.
    - Otherwise pops with `webview.window().popup_menu`.
  - **`handle`:** an `sm-` id emits `screen-menu` through `screen_menu_target`.
  - **`screen_menu_pick`:** emits for `ids[index]`.
  - **Registration:** in `main.rs`, `build.rs` and `capabilities/chrome.json`.
  - Run `cargo test -q screen_menu`. Expected: PASS.

- [ ] **Step 3: Downloads.**
  - **Layout:** `plainPage()` (the header name is the h1). `headerSearch` with `search_downloads` replaces the `.screen-tools` field. Day groups keep their `h2.section-title` and one card each.
  - **Row (52 px):** file-type icon 20 px, name, status line. A 2 px `accent` progress bar shows while a file downloads.
  - **Actions:** Show in folder is an icon button in `.row-actions`. Then a `more-vert` button calls `rowMenu` with today's items (Open, Show, Delete file for a finished file; Remove from list for every file). Right-click on the row opens the same menu. `choose()` goes from `downloads.ts`.

- [ ] **Step 4: Change the e2e** `downloads` mode (`mod.rs` around `options(&app, …)`):
  - Click the row's `more-vert`.
  - Read `super::recorded("screenmenu").last()` instead of `dialog.sheet .choice`.
  - Pick Delete file with `crate::menu::screen_menu_pick(a, 2)` on the main thread.
  - Expected labels: failed file `remove_from_list`; finished file `open|show|delete_file|remove_from_list`.

- [ ] **Step 5: Run e2e.** Run `nice -n 10 tool/desktop_e2e.sh downloads dlpanel screens menus shell` in the background. Expected: all pass.

- [ ] **Step 6: Checks** (Task 1 Step 9, plus `cd apps/desktop/wincheck && cargo check -q --target x86_64-pc-windows-msvc`), then commit `feat(desktop): native row menus, downloads on desktop rows`.

### Task 6: Bookmarks with a folder sidebar

**Files:**
- Modify: `apps/desktop/ui/src/screens/bookmarks.ts`
- Test: `apps/desktop/ui/test/bookmarks.test.mjs` (new); e2e `bookmarks` mode in `e2e/mod.rs`

**Interfaces:**
- Consumes: Task 1's `setSidebarItems`, `setHeaderActions`; Task 5's `rowMenu`.
- Produces: `folderTree(folders: { id: number; parent_id: number | null; title: string; position: number }[]): { id: number; title: string; depth: number }[]`.
  - The top folder (`parent_id === null`) comes first, at depth 0 with an empty title (the screen labels it `t("bookmarks")`).
  - Then depth-first, siblings by `position`.
  - A folder whose parent is missing is left out.

- [ ] **Step 1: Failing test:**

```js
test("folder_tree_depth_first", () => {
  const f = [{ id: 1, parent_id: null, title: "", position: 0 }, { id: 5, parent_id: 1, title: "B", position: 1 },
             { id: 4, parent_id: 1, title: "A", position: 0 }, { id: 6, parent_id: 4, title: "A1", position: 0 }, { id: 9, parent_id: 77, title: "lost", position: 0 }];
  assert.deepEqual(folderTree(f).map((x) => `${x.id}:${x.depth}`), ["1:0", "4:1", "6:2", "5:1"]);
});
```

  Import `folderTree` from `../dist/screens/bookmarks.js` with the stubs of `screens.test.mjs` and a stub `window.__TAURI_INTERNALS__`, as `settings.test.mjs` does. Run `npm test`. Expected: FAIL.

- [ ] **Step 2: Implement.**
  - **Sidebar:** `setSidebarItems` from `folderTree`. The url is `ctbrowser://bookmarks` for the top folder, else `ctbrowser://bookmarks/<id>`. The icon is `folder`, `depth` comes from the tree, and the current item is the folder shown.
  - **Header:** `setHeaderActions` gets a `more-vert` button labelled `more_options`. It calls `rowMenu` with New folder, Import bookmarks and Export bookmarks; their handlers stay today's.
  - **Rows:** folders first, then sites. Each row has an icon (folder, or the site letter or icon), the title and the domain in muted text, then a `more-vert` in `.row-actions`. Right-click opens the same menu: Open in new tab, Edit, Move to, Delete.
  - **Dialogs:** Move to keeps `choose()`, and Edit keeps `fields()`. The menu `choose()` goes.
  - **Back:** the in-page back button goes, because the sidebar is the way up. Sub-folders still get `page(title)` without back.
  - **Empty states:** as today.

- [ ] **Step 3: Unit tests pass.**

- [ ] **Step 4: Change the e2e** `bookmarks` mode (`mod.rs` around `press(&app, "dialog.sheet", tr("move_to"))`). The row menu now comes from `recorded("screenmenu")` and `screen_menu_pick`; Move to's dialog, Edit's fields and the Delete confirm stay `dialog.sheet`. Add checks:
  - the sidebar lists the folder created by the mode at depth 1;
  - the header ⋮ records `new_folder|import_bookmarks|export_bookmarks`.

- [ ] **Step 5: Run e2e.** Run `nice -n 10 tool/desktop_e2e.sh bookmarks bookmarksbar screens menus shell` in the background. Expected: all pass.

- [ ] **Step 6: Checks**, then commit `feat(desktop): bookmarks with a folder sidebar`.

### Task 7: History, Recent tabs, Clear browsing data and the Privacy report

**Files:**
- Modify: `apps/desktop/ui/src/screens/history.ts`, `recent.ts`, `privacy.ts`
- Test: `apps/desktop/ui/test/history.test.mjs` (existing stays green); e2e modes `history`, `recent`, `privacyreport`

**Interfaces:**
- Consumes: Task 1's `headerSearch`, `selectRow`, `plainPage`.
- Produces: nothing new.

- [ ] **Step 1: Change the e2e first.** The `history` mode's clear-data part sets the time range with the `select` (assign `value`, dispatch `change`) instead of `choose`. The clear button stays `.button.primary.wide`. Run `nice -n 10 tool/desktop_e2e.sh history`. Expected: FAIL, the select is not found.

- [ ] **Step 2: Implement.**
  - **History:**
    - `headerSearch` with `search_history`; the `.screen-tools` search and the Clear browsing data button go, because the sidebar has it.
    - Day `h2.section-title`, one card per day.
    - **Row (40 px):** the time first (`.row-time`, tabular, `ink-muted`, 56 px), the site letter or icon at 16 px, the title on one line with an ellipsis, then the registered domain in `ink-muted`. The remove button sits in `.row-actions`.
    - ⌘/Ctrl-click and middle-click open in a new tab as now. No row menu.
  - **Clear browsing data:** `page(t("clear_browsing_data"))` without back. Time range is a `selectRow`; the three kinds are switch rows; the primary `.button.primary.wide` comes last.
  - **Recent tabs:** in the History shell, rows of 40 px.
  - **Privacy report:** `plainPage()`. Its section titles and outlined cards stay, rows are 40 px, and site rows keep a 16 px letter or icon.

- [ ] **Step 3: Unit tests.** Run `npm test`. Expected: `ℹ fail 0`.

- [ ] **Step 4: Run e2e.** Run `nice -n 10 tool/desktop_e2e.sh history recent privacyreport screens menus shell` in the background. Expected: all pass.

- [ ] **Step 5: Checks**, then commit `feat(desktop): history, recent tabs and privacy report on desktop rows`.

### Task 8: DESIGN.md, docs, full e2e, size, Delivery Gate

**Files:**
- Modify: `DESIGN.md` (§5, new subsection "Desktop screens"), `docs/09-browser-design.md` (§11.8 note, §8.5 sizes, version line), `docs/08-timeline.md` (a row or a status line for the redesign), `apps/desktop/README.md` (e2e modes `shell` and `settingsrows`)

- [ ] **Step 1: DESIGN.md.** Add the "Desktop screens" subsection under §5, in Indonesian like the file. It records:
  - the shell sizes and the sidebar;
  - rows of 40 and 52 px and the spacing scale;
  - radii of 12 and 8;
  - no icons in Settings rows;
  - native `<select>` and row menus;
  - the drawer under 860 px;
  - the dials ENERGY 1 / RHYTHM 1 / MOTION 1 for screens, and why.

  The mobile text stays unchanged.

- [ ] **Step 2: Full e2e.** Run `cache` first as the filler, then every mode named in `e2e/mod.rs`, `e2e/features.rs` and `e2e/page.rs`, in one `nice -n 10 tool/desktop_e2e.sh …` run in the background, with output to the workspace. Expected: every mode except the first `cache` prints `"pass":true`, exit 0.

- [ ] **Step 3: Size.**
  - Build: `cd apps/desktop/src-tauri && CARGO_TARGET_DIR=$PWD/target-size CI=true nice -n 10 cargo tauri build --bundles app,dmg` (never the owner's `target/release` bundle while it runs).
  - Record the DMG and binary bytes and `tar cf - ../ui/dist | gzip -9 | wc -c` in §8.5.
  - Expected: DMG ≤ 4,000,000 B.

- [ ] **Step 4: Delivery Gate.** Write the antislop Delivery Gate as PASS/FAIL lines with evidence in the ledger. Cover:
  - Block 1 Hard Gate: no em dash in UI text, contrast unchanged tokens, keyboard and focus, empty, loading and error states, both themes;
  - Block 2 Purpose Gate;
  - Block 3 Liveliness: dials, a focal point per screen, the domain-first motif in History and Bookmarks;
  - Block 4 Quality Locks.

  Look at every screen in light and dark by e2e screenshots of the hidden window, saved in the workspace, never of the owner's screen. A FAIL is fixed before Step 5.

- [ ] **Step 5: Checks and commit.** Run all checks: Task 1 Step 9, `npm test`, wincheck. Then commit `docs: desktop screens redesign`.
