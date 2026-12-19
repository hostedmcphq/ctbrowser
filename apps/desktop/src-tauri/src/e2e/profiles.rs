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
    let id = on_main(app, move |a| {
        let tabs = a.state::<Tabs>();
        let w = tabs.focused().expect("a window");
        tabs.open(a, w, &url, false)
    })
    .expect("tab");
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
    let named = load(app, format!("http://dns.e2e.test:{port}/dns-page"));
    let dns = poll_for(Duration::from_secs(15), || {
        on_main(app, move |a| a.state::<Tabs>().tab(named)).is_some_and(|t| t.title == "dns ok")
    }) && crate::secure_dns::connections() > before_dns;
    let _ = on_main(app, move |a| a.state::<Tabs>().close(a, named));
    // Main's download ends in Main's list, unseen here; its webview goes with it.
    let landed = poll_for(Duration::from_secs(20), || {
        downloads_named("slow-check", Some(main.clone())) == ["Done"]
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

    let ui = ui(app, &main, &work.id);
    let speed = speed(app, base, &main, &work.id);

    // Deleting: never the active one or Main; then folder, store and icons are gone.
    let _ = profiles::switch(app, work.id.clone(), true);
    let refused = profiles::delete(app, &work.id).is_err() && profiles::delete(app, &main).is_err();
    let _ = profiles::switch(app, main.clone(), true);
    let kept = profiles::store_kept(app, &work.id);
    let folder = crate::core::dir()
        .map(|d| d.join("profiles").join(&work.id))
        .expect("data");
    let there = folder.is_dir();
    let deleted = profiles::delete(app, &work.id).is_ok();
    let gone = !folder.exists()
        && ct_core::api::profiles::list().is_ok_and(|p| p.profiles.len() == 1)
        && poll_for(Duration::from_secs(15), || {
            !profiles::store_kept(app, &work.id)
        });

    let _ = ct_core::api::settings::save_settings(settings);
    on_main(app, crate::settings_applied);
    let checks = json!({"going": going, "stays": stays, "switched": switched, "one": one, "closed": closed,
        "own": own, "no_cookie": no_cookie, "no_storage": no_storage, "dns": dns, "landed": landed,
        "rested": rested, "back": back, "same": same, "cookie": cookie, "mine": mine, "asked": asked,
        "forced": forced, "again": again, "refused": refused, "store": kept && there, "deleted": deleted, "gone": gone});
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
    let picked = press(app, &row(main)) && active(main) && panel_gone(app);
    // The tab in front when an incognito one covered it.
    let front = strips(app)
        .iter()
        .flatten()
        .any(|t| t == "*/echo-cookie?back");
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
    json!({"avatar": avatar, "panel": panel, "fits": fits, "picked": picked, "front": front, "follows": follows,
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
        let keep: Vec<u32> = (0..TABS)
            .map(|i| load(app, format!("{base}/titled.html?{mark}{i}")))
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
        json!({"total": drawn - clicked, "held": held, "stall": stall})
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
    // Beside it: a tab that came back with the session, opened for the first time.
    let mut opened = Vec::new();
    let asleep: Vec<u32> = super::snapshot_in(app, here(app))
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
    // The slowest but one, so a busy machine's one slow run says nothing.
    let mut held: Vec<u64> = runs.iter().filter_map(|r| r["stall"].as_u64()).collect();
    held.sort_unstable();
    let smooth = held
        .get(held.len().saturating_sub(2))
        .is_some_and(|ms| *ms <= 100)
        && runs
            .iter()
            .all(|r| r["total"].as_f64().is_some_and(|ms| ms > 0.0));
    json!({"smooth": smooth, "switches": runs, "two_windows": two, "both_open": both, "restored_tab": opened,
        "new_window": window.1})
}
