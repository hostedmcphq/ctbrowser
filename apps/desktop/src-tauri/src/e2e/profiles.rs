//! Profiles (docs/superpowers/specs/2026-12-19-profiles-design.md): cookies, storage, history and
//! tabs stay with their profile through two switches, in every window; a download goes on and lands
//! in the list of the profile that started it; incognito tabs are asked about; a deleted profile
//! leaves nothing. Then the same from the toolbar's avatar, its panel and Settings.
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::json;
use tauri::{AppHandle, Manager};

use super::{
    chrome_eval_in, fixture, on_main, overlay_eval, poll, poll_for, report, reset, seen, tab_eval,
    windows,
};
use crate::profiles;
use crate::tabs::Tabs;

/// Every window's tabs, by address, with the active one marked.
fn strips(app: &AppHandle) -> Vec<Vec<String>> {
    on_main(app, |a| {
        let tabs = a.state::<Tabs>();
        tabs.windows()
            .into_iter()
            .map(|w| {
                let s = tabs.snapshot(w);
                s.tabs
                    .iter()
                    .map(|t| {
                        let mark = if s.active == Some(t.id) { "*" } else { "" };
                        // Without the origin: "/page.html?main".
                        let path = t.url.splitn(4, '/').nth(3);
                        format!("{mark}{}", path.map_or(t.url.clone(), |p| format!("/{p}")))
                    })
                    .collect()
            })
            .collect()
    })
}

/// `url` in a new tab of the focused window, loaded: a new tab shows its address at once, so the
/// page's title is what tells.
fn load(app: &AppHandle, url: String) -> u32 {
    load_in(app, here(app), url)
}

/// The same in window `w`.
fn load_in(app: &AppHandle, w: u32, url: String) -> u32 {
    let id = on_main(app, move |a| a.state::<Tabs>().open(a, w, &url, false)).expect("tab");
    poll(|| {
        on_main(app, move |a| a.state::<Tabs>().tab(id))
            .is_some_and(|t| !t.title.is_empty() && !t.loading)
    });
    id
}

fn history(url: &str) -> bool {
    ct_core::api::history::list_history(None, 500)
        .is_ok_and(|h| h.iter().any(|e| e.url.contains(url)))
}

fn downloads_named(name: &str, profile: Option<String>) -> Vec<String> {
    ct_core::api::downloads::list_downloads(profile)
        .unwrap_or_default()
        .into_iter()
        .filter(|d| d.file_name.starts_with(name))
        .map(|d| format!("{:?}", d.status))
        .collect()
}

pub fn run(app: &AppHandle, base: &str, log: &fixture::Log) -> bool {
    let blank = reset(app);
    let main = crate::profiles::active_id();
    let port = base.rsplit(':').next().unwrap_or("0").to_string();
    let settings = ct_core::api::settings::get_settings().expect("settings");
    let mut quiet = settings.clone();
    quiet.download_ask = false;
    quiet.secure_dns = "https://e2e.test/dns-query".into();
    let _ = ct_core::api::settings::save_settings(quiet);
    on_main(app, crate::settings_applied);

    // Main: a cookie, local storage, a second window.
    load(app, format!("{base}/set-cookie"));
    let page = load(app, format!("{base}/page.html?main"));
    tab_eval(app, page, "localStorage.setItem('who', 'main'); 1");
    let _ = on_main(app, move |a| a.state::<Tabs>().close(a, blank));
    let second = on_main(app, |a| a.state::<Tabs>().new_window(a, None)).expect("window");
    let has_tab =
        |w: u32| poll(|| on_main(app, move |a| !a.state::<Tabs>().snapshot(w).tabs.is_empty()));
    let _ = has_tab(second);
    load(app, format!("{base}/find.html?second"));
    load(app, format!("{base}/download-slow.html"));
    let slow = on_main(app, |a| {
        let tabs = a.state::<Tabs>();
        tabs.snapshot(tabs.focused().unwrap()).active
    })
    .expect("active");
    // Other modes on the same data leave downloads of that name.
    let had = downloads_named("slow-check", None).len();
    tab_eval(app, slow, "document.getElementById('file').click(); 1");
    let going = poll(|| profiles_running() == 1);
    let before = strips(app);

    // A new profile does not open by itself; opened, it starts empty in one window.
    let work = profiles::create(app, " Work ".into(), 3).expect("create");
    let stays = profiles::active_id() == main && work.name == "Work";
    let switched = profiles::switch(app, work.id.clone(), false) == Ok(true);
    let one = windows(app).len() == 1 && strips(app) == vec![vec!["*about:blank".to_string()]];
    let closed = poll(|| app.windows().len() == 1);
    let own = profiles::active_id() == work.id && !history("find.html");
    load(app, format!("{base}/echo-cookie?work"));
    let no_cookie = seen(log, "/echo-cookie?work cookie=") == 1
        && seen(log, "/echo-cookie?work cookie=ct") == 0;
    let w_page = load(app, format!("{base}/page.html?work"));
    let no_storage = tab_eval(app, w_page, "String(localStorage.getItem('who'))") == "\"null\"";
    // Its store goes through Secure DNS too.
    let before_dns = crate::secure_dns::connections();
    // Linux and Windows tunnel https only, and the fixture speaks no TLS: there the tunnel is
    // the proof.
    let tunnels_only = cfg!(any(target_os = "linux", windows));
    let scheme = if tunnels_only { "https" } else { "http" };
    let named = load(app, format!("{scheme}://dns.e2e.test:{port}/dns-page"));
    let dns = poll_for(Duration::from_secs(15), || {
        tunnels_only
            || on_main(app, move |a| a.state::<Tabs>().tab(named))
                .is_some_and(|t| t.title == "dns ok")
    }) && poll_for(Duration::from_secs(15), || {
        crate::secure_dns::connections() > before_dns
    });
    let _ = on_main(app, move |a| a.state::<Tabs>().close(a, named));
    // Main's download ends in Main's list, unseen here; its webview goes with it.
    let landed = poll_for(Duration::from_secs(20), || {
        downloads_named("slow-check", Some(main.clone())) == vec!["Done"; had + 1]
    }) && downloads_named("slow-check", None).is_empty();
    let rested = poll(|| app.get_webview(&crate::tabs::label(slow)).is_none());

    // Back: both windows with their tabs, the cookie and the history.
    let back = profiles::switch(app, main.clone(), false) == Ok(true);
    let after = strips(app);
    let same = after.len() == 2 && sorted(&after) == sorted(&before);
    load(app, format!("{base}/echo-cookie?back"));
    let cookie = seen(log, "/echo-cookie?back cookie=ct=1") == 1;
    let mine = history("find.html") && !history("page.html?work");

    // Incognito tabs close on a switch: asked first, and nothing happens until it is sure.
    let secret = on_main(app, |a| {
        let tabs = a.state::<Tabs>();
        tabs.open(a, tabs.focused().unwrap(), "", true)
    })
    .expect("incognito");
    let asked = profiles::switch(app, work.id.clone(), false) == Ok(false)
        && profiles::active_id() == main
        && on_main(app, move |a| a.state::<Tabs>().tab(secret)).is_some();
    let forced = profiles::switch(app, work.id.clone(), true) == Ok(true)
        && !on_main(app, |a| a.state::<Tabs>().incognito_open());
    let again = strips(app)
        == vec![vec![
            "/echo-cookie?work".to_string(),
            "*/page.html?work".to_string(),
        ]];

    let closing = switch_while_closing(app, &main, &work.id);
    let ui = ui(app, &main, &work.id);
    let speed = speed(app, base, &main, &work.id);

    // Deleting: never the active one or Main; then folder, store and icons are gone.
    let _ = profiles::switch(app, work.id.clone(), true);
    // A cookie that outlives the page, for `held_empty` to miss.
    let last = load(app, format!("{base}/page.html?last"));
    let marked = tab_eval(
        app,
        last,
        "document.cookie = 'left=1; max-age=86400; path=/'; String(document.cookie)",
    )
    .contains("left=1");
    let refused = profiles::delete(app, &work.id).is_err() && profiles::delete(app, &main).is_err();
    let _ = profiles::switch(app, main.clone(), true);
    let kept = profiles::web_kept(app, &work.id);
    let folder = crate::core::dir()
        .map(|d| d.join("profiles").join(&work.id))
        .expect("data");
    let there = folder.is_dir();
    let deleted = profiles::delete(app, &work.id).is_ok();
    let gone = poll_for(Duration::from_secs(15), || !folder.exists())
        && ct_core::api::profiles::list().is_ok_and(|p| p.profiles.len() == 1)
        && (poll_for(Duration::from_secs(15), || {
            !profiles::web_kept(app, &work.id)
        }) || held_empty(app, &work.id));

    tidy();
    let _ = ct_core::api::settings::save_settings(settings);
    on_main(app, crate::settings_applied);
    let checks = json!({"going": going, "stays": stays, "switched": switched, "one": one, "closed": closed,
        "own": own, "no_cookie": no_cookie, "no_storage": no_storage, "dns": dns, "landed": landed,
        "rested": rested, "back": back, "same": same, "cookie": cookie, "mine": mine, "asked": asked,
        "forced": forced, "again": again, "closing": closing, "marked": marked, "refused": refused, "store": kept && there, "deleted": deleted, "gone": gone});
    let ok = |v: &serde_json::Value| {
        v.as_object()
            .is_some_and(|o| o.values().all(|b| b.as_bool() == Some(true)))
    };
    let fast = json!({"smooth": speed["smooth"], "both_open": speed["both_open"]});
    let pass = ok(&checks) && ok(&ui) && ok(&fast);
    let failed: Vec<String> = [&checks, &ui, &fast]
        .iter()
        .filter_map(|v| v.as_object())
        .flat_map(|o| o.iter())
        .filter(|(_, b)| b.as_bool() != Some(true))
        .map(|(k, _)| k.clone())
        .collect();
    report(
        json!({"check": "profiles", "pass": pass, "failed": failed, "speed": speed, "before": before, "after": after,
        "now": strips(app)}),
    );
    pass
}

/// Now and then WebView2 holds a deleted profile's files until the app quits, with no page of ours on
/// it (2 of 122 runs, 31 December 2026). They must be empty then; the next start's sweep takes them.
fn held_empty(app: &AppHandle, id: &str) -> bool {
    #[cfg(windows)]
    {
        let left = crate::site_data::cookies(app, id);
        eprintln!("WebView2 still holds the deleted profile, cookies: {left:?}");
        left == Ok(0)
    }
    #[cfg(not(windows))]
    {
        let _ = (app, id);
        false
    }
}

/// A window whose last tab closed is on the list until the system has taken it away. A switch in that
/// moment keeps a window that stays: with the closing one, every window went and the app quit (Linux
/// and Windows, 31 December 2026). Starts and ends in `work`.
fn switch_while_closing(app: &AppHandle, main: &str, work: &str) -> bool {
    let has_tab =
        |w: u32| poll(|| on_main(app, move |a| !a.state::<Tabs>().snapshot(w).tabs.is_empty()));
    let stays = here(app);
    let goes = on_main(app, |a| a.state::<Tabs>().new_window(a, None)).expect("window");
    let filled = has_tab(goes);
    let to = main.to_string();
    let went = on_main(app, move |a| {
        let tabs = a.state::<Tabs>();
        tabs.set_focused(goes);
        for t in tabs.snapshot(goes).tabs {
            let _ = tabs.close(a, t.id);
        }
        tabs.switch_profile(a, &to).is_ok()
    });
    let there = poll(|| !app.windows().contains_key(&crate::window::label(goes)))
        && app.windows().contains_key(&crate::window::label(stays))
        && windows(app) == [stays]
        && active(main);
    // Main's other window, which `profiles::switch` would have opened.
    while on_main(app, |a| a.state::<Tabs>().open_next_window(a)) {}
    filled && went && there && profiles::switch(app, work.into(), true) == Ok(true)
}

/// What goes on, or must not, for a profile that was left (review of 19 December 2026): its
/// downloads live through windows closing, files waiting for Wi-Fi start in its store and keep their
/// row, a list's search is not carried over, and a run that ended left nothing "downloading".
pub fn left(app: &AppHandle, base: &str) -> bool {
    use ct_core::api::downloads as dl;
    use ct_core::domain::model::DownloadStatus;
    reset(app);
    let main = profiles::active_id();
    let settings = ct_core::api::settings::get_settings().expect("settings");
    let mut quiet = settings.clone();
    quiet.download_ask = false;
    quiet.download_wifi_only_mb = 20;
    let _ = ct_core::api::settings::save_settings(quiet);
    crate::network_cost::set(Some(false));
    crate::wifi_wait::check_every(300);
    let dir = std::path::PathBuf::from(
        std::env::var("CT_DESKTOP_DOWNLOADS").expect("CT_DESKTOP_DOWNLOADS"),
    );
    let status = |end: &str, profile: &str| {
        dl::list_downloads(Some(profile.into()))
            .unwrap_or_default()
            .into_iter()
            .filter(|d| d.url.ends_with(end))
            .map(|d| format!("{:?}", d.status))
            .collect::<Vec<_>>()
    };
    // A page of its own per file: a link to `url`, pressed.
    let fetch = |url: &str| {
        let page = load(app, format!("{base}/page.html?from{}", url.len()));
        tab_eval(
            app,
            page,
            format!(
                "(() => {{ const l = document.createElement('a'); l.href = {url:?}; document.body.append(l); l.click(); return 1 }})()"
            ),
        );
        page
    };
    let second_window = || {
        let n = on_main(app, |a| a.state::<Tabs>().new_window(a, None)).expect("window");
        poll(|| on_main(app, move |a| !a.state::<Tabs>().snapshot(n).tabs.is_empty()));
        n
    };
    let close_window = |n: u32| {
        on_main(app, move |a| {
            a.get_window(&crate::window::label(n)).map(|w| w.close())
        });
        poll(|| app.get_window(&crate::window::label(n)).is_none())
    };
    let wait = Duration::from_secs(12);

    // A closed tab's download goes on (WebKit's does, unheard, when its webview just goes).
    let closing = fetch("/slow.bin?tab");
    let ran = poll(|| status("/slow.bin?tab", &main) == ["Running"]);
    let _ = load(app, format!("{base}/page.html?stay"));
    let _ = on_main(app, move |a| a.state::<Tabs>().close(a, closing));
    let tab_closed = ran && poll_for(wait, || status("/slow.bin?tab", &main) == ["Done"]);

    // A row an earlier run left "downloading" fails when its profile first opens.
    let work = profiles::create(app, "Work".into(), 3).expect("create");
    let stale = dl::create_download(
        format!("{base}/stale.bin"),
        "stale.bin".into(),
        None,
        None,
        false,
        Some(work.id.clone()),
    )
    .and_then(|r| {
        dl::update_download_status(
            r.id,
            DownloadStatus::Running,
            None,
            None,
            Some(work.id.clone()),
        )
    })
    .is_ok();

    // Left while it downloads, then the window its webview rests in closes: it goes on in another.
    // The 12 s download: switching and a second window took over 4 s on CI (28 December 2026).
    let home = here(app);
    fetch("/slow.bin?window-long");
    let mut windows_ok = poll(|| status("/slow.bin?window-long", &main) == ["Running"]);
    windows_ok &= profiles::switch(app, work.id.clone(), true) == Ok(true);
    let other = second_window();
    let on_its_way = status("/slow.bin?window-long", &main) == ["Running"];
    let moved = windows_ok
        && close_window(home)
        && on_its_way
        && windows(app) == vec![other]
        && poll_for(Duration::from_secs(30), || {
            status("/slow.bin?window-long", &main) == ["Done"]
        });
    let stale = stale && poll(|| status("/stale.bin", &work.id) == ["Failed"]);

    // The same address in both profiles, the left one deleted: only its own download ends.
    let same = profiles::switch(app, main.clone(), true) == Ok(true) && {
        let _ = profiles::switch(app, work.id.clone(), true);
        let temp = profiles::create(app, "Temp".into(), 1).expect("create");
        let _ = profiles::switch(app, temp.id.clone(), true);
        fetch("/slow.bin?same");
        let first = poll(|| status("/slow.bin?same", &temp.id) == ["Running"]);
        let _ = profiles::switch(app, work.id.clone(), true);
        fetch("/slow.bin?same");
        let both = poll(|| status("/slow.bin?same", &work.id) == ["Running"]);
        let deleted = profiles::delete(app, &temp.id).is_ok();
        first
            && both
            && deleted
            && poll_for(wait, || status("/slow.bin?same", &work.id) == ["Done"])
    };

    // Waiting for Wi-Fi when its profile is left: it starts there, in that profile's list and row.
    crate::network_cost::set(Some(true));
    fetch("/big.bin?left");
    let held = poll(|| status("/big.bin?left", &work.id) == ["Paused"]);
    let row = dl::list_downloads(Some(work.id.clone()))
        .unwrap_or_default()
        .iter()
        .find(|d| d.url.ends_with("/big.bin?left"))
        .map(|d| d.id);
    let _ = profiles::switch(app, main.clone(), true);
    let before = dl::list_downloads(None).unwrap_or_default().len();
    crate::network_cost::set(Some(false));
    let waited =
        held && poll_for(Duration::from_secs(30), || {
            status("/big.bin?left", &work.id) == ["Done"]
        }) && dl::list_downloads(Some(work.id.clone()))
            .unwrap_or_default()
            .iter()
            .any(|d| Some(d.id) == row && d.url.ends_with("/big.bin?left"))
            && dl::list_downloads(None).unwrap_or_default().len() == before;

    // Clear browsing data of a profile that is not on show any more clears nothing.
    let shown = profiles::active_id();
    let hidden = if shown == main { &work.id } else { &main };
    let clear = |of: &str| {
        tauri::async_runtime::block_on(crate::commands::browsing_data_clear(
            app.clone(),
            of.into(),
            ct_core::domain::model::ClearRange::All,
            true,
            true,
            true,
        ))
    };
    let had = !ct_core::api::history::list_history(None, 5)
        .unwrap_or_default()
        .is_empty();
    let refused = had
        && clear(hidden).is_err()
        && !ct_core::api::history::list_history(None, 5)
            .unwrap_or_default()
            .is_empty();
    let cleared = clear(&shown).is_ok()
        && ct_core::api::history::list_history(None, 5)
            .unwrap_or_default()
            .is_empty();

    // What one profile searched for is not on the other's screens.
    let mut searches = serde_json::Map::new();
    for (address, label) in [
        ("ctbrowser://history", crate::i18n::tr("search_history")),
        ("ctbrowser://downloads", crate::i18n::tr("search_downloads")),
    ] {
        let field = format!("document.querySelector('.search-input[aria-label=\"{label}\"]')");
        let show = || {
            on_main(app, move |a| {
                let tabs = a.state::<Tabs>();
                let w = tabs.focused().expect("a window");
                tabs.open_screen(a, w, address)
            })
            .is_ok()
                && chrome_says(app, &format!("!!{field}"), "true")
        };
        let typed = show()
            && chrome_says(
                app,
                &format!(
                    "(() => {{ const i = {field}; i.value = 'secret'; i.dispatchEvent(new Event('input')); return i.value; }})()"
                ),
                "\"secret\"",
            );
        std::thread::sleep(Duration::from_millis(400));
        let to = match profiles::active_id() == main {
            true => work.id.clone(),
            false => main.clone(),
        };
        let _ = profiles::switch(app, to, true);
        let shown = show();
        std::thread::sleep(Duration::from_millis(1500));
        let clean = typed && shown && chrome_says(app, &format!("{field}.value"), "\"\"");
        searches.insert(address.into(), clean.into());
    }

    // The last window closes while a left profile's download rests in it: the row fails. Windows
    // and Linux quit with their last window (the row fails when its profile next opens, `stale`).
    let last = !cfg!(target_os = "macos") || {
        let _ = profiles::switch(app, work.id.clone(), true);
        fetch("/slow.bin?last");
        poll(|| status("/slow.bin?last", &work.id) == ["Running"])
    } && {
        let _ = profiles::switch(app, main.clone(), true);
        for n in windows(app) {
            close_window(n);
        }
        poll_for(wait, || status("/slow.bin?last", &work.id) == ["Failed"])
    };
    let files: Vec<(String, u64)> = std::fs::read_dir(&dir).map_or(Vec::new(), |d| {
        d.flatten()
            .map(|f| {
                let name = f.file_name().to_string_lossy().into_owned();
                (name, f.metadata().map_or(0, |m| m.len()))
            })
            .filter(|(name, _)| name.starts_with("slow"))
            .collect()
    });
    let parts = files.iter().filter(|(_, size)| *size < 1_048_576).count();

    let rows = |id: &str| {
        dl::list_downloads(Some(id.into()))
            .unwrap_or_default()
            .into_iter()
            .map(|d| format!("{} {:?}", d.url.rsplit('/').next().unwrap_or(""), d.status))
            .collect::<Vec<_>>()
    };
    let (in_main, in_work) = (rows(&main), rows(&work.id));
    // As the next mode wants it: Main alone, nothing downloaded.
    let _ = profiles::switch(app, main.clone(), true);
    let _ = profiles::delete(app, &work.id);
    for d in dl::list_downloads(None).unwrap_or_default() {
        let _ = crate::downloads::remove(d.id, true);
    }
    tidy();
    let _ = ct_core::api::settings::save_settings(settings);
    let checks = json!({"tab_closed": tab_closed, "stale": stale, "moved": moved, "same": same, "waited": waited, "clear_refused": refused, "cleared": cleared,
        "search_history": searches["ctbrowser://history"], "search_downloads": searches["ctbrowser://downloads"],
        "last_window": last, "no_parts": parts == 0});
    let pass = checks
        .as_object()
        .is_some_and(|o| o.values().all(|v| v == true));
    report(
        json!({"check": "profiles-left", "pass": pass, "checks": checks, "main": in_main, "work": in_work, "files": files}),
    );
    pass
}

/// Takes the files these modes downloaded off the folder, which a deleted profile leaves there: the
/// other download modes count on theirs being new.
fn tidy() {
    let dir = std::env::var("CT_DESKTOP_DOWNLOADS").unwrap_or_default();
    for f in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = f.file_name().to_string_lossy().into_owned();
        if name.starts_with("slow-check") || name.starts_with("big-check") {
            let _ = std::fs::remove_file(f.path());
        }
    }
}

fn profiles_running() -> usize {
    crate::downloads::running_bytes().len()
}

/// The windows in any order, without blank tabs: a session does not keep those.
fn sorted(strips: &[Vec<String>]) -> Vec<Vec<String>> {
    let kept = |w: &Vec<String>| w.iter().filter(|u| *u != "about:blank").cloned().collect();
    let mut all: Vec<Vec<String>> = strips.iter().map(kept).collect();
    all.sort();
    all
}

/// The window in use.
fn here(app: &AppHandle) -> u32 {
    on_main(app, |a| a.state::<Tabs>().focused()).expect("a window")
}

/// `js` in that window's chrome gives `want` (JSON) in time.
fn chrome_says(app: &AppHandle, js: &str, want: &str) -> bool {
    poll(|| chrome_eval_in(app, here(app), js) == want)
}

/// The same in its overlay.
fn overlay_says(app: &AppHandle, js: &str, want: &str) -> bool {
    poll(|| overlay_eval(app, here(app), js) == want)
}

const AVATAR: &str = "(() => { const b = document.querySelector('.profile-button'); \
    return b.hidden ? 'hidden' : b.textContent + '|' + b.title; })()";
const ROWS: &str = "[...document.querySelectorAll('.sheet-row')]\
    .map(r => (r.getAttribute('aria-checked') === 'true' ? '*' : '') + r.querySelector('.sheet-row-text').firstChild.textContent).join('|')";

/// The avatar pressed, its panel open and drawn.
fn open_panel(app: &AppHandle) -> bool {
    let w = here(app);
    chrome_eval_in(
        app,
        w,
        "document.querySelector('.profile-button').click(); 1",
    );
    poll(|| on_main(app, move |_| crate::overlay::shown(w)).as_deref() == Some("profiles"))
        && overlay_says(
            app,
            "!!document.querySelector('.profile-add, .sheet-row')",
            "true",
        )
}

/// The element at `css` in the overlay pressed, once it is there.
fn press(app: &AppHandle, css: &str) -> bool {
    poll(|| {
        overlay_eval(
            app,
            here(app),
            format!(
                "(() => {{ const b = document.querySelector({css:?}); b?.click(); return !!b; }})()"
            ),
        ) == "true"
    })
}

fn panel_gone(app: &AppHandle) -> bool {
    poll(|| {
        on_main(app, |a| {
            crate::overlay::shown(a.state::<Tabs>().focused().unwrap_or(0))
        })
        .is_none()
    })
}

fn active(id: &str) -> bool {
    poll(|| profiles::active_id() == id)
}

/// The avatar, its panel and Settings › Profiles. Starts in profile `work`, ends in it.
fn ui(app: &AppHandle, main: &str, work: &str) -> serde_json::Value {
    let avatar = chrome_says(app, AVATAR, "\"W|Profile: Work\"");
    let panel = open_panel(app) && overlay_says(app, ROWS, "\"Main|*Work|Add profile\"");
    let fits = overlay_says(
        app,
        "Math.abs(document.querySelector('.sheet').getBoundingClientRect().height + 2 - innerHeight) <= 1",
        "true",
    );
    let row = |id: &str| format!(".sheet-row[data-profile=\"{id}\"]");
    // The keyboard: on the active row, arrows walk, Escape goes back to the avatar.
    let on_row = "document.activeElement?.dataset.profile ?? ''";
    let key = |name: &str| {
        overlay_eval(
            app,
            here(app),
            format!(
                "document.activeElement.dispatchEvent(new KeyboardEvent('keydown', {{ key: {name:?}, bubbles: true, cancelable: true }}))"
            ),
        )
    };
    let mut keys = overlay_says(app, on_row, &format!("{work:?}"));
    key("ArrowDown");
    keys &= overlay_says(app, on_row, &format!("{main:?}"));
    key("Escape");
    keys &= panel_gone(app)
        && chrome_says(
            app,
            "document.activeElement?.className ?? ''",
            "\"icon-button profile-button\"",
        );
    let picked = open_panel(app) && press(app, &row(main)) && active(main) && panel_gone(app);
    // The tab in front when an incognito one covered it. The profile is active before its windows
    // are back: the others open one turn of the main thread each, and it may be in one of them.
    let front = poll(|| {
        strips(app)
            .iter()
            .flatten()
            .any(|t| t == "*/echo-cookie?back")
    });
    let follows = chrome_says(app, AVATAR, "\"M|Profile: Main\"");

    // With an incognito tab: hidden over it, and a switch asks in the panel.
    let secret = on_main(app, |a| {
        let tabs = a.state::<Tabs>();
        let w = tabs.focused().unwrap();
        let before = tabs.snapshot(w).active.unwrap();
        tabs.open(a, w, "", true).map(|id| (id, before))
    })
    .expect("incognito");
    let covered = chrome_says(app, AVATAR, "\"hidden\"");
    on_main(app, move |a| a.state::<Tabs>().activate(a, secret.1));
    let question = "document.querySelector('.sheet.question .sheet-line')?.textContent ?? ''";
    let asks = chrome_says(app, AVATAR, "\"M|Profile: Main\"")
        && open_panel(app)
        && press(app, &row(work))
        && overlay_says(app, question, "\"Your incognito tabs will close.\"");
    let cancelled = press(app, ".sheet-button:not(.primary)") && panel_gone(app) && active(main);
    let agreed = open_panel(app)
        && press(app, &row(work))
        && overlay_says(app, question, "\"Your incognito tabs will close.\"")
        && press(app, ".sheet-button.primary")
        && active(work)
        && !on_main(app, |a| a.state::<Tabs>().incognito_open());

    // Add: a nameless one is not made; with a name it is made and opened.
    let fill = "(() => { const f = document.querySelector('.profile-name'); if (!f) return false; \
        document.querySelector('form.sheet').requestSubmit(); if (!f.classList.contains('wrong')) return false; \
        f.value = ' Kids '; document.querySelector('.ge-color[data-color=\"4\"]').click(); \
        document.querySelector('form.sheet').requestSubmit(); return true; })()";
    let named = |name: &str| {
        ct_core::api::profiles::list()
            .ok()
            .and_then(|p| p.profiles.into_iter().find(|p| p.name == name))
    };
    let added = open_panel(app)
        && press(app, ".profile-add")
        && overlay_says(app, fill, "true")
        && poll(|| named("Kids").is_some_and(|p| p.color == 4 && profiles::active_id() == p.id))
        && chrome_says(app, AVATAR, "\"K|Profile: Kids\"");

    // Manage: Settings › Profiles; a row renames, recolours and deletes.
    let rows = "[...document.querySelectorAll('ct-screen .card .row-title')].map(r => r.textContent).join('|')";
    let current = "document.querySelector('.shell-item[aria-current]')?.textContent ?? ''";
    let settings = open_panel(app)
        && press(app, ".sheet > .sheet-button")
        && panel_gone(app)
        && chrome_says(app, current, "\"Profiles\"")
        && chrome_says(app, rows, "\"Main|Work|Kids|Add profile\"");
    let click_row = |name: &str| {
        chrome_says(
            app,
            &format!(
                "(() => {{ const r = [...document.querySelectorAll('ct-screen button.row')].find(r => r.querySelector('.row-title').textContent === {name:?}); r?.click(); return !!r; }})()"
            ),
            "true",
        )
    };
    let renamed = click_row("Kids")
        && chrome_says(
            app,
            "(() => { const f = document.querySelector('dialog.sheet .profile-name'); if (!f) return false; f.value = 'Home'; \
             document.querySelector('dialog.sheet form').requestSubmit(); return true; })()",
            "true",
        )
        && poll(|| named("Home").is_some())
        && chrome_says(app, AVATAR, "\"H|Profile: Home\"")
        && chrome_says(app, rows, "\"Main|Work|Home|Add profile\"");
    let in_dialog = |css: &str| {
        chrome_says(
            app,
            &format!(
                "(() => {{ const b = document.querySelector('dialog.sheet {css}'); b?.click(); return !!b; }})()"
            ),
            "true",
        )
    };
    let removed = click_row("Home")
        && in_dialog(".sheet-row.alert")
        && in_dialog(".question .sheet-button.primary.alert")
        && active(main)
        && poll(|| named("Home").is_none())
        && chrome_says(app, AVATAR, "\"M|Profile: Main\"");

    // Five at most: no more Add in the panel.
    let more: Vec<String> = ["A", "B", "C"]
        .iter()
        .filter_map(|n| profiles::create(app, (*n).into(), 5).ok().map(|p| p.id))
        .collect();
    let full = open_panel(app) && overlay_says(app, ROWS, "\"*Main|Work|A|B|C\"");
    let w = here(app);
    on_main(app, move |a| crate::overlay::hide(a, w));
    for id in &more {
        let _ = profiles::delete(app, id);
    }
    let _ = profiles::switch(app, work.into(), true);
    json!({"avatar": avatar, "panel": panel, "fits": fits, "keys": keys, "picked": picked, "front": front, "follows": follows,
        "covered": covered, "asks": asks, "cancelled": cancelled, "agreed": agreed, "added": added,
        "settings": settings, "renamed": renamed, "removed": removed, "full": full && more.len() == 3})
}

/// How long the app's main thread answers nobody while `work` runs, in ms: the longest gap between
/// two answers to a thread that keeps asking.
fn longest_stall(app: &AppHandle, work: impl FnOnce()) -> u64 {
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
    let (going, worst) = (Arc::new(AtomicBool::new(true)), Arc::new(AtomicU64::new(0)));
    let asking = {
        let (app, going, worst) = (app.clone(), going.clone(), worst.clone());
        std::thread::spawn(move || {
            while going.load(Relaxed) {
                let asked = Instant::now();
                on_main(&app, |_| ());
                worst.fetch_max(asked.elapsed().as_millis() as u64, Relaxed);
                std::thread::sleep(Duration::from_millis(1));
            }
        })
    };
    work();
    going.store(false, Relaxed);
    let _ = asking.join();
    worst.load(Relaxed)
}

/// The chrome of window `w` notes when its strip shows `n` tabs whose names hold `mark`.
fn watch_strip(app: &AppHandle, w: u32, n: usize, mark: &str) {
    chrome_eval_in(
        app,
        w,
        format!(
            "(() => {{ window.ctDrawn = 0; window.ctStrip?.disconnect(); \
             const drawn = () => {{ const t = [...document.querySelectorAll('ct-tabstrip .tab')]; \
               if (!window.ctDrawn && t.length === {n} && t.every(e => (e.title + e.textContent).includes({mark:?}))) window.ctDrawn = Date.now(); }}; \
             window.ctStrip = new MutationObserver(drawn); \
             window.ctStrip.observe(document.querySelector('ct-tabstrip'), {{ childList: true, subtree: true, characterData: true, attributes: true }}); return 1; }})()"
        ),
    );
}

/// A switch with a dozen open pages on each side (owner, 19 December 2026: "must be smooth"): from
/// the click in the panel until the other tabs are in the strip, and how long the main thread is
/// held, beside what opening one restored tab takes. Starts and ends in profile `work`.
fn speed(app: &AppHandle, base: &str, main: &str, work: &str) -> serde_json::Value {
    const TABS: usize = 12;
    let fill = |id: &str, mark: &str| {
        let _ = profiles::switch(app, id.into(), true);
        // All in one window, picked once: right after a switch the focused window can still
        // change (a Linux window manager says so late), and on the arm64 runner the first tab
        // went to another window than the other eleven (28 December 2026).
        let w = here(app);
        let keep: Vec<u32> = (0..TABS)
            .map(|i| load_in(app, w, format!("{base}/titled.html?{mark}{i}")))
            .collect();
        // Only these, in one window.
        on_main(app, move |a| {
            let tabs = a.state::<Tabs>();
            for w in tabs.windows() {
                for t in tabs.snapshot(w).tabs {
                    if !keep.contains(&t.id) {
                        let _ = tabs.close(a, t.id);
                    }
                }
            }
        });
    };
    fill(main, "main");
    fill(work, "work");
    let measure = |to: &str, mark: &str| {
        // Every page of this side awake: the most there is to take down.
        let ids: Vec<u32> = super::snapshot_in(app, here(app))
            .tabs
            .iter()
            .map(|t| t.id)
            .collect();
        for id in ids {
            on_main(app, move |a| a.state::<Tabs>().activate(a, id));
            poll(|| !on_main(app, move |a| a.state::<Tabs>().tab(id)).is_some_and(|t| t.loading));
        }
        std::thread::sleep(Duration::from_millis(300));
        let w = here(app);
        watch_strip(app, w, TABS, mark);
        open_panel(app);
        let (mut clicked, mut drawn) = (0.0, 0.0);
        let stall = longest_stall(app, || {
            let js = format!(
                "(() => {{ const t = Date.now(); document.querySelector('.sheet-row[data-profile=\"{to}\"]').click(); return t; }})()"
            );
            clicked = overlay_eval(app, w, js).parse().unwrap_or(0.0);
            poll(|| {
                let at = chrome_eval_in(app, w, "window.ctDrawn");
                drawn = at.parse().unwrap_or(0.0);
                drawn > 0.0
            });
            // The other windows too.
            std::thread::sleep(Duration::from_millis(700));
        });
        let held = crate::tabs::SWITCH_HELD.load(std::sync::atomic::Ordering::Relaxed);
        // Saved, core, gone, read, first window, rest.
        let parts = crate::tabs::SWITCH_PARTS.lock().unwrap().clone();
        // What the windows show when the strip never had the tabs.
        let seen = (drawn == 0.0).then(|| json!({"watched": w, "windows": windows(app), "strips": strips(app),
            "in_watched": chrome_eval_in(app, w, "[...document.querySelectorAll('ct-tabstrip .tab')].map(e => e.title).join('|')")}));
        json!({"total": drawn - clicked, "held": held, "parts": parts, "stall": stall, "seen": seen})
    };
    let runs: Vec<serde_json::Value> = [(main, "main"), (work, "work"), (main, "main")]
        .into_iter()
        .map(|(to, mark)| measure(to, mark))
        .collect();
    // With a second window on the other side.
    let window = on_main(app, |a| {
        let start = Instant::now();
        let n = a.state::<Tabs>().new_window(a, None);
        (n.expect("window"), start.elapsed().as_millis() as u64)
    });
    poll(|| {
        !on_main(app, move |a| {
            a.state::<Tabs>().snapshot(window.0).tabs.is_empty()
        })
    });
    load(app, format!("{base}/titled.html?second"));
    let _ = profiles::switch(app, work.into(), true);
    std::thread::sleep(Duration::from_millis(800));
    let two = measure(main, "main");
    let both = on_main(app, |a| a.state::<Tabs>().windows().len()) == 2;
    // Beside it: a tab that came back with the session, opened for the first time. From the window
    // with the dozen: the focus can still be on the other one, whose one tab is awake, and then
    // nothing was measured (windows-2025 runner, 28 December 2026).
    let mut opened = Vec::new();
    let dozen = on_main(app, |a| {
        let tabs = a.state::<Tabs>();
        tabs.windows()
            .into_iter()
            .max_by_key(|&w| tabs.snapshot(w).tabs.len())
    })
    .expect("a window");
    let asleep: Vec<u32> = super::snapshot_in(app, dozen)
        .tabs
        .iter()
        .map(|t| t.id)
        .filter(|id| app.get_webview(&crate::tabs::label(*id)).is_none())
        .take(4)
        .collect();
    for id in asleep {
        let held = on_main(app, move |a| {
            let start = Instant::now();
            a.state::<Tabs>().activate(a, id);
            start.elapsed().as_millis() as u64
        });
        opened.push(held);
        std::thread::sleep(Duration::from_millis(400));
    }
    // The slowest but one, so a busy machine's one slow run says nothing. Smooth: within 100 ms
    // (150 on a screen drawn by the CPU), or within what opening three tabs takes on this machine (a VM without a GPU makes one
    // WebView2 in about 100 ms): a switch costs about one tab, not one per tab (twelve here).
    // The windows-2025 runner's switch took 2.4 tabs (325 ms against 135, 28 December 2026).
    let mut held: Vec<u64> = runs.iter().filter_map(|r| r["stall"].as_u64()).collect();
    held.sort_unstable();
    let budget = budget(&opened, std::env::var_os("CT_E2E_NO_GPU").is_none());
    let smooth = held
        .get(held.len().saturating_sub(2))
        .is_some_and(|ms| *ms <= budget)
        && runs
            .iter()
            .all(|r| r["total"].as_f64().is_some_and(|ms| ms > 0.0));
    json!({"smooth": smooth, "budget": budget, "switches": runs, "two_windows": two, "both_open": both, "restored_tab": opened,
        "new_window": window.1})
}

/// What a switch may hold the main thread, in ms: three restored tabs opening (`opened`, the
/// middle one) or 100 ms, whichever is more; 150 on a screen drawn by the CPU, where taking down
/// and opening webviews costs more than one tab shows (owner, 28 December 2026).
fn budget(opened: &[u64], gpu: bool) -> u64 {
    let mut one_tab = opened.to_vec();
    one_tab.sort_unstable();
    let floor = if gpu { 100 } else { 150 };
    one_tab
        .get(one_tab.len() / 2)
        .map_or(floor, |ms| (3 * ms).max(floor))
}

#[cfg(test)]
mod tests {
    use super::budget;

    #[test]
    fn a_switch_may_take_three_tabs_or_100_ms_and_150_without_a_gpu() {
        assert_eq!(budget(&[22, 29, 36, 68], true), 108);
        assert_eq!(budget(&[120, 135, 140], true), 405);
        // Nothing measured: the floor.
        assert_eq!(budget(&[], true), 100);
        // A screen drawn by the CPU (CT_E2E_NO_GPU): the amd64 runner's switch was 105 ms where
        // one tab took 15 (28 December 2026).
        assert_eq!(budget(&[26, 10, 15, 6], false), 150);
        assert_eq!(budget(&[60, 70, 80], false), 210);
    }
}
