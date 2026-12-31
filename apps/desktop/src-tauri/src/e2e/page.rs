//! P2 modes (docs/superpowers/plans/2026-12-09-desktop-p2-page.md): page features. What would
//! reach the owner's system is read from `super::recorded`.
use serde_json::json;
use tauri::{AppHandle, Manager};

use super::{
    chrome_eval, first, fixture, on_main, open, overlay_eval, poll, poll_for, report, reset,
    screen_text, seen, select_value, set_select, tab_eval,
};
use crate::tabs::Tabs;

/// The mode's result, or None for a mode this file does not have.
pub fn run(app: &AppHandle, mode: &str, base: &str, log: &fixture::Log) -> Option<bool> {
    Some(match mode {
        "share" => share(app, base),
        "shortcut" => shortcut(app, base),
        "voice" => voice(app, base),
        "reading" => reading(app, base),
        "pagemenu" => pagemenu(app, base),
        "status" => status(app, base),
        "signin" => signin(app, base),
        "permission" => permission(app, base),
        "camera" => camera(app, base),
        "applinks" => applinks(app, base),
        "offline" => offline(app, base, log),
        "reader" => reader(app, base),
        "source" => source(app, base, log),
        "sitepolicy" => sitepolicy(app, base),
        "sitemedia" => sitemedia(app, base),
        "datasaver" => datasaver(app, base, log),
        "savertaps" => savertaps(app, base, log),
        "imagebox" => imagebox(app, base, log),
        "httpsfirst" => httpsfirst(app, base),
        "privacysignals" => privacysignals(app, base),
        "privacyreport" => privacyreport(app, base, log),
        "picker" => picker(app, base),
        _ => return None,
    })
}

fn tab(app: &AppHandle, id: u32) -> Option<crate::tablist::TabInfo> {
    on_main(app, move |a| a.state::<Tabs>().tab(id))
}

fn loaded(app: &AppHandle, id: u32, suffix: &str) -> bool {
    poll(|| tab(app, id).is_some_and(|t| t.url.ends_with(suffix) && !t.loading))
}

fn navigate(app: &AppHandle, id: u32, url: String) -> bool {
    on_main(app, move |a| a.state::<Tabs>().navigate(a, id, &url)).is_ok()
}

fn menu(app: &AppHandle, id: &'static str) {
    on_main(app, move |a| crate::menu::run(a, id));
}

/// The record that Share leaves: the picker's items, or Linux's copied link.
fn shared() -> Vec<String> {
    let kind = if cfg!(target_os = "linux") {
        "clipboard"
    } else {
        "share"
    };
    super::recorded(kind)
}

/// P4 Task 9: the toolbar button before ⋮ (Share; New tab and Bookmark show none). Puts
/// toolbar_shortcut back.
fn shortcut(app: &AppHandle, base: &str) -> bool {
    use ct_core::api::settings::{get_settings, save_settings};
    let a = reset(app);
    let before = get_settings().ok();
    let set = |v: &str| {
        let ok = get_settings().is_ok_and(|mut s| {
            s.toolbar_shortcut = v.into();
            save_settings(s).is_ok()
        });
        super::applied(app);
        ok
    };
    let url = format!("{base}/page.html");
    let page = navigate(app, a, url.clone()) && loaded(app, a, "/page.html");
    let more = serde_json::to_string(&crate::i18n::tr("more_options")).unwrap_or_default();
    // Then the avatar of the profile, then ⋮.
    let placed = || {
        chrome_eval(
            app,
            format!(
                "(() => {{ const b = document.querySelector('ct-toolbar .shortcut'); const p = b?.nextElementSibling; return !!p && !b.hidden && p.classList.contains('profile-button') && p.nextElementSibling?.getAttribute('aria-label') === {more} }})()"
            ),
        ) == "true"
    };
    let count = shared().len();
    let share = set("share")
        && page
        && poll(placed)
        && chrome_eval(
            app,
            "(() => { document.querySelector('ct-toolbar .shortcut').click(); return 1 })()",
        ) == "1"
        && poll(|| shared().len() > count && shared().last() == Some(&url));
    let default_none = set("new_tab")
        && poll(|| {
            chrome_eval(
                app,
                "document.querySelector('ct-toolbar .shortcut')?.hidden === true",
            ) == "true"
        });
    // A stored Bookmark reads as None in Settings › Appearance.
    let stored = set("bookmark");
    let _ = on_main(app, move |x| {
        x.state::<Tabs>()
            .show_screen(x, a, "ctbrowser://settings/appearance")
    });
    let want = serde_json::to_string(&(crate::i18n::tr("toolbar_button"), crate::i18n::tr("none")))
        .unwrap_or_default();
    let rows = || {
        let v = chrome_eval(
            app,
            "JSON.stringify([...document.querySelectorAll('ct-screen .row')].map(r => [r.querySelector('.row-title')?.textContent, r.querySelector('select')?.selectedOptions[0]?.textContent]))",
        );
        serde_json::from_str::<String>(&v).unwrap_or(v)
    };
    let row = stored && poll(|| rows().contains(&want));
    if let Some(b) = before {
        let _ = save_settings(b);
        super::applied(app);
    }
    let pass = share && default_none && row;
    report(json!({"check": "shortcut", "pass": pass, "share": share,
        "default_none": default_none, "row": row, "rows": rows()}));
    pass
}

/// P4 Task 16: voice search, which in this mode of the e2e build hears "hello world": the mic in
/// the omnibox and on the new tab page, what it hears in the omnibox with nothing loaded until
/// Enter, and Voice search as the toolbar button (Settings › Appearance; put back).
fn voice(app: &AppHandle, base: &str) -> bool {
    let a = reset(app);
    let before = ct_core::api::settings::get_settings()
        .map(|s| s.toolbar_shortcut)
        .unwrap_or_default();
    let mic = "document.querySelector('ct-toolbar .omnibox .omni-icon[aria-pressed]')";
    let available = poll(|| chrome_eval(app, format!("{mic}?.hidden === false")) == "true");
    let new_tab = poll(|| {
        chrome_eval(
            app,
            "!!document.querySelector('ct-screen:not([hidden]) .ntp-mic')",
        ) == "true"
    });
    let url = format!("{base}/page.html");
    let page = navigate(app, a, url.clone()) && loaded(app, a, "/page.html");
    let value = || {
        serde_json::from_str::<String>(&chrome_eval(
            app,
            "document.querySelector('ct-toolbar .address').value",
        ))
        .unwrap_or_default()
    };
    let asked = super::recorded("voice").len();
    chrome_eval(app, format!("(() => {{ {mic}.click(); return 1 }})()"));
    let heard = page
        && poll(|| super::recorded("voice").len() > asked && value() == "hello world")
        && poll(|| chrome_eval(app, format!("{mic}.getAttribute('aria-pressed')")) == "\"false\"");
    std::thread::sleep(std::time::Duration::from_millis(500));
    let types = heard && tab(app, a).is_some_and(|t| t.url == url) && value() == "hello world";
    chrome_eval(
        app,
        "(() => { const f = document.querySelector('ct-toolbar .address'); f.dispatchEvent(new KeyboardEvent('keydown', {key: 'Escape', bubbles: true})); return 1 })()",
    );
    // Settings › Appearance offers Voice search; picking it puts the mic on the toolbar.
    let _ = on_main(app, move |x| {
        x.state::<Tabs>()
            .show_screen(x, a, "ctbrowser://settings/appearance")
    });
    let pick = |v: &str| {
        chrome_eval(
            app,
            format!(
                "(() => {{ const s = [...document.querySelectorAll('ct-screen select')].find(s => s.querySelector('option[value=\"voice\"]')); if (!s) return false; s.value = {v:?}; s.dispatchEvent(new Event('change')); return true }})()"
            ),
        ) == "true"
    };
    let offered = poll(|| pick("voice"));
    let shortcut = offered
        && poll(|| {
            chrome_eval(
                app,
                "(() => { const b = document.querySelector('ct-toolbar .shortcut'); return !!b && !b.hidden && b.getAttribute('aria-pressed') === 'false' })()",
            ) == "true"
        });
    let put_back = ct_core::api::settings::get_settings().is_ok_and(|mut s| {
        s.toolbar_shortcut = before;
        ct_core::api::settings::save_settings(s).is_ok()
    });
    super::applied(app);
    let pass = available && new_tab && types && shortcut && put_back;
    report(
        json!({"check": "voice", "pass": pass, "available": available, "new_tab": new_tab,
        "heard": heard, "types": types, "shortcut": shortcut, "put_back": put_back}),
    );
    pass
}

/// P4 Task 11: the Reading list. ⋮ Add to reading list, unread first, opening marks read, the row
/// menu, the link menu's Read later. Deletes every item it adds.
fn reading(app: &AppHandle, base: &str) -> bool {
    use crate::page_menu::Action;
    use ct_core::api::bookmarks as bm;
    let a = reset(app);
    let w = first(app);
    let tr = crate::i18n::tr;
    let item = |url: &str| {
        bm::list_reading_list()
            .unwrap_or_default()
            .into_iter()
            .find(|n| n.url.as_deref() == Some(url))
    };
    let one = format!("{base}/page.html?r1");
    let two = format!("{base}/page.html?r2");
    let link = format!("{base}/page.html");
    // ⋮ Add to reading list on a page: unread, and the note says so.
    let menu_adds = navigate(app, a, one.clone())
        && loaded(app, a, "?r1")
        && {
            menu(app, "add-reading");
            poll(|| item(&one).is_some_and(|n| n.unread))
        }
        && poll(|| note_text(app).starts_with(&tr("added_to_reading_list")));
    // Two items, the first read: the screen lists the unread one first.
    let second = bm::add_to_reading_list(two.clone(), "Reading two".into()).is_ok();
    if let Some(n) = item(&one) {
        let _ = bm::set_read(n.id, true);
    }
    let first_title = item(&one).map(|n| n.title).unwrap_or_default();
    let show = |app: &AppHandle| {
        let _ = on_main(app, move |x| {
            x.state::<Tabs>()
                .show_screen(x, a, "ctbrowser://bookmarks/reading")
        });
    };
    show(app);
    let rows = |app: &AppHandle| {
        let v = chrome_eval(
            app,
            "JSON.stringify([...document.querySelectorAll('ct-screen .reading-row')].map(r => [r.querySelector('.row-title').textContent, !!r.querySelector('.unread-dot')]))",
        );
        let v = serde_json::from_str::<String>(&v).unwrap_or(v);
        serde_json::from_str::<Vec<(String, bool)>>(&v).unwrap_or_default()
    };
    let order = second
        && poll(|| {
            let r = rows(app);
            let at = |t: &str, dot: bool| r.iter().position(|x| x.0 == t && x.1 == dot);
            matches!((at("Reading two", true), at(&first_title, false)), (Some(i), Some(j)) if i < j)
        });
    // Clicking the unread row opens its page in this tab and marks it read.
    let click_row = |app: &AppHandle, title: &str| {
        chrome_eval(
            app,
            format!(
                "(() => {{ const r = [...document.querySelectorAll('ct-screen .reading-row')].find(r => r.querySelector('.row-title').textContent === {}); r.querySelector('{}').click(); return 1 }})()",
                serde_json::to_string(title).unwrap_or_default(),
                "button.row"
            ),
        ) == "1"
    };
    let open_marks_read = order
        && click_row(app, "Reading two")
        && loaded(app, a, "?r2")
        && poll(|| item(&two).is_some_and(|n| !n.unread));
    // The row menu: Mark as unread, then Delete.
    let menu_of = |app: &AppHandle| {
        let before = super::recorded("screenmenu").len();
        chrome_eval(
            app,
            "(() => { const r = [...document.querySelectorAll('ct-screen .reading-row')].find(r => r.querySelector('.row-title').textContent === 'Reading two'); r.querySelector('.row-more').click(); return 1 })()",
        ) == "1"
            && poll(|| super::recorded("screenmenu").len() > before)
    };
    let pick = |app: &AppHandle, label: String| {
        let last = super::recorded("screenmenu")
            .last()
            .cloned()
            .unwrap_or_default();
        let Some(i) = last.split('|').position(|l| l == label) else {
            return false;
        };
        on_main(app, move |x| crate::menu::screen_menu_pick(x, i));
        true
    };
    show(app);
    let row_menu = open_marks_read
        && poll(|| rows(app).iter().any(|r| r.0 == "Reading two"))
        && menu_of(app)
        && pick(app, tr("mark_as_unread"))
        && poll(|| item(&two).is_some_and(|n| n.unread))
        && poll(|| rows(app).iter().any(|r| r.0 == "Reading two" && r.1))
        && menu_of(app)
        && pick(app, tr("delete"))
        && poll(|| item(&two).is_none());
    // The link menu's Read later adds the link.
    let linked = navigate(app, a, format!("{base}/menu.html"))
        && loaded(app, a, "/menu.html")
        && {
            after_gate();
            let before = menus().len();
            right_click(app, a, "#link");
            poll(|| menus().len() > before)
        }
        && {
            page_action(app, w, a, Action::ReadLater);
            poll(|| item(&link).is_some())
        };
    for url in [&one, &two, &link] {
        if let Some(n) = item(url) {
            let _ = bm::delete_bookmark(n.id);
        }
    }
    let pass = menu_adds && order && open_marks_read && row_menu && linked;
    report(
        json!({"check": "reading", "pass": pass, "menu_adds": menu_adds, "order": order,
        "open_marks_read": open_marks_read, "row_menu": row_menu, "link": linked, "rows": rows(app)}),
    );
    pass
}

/// Share from the ⋮ menu and from the "This page" card; a screen tab shares nothing.
fn share(app: &AppHandle, base: &str) -> bool {
    let a = reset(app);
    let w = super::first(app);
    let url = format!("{base}/page.html");
    let page = navigate(app, a, url.clone()) && loaded(app, a, "/page.html");
    menu(app, "share");
    let from_menu = poll(|| shared().last() == Some(&url));
    // The card: focus the omnibox on the page, then its Share button in the overlay.
    super::focus_address(app);
    let card = poll(|| {
        super::overlay_eval(app, w, "!!document.querySelector('.suggest-row.page')") == "true"
    });
    let shown = crate::overlay::shown(w);
    super::overlay_eval(
        app,
        w,
        "(() => { document.querySelectorAll('.suggest-row.page .icon-button')[1].click(); return 1 })()",
    );
    let from_card = poll(|| shared().len() >= 2 && shared().last() == Some(&url));
    let count = shared().len();
    menu(app, "settings");
    // Settings opens in a tab of its own (the page's tab is not blank).
    let screen = poll(|| {
        super::snapshot(app)
            .active
            .and_then(|id| tab(app, id))
            .is_some_and(|t| t.url.starts_with("ctbrowser://"))
    });
    menu(app, "share");
    std::thread::sleep(std::time::Duration::from_millis(300));
    let none_for_screen = shared().len() == count;
    let pass = page && from_menu && card && from_card && screen && none_for_screen;
    report(
        json!({"check": "share", "pass": pass, "page": page, "from_menu": from_menu,
        "card": card, "shown": shown, "from_card": from_card, "screen": screen, "none_for_screen": none_for_screen}),
    );
    pass
}

/// A right click (a `contextmenu` event) in the middle of `selector` in tab `id`.
pub(super) fn right_click(app: &AppHandle, id: u32, selector: &str) {
    let js = format!(
        "(() => {{ const e = document.querySelector({sel}); const r = e.getBoundingClientRect(); \
         e.dispatchEvent(new MouseEvent('contextmenu', {{bubbles: true, cancelable: true, \
         clientX: r.left + r.width / 2, clientY: r.top + r.height / 2}})); return 1 }})()",
        sel = serde_json::to_string(selector).unwrap()
    );
    super::tab_eval(app, id, js);
}

pub(super) fn menus() -> Vec<String> {
    super::recorded("pagemenu")
}

/// Past the 500 ms between two menus of a tab.
fn after_gate() {
    std::thread::sleep(std::time::Duration::from_millis(600));
}

pub(super) fn page_action(app: &AppHandle, w: u32, id: u32, action: crate::page_menu::Action) {
    on_main(app, move |a| {
        crate::menu::page_menu_action(a, w, id, action)
    });
}

/// The note and its button's label, as `text|label`.
fn note_text(app: &AppHandle) -> String {
    let v = chrome_eval(
        app,
        "(() => { const b = document.querySelector('ct-toolbar'); const a = b.querySelector('.note-action'); return b.querySelector('.message').textContent + '|' + (a && !a.hidden ? a.textContent : ''); })()",
    );
    serde_json::from_str(&v).unwrap_or_default()
}

/// P2 Task 2: the page's own menu for a link, a mail link and selected text; none where the page
/// or a field has its own; Open in new tab, Copy link, Block link; one menu per 500 ms.
fn pagemenu(app: &AppHandle, base: &str) -> bool {
    use crate::page_menu::Action;
    let a = reset(app);
    let w = super::first(app);
    let url = format!("{base}/menu.html");
    let page = navigate(app, a, url) && loaded(app, a, "/menu.html");
    let count = |n: usize| poll(|| menus().len() == n);
    let last = || menus().last().cloned().unwrap_or_default();
    right_click(app, a, "#link");
    let link_rows = count(1)
        && last()
            == "OpenNewTab|ReadLater|OpenIncognito|CopyLink|CopyLinkText|DownloadLink|ShareLink|BlockLink";
    // Open in new tab: right after this one, not shown; the note offers Switch.
    page_action(app, w, a, Action::OpenNewTab);
    let opened = poll(|| super::snapshot(app).tabs.len() == 2);
    let snap = super::snapshot(app);
    let behind = snap.active == Some(a)
        && snap
            .tabs
            .get(1)
            .is_some_and(|t| t.url.ends_with("/page.html"));
    let note = poll(|| note_text(app).ends_with(&format!("|{}", crate::i18n::tr("switch_to_tab"))));
    page_action(app, w, a, Action::CopyLink);
    let copied = poll(|| super::recorded("clipboard").last() == Some(&format!("{base}/page.html")));
    let rule = format!("|{base}/page.html|$document,subdocument");
    page_action(app, w, a, Action::BlockLink);
    let has_rule =
        || ct_core::api::adblock::my_filters().is_ok_and(|f| f.text.lines().any(|l| l == rule));
    let blocked = poll(has_rule);
    let _ = ct_core::api::adblock::remove_my_filter(rule.clone());
    on_main(app, |a| {
        if let Some(dir) = crate::core::dir() {
            let _ = a.state::<crate::Shell>().engine.refresh(&dir);
        }
    });
    let removed = !has_rule();
    after_gate();
    right_click(app, a, "#mail");
    let mail_rows = count(2) && last() == "CopyLink|CopyLinkText";
    page_action(app, w, a, Action::CopyLink);
    let mail_copied =
        poll(|| super::recorded("clipboard").last().map(String::as_str) == Some("a@b.c"));
    after_gate();
    super::tab_eval(
        app,
        a,
        "(() => { const r = document.createRange(); r.selectNodeContents(document.querySelector('#sel')); getSelection().removeAllRanges(); getSelection().addRange(r); return 1 })()",
    );
    right_click(app, a, "#sel");
    let selection_rows = count(3) && last() == "CopySelection|SearchSelection";
    page_action(app, w, a, Action::CopySelection);
    let selection_copied = poll(|| {
        super::recorded("clipboard").last().map(String::as_str) == Some("Some words to select")
    });
    after_gate();
    super::tab_eval(app, a, "getSelection().removeAllRanges(); 1");
    right_click(app, a, "#own");
    right_click(app, a, "#field");
    std::thread::sleep(std::time::Duration::from_millis(400));
    let none_for_own = menus().len() == 3;
    after_gate();
    right_click(app, a, "#link");
    right_click(app, a, "#link");
    let gated = count(4) && {
        std::thread::sleep(std::time::Duration::from_millis(400));
        menus().len() == 4
    };
    let (images, image_report) = page_menu_images(app, base, w, a);
    let pass = images
        && page
        && link_rows
        && opened
        && behind
        && note
        && copied
        && blocked
        && removed
        && mail_rows
        && mail_copied
        && selection_rows
        && selection_copied
        && none_for_own
        && gated;
    report(
        json!({"check": "pagemenu", "pass": pass, "page": page, "link_rows": link_rows,
        "menus": menus(), "opened": opened, "behind": behind, "note": note, "note_text": note_text(app),
        "copied": copied, "blocked": blocked, "removed": removed, "mail_rows": mail_rows,
        "mail_copied": mail_copied, "selection_rows": selection_rows,
        "selection_copied": selection_copied, "none_for_own": none_for_own, "gated": gated,
        "images": image_report}),
    );
    pass
}

/// P2 Task 3: the rows of an image and of a linked image (Google's image search on), then
/// Download image, Copy image, Search image and Share image.
fn page_menu_images(app: &AppHandle, base: &str, w: u32, a: u32) -> (bool, serde_json::Value) {
    use crate::page_menu::Action;
    let saved = ct_core::api::settings::get_settings().ok();
    if let Some(mut s) = saved.clone() {
        s.download_ask = false;
        s.search_engine = "google".into();
        let _ = ct_core::api::settings::save_settings(s);
    }
    let src = format!("{base}/ok.png");
    let q: String = url::form_urlencoded::byte_serialize(src.as_bytes()).collect();
    let lens = format!("https://lens.google.com/uploadbyurl?url={q}");
    let share = if cfg!(target_os = "linux") {
        ""
    } else {
        "ShareImage|"
    };
    let image = format!("OpenImage|DownloadImage|CopyImage|{share}SearchImage({lens:?})");
    let before = menus().len();
    after_gate();
    right_click(app, a, "#limg");
    let linked = poll(|| menus().len() == before + 1)
        && menus().last().cloned().unwrap_or_default()
            == format!(
                "OpenNewTab|ReadLater|OpenIncognito|CopyLink|DownloadLink|ShareLink|{image}|BlockLink"
            );
    after_gate();
    right_click(app, a, "#img");
    let plain = poll(|| menus().len() == before + 2)
        && menus().last().cloned().unwrap_or_default() == image;
    // Download image: into the e2e Downloads folder, Done in the core.
    let dir = std::path::PathBuf::from(std::env::var("CT_DESKTOP_DOWNLOADS").unwrap_or_default());
    page_action(app, w, a, Action::DownloadImage);
    let downloaded = poll(|| {
        ct_core::api::downloads::list_downloads(None)
            .unwrap_or_default()
            .iter()
            .any(|d| {
                d.file_name == "ok.png"
                    && d.status == ct_core::domain::model::DownloadStatus::Done
                    && d.local_uri.as_deref() == Some(dir.join("ok.png").to_string_lossy().as_ref())
            })
    }) && std::fs::read(dir.join("ok.png")).ok().as_deref() == Some(fixture::PNG);
    if !downloaded {
        let rows = ct_core::api::downloads::list_downloads(None).unwrap_or_default();
        eprintln!("download image: into {dir:?}, now {:?}", rows.first());
        for f in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            eprintln!("  {:?} {:?}", f.file_name(), f.metadata().map(|m| m.len()));
        }
    }
    page_action(app, w, a, Action::CopyImage);
    let copied = poll(|| {
        super::recorded("clipboard-image")
            .last()
            .map(String::as_str)
            == Some("image/png")
    });
    // Search image: a tab behind on Google Lens, closed at once (the e2e loads no Google page).
    page_action(app, w, a, Action::SearchImage(lens.clone()));
    let lens_tab = || {
        super::snapshot(app)
            .tabs
            .iter()
            .find(|t| t.url == lens)
            .map(|t| t.id)
    };
    let searched = poll(|| lens_tab().is_some()) && super::snapshot(app).active == Some(a);
    if let Some(id) = lens_tab() {
        let _ = on_main(app, move |x| x.state::<Tabs>().close(x, id));
    }
    let shared = cfg!(target_os = "linux") || {
        page_action(app, w, a, Action::ShareImage);
        // Into the e2e data folder's cache, never the owner's. Windows shares the image's address
        // (menu.rs: its share sheet takes a file only as a StorageFile).
        let data = std::env::var("CT_DESKTOP_DATA").unwrap_or_default();
        poll(|| {
            super::recorded("share").last().is_some_and(|p| {
                if cfg!(windows) {
                    *p == src
                } else {
                    p.ends_with("/share/ok.png") && p.starts_with(&data)
                }
            })
        })
    };
    if let Some(s) = saved {
        let _ = ct_core::api::settings::save_settings(s);
    }
    let pass = linked && plain && downloaded && copied && searched && shared;
    (
        pass,
        json!({"linked": linked, "plain": plain, "downloaded": downloaded, "copied": copied,
            "searched": searched, "shared": shared, "last": menus().last()}),
    )
}

/// Tab `id`'s status page: its kind and code, when it shows one.
fn problem_of(app: &AppHandle, id: u32) -> Option<(crate::problem::Kind, Option<String>)> {
    tab(app, id)
        .and_then(|t| t.problem)
        .map(|p| (p.kind, p.code))
}

fn problem_action(app: &AppHandle, id: u32, action: &'static str) -> bool {
    on_main(app, move |a| {
        a.state::<Tabs>().problem_action(a, id, action)
    })
    .is_ok()
}

/// What the chrome's status page says, or "" while it is hidden.
fn problem_text(app: &AppHandle) -> String {
    let text = chrome_eval(
        app,
        "(() => { const p = document.querySelector('ct-problem'); return p && !p.hidden ? p.textContent : ''; })()",
    );
    serde_json::from_str::<String>(&text).unwrap_or(text)
}

/// No status page shows a second after `id` settled.
fn stays_clear(app: &AppHandle, id: u32) -> bool {
    std::thread::sleep(std::time::Duration::from_secs(1));
    poll(|| tab(app, id).is_some_and(|t| !t.loading)) && problem_of(app, id).is_none()
}

/// P2 Task 4: status pages for an empty error page, a page that redirects forever, a port nobody
/// answers on, a host that does not exist; Retry, Go to the site's home and Back; and loads that
/// end on purpose (Stop, a download) show none.
fn status(app: &AppHandle, base: &str) -> bool {
    use crate::problem::Kind;
    use std::time::Duration;
    let a = reset(app);
    let saved = ct_core::api::settings::get_settings().ok();
    if let Some(mut s) = saved.clone() {
        s.download_ask = false;
        let _ = ct_core::api::settings::save_settings(s);
    }
    let dns_off = saved.as_ref().is_some_and(|s| s.secure_dns == "off");

    // An empty 404: the status page, with the code, over the whole tab.
    navigate(app, a, format!("{base}/missing-empty"));
    let not_found =
        poll(|| problem_of(app, a) == Some((Kind::HttpNotFound, Some("HTTP 404".into()))));
    let shown = poll(|| problem_text(app).contains("HTTP 404"));
    // Go to the site's home: the fixture's "/" answers 404 with text of its own.
    let home = problem_action(app, a, "home")
        && loaded(app, a, &format!("{base}/"))
        && stays_clear(app, a);

    // A 404 with a page of its own shows that page.
    navigate(app, a, format!("{base}/missing-own"));
    let own = loaded(app, a, "/missing-own") && stays_clear(app, a);

    // An empty 500, then Back to the page before it.
    navigate(app, a, format!("{base}/error-empty"));
    let server = poll(|| problem_of(app, a).is_some_and(|(k, _)| k == Kind::HttpServer));
    let back = problem_action(app, a, "back")
        && poll(|| {
            tab(app, a).is_some_and(|t| t.url.ends_with("/missing-own") && t.problem.is_none())
        });

    // A page that redirects to itself.
    navigate(app, a, format!("{base}/loop"));
    let redirects = poll(|| problem_of(app, a).is_some_and(|(k, _)| k == Kind::Redirects));
    let looped = format!("{:?}", problem_of(app, a));

    // A port nobody answers on; then it answers, and the page's Retry button loads it.
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .and_then(|l| l.local_addr())
        .map(|a| a.port())
        .unwrap_or_default();
    let closed = format!("http://127.0.0.1:{port}/later");
    // WebView2 has no status for a refused connection (it says UNKNOWN): its status page says
    // the page did not load.
    let refused_kind = if cfg!(windows) {
        Kind::Other
    } else {
        Kind::Refused
    };
    navigate(app, a, closed.clone());
    let refused = poll(|| problem_of(app, a).is_some_and(|(k, _)| k == refused_kind));
    // Reload tries that address again (not the page before it).
    let _ = on_main(app, move |x| x.state::<Tabs>().reload(x, a));
    std::thread::sleep(Duration::from_secs(1));
    let reload_retries = poll(|| {
        tab(app, a)
            .is_some_and(|t| t.url == closed && t.problem.is_some_and(|p| p.kind == refused_kind))
    });
    let reopened = std::net::TcpListener::bind(("127.0.0.1", port)).ok();
    let opened = reopened.is_some();
    if let Some(listener) = reopened {
        // Each connection on its own: WebView2 opens some ahead that never ask for anything.
        std::thread::spawn(move || {
            for mut stream in listener.incoming().flatten().take(16) {
                std::thread::spawn(move || {
                    use std::io::{Read, Write};
                    let _ = stream.set_read_timeout(Some(Duration::from_secs(20)));
                    let mut buf = [0u8; 2048];
                    if !matches!(stream.read(&mut buf), Ok(n) if n > 0) {
                        return;
                    }
                    let body = b"<!doctype html><title>Later</title>later";
                    let head = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        body.len()
                    );
                    let _ = stream
                        .write_all(head.as_bytes())
                        .and_then(|_| stream.write_all(body));
                });
            }
        });
    }
    // The page draws its button a moment after it shows.
    let clicked = poll(|| {
        chrome_eval(
            app,
            "(() => { const b = document.querySelector('ct-problem .button.primary'); if (b) b.click(); return b ? 1 : 0 })()",
        ) == "1"
    });
    // The click's load has begun once the status page is gone (the tab already shows /later).
    let retried = clicked
        && poll(|| problem_of(app, a).is_none())
        && loaded(app, a, "/later")
        && stays_clear(app, a);

    // A host that does not exist (the system's DNS while Secure DNS is off).
    navigate(app, a, "http://ct-e2e.invalid/".into());
    let unknown = !dns_off || poll(|| problem_of(app, a).is_some_and(|(k, _)| k == Kind::NotFound));

    // Stop while the page loads, and a link that is a download: no status page.
    navigate(app, a, format!("{base}/slow.html"));
    std::thread::sleep(Duration::from_millis(500));
    let _ = on_main(app, move |x| x.state::<Tabs>().stop(x, a));
    let stopped = stays_clear(app, a);
    let after_stop = format!("{:?}", tab(app, a).map(|t| (t.loading, t.url, t.problem)));
    // Back while a typed address still loads: the page before the one that shows.
    let on = |suffix: &str| loaded(app, a, suffix) && poll(|| super::document_at(app, a, suffix));
    let back_loading = navigate(app, a, format!("{base}/page.html?one"))
        && on("?one")
        && navigate(app, a, format!("{base}/page.html?two"))
        && on("?two")
        && navigate(app, a, format!("{base}/slow.html?typed"))
        && {
            std::thread::sleep(Duration::from_millis(500));
            let _ = on_main(app, move |x| x.state::<Tabs>().back(x, a));
            on("?one") && stays_clear(app, a) && on("?one")
        };
    let after_back = format!("{:?}", tab(app, a).map(|t| (t.loading, t.url, t.problem)));
    navigate(app, a, format!("{base}/page.html"));
    let _ = loaded(app, a, "/page.html");
    // Its own file: the downloads folder is shared with the `download` mode.
    navigate(app, a, format!("{base}/status.bin"));
    std::thread::sleep(Duration::from_secs(2));
    let downloaded = stays_clear(app, a);
    let after_download = format!("{:?}", tab(app, a).map(|t| (t.loading, t.url, t.problem)));

    // Before the check that trusts 127.0.0.1 for this run.
    let wrong = wrong_certificates(app, base, a);
    let certificate = certificate_warning(app, base, a);

    if let Some(s) = saved {
        let _ = ct_core::api::settings::save_settings(s);
    }
    let pass = not_found
        && shown
        && home
        && own
        && server
        && back
        && redirects
        && refused
        && reload_retries
        && opened
        && retried
        && unknown
        && stopped
        && back_loading
        && downloaded
        && wrong
        && certificate;
    report(
        json!({"check": "status", "pass": pass, "wrong_certificates": wrong, "not_found": not_found, "shown": shown, "home": home, "own": own,
        "server": server, "back": back, "redirects": redirects, "looped": looped, "refused": refused, "reload_retries": reload_retries,
        "opened": opened, "retried": retried, "unknown": unknown, "dns_off": dns_off,
        "stopped": stopped, "downloaded": downloaded, "certificate": certificate, "after_stop": after_stop,
        "back_loading": back_loading, "after_back": after_back,
        "after_download": after_download, "problem": problem_of(app, a).map(|p| format!("{p:?}"))}),
    );
    pass
}

/// A certificate that did not check out: the warning for the page itself; the same server asked for
/// by a page (a frame, a fetch) only fails, and the page stays. The server is tool/desktop_e2e.sh's
/// (`CT_E2E_TLS`, its port); without it there is nothing to check.
fn wrong_certificates(app: &AppHandle, base: &str, a: u32) -> bool {
    use crate::problem::Kind;
    let Ok(port) = std::env::var("CT_E2E_TLS") else {
        return true;
    };
    let bad = format!("https://127.0.0.1:{port}/");
    navigate(app, a, format!("{base}/page.html"));
    if !loaded(app, a, "/page.html") {
        return false;
    }
    tab_eval(
        app,
        a,
        format!(
            "(() => {{ const f = document.createElement('iframe'); f.src = '{bad}'; document.body.append(f); \
             fetch('{bad}', {{ mode: 'no-cors' }}).then(() => {{ document.title = 'answered' }}, () => {{ document.title = 'failed' }}); return 1 }})()"
        ),
    );
    let inside = poll(|| tab(app, a).is_some_and(|t| t.title == "failed")) && stays_clear(app, a);
    navigate(app, a, bad);
    let page = poll(|| problem_of(app, a).is_some_and(|(k, _)| k == Kind::Certificate));
    navigate(app, a, format!("{base}/page.html"));
    let left = loaded(app, a, "/page.html") && stays_clear(app, a);
    if !(inside && page && left) {
        eprintln!("wrong_certificates: inside {inside}, page {page}, left {left}");
    }
    inside && page && left
}

/// P2 Task 5: the certificate warning's words and its Continue button, which trusts the host for
/// this run. No TLS fixture: the warning is put on the tab directly.
fn certificate_warning(app: &AppHandle, base: &str, a: u32) -> bool {
    use crate::problem::{self, Kind, Problem};
    let url = format!("{}/cert", base.replacen("http://", "https://", 1));
    let mut p = Problem::new(
        Kind::Certificate,
        url,
        Some("NSURLErrorDomain -1202".into()),
    );
    p.reason = Some(problem::reason_text("is_not_from_a_trusted_authority"));
    on_main(app, move |x| x.state::<Tabs>().problem(x, a, p));
    let words = poll(|| {
        let text = problem_text(app);
        text.contains("Your connection is not private")
            && text.contains("is not from a trusted authority")
            && text.contains("Continue to 127.0.0.1 anyway")
    });
    let before = problem::proceeded("127.0.0.1");
    chrome_eval(
        app,
        "(() => { const b = document.querySelector('ct-problem .button.alert'); if (b) b.click(); return 1 })()",
    );
    let trusted = poll(|| problem::proceeded("127.0.0.1"));
    words && !before && trusted
}

/// P2 Task 9: Download page saves the page in the Downloads folder (here the e2e one), listed as
/// a finished download with the note's Open; Open shows the copy in a new tab from the file (no
/// request to the site), with the chip and no history. A file Open did not show stays out.
fn offline(app: &AppHandle, base: &str, log: &fixture::Log) -> bool {
    use ct_core::domain::model::DownloadStatus;
    let a = reset(app);
    let w = first(app);
    let url = format!("{base}/offline.html");
    let page = navigate(app, a, url.clone())
        && loaded(app, a, "/offline.html")
        && poll(|| tab(app, a).is_some_and(|t| t.title == "Offline page"));
    menu(app, "download-page");
    let find = || {
        ct_core::api::downloads::list_downloads(None)
            .unwrap_or_default()
            .into_iter()
            .find(|d| d.url == url && d.mime_type.as_deref() == Some(crate::offline::MIME))
    };
    let recorded = poll(|| find().is_some());
    let record = find();
    let file = record
        .as_ref()
        .and_then(|d| d.local_uri.clone())
        .map(std::path::PathBuf::from)
        .unwrap_or_default();
    let name = format!("Offline page.{}", crate::offline::EXT);
    let saved = record.as_ref().is_some_and(|d| {
        d.status == DownloadStatus::Done && d.file_name == name && d.total_bytes > Some(0)
    }) && file
        .file_name()
        .is_some_and(|n| n.to_string_lossy() == name)
        && std::fs::metadata(&file).is_ok_and(|m| m.len() > 0);
    let note = "(() => { const b = document.querySelector('ct-toolbar'); const a = b.querySelector('.note-action'); return b.querySelector('.message').textContent + '|' + (a && !a.hidden ? a.textContent : ''); })()";
    let noted = poll(|| chrome_eval(app, note) == format!("\"Downloaded {name}|Open\""));
    let asked = || {
        log.lock()
            .unwrap()
            .iter()
            .filter(|l| l.starts_with("/offline.html"))
            .count()
    };
    let before = asked();
    // Open, as the note's button does.
    chrome_eval(
        app,
        "document.querySelector('ct-toolbar .note-action').click(); 1",
    );
    let copy = || {
        super::snapshot_in(app, w)
            .tabs
            .into_iter()
            .find(|t| t.offline && !t.loading)
            .map(|t| t.id)
    };
    let opened = poll(|| copy().is_some());
    let id = copy().unwrap_or(0);
    let mut last = String::new();
    let shown = opened
        && poll(|| {
            last = page_text(app, id);
            last.contains("Saved words")
        });
    let chip = poll(|| {
        chrome_eval(
            app,
            "(() => { const c = document.querySelector('ct-toolbar .shown .chip'); return c ? c.textContent + '|' + c.nextSibling.textContent : ''; })()",
        ) == format!("\"Offline copy|{name}\"")
    });
    let no_request = asked() == before;
    let no_history = ct_core::api::history::search_history("Offline page".into(), 20)
        .unwrap_or_default()
        .iter()
        .all(|h| !h.url.starts_with("file:"));
    // Another local file: not a copy Open showed.
    let other = file.with_file_name("other.mhtml");
    let _ = std::fs::write(&other, b"x");
    // (Typed in the omnibox, a file: address is a search; opened, it is refused.)
    let other_url = url::Url::from_file_path(&other)
        .map(|u| u.to_string())
        .unwrap_or_default();
    let refused = on_main(app, move |a| {
        a.state::<Tabs>().open(a, w, &other_url, false)
    })
    .is_err();
    let _ = std::fs::remove_file(&other);
    if opened {
        let _ = on_main(app, move |a| a.state::<Tabs>().close(a, id));
    }
    if let Some(d) = &record {
        let _ = crate::downloads::remove(d.id, true);
    }
    let cleaned = !file.exists();
    let pass = page
        && recorded
        && saved
        && noted
        && opened
        && shown
        && chip
        && no_request
        && no_history
        && refused
        && cleaned;
    report(
        json!({"check": "offline", "pass": pass, "page": page, "recorded": recorded,
        "saved": saved, "noted": noted, "opened": opened, "shown": shown, "chip": chip,
        "no_request": no_request, "no_history": no_history, "refused": refused,
        "cleaned": cleaned, "text": last.chars().take(80).collect::<String>()}),
    );
    pass
}

/// P2 Task 10: simplified view. An article offers it; shown, the page webview has the article
/// as a document of its own (title, image, no page script), under the page's address and with no
/// new visit; text sizes rebuild it; Close brings the page back. A short page gets the note.
fn reader(app: &AppHandle, base: &str) -> bool {
    let a = reset(app);
    let url = format!("{base}/article.html");
    let visits = |u: &str| {
        let list =
            ct_core::api::history::search_history("Reader article".into(), 50).unwrap_or_default();
        let mine: Vec<_> = list.into_iter().filter(|h| h.url == u).collect();
        (mine.len(), mine.iter().map(|h| h.visited_at).max())
    };
    let page = navigate(app, a, url.clone())
        && loaded(app, a, "/article.html")
        && poll(|| tab(app, a).is_some_and(|t| t.readerable));
    // The page's own script and onerror run on the page itself.
    let ran = page && poll(|| tab_eval(app, a, "String(window.__ct_pwned)") != "\"undefined\"");
    let before = visits(&url);
    menu(app, "show-reader");
    let on = poll(|| tab(app, a).is_some_and(|t| t.reader && !t.loading));
    let probe = r#"JSON.stringify([document.querySelector('h1') && document.querySelector('h1').textContent, !!document.querySelector('img[src$="/ok.png"]'), typeof window.__ct_pwned, !!document.querySelector('nav'), (document.querySelector('meta[http-equiv]') || {}).content || ''])"#;
    let article = poll(|| {
        let v: serde_json::Value = serde_json::from_str(
            &serde_json::from_str::<String>(&tab_eval(app, a, probe)).unwrap_or_default(),
        )
        .unwrap_or_default();
        v[0] == "Reader article"
            && v[1] == true
            && v[2] == "undefined"
            && v[3] == false
            && v[4]
                .as_str()
                .is_some_and(|c| c.starts_with("default-src 'none'"))
    });
    let address = tab(app, a).is_some_and(|t| t.url == url && !t.offline);
    let after = visits(&url);
    let no_visit = after == before;
    // A difference that goes away was the history row's title (the search is by title), one that
    // stays a visit.
    let later = if no_visit {
        after
    } else {
        std::thread::sleep(std::time::Duration::from_secs(2));
        visits(&url)
    };
    let size = "getComputedStyle(document.body).fontSize";
    menu(app, "reader-larger");
    let px = || {
        serde_json::from_str::<String>(&tab_eval(app, a, size))
            .ok()
            .and_then(|s| s.trim_end_matches("px").parse::<f64>().ok())
            .unwrap_or(0.0)
    };
    let larger = poll(|| (px() - 19.8).abs() < 0.05);
    let larger_px = px();
    menu(app, "reader-smaller");
    let back_to =
        poll(|| tab_eval(app, a, size) == "\"18px\"") && tab(app, a).is_some_and(|t| t.reader);
    menu(app, "close-reader");
    let closed = poll(|| {
        tab(app, a).is_some_and(|t| !t.reader && !t.loading && t.url == url)
            && tab_eval(app, a, "!!document.querySelector('nav')") == "true"
    });
    // A short page: the note, no view.
    let short = navigate(app, a, format!("{base}/page.html")) && loaded(app, a, "/page.html");
    std::thread::sleep(std::time::Duration::from_secs(1));
    let offered = tab(app, a).is_some_and(|t| t.readerable);
    menu(app, "show-reader");
    let noted = poll(|| {
        chrome_eval(
            app,
            "document.querySelector('ct-toolbar .message').textContent",
        ) == "\"This page can't be shown in simplified view\""
    });
    let stayed = tab(app, a).is_some_and(|t| !t.reader);
    let pass = page
        && ran
        && on
        && article
        && address
        && no_visit
        && larger
        && back_to
        && closed
        && short
        && !offered
        && noted
        && stayed;
    report(
        json!({"check": "reader", "pass": pass, "page": page, "ran": ran, "on": on,
        "article": article, "address": address, "no_visit": no_visit, "larger": larger,
        "back_to": back_to, "larger_px": larger_px, "closed": closed, "short": short, "offered": offered,
        "noted": noted, "stayed": stayed, "visits": [before, after, later]}),
    );
    pass
}

/// The source tab View page source opened in window `w`: the active tab, at a source address.
fn source_tab(app: &AppHandle, w: u32) -> Option<crate::tablist::TabInfo> {
    let s = super::snapshot_in(app, w);
    s.tabs
        .into_iter()
        .find(|t| Some(t.id) == s.active && t.url.starts_with("ctbrowser://source/"))
}

/// The source screen's code text, or "" while it has none.
fn source_text(app: &AppHandle) -> String {
    let js = "(() => { const c = document.querySelector('ct-screen .source-code'); return c ? [...c.querySelectorAll('.source-text')].map((l) => l.textContent).join('\\n') : ''; })()";
    serde_json::from_str::<String>(&chrome_eval(app, js)).unwrap_or_default()
}

/// P2 Task 11: View page source. The ⋮ item opens the source of the page in a tab after it; the
/// source was fetched with the page's cookie (the fixture writes it in a comment), shows with line
/// numbers, and its script is text that never runs in the chrome. Find counts, Copy all copies
/// (recorded), Wrap lines turns off. A redirect is followed with the cookie on each hop. An
/// incognito tab's source is incognito and has no cookie of the normal tabs; a page that does not
/// answer shows the note and Try again.
fn source(app: &AppHandle, base: &str, log: &fixture::Log) -> bool {
    let a = reset(app);
    let w = first(app);
    let url = format!("{base}/source-echo.html");
    let page = navigate(app, a, format!("{base}/set-cookie"))
        && loaded(app, a, "/set-cookie")
        && navigate(app, a, url.clone())
        && loaded(app, a, "/source-echo.html");
    menu(app, "view-source");
    let opened = poll(|| source_tab(app, w).is_some());
    let s = source_tab(app, w);
    let tab_ok = s.as_ref().is_some_and(|t| {
        t.url == format!("ctbrowser://source/{url}")
            && !t.incognito
            && t.title == "View page source"
    });
    let shown = poll(|| source_text(app).contains("cookie=[ct=1]"));
    let text = source_text(app);
    let lines = chrome_eval(
        app,
        "JSON.stringify([...document.querySelectorAll('ct-screen .source-n')].slice(0, 2).map((n) => n.textContent))",
    ) == r#""[\"1\",\"2\"]""#;
    let as_text = text.contains("<script>window.__ct_pwned=1</script>") && text.contains("café");
    let no_script = chrome_eval(
        app,
        "String(typeof window.__ct_pwned) + document.querySelectorAll('ct-screen script').length",
    ) == r#""undefined0""#;
    // WebView2 writes "<" as "\u003C" in its answer: the value is read, not its spelling.
    let coloured = serde_json::from_str::<String>(&chrome_eval(
        app,
        "document.querySelector('ct-screen .k-comment') ? document.querySelector('ct-screen .k-comment').textContent : ''",
    ))
    .is_ok_and(|text| text == "<!-- cookie=[ct=1] -->");
    // Find: the menu's Find in page searches the source.
    menu(app, "find");
    let typed = chrome_eval(
        app,
        "(() => { const f = document.querySelector('ct-screen .source-find .find-field'); f.value = 'ct_pwned'; f.dispatchEvent(new Event('input')); return document.activeElement === f; })()",
    ) == "true";
    // WebKit writes "/" as "\/" in the JSON it gives: the value is read, not its spelling.
    let count = || {
        serde_json::from_str::<String>(&chrome_eval(
            app,
            "document.querySelector('ct-screen .source-find .find-count').textContent + ' ' + document.querySelectorAll('ct-screen .hit.current').length",
        ))
        .unwrap_or_default()
    };
    let counted = poll(|| count() == "1/1 1");
    let count_text = count();
    // Copy all, then Wrap lines off.
    let copied = chrome_eval(
        app,
        "(() => { const b = document.querySelectorAll('ct-screen .source-top .icon-button'); b[2].click(); b[1].click(); return document.querySelector('ct-screen .source-code').classList.contains('wrap'); })()",
    ) == "false";
    let recorded = poll(|| {
        super::recorded("clipboard")
            .last()
            .is_some_and(|c| *c == text && c.contains("cookie=[ct=1]"))
    });
    // A redirect: the cookie goes with each hop.
    let before = seen(log, "/source-hop cookie=ct=1");
    let hop_url = format!("{base}/source-hop");
    let hopped = on_main(app, move |x| x.get_webview(&crate::tabs::label(a)))
        .map(|webview| crate::source::fetch(Some(&webview), &hop_url))
        .is_some_and(|r| r.is_ok_and(|s| s.text.contains("cookie=[ct=1]")));
    let hop_logged = seen(log, "/source-hop cookie=ct=1") == before + 1;
    // Incognito: its own source tab, without the normal tab's cookie.
    let i = on_main(app, move |x| x.state::<Tabs>().open(x, w, "", true)).unwrap_or(0);
    let private_page = navigate(app, i, url.clone()) && loaded(app, i, "/source-echo.html");
    menu(app, "view-source");
    let private_tab = poll(|| source_tab(app, w).is_some_and(|t| t.incognito));
    let private_text = poll(|| source_text(app).contains("cookie=[]"));
    // No answer: the note and Try again.
    let gone = navigate(app, a, format!("{base}/missing-empty"));
    on_main(app, move |x| x.state::<Tabs>().activate(x, a));
    std::thread::sleep(std::time::Duration::from_secs(1));
    menu(app, "view-source");
    let failed = poll(|| {
        chrome_eval(
            app,
            "(() => { const e = document.querySelector('ct-screen .source-body .screen-empty'); return e ? e.textContent : ''; })()",
        ) == r#""Source isn't available for this page.Try again""#
    });
    let pass = page
        && opened
        && tab_ok
        && shown
        && lines
        && as_text
        && no_script
        && coloured
        && typed
        && counted
        && copied
        && recorded
        && hopped
        && hop_logged
        && private_page
        && private_tab
        && private_text
        && gone
        && failed;
    report(
        json!({"check": "source", "pass": pass, "page": page, "opened": opened, "tab": tab_ok,
        "shown": shown, "lines": lines, "as_text": as_text, "no_script": no_script,
        "coloured": coloured, "typed": typed, "counted": counted, "count_text": count_text, "copied": copied,
        "recorded": recorded, "hopped": hopped, "hop_logged": hop_logged,
        "private_page": private_page, "private_tab": private_tab, "private_text": private_text,
        "gone": gone, "failed": failed}),
    );
    pass
}

/// Tab `id`'s page text, or "" before it has a body.
fn page_text(app: &AppHandle, id: u32) -> String {
    let text = tab_eval(app, id, "document.body ? document.body.innerText : ''");
    serde_json::from_str::<String>(&text).unwrap_or(text)
}

/// P2 Task 6: the sign-in sheet. A page that asks for HTTP sign-in shows it, over the active tab
/// only; what the person types reaches the page; switching tabs while it shows is "no", and the
/// page then shows the server's own body.
fn signin(app: &AppHandle, base: &str) -> bool {
    let a = reset(app);
    let w = first(app);
    let sheet = move || crate::overlay::shown(w).as_deref() == Some("signin");
    navigate(app, a, format!("{base}/auth"));
    let asked = poll(sheet);
    let said = overlay_eval(
        app,
        w,
        "(() => { const l = document.querySelectorAll('.sheet-line'); return [...l].map(e => e.textContent).join('|'); })()",
    );
    let said = serde_json::from_str::<String>(&said).unwrap_or(said);
    let names_host = said.contains("127.0.0.1");
    let warns_http = said.contains('|');
    overlay_eval(
        app,
        w,
        "(() => { const f = document.querySelector('form.sheet'); f.querySelector('input[name=user]').value = 'ct'; f.querySelector('input[name=password]').value = 'pw'; f.requestSubmit(); })()",
    );
    let signed_in = poll(|| page_text(app, a).contains("signed in")) && poll(|| !sheet());

    // A tab behind the active one never asks: it gets the server's body at once.
    let behind = on_main(app, {
        let url = format!("{base}/auth2");
        move |x| x.state::<Tabs>().open_behind(x, a, &url)
    })
    .unwrap_or_default();
    let behind_body = poll(|| page_text(app, behind).contains("needs sign-in"));
    let behind_quiet = !sheet();

    let b = open(app, format!("{base}/auth2"));
    let asked_again = poll(sheet);
    on_main(app, move |x| x.state::<Tabs>().activate(x, a));
    let hidden = poll(|| !sheet());
    let body = poll(|| page_text(app, b).contains("needs sign-in"));
    let pass = asked
        && names_host
        && warns_http
        && signed_in
        && behind_body
        && behind_quiet
        && asked_again
        && hidden
        && body;
    report(
        json!({"check": "signin", "pass": pass, "asked": asked, "names_host": names_host,
        "warns_http": warns_http, "said": said, "signed_in": signed_in,
        "behind_body": behind_body, "behind_quiet": behind_quiet, "asked_again": asked_again,
        "hidden": hidden, "body": body, "b_text": page_text(app, b).chars().take(80).collect::<String>()}),
    );
    pass
}

/// P2 Task 7: the camera sheet. A request shows it over the tab in view; Block refuses and
/// becomes the site's setting, so the next request is refused with no sheet; Allow grants and is
/// kept. WebKit holds a hidden page's getUserMedia and e2e windows stay hidden, so requests go in
/// where the engines hand them over (`tabs::permission`, as CtUi does); the page's UI delegate is
/// A site allowed to use the camera asks for it for real, on a machine that may have no camera or
/// may not let the app reach one (a snap's camera plug is not connected at first): the page gets
/// an answer, and the app keeps answering. Windows and Linux; on macOS e2e windows stay hidden and
/// WebKit holds a hidden page's request.
fn camera(app: &AppHandle, base: &str) -> bool {
    use ct_core::api::sites;
    use ct_core::domain::model::{PermissionState, SitePermission};
    if cfg!(target_os = "macos") {
        report(json!({"check": "camera", "pass": true, "skipped": "macos"}));
        return true;
    }
    let a = reset(app);
    let url = format!("{base}/media.html");
    let allowed =
        sites::set_site_permission(url.clone(), SitePermission::Camera, PermissionState::Allow)
            .is_ok();
    let loaded_page = navigate(app, a, url.clone()) && loaded(app, a, "/media.html");
    let out = || {
        serde_json::from_str::<String>(&tab_eval(
            app,
            a,
            "document.getElementById('out').textContent",
        ))
        .unwrap_or_default()
    };
    tab_eval(app, a, "ask(); 1");
    let answered = poll_for(std::time::Duration::from_secs(30), || {
        !matches!(out().as_str(), "" | "waiting" | "asking")
    });
    let answer = out();
    let alive = tab_eval(app, a, "6 * 7") == "42";
    let _ = sites::reset_site_settings(url);
    let pass = allowed && loaded_page && answered && alive;
    report(
        json!({"check": "camera", "pass": pass, "allowed": allowed, "loaded": loaded_page,
        "answered": answered, "answer": answer, "alive": alive}),
    );
    pass
}

/// checked to be CtUi.
fn permission(app: &AppHandle, base: &str) -> bool {
    use ct_core::domain::model::{PermissionState, SitePermission};
    use std::sync::{Arc, Mutex};
    let origin = base.to_string();
    let _ = ct_core::api::sites::reset_site_settings(origin.clone());
    let a = reset(app);
    let w = first(app);
    let sheet = move || crate::overlay::shown(w).as_deref() == Some("permission");
    navigate(app, a, format!("{base}/media.html"));
    let opened = loaded(app, a, "/media.html");
    let got: Arc<Mutex<Option<bool>>> = Arc::default();
    let ask = |app: &AppHandle| {
        *got.lock().unwrap() = None;
        let (got, origin) = (got.clone(), origin.clone());
        on_main(app, move |_| {
            crate::tabs::permission(
                a,
                origin,
                vec![SitePermission::Camera],
                Box::new(move |allow| *got.lock().unwrap() = Some(allow)),
            )
        });
    };
    let stored = |want: PermissionState| {
        poll(|| {
            ct_core::api::sites::site_permission(origin.clone(), SitePermission::Camera) == want
        })
    };
    let click = |app: &AppHandle, primary: bool| {
        let which = if primary {
            ".primary"
        } else {
            ":not(.primary)"
        };
        overlay_eval(
            app,
            w,
            format!("document.querySelector('.sheet-actions .sheet-button{which}').click()"),
        );
    };

    ask(app);
    let asked = poll(sheet);
    let said = overlay_eval(
        app,
        w,
        "(() => { const s = document.querySelector('.sheet'); return s ? s.textContent : ''; })()",
    );
    let said = serde_json::from_str::<String>(&said).unwrap_or(said);
    let names = said.contains("127.0.0.1 wants to use your camera")
        && said.contains("You can change this later in Site settings.");
    // The overlay takes the sheet's height once it is drawn.
    let fits = poll(|| {
        overlay_eval(
            app,
            w,
            "document.querySelector('.sheet')?.scrollHeight <= innerHeight",
        ) == "true"
    });
    click(app, false);
    let refused = poll(|| *got.lock().unwrap() == Some(false)) && poll(|| !sheet());
    let saved_block = stored(PermissionState::Block);

    ask(app);
    let mut shown_again = false;
    let again = poll(|| {
        shown_again |= sheet();
        *got.lock().unwrap() == Some(false)
    });
    let quiet = !shown_again && !sheet();

    let _ = ct_core::api::sites::reset_site_settings(origin.clone());
    ask(app);
    let asked_allow = poll(sheet);
    click(app, true);
    let granted = poll(|| *got.lock().unwrap() == Some(true)) && poll(|| !sheet());
    let saved_allow = stored(PermissionState::Allow);

    let delegate = ui_delegate(app, a);
    // objc2 names the class by its Rust path and crate version.
    let proxied = delegate.contains("::ui::CtUi");
    let picker = file_picker_kept(app, a);
    let _ = ct_core::api::sites::reset_site_settings(origin);
    let pass = opened
        && asked
        && names
        && fits
        && refused
        && saved_block
        && again
        && quiet
        && asked_allow
        && granted
        && saved_allow
        && proxied
        && picker;
    report(
        json!({"check": "permission", "pass": pass, "opened": opened, "asked": asked,
        "names": names, "said": said, "fits": fits, "refused": refused, "saved_block": saved_block,
        "again": again, "quiet": quiet, "asked_allow": asked_allow, "granted": granted,
        "saved_allow": saved_allow, "proxied": proxied, "delegate": delegate, "picker": picker}),
    );
    pass
}

/// The class of tab `id`'s UI delegate (macOS).
#[cfg(target_os = "macos")]
fn ui_delegate(app: &AppHandle, id: u32) -> String {
    let (tx, rx) = std::sync::mpsc::channel();
    on_main(app, move |a| {
        if let Some(view) = a.get_webview(&format!("tab-{id}")) {
            let _ = view.with_webview(move |p| unsafe {
                let web_view: &objc2_web_kit::WKWebView = &*p.inner().cast();
                let name = web_view.UIDelegate().map(|d| {
                    let any: &objc2::runtime::AnyObject = (*d).as_ref();
                    any.class().name().to_string_lossy().into_owned()
                });
                let _ = tx.send(name.unwrap_or_default());
            });
        }
    });
    rx.recv_timeout(std::time::Duration::from_secs(5))
        .unwrap_or_default()
}

#[cfg(not(target_os = "macos"))]
fn ui_delegate(_app: &AppHandle, _id: u32) -> String {
    "::ui::CtUi".into()
}

/// wry's file picker still answers behind the UI proxy (macOS).
#[cfg(target_os = "macos")]
fn file_picker_kept(app: &AppHandle, id: u32) -> bool {
    let (tx, rx) = std::sync::mpsc::channel();
    on_main(app, move |a| {
        if let Some(view) = a.get_webview(&format!("tab-{id}")) {
            let _ = view.with_webview(move |p| unsafe {
                let web_view: &objc2_web_kit::WKWebView = &*p.inner().cast();
                let sel =
                    objc2::sel!(webView:runOpenPanelWithParameters:initiatedByFrame:completionHandler:);
                let _ = tx.send(
                    web_view
                        .UIDelegate()
                        .is_some_and(|d| objc2::runtime::NSObjectProtocol::respondsToSelector(&*d, sel)),
                );
            });
        }
    });
    rx.recv_timeout(std::time::Duration::from_secs(5))
        .unwrap_or(false)
}

#[cfg(not(target_os = "macos"))]
fn file_picker_kept(_app: &AppHandle, _id: u32) -> bool {
    true
}

/// P2 Task 8: links to other apps. A clicked mailto: link goes to the system with no sheet; one
/// the page starts by itself waits for the `app` sheet, where Cancel opens nothing and Open opens
/// it; 20 in a row give one sheet; an address no app takes gives the note; the page stays and
/// shows no status page throughout.
fn applinks(app: &AppHandle, base: &str) -> bool {
    let a = reset(app);
    let w = first(app);
    let sheet = move || crate::overlay::shown(w).as_deref() == Some("app");
    let opened_os = || super::recorded("open-with-os");
    let sheets = || super::recorded("app-sheet").len();
    let stays = |app: &AppHandle| {
        tab(app, a).is_some_and(|t| t.url.ends_with("/apps.html")) && problem_of(app, a).is_none()
    };
    navigate(app, a, format!("{base}/apps.html"));
    let opened = loaded(app, a, "/apps.html");
    // Linux knows of no click (tabs.rs `create_webview`): there every app link asks first.
    let linux = cfg!(target_os = "linux");
    let open_it = || {
        overlay_eval(
            app,
            w,
            "document.querySelector('.sheet-actions .sheet-button.primary').click()",
        )
    };

    // The page's own scripts, without a click: run as the browser runs its own scripts, which
    // WebView2 would otherwise count as a click (engine::run).
    let runs = |js: &'static str| {
        let _ = on_main(app, move |x| x.state::<Tabs>().eval(x, a, js));
    };

    runs("later()");
    let asked = poll(sheet);
    let said = overlay_eval(
        app,
        w,
        "(() => { const s = document.querySelector('.sheet'); return s ? s.textContent : ''; })()",
    );
    let said = serde_json::from_str::<String>(&said).unwrap_or(said);
    let words =
        said.contains("This page wants to open another app") && said.contains("ctbrowser-test:");
    overlay_eval(
        app,
        w,
        "document.querySelector('.sheet-actions .sheet-button:not(.primary)').click()",
    );
    let cancelled = poll(|| !sheet());
    std::thread::sleep(std::time::Duration::from_millis(500));
    let nothing = !opened_os().iter().any(|u| u.starts_with("ctbrowser-test:"));

    let before = sheets();
    runs("many()");
    let asked_once = poll(sheet);
    std::thread::sleep(std::time::Duration::from_millis(1500));
    let one = sheets() - before == 1;
    open_it();
    let opened_one = poll(|| {
        opened_os()
            .iter()
            .filter(|u| u.starts_with("ctbrowser-test:x"))
            .count()
            == 1
    }) && poll(|| !sheet());

    // A click on a mail link opens its app at once; last, as the click stays the page's for a
    // few seconds.
    let before = sheets();
    tab_eval(app, a, "document.getElementById('mail').click()");
    let no_sheet = if linux {
        poll(sheet) && {
            open_it();
            poll(|| !sheet())
        }
    } else {
        true
    };
    let mailed = poll(|| opened_os().iter().any(|u| u == "mailto:ct@example.com"));
    let no_sheet = no_sheet && (linux || (sheets() == before && !sheet()));

    tab_eval(app, a, "document.getElementById('none').click()");
    if linux && poll(sheet) {
        open_it();
    }
    let noted = poll(|| note_text(app).starts_with("ctbrowser-none couldn't be opened"));
    let stayed = stays(app);
    let pass = opened
        && mailed
        && no_sheet
        && asked
        && words
        && cancelled
        && nothing
        && asked_once
        && one
        && opened_one
        && noted
        && stayed;
    report(
        json!({"check": "applinks", "pass": pass, "opened": opened, "mailed": mailed,
        "no_sheet": no_sheet, "asked": asked, "words": words, "said": said,
        "cancelled": cancelled, "nothing": nothing, "asked_once": asked_once, "one": one,
        "sheets": sheets(), "opened_one": opened_one, "noted": noted, "note": note_text(app),
        "stayed": stayed, "os": opened_os()}),
    );
    pass
}

/// Site settings hold per navigation (P3 Task 1): JavaScript, pop-ups and the user agent of one
/// site apply from its page's first script, and the other fixture host keeps the defaults.
fn sitepolicy(app: &AppHandle, base: &str) -> bool {
    use ct_core::api::sites;
    use ct_core::domain::model::{PermissionState as State, SitePermission as Permission};
    let a = reset(app);
    let w = first(app);
    let other = base.replace("127.0.0.1", "localhost");
    let (here, there) = (
        format!("{base}/policy.html"),
        format!("{other}/policy.html"),
    );
    let text = |js: &str| serde_json::from_str::<String>(&tab_eval(app, a, js)).unwrap_or_default();
    let tabs = || super::snapshot_in(app, w).tabs.len();
    let set = |p, s| sites::set_site_permission(here.clone(), p, s).is_ok();
    let go = |url: String, suffix: &str| navigate(app, a, url) && loaded(app, a, suffix);

    // Defaults: the script runs, and no window opens without a click.
    let defaults =
        go(here.clone(), "/policy.html") && poll(|| text("document.title") == "js") && tabs() == 1;

    // JavaScript blocked on this site only; Back returns to no script.
    let blocked = set(Permission::Javascript, State::Block)
        && go(format!("{here}?b"), "?b")
        && text("document.title") == "Policy";
    tab_eval(
        app,
        a,
        format!("location.href = {:?}", format!("{there}?o")),
    );
    let leaves = loaded(app, a, "?o") && poll(|| text("document.title") == "js");
    let _ = on_main(app, move |x| x.state::<Tabs>().back(x, a));
    let back = loaded(app, a, "?b") && text("document.title") == "Policy";
    let quiet = tabs() == 1;

    // Pop-ups allowed: the page's window opens as a tab without a click.
    let popups = set(Permission::Javascript, State::Default)
        && set(Permission::Popups, State::Allow)
        && go(format!("{here}?p"), "?p")
        && poll(|| tabs() == 2);
    for t in super::snapshot_in(app, w).tabs {
        if t.id != a {
            let _ = on_main(app, move |x| x.state::<Tabs>().close(x, t.id));
        }
    }
    let refused_again = set(Permission::Popups, State::Default)
        && go(format!("{here}?q"), "?q")
        && poll(|| text("document.title") == "js")
        && tabs() == 1;

    // The site's user agent, and the browser's own on the other host.
    let android = sites::user_agent_presets()["android"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    let own = text("navigator.userAgent");
    // The browser's own: on macOS it ends as Safari's does (engine/macos/agent.rs).
    let safari = !cfg!(target_os = "macos")
        || (own.contains(" Version/") && own.ends_with(" Safari/605.1.15"));
    let agent = sites::set_site_user_agent(here.clone(), "android".into()).is_ok()
        && go(format!("{here}?u"), "?u")
        && poll(|| text("navigator.userAgent") == android)
        && !android.is_empty()
        && own != android;
    let agent_stays = go(format!("{there}?v"), "?v") && poll(|| text("navigator.userAgent") == own);

    let reset_row = sites::reset_site_settings(here.clone()).is_ok();
    let pass = defaults
        && blocked
        && leaves
        && back
        && quiet
        && popups
        && refused_again
        && agent
        && agent_stays
        && safari
        && reset_row;
    report(json!({
        "mode": "sitepolicy", "pass": pass, "defaults": defaults, "blocked": blocked,
        "leaves": leaves, "back": back, "quiet": quiet, "popups": popups,
        "refused_again": refused_again, "agent": agent, "agent_stays": agent_stays,
        "safari": safari, "reset": reset_row,
    }));
    pass
}

/// P3 Task 2: Images and Sound per site. Network images are held back in the page and in its
/// frames while a `data:` image still shows; "Only on Wi-Fi" follows the network's cost; a site
/// with Sound blocked gets only muted media, in its frames too. Nothing follows to the next site.
fn sitemedia(app: &AppHandle, base: &str) -> bool {
    use ct_core::api::{settings, sites};
    use ct_core::domain::model::{PermissionState as State, SitePermission as Permission};
    const NET: &str = "(() => { const i = document.getElementById('net'); return i.complete ? i.naturalWidth : -1; })()";
    const DATA: &str = "(() => { const i = document.getElementById('data'); return i.complete ? i.naturalWidth : -1; })()";
    const FRAME: &str = "(window.__ct_frame || { net: -2 }).net";
    const MUTED: &str = "(() => { const a = document.createElement('audio'); a.muted = false; a.play().catch(() => {}); return a.muted; })()";
    const FRAME_MUTED: &str = "(window.__ct_frame || {}).muted === true";
    let a = reset(app);
    let other = base.replace("127.0.0.1", "localhost");
    let (here, there) = (
        format!("{base}/sitemedia.html"),
        format!("{other}/sitemedia.html"),
    );
    // A mode that stopped halfway leaves its site rows (JavaScript off for 127.0.0.1): these
    // pages start from none.
    let _ = sites::reset_site_settings(here.clone());
    let _ = sites::reset_site_settings(there.clone());
    let number = |js: &str| serde_json::from_str::<i64>(&tab_eval(app, a, js)).unwrap_or(-9);
    // An image held back: WebKit on macOS ends it empty; WebKitGTK never asks for it, so it never
    // completes (-1), once its page has loaded.
    let none = |n: i64| n == 0 || (cfg!(target_os = "linux") && n == -1);
    let truth = |js: &str| tab_eval(app, a, js) == "true";
    let set = |p, s| sites::set_site_permission(here.clone(), p, s).is_ok();
    let go = |url: String, suffix: &str| navigate(app, a, url) && loaded(app, a, suffix);
    let global = |images: &str| {
        settings::get_settings()
            .and_then(|mut s| {
                s.images = images.into();
                settings::save_settings(s)
            })
            .is_ok()
    };
    let before = settings::get_settings()
        .map(|s| s.images)
        .unwrap_or_else(|_| "always".into());
    super::network(app, Some(false));

    let defaults = global("always")
        && go(here.clone(), "/sitemedia.html")
        && poll(|| number(NET) > 0)
        && poll(|| number(DATA) > 0)
        && poll(|| number(FRAME) > 0)
        && !truth(MUTED)
        && !truth(FRAME_MUTED);

    // Images blocked for the site: the page's and the frame's stay away, the `data:` one shows.
    let held = set(Permission::Images, State::Block)
        && go(format!("{here}?b"), "?b")
        && poll(|| none(number(NET)))
        && poll(|| none(number(FRAME)))
        && poll(|| number(DATA) > 0);
    tab_eval(
        app,
        a,
        format!("location.href = {:?}", format!("{there}?o")),
    );
    let leaves = loaded(app, a, "?o") && poll(|| number(NET) > 0) && poll(|| number(FRAME) > 0);

    // Only on Wi-Fi: held on a network that costs money, unless the site is allowed.
    super::network(app, Some(true));
    let metered = set(Permission::Images, State::Default)
        && global("wifi")
        && go(format!("{here}?m"), "?m")
        && poll(|| none(number(NET)))
        && poll(|| number(DATA) > 0);
    let allowed = set(Permission::Images, State::Allow)
        && go(format!("{here}?a"), "?a")
        && poll(|| number(NET) > 0);
    super::network(app, Some(false));
    let wifi = set(Permission::Images, State::Default)
        && go(format!("{here}?w"), "?w")
        && poll(|| number(NET) > 0);
    let never = global("never") && go(format!("{here}?n"), "?n") && poll(|| none(number(NET)));
    let always = global("always") && go(format!("{here}?y"), "?y") && poll(|| number(NET) > 0);

    // Sound blocked: no media element of the page or of its frame can be unmuted (the script is
    // macOS's way; the other engines mute the view, which a page cannot see).
    let script = cfg!(target_os = "macos");
    let quiet = set(Permission::Sound, State::Block)
        && go(format!("{here}?s"), "?s")
        && poll(|| number(FRAME) > 0)
        && (!script || (poll(|| truth(MUTED)) && poll(|| truth(FRAME_MUTED))));
    tab_eval(
        app,
        a,
        format!("location.href = {:?}", format!("{there}?t")),
    );
    let loud =
        loaded(app, a, "?t") && poll(|| number(FRAME) > 0) && !truth(MUTED) && !truth(FRAME_MUTED);

    super::network(app, None);
    let restored = sites::reset_site_settings(here.clone()).is_ok() && global(&before);
    let pass = defaults
        && held
        && leaves
        && metered
        && allowed
        && wifi
        && never
        && always
        && quiet
        && loud
        && restored;
    report(json!({
        "mode": "sitemedia", "pass": pass, "defaults": defaults, "held": held, "leaves": leaves,
        "metered": metered, "allowed": allowed, "wifi": wifi, "never": never, "always": always,
        "quiet": quiet, "loud": loud, "restored": restored,
    }));
    pass
}

/// The data saver (docs/superpowers/specs/2026-12-19-data-saver-design.md). Off, a page asks for its
/// image and its videos; on, for none of them, whoever starts them, until the person plays one,
/// and then for that one alone. ⋮ › Show everything on this site lets one site through, from then on
/// and until Undo, and no other; On metered networks follows the network. Simplified view holds the
/// same back, its video never starts by itself, and it shows though the network changed since its
/// page. Settings saves the choice, and Site settings says who holds the images.
fn datasaver(app: &AppHandle, base: &str, log: &fixture::Log) -> bool {
    use crate::i18n::{tr, tr_args};
    use ct_core::api::{settings, sites};
    const OWN: &str = "String(window.__own)";
    let a = reset(app);
    let w = first(app);
    let before = settings::get_settings().unwrap_or_default();
    let save = |choice: &str| {
        let ok = settings::get_settings()
            .and_then(|mut s| {
                s.images = "always".into();
                s.data_saver = choice.into();
                s.https_first = false; // The fixture's other host, localhost, has no https.
                settings::save_settings(s)
            })
            .is_ok();
        super::applied(app);
        ok
    };
    let saved = || settings::get_settings().map_or(String::new(), |s| s.data_saver);
    let here = format!("{base}/datasaver.html");
    let go = |x: &str| navigate(app, a, format!("{here}?{x}")) && loaded(app, a, &format!("?{x}"));
    // The image, then the three videos and the sound of page `x`: which of them were asked for.
    let asked = |x: &str| {
        [
            "ok.png?p-",
            "clip.mp4?v-",
            "clip.mp4?w-",
            "clip.mp4?s-",
            "clip.mp4?n-",
        ]
        .map(|n| seen(log, &format!("{n}{x} ")) > 0)
    };
    // Long enough for a page to have asked for what it was going to ask for.
    let settled = || std::thread::sleep(std::time::Duration::from_millis(1200));
    super::network(app, Some(false));

    let off = save("off")
        && go("off")
        && poll(|| asked("off") == [true; 5])
        && poll(|| tab_eval(app, a, OWN) == "\"plays\"");
    let on = save("always") && go("on") && poll(|| tab_eval(app, a, OWN) == "\"NotAllowedError\"");
    settled();
    let held = on && asked("on") == [false; 5];
    // An eval counts as the person's own act, as a tap does.
    tab_eval(
        app,
        a,
        "document.getElementById('v').play().then(() => { window.__tap = 'plays'; }, (e) => { window.__tap = e.name; }); 1",
    );
    let tapped = held && poll(|| tab_eval(app, a, "String(window.__tap)") == "\"plays\"");
    settled();
    let alone = tapped && asked("on") == [false, true, false, false, false];

    // Whether film `v` of page `x` was asked for, and whether video `v` plays.
    let film = |x: &str, v: &str| seen(log, &format!("clip.mp4?{v}-{x} ")) > 0;
    let start = |v: &str| {
        tab_eval(app, a, format!("document.getElementById('{v}').play(); 1"));
        let js = format!(
            "(() => {{ const v = document.getElementById('{v}'); return !v.paused && v.currentTime > 0; }})()"
        );
        poll(|| tab_eval(app, a, &js) == "true")
    };
    // A page that arrives in pieces: WebKit starts on a video before any script runs.
    let pieces = navigate(app, a, format!("{base}/datasaver-pieces.html?pieces"))
        && loaded(app, a, "?pieces");
    settled();
    let pieces = pieces
        && ["a", "b", "c"].iter().all(|v| !film("pieces", v))
        && start("a")
        && start("c")
        && !film("pieces", "b");
    // A player that fetches its film itself, and one that starts only once it has data.
    let fed = navigate(app, a, format!("{base}/datasaver-fed.html?fed")) && loaded(app, a, "?fed");
    settled();
    let fed = fed
        && !film("fed", "f")
        && !film("fed", "l")
        && tab_eval(app, a, "window.__opened + ' ' + window.__own") == "\"0 NotAllowedError\""
        && start("f")
        && !film("fed", "l")
        && tab_eval(app, a, "String(window.__opened)") == "\"1\"";
    tab_eval(
        app,
        a,
        "window.__tapped = true; document.getElementById('l').load(); 1",
    );
    let waited = fed
        && poll(|| {
            tab_eval(
                app,
                a,
                "!document.getElementById('l').paused && document.getElementById('l').currentTime > 0",
            ) == "true"
        });

    // ⋮ › Show everything on this site: the row is there while the page is held.
    let row = || {
        on_main(app, move |x| {
            let menu = crate::menu::page_menu(x, x.state::<Tabs>().tab(a).as_ref(), false);
            menu.is_ok_and(|m| m.get("show-everything").is_some())
        })
    };
    let own = |said: &str| poll(|| tab_eval(app, a, OWN) == format!("\"{said}\""));
    let offered = go("site") && own("NotAllowedError") && row();
    settled();
    let offered = offered && asked("site") == [false; 5];
    menu(app, "show-everything");
    let everything = offered && poll(|| asked("site") == [true; 5]) && own("plays") && !row();
    let host = sites::get_site_settings(here.clone()).map_or(String::new(), |s| s.host);
    let says_so = tr_args("x_shows_everything_now", &[&host]);
    let told_so = everything && poll(|| note_text(app) == format!("{says_so}|{}", tr("undo")));
    chrome_eval(
        app,
        "document.querySelector('ct-toolbar .note-action')?.click(); 1",
    );
    let undone = told_so && own("NotAllowedError") && row();
    menu(app, "show-everything");
    let stays = undone && own("plays") && go("stays") && poll(|| asked("stays") == [true; 5]);
    // A link from there to another site, which is held as before.
    let other = here.replace("127.0.0.1", "localhost");
    tab_eval(app, a, format!("location.href = '{other}?other'; 1"));
    let another = stays && loaded(app, a, "?other") && own("NotAllowedError") && row();
    settled();
    let site = another && asked("other") == [false; 5];
    let _ = sites::reset_site_settings(here.clone());

    super::network(app, Some(true));
    let metered = save("mobile") && go("costs");
    settled();
    let metered = metered && asked("costs") == [false; 5];
    super::network(app, Some(false));
    let free = go("free") && poll(|| asked("free") == [true; 5]);

    // Simplified view, its images held or not as the page's are.
    let article = |x: &str| {
        navigate(app, a, format!("{base}/datasaver-article.html?{x}"))
            && loaded(app, a, &format!("?{x}"))
            && poll(|| tab(app, a).is_some_and(|t| t.readerable))
    };
    let reads = || {
        menu(app, "show-reader");
        poll(|| tab(app, a).is_some_and(|t| t.reader && !t.loading))
            && poll(|| {
                tab_eval(
                    app,
                    a,
                    "document.querySelector('main h1')?.textContent ?? ''",
                ) == "\"Reader article\""
            })
    };
    let video = "(() => { const v = document.querySelector('video'); return v ? [v.autoplay, v.preload, v.controls, v.currentSrc !== '' || v.src !== ''].join() : 'none'; })()";
    let shows = "(() => { const i = document.querySelector('main img'); return i.complete ? i.naturalWidth : -1; })()";
    let clips = |x: &str| seen(log, &format!("clip.mp4?v-{x} "));
    let plain = save("off") && article("plain") && poll(|| clips("plain") > 0);
    settled();
    let on_the_page = clips("plain");
    let reader = plain
        && reads()
        && tab_eval(app, a, video) == "\"false,none,true,true\""
        && poll(|| tab_eval(app, a, shows) == "1");
    settled();
    let reader = reader && clips("plain") == on_the_page;
    let reader_held = save("always") && article("held") && reads();
    settled();
    // Held: empty on macOS; never asked for on Linux, so never complete (-1).
    let held_image = || {
        matches!(tab_eval(app, a, shows).as_str(), "0")
            || (cfg!(target_os = "linux") && tab_eval(app, a, shows) == "-1")
    };
    let reader_held =
        reader_held && held_image() && clips("held") == 0 && seen(log, "ok.png?p-held ") == 0;
    // The network starts to cost money between the page and its simplified view.
    let moved = save("mobile") && article("moved");
    super::network(app, Some(true));
    let moved = moved && reads() && held_image();
    super::network(app, Some(false));

    let open_screen =
        |url: &'static str| on_main(app, move |x| x.state::<Tabs>().open_screen(x, w, url)).is_ok();
    let name = tr("data_saver");
    let picked = save("off")
        && open_screen("ctbrowser://settings/tabs")
        && poll(|| select_value(app, &name) == "off")
        && set_select(app, &name, "always")
        && poll(|| saved() == "always")
        && poll(|| select_value(app, &name) == "always");
    let says = |yes: bool| {
        open_screen("ctbrowser://site-settings")
            && poll(|| screen_text(app).contains(&tr("all_sites")))
            && poll(|| screen_text(app).contains(&tr("held_by_data_saver")) == yes)
    };
    let told = picked && says(true);
    let untold = save("off") && open_screen("ctbrowser://settings/tabs") && says(false);

    let lists = !cfg!(target_os = "macos") || due_list(app, log, &save);

    super::network(app, None);
    let restored = settings::save_settings(before).is_ok();
    super::applied(app);
    let pass = off
        && held
        && alone
        && pieces
        && fed
        && waited
        && site
        && metered
        && free
        && reader
        && reader_held
        && moved
        && picked
        && told
        && untold
        && lists
        && restored;
    report(json!({
        "mode": "datasaver", "pass": pass, "off": off, "held": held, "alone": alone,
        "pieces": pieces, "fed": fed, "waited": waited, "site": site, "offered": offered, "everything": everything,
        "told_so": told_so, "undone": undone, "stays": stays, "another": another,
        "metered": metered, "free": free, "reader": reader, "reader_held": reader_held,
        "moved": moved, "picked": picked, "told": told, "untold": untold, "lists": lists, "restored": restored,
        "asked": { "off": asked("off"), "on": asked("on"), "site": asked("site"), "costs": asked("costs"), "free": asked("free") },
    }));
    pass
}

/// A filter list that is due waits while the saver holds, unless the person asks for it; one never
/// fetched comes all the same. Only macOS surely has a sqlite3, which makes the list due.
fn due_list(app: &AppHandle, log: &fixture::Log, save: &dyn Fn(&str) -> bool) -> bool {
    let run = |statement: String| {
        let db = crate::core::dir().unwrap_or_default().join("ct.db");
        std::process::Command::new("/usr/bin/sqlite3")
            .args(["-cmd", ".timeout 5000"])
            .arg(db)
            .arg(statement)
            .status()
            .is_ok_and(|s| s.success())
    };
    // The mode `filters` leaves its lists (the same address among them) in the data folder.
    if !run("DELETE FROM filter_lists WHERE builtin = 0".into()) {
        return false;
    }
    let Ok(list) = ct_core::api::filters::add_custom_list("https://e2e.test/list.txt".into())
    else {
        return false;
    };
    let sql = |text: &str| run(format!("{text} WHERE id = '{}'", list.id));
    let due = || sql("UPDATE filter_lists SET last_checked_at = 1");
    let fetches = |force: bool| {
        let before = seen(log, "/list.txt ");
        let _ = crate::updater::run(app, force);
        seen(log, "/list.txt ") - before
    };
    super::network(app, Some(true));
    let held = save("mobile") && fetches(false) == 1 && due() && fetches(false) == 0;
    let asked = held && fetches(true) == 1;
    super::network(app, Some(false));
    let free = asked && due() && fetches(false) == 1;
    // As it was: the mode `filters` adds the list itself.
    sql("DELETE FROM filter_lists") && free
}

/// The data saver under a real mouse: one click plays the film it is on, whoever takes the click,
/// and until then nothing of it is fetched. An eval would count as the person's own act, so the
/// pages tell the fixture how it went. Linux has no click here.
fn savertaps(app: &AppHandle, base: &str, log: &fixture::Log) -> bool {
    use ct_core::api::settings;
    let a = reset(app);
    let before = settings::get_settings().unwrap_or_default();
    let on = settings::get_settings()
        .and_then(|mut s| {
            s.data_saver = "always".into();
            settings::save_settings(s)
        })
        .is_ok();
    super::applied(app);
    let film = |x: &str| seen(log, &format!("clip.mp4?v-{x} ")) > 0;
    let said = |what: &str, x: &str| poll(|| seen(log, &format!("/{what}?v-{x} ")) > 0);
    // The film that nobody sees on page `x`.
    let unseen = |x: &str| seen(log, &format!("?u-{x} ")) > 0;
    let soon = |ms: u64| std::thread::sleep(std::time::Duration::from_millis(ms));
    const FILM: (f64, f64) = (180.0, 140.0);
    const BUTTON: (f64, f64) = (100.0, 320.0);
    const NOTHING: (f64, f64) = (300.0, 400.0);
    const BESIDE: (f64, f64) = (300.0, 120.0);
    let clicks = !cfg!(target_os = "linux");
    // In a hidden window WebKit now and then never shows the first picture of a film that starts
    // some two seconds after its page, with the saver or without it. So the click comes early, and
    // `page` gets three tries, each under its own name. What nobody asked for is wrong in any.
    let held = std::cell::Cell::new(true);
    let never = |wrong: bool| held.set(held.get() && !wrong);
    let after = |page: &str, at: (f64, f64), comes: &dyn Fn(&str) -> bool| {
        (1..=3).any(|n| {
            let x = &format!("{page}.{n}");
            let there = navigate(app, a, format!("{base}/datasaver-taps.html?{x}"))
                && loaded(app, a, &format!("?{x}"));
            soon(600);
            never(film(x) || film(&format!("framed.{x}")));
            let comes = there && (!clicks || (click(app, a, at) && comes(x)));
            never(unseen(x));
            comes
        })
    };
    let plays = |page: &str, at: (f64, f64)| after(page, at, &|x| said("stays", x));
    let plain = plays("plain", FILM);
    let own = plays("own", FILM);
    let cover = plays("cover", FILM);
    let button = plays("button", BUTTON);
    let frame = after("frame", BUTTON, &|x| said("stays", &format!("framed.{x}")));
    let sound = after("sound", NOTHING, &|x| poll(|| film(x)));
    let link = after("link", FILM, &|x| {
        let left = loaded(app, a, "/page.html?left");
        never(film(x));
        left
    });
    let hidden = plays("hidden", FILM);
    // One click brings the page what it waits for, the next plays it.
    let waiting = after("waiting", BUTTON, &|x| {
        let ready = said("ready", x);
        never(seen(log, &format!("/plays?v-{x} ")) > 0);
        ready && click(app, a, BUTTON) && said("stays", x)
    });
    let stack = plays("stack", FILM);
    let slides = after("slides", BESIDE, &|x| {
        soon(1500);
        never(film(x));
        true
    });
    let press = plays("press", NOTHING);
    let measured = after("measured", NOTHING, &|x| said("ready", x));
    let held = held.get();

    let restored = settings::save_settings(before).is_ok();
    super::applied(app);
    let shown = plain && own && cover && button && frame && sound && link;
    let kept = hidden && waiting && stack && slides && press && measured;
    let pass = on && held && shown && kept && restored;
    report(json!({
        "mode": "savertaps", "pass": pass, "clicks": clicks, "held": held, "plain": plain, "own": own,
        "cover": cover, "button": button, "frame": frame, "sound": sound, "link": link,
        "hidden": hidden, "waiting": waiting, "stack": stack, "slides": slides, "press": press,
        "measured": measured, "restored": restored,
    }));
    pass
}

/// The boxes of the images the data saver holds: each in the shape of its image with its words, and
/// none of them asked for. A click loads the one it is on and no other; in a link the click stays
/// the link's, and the menu's Load image brings the image. One that is not there loses its box, and
/// the page hears of it. No boxes without the saver or on a site that shows everything.
/// Linux has no click here: the menu's row stands in for it.
fn imagebox(app: &AppHandle, base: &str, log: &fixture::Log) -> bool {
    use crate::page_menu::Action;
    use ct_core::api::{settings, sites};
    let a = reset(app);
    let w = super::first(app);
    let before = settings::get_settings().unwrap_or_default();
    let save = |choice: &str| {
        let ok = settings::get_settings()
            .and_then(|mut s| {
                s.images = "always".into();
                s.data_saver = choice.into();
                settings::save_settings(s)
            })
            .is_ok();
        super::applied(app);
        ok
    };
    let here = format!("{base}/imagebox.html");
    let go = |x: &str| navigate(app, a, format!("{here}?{x}")) && loaded(app, a, &format!("?{x}"));
    // The letters of the images that page `x` asked for.
    let asked = |x: &str| -> String {
        ["a", "l", "g", "s", "z", "w", "d"]
            .into_iter()
            .filter(|n| {
                let file = if *n == "g" { "gone" } else { "ok" };
                seen(log, &format!("/{file}.png?{n}-{x} ")) > 0
            })
            .collect()
    };
    let is = |js: &str| {
        let js = format!(
            "(() => {{ const e = (n) => document.getElementById(n), all = () => [...'algsw'].map(e).concat(e('d').shadowRoot.firstChild), \
             box = (i) => i.style.content.startsWith('url(\"data:image/svg+xml'), there = (n) => e(n).naturalWidth > 0 && !box(e(n)); return !!({js}); }})()"
        );
        poll(|| tab_eval(app, a, &js) == "true")
    };
    let settled = || std::thread::sleep(std::time::Duration::from_millis(1200));
    // A right click on `selector`: whether its menu has Load image, which is picked then.
    let load = |selector: &str| {
        after_gate();
        let count = menus().len();
        right_click(app, a, selector);
        let offered = poll(|| menus().len() > count)
            && menus()
                .last()
                .is_some_and(|m| m.split('|').any(|row| row == "LoadImage"));
        if offered {
            page_action(app, w, a, Action::LoadImage);
        }
        offered
    };
    super::network(app, Some(false));

    let off = save("off")
        && go("off")
        && poll(|| asked("off") == "algswd")
        && is("!all().some(box) && window.__lost === 1");

    let counted = || -> u32 {
        ct_core::api::adblock::stats_summary(7).map_or(0, |days| days.iter().map(|d| d.held).sum())
    };
    let before_on = counted();
    let on = save("always") && go("on") && is("all().every(box) && window.__lost === 0");
    settled();
    let held = on && asked("on").is_empty();
    // Each of the six held images counts once, for Ad blocking's week.
    let count = held && poll(|| counted() == before_on + 6);
    let held_images = counted() - before_on;
    let shape = is(
        "[e('a'), e('w')].map((i) => i.getBoundingClientRect()).map((r) => r.width + 'x' + r.height).join() === '300x200,200x100'",
    );
    let words = is("decodeURIComponent(e('a').style.content).includes('Boats &amp; &lt;gulls>')");

    let clicks = !cfg!(target_os = "linux");
    let tapped = held
        && if clicks {
            click(app, a, (170.0, 120.0))
        } else {
            load("#a")
        };
    let tapped = tapped && is("there('a') && e('a').style.cssText === 'top: 20px;'");
    settled();
    let alone = tapped && asked("on") == "a";
    let shadow = !clicks
        || (click(app, a, (380.0, 270.0)) && poll(|| asked("on") == "ad") && {
            is("!box(e('d').shadowRoot.firstChild)")
        });
    let link = !clicks
        || (click(app, a, (80.0, 280.0))
            && loaded(app, a, "/page.html?left")
            && !asked("on").contains('l'));

    let row = go("row") && is("box(e('l'))") && load("#l") && is("there('l')");
    let once = row && !load("#l") && asked("row") == "l";
    let gone = once && load("#g") && is("window.__lost === 1 && !box(e('g'))");
    let source = gone && load("#s") && is("there('s')") && asked("row") == "lgs";

    menu(app, "show-everything");
    let site = source
        && poll(|| asked("row") == "algswd")
        && go("site")
        && poll(|| asked("site") == "algswd")
        && is("!all().some(box)");
    let _ = sites::reset_site_settings(here.clone());

    let restored = settings::save_settings(before).is_ok();
    super::applied(app);
    super::network(app, None);
    menu(app, "adblock");
    let line = crate::i18n::tr("images_and_videos_held_this_week").replace("{1}", "");
    let week = poll(|| {
        serde_json::from_str::<String>(&chrome_eval(
            app,
            "document.querySelector('ct-screen:not([hidden]) .stat-more')?.textContent ?? ''",
        ))
        .is_ok_and(|text| text.starts_with(line.trim_end()) && text != line)
    });
    let pass = off
        && held
        && count
        && shape
        && words
        && alone
        && shadow
        && link
        && site
        && week
        && restored;
    report(json!({
        "mode": "imagebox", "pass": pass, "clicks": clicks, "off": off, "on": on, "held": held,
        "count": count, "held_images": held_images, "week": week,
        "shape": shape, "words": words, "tapped": tapped, "alone": alone, "shadow": shadow,
        "link": link, "row": row, "once": once, "gone": gone, "source": source, "site": site,
        "restored": restored,
        "asked": { "off": asked("off"), "on": asked("on"), "row": asked("row"), "site": asked("site") },
    }));
    pass
}

/// A click of the mouse at `at` of tab `id`'s page (CSS px), through the engine's own input.
#[cfg(target_os = "macos")]
fn click(app: &AppHandle, id: u32, at: (f64, f64)) -> bool {
    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2::{class, msg_send};
    use objc2_foundation::NSPoint;
    const DOWN_UP: [usize; 2] = [1, 2]; // NSEventTypeLeftMouseDown, NSEventTypeLeftMouseUp
    let (tx, rx) = std::sync::mpsc::channel();
    on_main(app, move |a| {
        let Some(view) = a.get_webview(&format!("tab-{id}")) else {
            return;
        };
        let _ = view.with_webview(move |p| unsafe {
            let web_view: &objc2_web_kit::WKWebView = &*p.inner().cast();
            let Some(window) = web_view.window() else {
                return;
            };
            let y = if web_view.isFlipped() {
                at.1
            } else {
                web_view.frame().size.height - at.1
            };
            let place = web_view.convertPoint_toView(NSPoint::new(at.0, y), None);
            let number: isize = window.windowNumber();
            let time = objc2_foundation::NSProcessInfo::processInfo().systemUptime();
            let events = DOWN_UP.map(|kind| -> Option<Retained<AnyObject>> {
                msg_send![class!(NSEvent), mouseEventWithType: kind, location: place,
                    modifierFlags: 0usize, timestamp: time, windowNumber: number,
                    context: std::ptr::null::<AnyObject>(), eventNumber: 0isize,
                    clickCount: 1isize, pressure: 1f32]
            });
            let [Some(down), Some(up)] = events else {
                return;
            };
            let _: () = msg_send![web_view, mouseDown: &*down];
            let _: () = msg_send![web_view, mouseUp: &*up];
            let _ = tx.send(());
        });
    });
    rx.recv_timeout(std::time::Duration::from_secs(5)).is_ok()
}

/// A click of the mouse at `at` of tab `id`'s page (CSS px), through DevTools' input.
#[cfg(windows)]
fn click(app: &AppHandle, id: u32, at: (f64, f64)) -> bool {
    use webview2_com::CallDevToolsProtocolMethodCompletedHandler;
    use windows_core::HSTRING;
    let (tx, rx) = std::sync::mpsc::channel();
    on_main(app, move |a| {
        let Some(view) = a.get_webview(&format!("tab-{id}")) else {
            return;
        };
        let _ = view.with_webview(move |p| unsafe {
            let Ok(core) = p.controller().CoreWebView2() else {
                return;
            };
            for kind in ["mousePressed", "mouseReleased"] {
                let event =
                    json!({"type": kind, "x": at.0, "y": at.1, "button": "left", "clickCount": 1});
                let tx = tx.clone();
                let done = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(
                    move |result, _| {
                        let _ = tx.send(result.is_ok());
                        Ok(())
                    },
                ));
                let _ = core.CallDevToolsProtocolMethod(
                    &HSTRING::from("Input.dispatchMouseEvent"),
                    &HSTRING::from(event.to_string()),
                    &done,
                );
            }
        });
    });
    let answer = || rx.recv_timeout(std::time::Duration::from_secs(5)) == Ok(true);
    answer() && answer()
}

#[cfg(target_os = "linux")]
fn click(_: &AppHandle, _: u32, _: (f64, f64)) -> bool {
    false
}

/// P3 Task 4: Always use secure connections. The fixture speaks no TLS, so with the setting on
/// its pages are a site without https: the warning shows for the http address, typed or reached
/// by a link; Go back returns to the page before; Continue loads over http and the site is not
/// asked about again.
fn httpsfirst(app: &AppHandle, base: &str) -> bool {
    use crate::problem::Kind;
    use ct_core::api::settings;
    let a = reset(app);
    let site = base.replace("127.0.0.1", "localhost");
    let page = |q: &str| format!("{site}/page.html?{q}");
    let set = |on: bool| {
        settings::get_settings()
            .and_then(|mut s| {
                s.https_first = on;
                settings::save_settings(s)
            })
            .is_ok()
    };
    let warned = |url: &str| {
        poll(|| {
            tab(app, a).is_some_and(|t| {
                t.url == url
                    && t.problem
                        .as_ref()
                        .is_some_and(|p| p.kind == Kind::NoHttps && p.url == url)
            })
        })
    };
    let plain = |suffix: &str| {
        loaded(app, a, suffix)
            && tab(app, a).is_some_and(|t| t.problem.is_none() && t.url.starts_with("http://"))
            && poll(|| tab_eval(app, a, "document.title") == "\"Page\"")
    };
    let before = settings::get_settings().is_ok_and(|s| s.https_first);
    crate::https_first::any_host(true);

    // Off: the http page loads as it is.
    let off = set(false) && navigate(app, a, page("off")) && plain("?off");

    // On: the typed address is tried over https, which the fixture cannot answer.
    let typed = set(true) && navigate(app, a, page("on")) && warned(&page("on"));
    let seen = format!("{:?}", tab(app, a).map(|t| (t.url, t.problem)));
    let back = problem_action(app, a, "back")
        && poll(|| tab(app, a).is_some_and(|t| t.problem.is_none() && t.url.ends_with("?off")));

    // A link inside a page is tried over https too.
    tab_eval(app, a, format!("location.href = {:?}", page("link")));
    let linked = warned(&page("link"));
    let seen_link = format!("{:?}", tab(app, a).map(|t| (t.url, t.problem)));

    // Continue: over http, and no warning for this site again.
    let proceeded = problem_action(app, a, "proceed") && plain("?link");
    let again = navigate(app, a, page("again")) && plain("?again");

    crate::https_first::any_host(false);
    let restored = set(before);
    let pass = off && typed && back && linked && proceeded && again && restored;
    report(json!({
        "mode": "httpsfirst", "pass": pass, "off": off, "typed": typed, "back": back,
        "linked": linked, "proceeded": proceeded, "again": again, "restored": restored,
        "seen": seen, "seen_link": seen_link,
    }));
    pass
}

/// Do Not Track, Global Privacy Control and Block WebRTC (P3 Task 5): the two headers on a load
/// the app starts and on none the page starts, and the scripts in the page and in a frame of
/// another host; a changed switch holds from the next page.
fn privacysignals(app: &AppHandle, base: &str) -> bool {
    use ct_core::api::settings;
    use serde_json::Value;
    let a = reset(app);
    let before = settings::get_settings().ok();
    let set = |on: bool| {
        let saved = settings::get_settings()
            .and_then(|mut s| {
                s.do_not_track = on;
                s.gpc = on;
                s.block_webrtc = on;
                settings::save_settings(s)
            })
            .is_ok();
        // Saved as the screen saves them: Windows changes its scripts then, not at the next page.
        super::applied(app);
        saved
    };
    let read = |what: &str| {
        serde_json::from_str::<Value>(&tab_eval(app, a, format!("window.{what} || null")))
            .unwrap_or(Value::Null)
    };
    // The page with query `q` is loaded and its frame has reported.
    let shown =
        |q: &str| loaded(app, a, &format!("?{q}")) && poll(|| !read("__ct_frame").is_null());
    let go = |q: &str| navigate(app, a, format!("{base}/signals.html?{q}")) && shown(q);
    let headers = |dnt: &str, gpc: &str| read("__ct_headers") == json!({ "dnt": dnt, "gpc": gpc });
    // Each of the page and its frame: Global Privacy Control, Do Not Track and WebRTC as `on`.
    let signals = |on: bool| {
        ["__ct_own", "__ct_frame"].iter().all(|what| {
            let v = read(what);
            let rtc_off = on || cfg!(target_os = "linux");
            (v["gpc"] == "true") == on
                && (v["dnt"] == "1") == on
                && (v["rtc"] == "undefined") == rtc_off
        })
    };

    let off = set(false) && go("off") && headers("", "") && signals(false);
    let seen_off = format!("{} {}", read("__ct_own"), read("__ct_frame"));

    // All three on, the address typed: both headers, and the scripts in the page and the frame.
    let on = set(true) && go("on") && headers("1", "1") && signals(true);
    let seen_on = format!(
        "{} {} {}",
        read("__ct_headers"),
        read("__ct_own"),
        read("__ct_frame")
    );

    // A link the page follows carries no header (as Android); the scripts still run.
    tab_eval(app, a, "document.getElementById('link').click()");
    let link = shown("link") && headers("", "") && signals(true);

    // Off again: the next page has WebRTC and no header.
    let again = set(false) && go("again") && headers("", "") && signals(false);

    let restored = before.is_some_and(|s| settings::save_settings(s).is_ok());
    let pass = off && on && link && again && restored;
    report(json!({
        "mode": "privacysignals", "pass": pass, "off": off, "on": on, "link": link,
        "again": again, "restored": restored, "seen_off": seen_off, "seen_on": seen_on,
    }));
    pass
}

/// What the privacy report on show says: its site, its summary line, its rows as [title, detail],
/// its notes and its sub-headings. Null while no report is drawn.
fn report_shown(app: &AppHandle) -> serde_json::Value {
    let js = "(() => { const s = document.querySelector('ct-screen:not([hidden]) .screen-page'); if (!s || !s.querySelector('.report-site')) return ''; const text = (e) => e ? e.textContent : ''; return JSON.stringify({ site: text(s.querySelector('.report-site')), summary: text(s.querySelector('.report-summary')), rows: [...s.querySelectorAll('.card .row')].map((r) => [text(r.querySelector('.row-title')), text(r.querySelector('.row-sub'))]), notes: [...s.querySelectorAll('.screen-note')].map(text), subs: [...s.querySelectorAll('.report-sub')].map(text) }); })()";
    serde_json::from_str::<String>(&chrome_eval(app, js))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or(serde_json::Value::Null)
}

/// P3 Task 6: the privacy report. The site panel's Privacy report opens it in a tab after the
/// page: the blocked site, the other host with its one request, both cookies and the stored item.
/// Deleting one cookie leaves the other, in the report and in the page. Once the page's tab shows
/// another page, a delete still removes the cookie of the report's site and the storage is no
/// longer read. An incognito tab's report has none of the normal tabs' cookies. Delete all site
/// data asks first, then takes the cookies and the storage of the tab's page, which is another
/// page of the same origin by then.
fn privacyreport(app: &AppHandle, base: &str, log: &fixture::Log) -> bool {
    use crate::i18n::tr;
    let a = reset(app);
    let w = first(app);
    let url = format!("{base}/report.html");
    let page = navigate(app, a, url.clone())
        && loaded(app, a, "/report.html")
        && poll(|| tab(app, a).is_some_and(|t| t.blocked >= 1));
    // The page told of its other-host image too (pagekit `res`).
    std::thread::sleep(std::time::Duration::from_secs(2));

    // The way in: the site panel's row.
    chrome_eval(
        app,
        "document.querySelector('ct-toolbar .shield-button').click(); 1",
    );
    let panel = poll(|| crate::overlay::shown(w).as_deref() == Some("site"))
        && poll(|| {
            overlay_eval(
                app,
                w,
                format!(
                    "(() => {{ const b = [...document.querySelectorAll('.site-panel .site-link')].find(b => b.textContent === {:?}); if (!b) return false; const p = document.querySelector('.site-panel').getBoundingClientRect(); if (p.bottom > innerHeight) return false; b.click(); return true; }})()",
                    tr("privacy_report")
                ),
            ) == "true"
        });
    let panel_view = if panel {
        String::new()
    } else {
        format!(
            "shown={:?} {}",
            crate::overlay::shown(w),
            overlay_eval(
                app,
                w,
                "(() => { const p = document.querySelector('.site-panel'); return JSON.stringify({ links: [...document.querySelectorAll('.site-panel .site-link')].map(b => b.textContent), bottom: p?.getBoundingClientRect().bottom, inner: innerHeight }); })()",
            )
        )
    };
    let report_tab = || {
        let s = super::snapshot_in(app, w);
        s.tabs
            .into_iter()
            .find(|t| Some(t.id) == s.active && t.url.starts_with("ctbrowser://privacy/"))
    };
    let opened = poll(|| report_tab().is_some()) && poll(|| crate::overlay::shown(w).is_none());
    let r = report_tab();
    let tab_ok = r.as_ref().is_some_and(|t| {
        t.url == format!("ctbrowser://privacy/{url}")
            && !t.incognito
            && t.title == tr("privacy_report")
    });
    let after = {
        let s = super::snapshot_in(app, w);
        let at = |id: u32| s.tabs.iter().position(|t| t.id == id);
        r.as_ref().is_some_and(|t| at(t.id) == at(a).map(|i| i + 1))
    };

    let rows = |v: &serde_json::Value| -> Vec<(String, String)> {
        v["rows"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|r| {
                (
                    r[0].as_str().unwrap_or_default().to_string(),
                    r[1].as_str().unwrap_or_default().to_string(),
                )
            })
            .collect()
    };
    let has = |v: &serde_json::Value, title: &str, detail: &str| {
        rows(v)
            .iter()
            .any(|(t, d)| t == title && d.starts_with(detail))
    };
    let listed = |v: &serde_json::Value, key: &str, what: &str| {
        v[key]
            .as_array()
            .is_some_and(|l| l.iter().any(|n| n.as_str() == Some(what)))
    };
    let drawn = poll(|| has(&report_shown(app), "rp_key", ""));
    let first_view = report_shown(app);
    let blocked_n = tab(app, a).map_or(0, |t| t.blocked);
    let heading = first_view["site"] == "127.0.0.1"
        && first_view["summary"]
            == tr("blocked_x_other_sites_x")
                .replace("{1}", &blocked_n.to_string())
                .replace("{2}", "1");
    let requests = has(&first_view, "127.0.0.1", "1 request")
        && has(&first_view, "localhost", "1 request")
        && !listed(
            &first_view,
            "notes",
            &tr("nothing_was_blocked_on_this_page"),
        );
    let cookies = has(&first_view, "rp_a", "one") && has(&first_view, "rp_b", "two");
    let stored = listed(&first_view, "subs", &tr("local_storage"))
        && rows(&first_view)
            .iter()
            .any(|(t, d)| t == "rp_key" && d.ends_with("stored value"));

    // One cookie goes; the other stays, here and in the page.
    let click_delete = |name: &str| {
        chrome_eval(
            app,
            format!(
                "(() => {{ const w = [...document.querySelectorAll('ct-screen .row-wrap')].find(w => w.querySelector('.row-title')?.textContent === {name:?}); w?.querySelector('.row-actions button').click(); return !!w; }})()"
            ),
        ) == "true"
    };
    let page_cookie = |id: u32| {
        serde_json::from_str::<String>(&tab_eval(app, id, "document.cookie")).unwrap_or_default()
    };
    let read_a = poll(|| page_cookie(a).contains("rp_a=one"));
    let one_gone = read_a
        && click_delete("rp_a")
        && poll(|| {
            let v = report_shown(app);
            !has(&v, "rp_a", "") && has(&v, "rp_b", "two") && has(&v, "rp_key", "")
        })
        && poll(|| {
            let c = page_cookie(a);
            !c.contains("rp_a=") && c.contains("rp_b=two")
        });

    // The page's tab moves on: the delete still acts on the report's site; storage is not read.
    let moved = navigate(app, a, format!("{base}/page.html")) && loaded(app, a, "/page.html");
    let read_b = poll(|| page_cookie(a).contains("rp_b=two"));
    let still = read_b
        && click_delete("rp_b")
        && poll(|| {
            let v = report_shown(app);
            !has(&v, "rp_b", "")
                && listed(&v, "notes", &tr("no_cookies"))
                && listed(&v, "notes", &tr("nothing_stored"))
                && !has(&v, "rp_key", "")
        })
        && poll(|| !page_cookie(a).contains("rp_b="));
    // The requests are the snapshot it opened with.
    let snapshot = has(&report_shown(app), "localhost", "1 request");

    // Incognito: its own jar.
    let normal = navigate(app, a, format!("{base}/set-cookie")) && loaded(app, a, "/set-cookie");
    let i = on_main(app, move |x| x.state::<Tabs>().open(x, w, "", true)).unwrap_or(0);
    let private_page =
        navigate(app, i, format!("{base}/echo-cookie")) && loaded(app, i, "/echo-cookie");
    let private_open = on_main(app, move |x| x.state::<Tabs>().open_report(x, i)).is_ok();
    let private_tab = poll(|| report_tab().is_some_and(|t| t.incognito));
    let private_view = poll(|| {
        let v = report_shown(app);
        v["site"] == "127.0.0.1" && listed(&v, "notes", &tr("no_cookies")) && !has(&v, "ct", "")
    });
    // And the normal jar has that cookie: a report of the normal tab lists it.
    let normal_open = on_main(app, move |x| {
        let tabs = x.state::<Tabs>();
        tabs.activate(x, a);
        tabs.open_report(x, a)
    })
    .is_ok();
    let normal_view = poll(|| report_tab().is_some_and(|t| !t.incognito))
        && poll(|| has(&report_shown(app), "ct", "1"));

    // Delete all site data, with the tab on another page of the site that has read its cookie:
    // the cookie and what the page keeps go, its scripts no longer see the cookie (WebKit keeps
    // the page a copy of its own), and the site no longer gets it.
    let other = navigate(app, a, format!("{base}/echo-cookie")) && loaded(app, a, "/echo-cookie");
    tab_eval(app, a, "localStorage.setItem('rp_gone', '1'); 1");
    let read = poll(|| page_cookie(a).contains("ct=1"));
    let echoes = seen(log, "/echo-cookie");
    let asked = chrome_eval(
        app,
        format!(
            "(() => {{ const r = [...document.querySelectorAll('ct-screen .card button.row')].find(r => r.querySelector('.row-title')?.textContent === {:?}); r?.click(); return !!r; }})()",
            tr("delete_all_site_data")
        ),
    ) == "true"
        && poll(|| {
            chrome_eval(
                app,
                "(() => { const b = document.querySelector('dialog.sheet .sheet-button.primary'); b?.click(); return !!b; })()",
            ) == "true"
        });
    let kept = || tab_eval(app, a, "String(localStorage.getItem('rp_gone'))");
    let all_gone = read
        && asked
        && poll(|| {
            let v = report_shown(app);
            listed(&v, "notes", &tr("no_cookies")) && !has(&v, "ct", "")
        })
        && poll(|| !page_cookie(a).contains("ct=") && kept() == r#""null""#);
    // The page loaded again, without the cookie.
    let asked_for = || {
        let log = log.lock().unwrap();
        log.iter()
            .rev()
            .find(|l| l.starts_with("/echo-cookie"))
            .cloned()
    };
    let unsent = poll(|| seen(log, "/echo-cookie") > echoes)
        && asked_for().as_deref() == Some("/echo-cookie cookie=");
    let last_view = json!({ "view": report_shown(app), "cookie": page_cookie(a), "kept": kept(), "asked_for": asked_for() });

    let pass = page
        && panel
        && opened
        && tab_ok
        && after
        && drawn
        && heading
        && requests
        && cookies
        && stored
        && one_gone
        && moved
        && still
        && snapshot
        && normal
        && private_page
        && private_open
        && private_tab
        && private_view
        && normal_open
        && normal_view
        && other
        && all_gone
        && unsent;
    report(json!({
        "mode": "privacyreport", "pass": pass, "page": page, "panel": panel, "opened": opened,
        "tab": tab_ok, "after": after, "drawn": drawn, "heading": heading, "requests": requests,
        "cookies": cookies, "stored": stored, "one_gone": one_gone, "moved": moved,
        "still": still, "snapshot": snapshot, "normal": normal, "private_page": private_page,
        "private_open": private_open, "private_tab": private_tab, "private_view": private_view,
        "normal_open": normal_open, "normal_view": normal_view, "other": other,
        "all_gone": all_gone, "unsent": unsent, "panel_view": panel_view, "last": last_view, "seen": first_view,
    }));
    pass
}

/// P3 Task 7: Block element. The panel shows the hint, then a pick and its matches; Larger walks
/// up; a pick with another token changes nothing; Block stores the rule and hides the box at once,
/// Undo takes both back; Escape and a navigation end the session. The rule is taken out at the end.
fn picker(app: &AppHandle, base: &str) -> bool {
    use crate::i18n::tr;
    let a = reset(app);
    let w = first(app);
    let page = navigate(app, a, format!("{base}/picker.html")) && loaded(app, a, "/picker.html");
    let rule = "127.0.0.1###ad-box".to_string();
    let has_rule =
        || ct_core::api::adblock::my_filters().is_ok_and(|f| f.text.lines().any(|l| l == rule));
    let had_rule = has_rule();
    let panel = |js: &str| -> String {
        serde_json::from_str(&overlay_eval(app, w, js)).unwrap_or_default()
    };
    let line = || panel("document.querySelector('.picker-line')?.textContent ?? ''");
    let matches = || panel("document.querySelector('.picker-matches')?.textContent ?? ''");
    let shows = || crate::overlay::shown(w).as_deref() == Some("picker");
    let press = |n: usize| {
        overlay_eval(
            app,
            w,
            format!(
                "(() => {{ const b = document.querySelectorAll('.picker-actions button')[{n}]; if (!b || b.disabled) return false; b.click(); return true; }})()"
            ),
        ) == "true"
    };
    let display = || {
        tab_eval(
            app,
            a,
            "getComputedStyle(document.querySelector('#ad-box')).display",
        )
    };

    menu(app, "block-element");
    let hint = poll(shows)
        && poll(|| line() == tr("tap_the_part_to_block"))
        && panel(
            "[...document.querySelectorAll('.picker-actions button')].map(b => b.disabled).join()",
        ) == "true,true,false,true";

    // A click on the paragraph picks it.
    tab_eval(
        app,
        a,
        "(() => { const p = document.querySelector('.inner'); const r = p.getBoundingClientRect(); p.dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true, clientX: r.left + 4, clientY: r.top + r.height / 2 })); return 1 })()",
    );
    let one = tr("matches_x").replace("{1}", "1");
    let picked = poll(|| line() == "p.inner" && matches() == one);
    let larger = press(1) && poll(|| line() == "#ad-box" && matches() == one);

    // A pick without the session's token: the panel stays as it was.
    tab_eval(
        app,
        a,
        "window.__ctPost(JSON.stringify({ k: 'picker', token: 'forged', selector: '#text', count: 9 })); 1",
    );
    std::thread::sleep(std::time::Duration::from_millis(500));
    let forged = line() == "#ad-box" && matches() == one;

    // Block: the rule, the box hidden now, the note with Undo; the panel goes.
    // Smaller, Larger, Cancel, Block.
    let blocked = press(3)
        && poll(has_rule)
        && poll(|| display() == r#""none""#)
        && poll(|| note_text(app) == format!("{}|{}", tr("element_blocked"), tr("undo")))
        && poll(|| !shows());
    // Undo: the line goes and the box shows again.
    let undone = chrome_eval(
        app,
        "(() => { const b = document.querySelector('ct-toolbar .note-action'); if (!b || b.hidden) return false; b.click(); return true; })()",
    ) == "true"
        && poll(|| !has_rule())
        && poll(|| display() == r#""block""#);

    // Escape on the panel ends the session; so does a navigation.
    menu(app, "block-element");
    let again = poll(shows) && poll(|| line() == tr("tap_the_part_to_block"));
    overlay_eval(
        app,
        w,
        "document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true })); 1",
    );
    let escaped = poll(|| !shows())
        && poll(|| {
            tab_eval(
                app,
                a,
                "String(window.__ctPicker && document.querySelectorAll('div[aria-hidden=true]').length)",
            ) == r#""0""#
        });
    menu(app, "block-element");
    let third = poll(shows);
    let left = navigate(app, a, format!("{base}/page.html"))
        && loaded(app, a, "/page.html")
        && poll(|| !shows());

    // The owner's My filters as they were.
    if !had_rule && has_rule() {
        let _ = ct_core::api::adblock::remove_my_filter(rule.clone());
        on_main(app, |a| {
            if let Some(dir) = crate::core::dir() {
                let _ = a.state::<crate::Shell>().engine.refresh(&dir);
            }
        });
    }
    let pass = page
        && !had_rule
        && hint
        && picked
        && larger
        && forged
        && blocked
        && undone
        && again
        && escaped
        && third
        && left;
    report(json!({
        "mode": "picker", "pass": pass, "page": page, "had_rule": had_rule, "hint": hint,
        "picked": picked, "larger": larger, "forged": forged, "blocked": blocked, "undone": undone,
        "again": again, "escaped": escaped, "third": third, "left": left,
        "line": line(), "matches": matches(), "note": note_text(app), "display": display(),
    }));
    pass
}
