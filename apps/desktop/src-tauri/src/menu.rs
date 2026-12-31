//! Native menus (docs/superpowers/plans/2026-12-08-desktop-app.md, Task 4; week 35:
//! 2026-12-09-desktop-features.md, Task 1): the app menu carries the keyboard shortcuts, because
//! keys typed while a page has focus never reach the chrome webview; the toolbar's ⋮ opens a native
//! popup, because the 88 px chrome webview cannot draw over the page. Every item id maps to one
//! [`Action`], so the menus and [`run`] cannot drift apart.
use std::collections::HashMap;
use std::sync::Mutex;

use tauri::menu::{
    CheckMenuItem, CheckMenuItemBuilder, IsMenuItem, Menu, MenuBuilder, MenuEvent, MenuItemBuilder,
    MenuItemKind, SubmenuBuilder,
};
use tauri::{AppHandle, Emitter, EventTarget, Manager, Wry};

use crate::i18n::{tr, tr_args, tr_plural};
use crate::page_menu::{Action as PageAction, PageMenu, Row};
use crate::tabs::Tabs;
use crate::undo::Closing;
use crate::window;

/// What a menu item does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    NewTab,
    NewWindow,
    NewIncognitoTab,
    FocusOmnibox,
    CloseTab,
    CloseWindow,
    Reload,
    Stop,
    Back,
    Forward,
    Home,
    NextTab,
    PrevTab,
    MoveTabLeft,
    MoveTabRight,
    /// Tab 1 to 8 of the window.
    Tab(usize),
    LastTab,
    BookmarkPage,
    /// Add to reading list (P4 Task 11).
    AddReading,
    /// The newest closed tab back (Tabs::reopen).
    ReopenTab,
    /// The find bar (the chrome's `find` event): open it, or the next or previous match.
    Find,
    FindNext,
    FindPrevious,
    Print,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    /// A screen (`ctbrowser://`), opened by `Tabs::open_screen`.
    Screen(&'static str),
    /// The tab menu's (right click in the strip), on `Tabs::menu_tab`.
    TabReload,
    TabClose,
    TabMoveWindow,
    /// The site menu's per-site switch.
    SiteSwitch,
    /// View › Show bookmarks bar (P1 Task 10): the `bookmarks_bar` setting on or off.
    BookmarksBar,
    /// Share the active page (P2 Task 1).
    Share,
    DownloadPage,
    FullPageScreenshot,
    /// ⋮ › Show everything on this site, while the data saver holds the page back.
    ShowEverything,
    ViewSource,
    ShowReader,
    CloseReader,
    ReaderSmaller,
    ReaderLarger,
    /// ⋮ › Block element (P3 Task 7): the picker in the active page.
    BlockElement,
    /// ⋮ › Report a broken site: the diagnostics with the active page on top.
    ReportSite,
    /// ⋮ › Close all tabs (incognito tabs in an incognito window), P4 Task 1.
    CloseAll,
    /// The tab menu's Close all tabs: the menu tab's window.
    TabCloseAll,
    /// File › Search your tabs (⌘⇧A): the strip's panel (P4 Task 2).
    SearchTabs,
    /// The tab menu's Bookmark: each tab's page into the bookmarks (P4 Task 3).
    TabBookmark,
    /// The tab menu's Add tab(s) to new group and Remove from group (P4 Task 4); Add to group ›
    /// a group is `tab-group-<id>`, read before the actions.
    TabGroupNew,
    TabGroupRemove,
    /// ⋮ › Quit CTBrowser on Windows and Linux (no menu bar there).
    Quit,
}

/// View › Show bookmarks bar, checked while the setting is on.
static BAR_ITEM: Mutex<Option<CheckMenuItem<Wry>>> = Mutex::new(None);
/// The bookmarks bar item a right click opened the menu for: its window and bookmark id.
static BAR_CONTEXT: Mutex<Option<(u32, i64)>> = Mutex::new(None);
/// The bookmarks of the last bookmarks bar menu: item id (`bm-<id>`) to address.
static BAR_URLS: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);

/// The last page menu (P2 Task 2): its window and tab, what was under the pointer, and the
/// action of each item (`pm-<n>` is the n-th).
struct PageMenuShown {
    window: u32,
    tab: u32,
    menu: PageMenu,
    actions: Vec<PageAction>,
}
static PAGE_MENU: Mutex<Option<PageMenuShown>> = Mutex::new(None);
static PAGE_GATE: crate::page_menu::Gate = crate::page_menu::Gate::new();

/// One item of a screen row's menu, as the chrome sends it.
#[derive(serde::Deserialize)]
pub struct ScreenMenuItem {
    pub id: String,
    pub label: String,
}

/// The last screen row menu (screens redesign, Task 5): its window, the chrome's key for it and
/// each item's id (`sm-<n>` is the n-th). A newer menu replaces it, so a menu closed without a
/// choice never answers for the next one.
pub struct ScreenMenuShown {
    pub window: u32,
    pub key: String,
    pub ids: Vec<String>,
}
static SCREEN_MENU: Mutex<Option<ScreenMenuShown>> = Mutex::new(None);

/// Every id the menus use (each has an action; the unit tests and e2e `menus` check). Windows and
/// Linux look their keys up here (shortcuts.rs).
#[cfg(any(test, feature = "e2e", not(target_os = "macos")))]
pub const IDS: &[&str] = &[
    "new-tab",
    "new-window",
    "new-incognito-tab",
    "reopen-tab",
    "recent",
    "focus-omnibox",
    "close-tab",
    "close-window",
    "find",
    "find-next",
    "find-previous",
    "print",
    "zoom-in",
    "zoom-out",
    "zoom-reset",
    "reload",
    "stop",
    "back",
    "forward",
    "home",
    "history",
    "bookmarks",
    "bookmark-page",
    "add-reading",
    "downloads",
    "settings",
    "adblock",
    "profiles",
    "next-tab",
    "prev-tab",
    "move-tab-left",
    "move-tab-right",
    "tab-1",
    "tab-2",
    "tab-3",
    "tab-4",
    "tab-5",
    "tab-6",
    "tab-7",
    "tab-8",
    "tab-last",
    "tab-reload",
    "tab-close",
    "tab-move-window",
    "site-switch",
    "bookmarks-bar",
    "share",
    "download-page",
    "full-page-screenshot",
    "show-everything",
    "view-source",
    "show-reader",
    "close-reader",
    "reader-smaller",
    "reader-larger",
    "block-element",
    "report-site",
    "close-all",
    "tab-close-all",
    "search-tabs",
    "tab-bookmark",
    "tab-group-new",
    "tab-group-remove",
    "quit",
];

/// The action of menu item `id`; None for an id no menu uses.
pub fn action(id: &str) -> Option<Action> {
    use Action::*;
    Some(match id {
        "new-tab" => NewTab,
        "new-window" => NewWindow,
        "new-incognito-tab" => NewIncognitoTab,
        "focus-omnibox" => FocusOmnibox,
        "close-tab" => CloseTab,
        "close-window" => CloseWindow,
        "reload" => Reload,
        "stop" => Stop,
        "back" => Back,
        "forward" => Forward,
        "home" => Home,
        "next-tab" => NextTab,
        "prev-tab" => PrevTab,
        "move-tab-left" => MoveTabLeft,
        "move-tab-right" => MoveTabRight,
        "tab-last" => LastTab,
        "bookmark-page" => BookmarkPage,
        "add-reading" => AddReading,
        "reopen-tab" => ReopenTab,
        "find" => Find,
        "find-next" => FindNext,
        "find-previous" => FindPrevious,
        "print" => Print,
        "zoom-in" => ZoomIn,
        "zoom-out" => ZoomOut,
        "zoom-reset" => ZoomReset,
        "quit" => Quit,
        "recent" => Screen("ctbrowser://recent"),
        "settings" => Screen("ctbrowser://settings"),
        "adblock" => Screen("ctbrowser://adblock"),
        // The profile panel's Manage profiles.
        "profiles" => Screen("ctbrowser://settings/profiles"),
        "history" => Screen("ctbrowser://history"),
        "bookmarks" => Screen("ctbrowser://bookmarks"),
        "downloads" => Screen("ctbrowser://downloads"),
        "tab-reload" => TabReload,
        "tab-close" => TabClose,
        "tab-move-window" => TabMoveWindow,
        "site-switch" => SiteSwitch,
        "bookmarks-bar" => BookmarksBar,
        "share" => Share,
        "download-page" => DownloadPage,
        "full-page-screenshot" => FullPageScreenshot,
        "show-everything" => ShowEverything,
        "view-source" => ViewSource,
        "show-reader" => ShowReader,
        "close-reader" => CloseReader,
        "reader-smaller" => ReaderSmaller,
        "reader-larger" => ReaderLarger,
        "block-element" => BlockElement,
        "report-site" => ReportSite,
        "close-all" => CloseAll,
        "tab-close-all" => TabCloseAll,
        "search-tabs" => SearchTabs,
        "tab-bookmark" => TabBookmark,
        "tab-group-new" => TabGroupNew,
        "tab-group-remove" => TabGroupRemove,
        other => {
            let n: usize = other.strip_prefix("tab-")?.parse().ok()?;
            if !(1..=8).contains(&n) {
                return None;
            }
            Tab(n)
        }
    })
}

/// The keys of menu item `id` on this OS (Chrome's on each; docs/09 §11.5). Escape is never one:
/// pages need it.
pub fn keys(id: &str) -> Option<&'static str> {
    keys_on(id, cfg!(target_os = "macos"))
}

/// The keys of menu item `id` on macOS (`mac`) or on Windows and Linux.
pub fn keys_on(id: &str, mac: bool) -> Option<&'static str> {
    let pick = |m: &'static str, other: &'static str| Some(if mac { m } else { other });
    match id {
        "new-tab" => Some("CmdOrCtrl+T"),
        "new-window" => Some("CmdOrCtrl+N"),
        "new-incognito-tab" => Some("CmdOrCtrl+Shift+N"),
        "focus-omnibox" => Some("CmdOrCtrl+L"),
        "close-tab" => Some("CmdOrCtrl+W"),
        "close-window" => Some("CmdOrCtrl+Shift+W"),
        "settings" => Some("CmdOrCtrl+,"),
        "reload" => Some("CmdOrCtrl+R"),
        "stop" if mac => Some("Cmd+."),
        "back" => pick("Cmd+[", "Alt+Left"),
        "forward" => pick("Cmd+]", "Alt+Right"),
        "home" => Some("CmdOrCtrl+Shift+H"),
        "history" => pick("Cmd+Y", "Ctrl+H"),
        "bookmarks" => pick("Alt+Cmd+B", "Ctrl+Shift+O"),
        "bookmark-page" => pick("Cmd+D", "Ctrl+D"),
        "downloads" => pick("Alt+Cmd+L", "Ctrl+J"),
        "reopen-tab" => Some("CmdOrCtrl+Shift+T"),
        "search-tabs" => Some("CmdOrCtrl+Shift+A"),
        "find" => Some("CmdOrCtrl+F"),
        "find-next" => Some("CmdOrCtrl+G"),
        "find-previous" => Some("CmdOrCtrl+Shift+G"),
        "print" => Some("CmdOrCtrl+P"),
        "download-page" => Some("CmdOrCtrl+S"),
        "view-source" => pick("Alt+Cmd+U", "Ctrl+U"),
        "zoom-in" => Some("CmdOrCtrl+="),
        "zoom-out" => Some("CmdOrCtrl+-"),
        "zoom-reset" => Some("CmdOrCtrl+0"),
        "next-tab" => Some("Ctrl+Tab"),
        "prev-tab" => Some("Ctrl+Shift+Tab"),
        "move-tab-left" => Some("Ctrl+Shift+PageUp"),
        "move-tab-right" => Some("Ctrl+Shift+PageDown"),
        "tab-1" => Some("CmdOrCtrl+1"),
        "tab-2" => Some("CmdOrCtrl+2"),
        "tab-3" => Some("CmdOrCtrl+3"),
        "tab-4" => Some("CmdOrCtrl+4"),
        "tab-5" => Some("CmdOrCtrl+5"),
        "tab-6" => Some("CmdOrCtrl+6"),
        "tab-7" => Some("CmdOrCtrl+7"),
        "tab-8" => Some("CmdOrCtrl+8"),
        "tab-last" => Some("CmdOrCtrl+9"),
        "bookmarks-bar" => Some("CmdOrCtrl+Shift+B"),
        _ => None,
    }
}

/// An app menu item with its keys.
fn item(app: &AppHandle, id: &str, text: &str) -> tauri::Result<tauri::menu::MenuItem<Wry>> {
    let mut b = MenuItemBuilder::with_id(id, text);
    if let Some(k) = keys(id) {
        b = b.accelerator(k);
    }
    b.build(app)
}

/// A popup menu item: the keys show in the app menu only.
fn plain(app: &AppHandle, id: &str, text: &str) -> tauri::Result<tauri::menu::MenuItem<Wry>> {
    MenuItemBuilder::with_id(id, text).build(app)
}

/// The menu bar (macOS only: Windows and Linux have none, as Chrome there).
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn app_menu(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let file = SubmenuBuilder::new(app, tr("menu_file"))
        .item(&item(app, "new-tab", &tr("new_tab"))?)
        .item(&item(app, "new-window", &tr("new_window"))?)
        .item(&item(app, "new-incognito-tab", &tr("new_incognito_tab"))?)
        .item(&item(app, "reopen-tab", &tr("reopen_closed_tab"))?)
        .item(&item(app, "search-tabs", &tr("search_your_tabs"))?)
        .item(&item(app, "focus-omnibox", &tr("open_location"))?)
        .separator()
        .item(&item(app, "close-tab", &tr("close_tab"))?)
        .item(&item(app, "close-window", &tr("close_window"))?)
        .separator()
        .item(&item(app, "share", &tr("share"))?)
        .item(&item(app, "download-page", &tr("download_page"))?)
        .item(&item(app, "print", &tr("print"))?);
    #[cfg(not(target_os = "macos"))]
    let file = file.separator().quit_with_text(tr("quit_ctbrowser"));
    let edit = SubmenuBuilder::new(app, tr("menu_edit"))
        .undo_with_text(tr("undo"))
        .redo_with_text(tr("redo"))
        .separator()
        .cut_with_text(tr("cut"))
        .copy_with_text(tr("copy"))
        .paste_with_text(tr("paste"))
        .select_all_with_text(tr("select_all"))
        .separator()
        .item(&item(app, "find", &tr("find_in_page"))?)
        .item(&item(app, "find-next", &tr("next_match"))?)
        .item(&item(app, "find-previous", &tr("previous_match"))?)
        .build()?;
    let view = SubmenuBuilder::new(app, tr("menu_view"))
        .item(&item(app, "reload", &tr("reload"))?)
        .item(&item(app, "stop", &tr("stop_loading"))?)
        .separator()
        .item(&item(app, "zoom-in", &tr("zoom_in"))?)
        .item(&item(app, "zoom-out", &tr("zoom_out"))?)
        .item(&item(app, "zoom-reset", &tr("actual_size"))?)
        .separator()
        .item(&bar_item(app)?)
        .separator()
        .item(&item(app, "view-source", &tr("view_page_source"))?)
        .build()?;
    let history = SubmenuBuilder::new(app, tr("history"))
        .item(&item(app, "back", &tr("back"))?)
        .item(&item(app, "forward", &tr("forward"))?)
        .item(&item(app, "home", &tr("home"))?)
        .separator()
        .item(&item(app, "history", &tr("history"))?)
        .item(&item(app, "recent", &tr("recent_tabs"))?)
        .build()?;
    let bookmarks = SubmenuBuilder::new(app, tr("bookmarks"))
        .item(&item(app, "bookmark-page", &tr("bookmark_this_page"))?)
        .item(&item(app, "add-reading", &tr("add_to_reading_list"))?)
        .item(&item(app, "bookmarks", &tr("bookmarks"))?)
        .build()?;
    let mut tab = SubmenuBuilder::new(app, tr("menu_tab"))
        .item(&item(app, "next-tab", &tr("next_tab"))?)
        .item(&item(app, "prev-tab", &tr("previous_tab"))?)
        .item(&item(app, "move-tab-left", &tr("move_tab_left"))?)
        .item(&item(app, "move-tab-right", &tr("move_tab_right"))?)
        .separator();
    for n in 1..=8 {
        tab = tab.item(&item(
            app,
            &format!("tab-{n}"),
            &tr_args("tab_x", &[&n.to_string()]),
        )?);
    }
    let tab = tab.item(&item(app, "tab-last", &tr("last_tab"))?).build()?;
    let window = SubmenuBuilder::new(app, tr("menu_window"))
        .minimize_with_text(tr("minimize"))
        .maximize_with_text(tr("zoom_window"))
        .fullscreen_with_text(tr("full_screen"))
        .separator()
        .item(&item(app, "downloads", &tr("downloads"))?)
        .build()?;
    let menu = MenuBuilder::new(app);
    #[cfg(target_os = "macos")]
    let menu = menu.item(
        &SubmenuBuilder::new(app, "CTBrowser")
            .about_with_text(tr("about_ctbrowser"), None)
            .separator()
            .item(&item(app, "settings", &tr("settings"))?)
            .separator()
            .hide_with_text(tr("hide_ctbrowser"))
            .hide_others_with_text(tr("hide_others"))
            .show_all_with_text(tr("show_all"))
            .separator()
            .quit_with_text(tr("quit_ctbrowser"))
            .build()?,
    );
    menu.item(&file.build()?)
        .item(&edit)
        .item(&view)
        .item(&history)
        .item(&bookmarks)
        .item(&tab)
        .item(&window)
        .build()
}

/// The toolbar's ⋮ menu: DESIGN.md's order, less what desktop does not have yet. Bookmark this
/// page is checked when the active page is bookmarked, and only for web pages; Recent tabs is on
/// while a tab was `closed`.
pub fn page_menu(
    app: &AppHandle,
    tab: Option<&crate::tablist::TabInfo>,
    closed: bool,
) -> tauri::Result<Menu<Wry>> {
    let web = tab.is_some_and(|t| t.url.starts_with("http://") || t.url.starts_with("https://"));
    let marked = web && tab.is_some_and(|t| ct_core::api::bookmarks::is_bookmarked(t.url.clone()));
    let star = CheckMenuItemBuilder::with_id("bookmark-page", tr("bookmark_this_page"))
        .checked(marked)
        .enabled(web)
        .build(app)?;
    // Simplified view (Android: after Find in page): its own items while a tab shows it.
    let reader: Vec<tauri::menu::MenuItem<Wry>> = if tab.is_some_and(|t| t.reader) {
        vec![
            plain(app, "close-reader", &tr("close_simplified_view"))?,
            plain(app, "reader-smaller", &tr("smaller_text"))?,
            plain(app, "reader-larger", &tr("larger_text"))?,
        ]
    } else {
        let ready = web && tab.is_some_and(|t| !t.loading && t.problem.is_none());
        vec![
            MenuItemBuilder::with_id("show-reader", tr("show_simplified_view"))
                .enabled(ready)
                .build(app)?,
        ]
    };
    let reader: Vec<&dyn tauri::menu::IsMenuItem<Wry>> = reader
        .iter()
        .map(|i| i as &dyn tauri::menu::IsMenuItem<Wry>)
        .collect();
    // Only while the data saver holds this page back (docs/superpowers/specs/2026-12-31-show-everything-design.md).
    let held = tab.filter(|t| web && t.problem.is_none()).is_some_and(|t| {
        ct_core::api::settings::saves_data(crate::network_cost::expensive(), Some(t.url.clone()))
    });
    let everything = match held {
        true => Some(plain(
            app,
            "show-everything",
            &tr("show_everything_on_this_site"),
        )?),
        false => None,
    };
    let everything: Vec<&dyn tauri::menu::IsMenuItem<Wry>> = everything
        .iter()
        .map(|i| i as &dyn tauri::menu::IsMenuItem<Wry>)
        .collect();
    let menu = MenuBuilder::new(app)
        .item(&plain(app, "new-tab", &tr("new_tab"))?)
        .item(&plain(app, "new-incognito-tab", &tr("new_incognito_tab"))?)
        .item(&plain(app, "new-window", &tr("new_window"))?)
        .separator()
        .item(&plain(app, "bookmarks", &tr("bookmarks"))?)
        .item(&plain(app, "history", &tr("history"))?)
        .item(&plain(app, "downloads", &tr("downloads"))?)
        .item(
            &MenuItemBuilder::with_id("recent", tr("recent_tabs"))
                .enabled(closed)
                .build(app)?,
        )
        .separator()
        .item(&star)
        .item(
            &MenuItemBuilder::with_id("add-reading", tr("add_to_reading_list"))
                .enabled(web)
                .build(app)?,
        )
        .item(&plain(app, "reload", &tr("reload"))?)
        .item(&plain(app, "close-tab", &tr("close_tab"))?)
        .item(&plain(
            app,
            "close-all",
            &if tab.is_some_and(|t| t.incognito) {
                tr("close_all_incognito_tabs")
            } else {
                tr("close_all_tabs")
            },
        )?)
        .separator()
        .items(&everything)
        .item(
            &MenuItemBuilder::with_id("find", tr("find_in_page"))
                .enabled(web)
                .build(app)?,
        )
        // Android: View page source right after Find in page, for web pages.
        .item(
            &MenuItemBuilder::with_id("view-source", tr("view_page_source"))
                .enabled(web)
                .build(app)?,
        )
        .items(&reader)
        .item(
            &MenuItemBuilder::with_id("download-page", tr("download_page"))
                .enabled(web)
                .build(app)?,
        )
        .item(
            &MenuItemBuilder::with_id("full-page-screenshot", tr("full_page_screenshot"))
                .enabled(tab.is_some_and(crate::page_shot::can))
                .build(app)?,
        )
        .item(
            &MenuItemBuilder::with_id("print", tr("print"))
                .enabled(web)
                .build(app)?,
        )
        .item(
            &MenuItemBuilder::with_id("share", tr("share"))
                .enabled(web)
                .build(app)?,
        )
        .separator()
        // Android: Block element opens the ad blocking group, for web pages that finished loading.
        .item(
            &MenuItemBuilder::with_id("block-element", tr("block_element"))
                .enabled(web && tab.is_some_and(|t| !t.loading))
                .build(app)?,
        )
        .item(&plain(app, "adblock", &tr("ad_blocking"))?)
        // Also for a page that does not load (docs/superpowers/specs/2026-12-31-site-report-and-week-design.md).
        .item(
            &MenuItemBuilder::with_id("report-site", tr("report_a_broken_site"))
                .enabled(web)
                .build(app)?,
        )
        .item(&plain(app, "settings", &tr("settings"))?);
    // Windows and Linux have no menu bar: Zoom and Quit are here, as in Chrome there.
    #[cfg(not(target_os = "macos"))]
    let menu = menu
        .separator()
        .item(
            &SubmenuBuilder::new(app, tr("zoom_window"))
                .item(&plain(app, "zoom-in", &tr("zoom_in"))?)
                .item(&plain(app, "zoom-out", &tr("zoom_out"))?)
                .item(&plain(app, "zoom-reset", &tr("actual_size"))?)
                .build()?,
        )
        .separator()
        .item(&plain(app, "quit", &tr("quit_ctbrowser"))?);
    menu.build()
}

/// View › Show bookmarks bar, checked as the setting is; kept so the check follows the setting.
fn bar_item(app: &AppHandle) -> tauri::Result<CheckMenuItem<Wry>> {
    let on = ct_core::api::settings::get_settings().is_ok_and(|s| s.bookmarks_bar);
    let mut b =
        CheckMenuItemBuilder::with_id("bookmarks-bar", tr("show_bookmarks_bar")).checked(on);
    if let Some(k) = keys("bookmarks-bar") {
        b = b.accelerator(k);
    }
    let item = b.build(app)?;
    *BAR_ITEM.lock().unwrap() = Some(item.clone());
    Ok(item)
}

/// The View menu's check follows the bookmarks bar setting.
pub fn bar_checked(on: bool) {
    if let Some(item) = BAR_ITEM.lock().unwrap().as_ref() {
        let _ = item.set_checked(on);
    }
}

/// Show bookmarks bar: the setting flips and is applied (`settings_applied`).
fn toggle_bar(app: &AppHandle) {
    let Ok(mut s) = ct_core::api::settings::get_settings() else {
        return;
    };
    s.bookmarks_bar = !s.bookmarks_bar;
    if ct_core::api::settings::save_settings(s).is_ok() {
        crate::settings_applied(app);
    }
}

/// A bookmark's or folder's name in a menu: its title (else its address), at most 60 characters.
fn menu_text(node: &ct_core::domain::model::BookmarkNode) -> String {
    let title = node.title.trim();
    let text = if title.is_empty() {
        node.url.as_deref().unwrap_or_default()
    } else {
        title
    };
    match text.char_indices().nth(60) {
        Some((at, _)) => format!("{}…", &text[..at]),
        None => text.to_string(),
    }
}

/// The items for `nodes`: a bookmark opens in the active tab, a folder is a submenu of its own
/// (four levels at most).
fn bar_items(
    app: &AppHandle,
    nodes: &[ct_core::domain::model::BookmarkNode],
    depth: u32,
    urls: &mut HashMap<String, String>,
) -> tauri::Result<Vec<MenuItemKind<Wry>>> {
    let mut out = Vec::new();
    for node in nodes {
        if node.is_folder {
            let children = if depth < 4 {
                ct_core::api::bookmarks::list_children(Some(node.id)).unwrap_or_default()
            } else {
                Vec::new()
            };
            let items = bar_items(app, &children, depth + 1, urls)?;
            let refs: Vec<&dyn IsMenuItem<Wry>> =
                items.iter().map(|i| i as &dyn IsMenuItem<Wry>).collect();
            out.push(MenuItemKind::Submenu(
                SubmenuBuilder::new(app, menu_text(node))
                    .items(&refs)
                    .build()?,
            ));
        } else if let Some(url) = &node.url {
            let id = format!("bm-{}", node.id);
            urls.insert(id.clone(), url.clone());
            out.push(MenuItemKind::MenuItem(
                MenuItemBuilder::with_id(id, menu_text(node)).build(app)?,
            ));
        }
    }
    Ok(out)
}

/// The bookmarks bar's menus (P1 Task 10): a folder's bookmarks, or the ones that did not fit (»).
pub fn bar_menu(
    app: &AppHandle,
    nodes: &[ct_core::domain::model::BookmarkNode],
) -> tauri::Result<Menu<Wry>> {
    let mut urls = HashMap::new();
    let items = bar_items(app, nodes, 0, &mut urls)?;
    *BAR_URLS.lock().unwrap() = Some(urls);
    let refs: Vec<&dyn IsMenuItem<Wry>> = items.iter().map(|i| i as &dyn IsMenuItem<Wry>).collect();
    MenuBuilder::new(app).items(&refs).build()
}

/// A bookmarks bar item's right-click menu (window `n`): a bookmark opens in a new or incognito tab,
/// is edited or deleted; a folder is renamed or shown on the Bookmarks screen (deleting a folder
/// asks first, there).
pub fn bar_context_menu(
    app: &AppHandle,
    n: u32,
    node: &ct_core::domain::model::BookmarkNode,
) -> tauri::Result<Menu<Wry>> {
    *BAR_CONTEXT.lock().unwrap() = Some((n, node.id));
    let menu = MenuBuilder::new(app);
    let menu = if node.is_folder {
        menu.item(&plain(app, "bmc-edit", &tr("edit"))?)
            .item(&plain(app, "bmc-manager", &tr("bookmarks"))?)
    } else {
        menu.item(&plain(app, "bmc-newtab", &tr("open_in_new_tab"))?)
            .item(&plain(app, "bmc-incognito", &tr("open_in_incognito_tab"))?)
            .separator()
            .item(&plain(app, "bmc-edit", &tr("edit"))?)
            .item(&plain(app, "bmc-delete", &tr("delete"))?)
    };
    menu.build()
}

/// The chrome of window `n` does `action` for bookmarks bar item `id` (it has the note with Undo
/// and the edit sheet).
pub fn bar_context_action(app: &AppHandle, n: u32, id: i64, action: &str) {
    let _ = app.emit_to(
        EventTarget::webview(window::chrome(n)),
        "bookmarks-bar-action",
        serde_json::json!({ "action": action, "id": id }),
    );
}

/// A bookmark picked in a bookmarks bar menu opens in the focused window's active tab.
fn open_bar_bookmark(app: &AppHandle, id: &str) -> bool {
    let Some(url) = BAR_URLS
        .lock()
        .unwrap()
        .as_ref()
        .and_then(|m| m.get(id).cloned())
    else {
        return false;
    };
    let tabs = app.state::<Tabs>();
    let result = match tabs.focused().and_then(|w| tabs.snapshot(w).active) {
        Some(active) => tabs.navigate(app, active, &url),
        None => tabs
            .new_window(app, None)
            .and_then(|n| tabs.open(app, n, &url, false).map(|_| ())),
    };
    if let Err(e) = result {
        eprintln!("bookmarks bar {id}: {e}");
    }
    true
}

/// Shares tab `id`'s page from window `n`, when it is a web page.
pub fn share_tab(app: &AppHandle, n: u32, id: u32) {
    let Some(tab) = app.state::<Tabs>().tab(id) else {
        return;
    };
    if crate::share::sharable(&tab.url) {
        crate::share::share(app, n, vec![crate::share::ShareItem::Url(tab.url)], None);
    }
}

/// A short message under the toolbar of window `n` (the chrome's note).
pub fn note(app: &AppHandle, n: u32, text: String) {
    let _ = app.emit_to(
        EventTarget::webview(window::chrome(n)),
        "note",
        serde_json::json!({ "text": text }),
    );
}

/// A note with Undo, which brings back the tabs the person just closed (P4 Task 1).
pub fn note_closed(app: &AppHandle, n: u32, text: String) {
    let _ = app.emit_to(
        EventTarget::webview(window::chrome(n)),
        "note",
        serde_json::json!({ "text": text, "closed": true }),
    );
}

/// A note with Undo, which takes `rule` out of My filters again (Block element).
pub fn note_undo(app: &AppHandle, n: u32, text: String, rule: String) {
    let _ = app.emit_to(
        EventTarget::webview(window::chrome(n)),
        "note",
        serde_json::json!({ "text": text, "undo": rule }),
    );
}

/// Lets the site of tab `id` through the data saver for good, its images and videos; its pages load
/// again. Undo on the note puts the site's earlier choice back (ui/src/main.ts).
fn show_everything(app: &AppHandle, n: u32, id: u32) -> Result<(), String> {
    use ct_core::api::sites;
    use ct_core::domain::model::{PermissionState, SitePermission};
    let tabs = app.state::<Tabs>();
    let url = tabs.tab(id).ok_or("no such tab")?.url;
    let site = sites::get_site_settings(url.clone()).map_err(|e| e.to_string())?;
    sites::set_site_permission(url, SitePermission::Images, PermissionState::Allow)
        .map_err(|e| e.to_string())?;
    tabs.reload_site(app, Some(&site.host));
    let _ = app.emit_to(
        EventTarget::webview(window::chrome(n)),
        "note",
        serde_json::json!({
            "text": tr_args("x_shows_everything_now", &[&site.host]),
            "site": site.host,
            "images": site.images,
        }),
    );
    Ok(())
}

/// A note with Switch, which shows tab `tab` (a tab opened behind).
fn note_switch(app: &AppHandle, n: u32, text: String, tab: u32) {
    let _ = app.emit_to(
        EventTarget::webview(window::chrome(n)),
        "note",
        serde_json::json!({ "text": text, "tab": tab }),
    );
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

/// The page's own menu (P2 Task 2) for tab `id` of window `n`, at the pointer. Only the active
/// tab of the focused window gets one, at most one per 500 ms: the page posts the message, so a
/// page alone must not be able to pop menus up.
pub fn page_context_menu(app: &AppHandle, n: u32, id: u32, menu: PageMenu) {
    let tabs = app.state::<Tabs>();
    if tabs.focused() != Some(n) || tabs.snapshot(n).active != Some(id) {
        return;
    }
    let Some(tab) = tabs.tab(id) else {
        return;
    };
    let mut menu = menu;
    menu.waits &=
        ct_core::api::settings::saves_data(crate::network_cost::expensive(), Some(tab.url.clone()));
    let engine = ct_core::api::settings::get_settings()
        .map(|s| s.search_engine)
        .unwrap_or_default();
    let rows =
        crate::page_menu::items(&menu, &tab.url, tab.incognito, &engine, tab.group.is_some());
    if rows.is_empty() || !PAGE_GATE.allow(id, now_ms()) {
        return;
    }
    let actions: Vec<PageAction> = rows
        .iter()
        .filter_map(|r| match r {
            Row::Item(a, _) => Some(a.clone()),
            Row::Separator => None,
        })
        .collect();
    #[cfg(feature = "e2e")]
    crate::e2e::record(
        "pagemenu",
        &actions
            .iter()
            .map(|a| format!("{a:?}"))
            .collect::<Vec<_>>()
            .join("|"),
    );
    let (x, y) = (menu.x, menu.y);
    *PAGE_MENU.lock().unwrap() = Some(PageMenuShown {
        window: n,
        tab: id,
        menu,
        actions,
    });
    #[cfg(not(feature = "e2e"))]
    if let Err(e) = show_page_menu(app, n, id, &rows, x, y) {
        eprintln!("page menu: {e}");
    }
    #[cfg(feature = "e2e")]
    let _ = (x, y);
}

#[cfg(not(feature = "e2e"))]
fn show_page_menu(
    app: &AppHandle,
    n: u32,
    id: u32,
    rows: &[Row],
    x: f64,
    y: f64,
) -> tauri::Result<()> {
    let mut b = MenuBuilder::new(app);
    let mut i = 0;
    for row in rows {
        b = match row {
            Row::Item(_, label) => {
                i += 1;
                b.item(&plain(app, &format!("pm-{}", i - 1), label)?)
            }
            Row::Separator => b.separator(),
        };
    }
    let menu = b.build()?;
    let zoom = f64::from(app.state::<Tabs>().zoom_of(id)) / 100.0;
    let window = app
        .get_window(&window::label(n))
        .ok_or(tauri::Error::WindowNotFound)?;
    // The page sits under the chrome, at the window's left edge.
    let at = tauri::LogicalPosition::new(x * zoom, crate::layout::top() + y * zoom);
    window.popup_menu_at(&menu, at)
}

/// A row menu for a screen in window `n` (Downloads, Bookmarks, History): the system's own menu,
/// whose pick goes back to the chrome as `screen-menu` with `key`. Under e2e it is recorded.
pub fn screen_menu(
    app: &AppHandle,
    n: u32,
    key: String,
    items: &[ScreenMenuItem],
) -> tauri::Result<Menu<Wry>> {
    #[cfg(feature = "e2e")]
    crate::e2e::record(
        "screenmenu",
        &items
            .iter()
            .map(|i| i.label.as_str())
            .collect::<Vec<_>>()
            .join("|"),
    );
    *SCREEN_MENU.lock().unwrap() = Some(ScreenMenuShown {
        window: n,
        key,
        ids: items.iter().map(|i| i.id.clone()).collect(),
    });
    let mut b = MenuBuilder::new(app);
    for (i, item) in items.iter().enumerate() {
        b = b.item(&plain(app, &format!("sm-{i}"), &item.label)?);
    }
    b.build()
}

/// Window, key and item id of `menu_id` (`sm-<n>`) in the last screen menu.
fn screen_menu_target(shown: &ScreenMenuShown, menu_id: &str) -> Option<(u32, String, String)> {
    let i = menu_id.strip_prefix("sm-")?.parse::<usize>().ok()?;
    Some((shown.window, shown.key.clone(), shown.ids.get(i)?.clone()))
}

fn screen_menu_answer(app: &AppHandle, menu_id: &str) {
    let target = SCREEN_MENU
        .lock()
        .unwrap()
        .as_ref()
        .and_then(|s| screen_menu_target(s, menu_id));
    if let Some((n, key, id)) = target {
        let _ = app.emit_to(
            EventTarget::webview(window::chrome(n)),
            "screen-menu",
            serde_json::json!({ "key": key, "id": id }),
        );
    }
}

/// e2e picks item `index` of the last screen menu, as a click would.
#[cfg(feature = "e2e")]
pub fn screen_menu_pick(app: &AppHandle, index: usize) {
    screen_menu_answer(app, &format!("sm-{index}"));
}

/// Runs a row of the last page menu of tab `id` in window `n` (e2e calls this for a click).
pub fn page_menu_action(app: &AppHandle, n: u32, id: u32, action: PageAction) {
    let menu = PAGE_MENU
        .lock()
        .unwrap()
        .as_ref()
        .filter(|s| s.tab == id && s.window == n)
        .map(|s| s.menu.clone());
    if let Some(menu) = menu
        && let Err(e) = page_action(app, n, id, &menu, action)
    {
        eprintln!("page menu: {e}");
    }
}

fn page_action(
    app: &AppHandle,
    n: u32,
    id: u32,
    menu: &PageMenu,
    action: PageAction,
) -> Result<(), String> {
    use crate::clipboard::set_text;
    use PageAction::*;
    let tabs = app.state::<Tabs>();
    let href = menu.href.clone().unwrap_or_default();
    let selection = menu.selection.clone().unwrap_or_default();
    match action {
        OpenNewTab => open_behind(app, n, id, &href)?,
        OpenInGroup => {
            let new = tabs.open_in_group(app, id, &href)?;
            note_switch(app, n, tr("opened_in_group"), new);
        }
        OpenIncognito => {
            tabs.open(app, n, &href, true)?;
        }
        ReadLater => read_later(app, n, &href, menu.text.as_deref().unwrap_or_default()),
        CopyLink => {
            set_text(&crate::page_menu::copied_link(&href));
            note(app, n, tr("link_copied"));
        }
        CopyLinkText => {
            set_text(menu.text.as_deref().unwrap_or_default());
            note(app, n, tr("text_copied"));
        }
        ShareLink => crate::share::share(app, n, vec![crate::share::ShareItem::Url(href)], None),
        CopySelection => {
            set_text(&selection);
            note(app, n, tr("text_copied"));
        }
        SearchSelection => {
            let url = ct_core::api::omnibox::search_url(selection);
            open_behind(app, n, id, &url)?;
        }
        LoadImage => tabs.show_image(app, id, menu.src.as_deref().unwrap_or_default()),
        OpenImage => open_behind(app, n, id, menu.src.as_deref().unwrap_or_default())?,
        SearchImage(url) => open_behind(app, n, id, &url)?,
        BlockDomain(host) => block(app, n, crate::page_menu::rule_domain(&host))?,
        BlockLink => block(
            app,
            n,
            crate::page_menu::rule_link(&href).ok_or("no rule holds this address")?,
        )?,
        DownloadLink => download(app, id, &href)?,
        DownloadImage => download(app, id, menu.src.as_deref().unwrap_or_default())?,
        CopyImage => with_image(app, id, menu, move |a, bytes, mime, _| {
            if crate::clipboard::set_image(&bytes, &mime).is_ok() {
                note(a, n, tr("image_copied"));
            }
        }),
        // Windows shares the image's address: its share sheet takes a file only as a StorageFile.
        #[cfg(windows)]
        ShareImage => {
            let src = menu.src.clone().unwrap_or_default();
            crate::share::share(app, n, vec![crate::share::ShareItem::Url(src)], None);
        }
        #[cfg(not(windows))]
        ShareImage => with_image(app, id, menu, move |a, bytes, mime, src| {
            let shared = crate::core::cache_folder(a).and_then(|d| {
                crate::downloads::shared_image(&d.join("share"), &src, &bytes, &mime)
            });
            match shared {
                Ok(path) => {
                    crate::share::share(a, n, vec![crate::share::ShareItem::File(path)], None)
                }
                Err(e) => eprintln!("share image: {e}"),
            }
        }),
    }
    Ok(())
}

/// Downloads `url` in tab `id`'s page (the engine's download, as a page's own).
fn download(app: &AppHandle, id: u32, url: &str) -> Result<(), String> {
    let webview = app
        .get_webview(&crate::tabs::label(id))
        .ok_or("no such tab")?;
    app.state::<crate::Shell>().engine.download(&webview, url)
}

/// Fetches the menu's image off the main thread (the page's address as the Referer), then runs
/// `then` on the main thread with its bytes, type and address. A failed fetch shows nothing, as
/// Android.
fn with_image(
    app: &AppHandle,
    id: u32,
    menu: &PageMenu,
    then: impl FnOnce(&AppHandle, Vec<u8>, String, String) + Send + 'static,
) {
    let Some(src) = menu.src.clone() else {
        return;
    };
    let referer = app
        .state::<Tabs>()
        .tab(id)
        .map(|t| t.url)
        .unwrap_or_default();
    let app = app.clone();
    std::thread::spawn(move || {
        let Ok((bytes, mime)) = crate::fetch::image(&src, &referer) else {
            return;
        };
        let a = app.clone();
        let _ = app.run_on_main_thread(move || then(&a, bytes, mime, src));
    });
}

/// `url` in a new tab right after `opener`, not shown; the note's Switch shows it.
fn open_behind(app: &AppHandle, n: u32, opener: u32, url: &str) -> Result<(), String> {
    let tabs = app.state::<Tabs>();
    let new = tabs.open_behind(app, opener, url)?;
    let text = if tabs.tab(new).is_some_and(|t| t.incognito) {
        tr("opened_in_new_incognito_tab")
    } else {
        tr("opened_in_new_tab")
    };
    note_switch(app, n, text, new);
    Ok(())
}

/// Adds `rule` to My filters and applies it, as saving My filters does.
fn block(app: &AppHandle, n: u32, rule: String) -> Result<(), String> {
    ct_core::api::adblock::add_my_filter(rule).map_err(|e| format!("{e:?}"))?;
    let dir = crate::core::dir().ok_or("the core has not started")?;
    app.state::<crate::Shell>().engine.refresh(&dir)?;
    note(app, n, tr("added_to_my_filters"));
    Ok(())
}

/// Bookmark this page: adds the active page to Bookmarks, or takes it out when it is there.
/// Add to reading list and the link menu's Read later (Android `addToReadingList`): a page
/// bookmarked in a folder stays there (one address is one bookmark); a page without a name keeps
/// its address as one.
fn read_later(app: &AppHandle, n: u32, url: &str, title: &str) {
    let title: String = if title.trim().is_empty() { url } else { title }
        .chars()
        .take(300)
        .collect();
    match ct_core::api::bookmarks::add_to_reading_list(url.to_string(), title) {
        Ok(_) => {
            crate::commands::bookmarks_changed(app);
            note(app, n, tr("added_to_reading_list"));
        }
        Err(_) if ct_core::api::bookmarks::is_bookmarked(url.to_string()) => {
            note(app, n, tr("already_bookmarked"))
        }
        Err(_) => note(app, n, tr("could_not_add_to_reading_list")),
    }
}

fn bookmark_toggle(app: &AppHandle, n: u32, id: u32) -> Result<(), String> {
    let tab = app.state::<Tabs>().tab(id).ok_or("no such tab")?;
    if !(tab.url.starts_with("http://") || tab.url.starts_with("https://")) {
        return Ok(());
    }
    let err = |e| format!("{e:?}");
    match ct_core::api::bookmarks::find_bookmark(tab.url.clone()).map_err(err)? {
        // Saved already: the edit sheet, as the omnibox's star does (P1 Task 7).
        Some(_) => {
            let _ = app.emit_to(EventTarget::webview(window::chrome(n)), "bookmark-edit", ());
        }
        None => {
            let title = if tab.title.trim().is_empty() {
                tab.url.clone()
            } else {
                tab.title.clone()
            };
            match ct_core::api::bookmarks::add_bookmark(None, tab.url.clone(), title) {
                Ok(_) => {
                    crate::commands::bookmarks_changed(app);
                    note(app, n, tr("bookmarked"))
                }
                Err(_) => note(app, n, tr("could_not_save_the_bookmark")),
            }
        }
    }
    Ok(())
}

/// "N ads and trackers blocked on this page" (Android plurals `ads_blocked_on_page`).
pub fn blocked_line(count: u32) -> String {
    match count {
        0 => tr("no_ads_blocked_on_this_page"),
        n => tr_plural("ads_blocked_on_page", n.into()),
    }
}

/// The site button's menu (docs/09 §3.7, the summary level of the site sheet): what was blocked
/// here and the per-site switch.
pub fn site_menu(app: &AppHandle, tab: &crate::tablist::TabInfo) -> tauri::Result<Menu<Wry>> {
    let web = tab.url.starts_with("http://") || tab.url.starts_with("https://");
    let count = MenuItemBuilder::with_id("site-count", blocked_line(tab.blocked))
        .enabled(false)
        .build(app)?;
    let switch = CheckMenuItemBuilder::with_id("site-switch", tr("block_ads_on_this_site"))
        .checked(tab.site_enabled)
        .enabled(web)
        .build(app)?;
    MenuBuilder::new(app)
        .item(&count)
        .separator()
        .item(&switch)
        .build()
}

/// A tab's own menu (right click in the strip). Move to new window is off for a window's only tab;
/// Reopen closed tab while a tab was `closed`.
/// What the tab menu needs to know: how many tabs it acts on, whether they are their window's
/// only ones, whether Reopen closed tab has something, the groups they can join (their window's,
/// normal or incognito as they are) and whether one of them is in a group.
pub struct TabMenu {
    pub count: usize,
    pub alone: bool,
    pub closed: bool,
    pub groups: Vec<crate::tab_groups::Group>,
    pub in_group: bool,
}

pub fn tab_menu(app: &AppHandle, m: &TabMenu) -> tauri::Result<Menu<Wry>> {
    let move_out = MenuItemBuilder::with_id("tab-move-window", tr("move_to_new_window"))
        .enabled(!m.alone)
        .build(app)?;
    let closed = m.closed;
    let mut menu = MenuBuilder::new(app);
    // A selection says how many tabs the items act on (Android's selection bar).
    if m.count > 1 {
        menu = menu
            .item(
                &MenuItemBuilder::new(tr_plural("x_selected", m.count as u64))
                    .enabled(false)
                    .build(app)?,
            )
            .separator();
    }
    let new_group = if m.count > 1 {
        tr("add_tabs_to_new_group")
    } else {
        tr("add_to_new_group")
    };
    menu = menu
        .item(&plain(app, "tab-reload", &tr("reload"))?)
        .separator()
        .item(&plain(app, "tab-group-new", &new_group)?);
    if !m.groups.is_empty() {
        let mut to = SubmenuBuilder::new(app, tr("add_to_group"));
        for g in &m.groups {
            let name = if g.title.is_empty() {
                crate::tab_groups::color_name(g.color)
            } else {
                g.title.clone()
            };
            to = to.item(&plain(app, &format!("tab-group-{}", g.id), &name)?);
        }
        menu = menu.item(&to.build()?);
    }
    if m.in_group {
        menu = menu.item(&plain(app, "tab-group-remove", &tr("remove_from_group"))?);
    }
    menu.item(&move_out)
        .item(&plain(app, "tab-bookmark", &tr("bookmark"))?)
        .separator()
        .item(&plain(app, "tab-close", &tr("close_tab"))?)
        .item(&plain(app, "tab-close-all", &tr("close_all_tabs"))?)
        .item(
            &MenuItemBuilder::with_id("reopen-tab", tr("reopen_closed_tab"))
                .enabled(closed)
                .build(app)?,
        )
        .build()
}

fn focus_omnibox(app: &AppHandle, n: u32) {
    let chrome = window::chrome(n);
    if let Some(webview) = app.get_webview(&chrome) {
        let _ = webview.set_focus();
    }
    let _ = app.emit_to(EventTarget::webview(chrome), "focus-omnibox", ());
}

/// Menu events arrive on the main thread. They act on the focused window; with none open (macOS
/// keeps running), New Tab, New Window and the screens open one.
pub fn handle(app: &AppHandle, event: MenuEvent) {
    let id = event.id().as_ref();
    if id.starts_with("bm-") && open_bar_bookmark(app, id) {
        return;
    }
    if let Some(i) = id.strip_prefix("pm-") {
        let shown = PAGE_MENU.lock().unwrap().as_ref().and_then(|s| {
            let action = s.actions.get(i.parse::<usize>().ok()?)?.clone();
            Some((s.window, s.tab, action))
        });
        if let Some((n, tab, action)) = shown {
            page_menu_action(app, n, tab, action);
        }
        return;
    }
    if id.starts_with("sm-") {
        screen_menu_answer(app, id);
        return;
    }
    if let Some(action) = id.strip_prefix("bmc-") {
        if let Some((n, item)) = *BAR_CONTEXT.lock().unwrap() {
            bar_context_action(app, n, item, action);
        }
        return;
    }
    run(app, id);
}

/// The menu item `id`, in the window menu items act on (`Tabs::focused`).
pub fn run(app: &AppHandle, id: &str) {
    use Action::*;
    // The tab menu's Add to group › a group.
    if let Some(gid) = id
        .strip_prefix("tab-group-")
        .and_then(|g| g.parse::<u32>().ok())
    {
        let tabs = app.state::<Tabs>();
        if let Err(e) = tabs.group_add(app, &tabs.menu_tabs(), gid) {
            eprintln!("menu {id}: {e}");
        }
        return;
    }
    let Some(act) = action(id) else {
        return;
    };
    // The setting is the app's, not a window's.
    if act == BookmarksBar {
        toggle_bar(app);
        return;
    }
    let tabs = app.state::<Tabs>();
    let Some(w) = tabs.focused() else {
        let opened = match act {
            Screen(url) => tabs
                .new_window(app, None)
                .and_then(|n| tabs.open_screen(app, n, url).map(|_| ())),
            NewTab | NewWindow => tabs.new_window(app, None).map(|_| ()),
            ReopenTab => tabs.reopen(app).map(|_| ()),
            NewIncognitoTab => tabs
                .new_window(app, None)
                .and_then(|n| tabs.open(app, n, "", true).map(|_| ())),
            _ => Ok(()),
        };
        if let Err(e) = opened {
            eprintln!("menu {id}: {e}");
        }
        return;
    };
    let snapshot = tabs.snapshot(w);
    let active = snapshot.active;
    let ids: Vec<u32> = snapshot.tabs.iter().map(|t| t.id).collect();
    let pick = |n: isize| {
        let at = active.and_then(|a| ids.iter().position(|&i| i == a))? as isize;
        let len = ids.len() as isize;
        Some(ids[(((at + n) % len) + len) as usize % len as usize])
    };
    let on_active = |f: &dyn Fn(u32) -> Result<(), String>| active.map_or(Ok(()), f);
    let on_menu_tab = |f: &dyn Fn(u32) -> Result<(), String>| tabs.menu_tab().map_or(Ok(()), f);
    let result = match act {
        Screen(url) => tabs.open_screen(app, w, url).map(|_| ()),
        NewTab | NewIncognitoTab => {
            let opened = tabs.open(app, w, "", act == NewIncognitoTab).map(|_| ());
            focus_omnibox(app, w);
            opened
        }
        // The new window's chrome opens its first tab and takes the typing.
        NewWindow => tabs.new_window(app, None).map(|_| ()),
        CloseWindow => app
            .get_window(&window::label(w))
            .map_or(Ok(()), |win| win.close().map_err(|e| e.to_string())),
        FocusOmnibox => {
            focus_omnibox(app, w);
            Ok(())
        }
        CloseTab => on_active(&|id| tabs.close_tabs(app, &[id], Closing::Tab)),
        // From an incognito tab the item reads Close all incognito tabs: only those close.
        CloseAll => {
            let incognito = snapshot
                .tabs
                .iter()
                .any(|t| active == Some(t.id) && t.incognito);
            let going: Vec<u32> = snapshot
                .tabs
                .iter()
                .filter(|t| !incognito || t.incognito)
                .map(|t| t.id)
                .collect();
            tabs.close_tabs(app, &going, Closing::All)
        }
        SearchTabs => app
            .emit_to(EventTarget::webview(window::chrome(w)), "search-tabs", ())
            .map_err(|e| e.to_string()),
        BookmarkPage => on_active(&|id| bookmark_toggle(app, w, id)),
        AddReading => on_active(&|id| {
            let tab = app.state::<Tabs>().tab(id).ok_or("no such tab")?;
            if tab.url.starts_with("http://") || tab.url.starts_with("https://") {
                read_later(app, w, &tab.url, &tab.title);
            }
            Ok(())
        }),
        ReopenTab => tabs.reopen(app).map(|_| ()),
        Find | FindNext | FindPrevious => {
            let step = match act {
                Find => "open",
                FindNext => "next",
                _ => "previous",
            };
            let _ = app.emit_to(
                EventTarget::webview(window::chrome(w)),
                "find",
                serde_json::json!({ "action": step }),
            );
            Ok(())
        }
        Print => on_active(&|id| {
            tabs.print(app, id).or_else(|e| {
                eprintln!("print: {e}");
                note(app, w, tr("this_page_could_not_be_printed"));
                Ok(())
            })
        }),
        Reload => on_active(&|id| tabs.reload(app, id)),
        Share => on_active(&|id| {
            share_tab(app, w, id);
            Ok(())
        }),
        DownloadPage => on_active(&|id| {
            crate::downloads::save_page(app, id);
            Ok(())
        }),
        FullPageScreenshot => on_active(&|id| {
            crate::page_shot::save(app, id);
            Ok(())
        }),
        ShowEverything => on_active(&|id| show_everything(app, w, id)),
        ViewSource => on_active(&|id| tabs.open_source(app, id).map(|_| ())),
        ShowReader => on_active(&|id| tabs.show_reader(app, id)),
        BlockElement => on_active(&|id| crate::picker::start(app, id)),
        ReportSite => on_active(&|id| {
            let url = crate::diagnostics::report_page(app, id).ok_or("no page to report")?;
            tabs.open_screen(app, w, &url).map(|_| ())
        }),
        CloseReader => on_active(&|id| tabs.close_reader(app, id)),
        ReaderSmaller | ReaderLarger => {
            on_active(&|id| tabs.reader_text(app, id, if act == ReaderLarger { 1 } else { -1 }))
        }
        ZoomIn | ZoomOut => on_active(&|id| {
            tabs.zoom_by(app, id, act == ZoomIn);
            Ok(())
        }),
        ZoomReset => on_active(&|id| {
            tabs.zoom_reset(app, id);
            Ok(())
        }),
        Stop => on_active(&|id| tabs.stop(app, id)),
        Back => on_active(&|id| tabs.back(app, id)),
        Forward => on_active(&|id| tabs.forward(app, id)),
        Home => on_active(&|id| tabs.go_home(app, id)),
        MoveTabLeft | MoveTabRight => on_active(&|id| {
            tabs.move_by(app, id, if act == MoveTabLeft { -1 } else { 1 });
            Ok(())
        }),
        TabReload => tabs
            .menu_tabs()
            .into_iter()
            .try_for_each(|id| tabs.reload(app, id)),
        TabClose => {
            let ids = tabs.menu_tabs();
            let kind = if ids.len() > 1 {
                Closing::Tabs
            } else {
                Closing::Tab
            };
            tabs.close_tabs(app, &ids, kind)
        }
        TabBookmark => {
            let added = tabs
                .menu_tabs()
                .into_iter()
                .filter_map(|id| tabs.tab(id))
                .filter(|t| {
                    crate::share::sharable(&t.url)
                        && !ct_core::api::bookmarks::is_bookmarked(t.url.clone())
                })
                .try_for_each(|t| {
                    ct_core::api::bookmarks::add_bookmark(None, t.url, t.title)
                        .map(|_| ())
                        .map_err(|e| format!("{e:?}"))
                });
            crate::commands::bookmarks_changed(app);
            added
        }
        TabCloseAll => on_menu_tab(&|id| {
            let all: Vec<u32> = tabs
                .window_of(id)
                .map(|n| tabs.snapshot(n).tabs.iter().map(|t| t.id).collect())
                .unwrap_or_default();
            tabs.close_tabs(app, &all, Closing::All)
        }),
        TabMoveWindow => tabs
            .move_tabs_to_new_window(app, &tabs.menu_tabs())
            .map(|_| ()),
        // A new group opens its panel, the name field focused (P4 Task 5).
        TabGroupNew => tabs
            .group_new(app, &tabs.menu_tabs())
            .map(|gid| tabs.group_panel(app, gid, true)),
        TabGroupRemove => tabs.group_remove(app, &tabs.menu_tabs()),
        Quit => {
            app.exit(0);
            Ok(())
        }
        // Handled before the window is picked.
        BookmarksBar => Ok(()),
        SiteSwitch => on_menu_tab(&|id| {
            let on = tabs.tab(id).is_some_and(|t| t.site_enabled);
            tabs.set_site(app, id, !on)
        }),
        NextTab | PrevTab => {
            if let Some(id) = pick(if act == NextTab { 1 } else { -1 }) {
                tabs.activate(app, id);
            }
            Ok(())
        }
        LastTab => {
            if let Some(&id) = ids.last() {
                tabs.activate(app, id);
            }
            Ok(())
        }
        Tab(n) => {
            if let Some(&id) = ids.get(n - 1) {
                tabs.activate(app, id);
            }
            Ok(())
        }
    };
    if let Err(e) = result {
        eprintln!("menu {id}: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::{IDS, ScreenMenuShown, action, blocked_line, keys, screen_menu_target};

    #[test]
    fn screen_menu_answers_the_last_menu_only() {
        let shown = ScreenMenuShown {
            window: 2,
            key: "k2".into(),
            ids: vec!["open".into(), "remove".into()],
        };
        assert_eq!(
            screen_menu_target(&shown, "sm-1"),
            Some((2, "k2".into(), "remove".into()))
        );
        assert_eq!(screen_menu_target(&shown, "sm-2"), None);
        assert_eq!(screen_menu_target(&shown, "pm-1"), None);
        assert_eq!(screen_menu_target(&shown, "sm-x"), None);
    }

    #[test]
    fn every_menu_id_has_an_action() {
        for id in IDS {
            assert!(action(id).is_some(), "{id} has no action");
        }
    }

    #[test]
    fn unknown_ids_have_no_action() {
        assert_eq!(action("nope"), None);
        assert_eq!(action("tab-0"), None);
        assert_eq!(action("tab-9"), None);
    }

    #[test]
    fn keys_follow_the_os() {
        if cfg!(target_os = "macos") {
            assert_eq!(keys("back"), Some("Cmd+["));
            assert_eq!(keys("stop"), Some("Cmd+."));
            assert_eq!(keys("history"), Some("Cmd+Y"));
        } else {
            assert_eq!(keys("back"), Some("Alt+Left"));
            assert_eq!(keys("stop"), None);
            assert_eq!(keys("history"), Some("Ctrl+H"));
        }
        assert_eq!(keys("tab-3"), Some("CmdOrCtrl+3"));
        assert_eq!(keys("move-tab-left"), Some("Ctrl+Shift+PageUp"));
        assert_eq!(keys("bookmark-page").map(|k| k.ends_with("+D")), Some(true));
        assert_eq!(keys("bookmarks-bar"), Some("CmdOrCtrl+Shift+B"));
    }

    #[test]
    fn blocked_line_follows_android_plurals() {
        crate::i18n::english();
        assert_eq!(blocked_line(0), "No ads blocked on this page");
        assert_eq!(blocked_line(1), "1 ad or tracker blocked on this page");
        assert_eq!(blocked_line(12), "12 ads and trackers blocked on this page");
    }
}
