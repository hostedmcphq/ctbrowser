//! Week 35 modes (docs/superpowers/plans/2026-12-09-desktop-features.md): menus, reopen closed
//! tab, find, print, zoom, Secure DNS and opened links. Same helpers and report as `super`.
use serde_json::json;
use tauri::{AppHandle, Manager};

use super::{chrome_eval, fixture, on_main, poll, poll_for, report, reset, snapshot, tab_eval};
use crate::tabs::Tabs;

/// The mode's result, or None for a mode this file does not have.
pub fn run(app: &AppHandle, mode: &str, base: &str, log: &fixture::Log) -> Option<bool> {
    Some(match mode {
        "menus" => menus(app, base),
        "pip" => pip(app, base),
        "recent" => recent(app, base),
        "find" => find(app, base),
        "zoom" => zoom(app, base),
        "securedns" => securedns(app, base, log),
        "opened" => opened(app, base),
        "single" => single(app, base),
        "overlay" => overlay(app, base, log),
        "window" => window_mode(app),
        "favicons" => favicons_mode(app, base),
        "tabstrip" => tabstrip(app, base),
        "newtab" => newtab(app, base),
        "suggest" => suggest_mode(app, base, log),
        "toolbar" => toolbar_mode(app, base),
        "sitepanel" => sitepanel(app, base),
        "dlpanel" => dlpanel(app, base),
        "bookmarksbar" => bookmarksbar(app, base),
        "sitesettings" => sitesettings(app, base, log),
        "safebrowsing" => safebrowsing(app, base),
        "shell" => shell_mode(app, base),
        "settingsrows" => settingsrows(app),
        "undo" => undo(app, base),
        "tabsearch" => tabsearch(app, base),
        "selection" => selection(app, base),
        "groups" => groups(app, base),
        "groupeditor" => groupeditor(app, base),
        "memory" => memory(app, base),
        "appearance" => appearance(app, base),
        "home" => home(app, base),
        "pinch" => pinch(app, base),
        "welcome" => welcome(app),
        "backup" => backup(app),
        "dock" => dock(app),
        "lock" => lock(app, base),
        "diagnostics" => diagnostics(app, base),
        "wifiwait" => wifiwait(app, base),
        _ => return None,
    })
}

fn url_of(app: &AppHandle, id: u32) -> String {
    tab(app, id).map(|t| t.url).unwrap_or_default()
}

/// Tab `id`, in whichever window it is.
fn tab(app: &AppHandle, id: u32) -> Option<crate::tablist::TabInfo> {
    on_main(app, move |a| a.state::<Tabs>().tab(id))
}

/// Tab `id` shows an address ending in `suffix` and has finished loading.
fn loaded(app: &AppHandle, id: u32, suffix: &str) -> bool {
    poll(|| tab(app, id).is_some_and(|t| t.url.ends_with(suffix) && !t.loading))
}

fn navigate(app: &AppHandle, id: u32, url: String) -> bool {
    on_main(app, move |a| a.state::<Tabs>().navigate(a, id, &url)).is_ok()
}

fn order(app: &AppHandle) -> Vec<u32> {
    snapshot(app).tabs.iter().map(|t| t.id).collect()
}

fn menu(app: &AppHandle, id: &'static str) {
    on_main(app, move |a| crate::menu::run(a, id));
}

/// Every item id of the app menu, its submenus included; off macOS, of the ⋮ menu for `tab` and
/// of the keys.
fn app_menu_ids(app: &AppHandle, tab: Option<crate::tablist::TabInfo>) -> Vec<String> {
    fn walk(items: Vec<tauri::menu::MenuItemKind<tauri::Wry>>, out: &mut Vec<String>) {
        for item in items {
            out.push(item.id().as_ref().to_string());
            if let Some(sub) = item.as_submenu() {
                walk(sub.items().unwrap_or_default(), out);
            }
        }
    }
    on_main(app, move |a| {
        let mut out = Vec::new();
        if let Some(menu) = a.menu() {
            walk(menu.items().unwrap_or_default(), &mut out);
        }
        // Windows and Linux have no menu bar: the ⋮ menu (with a web page, a tab closed) and the
        // keys (shortcuts.rs) reach the rest.
        if cfg!(not(target_os = "macos")) {
            if let Ok(menu) = crate::menu::page_menu(a, tab.as_ref(), true) {
                walk(menu.items().unwrap_or_default(), &mut out);
            }
            out.extend(
                crate::menu::IDS
                    .iter()
                    .filter(|id| crate::menu::keys_on(id, false).is_some())
                    .map(|id| id.to_string()),
            );
        }
        out
    })
}

/// Task 1: Back and Forward, moving tabs with the keys, nothing on a screen, every id in the menu.
fn menus(app: &AppHandle, base: &str) -> bool {
    let a = reset(app);
    let first_page = navigate(app, a, format!("{base}/page.html")) && loaded(app, a, "/page.html");
    let second = navigate(app, a, format!("{base}/echo-cookie")) && loaded(app, a, "/echo-cookie");
    menu(app, "back");
    let back = loaded(app, a, "/page.html");
    menu(app, "forward");
    let forward = loaded(app, a, "/echo-cookie");
    let b = super::open(app, format!("{base}/page.html"));
    let c = super::open(app, format!("{base}/page.html"));
    let start = order(app) == [a, b, c];
    menu(app, "move-tab-left");
    let left = order(app) == [a, c, b];
    menu(app, "move-tab-right");
    let right = order(app) == [a, b, c];
    // On a screen, Back, Stop and moving act without loading anything under it.
    let screen = on_main(app, move |x| {
        let tabs = x.state::<Tabs>();
        tabs.activate(x, a);
        tabs.show_screen(x, a, "ctbrowser://settings")
    })
    .is_ok();
    menu(app, "back");
    menu(app, "stop");
    menu(app, "move-tab-right");
    std::thread::sleep(std::time::Duration::from_millis(800));
    let stays = url_of(app, a) == "ctbrowser://settings" && order(app) == [b, a, c];
    let ids = app_menu_ids(app, tab(app, b));
    let popup_only = [
        "adblock",
        "tab-reload",
        "tab-close",
        "tab-move-window",
        "site-switch",
        // Simplified view: the ⋮ menu and the omnibox's icon (P2 Task 10).
        "show-reader",
        "close-reader",
        "reader-smaller",
        "reader-larger",
        // Block element: the ⋮ menu only, as on Android (P3 Task 7).
        "block-element",
        // Report a broken site: the ⋮ menu only, as on the phones.
        "report-site",
        // Full-page screenshot: the ⋮ menu only, where the row is off when there is no page to take.
        "full-page-screenshot",
        // Show everything on this site: the ⋮ menu only, while the data saver holds the page back.
        "show-everything",
        // Close all tabs: ⋮ and the tab menu, as Android's tab switcher menu (P4 Task 1).
        "close-all",
        "tab-close-all",
        "tab-bookmark",
        // The tab menu's groups (P4 Task 4).
        "tab-group-new",
        "tab-group-remove",
        // Manage profiles: the toolbar's profile panel.
        "profiles",
    ];
    let missing: Vec<&str> = crate::menu::IDS
        .iter()
        .copied()
        .filter(|id| !popup_only.contains(id))
        .filter(|id| *id != "settings" || cfg!(target_os = "macos"))
        // macOS quits from its own Quit item, which has no id.
        .filter(|id| *id != "quit" || cfg!(not(target_os = "macos")))
        // Windows and Linux stop a load with the toolbar's button: Esc stays the page's.
        .filter(|id| *id != "stop" || cfg!(target_os = "macos"))
        .filter(|id| !ids.iter().any(|i| i == id))
        .collect();
    let pass = first_page
        && second
        && back
        && forward
        && start
        && left
        && right
        && screen
        && stays
        && missing.is_empty();
    report(
        json!({"check": "menus", "pass": pass, "first": first_page, "second": second,
        "back": back, "forward": forward, "start": start, "left": left, "right": right,
        "screen": screen, "stays": stays, "missing": missing, "order": order(app)}),
    );
    pass
}

fn close(app: &AppHandle, id: u32) {
    on_main(app, move |a| a.state::<Tabs>().close(a, id)).expect("close");
}

fn closed_urls(app: &AppHandle) -> Vec<String> {
    on_main(app, |a| a.state::<Tabs>().closed_list())
        .into_iter()
        .map(|c| c.url)
        .collect()
}

/// Task 2: Reopen closed tab, the Recent tabs screen, a tab whose window is gone, incognito.
fn recent(app: &AppHandle, base: &str) -> bool {
    let w = super::first(app);
    let a = reset(app);
    let first_page =
        navigate(app, a, format!("{base}/page.html?a")) && loaded(app, a, "/page.html?a");
    let b = super::open(app, format!("{base}/page.html?b"));
    let second = loaded(app, b, "/page.html?b");
    close(app, b);
    menu(app, "reopen-tab");
    let s = snapshot(app);
    let reopened = s.tabs.len() == 2
        && s.tabs[1].url.ends_with("/page.html?b")
        && s.active == Some(s.tabs[1].id);
    // The Recent tabs screen lists both, newest first; a row opens its page in the screen's tab.
    let keep = on_main(app, move |x| x.state::<Tabs>().open(x, w, "", false)).expect("blank");
    for t in s.tabs {
        close(app, t.id);
    }
    menu(app, "recent");
    let rows = |app: &AppHandle| {
        chrome_eval(
            app,
            "document.querySelectorAll('ct-screen .card button.row').length",
        )
    };
    let listed = poll(|| rows(app) == "2") && url_of(app, keep) == "ctbrowser://recent";
    let newest = closed_urls(app)
        .first()
        .is_some_and(|u| u.ends_with("/page.html?b"));
    chrome_eval(
        app,
        "(() => { const r = document.querySelector('ct-screen .card button.row'); if (r) r.click(); return !!r })()",
    );
    let opened = loaded(app, keep, "/page.html?b") && closed_urls(app).len() == 1;
    // Window gone: its tab comes back in the focused window.
    let w2 = super::new_window(app);
    std::thread::sleep(std::time::Duration::from_secs(3));
    let c = super::open_in(app, w2, format!("{base}/page.html?c"));
    let third = loaded(app, c, "/page.html?c");
    on_main(app, move |x| {
        x.get_window(&crate::window::label(w2))
            .map(|win| win.close())
    });
    let one = poll(|| super::windows(app) == [w]);
    menu(app, "reopen-tab");
    let gone = poll(|| {
        snapshot(app)
            .tabs
            .iter()
            .any(|t| t.url.ends_with("/page.html?c"))
    });
    // Incognito tabs never go to the list.
    let before = closed_urls(app).len();
    let x = on_main(app, {
        let url = format!("{base}/page.html?x");
        move |a| a.state::<Tabs>().open(a, w, &url, true)
    })
    .expect("incognito");
    close(app, x);
    let private =
        closed_urls(app).len() == before && !closed_urls(app).iter().any(|u| u.ends_with("?x"));
    let pass = first_page
        && second
        && reopened
        && listed
        && newest
        && opened
        && third
        && one
        && gone
        && private;
    report(
        json!({"check": "recent", "pass": pass, "first": first_page, "second": second,
        "reopened": reopened, "listed": listed, "rows": rows(app), "newest": newest, "opened": opened,
        "third": third, "one": one, "gone": gone, "private": private, "closed": closed_urls(app)}),
    );
    pass
}

/// The find bar's count, or "hidden" while it is closed.
fn find_count(app: &AppHandle) -> String {
    let v = chrome_eval(
        app,
        "(() => { const b = document.querySelector('ct-findbar'); if (!b || b.hidden) return 'hidden'; const c = b.querySelector('.find-count'); return c.textContent + (c.classList.contains('none') ? ' none' : '') })()",
    );
    serde_json::from_str::<String>(&v).unwrap_or(v)
}

fn find_type(app: &AppHandle, text: &str) {
    chrome_eval(
        app,
        format!(
            "(() => {{ const f = document.querySelector('.find-field'); f.value = {text:?}; f.dispatchEvent(new Event('input')); return 1 }})()"
        ),
    );
}

fn highlights(app: &AppHandle, id: u32) -> String {
    tab_eval(app, id, "CSS.highlights.get('ct-find')?.size ?? 0")
}

/// P2 Task 12: picture-in-picture is the engine's own (WebKit's video controls); the page sees
/// the standard API on and WebKit's presentation mode supported, so the app adds nothing. macOS
/// only: Linux and Windows are checked in their VMs.
fn pip(app: &AppHandle, base: &str) -> bool {
    if !cfg!(target_os = "macos") {
        report(json!({"check": "pip", "pass": true, "skipped": "macOS only"}));
        return true;
    }
    let a = reset(app);
    let page = on_main(app, {
        let url = format!("{base}/video.html");
        move |x| x.state::<Tabs>().navigate(x, a, &url)
    })
    .is_ok()
        && poll(|| {
            snapshot(app)
                .tabs
                .iter()
                .any(|t| t.id == a && t.url.ends_with("/video.html") && !t.loading)
        });
    // The video has a picture (a canvas stream), as WebKit asks before it offers the mode.
    let ready = poll(|| tab_eval(app, a, "window.__ct_ready === true") == "true");
    let probe = "JSON.stringify([document.pictureInPictureEnabled === true, typeof HTMLVideoElement.prototype.webkitSupportsPresentationMode === 'function' && document.getElementById('v').webkitSupportsPresentationMode('picture-in-picture')])";
    let answer = serde_json::from_str::<String>(&tab_eval(app, a, probe)).unwrap_or_default();
    let pass = page && ready && answer == "[true,true]";
    report(json!({"check": "pip", "pass": pass, "page": page, "ready": ready, "answer": answer}));
    pass
}

/// Task 3: find counts and steps through matches (also across elements), wraps, says when there
/// is none, closes when the page or the tab changes; Print goes to the active page only.
fn find(app: &AppHandle, base: &str) -> bool {
    let a = reset(app);
    let page = navigate(app, a, format!("{base}/find.html")) && loaded(app, a, "/find.html");
    menu(app, "find");
    let shown = poll(|| find_count(app).is_empty());
    let toolbar_hidden = chrome_eval(app, "document.querySelector('ct-toolbar').hidden") == "true";
    let focused = chrome_eval(
        app,
        "document.activeElement?.classList.contains('find-field') ?? false",
    );
    find_type(app, "alpha");
    let counted = poll(|| find_count(app) == "1/3");
    let painted = highlights(app, a) == "3";
    menu(app, "find-next");
    let next = poll(|| find_count(app) == "2/3");
    menu(app, "find-previous");
    menu(app, "find-previous");
    let wrapped = poll(|| find_count(app) == "3/3");
    find_type(app, "zzz");
    let none = poll(|| find_count(app) == "0/0 none");
    // navigate closes
    let moved = navigate(app, a, format!("{base}/page.html")) && loaded(app, a, "/page.html");
    let closed_on_navigate = poll(|| find_count(app) == "hidden")
        && chrome_eval(app, "document.querySelector('ct-toolbar').hidden") == "false";
    // switch closes, and the tab it was on loses its highlights
    let again = navigate(app, a, format!("{base}/find.html")) && loaded(app, a, "/find.html");
    menu(app, "find");
    find_type(app, "alpha");
    let reopened = poll(|| find_count(app) == "1/3");
    let b = super::open(app, format!("{base}/page.html"));
    let closed_on_switch = poll(|| find_count(app) == "hidden");
    let cleared = poll(|| highlights(app, a) == "0");
    // Print: the active web page; nothing on a screen.
    let printed_before = crate::tabs::PRINTED.lock().unwrap().len();
    menu(app, "print");
    let printed = crate::tabs::PRINTED.lock().unwrap().last() == Some(&b);
    on_main(app, move |x| {
        x.state::<Tabs>().show_screen(x, b, "ctbrowser://settings")
    })
    .expect("screen");
    menu(app, "print");
    let screen_skipped = crate::tabs::PRINTED.lock().unwrap().len() == printed_before + 1;
    let pass = page
        && shown
        && toolbar_hidden
        && counted
        && painted
        && next
        && wrapped
        && none
        && moved
        && closed_on_navigate
        && again
        && reopened
        && closed_on_switch
        && cleared
        && printed
        && screen_skipped;
    report(
        json!({"check": "find", "pass": pass, "page": page, "shown": shown,
        "toolbar_hidden": toolbar_hidden, "focused": focused, "counted": counted,
        "painted": painted, "highlights": highlights(app, a), "next": next, "wrapped": wrapped,
        "none": none, "moved": moved, "closed_on_navigate": closed_on_navigate, "again": again,
        "reopened": reopened, "closed_on_switch": closed_on_switch, "cleared": cleared,
        "printed": printed, "screen_skipped": screen_skipped, "count": find_count(app)}),
    );
    pass
}

fn width(app: &AppHandle, id: u32) -> f64 {
    tab_eval(app, id, "innerWidth").parse().unwrap_or(0.0)
}

/// Tab `id`'s page is `w / scale` wide, give or take 2 px.
fn scaled(app: &AppHandle, id: u32, w: f64, scale: f64) -> bool {
    poll(|| (width(app, id) - w / scale).abs() <= 2.0)
}

fn note_text(app: &AppHandle) -> String {
    let v = chrome_eval(
        app,
        "document.querySelector('ct-toolbar .message')?.textContent ?? ''",
    );
    serde_json::from_str::<String>(&v).unwrap_or(v)
}

fn set_text_zoom(app: &AppHandle, percent: u32) -> bool {
    let saved = ct_core::api::settings::get_settings().and_then(|mut s| {
        s.text_zoom = percent;
        ct_core::api::settings::save_settings(s)
    });
    on_main(app, crate::settings_applied);
    saved.is_ok()
}

/// Task 4: zoom keys per tab with a note, Actual size back to the default, a new default for
/// tabs nobody zoomed and for new tabs, nothing on a screen.
fn zoom(app: &AppHandle, base: &str) -> bool {
    let a = reset(app);
    let page = navigate(app, a, format!("{base}/page.html")) && loaded(app, a, "/page.html");
    let w = width(app, a);
    menu(app, "zoom-in");
    let zoomed = scaled(app, a, w, 1.15);
    let noted = poll(|| note_text(app) == "115%");
    menu(app, "zoom-reset");
    let reset_back = scaled(app, a, w, 1.0);
    // A tab with its own zoom keeps it when the default changes.
    let own = super::open(app, format!("{base}/page.html?own"));
    let own_loaded = loaded(app, own, "?own");
    menu(app, "zoom-in");
    let own_zoomed = scaled(app, own, w, 1.15);
    let default_saved = set_text_zoom(app, 150);
    let follows = scaled(app, a, w, 1.5);
    let keeps = scaled(app, own, w, 1.15);
    let fresh = super::open(app, format!("{base}/page.html?fresh"));
    let fresh_scaled = loaded(app, fresh, "?fresh") && scaled(app, fresh, w, 1.5);
    menu(app, "zoom-reset");
    let back_to_default = scaled(app, fresh, w, 1.5);
    // A screen: nothing zooms and no note shows.
    std::thread::sleep(std::time::Duration::from_millis(3500));
    on_main(app, move |x| {
        x.state::<Tabs>()
            .show_screen(x, fresh, "ctbrowser://settings")
    })
    .expect("screen");
    menu(app, "zoom-in");
    std::thread::sleep(std::time::Duration::from_millis(800));
    let screen_quiet = note_text(app).is_empty();
    let restored = set_text_zoom(app, 100);
    let pass = page
        && w > 0.0
        && zoomed
        && noted
        && reset_back
        && own_loaded
        && own_zoomed
        && default_saved
        && follows
        && keeps
        && fresh_scaled
        && back_to_default
        && screen_quiet
        && restored;
    report(
        json!({"check": "zoom", "pass": pass, "page": page, "width": w, "zoomed": zoomed,
        "noted": noted, "reset": reset_back, "own": own_zoomed, "saved": default_saved,
        "follows": follows, "keeps": keeps, "fresh": fresh_scaled, "default": back_to_default,
        "screen_quiet": screen_quiet, "restored": restored, "now": width(app, a)}),
    );
    pass
}

fn set_secure_dns(app: &AppHandle, choice: &str, strict: bool) -> bool {
    let saved = ct_core::api::settings::get_settings().and_then(|mut s| {
        s.secure_dns = choice.to_string();
        s.secure_dns_strict = strict;
        ct_core::api::settings::save_settings(s)
    });
    on_main(app, crate::settings_applied);
    saved.is_ok()
}

fn titled(app: &AppHandle, id: u32, title: &str, limit: std::time::Duration) -> bool {
    super::poll_for(limit, || tab(app, id).is_some_and(|t| t.title == title))
}

/// Task 6: pages look names up through the proxy and DoH (a name only the fixture's resolver
/// knows loads); strict with a dead resolver loads nothing; off goes direct (Review Focus 5).
fn securedns(app: &AppHandle, base: &str, log: &fixture::Log) -> bool {
    let port = base.rsplit(':').next().unwrap_or("0").to_string();
    let a = reset(app);
    let on = set_secure_dns(app, "https://e2e.test/dns-query", false)
        && crate::secure_dns::port().is_some();
    let before = crate::secure_dns::connections();
    // Linux and Windows send only https through the proxy (secure_dns/linux.rs, windows.rs) and
    // the fixture speaks no TLS: there the tunnel the page opens is the proof.
    let tunnels_only = cfg!(any(target_os = "linux", windows));
    let scheme = if tunnels_only { "https" } else { "http" };
    let page = super::open(app, format!("{scheme}://dns.e2e.test:{port}/dns-page"));
    let resolved = if tunnels_only {
        poll(|| crate::secure_dns::connections() > before)
    } else {
        titled(app, page, "dns ok", std::time::Duration::from_secs(15))
    };
    let tunnelled = crate::secure_dns::connections() > before;
    // P1 Task 5: the app's own https requests go through the proxy too (the fixture speaks no
    // TLS, so the request fails after the tunnel opens; the tunnel is the proof).
    let app_before = crate::secure_dns::connections();
    let _ = crate::fetch::get_within(
        &format!("https://dns.e2e.test:{port}/page.html"),
        &[],
        std::time::Duration::from_secs(3),
    );
    let app_tunnel = crate::secure_dns::connections() > app_before;
    // A name no DNS knows is a missing site, not a failure of Secure DNS; and it says nothing about
    // the site's https (Always use secure connections tries https first here).
    let kind = |id: u32| tab(app, id).and_then(|t| t.problem).map(|p| p.kind);
    let missing_tab = super::open(app, "http://ct-e2e-missing.invalid/".into());
    let missing = poll(|| kind(missing_tab) == Some(crate::problem::Kind::NotFound));
    let missing_kind = format!("{:?}", kind(missing_tab));
    // Strict with a resolver that fails: nothing reaches the site, and the page says why.
    let strict = set_secure_dns(app, "https://e2e.test/dns-fail", true);
    let strict_tab = super::open(app, "https://ct-e2e-strict.invalid/".into());
    let explained = poll(|| kind(strict_tab) == Some(crate::problem::Kind::SecureDns));
    let strict_kind = format!("{:?}", kind(strict_tab));
    let strict_page = tab(app, strict_tab).map(|t| (t.title, t.url, t.loading));
    let served = super::seen(log, "/dns-page");
    let nx = super::open(app, format!("http://nx.e2e.test:{port}/dns-page?nx"));
    std::thread::sleep(std::time::Duration::from_secs(5));
    let blocked = super::seen(log, "/dns-page") == served
        && tab(app, nx).is_some_and(|t| t.title != "dns ok");
    // Off: the next page connects directly.
    let off = set_secure_dns(app, "off", false) && crate::secure_dns::port().is_none();
    let count = crate::secure_dns::connections();
    let direct_tab = super::open(app, format!("{base}/dns-page?direct"));
    let direct = titled(
        app,
        direct_tab,
        "dns ok",
        std::time::Duration::from_secs(10),
    ) && crate::secure_dns::connections() == count;
    // The Settings row's select says Off.
    let _ = on_main(app, move |x| {
        let tabs = x.state::<Tabs>();
        tabs.activate(x, a);
        tabs.show_screen(x, a, "ctbrowser://settings/privacy")
    });
    let row = |app: &AppHandle| {
        let v = chrome_eval(
            app,
            "(() => { const r = [...document.querySelectorAll('ct-screen .row')].find(r => r.querySelector('.row-icon')); const all = [...document.querySelectorAll('ct-screen .row')].map(r => [r.querySelector('.row-title')?.textContent, r.querySelector('select')?.selectedOptions[0]?.textContent ?? r.querySelector('.row-value')?.textContent]); return JSON.stringify(all) })()",
        );
        serde_json::from_str::<String>(&v).unwrap_or(v)
    };
    let want = serde_json::to_string(&(crate::i18n::tr("secure_dns"), crate::i18n::tr("off")))
        .unwrap_or_default();
    let shown = poll(|| row(app).contains(&want));
    let restored = set_secure_dns(app, "off", false);
    let pass = on
        && resolved
        && tunnelled
        && missing
        && strict
        && explained
        && blocked
        && off
        && direct
        && shown
        && restored;
    report(
        json!({"check": "securedns", "pass": pass, "on": on, "resolved": resolved,
        "missing": missing, "missing_kind": missing_kind, "explained": explained, "strict_kind": strict_kind, "strict_page": strict_page,
        "tunnelled": tunnelled, "app_tunnel": app_tunnel, "strict": strict, "blocked": blocked, "off": off, "direct": direct,
        "shown": shown, "rows": row(app), "restored": restored,
        "page_tab": tab(app, page).map(|t| (t.title, t.url, t.loading, t.problem.map(|p| format!("{:?} {:?}", p.kind, p.code)))),
        "connections": crate::secure_dns::connections()}),
    );
    pass
}

/// Task 7: links from other apps open as new tabs (web addresses only, the last one active);
/// e2e never changes this Mac's default browser.
fn opened(app: &AppHandle, base: &str) -> bool {
    reset(app);
    let before = snapshot(app).tabs.len();
    crate::opened::open(
        app,
        vec![
            format!("{base}/page.html?link1"),
            "file:///etc/hosts".into(),
            format!("{base}/page.html?link2"),
        ],
    );
    let s = || snapshot(app);
    let both = poll(|| s().tabs.len() == before + 2);
    let snap = s();
    let urls: Vec<&str> = snap.tabs.iter().map(|t| t.url.as_str()).collect();
    let in_order =
        urls.iter().any(|u| u.ends_with("?link1")) && urls.iter().any(|u| u.ends_with("?link2"));
    let last_active = snap
        .tabs
        .iter()
        .find(|t| t.url.ends_with("?link2"))
        .is_some_and(|t| snap.active == Some(t.id));
    let no_file = !urls.iter().any(|u| u.starts_with("file:"));
    let (refused, supported) = {
        let a = app.clone();
        let refused =
            tauri::async_runtime::block_on(crate::commands::default_browser_set(a)).is_err();
        let d = tauri::async_runtime::block_on(crate::commands::default_browser(app.clone()));
        (
            refused,
            d.map(|d| serde_json::to_value(d).unwrap_or_default()["supported"] == true)
                .unwrap_or(false),
        )
    };
    let pass = both
        && in_order
        && last_active
        && no_file
        && refused
        && supported == cfg!(target_os = "macos");
    report(
        json!({"check": "opened", "pass": pass, "both": both, "in_order": in_order,
        "last_active": last_active, "no_file": no_file, "refused": refused, "supported": supported,
        "urls": urls}),
    );
    pass
}

/// One app at a time (Windows and Linux): a second start of this program on the same data folder
/// hands its address to this one and exits; a second start with no address adds no tab. macOS
/// keeps one app itself.
fn single(app: &AppHandle, base: &str) -> bool {
    if cfg!(target_os = "macos") {
        report(json!({"check": "single", "pass": true, "skipped": "macos"}));
        return true;
    }
    reset(app);
    let count = || snapshot(app).tabs.len();
    // The second start: the same program and data folder, as a person's run (no check mode).
    let start = |args: &[String]| {
        std::process::Command::new(std::env::current_exe().expect("exe"))
            .args(args)
            .env_remove("CT_DESKTOP_CHECK")
            .spawn()
    };
    let exited = |child: std::io::Result<std::process::Child>| {
        let Ok(mut child) = child else {
            return false;
        };
        // A later start sets up GTK before it hands over, and GTK's start on CI's display waits
        // for D-Bus until its 25 s timeout (every start there, the first app's too: 28 December
        // 2026, gdb in g_dbus_proxy_new_sync under g_application_register).
        let ended = poll_for(std::time::Duration::from_secs(45), || {
            child.try_wait().is_ok_and(|s| s.is_some())
        });
        if !ended {
            let _ = child.kill();
            let _ = child.wait();
            return false;
        }
        child.wait().is_ok_and(|s| s.success())
    };
    let before = count();
    let child_exited = exited(start(&[format!("{base}/page.html?single")]));
    let opened = poll(|| {
        snapshot(app)
            .tabs
            .iter()
            .any(|t| t.url.ends_with("?single"))
    });
    let count_plus_one = count() == before + 1;
    let after = count();
    let exited_again = exited(start(&[]));
    std::thread::sleep(std::time::Duration::from_secs(2));
    let no_new_tab = count() == after;
    let pass = child_exited && opened && count_plus_one && exited_again && no_new_tab;
    report(
        json!({"check": "single", "pass": pass, "child_exited": child_exited,
        "opened": opened, "count_plus_one": count_plus_one, "exited_again": exited_again,
        "no_new_tab": no_new_tab}),
    );
    pass
}

/// macOS: whether the view under window point (`x`, `y`, from the top left) belongs to webview
/// `label` — the one a click there would reach.
#[cfg(target_os = "macos")]
fn on_top(app: &AppHandle, label: String, x: f64, y: f64) -> bool {
    let (tx, rx) = std::sync::mpsc::channel();
    on_main(app, move |a| {
        let Some(view) = a.get_webview(&label) else {
            let _ = tx.send(false);
            return;
        };
        let _ = view.with_webview(move |p| unsafe {
            use objc2::msg_send;
            use objc2::runtime::AnyObject;
            let web = p.inner() as *mut AnyObject;
            let window: *mut AnyObject = msg_send![web, window];
            let content: *mut AnyObject = msg_send![window, contentView];
            let frame: objc2_foundation::NSRect = msg_send![content, frame];
            let point = objc2_foundation::NSPoint::new(x, frame.size.height - y);
            let hit: *mut AnyObject = msg_send![content, hitTest: point];
            let inside: bool = !hit.is_null() && msg_send![hit, isDescendantOf: web];
            let _ = tx.send(inside);
        });
    });
    rx.recv_timeout(std::time::Duration::from_secs(5))
        .unwrap_or(false)
}

/// Task 1 (P1): the overlay opens above the page without moving or reloading it, gives the page
/// its clicks back when closed, and closes on a tab change (Review Focus 1).
fn overlay(app: &AppHandle, base: &str, log: &fixture::Log) -> bool {
    let a = reset(app);
    let w = super::first(app);
    let page = navigate(app, a, format!("{base}/find.html")) && loaded(app, a, "/find.html");
    tab_eval(
        app,
        a,
        "document.body.style.height = '5000px'; scrollTo(0, 300); scrollY",
    );
    let loads = super::seen(log, "/find.html");
    let rect = crate::overlay::Rect {
        x: 100.0,
        y: 200.0,
        w: 300.0,
        h: 200.0,
    };
    let shown = on_main(app, move |x| {
        crate::overlay::show(x, w, "test", rect, json!({}))
    })
    .is_ok();
    let drawn = poll(|| {
        let v = super::overlay_eval(app, w, "!!document.getElementById('overlay-test')");
        v == "true"
    });
    #[cfg(target_os = "macos")]
    let above = on_top(app, crate::overlay::label(w), 200.0, 300.0);
    #[cfg(not(target_os = "macos"))]
    let above = true;
    let still = tab_eval(app, a, "scrollY") == "300" && super::seen(log, "/find.html") == loads;
    on_main(app, move |x| crate::overlay::hide(x, w));
    std::thread::sleep(std::time::Duration::from_millis(300));
    #[cfg(target_os = "macos")]
    let page_again = on_top(app, format!("tab-{a}"), 200.0, 300.0);
    #[cfg(not(target_os = "macos"))]
    let page_again = true;
    let after_hide = tab_eval(app, a, "scrollY") == "300";
    // A tab change closes it.
    let _ = on_main(app, move |x| {
        crate::overlay::show(x, w, "test", rect, json!({}))
    });
    let b = super::open(app, format!("{base}/page.html"));
    let closed = poll(|| crate::overlay::shown(w).is_none());
    // The overlay stays above pages made after it.
    let _ = on_main(app, move |x| {
        crate::overlay::show(x, w, "test", rect, json!({}))
    });
    #[cfg(target_os = "macos")]
    let above_new = on_top(app, crate::overlay::label(w), 200.0, 300.0);
    #[cfg(not(target_os = "macos"))]
    let above_new = true;
    on_main(app, move |x| crate::overlay::hide(x, w));
    let _ = b;
    let pass =
        page && shown && drawn && above && still && page_again && after_hide && closed && above_new;
    report(
        json!({"check": "overlay", "pass": pass, "page": page, "shown": shown, "drawn": drawn,
        "above": above, "still": still, "page_again": page_again, "after_hide": after_hide,
        "closed": closed, "above_new": above_new}),
    );
    pass
}

/// macOS: the window's style mask, title visibility, and the close button's centre from the top.
#[cfg(target_os = "macos")]
fn window_shape(app: &AppHandle, n: u32) -> (u64, isize, f64) {
    on_main(app, move |a| {
        let Some(w) = a.get_window(&crate::window::label(n)) else {
            return (0, 0, 0.0);
        };
        let Ok(ns) = w.ns_window() else {
            return (0, 0, 0.0);
        };
        unsafe {
            use objc2::msg_send;
            use objc2::runtime::AnyObject;
            use objc2_foundation::NSRect;
            let ns = ns as *mut AnyObject;
            let mask: u64 = msg_send![ns, styleMask];
            let title: isize = msg_send![ns, titleVisibility];
            let close: *mut AnyObject = msg_send![ns, standardWindowButton: 0usize];
            let bounds: NSRect = msg_send![close, bounds];
            let r: NSRect =
                msg_send![close, convertRect: bounds, toView: std::ptr::null_mut::<AnyObject>()];
            let frame: NSRect = msg_send![ns, frame];
            let top = frame.size.height - (r.origin.y + r.size.height);
            (mask, title, top + r.size.height / 2.0)
        }
    })
}

/// Task 1 (P1): full size like Chrome — the tab strip is the title bar, the window buttons sit
/// centred in it, the strip leaves them room, and the Window menu can zoom.
fn window_mode(app: &AppHandle) -> bool {
    reset(app);
    #[cfg(target_os = "macos")]
    let (mask, title, centre) = window_shape(app, super::first(app));
    #[cfg(target_os = "macos")]
    let shape =
        mask & (1 << 15) != 0 && title == 1 && (centre - crate::layout::STRIP_H / 2.0).abs() <= 2.0;
    #[cfg(not(target_os = "macos"))]
    let (shape, centre) = (true, 0.0);
    let padding = chrome_eval(
        app,
        "getComputedStyle(document.querySelector('ct-tabstrip')).paddingLeft",
    );
    let room = !cfg!(target_os = "macos") || padding == "\"86px\"";
    let drag = chrome_eval(
        app,
        "document.querySelector('ct-tabstrip').hasAttribute('data-tauri-drag-region') && document.querySelector('ct-tabstrip .tabs').hasAttribute('data-tauri-drag-region')",
    ) == "true";
    #[cfg(target_os = "macos")]
    let menu_zoom = {
        let zoom = crate::i18n::tr("zoom_window");
        on_main(app, move |a| {
            fn walk(items: Vec<tauri::menu::MenuItemKind<tauri::Wry>>, want: &str) -> bool {
                items.into_iter().any(|i| {
                    i.as_predefined_menuitem()
                        .is_some_and(|p| p.text().is_ok_and(|t| t == want))
                        || i.as_submenu()
                            .is_some_and(|s| walk(s.items().unwrap_or_default(), want))
                })
            }
            a.menu()
                .is_some_and(|m| walk(m.items().unwrap_or_default(), &zoom))
        })
    };
    // No menu bar here: the strip's maximize button zooms (tabstrip.ts), and a second click puts
    // the window back.
    #[cfg(not(target_os = "macos"))]
    let menu_zoom = {
        let n = super::first(app);
        let click = "(() => { const b = document.querySelector('ct-tabstrip .caption .maximize'); b?.click(); return !!b })()";
        let maximized = |on: bool| {
            poll(|| {
                on_main(app, move |a| {
                    a.get_window(&crate::window::label(n))
                        .and_then(|w| w.is_maximized().ok())
                        == Some(on)
                })
            })
        };
        chrome_eval(app, click) == "true"
            && maximized(true)
            && chrome_eval(app, click) == "true"
            && maximized(false)
    };
    let pass = shape && room && drag && menu_zoom;
    report(
        json!({"check": "window", "pass": pass, "shape": shape, "centre": centre,
        "padding": padding, "drag": drag, "menu_zoom": menu_zoom}),
    );
    pass
}

fn favicon_files() -> usize {
    crate::core::dir()
        .and_then(|d| std::fs::read_dir(d.join("favicons")).ok())
        .map_or(0, |entries| entries.count())
}

/// Task 2 (P1): the page's icon reaches its tab; junk, a too-large file and a cross-origin icon
/// leave the letter; incognito icons never reach the disk cache (Review Focus 3, 4).
fn favicons_mode(app: &AppHandle, base: &str) -> bool {
    let a = reset(app);
    let w = super::first(app);
    let page =
        navigate(app, a, format!("{base}/icon-page.html")) && loaded(app, a, "/icon-page.html");
    let iconed =
        poll(|| tab(app, a).is_some_and(|t| t.favicon.starts_with("data:image/png;base64,")));
    let b = super::open(app, format!("{base}/junk-page.html"));
    let c = super::open(app, format!("{base}/big-page.html"));
    let d = super::open(app, format!("{base}/x-page.html"));
    let others = loaded(app, b, "/junk-page.html")
        && loaded(app, c, "/big-page.html")
        && loaded(app, d, "/x-page.html");
    std::thread::sleep(std::time::Duration::from_secs(4));
    let letters = [b, c, d]
        .iter()
        .all(|id| tab(app, *id).is_some_and(|t| t.favicon.is_empty()));
    let kept = crate::favicons::get("127.0.0.1").is_some_and(|f| f.starts_with("data:image/png"));
    let strip = chrome_eval(
        app,
        "document.querySelectorAll('ct-tabstrip img.favicon').length",
    ) == "1";
    // Incognito, on a host nobody visited: its tab gets the icon, the cache does not.
    let files = favicon_files();
    let local = base.replace("127.0.0.1", "localhost");
    let e = on_main(app, {
        let url = format!("{local}/icon-page.html");
        move |x| x.state::<Tabs>().open(x, w, &url, true)
    })
    .expect("incognito");
    let secret_icon = poll(|| tab(app, e).is_some_and(|t| t.favicon.starts_with("data:image/png")));
    let private = favicon_files() == files && crate::favicons::get("localhost").is_none();
    let pass = page && iconed && others && letters && kept && strip && secret_icon && private;
    report(
        json!({"check": "favicons", "pass": pass, "page": page, "iconed": iconed,
        "others": others, "letters": letters, "kept": kept, "strip": strip,
        "secret_icon": secret_icon, "private": private, "files": favicon_files()}),
    );
    pass
}

/// Task 3 (P1): a loading tab spins, a tab with sound shows the audio icon, many tabs go icon-only
/// and scroll with the active one in view, and hovering a tab shows its card.
fn tabstrip(app: &AppHandle, base: &str) -> bool {
    // The New tab button's distance from the last tab, and from the strip's far end.
    const ADD: &str = "(() => { const s = document.querySelector('ct-tabstrip'); const tabs = s.querySelectorAll('.tab'); const last = tabs[tabs.length - 1].getBoundingClientRect(); const add = s.querySelector('.new-tab').getBoundingClientRect(); const r = s.getBoundingClientRect(); return [Math.round(add.left - last.right), Math.round(r.right - add.right)]; })()";
    let add = |app: &AppHandle| {
        serde_json::from_str::<[i64; 2]>(&chrome_eval(app, ADD)).unwrap_or([-99, -99])
    };
    let a = reset(app);
    let w = super::first(app);
    // One tab: New tab sits right after it, not at the far end of the strip.
    let beside = poll(|| {
        let [gap, end] = add(app);
        (0..=8).contains(&gap) && end > 100
    });
    let seen = add(app);
    navigate(app, a, format!("{base}/slow.html"));
    let spins = poll(|| {
        chrome_eval(
            app,
            "!!document.querySelector('ct-tabstrip .tab.active .loading')",
        ) == "true"
    });
    let slow_done = loaded(app, a, "/slow.html");
    let audio = navigate(app, a, format!("{base}/audio.html")) && loaded(app, a, "/audio.html");
    tab_eval(app, a, "a.volume = 0.05; a.play().then(() => 1, () => 0)");
    let audible = poll(|| tab(app, a).is_some_and(|t| t.audible));
    let audio_icon =
        poll(|| chrome_eval(app, "!!document.querySelector('ct-tabstrip .tab .audio')") == "true");
    tab_eval(app, a, "a.pause(); 1");
    let quiet = poll(|| tab(app, a).is_some_and(|t| !t.audible));
    for _ in 0..30 {
        super::open(app, String::new());
    }
    let crowded = poll(|| {
        chrome_eval(
            app,
            "(() => { const s = document.querySelector('ct-tabstrip .tabs'); const t = s.querySelector('.tab.active').getBoundingClientRect(); const r = s.getBoundingClientRect(); return s.classList.contains('icon-only') && s.scrollWidth > s.clientWidth && t.left >= r.left - 1 && t.right <= r.right + 1 })()",
        ) == "true"
    });
    // A full strip: New tab stays in it, after the tabs.
    let kept = poll(|| {
        let [gap, end] = add(app);
        gap >= 0 && end >= 0
    });
    chrome_eval(
        app,
        "document.querySelector('ct-tabstrip .tab').dispatchEvent(new PointerEvent('pointerenter')); 1",
    );
    let card = poll(|| crate::overlay::shown(w).as_deref() == Some("hover"))
        && poll(|| {
            super::overlay_eval(
                app,
                w,
                "document.querySelector('.hover-title')?.textContent ?? ''",
            ) != "\"\""
        });
    chrome_eval(
        app,
        "document.querySelector('ct-tabstrip .tab').dispatchEvent(new PointerEvent('pointerleave')); 1",
    );
    let gone = poll(|| crate::overlay::shown(w).is_none());
    let pass = beside
        && spins
        && slow_done
        && audio
        && audible
        && audio_icon
        && quiet
        && crowded
        && kept
        && card
        && gone;
    report(
        json!({"check": "tabstrip", "pass": pass, "spins": spins, "slow_done": slow_done,
        "audio": audio, "audible": audible, "audio_icon": audio_icon, "quiet": quiet,
        "crowded": crowded, "card": card, "gone": gone, "beside": beside, "kept": kept,
        "add": seen}),
    );
    pass
}

/// Task 4 (P1): a blank tab shows the new tab page — the chrome fills the window, the sites visited
/// most are tiles that open in that tab, the week card shows, and typing moves to the omnibox.
fn newtab(app: &AppHandle, base: &str) -> bool {
    let a = reset(app);
    let w = super::first(app);
    let visited = navigate(app, a, format!("{base}/page.html"))
        && loaded(app, a, "/page.html")
        && navigate(app, a, format!("{base}/find.html"))
        && loaded(app, a, "/find.html");
    let b = super::open(app, String::new());
    let tiles = |app: &AppHandle| {
        chrome_eval(
            app,
            "document.querySelectorAll('ct-screen .ntp-tile').length",
        )
    };
    let drawn = poll(|| tiles(app).parse::<u32>().unwrap_or(0) >= 1)
        && chrome_eval(
            app,
            "!!document.querySelector('ct-screen .ntp-capsule') && !!document.querySelector('ct-screen .ntp-week')",
        ) == "true";
    let full = on_main(app, move |x| {
        let win = x.get_window(&crate::window::label(w)).expect("window");
        let chrome = x.get_webview(&crate::window::chrome(w)).expect("chrome");
        let scale = win.scale_factor().unwrap_or(1.0);
        let wh = win
            .inner_size()
            .map(|s| s.to_logical::<f64>(scale).height)
            .unwrap_or(0.0);
        let ch = chrome
            .size()
            .map(|s| s.to_logical::<f64>(scale).height)
            .unwrap_or(0.0);
        (wh - ch).abs() < 1.0
    });
    // The tile's address (history may hold a port of an earlier e2e process): the tab goes there.
    let tile_url = chrome_eval(
        app,
        "document.querySelector('ct-screen .ntp-tile')?.title ?? ''",
    );
    let tile_url = serde_json::from_str::<String>(&tile_url).unwrap_or_default();
    chrome_eval(
        app,
        "document.querySelector('ct-screen .ntp-tile').click(); 1",
    );
    let opened = !tile_url.is_empty() && poll(|| tab(app, b).is_some_and(|t| t.url == tile_url));
    let c = super::open(app, String::new());
    let _ = c;
    poll(|| chrome_eval(app, "!!document.querySelector('ct-screen .ntp-field')") == "true");
    chrome_eval(
        app,
        "(() => { const f = document.querySelector('ct-screen .ntp-field'); f.value = 'abc'; f.dispatchEvent(new Event('input')); return 1 })()",
    );
    let moved = poll(|| {
        chrome_eval(app, "document.querySelector('ct-toolbar .address').value") == "\"abc\""
    });
    let pass = visited && drawn && full && opened && moved;
    report(
        json!({"check": "newtab", "pass": pass, "visited": visited, "drawn": drawn,
        "tiles": tiles(app), "full": full, "opened": opened, "moved": moved,
        "b": tab(app, b).map(|t| (t.url, t.loading))}),
    );
    pass
}

fn type_in_omnibox(app: &AppHandle, text: &str) {
    chrome_eval(
        app,
        format!(
            "(() => {{ const f = document.querySelector('ct-toolbar .address'); f.focus(); f.value = {text:?}; f.dispatchEvent(new Event('input')); return 1 }})()"
        ),
    );
}

fn key_in_omnibox(app: &AppHandle, key: &str) {
    chrome_eval(
        app,
        format!(
            "document.querySelector('ct-toolbar .address').dispatchEvent(new KeyboardEvent('keydown', {{ key: {key:?}, bubbles: true }})); 1"
        ),
    );
}

fn suggest_rows(app: &AppHandle, w: u32) -> String {
    let v = super::overlay_eval(
        app,
        w,
        "JSON.stringify([...document.querySelectorAll('.suggest-row, .suggest-header')].map(r => r.textContent))",
    );
    serde_json::from_str::<String>(&v).unwrap_or(v)
}

fn set_bool(field: &str, on: bool) -> bool {
    ct_core::api::settings::get_settings()
        .and_then(|s| {
            let mut v = serde_json::to_value(&s).unwrap_or_default();
            v[field] = json!(on);
            let s = serde_json::from_value(v).unwrap_or(s);
            ct_core::api::settings::save_settings(s)
        })
        .is_ok()
}

/// Task 6 (P1): trending in an empty field, local and remote rows while typing, arrows and Enter,
/// no lost characters, nothing on the network for incognito or with the switch off (Review Focus 2, 3).
fn suggest_mode(app: &AppHandle, base: &str, log: &fixture::Log) -> bool {
    let a = reset(app);
    let w = super::first(app);
    let visited = navigate(app, a, format!("{base}/page.html")) && loaded(app, a, "/page.html");
    let b = super::open(app, String::new());
    super::focus_address(app);
    let trending = poll(|| {
        crate::overlay::shown(w).as_deref() == Some("suggest")
            && suggest_rows(app, w).contains("trend a")
    });
    type_in_omnibox(app, "127");
    let rows_shown = poll(|| {
        let r = suggest_rows(app, w);
        r.contains("127.0.0.1") && r.contains("alpha one")
    });
    let remote_asked = super::seen(log, "/ac/") > 0;
    key_in_omnibox(app, "ArrowDown");
    key_in_omnibox(app, "Enter");
    // The first local row (history may hold another port of the fixture from an earlier process).
    let picked = poll(|| tab(app, b).is_some_and(|t| t.url.starts_with("http://127.0.0.1:")));
    // 20 fast inputs: the field keeps exactly what was typed.
    let c = super::open(app, String::new());
    let _ = c;
    let word = "qwertyuiopasdfghjklz";
    for i in 1..=word.len() {
        type_in_omnibox(app, &word[..i]);
    }
    std::thread::sleep(std::time::Duration::from_millis(600));
    let kept = chrome_eval(app, "document.querySelector('ct-toolbar .address').value")
        == format!("{word:?}");
    // Incognito: nothing reaches the network.
    let asked = super::seen(log, "/ac/");
    let trends = super::seen(log, "/api/trending");
    on_main(app, move |x| x.state::<Tabs>().open(x, w, "", true)).expect("incognito");
    type_in_omnibox(app, "alp");
    std::thread::sleep(std::time::Duration::from_millis(1500));
    let private = super::seen(log, "/ac/") == asked && super::seen(log, "/api/trending") == trends;
    // Search suggestions off: none either.
    let off = set_bool("suggestions", false);
    super::open(app, String::new());
    type_in_omnibox(app, "alp");
    std::thread::sleep(std::time::Duration::from_millis(1500));
    let silent = super::seen(log, "/ac/") == asked;
    let restored = set_bool("suggestions", true);
    let pass = visited
        && trending
        && rows_shown
        && remote_asked
        && picked
        && kept
        && private
        && off
        && silent
        && restored;
    report(
        json!({"check": "suggest", "pass": pass, "visited": visited, "trending": trending,
        "rows": rows_shown, "remote_asked": remote_asked, "picked": picked, "kept": kept,
        "private": private, "silent": silent, "restored": restored, "last_rows": suggest_rows(app, w)}),
    );
    pass
}

fn chrome_bool(app: &AppHandle, js: &str) -> bool {
    chrome_eval(app, js) == "true"
}

/// Task 7 (P1): the star saves the page and then opens the edit sheet, whose Delete removes it;
/// the zoom icon resets the tab; the shield shows the count; Downloads shows after a download.
fn toolbar_mode(app: &AppHandle, base: &str) -> bool {
    let a = reset(app);
    let w = super::first(app);
    let url = format!("{base}/page.html");
    let page = navigate(app, a, url.clone()) && loaded(app, a, "/page.html");
    let _ = ct_core::api::bookmarks::find_bookmark(url.clone())
        .map(|b| b.map(|b| ct_core::api::bookmarks::delete_bookmark(b.id)));
    on_main(app, move |x| x.state::<Tabs>().activate(x, a));
    let empty_star = poll(|| {
        chrome_bool(
            app,
            "(() => { const s = document.querySelector('ct-toolbar form .omni-icon.star:not([hidden])'); return !!s && !s.classList.contains('on') })()",
        )
    });
    chrome_eval(
        app,
        "document.querySelector('ct-toolbar form .omni-icon.star').click(); 1",
    );
    let saved = poll(|| ct_core::api::bookmarks::is_bookmarked(url.clone()))
        && poll(|| {
            chrome_bool(
                app,
                "document.querySelector('ct-toolbar form .omni-icon.star').classList.contains('on')",
            )
        });
    chrome_eval(
        app,
        "document.querySelector('ct-toolbar form .omni-icon.star').click(); 1",
    );
    let sheet = poll(|| crate::overlay::shown(w).as_deref() == Some("bookmark"))
        && poll(|| super::overlay_eval(app, w, "!!document.querySelector('.sheet')") == "true");
    super::overlay_eval(
        app,
        w,
        "document.querySelector('.sheet-button:not(.primary)').click(); 1",
    );
    let removed = poll(|| !ct_core::api::bookmarks::is_bookmarked(url.clone()));
    menu(app, "zoom-in");
    let zoom_icon = poll(|| {
        chrome_bool(
            app,
            "!document.querySelector('ct-toolbar form .omni-icon').hidden",
        )
    });
    chrome_eval(
        app,
        "document.querySelector('ct-toolbar form .omni-icon').click(); 1",
    );
    let reset_zoom = poll(|| tab(app, a).is_some_and(|t| t.zoom == 0))
        && poll(|| {
            chrome_bool(
                app,
                "document.querySelector('ct-toolbar form .omni-icon').hidden",
            )
        });
    let badge = poll(|| {
        chrome_eval(
            app,
            "document.querySelector('ct-toolbar .shield-button .badge')?.textContent ?? ''",
        ) == "\"1\""
    });
    let ask = ct_core::api::settings::get_settings()
        .map(|s| s.download_ask)
        .unwrap_or(true);
    set_bool("download_ask", false);
    let hidden_before = chrome_bool(
        app,
        "document.querySelector('ct-toolbar .downloads-button').hidden",
    );
    // A file of its own name: the download modes count on file.bin being new.
    let d = navigate(app, a, format!("{base}/download-toolbar.html"))
        && loaded(app, a, "/download-toolbar.html");
    tab_eval(app, a, "document.getElementById('file').click(); 1");
    let downloads = poll(|| {
        chrome_bool(
            app,
            "!document.querySelector('ct-toolbar .downloads-button').hidden",
        )
    });
    set_bool("download_ask", ask);
    let pass = page
        && empty_star
        && saved
        && sheet
        && removed
        && zoom_icon
        && reset_zoom
        && badge
        && hidden_before
        && d
        && downloads;
    report(
        json!({"check": "toolbar", "pass": pass, "page": page, "empty_star": empty_star,
        "saved": saved, "sheet": sheet, "removed": removed, "zoom_icon": zoom_icon,
        "reset_zoom": reset_zoom, "badge": badge, "hidden_before": hidden_before, "downloads": downloads}),
    );
    pass
}

/// Task 8 (P1): the site panel says an http page is not secure (no certificate block), counts the
/// site's cookies and deletes them after asking, flips the per-site switch with Reload page on
/// offer, and Escape closes it.
fn sitepanel(app: &AppHandle, base: &str) -> bool {
    let a = reset(app);
    let w = super::first(app);
    let page = navigate(app, a, format!("{base}/set-cookie")) && loaded(app, a, "/set-cookie");
    std::thread::sleep(std::time::Duration::from_millis(500));
    chrome_eval(
        app,
        "document.querySelector('ct-toolbar .shield-button').click(); 1",
    );
    let shown = poll(|| crate::overlay::shown(w).as_deref() == Some("site"));
    let text = |app: &AppHandle| {
        let v = super::overlay_eval(
            app,
            w,
            "document.querySelector('.site-panel')?.innerText ?? ''",
        );
        serde_json::from_str::<String>(&v).unwrap_or(v)
    };
    let insecure = poll(|| text(app).contains(&crate::i18n::tr("connection_is_not_secure")))
        && super::overlay_eval(app, w, "!document.querySelector('.site-cert')") == "true";
    let counted = poll(|| {
        super::overlay_eval(
            app,
            w,
            "[...document.querySelectorAll('.site-row .site-value')].map(e => e.textContent).join()",
        ) == "\"1\""
    });
    super::overlay_eval(app, w, "document.querySelector('.site-switch').click(); 1");
    let switched = poll(|| tab(app, a).is_some_and(|t| !t.site_enabled))
        && poll(|| {
            super::overlay_eval(app, w, "[...document.querySelectorAll('.sheet-button')].some(b => !b.hidden && b.textContent === " .to_string() + &format!("{:?}", crate::i18n::tr("reload_page")) + ")") == "true"
        });
    super::overlay_eval(
        app,
        w,
        "document.querySelector('.site-row .icon-button').click(); 1",
    );
    super::overlay_eval(
        app,
        w,
        "document.querySelector('.site-confirm .sheet-button.primary').click(); 1",
    );
    let deleted = poll(|| {
        super::overlay_eval(
            app,
            w,
            "[...document.querySelectorAll('.site-row .site-value')].map(e => e.textContent).join()",
        ) == "\"0\""
    });
    super::overlay_eval(
        app,
        w,
        "document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' })); 1",
    );
    let closed = poll(|| crate::overlay::shown(w).is_none());
    // Delete again, with the page having read its cookie: its scripts no longer see it.
    let cookie =
        || serde_json::from_str::<String>(&tab_eval(app, a, "document.cookie")).unwrap_or_default();
    let again = navigate(app, a, format!("{base}/set-cookie"))
        && loaded(app, a, "/set-cookie")
        && navigate(app, a, format!("{base}/echo-cookie"))
        && loaded(app, a, "/echo-cookie")
        && poll(|| cookie().contains("ct=1"));
    let gone = tauri::async_runtime::block_on(crate::commands::site_cookies_delete(app.clone(), a))
        .unwrap_or(0);
    let forgot = again && gone == 1 && poll(|| !cookie().contains("ct="));
    let _ = ct_core::api::adblock::set_site_enabled(format!("{base}/"), true);
    let pass = page && shown && insecure && counted && switched && deleted && closed && forgot;
    report(
        json!({"check": "sitepanel", "pass": pass, "page": page, "shown": shown,
        "insecure": insecure, "counted": counted, "switched": switched, "deleted": deleted,
        "closed": closed, "again": again, "gone": gone, "forgot": forgot, "cookie": cookie(),
        "text": text(app)}),
    );
    pass
}

/// Task 9 (P1): the Downloads button opens the downloads panel; a running download's size grows
/// in it, a finished one offers Open and Show, and Show all opens the Downloads screen and closes
/// the panel.
fn dlpanel(app: &AppHandle, base: &str) -> bool {
    let a = reset(app);
    let w = super::first(app);
    let ask = ct_core::api::settings::get_settings()
        .map(|s| s.download_ask)
        .unwrap_or(true);
    set_bool("download_ask", false);
    let page = navigate(app, a, format!("{base}/download-slow.html"))
        && loaded(app, a, "/download-slow.html");
    tab_eval(app, a, "document.getElementById('file').click(); 1");
    let button = poll(|| {
        chrome_bool(
            app,
            "!document.querySelector('ct-toolbar .downloads-button').hidden",
        )
    });
    chrome_eval(
        app,
        "document.querySelector('ct-toolbar .downloads-button').click(); 1",
    );
    let shown = poll(|| crate::overlay::shown(w).as_deref() == Some("downloads"));
    let first = |js: &str| {
        super::overlay_eval(
            app,
            w,
            format!(
                "(() => {{ const r = document.querySelector('.dl-row'); return r ? {js} : null }})()"
            ),
        )
    };
    let named = poll(|| first("r.querySelector('.dl-name').textContent") == "\"slow-check.bin\"");
    // The status text while the row has no Open button yet: it changes as the file grows.
    let mut texts = std::collections::BTreeSet::new();
    let done = super::poll_for(std::time::Duration::from_secs(12), || {
        if first("r.querySelectorAll('button').length") == "2" {
            return true;
        }
        texts.insert(first("r.querySelector('.dl-status').textContent"));
        false
    });
    let grew = texts.len() >= 2;
    super::overlay_eval(
        app,
        w,
        "document.querySelector('.dl-panel .sheet-button').click(); 1",
    );
    let closed = poll(|| crate::overlay::shown(w).is_none());
    let screen = poll(|| {
        snapshot(app)
            .tabs
            .iter()
            .any(|t| t.url == "ctbrowser://downloads")
    });
    set_bool("download_ask", ask);
    let pass = page && button && shown && named && grew && done && closed && screen;
    report(
        json!({"check": "dlpanel", "pass": pass, "page": page, "button": button,
        "shown": shown, "named": named, "grew": grew, "texts": texts.len(), "done": done,
        "closed": closed, "screen": screen}),
    );
    pass
}

/// Logical y of tab `id`'s page webview and the chrome's height in window `w` (P1 Task 10).
fn page_top(app: &AppHandle, w: u32, id: u32) -> (f64, f64) {
    on_main(app, move |a| {
        let scale = a
            .get_window(&crate::window::label(w))
            .and_then(|x| x.scale_factor().ok())
            .unwrap_or(1.0);
        let y = a
            .get_webview(&crate::tabs::label(id))
            .and_then(|v| v.position().ok())
            .map_or(-1.0, |p| f64::from(p.y) / scale);
        let chrome = a
            .get_webview(&crate::window::chrome(w))
            .and_then(|v| v.size().ok())
            .map_or(-1.0, |s| f64::from(s.height) / scale);
        (y, chrome)
    })
}

/// Task 10 (P1): with two bookmarks the new tab page shows the bookmarks bar with both; on a page
/// it is hidden and the page starts at 88; View › Show bookmarks bar (⌘⇧B) shows it and moves the
/// page to 116 (the chrome grows to 116); a bar item loads in the tab; turned off, the page is back
/// at 88. The mode puts the setting and the bookmarks back.
fn bookmarksbar(app: &AppHandle, base: &str) -> bool {
    use ct_core::api::bookmarks as bm;
    let a = reset(app);
    let w = super::first(app);
    let was = ct_core::api::settings::get_settings().is_ok_and(|s| s.bookmarks_bar);
    let apply = || on_main(app, crate::settings_applied);
    set_bool("bookmarks_bar", false);
    apply();
    let urls = [
        format!("{base}/page.html"),
        format!("{base}/icon-page.html"),
    ];
    for u in &urls {
        if let Ok(Some(b)) = bm::find_bookmark(u.clone()) {
            let _ = bm::delete_bookmark(b.id);
        }
    }
    let added = bm::add_bookmark(None, urls[0].clone(), "Bar one".into()).is_ok()
        && bm::add_bookmark(None, urls[1].clone(), "Bar two".into()).is_ok();
    crate::commands::bookmarks_changed(app);
    let titles = "[...document.querySelectorAll('ct-bookmarksbar .bm-item .bm-title')].map((e) => e.textContent).join('|')";
    let on_newtab = poll(|| {
        let t = chrome_eval(app, titles);
        !chrome_bool(app, "document.querySelector('ct-bookmarksbar').hidden")
            && t.contains("Bar one")
            && t.contains("Bar two")
    });
    let page = navigate(app, a, urls[0].clone()) && loaded(app, a, "/page.html");
    let hidden = poll(|| chrome_bool(app, "document.querySelector('ct-bookmarksbar').hidden"));
    let at_88 = poll(|| page_top(app, w, a) == (88.0, 88.0));
    menu(app, "bookmarks-bar");
    let saved = poll(|| ct_core::api::settings::get_settings().is_ok_and(|s| s.bookmarks_bar));
    let shown = poll(|| !chrome_bool(app, "document.querySelector('ct-bookmarksbar').hidden"));
    let at_116 = poll(|| page_top(app, w, a) == (116.0, 116.0));
    chrome_eval(
        app,
        "[...document.querySelectorAll('ct-bookmarksbar .bm-item')].find((b) => b.querySelector('.bm-title')?.textContent === 'Bar two')?.click(); 1",
    );
    let clicked = loaded(app, a, "/icon-page.html");
    // Drag "Bar two" before "Bar one": the core keeps the new order.
    let order = |first: &str, second: &str| {
        let all = bm::list_children(None).unwrap_or_default();
        let at = |t: &str| all.iter().position(|n| n.title == t);
        matches!((at(first), at(second)), (Some(x), Some(y)) if x < y)
    };
    chrome_eval(
        app,
        "(() => { const items = [...document.querySelectorAll('ct-bookmarksbar .bm-item')]; \
         const find = (t) => items.find((b) => b.querySelector('.bm-title')?.textContent === t); \
         const a = find('Bar two'), b = find('Bar one'); if (!a || !b) return false; \
         const dt = new DataTransfer(); const r = b.getBoundingClientRect(); \
         a.dispatchEvent(new DragEvent('dragstart', { bubbles: true, dataTransfer: dt })); \
         const at = { bubbles: true, cancelable: true, dataTransfer: dt, clientX: r.left + 1, clientY: r.top + 4 }; \
         b.dispatchEvent(new DragEvent('dragover', at)); b.dispatchEvent(new DragEvent('drop', at)); \
         a.dispatchEvent(new DragEvent('dragend', { bubbles: true, dataTransfer: dt })); return true })()",
    );
    // The bar draws the new order too (its right-click menu works from what it shows).
    let dragged = poll(|| order("Bar two", "Bar one"))
        && poll(|| chrome_eval(app, titles).contains("Bar two|Bar one"));
    // The right-click menu: Delete with Undo puts it back in its place; Edit renames.
    if let Some(two) = bm::find_bookmark(urls[1].clone()).ok().flatten() {
        crate::menu::bar_context_action(app, w, two.id, "delete");
    }
    let deleted = poll(|| !bm::is_bookmarked(urls[1].clone()))
        && poll(|| {
            !chrome_bool(
                app,
                "document.querySelector('ct-toolbar .note-action').hidden",
            )
        });
    chrome_eval(
        app,
        "document.querySelector('ct-toolbar .note-action').click(); 1",
    );
    let undone =
        poll(|| bm::is_bookmarked(urls[1].clone())) && poll(|| order("Bar two", "Bar one"));
    if let Some(one) = bm::find_bookmark(urls[0].clone()).ok().flatten() {
        crate::menu::bar_context_action(app, w, one.id, "edit");
    }
    let sheet = poll(|| crate::overlay::shown(w).as_deref() == Some("bookmark"))
        && poll(|| {
            super::overlay_eval(app, w, "!!document.querySelector('.sheet .sheet-field')") == "true"
        });
    super::overlay_eval(
        app,
        w,
        "(() => { const f = document.querySelector('.sheet .sheet-field'); f.value = 'Bar uno'; \
         document.querySelector('.sheet').requestSubmit(); return 1 })()",
    );
    let renamed = poll(|| {
        bm::find_bookmark(urls[0].clone())
            .ok()
            .flatten()
            .is_some_and(|b| b.title == "Bar uno")
    }) && poll(|| chrome_eval(app, titles).contains("Bar uno"));
    menu(app, "bookmarks-bar");
    let off = poll(|| ct_core::api::settings::get_settings().is_ok_and(|s| !s.bookmarks_bar))
        && poll(|| page_top(app, w, a) == (88.0, 88.0))
        && poll(|| chrome_bool(app, "document.querySelector('ct-bookmarksbar').hidden"));
    set_bool("bookmarks_bar", was);
    apply();
    for u in &urls {
        if let Ok(Some(b)) = bm::find_bookmark(u.clone()) {
            let _ = bm::delete_bookmark(b.id);
        }
    }
    crate::commands::bookmarks_changed(app);
    let pass = added
        && on_newtab
        && page
        && hidden
        && at_88
        && saved
        && shown
        && at_116
        && clicked
        && dragged
        && deleted
        && undone
        && sheet
        && renamed
        && off;
    report(
        json!({"check": "bookmarksbar", "pass": pass, "added": added, "on_newtab": on_newtab,
        "page": page, "hidden": hidden, "at_88": at_88, "saved": saved, "shown": shown,
        "at_116": at_116, "top": page_top(app, w, a), "clicked": clicked, "dragged": dragged,
        "deleted": deleted, "undone": undone, "sheet": sheet, "renamed": renamed, "off": off}),
    );
    pass
}

/// P3 Task 3: Site settings. The switch for all sites saves; a site set to block JavaScript on
/// its screen reloads that site's tabs, and no other, when the screen is left; Changed sites
/// lists it; Reset site puts it back; the site panel's button opens the page's site.
fn sitesettings(app: &AppHandle, base: &str, log: &fixture::Log) -> bool {
    use crate::i18n::{tr, tr_args};
    use ct_core::api::{settings, sites};
    use ct_core::domain::model::{PermissionState as State, SitePermission as Permission};
    const HOME: &str = "ctbrowser://site-settings";
    let a = reset(app);
    let w = super::first(app);
    let other = base.replace("127.0.0.1", "localhost");
    let here = format!("{base}/policy.html");
    let title = |id: u32| {
        serde_json::from_str::<String>(&tab_eval(app, id, "document.title")).unwrap_or_default()
    };
    let click_row = |name: String| {
        chrome_eval(
            app,
            format!(
                "(() => {{ const r = [...document.querySelectorAll('ct-screen .row')].find(r => r.querySelector('.row-title')?.textContent === {name:?}); r?.click(); return !!r; }})()"
            ),
        ) == "true"
    };
    let click_in_sheet = |selector: &str, text: String| {
        chrome_eval(
            app,
            format!(
                "(() => {{ const b = [...document.querySelectorAll('dialog.sheet {selector}')].find(b => b.textContent === {text:?}); b?.click(); return !!b; }})()"
            ),
        ) == "true"
    };
    // Site settings choices are the system's dropdowns (screens redesign, Task 4).
    let set_select = |name: String, value: &str| super::set_select(app, &name, value);
    let select_value = |name: String| super::select_value(app, &name);
    let screen = || super::screen_text(app);
    let script_on = || settings::get_settings().is_ok_and(|s| s.javascript);
    let open_screen = |url: &'static str| {
        on_main(app, move |x| x.state::<Tabs>().open_screen(x, w, url)).unwrap_or(0)
    };

    // Two tabs on this site and one on the other, each running its script.
    let b = super::open(app, format!("{here}?2"));
    let c = super::open(app, format!("{other}/policy.html?3"));
    let pages = navigate(app, a, format!("{here}?1"))
        && loaded(app, a, "?1")
        && loaded(app, b, "?2")
        && loaded(app, c, "?3")
        && poll(|| title(a) == "js" && title(b) == "js" && title(c) == "js");

    // All sites: the JavaScript switch saves the setting, and back.
    let s = open_screen(HOME);
    let drawn = poll(|| screen().contains(&tr("all_sites")));
    let switched = script_on()
        && click_row(tr("javascript"))
        && poll(|| !script_on())
        && click_row(tr("javascript"))
        && poll(script_on);
    // Images for all sites: the select saves, and back.
    let images_before = settings::get_settings()
        .map(|s| s.images)
        .unwrap_or_default();
    let images = poll(|| set_select(tr("images"), "never"))
        && poll(|| settings::get_settings().is_ok_and(|s| s.images == "never"))
        && poll(|| select_value(tr("images")) == "never")
        && poll(|| set_select(tr("images"), &images_before))
        && poll(|| settings::get_settings().is_ok_and(|s| s.images == images_before));

    // The site's screen: JavaScript blocked. Nothing reloads while the screen shows.
    let count = |q: &str| super::seen(log, q);
    let before = (
        count("policy.html?1"),
        count("policy.html?2"),
        count("policy.html?3"),
    );
    let on_site = navigate(app, s, format!("{HOME}/127.0.0.1"))
        && poll(|| screen().contains(&tr("permissions")));
    let no_location = !cfg!(target_os = "macos") || !screen().contains(&tr("location"));
    let set = poll(|| set_select(tr("javascript"), "Block"))
        && poll(|| sites::site_permission(here.clone(), Permission::Javascript) == State::Block)
        && poll(|| select_value(tr("javascript")) == "Block");
    let agent_is = |want: &str| {
        sites::get_site_settings("127.0.0.1".into()).is_ok_and(|s| s.user_agent == want)
    };
    let agent = poll(|| set_select(tr("user_agent"), "iphone"))
        && poll(|| agent_is("iphone"))
        && poll(|| select_value(tr("user_agent")) == "iphone")
        && poll(|| set_select(tr("user_agent"), ""))
        && poll(|| agent_is(""));
    std::thread::sleep(std::time::Duration::from_millis(500));
    let waits = before
        == (
            count("policy.html?1"),
            count("policy.html?2"),
            count("policy.html?3"),
        );

    // Leaving it: this site's two tabs load again without script, the other site's is left.
    chrome_eval(
        app,
        "document.querySelector('ct-screen .screen-top .icon-button').click(); 1",
    );
    let once = || count("policy.html?1") == before.0 + 1 && count("policy.html?2") == before.1 + 1;
    // Each page is asked for once: a load the engine drops and starts again must not ask twice.
    let reloaded = poll(once) && poll(|| title(a) == "Policy" && title(b) == "Policy") && {
        std::thread::sleep(std::time::Duration::from_secs(2));
        once()
    };
    let other_left = count("policy.html?3") == before.2 && title(c) == "js";
    // A page without script shows what it has for that (<noscript>).
    let noscript =
        poll(|| tab_eval(app, a, "document.body.innerText.includes('no script')") == "true");
    let listed = poll(|| {
        let text = screen();
        text.contains("127.0.0.1") && text.contains(&tr_args("x_blocked", &[&tr("javascript")]))
    });

    // Reset site: the row is gone and the tabs run script again.
    let reset_site = click_row("127.0.0.1".into())
        && poll(|| screen().contains(&tr("reset_site")))
        && click_row(tr("reset_site"))
        && poll(|| click_in_sheet(".sheet-button.primary", tr("reset")))
        && poll(|| sites::list_site_settings().is_ok_and(|l| l.is_empty()))
        && poll(|| screen().contains(&tr("sites_you_change_show_here")))
        && poll(|| title(a) == "js" && title(b) == "js");

    // The site panel's Site settings opens the page's site.
    on_main(app, move |x| x.state::<Tabs>().activate(x, a));
    std::thread::sleep(std::time::Duration::from_millis(300));
    chrome_eval(
        app,
        "document.querySelector('ct-toolbar .shield-button').click(); 1",
    );
    let shown = poll(|| crate::overlay::shown(w).as_deref() == Some("site"))
        && poll(|| {
            super::overlay_eval(app, w, "!!document.querySelector('.site-panel .site-link')")
                == "true"
        });
    // The panel's rectangle holds the new row: nothing is cut off or scrolls.
    let fits = super::overlay_eval(
        app,
        w,
        "(() => { const p = document.querySelector('.site-panel').getBoundingClientRect(); return p.bottom <= innerHeight && p.right <= innerWidth && document.documentElement.scrollWidth <= innerWidth; })()",
    ) == "true";
    let panel = shown
        && fits
        && poll(|| {
            super::overlay_eval(
                app,
                w,
                format!(
                    "(() => {{ const b = [...document.querySelectorAll('.site-panel .site-link')].find(b => b.textContent === {:?}); b?.click(); return !!b; }})()",
                    tr("site_settings")
                ),
            ) == "true"
        })
        && poll(|| url_of(app, s) == format!("{HOME}/127.0.0.1"))
        && poll(|| super::snapshot_in(app, w).active == Some(s))
        && poll(|| crate::overlay::shown(w).is_none())
        && poll(|| screen().contains(&tr("block_ads_on_this_site")));

    let _ = sites::reset_site_settings(here.clone());
    let pass = pages
        && drawn
        && switched
        && images
        && on_site
        && no_location
        && set
        && agent
        && waits
        && reloaded
        && noscript
        && other_left
        && listed
        && reset_site
        && panel;
    report(json!({
        "check": "sitesettings", "pass": pass, "pages": pages, "drawn": drawn,
        "switched": switched, "images": images, "on_site": on_site, "no_location": no_location,
        "set": set, "agent": agent,
        "waits": waits, "reloaded": reloaded, "noscript": noscript, "other_left": other_left, "listed": listed,
        "reset_site": reset_site, "panel": panel, "fits": fits, "screen": screen(),
    }));
    pass
}

/// P3 Task 8: Safe Browsing. macOS: the page webview's fraudulent-site warning is on and the
/// engine set it itself (its record), not only WebKit's default. Windows: SmartScreen, set the same
/// way; Linux has none (the Settings note).
fn safebrowsing(app: &AppHandle, base: &str) -> bool {
    let a = reset(app);
    let url = format!("{base}/page.html");
    let page = on_main(app, move |x| x.state::<Tabs>().navigate(x, a, &url)).is_ok()
        && poll(|| {
            on_main(app, move |x| x.state::<Tabs>().tab(a))
                .is_some_and(|t| t.url.ends_with("/page.html") && !t.loading)
        });
    let warning = fraud_warning(app, a);
    // WebKitGTK has none (Settings says so there): no record on Linux.
    let set = super::recorded("safebrowsing").contains(&a.to_string()) != cfg!(target_os = "linux");
    let pass = page && warning && set;
    report(
        json!({"check": "safebrowsing", "pass": pass, "page": page, "warning": warning, "set": set}),
    );
    pass
}

/// Whether tab `id`'s webview warns of fraudulent sites (macOS).
#[cfg(target_os = "macos")]
fn fraud_warning(app: &AppHandle, id: u32) -> bool {
    let (tx, rx) = std::sync::mpsc::channel();
    on_main(app, move |a| {
        if let Some(view) = a.get_webview(&format!("tab-{id}")) {
            let _ = view.with_webview(move |p| unsafe {
                let web_view: &objc2_web_kit::WKWebView = &*p.inner().cast();
                let _ = tx.send(
                    web_view
                        .configuration()
                        .preferences()
                        .isFraudulentWebsiteWarningEnabled(),
                );
            });
        }
    });
    rx.recv_timeout(std::time::Duration::from_secs(5))
        .unwrap_or(false)
}

/// Windows and Linux: the engine's record is the check.
#[cfg(not(target_os = "macos"))]
fn fraud_warning(_app: &AppHandle, _id: u32) -> bool {
    true
}

/// The desktop shell around the screens (docs/superpowers/plans/2026-12-12-desktop-screens-redesign.md,
/// Task 1): each address marks its sidebar item; at the window's minimum width no screen scrolls
/// sideways and the sidebar is a drawer that Escape closes; at 1280 px the sidebar shows.
fn shell_mode(app: &AppHandle, base: &str) -> bool {
    let tr = crate::i18n::tr;
    let blank = reset(app);
    let n = snapshot(app).window;
    let privacy = format!("ctbrowser://privacy/{base}/page.html");
    let places: Vec<(String, Option<String>)> = [
        ("ctbrowser://settings", Some("ad_blocking")),
        ("ctbrowser://settings/search", Some("search")),
        ("ctbrowser://settings/privacy", Some("privacy_and_security")),
        ("ctbrowser://settings/tabs", Some("tabs_and_browsing")),
        ("ctbrowser://settings/downloads", Some("downloads")),
        ("ctbrowser://settings/accessibility", Some("accessibility")),
        ("ctbrowser://settings/backup", Some("backup_and_restore")),
        ("ctbrowser://settings/nope", Some("ad_blocking")),
        ("ctbrowser://adblock", Some("ad_blocking")),
        ("ctbrowser://adblock/lists", Some("ad_blocking")),
        ("ctbrowser://adblock/my-filters", Some("ad_blocking")),
        ("ctbrowser://site-settings", Some("privacy_and_security")),
        (
            "ctbrowser://site-settings/127.0.0.1",
            Some("privacy_and_security"),
        ),
        ("ctbrowser://about", Some("about_ctbrowser")),
        ("ctbrowser://about/licences", Some("about_ctbrowser")),
        ("ctbrowser://history", Some("history")),
        ("ctbrowser://history/clear", Some("clear_browsing_data")),
        ("ctbrowser://recent", Some("recent_tabs")),
        ("ctbrowser://bookmarks", Some("bookmarks")),
        ("ctbrowser://downloads", None),
        (privacy.as_str(), None),
    ]
    .into_iter()
    .map(|(u, k)| (u.to_string(), k.map(tr)))
    .collect();
    let go = |app: &AppHandle, url: &str| {
        let url = url.to_string();
        let _ = on_main(app, move |a| a.state::<Tabs>().navigate(a, blank, &url));
    };
    let text = |v: String| serde_json::from_str::<String>(&v).unwrap_or(v);
    // The current sidebar item's label, "no-sidebar" for a shell without one, "" while drawing.
    let current = |app: &AppHandle| {
        text(chrome_eval(
            app,
            "(() => { const s = document.querySelector('ct-screen:not([hidden]) .shell'); if (!s) return ''; if (!s.querySelector('.shell-sidebar')) return 'no-sidebar'; return s.querySelector('.shell-item[aria-current=page] .shell-item-label')?.textContent ?? '' })()",
        ))
    };
    let mut wrong = Vec::new();
    for (url, want) in &places {
        go(app, url);
        let want = want.clone().unwrap_or_else(|| "no-sidebar".into());
        if !poll(|| url_of(app, blank) == *url && current(app) == want) {
            wrong.push(json!({"url": url, "want": want, "got": current(app)}));
        }
    }
    let size = |app: &AppHandle, w: f64, h: f64| {
        on_main(app, move |a| {
            if let Some(win) = a.get_window(&crate::window::label(n)) {
                let _ = win.set_size(tauri::LogicalSize::new(w, h));
            }
        });
        std::thread::sleep(std::time::Duration::from_millis(800));
    };
    let [_, _, width, height] = super::window_place(app, n);
    size(app, 640.0, 600.0);
    let narrow_js = "(() => { const s = document.querySelector('ct-screen:not([hidden]) .shell'); if (!s) return 'none'; const c = s.querySelector('.shell-content'); const side = s.querySelector('.shell-sidebar'); const r = { overflow: c.scrollWidth > c.clientWidth }; if (side) { r.before = getComputedStyle(side).display; s.querySelector('.shell-menu').click(); r.open = getComputedStyle(side).display; r.focusIn = side.contains(document.activeElement); document.activeElement.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true })); r.after = getComputedStyle(side).display; r.back = document.activeElement?.classList.contains('shell-menu') ?? false; } return JSON.stringify(r) })()";
    let mut narrow_bad = Vec::new();
    for (url, want) in &places {
        go(app, url);
        let sided = want.is_some();
        let ok = poll(|| {
            let v = text(chrome_eval(app, narrow_js));
            let r: serde_json::Value = serde_json::from_str(&v).unwrap_or_default();
            url_of(app, blank) == *url
                && r["overflow"] == false
                && (!sided
                    || (r["before"] == "none"
                        && r["open"] == "flex"
                        && r["focusIn"] == true
                        && r["after"] == "none"
                        && r["back"] == true))
        });
        if !ok {
            narrow_bad.push(json!({"url": url, "got": text(chrome_eval(app, narrow_js))}));
        }
    }
    size(app, 1280.0, 800.0);
    go(app, "ctbrowser://settings/privacy");
    let wide = poll(|| {
        text(chrome_eval(
            app,
            "(() => { const s = document.querySelector('ct-screen:not([hidden]) .shell'); if (!s) return ''; return getComputedStyle(s.querySelector('.shell-sidebar')).display + ' ' + getComputedStyle(s.querySelector('.shell-menu')).display })()",
        )) == "flex none"
    });
    if width > 0 {
        size(app, width as f64, height as f64);
    }
    let pass = wrong.is_empty() && narrow_bad.is_empty() && wide;
    report(
        json!({"check": "shell", "pass": pass, "wrong": wrong, "narrow": narrow_bad, "wide": wide}),
    );
    pass
}

/// Settings › Backup and restore: the file comes back with its own password only.
fn backup(app: &AppHandle) -> bool {
    use ct_core::api::settings::{get_settings, save_settings};
    use tauri::async_runtime::block_on;
    let Ok(before) = get_settings() else {
        return false;
    };
    let zoom = |percent: u32| {
        let mut s = get_settings().unwrap_or_default();
        s.text_zoom = percent;
        save_settings(s).is_ok()
    };
    // The page offers both, from the sidebar's own address.
    let blank = reset(app);
    let _ = on_main(app, move |a| {
        a.state::<Tabs>()
            .navigate(a, blank, "ctbrowser://settings/backup")
    });
    let rows = poll(|| {
        chrome_eval(
            app,
            "document.querySelectorAll('ct-screen:not([hidden]) button.row').length",
        ) == "2"
    });
    zoom(130);
    let made = block_on(crate::commands::backup_create(app.clone(), "kopi".into()));
    let file = made
        .as_ref()
        .ok()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .unwrap_or_default();
    zoom(90);
    let restore = |password: &str| {
        block_on(crate::commands::backup_restore(
            app.clone(),
            file.clone(),
            password.into(),
        ))
        .is_ok()
    };
    let size = || get_settings().map(|s| s.text_zoom).unwrap_or_default();
    let refused = !restore("teh") && size() == 90;
    let restored = restore("kopi") && size() == 130;
    if let Ok(path) = &made {
        let _ = std::fs::remove_file(path);
    }
    let _ = save_settings(before);
    let pass = rows && refused && restored;
    report(
        json!({"check": "backup", "pass": pass, "rows": rows, "made": made.is_ok(),
        "refused": refused, "restored": restored}),
    );
    pass
}

/// Settings groups as desktop rows (docs/superpowers/plans/2026-12-12-desktop-screens-redesign.md,
/// Task 2): a select saves on change only; Secure DNS Custom saves only a valid address; the
/// default browser offer sits under the sidebar. Every setting it changes is put back.
fn settingsrows(app: &AppHandle) -> bool {
    use ct_core::api::settings::{get_settings, save_settings};
    let blank = reset(app);
    let before = get_settings().ok();
    let engine = before
        .as_ref()
        .map(|s| s.search_engine.clone())
        .unwrap_or_default();
    let dns = before
        .as_ref()
        .map(|s| s.secure_dns.clone())
        .unwrap_or_default();
    let go = |app: &AppHandle, url: &'static str| {
        let _ = on_main(app, move |a| a.state::<Tabs>().navigate(a, blank, url));
    };
    let text = |v: String| serde_json::from_str::<String>(&v).unwrap_or(v);
    // 1. Search engine: assigning a value and `change` saves it.
    go(app, "ctbrowser://settings/search");
    let other = if engine == "bing" {
        "duckduckgo"
    } else {
        "bing"
    };
    let picked = poll(|| {
        chrome_eval(
            app,
            format!(
                "(() => {{ const s = document.querySelector('ct-screen:not([hidden]) .select-row .select'); if (!s || s.getAttribute('aria-label') !== {:?}) return false; s.value = {other:?}; s.dispatchEvent(new Event('change')); return true }})()",
                crate::i18n::tr("search_engine")
            ),
        ) == "true"
    }) && poll(|| get_settings().is_ok_and(|s| s.search_engine == other));
    if let Ok(mut s) = get_settings() {
        s.search_engine = engine.clone();
        let _ = save_settings(s);
    }
    // 2. Focus and blur without `change`: nothing is saved. (The same address draws nothing new,
    // so the page is left first.)
    go(app, "ctbrowser://settings/tabs");
    go(app, "ctbrowser://settings/search");
    let blurred = poll(|| {
        chrome_eval(
            app,
            format!(
                "(() => {{ const s = document.querySelector('ct-screen:not([hidden]) .select-row .select'); if (!s || s.value !== {engine:?}) return false; s.focus(); s.value = {other:?}; s.dispatchEvent(new Event('blur')); return true }})()"
            ),
        ) == "true"
    });
    std::thread::sleep(std::time::Duration::from_millis(600));
    let unchanged = blurred && get_settings().is_ok_and(|s| s.search_engine == engine);
    // 3. Secure DNS Custom with an address that is not https://: the problem shows, nothing saved.
    go(app, "ctbrowser://settings/privacy");
    let custom_js = format!(
        "(() => {{ const s = document.querySelector('ct-screen:not([hidden]) .select-row .select'); if (!s || s.getAttribute('aria-label') !== {:?}) return ''; s.value = 'custom'; s.dispatchEvent(new Event('change')); const row = document.querySelector('ct-screen .field-row'); if (!row || row.hidden) return 'hidden'; row.querySelector('.field').value = 'dns.example'; row.querySelector('.field-line .button').click(); return 'typed' }})()",
        crate::i18n::tr("secure_dns")
    );
    let typed = poll(|| text(chrome_eval(app, &custom_js)) == "typed");
    let problem_js = "(() => { const p = document.querySelector('ct-screen .field-row .problem'); const s = document.querySelector('ct-screen .select-row .select'); return JSON.stringify([p && !p.hidden ? p.textContent : null, s?.value ?? null]) })()";
    let want = serde_json::to_string(&(crate::i18n::tr("secure_dns_address_must_start"), "custom"))
        .unwrap_or_default();
    let refused = typed && poll(|| text(chrome_eval(app, problem_js)) == want);
    let dns_kept = get_settings().is_ok_and(|s| s.secure_dns == dns);
    if let Ok(mut s) = get_settings() {
        s.secure_dns = dns.clone();
        let _ = save_settings(s);
    }
    on_main(app, crate::settings_applied);
    // 5. Search settings: rows from several groups; a switch flipped in the results keeps the
    // text, the focus and the results, also when the change redraws the screen (Review Focus 1).
    go(app, "ctbrowser://settings/tabs");
    let tabs_title = crate::i18n::tr("tabs_and_browsing");
    // Typed before the page is drawn, the text would go to the page being left.
    let tabs_drawn = poll(|| {
        text(chrome_eval(
            app,
            "document.querySelector('ct-screen:not([hidden]) .screen-body h1')?.textContent ?? ''",
        )) == tabs_title
    });
    let type_js = |q: &str| {
        format!(
            "(() => {{ const i = document.querySelector('ct-screen:not([hidden]) .shell-search input'); if (!i) return false; i.focus(); i.value = {q:?}; i.dispatchEvent(new Event('input')); return true }})()"
        )
    };
    let results_js = "(() => { const s = document.querySelector('ct-screen:not([hidden]) .shell'); if (!s) return '[]'; const i = s.querySelector('.shell-search input'); const a = document.activeElement; return JSON.stringify([s.querySelectorAll('.screen-body h2.group-title').length, s.querySelector('.screen-body').innerText, i ? i.value : null, !!a && a !== document.body && s.contains(a), s.querySelectorAll('.shell-item[aria-current]').length]) })()";
    let results = |app: &AppHandle| {
        serde_json::from_str::<serde_json::Value>(&text(chrome_eval(app, results_js)))
            .unwrap_or_default()
    };
    let has =
        |v: &serde_json::Value, want: String| v[1].as_str().is_some_and(|t| t.contains(&want));
    let typed_a = tabs_drawn && poll(|| text(chrome_eval(app, type_js("a"))) == "true");
    let found = typed_a
        && poll(|| {
            let v = results(app);
            v[0].as_u64().unwrap_or(0) >= 2
                && has(&v, crate::i18n::tr("search_engine"))
                && has(&v, crate::i18n::tr("always_use_secure_connections"))
                && v[4] == 0
        });
    let click_js = |title: String| {
        format!(
            "(() => {{ const r = [...document.querySelectorAll('ct-screen:not([hidden]) .screen-body .row')].find(r => r.querySelector('.row-title')?.textContent === {title:?}); if (!r) return false; r.focus(); r.click(); return true }})()"
        )
    };
    let kept_after = |app: &AppHandle| {
        let v = results(app);
        v[2] == "a" && v[3] == true && v[0].as_u64().unwrap_or(0) >= 2
    };
    let restore_before = get_settings().map(|s| s.restore_tabs).unwrap_or_default();
    let flipped = poll(|| {
        text(chrome_eval(
            app,
            click_js(crate::i18n::tr("reopen_tabs_on_start")),
        )) == "true"
    }) && poll(|| get_settings().is_ok_and(|s| s.restore_tabs != restore_before))
        && poll(|| kept_after(app));
    let exit_before = get_settings().map(|s| s.clear_on_exit).unwrap_or_default();
    let redrawn = poll(|| {
        text(chrome_eval(
            app,
            click_js(crate::i18n::tr("clear_data_on_exit")),
        )) == "true"
    }) && poll(|| get_settings().is_ok_and(|s| s.clear_on_exit != exit_before))
        && {
            std::thread::sleep(std::time::Duration::from_millis(600));
            poll(|| kept_after(app))
        };
    if let Ok(mut s) = get_settings() {
        s.restore_tabs = restore_before;
        s.clear_on_exit = exit_before;
        let _ = save_settings(s);
    }
    let search_survives_redraw = flipped && redrawn;
    let none = poll(|| text(chrome_eval(app, type_js("zzqx"))) == "true")
        && poll(|| has(&results(app), crate::i18n::tr("no_settings_match")));
    let escape_js = "(() => { const i = document.querySelector('ct-screen:not([hidden]) .shell-search input'); if (!i) return ''; i.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true })); return 'sent' })()";
    let back_js = "(() => { const s = document.querySelector('ct-screen:not([hidden]) .shell'); if (!s) return '[]'; return JSON.stringify([s.querySelector('.shell-search input')?.value ?? null, s.querySelector('.screen-body h1')?.textContent ?? null, s.querySelector('.shell-item[aria-current=page] .shell-item-label')?.textContent ?? null]) })()";
    let back_want = serde_json::to_string(&("", &tabs_title, &tabs_title)).unwrap_or_default();
    let cleared = text(chrome_eval(app, escape_js)) == "sent"
        && poll(|| text(chrome_eval(app, back_js)) == back_want);
    // 4. macOS: a dev build is never the default, so the offer shows under the sidebar only.
    let foot_js = format!(
        "(() => {{ const s = document.querySelector('ct-screen:not([hidden]) .shell'); if (!s) return ''; return JSON.stringify([!!s.querySelector('.shell-sidebar .shell-default'), s.querySelector('.screen-body').innerText.includes({:?})]) }})()",
        crate::i18n::tr("make_ctbrowser_your_default")
    );
    let foot =
        !cfg!(target_os = "macos") || poll(|| text(chrome_eval(app, &foot_js)) == "[true,false]");
    let after = get_settings().ok();
    let restored =
        after.as_ref().map(|s| (&s.search_engine, &s.secure_dns)) == Some((&engine, &dns));
    let restored = restored
        && get_settings()
            .is_ok_and(|s| s.restore_tabs == restore_before && s.clear_on_exit == exit_before);
    let pass = picked
        && unchanged
        && refused
        && dns_kept
        && foot
        && restored
        && found
        && search_survives_redraw
        && none
        && cleared;
    report(
        json!({"check": "settingsrows", "pass": pass, "picked": picked, "unchanged": unchanged,
        "refused": refused, "problem": text(chrome_eval(app, problem_js)), "dns_kept": dns_kept,
        "foot": foot, "foot_seen": text(chrome_eval(app, &foot_js)), "restored": restored,
        "found": found, "flipped": flipped, "redrawn": redrawn, "none": none, "cleared": cleared,
        "back": text(chrome_eval(app, back_js))}),
    );
    pass
}

/// The toolbar note's text and its button's label ("" without one), in the first window.
fn note_now(app: &AppHandle) -> String {
    chrome_eval(
        app,
        "(() => { const b = document.querySelector('ct-toolbar'); const a = b.querySelector('.note-action'); return b.querySelector('.message').textContent + '|' + (a && !a.hidden ? a.textContent : ''); })()",
    )
}

fn urls(app: &AppHandle) -> Vec<String> {
    snapshot(app).tabs.iter().map(|t| t.url.clone()).collect()
}

/// P4 Task 1: closing tabs shows Tab closed with Undo; Close all leaves one new tab page; Undo
/// brings the tabs back in place, once.
fn undo(app: &AppHandle, base: &str) -> bool {
    use crate::undo::Closing;
    let blank = reset(app);
    let pages: Vec<u32> = ["a", "b", "c"]
        .iter()
        .map(|q| {
            let id = super::open(app, format!("{base}/page.html?{q}"));
            loaded(app, id, &format!("?{q}"));
            id
        })
        .collect();
    close(app, blank);
    let b = pages[1];
    on_main(app, move |a| {
        a.state::<Tabs>().close_tabs(a, &[b], Closing::Tab)
    })
    .expect("close");
    let shown = poll(|| note_now(app) == "\"Tab closed|Undo\"");
    let note = note_now(app);
    chrome_eval(
        app,
        "(() => { const b = document.querySelector('ct-toolbar .note-action:not([hidden])'); if (b) b.click(); return !!b })()",
    );
    let single = shown
        && poll(|| {
            let u = urls(app);
            u.len() == 3 && u[1].ends_with("?b")
        });
    let after_single = urls(app);
    // Close all: one new tab page stays; Undo puts the three back and closes it.
    on_main(app, |a| crate::menu::run(a, "close-all"));
    let left = snapshot(app);
    let placeholder = left.tabs.len() == 1 && crate::undo::blank(&left.tabs[0].url);
    on_main(app, |a| a.state::<Tabs>().undo_close(a)).expect("undo");
    let all = placeholder
        && poll(|| {
            let u = urls(app);
            u.len() == 3 && u[0].ends_with("?a") && u[1].ends_with("?b") && u[2].ends_with("?c")
        });
    // A placeholder the person used stays.
    on_main(app, |a| crate::menu::run(a, "close-all"));
    let p = snapshot(app).tabs[0].id;
    navigate(app, p, format!("{base}/page.html?d"));
    let used = loaded(app, p, "?d");
    on_main(app, |a| a.state::<Tabs>().undo_close(a)).expect("undo");
    let kept = used && poll(|| urls(app).len() == 4) && tab(app, p).is_some();
    let once = on_main(app, |a| a.state::<Tabs>().undo_close(a))
        .expect("undo")
        .is_empty();
    // A window's only tab: the window closes and nothing waits to be undone.
    let w2 = super::new_window(app);
    std::thread::sleep(std::time::Duration::from_secs(3));
    let only = super::open_in(app, w2, format!("{base}/page.html?e"));
    loaded(app, only, "?e");
    let others: Vec<u32> = on_main(app, move |a| a.state::<Tabs>().snapshot(w2))
        .tabs
        .iter()
        .map(|t| t.id)
        .filter(|&id| id != only)
        .collect();
    for id in others {
        close(app, id);
    }
    on_main(app, move |a| {
        a.state::<Tabs>().close_tabs(a, &[only], Closing::Tab)
    })
    .expect("close");
    let last_tab = poll(|| !super::windows(app).contains(&w2))
        && on_main(app, |a| a.state::<Tabs>().undo_close(a))
            .expect("undo")
            .is_empty();
    // From an incognito tab the menu says Close all incognito tabs: the normal tabs stay.
    let w = super::first(app);
    let normal = snapshot(app).tabs.len();
    let secret = on_main(app, {
        let url = format!("{base}/page.html?secret");
        move |a| a.state::<Tabs>().open(a, w, &url, true)
    })
    .expect("incognito");
    loaded(app, secret, "?secret");
    on_main(app, |a| crate::menu::run(a, "close-all"));
    let left = snapshot(app).tabs;
    let incognito_only = left.len() == normal && left.iter().all(|t| !t.incognito);
    let pass = single && all && kept && once && incognito_only && last_tab;
    report(
        json!({"check": "undo", "pass": pass, "single": single, "note": note,
        "after_single": after_single, "all": all,
        "placeholder_kept_when_used": kept, "once": once,
        "incognito_only": incognito_only, "last_tab": last_tab}),
    );
    pass
}

/// The tab ids the Search your tabs panel of window `n` lists, as JSON.
fn search_rows(app: &AppHandle, n: u32) -> String {
    let v = super::overlay_eval(
        app,
        n,
        "JSON.stringify([...document.querySelectorAll('.ts-row[data-tab]')].map((r) => Number(r.dataset.tab)))",
    );
    serde_json::from_str(&v).unwrap_or_default()
}

/// P4 Task 2: the strip's search button opens a panel with every window's tabs; typing filters;
/// Enter shows the tab and its window; incognito tabs only from an incognito window.
/// The button is pressed in the window just made, the one in front: a person's click brings its
/// window there, and on Windows a panel opened in a window behind loses the keyboard and closes.
fn tabsearch(app: &AppHandle, base: &str) -> bool {
    let w = super::first(app);
    reset(app);
    let a = super::open(app, format!("{base}/page.html?alpha"));
    loaded(app, a, "?alpha");
    let w3 = super::new_window(app);
    std::thread::sleep(std::time::Duration::from_secs(3));
    let x = on_main(app, {
        let url = format!("{base}/page.html?gamma");
        move |q| q.state::<Tabs>().open(q, w3, &url, true)
    })
    .expect("incognito");
    loaded(app, x, "?gamma");
    // w3 keeps only its incognito tab.
    for t in on_main(app, move |q| q.state::<Tabs>().snapshot(w3)).tabs {
        if t.id != x {
            close(app, t.id);
        }
    }
    let open_panel = |n: u32| {
        super::chrome_eval_in(
            app,
            n,
            "(() => { const b = document.querySelector('ct-tabstrip .tab-search'); if (b) b.click(); return !!b })()",
        )
    };
    let has =
        |list: &str, id: u32| serde_json::from_str::<Vec<u32>>(list).is_ok_and(|v| v.contains(&id));
    open_panel(w3);
    let incognito_shown = poll(|| has(&search_rows(app, w3), x));
    on_main(app, move |q| crate::overlay::hide(q, w3));

    let w2 = super::new_window(app);
    std::thread::sleep(std::time::Duration::from_secs(3));
    let b = super::open_in(app, w2, format!("{base}/page.html?beta"));
    loaded(app, b, "?beta");
    open_panel(w2);
    let lists = poll(|| {
        let r = search_rows(app, w2);
        has(&r, a) && has(&r, b)
    });
    let incognito_hidden = !has(&search_rows(app, w2), x);
    super::overlay_eval(
        app,
        w2,
        "(() => { const f = document.querySelector('.ts-field'); f.value = 'alpha'; f.dispatchEvent(new Event('input')); return 1 })()",
    );
    let filters = poll(|| search_rows(app, w2) == format!("[{a}]"));
    super::overlay_eval(
        app,
        w2,
        "(() => { document.querySelector('.ts-field').dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true })); return 1 })()",
    );
    let switches = poll(|| {
        on_main(app, move |q| {
            let tabs = q.state::<Tabs>();
            tabs.focused() == Some(w) && tabs.snapshot(w).active == Some(a)
        })
    });
    on_main(app, move |q| crate::overlay::hide(q, w2));
    for n in [w2, w3] {
        on_main(app, move |q| {
            q.get_window(&crate::window::label(n))
                .map(|win| win.close())
        });
    }
    let pass = lists && incognito_hidden && filters && switches && incognito_shown;
    report(
        json!({"check": "tabsearch", "pass": pass, "lists": lists, "filters": filters,
        "switches": switches, "incognito_hidden": incognito_hidden, "incognito_shown": incognito_shown}),
    );
    pass
}

/// Clicks strip tab `index` (0-based) of the first window with the toggle or range key held.
fn strip_click(app: &AppHandle, index: usize, key: &str) {
    chrome_eval(
        app,
        format!(
            "(() => {{ const t = document.querySelectorAll('ct-tabstrip .tab')[{index}]; t.dispatchEvent(new MouseEvent('click', {{ bubbles: true, {key}: true }})); return 1 }})()"
        ),
    );
}

fn selected_count(app: &AppHandle) -> String {
    chrome_eval(
        app,
        "document.querySelectorAll('ct-tabstrip .tab.selected').length",
    )
}

/// P4 Task 3: ⌘-click and Shift-click select tabs; the tab menu acts on all of them (Close with
/// one Undo, Move to new window, Bookmark); Escape clears the selection.
fn selection(app: &AppHandle, base: &str) -> bool {
    // The blank tab stays first: closing every tab of a window closes the window.
    reset(app);
    let ids: Vec<u32> = ["s1", "s2", "s3"]
        .iter()
        .map(|q| {
            let id = super::open(app, format!("{base}/page.html?{q}"));
            loaded(app, id, &format!("?{q}"));
            id
        })
        .collect();
    let toggle = if cfg!(target_os = "macos") {
        "metaKey"
    } else {
        "ctrlKey"
    };
    strip_click(app, 1, toggle);
    let two = poll(|| selected_count(app) == "2");
    strip_click(app, 1, "shiftKey");
    let marks = two && poll(|| selected_count(app) == "3");
    // The menu on a selected tab: Close takes all three, one note, one Undo.
    let all = ids.clone();
    on_main(app, move |a| {
        a.state::<Tabs>().set_menu_tabs(all.clone());
        crate::menu::run(a, "tab-close");
    });
    let note = poll(|| note_now(app) == "\"3 tabs closed|Undo\"");
    on_main(app, |a| a.state::<Tabs>().undo_close(a)).expect("undo");
    let menu_acts_on_all =
        note && poll(|| urls(app).iter().filter(|u| u.contains("?s")).count() == 3);
    // Bookmark puts each page in the bookmarks.
    let now: Vec<u32> = snapshot(app)
        .tabs
        .iter()
        .filter(|t| t.url.contains("?s"))
        .map(|t| t.id)
        .collect();
    let pair = vec![now[0], now[1]];
    let pair_urls: Vec<String> = pair.iter().map(|&id| url_of(app, id)).collect();
    on_main(app, {
        let pair = pair.clone();
        move |a| {
            a.state::<Tabs>().set_menu_tabs(pair);
            crate::menu::run(a, "tab-bookmark");
        }
    });
    let bookmark = pair_urls
        .iter()
        .all(|u| ct_core::api::bookmarks::is_bookmarked(u.clone()));
    for u in &pair_urls {
        if let Ok(Some(b)) = ct_core::api::bookmarks::find_bookmark(u.clone()) {
            let _ = ct_core::api::bookmarks::delete_bookmark(b.id);
        }
    }
    // Move to new window takes both, in order.
    let before = super::windows(app);
    on_main(app, {
        let pair = pair.clone();
        move |a| {
            a.state::<Tabs>().set_menu_tabs(pair);
            crate::menu::run(a, "tab-move-window");
        }
    });
    let move_window = poll(|| {
        super::windows(app)
            .into_iter()
            .find(|w| !before.contains(w))
            .is_some_and(|w| {
                on_main(app, move |a| a.state::<Tabs>().snapshot(w))
                    .tabs
                    .iter()
                    .map(|t| t.id)
                    .collect::<Vec<_>>()
                    == pair
            })
    });
    for w in super::windows(app)
        .into_iter()
        .filter(|w| !before.contains(w))
    {
        on_main(app, move |a| {
            a.get_window(&crate::window::label(w))
                .map(|win| win.close())
        });
    }
    // Escape in the strip clears the selection.
    super::open(app, format!("{base}/page.html?s4"));
    strip_click(app, 0, toggle);
    let marked = poll(|| selected_count(app) == "2");
    chrome_eval(
        app,
        "(() => { document.querySelector('ct-tabstrip').dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true })); return 1 })()",
    );
    let clears = marked && poll(|| selected_count(app) == "0");
    let pass = marks && menu_acts_on_all && bookmark && move_window && clears;
    report(
        json!({"check": "selection", "pass": pass, "marks": marks, "menu_acts_on_all": menu_acts_on_all,
        "bookmark": bookmark, "move_window": move_window, "clears": clears}),
    );
    pass
}

/// The group of tab `id`, and the groups of the first window.
fn group_of(app: &AppHandle, id: u32) -> Option<u32> {
    snapshot(app)
        .tabs
        .iter()
        .find(|t| t.id == id)
        .and_then(|t| t.group)
}

fn strip_ids(app: &AppHandle) -> Vec<u32> {
    snapshot(app).tabs.iter().map(|t| t.id).collect()
}

/// P4 Task 4: tab groups in the strip. The tab menu makes a group of the selected tabs (its chip
/// before them) and adds a far tab after the group's last; the chip collapses all but the active
/// tab; dragging into the group's run joins and out of it leaves; the link menu opens a link in
/// the group; a group whose only tab goes to a new window goes.
fn groups(app: &AppHandle, base: &str) -> bool {
    reset(app);
    let ids: Vec<u32> = ["g1", "g2", "g3", "g4"]
        .iter()
        .map(|q| {
            let id = super::open(app, format!("{base}/page.html?{q}"));
            loaded(app, id, &format!("?{q}"));
            id
        })
        .collect();
    let (g1, g2, g3, g4) = (ids[0], ids[1], ids[2], ids[3]);
    // Add tabs to new group: one group, its chip right before its first tab.
    on_main(app, move |a| {
        a.state::<Tabs>().set_menu_tabs(vec![g1, g2]);
        crate::menu::run(a, "tab-group-new");
    });
    let gid = poll(|| group_of(app, g1).is_some())
        .then(|| group_of(app, g1))
        .flatten()
        .unwrap_or(0);
    let chip_js = format!(
        "(() => {{ const c = document.querySelector('ct-tabstrip .group-chip'); const n = c && c.nextElementSibling; \
         return !!n && n.dataset.id === '{g1}' && document.querySelectorAll('ct-tabstrip .tab.in-group').length === 2 }})()"
    );
    let menu_new_group = gid != 0
        && group_of(app, g2) == Some(gid)
        && snapshot(app).groups.len() == 1
        && poll(|| chrome_eval(app, chip_js.clone()) == "true");
    // Add to group › the group: the far tab moves after the group's last tab.
    on_main(app, move |a| {
        a.state::<Tabs>().set_menu_tabs(vec![g4]);
        crate::menu::run(a, &format!("tab-group-{gid}"));
    });
    let add_moves =
        poll(|| strip_ids(app)[1..] == [g1, g2, g4, g3]) && group_of(app, g4) == Some(gid);
    // The chip collapses the group to its active tab (g4, opened last) and expands it again.
    let click_chip =
        "(() => { document.querySelector('ct-tabstrip .group-chip').click(); return 1 })()";
    let tabs_shown = || chrome_eval(app, "document.querySelectorAll('ct-tabstrip .tab').length");
    chrome_eval(app, click_chip);
    let collapsed = poll(|| tabs_shown() == "3") && snapshot(app).groups[0].collapsed;
    chrome_eval(app, click_chip);
    let collapse = collapsed && poll(|| tabs_shown() == "5");
    // A drag into the group's run joins it; out of it, to the strip's start, leaves.
    on_main(app, move |a| a.state::<Tabs>().move_tab(a, g3, 2));
    let joined = poll(|| group_of(app, g3) == Some(gid));
    on_main(app, move |a| a.state::<Tabs>().move_tab(a, g3, 0));
    let drag = joined && poll(|| group_of(app, g3).is_none());
    // The link menu of a grouped tab: Open in new tab in group, which opens in the group.
    let w = super::first(app);
    let page = navigate(app, g1, format!("{base}/menu.html")) && loaded(app, g1, "/menu.html");
    on_main(app, move |a| a.state::<Tabs>().activate(a, g1));
    super::page::right_click(app, g1, "#link");
    let offered = poll(|| {
        super::page::menus()
            .last()
            .is_some_and(|m| m.contains("|OpenInGroup|"))
    });
    let before = strip_ids(app);
    super::page::page_action(app, w, g1, crate::page_menu::Action::OpenInGroup);
    let new_tab = || strip_ids(app).into_iter().find(|id| !before.contains(id));
    let link_menu =
        page && offered && poll(|| new_tab().is_some_and(|id| group_of(app, id) == Some(gid)));
    // A group's only tab moved to a new window: the group goes, no chip in either window.
    on_main(app, move |a| {
        let tabs = a.state::<Tabs>();
        tabs.set_menu_tabs(vec![g3]);
        crate::menu::run(a, "tab-group-new");
    });
    let lone = poll(|| group_of(app, g3).is_some());
    let windows_before = super::windows(app);
    on_main(app, move |a| {
        a.state::<Tabs>().set_menu_tabs(vec![g3]);
        crate::menu::run(a, "tab-move-window");
    });
    let moved = poll(|| super::windows(app).len() == windows_before.len() + 1);
    let new_w = super::windows(app)
        .into_iter()
        .find(|w| !windows_before.contains(w));
    let to_window = lone
        && moved
        && new_w.is_some_and(|n| {
            poll(|| {
                on_main(app, move |a| a.state::<Tabs>().snapshot(n))
                    .groups
                    .is_empty()
                    && super::chrome_eval_in(
                        app,
                        n,
                        "document.querySelectorAll('ct-tabstrip .group-chip').length",
                    ) == "0"
            })
        })
        && snapshot(app).groups.len() == 1
        && poll(|| {
            chrome_eval(
                app,
                "document.querySelectorAll('ct-tabstrip .group-chip').length",
            ) == "1"
        });
    if let Some(n) = new_w {
        on_main(app, move |a| {
            a.get_window(&crate::window::label(n)).map(|w| w.close())
        });
    }
    let pass = menu_new_group && add_moves && collapse && drag && link_menu && to_window;
    report(
        json!({"check": "groups", "pass": pass, "menu_new_group": menu_new_group, "add_moves": add_moves,
        "collapse": collapse, "drag": drag, "link_menu": link_menu, "to_window": to_window}),
    );
    pass
}

/// The first window's group `gid`, as the chrome draws it.
fn group_now(app: &AppHandle, gid: u32) -> Option<crate::tab_groups::Group> {
    snapshot(app).groups.into_iter().find(|g| g.id == gid)
}

/// P4 Task 5: the group panel. A new group opens it with the name field focused; the name and a
/// colour save at once; New tab in group adds at the group's end; Ungroup keeps the tabs; Close
/// group says Group closed and Undo brings the group back with its tabs in place.
fn groupeditor(app: &AppHandle, base: &str) -> bool {
    reset(app);
    let w = super::first(app);
    let ids: Vec<u32> = ["e1", "e2", "e3"]
        .iter()
        .map(|q| {
            let id = super::open(app, format!("{base}/page.html?{q}"));
            loaded(app, id, &format!("?{q}"));
            id
        })
        .collect();
    let new_group = |ids: Vec<u32>| {
        on_main(app, move |a| {
            a.state::<Tabs>().set_menu_tabs(ids);
            crate::menu::run(a, "tab-group-new");
        });
        poll(|| snapshot(app).groups.len() == 1);
        snapshot(app).groups.first().map_or(0, |g| g.id)
    };
    let gid = new_group(ids.clone());
    let panel = || on_main(app, move |_| crate::overlay::shown(w)) == Some("group".into());
    let opens_focused = poll(panel)
        && poll(|| {
            super::overlay_eval(
                app,
                w,
                "document.activeElement && document.activeElement.classList.contains('ge-field')",
            ) == "true"
        });
    // Type a name and pick the fifth colour.
    super::overlay_eval(
        app,
        w,
        "(() => { const f = document.querySelector('.ge-field'); f.value = 'Docs'; f.dispatchEvent(new Event('input')); \
         document.querySelector('.ge-color[data-color=\"4\"]').click(); return 1 })()",
    );
    let edits = poll(|| group_now(app, gid).is_some_and(|g| g.title == "Docs" && g.color == 4))
        && poll(|| {
            chrome_eval(
                app,
                "document.querySelector('ct-tabstrip .group-chip .name')?.textContent ?? ''",
            ) == "\"Docs\""
        });
    // New tab in group: a fourth tab at the group's end.
    let before = strip_ids(app);
    super::overlay_eval(
        app,
        w,
        "(() => { document.querySelector('.ge-new-tab').click(); return 1 })()",
    );
    let added = || strip_ids(app).into_iter().find(|id| !before.contains(id));
    let new_tab_in_group = poll(|| added().is_some_and(|id| group_of(app, id) == Some(gid)))
        && added().is_some_and(|id| strip_ids(app).last() == Some(&id))
        && poll(|| !panel());
    let extra = added().unwrap_or(0);
    close(app, extra);
    // Ungroup: the tabs stay, the group and its chip go.
    on_main(app, move |a| a.state::<Tabs>().group_panel(a, gid, false));
    poll(panel);
    super::overlay_eval(
        app,
        w,
        "(() => { document.querySelector('.ge-ungroup').click(); return 1 })()",
    );
    let ungroup = poll(|| snapshot(app).groups.is_empty())
        && ids
            .iter()
            .all(|&id| group_of(app, id).is_none() && strip_ids(app).contains(&id))
        && poll(|| {
            chrome_eval(
                app,
                "document.querySelectorAll('ct-tabstrip .group-chip').length",
            ) == "0"
        });
    // Close group, then Undo: the group (name, colour) and its tabs come back in place.
    let gid = new_group(ids.clone());
    on_main(app, move |a| {
        a.state::<Tabs>()
            .group_update(a, gid, Some("Docs".into()), Some(4))
    })
    .expect("update");
    let order = strip_ids(app);
    on_main(app, move |a| a.state::<Tabs>().group_panel(a, gid, false));
    poll(panel);
    super::overlay_eval(
        app,
        w,
        "(() => { document.querySelector('.ge-close').click(); return 1 })()",
    );
    let closed = poll(|| {
        note_now(app)
            == format!(
                "\"{}|{}\"",
                crate::i18n::tr("group_closed"),
                crate::i18n::tr("undo")
            )
    }) && strip_ids(app).len() == 1;
    let back = on_main(app, |a| a.state::<Tabs>().undo_close(a)).unwrap_or_default();
    let s = snapshot(app);
    let restored = back.len() == 3
        && s.groups.len() == 1
        && s.groups[0].title == "Docs"
        && s.groups[0].color == 4
        && s.tabs.len() == order.len()
        && s.tabs
            .iter()
            .skip(1)
            .all(|t| t.group == Some(s.groups[0].id))
        && s.tabs
            .iter()
            .skip(1)
            .map(|t| t.url.clone())
            .collect::<Vec<_>>()
            == ["e1", "e2", "e3"]
                .iter()
                .map(|q| format!("{base}/page.html?{q}"))
                .collect::<Vec<_>>();
    let close_group_undo = closed && restored;
    let pass = opens_focused && edits && new_tab_in_group && ungroup && close_group_undo;
    report(
        json!({"check": "groupeditor", "pass": pass, "opens_focused": opens_focused, "edits": edits,
        "new_tab_in_group": new_tab_in_group, "ungroup": ungroup, "closed": closed, "restored": restored}),
    );
    pass
}

/// Whether tab `id` has its page webview.
fn has_webview(app: &AppHandle, id: u32) -> bool {
    on_main(app, move |a| {
        a.get_webview(&crate::tabs::label(id)).is_some()
    })
}

/// P4 Task 14: incognito tabs lock when the person leaves (not for another app), the cover's
/// Unlock asks the system (e2e answers it), and the setting off locks nothing. Puts the setting back.
fn lock(app: &AppHandle, base: &str) -> bool {
    use crate::incognito_lock::{E2E_ANSWER, Leave, on_leave};
    use ct_core::api::settings::{get_settings, save_settings};
    let set = |on: bool| {
        if let Ok(mut s) = get_settings() {
            s.incognito_lock = on;
            let _ = save_settings(s);
        }
    };
    let before = get_settings().is_ok_and(|s| s.incognito_lock);
    set(true);
    let a = reset(app);
    let normal = super::first(app);
    let page = navigate(app, a, format!("{base}/page.html")) && loaded(app, a, "/page.html");
    let private = on_main(app, |x| x.state::<Tabs>().new_window(x, None)).unwrap_or(0);
    let url = format!("{base}/page.html?incognito");
    let secret = on_main(app, move |x| x.state::<Tabs>().open(x, private, &url, true)).unwrap_or(0);
    let url2 = format!("{base}/page.html?incognito2");
    let secret2 = on_main(app, move |x| {
        x.state::<Tabs>().open(x, private, &url2, true)
    })
    .unwrap_or(0);
    let opened = loaded(app, secret, "?incognito") && loaded(app, secret2, "?incognito2");
    let leave = |event: Leave| on_main(app, move |x| on_leave(x, event, None));
    let locked = |n: u32| on_main(app, move |x| x.state::<Tabs>().snapshot(n).locked);
    let cover = |n: u32| {
        super::chrome_eval_in(
            app,
            n,
            "document.querySelector('.lock-cover')?.hidden === false",
        ) == "true"
    };
    // The chrome takes the window: the page under it is hidden.
    let full = |n: u32| {
        on_main(app, move |x| {
            let win = x.get_window(&crate::window::label(n)).expect("window");
            let chrome = x.get_webview(&crate::window::chrome(n)).expect("chrome");
            let scale = win.scale_factor().unwrap_or(1.0);
            let wh = win
                .inner_size()
                .map(|s| s.to_logical::<f64>(scale).height)
                .unwrap_or(0.0);
            let ch = chrome
                .size()
                .map(|s| s.to_logical::<f64>(scale).height)
                .unwrap_or(0.0);
            (wh - ch).abs() < 1.0
        })
    };
    leave(Leave::OtherApp);
    let other_app = page && opened && !locked(private) && !locked(normal);
    leave(Leave::ScreenLocked);
    let locks = other_app
        && locked(private)
        && poll(|| cover(private) && full(private))
        && !locked(normal)
        && !cover(normal);
    // Locked, the window shows nothing of what was browsed: no titles in the strip, no address in
    // the toolbar, nothing in Search your tabs; a tab moved out takes the lock along (final
    // review, Important 5).
    let shown_text = super::chrome_eval_in(
        app,
        private,
        "[...document.querySelectorAll('.tab .title')].map((e) => e.textContent).join('|') + '|' + document.querySelector('ct-toolbar').innerText + '|' + document.querySelector('ct-toolbar input').value",
    );
    let hides_pages = locks && !shown_text.contains("Page") && !shown_text.contains("127.0.0.1");
    let search_hides = on_main(app, |x| x.state::<Tabs>().all_tabs(true))
        .iter()
        .all(|t| t.id != secret && t.id != secret2);
    let moved = on_main(app, move |x| {
        x.state::<Tabs>().move_to_new_window(x, secret)
    })
    .ok();
    let move_keeps_lock = moved.is_some_and(locked);
    // The button stays disabled until the last question's answer is back in the chrome.
    let press = |n: u32| {
        poll(|| {
            super::chrome_eval_in(
                app,
                n,
                "(() => { const b = document.querySelector('.lock-cover button'); if (b.disabled) return 0; b.click(); return 1 })()",
            ) == "1"
        })
    };
    *E2E_ANSWER.lock().unwrap() = false;
    let asked = super::recorded("unlock").len();
    press(private);
    let refused = locks
        && poll(|| super::recorded("unlock").len() > asked)
        && super::recorded("unlock").last().map(String::as_str) == Some("no")
        && locked(private)
        && cover(private);
    *E2E_ANSWER.lock().unwrap() = true;
    press(private);
    let unlocked = refused && poll(|| !locked(private) && !cover(private) && !full(private));
    // Minimising locks that window alone: AppKit's notification, as the Dock's minimise sends it
    // (final review, Important 4; tao has no minimise event).
    #[cfg(target_os = "macos")]
    on_main(app, move |x| {
        let win = x
            .get_window(&crate::window::label(private))
            .expect("window");
        let ns = win.ns_window().expect("NSWindow") as *const objc2::runtime::AnyObject;
        let center = objc2_foundation::NSNotificationCenter::defaultCenter();
        unsafe {
            center.postNotificationName_object(
                objc2_app_kit::NSWindowDidMiniaturizeNotification,
                Some(&*ns),
            )
        };
    });
    let mac = cfg!(target_os = "macos");
    let minimised = unlocked && (!mac || (poll(|| locked(private)) && !locked(normal)));
    if mac {
        press(private);
    }
    let reopened = minimised && (!mac || poll(|| !locked(private) && !cover(private)));
    set(false);
    leave(Leave::Sleep);
    let off = reopened && !locked(private);
    for n in [Some(private), moved].into_iter().flatten() {
        on_main(app, move |x| {
            x.get_window(&crate::window::label(n)).map(|w| w.close())
        });
    }
    set(before);
    let pass = locks
        && other_app
        && hides_pages
        && search_hides
        && move_keeps_lock
        && refused
        && unlocked
        && minimised
        && reopened
        && off;
    report(
        json!({"check": "lock", "pass": pass, "other_app": other_app, "locks": locks,
        "hides_pages": hides_pages, "search_hides": search_hides, "move_keeps_lock": move_keeps_lock,
        "refused": refused, "unlocked": unlocked, "minimised": minimised, "reopened": reopened,
        "off": off}),
    );
    pass
}

/// P4 Task 17: Large files wait for Wi-Fi. On a network forced expensive, a 21 MB file waits,
/// Paused in Downloads, and nothing reaches the folder; a small file downloads at once; once the
/// network is not expensive the big one downloads; a waiting file cancelled from Downloads never
/// starts. Settings, the network and the check interval are put back.
fn wifiwait(app: &AppHandle, base: &str) -> bool {
    use ct_core::api::downloads::list_downloads;
    use ct_core::api::settings::{get_settings, save_settings};
    use ct_core::domain::model::DownloadStatus;
    let dir = std::path::PathBuf::from(
        std::env::var("CT_DESKTOP_DOWNLOADS").expect("CT_DESKTOP_DOWNLOADS"),
    );
    let before = get_settings().ok();
    if let Ok(mut s) = get_settings() {
        s.download_wifi_only_mb = 20;
        s.download_ask = false;
        let _ = save_settings(s);
    }
    crate::network_cost::set(Some(true));
    crate::wifi_wait::check_every(300);
    let a = reset(app);
    let row = |end: &str| {
        list_downloads(None)
            .unwrap_or_default()
            .into_iter()
            .find(|d| d.url.ends_with(end))
    };
    let click = |id: &str| {
        tab_eval(
            app,
            a,
            format!("document.getElementById('{id}').click(); 1"),
        );
    };
    let big = dir.join("big-check.bin");
    let page = navigate(app, a, format!("{base}/download-big.html"))
        && loaded(app, a, "/download-big.html");
    click("file");
    let paused =
        page && poll(|| row("/big.bin").is_some_and(|d| d.status == DownloadStatus::Paused));
    // Downloads shows it waiting.
    let w = super::first(app);
    let list = on_main(app, move |x| {
        x.state::<Tabs>().open_screen(x, w, "ctbrowser://downloads")
    })
    .expect("downloads screen");
    let waiting = crate::i18n::tr("paused_waiting_for_the_network");
    let screen_text = || {
        serde_json::from_str::<String>(&chrome_eval(
            app,
            "document.querySelector('ct-screen:not([hidden])')?.innerText ?? ''",
        ))
        .unwrap_or_default()
    };
    let shown = poll(|| screen_text().contains(&waiting));
    std::thread::sleep(std::time::Duration::from_millis(800));
    let waits = paused && shown && !big.exists();
    on_main(app, move |x| x.state::<Tabs>().activate(x, a));
    let small_now = navigate(app, a, format!("{base}/download-small.html"))
        && loaded(app, a, "/download-small.html")
        && {
            click("file");
            poll(|| {
                std::fs::read(dir.join("small-check.bin")).ok().as_deref()
                    == Some(fixture::FILE_BODY)
            })
        };
    crate::network_cost::set(Some(false));
    let resumes = super::poll_for(std::time::Duration::from_secs(30), || {
        std::fs::metadata(&big).is_ok_and(|m| m.len() as usize == fixture::BIG_BYTES)
            && row("/big.bin").is_some_and(|d| d.status == DownloadStatus::Done)
    });
    // A second big file waits, is cancelled from Downloads, and never starts.
    crate::network_cost::set(Some(true));
    let again = navigate(app, a, format!("{base}/download-big.html?again"))
        && loaded(app, a, "?again")
        && {
            click("other");
            poll(|| row("/big.bin?2").is_some_and(|d| d.status == DownloadStatus::Paused))
        };
    on_main(app, move |x| x.state::<Tabs>().activate(x, list));
    let menus = super::recorded("screenmenu").len();
    let cancel_label = crate::i18n::tr("cancel");
    let paused_menu = again
        && poll(|| {
            let js = format!(
                "(() => {{ const r = [...document.querySelectorAll('ct-screen .file-row')].find(r => r.querySelector('.row-sub')?.textContent === {w}); if (!r) return false; r.querySelector('.row-more').click(); return true }})()",
                w = serde_json::to_string(&waiting).unwrap_or_default()
            );
            chrome_eval(app, js) == "true"
        })
        && poll(|| super::recorded("screenmenu").len() > menus);
    let picked = paused_menu && {
        let last = super::recorded("screenmenu")
            .last()
            .cloned()
            .unwrap_or_default();
        match last.split('|').position(|l| l == cancel_label) {
            Some(i) => {
                on_main(app, move |x| crate::menu::screen_menu_pick(x, i));
                true
            }
            None => false,
        }
    };
    let cancelled =
        picked && poll(|| row("/big.bin?2").is_some_and(|d| d.status == DownloadStatus::Cancelled));
    crate::network_cost::set(Some(false));
    std::thread::sleep(std::time::Duration::from_secs(2));
    let cancel = cancelled
        && !dir.join("big-check (1).bin").exists()
        && row("/big.bin?2").is_some_and(|d| d.status == DownloadStatus::Cancelled);
    // The file starts again only in the tab it came from (final review, Important 3). A link the
    // page clicks, so each case has an address of its own.
    let hold_in = |t: u32, q: &str| {
        let page = super::open(app, format!("{base}/download-big.html?{q}"));
        // A new tab says it is not loading until its engine starts: its page itself, then.
        let _ = loaded(app, page, &format!("?{q}"))
            && poll(|| super::document_at(app, page, &format!("?{q}")));
        tab_eval(
            app,
            page,
            format!(
                "(() => {{ const l = document.createElement('a'); l.href = '/big.bin?{t}'; document.body.append(l); l.click(); return 1 }})()"
            ),
        );
        let held = poll(|| {
            row(&format!("/big.bin?{t}")).is_some_and(|d| d.status == DownloadStatus::Paused)
        });
        (page, held)
    };
    let a_url = || tab(app, a).map(|t| t.url);
    // Its tab closed while it waited: the file fails, and no other tab starts it.
    crate::network_cost::set(Some(true));
    let (gone, gone_held) = hold_in(3, "gone");
    on_main(app, move |x| x.state::<Tabs>().activate(x, a));
    let a_before = a_url();
    let _ = on_main(app, move |x| x.state::<Tabs>().close(x, gone));
    crate::network_cost::set(Some(false));
    let gone_fails = gone_held
        && poll(|| row("/big.bin?3").is_some_and(|d| d.status == DownloadStatus::Failed))
        && {
            std::thread::sleep(std::time::Duration::from_secs(2));
            !dir.join("big-check (1).bin").exists() && a_url() == a_before
        };
    // Its tab dropped by the tab limit while it waited: that tab gets its page back and starts it.
    let limit = get_settings().map_or(0, |s| s.max_live_tabs);
    let set_limit = |n: u32| {
        if let Ok(mut s) = get_settings() {
            s.max_live_tabs = n;
            let _ = save_settings(s);
        }
        on_main(app, crate::settings_applied);
    };
    set_limit(2);
    crate::network_cost::set(Some(true));
    let (source, source_held) = hold_in(4, "drop");
    for q in ["w1", "w2", "w3"] {
        let t = super::open(app, format!("{base}/page.html?{q}"));
        let _ = loaded(app, t, &format!("?{q}"));
    }
    on_main(app, move |x| x.state::<Tabs>().activate(x, a));
    let dropped = source_held && poll(|| !has_webview(app, source));
    let a_before = a_url();
    crate::network_cost::set(Some(false));
    let dropped_wakes = dropped
        && super::poll_for(std::time::Duration::from_secs(30), || {
            row("/big.bin?4").is_some_and(|d| d.status == DownloadStatus::Done)
        })
        && has_webview(app, source)
        && a_url() == a_before;
    set_limit(limit);
    crate::network_cost::set(None);
    crate::wifi_wait::check_every(30_000);
    if let Some(b) = before {
        let _ = save_settings(b);
    }
    let pass = waits && small_now && resumes && cancel && gone_fails && dropped_wakes;
    report(
        json!({"check": "wifiwait", "pass": pass, "paused": paused, "shown": shown,
        "waits": waits, "small_now": small_now, "resumes": resumes, "again": again,
        "menu": paused_menu, "cancel": cancel, "gone_fails": gone_fails, "dropped": dropped,
        "dropped_wakes": dropped_wakes}),
    );
    pass
}

/// P4 Task 15: Share diagnostics shows the report (versions, filter lists, the error log with an
/// address cut to its site, nothing visited), copies it and shares it.
fn diagnostics(app: &AppHandle, base: &str) -> bool {
    let logs = crate::core::dir().expect("core started").join("logs");
    let _ = std::fs::create_dir_all(&logs);
    let wrote = std::fs::write(
        logs.join("panic.log"),
        "panic in filters: https://private.example/secret/path failed\n",
    )
    .is_ok();
    let a = reset(app);
    let page = navigate(app, a, format!("{base}/page.html?visited")) && loaded(app, a, "?visited");
    let _ = on_main(app, move |x| {
        x.state::<Tabs>()
            .navigate(x, a, "ctbrowser://about/diagnostics")
    });
    let text = || {
        serde_json::from_str::<String>(&chrome_eval(
            app,
            "document.querySelector('ct-screen:not([hidden]) .diagnostics-report')?.textContent ?? ''",
        ))
        .unwrap_or_default()
    };
    let shown = poll(|| {
        let t = text();
        t.contains("CTBrowser")
            && t.contains("Filter lists")
            && t.contains("https://private.example/…")
    });
    let report_ok = wrote && shown && !text().contains("secret");
    let no_history = page && shown && !text().contains(base) && !text().contains("visited");
    let click = |selector: &str| {
        chrome_eval(
            app,
            format!(
                "(() => {{ document.querySelector('ct-screen:not([hidden]) .screen-tools {selector}').click(); return 1 }})()"
            ),
        )
    };
    let copies = super::recorded("clipboard").len();
    click(".button:not(.primary)");
    let copy = poll(|| {
        super::recorded("clipboard").len() > copies
            && super::recorded("clipboard")
                .last()
                .is_some_and(|c| c.contains("Filter lists"))
    }) && poll(|| note_text(app) == crate::i18n::tr("copied"));
    let share = if cfg!(target_os = "linux") {
        true
    } else {
        let shares = super::recorded("share").len();
        click(".button.primary");
        poll(|| {
            super::recorded("share").len() > shares
                && super::recorded("share")
                    .last()
                    .is_some_and(|s| s.contains("Error log"))
        })
    };
    // ⋮ › Report a broken site: the page's site on top, its whole address only while the switch is on,
    // and never in the screen's own address. A second page gets a report of its own.
    let switch = || {
        chrome_eval(
            app,
            "(() => { document.querySelector('ct-screen:not([hidden]) [role=switch]').click(); return 1 })()",
        )
    };
    let site = format!("Page {base}/…\n  blocked ");
    let of_page = |b: u32, query: &str| {
        let full = format!("{base}/page.html?{query}");
        if !(navigate(app, b, full.clone()) && loaded(app, b, &format!("?{query}"))) {
            return false;
        }
        menu(app, "report-site");
        let short = poll(|| text().starts_with(&site) && text().contains("Error log"))
            && !text().contains(query);
        switch();
        let whole = poll(|| text().starts_with(&format!("Page {full}\n")));
        switch();
        let again = poll(|| text().starts_with(&site)) && !text().contains(query);
        let own = snapshot(app)
            .tabs
            .iter()
            .any(|t| t.url.starts_with("ctbrowser://about/report/") && !t.url.contains(query));
        short && whole && again && own
    };
    let site_report = of_page(reset(app), "first-story")
        && on_main(app, |x| {
            x.state::<Tabs>().open(x, super::first(x), "", false)
        })
        .is_ok_and(|b| of_page(b, "second-story"));
    let pass = report_ok && no_history && copy && share && site_report;
    report(
        json!({"check": "diagnostics", "pass": pass, "report": report_ok, "no_history": no_history,
        "copy": copy, "share": share, "site_report": site_report}),
    );
    pass
}

/// P4 Task 13: the Dock icon's menu (macOS): New tab in the front window; with no window open,
/// New incognito tab in a new one.
fn dock(app: &AppHandle) -> bool {
    #[cfg(target_os = "macos")]
    {
        reset(app);
        let tr = crate::i18n::tr;
        let titles = on_main(app, |_| dock_titles());
        let want = vec![tr("new_tab"), tr("new_incognito_tab")];
        let titled = titles == want;
        let before = snapshot(app).tabs.len();
        let performed = on_main(app, |_| dock_perform(0));
        let new_tab = performed && poll(|| snapshot(app).tabs.len() == before + 1);
        for w in super::windows(app) {
            on_main(app, move |a| {
                a.get_window(&crate::window::label(w))
                    .map(|win| win.close())
            });
        }
        let closed = poll(|| super::windows(app).is_empty());
        let performed = closed && on_main(app, |_| dock_perform(1));
        let no_window = performed
            && poll(|| {
                super::windows(app).len() == 1 && snapshot(app).tabs.iter().any(|t| t.incognito)
            });
        let pass = titled && new_tab && no_window;
        report(
            json!({"check": "dock", "pass": pass, "titles": titles, "new_tab": new_tab,
            "closed": closed, "no_window": no_window}),
        );
        pass
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = app;
        report(json!({"check": "dock", "pass": true, "skipped": "macOS only"}));
        true
    }
}

/// The menu the Dock asks the app's delegate for (`applicationDockMenu:`), as the Dock does.
#[cfg(target_os = "macos")]
fn dock_menu() -> Option<objc2::rc::Retained<objc2_app_kit::NSMenu>> {
    use objc2::{msg_send, sel};
    let mtm = objc2::MainThreadMarker::new()?;
    let ns_app = objc2_app_kit::NSApplication::sharedApplication(mtm);
    let delegate = ns_app.delegate()?;
    let answers: bool =
        unsafe { msg_send![&*delegate, respondsToSelector: sel!(applicationDockMenu:)] };
    if !answers {
        return None;
    }
    unsafe { msg_send![&*delegate, applicationDockMenu: &*ns_app] }
}

#[cfg(target_os = "macos")]
fn dock_titles() -> Vec<String> {
    dock_menu().map_or_else(Vec::new, |menu| {
        menu.itemArray()
            .iter()
            .map(|i| i.title().to_string())
            .collect()
    })
}

/// Clicks item `index` of the Dock menu.
#[cfg(target_os = "macos")]
fn dock_perform(index: isize) -> bool {
    dock_menu().is_some_and(|menu| {
        let ok = index < menu.numberOfItems();
        if ok {
            menu.performActionForItemAtIndex(index);
        }
        ok
    })
}

/// P4 Task 12: the first run. The fresh data folder has onboarding_done false, so this mode's
/// first window opened the welcome page. Puts onboarding_done, the level and the engine back.
fn welcome(app: &AppHandle) -> bool {
    use ct_core::api::settings::{get_settings, save_settings};
    let booted = poll(|| {
        snapshot(app)
            .tabs
            .iter()
            .any(|t| t.url == "ctbrowser://welcome")
    });
    let a = reset(app);
    let before = get_settings().ok();
    if let Ok(mut s) = get_settings() {
        s.onboarding_done = false;
        let _ = save_settings(s);
    }
    let shows = crate::commands::first_url() == "ctbrowser://welcome"
        && on_main(app, move |x| {
            x.state::<Tabs>().show_screen(x, a, "ctbrowser://welcome")
        })
        .is_ok()
        && poll(|| {
            chrome_eval(
                app,
                "document.querySelectorAll('ct-screen .welcome-engine').length",
            ) == "6"
        });
    // Maximum and Bing, then Start browsing.
    chrome_eval(
        app,
        "(() => { document.querySelector('ct-screen [data-level=maximum]').click(); document.querySelector('ct-screen [data-engine=bing]').click(); document.querySelector('ct-screen .welcome-start').click(); return 1 })()",
    );
    let saved = poll(|| {
        get_settings().is_ok_and(|s| {
            s.onboarding_done && s.filter_preset == "maksimal" && s.search_engine == "bing"
        })
    });
    let start = saved
        && poll(|| chrome_eval(app, "!!document.querySelector('ct-screen .ntp-field')") == "true");
    let others_skip = crate::screens::first_page(false, Some("tabs")).is_empty();
    if let Some(b) = before {
        let preset = if b.filter_preset == "maksimal" {
            "Maksimal"
        } else {
            "Standar"
        };
        ct_core::platform::dispatch::call(
            "filters.setPreset",
            &json!({ "preset": preset }).to_string(),
        );
        if let Ok(mut s) = get_settings() {
            s.onboarding_done = b.onboarding_done;
            s.search_engine = b.search_engine;
            let _ = save_settings(s);
        }
    }
    let pass = booted && shows && start && others_skip;
    report(
        json!({"check": "welcome", "pass": pass, "booted": booted, "shows": shows,
        "saved": saved, "start": start, "others_skip": others_skip}),
    );
    pass
}

/// P4 Task 10: trackpad pinch zoom on every page webview, a woken one too. Puts the tab limit back.
fn pinch(app: &AppHandle, base: &str) -> bool {
    use ct_core::api::settings::{get_settings, save_settings};
    reset(app);
    let before = get_settings().map_or(0, |s| s.max_live_tabs);
    let set_limit = |n: u32| {
        if let Ok(mut s) = get_settings() {
            s.max_live_tabs = n;
            let _ = save_settings(s);
        }
        on_main(app, crate::settings_applied);
    };
    set_limit(2);
    let open = |q: &str| {
        let id = super::open(app, format!("{base}/page.html?{q}"));
        loaded(app, id, &format!("?{q}"));
        id
    };
    let first = open("p1");
    let page = poll(|| magnifies(app, first));
    for q in ["p2", "p3", "p4"] {
        open(q);
    }
    let dropped = poll(|| !has_webview(app, first));
    on_main(app, move |a| a.state::<Tabs>().activate(a, first));
    let woken = dropped
        && poll(|| has_webview(app, first))
        && loaded(app, first, "?p1")
        && poll(|| magnifies(app, first));
    set_limit(before);
    let pass = page && woken;
    report(
        json!({"check": "pinch", "pass": pass, "page": page, "dropped": dropped, "woken": woken}),
    );
    pass
}

/// Whether tab `id`'s page webview takes trackpad pinch zoom (macOS: allowsMagnification).
fn magnifies(app: &AppHandle, id: u32) -> bool {
    #[cfg(target_os = "macos")]
    {
        let Some(webview) = on_main(app, move |a| a.get_webview(&crate::tabs::label(id))) else {
            return false;
        };
        let (tx, rx) = std::sync::mpsc::channel();
        let _ = webview.with_webview(move |p| unsafe {
            let web_view: &objc2_web_kit::WKWebView = &*p.inner().cast();
            let _ = tx.send(web_view.allowsMagnification());
        });
        rx.recv_timeout(std::time::Duration::from_secs(5))
            .unwrap_or(false)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (app, id);
        true
    }
}

/// P4 Task 6: tabs kept in memory, at 2. The oldest background tabs lose their webviews and keep
/// their titles; a dropped tab loads again when picked; a page that asks before it is left and a
/// page playing sound keep theirs; Settings shows the row with its 20 choices.
fn memory(app: &AppHandle, base: &str) -> bool {
    use ct_core::api::settings::{get_settings, save_settings};
    let blank = reset(app);
    let before = get_settings().map_or(0, |s| s.max_live_tabs);
    let set_limit = |n: u32| {
        if let Ok(mut s) = get_settings() {
            s.max_live_tabs = n;
            let _ = save_settings(s);
        }
        on_main(app, crate::settings_applied);
    };
    set_limit(2);
    let titled = |id: u32| tab(app, id).is_some_and(|t| t.title == "Page");
    let open = |q: &str| {
        let id = super::open(app, format!("{base}/page.html?{q}"));
        loaded(app, id, &format!("?{q}"));
        poll(|| titled(id));
        id
    };
    let ids: Vec<u32> = ["m1", "m2", "m3", "m4"].iter().map(|q| open(q)).collect();
    let drops_oldest = poll(|| !has_webview(app, ids[0]) && !has_webview(app, ids[1]))
        && has_webview(app, ids[2])
        && has_webview(app, ids[3])
        && titled(ids[0])
        && titled(ids[1]);
    // Picked again, a dropped tab gets its page back.
    let first = ids[0];
    on_main(app, move |a| a.state::<Tabs>().activate(a, first));
    let wakes =
        poll(|| has_webview(app, first)) && loaded(app, first, "?m1") && poll(|| titled(first));
    // Closing the active tab, or dragging a dropped one: the tab that shows next gets its page,
    // though the limit had dropped it (final review, Important 1).
    let last = ids[3];
    on_main(app, move |a| a.state::<Tabs>().activate(a, last));
    let _ = poll(|| has_webview(app, last));
    let _ = on_main(app, move |a| a.state::<Tabs>().close(a, last));
    let shown = ids[..3]
        .iter()
        .copied()
        .find(|&id| on_main(app, move |a| a.state::<Tabs>().is_active(id)));
    let close_wakes = shown.is_some_and(|id| poll(|| has_webview(app, id)));
    let dropped = ids[..3].iter().copied().find(|&id| !has_webview(app, id));
    let drag_wakes = dropped.is_some_and(|id| {
        on_main(app, move |a| a.state::<Tabs>().move_tab(a, id, 0));
        poll(|| has_webview(app, id))
    });
    // A page that asks before it is left keeps its webview past the limit.
    let guard = super::open(app, format!("{base}/guard.html"));
    let guarded = loaded(app, guard, "/guard.html")
        && poll(|| on_main(app, move |a| a.state::<Tabs>().is_guarded(guard)));
    for q in ["m5", "m6", "m7"] {
        open(q);
    }
    let guarded_kept = guarded && has_webview(app, guard);
    // So does a page playing sound.
    let sound = super::open(app, format!("{base}/audio.html"));
    let playing = loaded(app, sound, "/audio.html")
        && poll(|| super::document_at(app, sound, "/audio.html"))
        && {
            tab_eval(
                app,
                sound,
                "a.volume = 0.05; a.play().then(() => 1, () => 0)",
            );
            poll(|| tab(app, sound).is_some_and(|t| t.audible))
        };
    for q in ["m8", "m9", "m10"] {
        open(q);
    }
    let audible_kept = playing && has_webview(app, sound);
    if has_webview(app, sound) {
        tab_eval(app, sound, "a.pause(); 1");
    }
    // So does a page whose download is on its way: its webview going would lose the download
    // (final review, Important 2).
    let ask = get_settings().map(|s| s.download_ask).unwrap_or(true);
    set_bool("download_ask", false);
    let dl = super::open(app, format!("{base}/download-slow.html"));
    let started = loaded(app, dl, "/download-slow.html")
        && poll(|| super::document_at(app, dl, "/download-slow.html"))
        && {
            tab_eval(app, dl, "document.getElementById('file').click(); 1");
            poll(|| !crate::downloads::running_bytes().is_empty())
        };
    for q in ["m11", "m12", "m13"] {
        open(q);
    }
    let downloading_kept = started && has_webview(app, dl);
    let download_done = started
        && super::poll_for(std::time::Duration::from_secs(15), || {
            crate::downloads::running_bytes().is_empty()
        });
    set_bool("download_ask", ask);
    // The download modes count on slow-check.bin being new.
    if let Ok(dir) = std::env::var("CT_DESKTOP_DOWNLOADS") {
        let _ = std::fs::remove_file(std::path::Path::new(&dir).join("slow-check.bin"));
    }
    // Settings › Tabs and browsing: the row, Automatic then 2 to 20.
    let _ = on_main(app, move |a| {
        a.state::<Tabs>()
            .navigate(a, blank, "ctbrowser://settings/tabs")
    });
    on_main(app, move |a| a.state::<Tabs>().activate(a, blank));
    let label = serde_json::to_string(&crate::i18n::tr("tabs_kept_in_memory")).unwrap_or_default();
    let setting_row = poll(|| {
        chrome_eval(
            app,
            format!(
                "[...document.querySelectorAll('select')].find((s) => s.getAttribute('aria-label') === {label})?.options.length ?? 0"
            ),
        ) == "20"
    });
    set_limit(before);
    let pass = drops_oldest
        && wakes
        && close_wakes
        && drag_wakes
        && guarded_kept
        && audible_kept
        && downloading_kept
        && download_done
        && setting_row;
    report(
        json!({"check": "memory", "pass": pass, "drops_oldest": drops_oldest, "wakes": wakes,
        "close_wakes": close_wakes, "drag_wakes": drag_wakes,
        "downloading_kept": downloading_kept, "download_done": download_done,
        "guarded_kept": guarded_kept, "audible_kept": audible_kept, "setting_row": setting_row}),
    );
    pass
}

/// The strip's New tab label, or "" while the chrome reloads.
fn new_tab_label(app: &AppHandle) -> String {
    let v = chrome_eval(
        app,
        "document.querySelector('ct-tabstrip .new-tab')?.getAttribute('aria-label') ?? ''",
    );
    serde_json::from_str(&v).unwrap_or_default()
}

/// Whether the app menu has a submenu titled `title`.
fn menu_has(app: &AppHandle, title: String) -> bool {
    on_main(app, move |a| {
        // Off the Mac there is no menu bar: the ⋮ menu, made anew each time it opens, has the entry.
        #[cfg(target_os = "macos")]
        let menu = a.menu();
        #[cfg(not(target_os = "macos"))]
        let menu = crate::menu::page_menu(a, None, false).ok();
        menu.and_then(|m| m.items().ok()).is_some_and(|items| {
            items.iter().any(|i| match i {
                tauri::menu::MenuItemKind::Submenu(s) => s.text().is_ok_and(|t| t == title),
                tauri::menu::MenuItemKind::MenuItem(m) => m.text().is_ok_and(|t| t == title),
                _ => false,
            })
        })
    })
}

/// P4 Task 8: Homepage and the ⌂ button. Puts the homepage back.
fn home(app: &AppHandle, base: &str) -> bool {
    use ct_core::api::settings::{get_settings, save_settings};
    let a = reset(app);
    let before = get_settings().ok();
    let stored = || get_settings().map(|s| s.homepage).unwrap_or_default();
    let set_home = |home: String| {
        get_settings().is_ok_and(|mut s| {
            s.homepage = home;
            save_settings(s).is_ok()
        })
    };
    let labels = serde_json::to_string(&(
        crate::i18n::tr("home"),
        crate::i18n::tr("reload"),
        crate::i18n::tr("stop_loading"),
    ))
    .unwrap_or_default();
    let click_home = |app: &AppHandle| {
        chrome_eval(
            app,
            format!(
                "(() => {{ const [home] = {labels}; [...document.querySelectorAll('ct-toolbar button')].find(b => b.getAttribute('aria-label') === home).click(); return 1 }})()"
            ),
        )
    };
    // ⌂ right after Reload, before the omnibox.
    let button_place = chrome_eval(
        app,
        format!(
            "(() => {{ const [home, reload, stop] = {labels}; const kids = [...document.querySelector('ct-toolbar').children]; const i = kids.findIndex(k => k.getAttribute('aria-label') === home); return i > 0 && [reload, stop].includes(kids[i - 1].getAttribute('aria-label')) && kids[i + 1]?.tagName === 'FORM' }})()"
        ),
    ) == "true";
    // An address: ⌂ loads it in this tab.
    let page =
        crate::commands::homepage_value(&format!("{base}/page.html?home")).unwrap_or_default();
    let to_page = set_home(page.clone())
        && navigate(app, a, format!("{base}/find.html"))
        && loaded(app, a, "/find.html")
        && click_home(app) == "1"
        && poll(|| tab(app, a).is_some_and(|t| t.url == page && !t.loading));
    // None: ⌂ shows the new tab page.
    let to_newtab = set_home(String::new())
        && click_home(app) == "1"
        && poll(|| chrome_eval(app, "!!document.querySelector('ct-screen .ntp-field')") == "true");
    // The row: an address without http(s) is refused with the alert; a web address is kept.
    let _ = on_main(app, move |x| {
        x.state::<Tabs>()
            .show_screen(x, a, "ctbrowser://settings/tabs")
    });
    let field = "document.querySelector('ct-screen .field-row.titled .field')";
    let typed = |app: &AppHandle, text: &str| {
        chrome_eval(
            app,
            format!(
                "(() => {{ const f = {field}; f.value = {}; f.dispatchEvent(new KeyboardEvent('keydown', {{ key: 'Enter' }})); return 1 }})()",
                serde_json::to_string(text).unwrap_or_default()
            ),
        )
    };
    let alert = "document.querySelector('ct-screen .field-row.titled .problem[role=alert]')?.hidden === false";
    let bad_address = poll(|| chrome_eval(app, format!("!!{field}")) == "true")
        && typed(app, "example.com") == "1"
        && poll(|| chrome_eval(app, alert) == "true")
        && stored().is_empty();
    let saved = typed(app, &format!("{base}/page.html?typed")) == "1"
        && poll(|| stored().ends_with("/page.html?typed"))
        && chrome_eval(app, alert) == "false";
    if let Some(b) = before {
        let _ = save_settings(b);
    }
    let pass = button_place && to_page && to_newtab && bad_address && saved;
    report(
        json!({"check": "home", "pass": pass, "button_place": button_place,
        "to_page": to_page, "to_newtab": to_newtab, "bad_address": bad_address, "saved": saved}),
    );
    pass
}

/// P4 Task 7: Settings › Appearance. Dark and light reach the chrome and the pages; a language
/// draws the chrome and the app menu again in it; a tag the core cannot take is refused, and one
/// we have no text for shows English.
fn appearance(app: &AppHandle, base: &str) -> bool {
    use ct_core::api::settings::{get_settings, save_settings};
    let blank = reset(app);
    let before = get_settings().ok();
    let save = |f: &dyn Fn(&mut ct_core::domain::model::Settings)| {
        let saved = get_settings().map(|mut s| {
            f(&mut s);
            save_settings(s)
        });
        on_main(app, crate::settings_applied);
        matches!(saved, Ok(Ok(_)))
    };
    let page =
        navigate(app, blank, format!("{base}/page.html")) && loaded(app, blank, "/page.html");
    let dark_js = "matchMedia('(prefers-color-scheme: dark)').matches";
    let both =
        |want: &str| chrome_eval(app, dark_js) == want && tab_eval(app, blank, dark_js) == want;
    save(&|s| s.theme = "dark".into());
    let dark = page && poll(|| both("true"));
    save(&|s| s.theme = "light".into());
    let light = page && poll(|| both("false"));
    // Indonesian: the chrome reloads with it, and the app menu is drawn again.
    let id: std::collections::HashMap<String, String> =
        serde_json::from_str(include_str!("../../../ui/i18n/id.json")).unwrap_or_default();
    let en: std::collections::HashMap<String, String> =
        serde_json::from_str(include_str!("../../../ui/i18n/en.json")).unwrap_or_default();
    let said = |m: &std::collections::HashMap<String, String>, k: &str| {
        m.get(k).cloned().unwrap_or_default()
    };
    save(&|s| s.language = "id".into());
    let language =
        poll(|| new_tab_label(app) == said(&id, "new_tab")) && menu_has(app, said(&id, "history"));
    // A tag the core cannot take is refused; one we have no text for shows English.
    let refused = !save(&|s| s.language = "x y".into());
    save(&|s| s.language = "xx".into());
    let fallback = refused
        && poll(|| new_tab_label(app) == said(&en, "new_tab"))
        && menu_has(app, said(&en, "history"));
    if let Some(b) = before {
        let _ = save_settings(b);
        on_main(app, crate::settings_applied);
    }
    let pass = dark && light && language && fallback;
    report(
        json!({"check": "appearance", "pass": pass, "dark": dark, "light": light,
        "language": language, "fallback": fallback, "refused": refused}),
    );
    pass
}
