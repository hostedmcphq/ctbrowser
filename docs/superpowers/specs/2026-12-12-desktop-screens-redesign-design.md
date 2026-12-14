# Desktop screens: a desktop layout, not the phone's — design

Date: 12 December 2026 · Status: draft for the owner · Branch: `native-apps`

## Why

The owner, looking at desktop Settings after P3: "UI settings dll masih buruk sekali tidak professional, harusnya UI mobile dan desktop harus berbeda." The desktop screens (`ctbrowser://` pages drawn by the chrome webview) copy Android's list screens: a 680 px column, 56 px rows with an icon on each, filled cards with 20 px corners, a chevron on every row, and a hop into a sub-page for each group. On a desktop window this reads as a phone app scaled up.

The screenshot also showed two bugs:

- the "Make CTBrowser your default" card sits above the "Settings" title;
- the gaps between cards differ.

The owner approved the direction on 12 December 2026 ("ya setuju"): the Chrome/Edge pattern. Settings stays in a tab, with a sidebar on the left and a search box on top. Rows are about 40 px high, choices are dropdowns, and History, Bookmarks and Downloads follow the same pattern.

## Goals

1. Every desktop screen uses one **shell**:
   - a header bar with the screen's name and, where the screen has one, its search box;
   - a sidebar where the screen has sections;
   - one content column.
2. **Settings:**
   - the sidebar lists the groups;
   - a search box finds any setting across groups;
   - each group shows all of its settings on one page, without a hop into a sub-page.
3. **Dense rows:**
   - rows are 40 px with one line and 52 px with a subtitle;
   - Settings rows have no icon;
   - cards have a thin outline;
   - choices are dropdowns in the row (`<select>`), not modal pickers;
   - row menus (⋮ and right-click) are native popup menus.
4. **History, Recent tabs, Clear browsing data** share a History shell with a sidebar. **Bookmarks** has a folder sidebar. **Downloads** and the **Privacy report** use the shell without a sidebar.
5. Both bugs from the screenshot are gone.
6. The window works at any width from 480 px up: the sidebar folds into a Menu button below 860 px.

## Non-goals

- Android and iOS: unchanged.
- The browser chrome is not part of this work: tab strip, toolbar, omnibox, overlay panels, find bar.
- The new tab page and View page source are not part of this work either.
- No new features:
  - the same settings, actions and texts as now, only laid out for a desktop;
  - Bookmarks gets no search, because the core has no bookmark search today.
- No new colour, font or dependency.

## Anti-goals

Any of these makes the work a failure even if it runs:
- a setting that changes without the person choosing it (a `<select>` firing on focus or on scroll);
- a control that only shows on hover and cannot be reached by keyboard;
- horizontal scrolling or clipped text at any window width from 480 px;
- a screen that loses its scroll position or search text when a setting changes (the existing `redraw()` keeps scroll; the new search must survive it too);
- the DMG going back over 4,000,000 B.

## Constraints

- **Text:**
  - Text comes from Android `strings.xml`.
  - Desktop-only strings go in `apps/desktop/strings` in all 13 languages.
  - Keys stay literal in `t()`.
  - `python3 -I tool/make_desktop_strings.py --check` must exit 0.
- **Addresses:**
  - Every screen keeps its `ctbrowser://` address. Menus, the site panel and e2e open screens by address.
  - Sub-pages keep their addresses: `settings/<group>`, `adblock/lists`, `site-settings/<host>`, `history/clear`, `about/licences`, and the rest.
- **Tokens:**
  - The DESIGN.md colours and the Atkinson font stay; dark mode follows the system.
  - The desktop gets smaller radii and sizes, written into DESIGN.md as a desktop subsection.
- **Size:** about 207 KB is left under the DMG budget after ADR-33. This work is CSS and TypeScript, expected under 15 KB gzip; measure it.
- **antislop DURING:**
  - Dials ENERGY 1 / RHYTHM 1 / MOTION 1 for the screens. MOTION drops from the app's 2 because settings pages are tools: hover and focus states only, no transitions between pages.
  - The Delivery Gate runs before handover.
- **Tests:**
  - e2e runs hidden and in the background.
  - The e2e modes that click screen rows (32 selectors in `src-tauri/src/e2e/`) move to the new markup in the same task that changes it.

## Approaches

1. **Chrome/Edge: settings in a tab, sidebar, search, dense rows** (chosen by the owner). Familiar to anyone who has used Chrome or Edge on a desktop. Every screen keeps its address. The kit and every screen get rewritten (about 2,500 lines of TS and CSS).
2. **Safari: a separate Settings window with a tab bar on top.** Native on macOS, but it needs a second window type with its own capability, `ctbrowser://settings` stops being a page, and History and Bookmarks don't fit the pattern. Not chosen.
3. **Restyle only: keep the Android structure, shrink rows and cards.** Cheapest, but it keeps the hop into sub-pages and the phone feel the owner rejected. Not chosen.

## The design

### Shell

```
┌───────────────────────────────────────────────────────────────────────┐
│ Settings              ( ⌕ Search settings                        )    │ 56 px header, 1 px line under it
├──────────────────┬────────────────────────────────────────────────────┤
│ ▣ Ad blocking    │   Privacy and security                             │ h1 20/600
│ ⌕ Search         │  ┌──────────────────────────────────────────────┐  │
│ ▣ Privacy and s… │  │ Clear browsing data                        › │  │ 40 px row
│ ▣ Tabs and brow… │  │ Site settings                              › │  │
│ ▣ Downloads      │  │ Always use secure connections         [on]   │  │ 52 px with subtitle
│ ▣ Accessibility  │  │   Upgrade to HTTPS and warn before…          │  │
│ ▣ About          │  └──────────────────────────────────────────────┘  │
│                  │  ┌──────────────────────────────────────────────┐  │
│                  │  │ Secure DNS                   [ Off        ▾] │  │ native <select>
│                  │  └──────────────────────────────────────────────┘  │
│ ┌──────────────┐ │                                                    │
│ │Links from ot…│ │                                                    │
│ │[Make CTBrow…]│ │                                                    │
│ └──────────────┘ │                                                    │
└──────────────────┴────────────────────────────────────────────────────┘
  sidebar 240 px      content: max 720 px, centred in the space left
```

- **Header (56 px):**
  - The screen's name sits on the left, 18/600, in a block as wide as the sidebar.
  - The search box sits in the middle: a pill 36 px high and up to 560 px wide, on `field`, with a search icon and a × to clear (`clear_search`). Search fields are among the pill uses DESIGN.md allows.
  - Header actions sit on the right, for example the Bookmarks ⋮.
  - A 1 px `line` runs under the header.
- **Sidebar (240 px, `paper`, no border):**
  - Items are buttons 36 px high with an icon (20 px, `ink-muted`) and a label (14/400).
  - The current item gets `accent-pill` behind it, radius 8, with the label at 600 and the icon in `ink`.
  - Items scroll if the window is short.
  - `aria-current="page"` marks the current item.
- **Content:**
  - A column up to 720 px wide, centred in the space next to the sidebar, with 24 px padding on top and 32 px at the sides.
  - Content scrolls on its own; the header and sidebar stay put.
- **Narrow windows (< 860 px):**
  - The sidebar leaves the layout.
  - A Menu button (`menu` string, new hamburger icon) appears before the header name and opens the sidebar as a drawer over the content.
  - Escape, a click outside or picking an item closes the drawer.
  - Focus moves into the drawer and back to the button.
  - Below 600 px the header name hides and the search box takes the width.
- **One h1 per screen:**
  - In a shell with a sidebar, the header name is plain text and the content's section or sub-page title is the h1.
  - In a shell without one (Downloads, Privacy report), the header name is the h1.
  - On navigation, focus goes to that h1, as `screen.ts` does now.
- **Sub-pages** are drawn in the content column:
  - a back icon button and the sub-page's title (h1 20/600) head the column;
  - the sidebar keeps its parent item current, for example Site settings under "Privacy and security".

Which shell, sidebar item and sub-page an address maps to:

| Address | Shell | Current sidebar item |
|---|---|---|
| `settings` | Settings | Ad blocking (it shows the Ad blocking page, the way `chrome://settings` shows its first section) |
| `settings/search`, `/privacy`, `/tabs`, `/downloads`, `/accessibility` | Settings | that group |
| `settings/<anything else>` | Settings | as `settings` |
| `adblock`, `adblock/lists`, `adblock/my-filters` (and any other `adblock/*`) | Settings | Ad blocking |
| `site-settings`, `site-settings/<host>` | Settings | Privacy and security |
| `about`, `about/licences`, `about/lists` | Settings | About CTBrowser |
| `history`, `history/clear`, `recent` | History: History, Recent tabs, Clear browsing data | the matching one |
| `bookmarks`, `bookmarks/<id>` | Bookmarks: the folder tree | that folder |
| `downloads` | Downloads (no sidebar) | none |
| `privacy` | Privacy report (no sidebar) | none |

The sidebar's group order is Android's: Ad blocking, Search, Privacy and security, Tabs and browsing, Downloads, Accessibility, About CTBrowser. Appearance joins in P4, between Privacy and Tabs as on Android.

**Default browser** (until CTBrowser is the default, as today's `showDefaultTile`):
- A box at the foot of the Settings sidebar holds `links_from_other_apps_open_here` in muted text above a secondary button `make_ctbrowser_your_default`.
- It replaces the card that sat above the title.
- In the narrow layout it sits at the foot of the drawer.

### Rows, cards and controls

- **Card:**
  - transparent on `paper`, with a 1 px `line` outline and radius 12;
  - 1 px `line` dividers run the full width between rows;
  - 16 px between cards;
  - no shadow.
- **Section heading** (where Android has one, such as "All sites" or "Permissions"): 13/600 `ink-muted`, 20 px above the card and 8 px under it.
- **Row:**
  - 40 px min height, padding 8 px 16 px;
  - title 14/20 `ink`; optional subtitle 12.5/18 `ink-muted` (row 52 px);
  - one trailing control, chosen in this order:
    - a switch, with the whole row as the control (`role="switch"`, as now);
    - a `<select>`;
    - a chevron for a sub-page;
    - a value in muted text;
    - buttons.
  - Hover: `ink` at 4 %. `:focus-visible`: a 2 px `accent` ring inset.
- **No icons in Settings rows.** Icons move to the sidebar. Lists of things keep a leading mark 20 px wide: a site icon or letter, a folder, a file type. This covers History, Bookmarks, Downloads, Site settings' sites, Recent tabs and the Privacy report's sites.
- **Dropdowns:**
  - A native `<select>` inside the row, 32 px high, 160 to 280 px wide.
  - Styled with `appearance: none`: radius 8, `field` fill, 1 px `line`, `expand-more` icon at the end.
  - The list itself is the system's: a native menu on macOS, the engine's own on Windows and Linux.
  - A change saves at once, as the switches do.
  - Used for:
    - Search engine;
    - Secure DNS;
    - Text size;
    - Time range in Clear browsing data;
    - Images, User agent and each permission in Site settings.
  - **Secure DNS → Custom:**
    - Choosing Custom shows a text row under it: a 32 px field with `custom_resolver_hint` and a `use_address` button.
    - A wrong address shows `secure_dns_address_must_start` under the field in `alert`, and nothing saves.
    - The `<select>` keeps showing Custom while the field is open.
- **Buttons:**
  - 32 px high, radius 8, 13.5/600.
  - Secondary: 1 px `line`, no fill.
  - Primary: `accent` fill, `on-accent` text.
- **Text fields:** 32 px high, radius 8, `field` fill. The My filters editor keeps its multi-line monospace field.
- **Row menus:**
  - Native popup menus, the same kind as ⋮ and the tab menu, opened by the row's ⋮ button or by right-click on the row.
  - The same items as today's pick-one dialogs:
    - bookmark: Open in new tab, Edit, Move to, Delete;
    - download: Open, Show and Delete file for a finished file, then Remove from list for every file.
  - Escape closes the menu with no choice.
- **Dialogs** stay for "type something" (New folder, Edit bookmark), "confirm" (deletions), "Move to" (a folder list) and long text (licences). Their new sizes:
  - 420 px wide, radius 12, padding 20 px 24 px;
  - title 16/600;
  - 32 px buttons at the bottom right;
  - the shadow stays, because a dialog really floats.
- **Spacing scale:** 4, 8, 12, 16, 24, 32. Every gap in the screens comes from it. This fixes the uneven card gaps.

### Settings

- Each group page shows its settings in the rows above, grouped into cards as the Android group screens group them today.
- **Search box:**
  - Typing filters as you type. The content column shows every row of every group whose title or subtitle contains the words, ignoring case and accents.
  - Rows show under their group's name (h2 16/600). The matched text is marked with the existing `highlight.ts` mark.
  - The search covers each group page's own rows: Ad blocking's main page included, not sub-pages such as Filter lists or one site's settings.
  - While a search is shown, the sidebar has no current item.
  - Clearing the box (× or Escape) shows the page the address names again.
  - The search text survives a `redraw()` (a setting changed from the results).
  - It does not change the address.
  - No hits: `no_settings_match`, centred in muted text.
- **Group renderers:** each group's rows come from one function per group. The group page and the search both call it, so a setting cannot exist on one and be missing from the other.
- **Ad blocking page:**
  - The block-ads switch, this week's count, the engine state and the level (the segmented control, re-sized to 32 px).
  - Rows to Filter lists and My filters, as today.
  - This week's count stays the one bold number on the page, the identity element DESIGN.md names.
- **Privacy and security:** the Linux note (`safe_browsing_not_on_linux`) stays at the end, as muted text.

### History

- **Sidebar:** History, Recent tabs, Clear browsing data. The icons are `history`, `tab` and `delete-sweep`.
- **Header:** the search box (`search_history`).
- **Day groups:** each day has a heading (Today, Yesterday, the date) and one card.
- **Row (40 px):**
  - the time in tabular `ink-muted` digits, 56 px wide;
  - the site icon or letter, 16 px;
  - the title, one line with an ellipsis;
  - the registered domain in `ink-muted`, following the DESIGN.md domain-first motif;
  - a remove button at the end. It shows on hover and on `:focus-within`, and is always reachable by Tab.
- **Opening a visit:**
  - Clicking the row opens it.
  - ⌘/Ctrl-click and middle-click open it in a new tab, as today.
  - History rows get no menu; the remove button is their only action, as today.
- **Clear browsing data:**
  - The same page as today, in the History shell.
  - The time range is a `<select>`; the three kinds are switch rows.
  - The action is a primary button at the end of the column.
- **Empty states:** the existing texts.

### Bookmarks

- **Sidebar:** "Bookmarks" (the top), then every folder from `bookmarks.listFolders` as an indented tree, 16 px per level, always expanded. The folder shown is the current item.
- **Header ⋮** (native menu): New folder, Import bookmarks, Export bookmarks. These are today's three buttons.
- **Rows:**
  - folders first, then sites;
  - each row has an icon (folder or site), the title and the domain in muted text;
  - a ⋮ button at the end; right-click opens the same menu;
  - clicking a folder row opens that folder.
- **Empty states:** the existing texts (`pages_you_bookmark_show_up_here`, `this_folder_is_empty`). The first still says "Tap the star"; that wording is the deferred minor from P3 and is not fixed here.

### Downloads

- **Layout:** the shell without a sidebar; the header has `search_downloads`.
- **Day groups:** each day is a group in a card.
- **Row (52 px):**
  - a file-type icon, 20 px;
  - the name on one line;
  - a status line in `ink-muted`: size, site, state;
  - a 2 px `accent` progress bar under the row while it downloads;
  - Show in folder as an icon button, then the row's ⋮ menu.
- **Empty and no-match states:** the existing texts.

### Privacy report and Recent tabs

- **Privacy report:**
  - The shell without a sidebar.
  - Its existing sections become section headings with outlined cards and 40 px rows.
  - Site rows keep a 16 px site icon or letter.
- **Recent tabs:** in the History shell, with 40 px rows (site icon, title, domain).

### DESIGN.md

A new subsection "Desktop screens" under §5 records the decisions above:
- the shell and sidebar sizes;
- rows of 40 and 52 px and the spacing scale;
- radii of 12 for cards and dialogs and 8 for controls and sidebar items;
- no icons in Settings rows;
- native `<select>` and native row menus;
- the dials ENERGY 1 / RHYTHM 1 / MOTION 1.

The mobile text stays as it is.

### New text (desktop-only, 13 languages)

- `search_settings`: "Search settings"
- `no_settings_match`: "No settings match"

Everything else exists: `menu`, `clear_search`, `search_history`, `search_downloads`, the group names, `more_options`.

## Tests

- **Unit (npm):**
  - Address to shell, sidebar item and sub-page, covering every row of the table above, plus unknown sub-pages.
  - The settings matcher: case, accents, several words, no match.
  - The search text surviving a redraw.
- **e2e:** a new mode `screens`, hidden and in the background, put back afterwards. It checks:
  1. the right sidebar item is current for each address in the table;
  2. typing in Search settings shows matching rows from more than one group, and `no_settings_match` for nonsense;
  3. a `<select>` (Search engine) saves and the old value is put back;
  4. Secure DNS Custom with a bad address shows the error and saves nothing;
  5. at 480 px and at 1280 px, no screen in the table has `scrollWidth > clientWidth`, and the drawer opens and closes with Escape;
  6. the default-browser box sits in the sidebar, not above the content.
- **Native row menus:** opened through the same test hook the ⋮ menu uses (`menu::run`-style), not by clicking the system menu.
- **Existing modes** that click screen rows move to the new markup.
- **Checks:** the full e2e, `cargo test`, clippy twice, `npm test`, the strings `--check` and wincheck pass.
- **Release:** DMG measured.
- **antislop:** the Delivery Gate runs, with evidence.

## Order

This work comes before P4, so that P4's new settings (Appearance, Homepage, Toolbar button and the rest) land on the new shell and rows.

## Calls I made (the owner can overrule any of them)

1. `ctbrowser://settings` shows the Ad blocking page, and the sidebar marks Ad blocking.
2. Settings rows drop their icons; only the sidebar and lists of things keep icons.
3. Cards are outlined, without the `field` fill; DESIGN.md's "no shadow on cards" stays.
4. Dropdowns are the system's own `<select>` list, not a drawn one: native on each OS, keyboard-ready, no code to maintain.
5. Row menus are native popup menus, like ⋮ and the tab menu.
6. Clear browsing data stays a page, now under the History sidebar, rather than becoming a Chrome-style dialog.
7. Bookmarks' New folder, Import and Export move into a header ⋮ menu.
8. The sidebar folds into a drawer below 860 px, and the header name hides below 600 px.
9. MOTION 1 for screens: no transitions between pages.
10. Two new strings: `search_settings`, `no_settings_match`.
11. This comes before P4.

## Left to the builder

- How the kit splits into files (for example `shell.ts`, `controls.ts`, `kit.ts`). Today's `kit.ts` names stay where the screens still use them.
- How the native row menu returns the chosen item to the screen. One option is a Rust command that pops a menu and resolves a one-shot channel from the menu event.
- The hamburger icon's path in `icons.ts` (Material "menu").
- Pixel nudges inside the stated scale, after looking at both themes.
