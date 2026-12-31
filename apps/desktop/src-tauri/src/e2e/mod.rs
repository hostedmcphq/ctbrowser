//! End-to-end checks (`--features e2e`, `CT_DESKTOP_CHECK=<mode>`): each prints `CT_DESKTOP {json}`
//! with `"pass"` and quits with 0 when it passes. Never in a release build.
mod features;
pub mod fixture;
mod page;
mod page_shot;
mod profiles;
mod shots;

use std::time::Duration;

use serde_json::{Value, json};
use tauri::{AppHandle, Manager};

use crate::tabs::Tabs;
use crate::{Shell, window};

/// The fixture server's origin, for the filter list update's e2e address map (updater.rs).
static FIXTURE: std::sync::OnceLock<String> = std::sync::OnceLock::new();

pub fn fixture_base() -> Option<&'static str> {
    FIXTURE.get().map(String::as_str)
}

/// The store screenshots (`shots`) use the real filter lists, not the fixture's.
static ONLINE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn online() -> bool {
    ONLINE.load(std::sync::atomic::Ordering::Relaxed)
}

pub fn report(v: Value) {
    println!("CT_DESKTOP {v}");
}

/// What the app would have done to the owner's system (clipboard, share picker, other apps, OS
/// prompts, native popups): recorded in the e2e build instead (P2 Global Constraints).
static RECORD: std::sync::Mutex<Vec<(String, String)>> = std::sync::Mutex::new(Vec::new());

pub fn record(kind: &str, value: &str) {
    RECORD.lock().unwrap().push((kind.into(), value.into()));
}

/// The values recorded for `kind`, oldest first.
pub fn recorded(kind: &str) -> Vec<String> {
    RECORD
        .lock()
        .unwrap()
        .iter()
        .filter(|(k, _)| k == kind)
        .map(|(_, v)| v.clone())
        .collect()
}

fn on_main<T: Send + 'static>(
    app: &AppHandle,
    f: impl FnOnce(&AppHandle) -> T + Send + 'static,
) -> T {
    crate::main_thread::on_main(app, f).expect("main thread")
}

/// The oldest open window: the one every mode but `windows` works in.
fn first(app: &AppHandle) -> u32 {
    on_main(app, |a| a.state::<Tabs>().windows().first().copied()).expect("a window")
}

fn snapshot(app: &AppHandle) -> crate::tabs::Snapshot {
    snapshot_in(app, first(app))
}

fn snapshot_in(app: &AppHandle, w: u32) -> crate::tabs::Snapshot {
    on_main(app, move |a| a.state::<Tabs>().snapshot(w))
}

/// Leaves exactly one blank tab in the first window (its chrome opens its own first tab at start)
/// and returns its id.
fn reset(app: &AppHandle) -> u32 {
    std::thread::sleep(Duration::from_millis(1500));
    let w = first(app);
    let blank = on_main(app, move |a| a.state::<Tabs>().open(a, w, "", false)).expect("blank");
    for t in snapshot_in(app, w).tabs {
        if t.id != blank {
            on_main(app, move |a| a.state::<Tabs>().close(a, t.id)).expect("close");
        }
    }
    let s = snapshot_in(app, w);
    assert_eq!(s.tabs.len(), 1, "one blank tab after reset");
    s.tabs[0].id
}

/// A value from the first window's chrome (JSON, as `eval_with_callback` gives it).
fn chrome_eval(app: &AppHandle, js: impl Into<String>) -> String {
    chrome_eval_in(app, first(app), js)
}

fn chrome_eval_in(app: &AppHandle, n: u32, js: impl Into<String>) -> String {
    let js: String = js.into();
    let (tx, rx) = std::sync::mpsc::channel();
    on_main(app, move |a| {
        a.get_webview(&window::chrome(n))
            .expect("chrome")
            .eval_with_callback(js, move |v| {
                let _ = tx.send(v);
            })
    })
    .expect("eval");
    rx.recv_timeout(Duration::from_secs(5)).unwrap_or_default()
}

/// A press on `selector` in tab `id`'s page. On Windows it is a press of the mouse, as DevTools
/// gives it: WebView2 takes a click by script for the page's own, and asks the person before the
/// page's second download.
fn press(app: &AppHandle, id: u32, selector: &str) {
    #[cfg(windows)]
    {
        let (tx, rx) = std::sync::mpsc::channel();
        let js = format!(
            "(() => {{ const r = document.querySelector({selector:?}).getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2] }})()"
        );
        let asked = on_main(app, move |a| {
            let webview = a.get_webview(&crate::tabs::label(id))?;
            crate::engine::ask(&webview, js, move |v| {
                let _ = tx.send(v);
            })
            .ok()
        });
        let at = asked
            .and_then(|_| rx.recv_timeout(Duration::from_secs(5)).ok())
            .and_then(|v| serde_json::from_str::<(f64, f64)>(&v).ok());
        let Some((x, y)) = at else {
            eprintln!("press: no {selector}");
            return;
        };
        for kind in ["mousePressed", "mouseReleased"] {
            let params = json!({"type": kind, "x": x, "y": y, "button": "left", "clickCount": 1});
            on_main(app, move |a| {
                if let Some(w) = a.get_webview(&crate::tabs::label(id)) {
                    let _ = crate::engine::devtools(&w, "Input.dispatchMouseEvent", params);
                }
            });
        }
    }
    #[cfg(not(windows))]
    tab_eval(
        app,
        id,
        format!("document.querySelector({selector:?}).click(); 1"),
    );
}

/// A value from tab `id`'s page (JSON, as `eval_with_callback` gives it).
fn tab_eval(app: &AppHandle, id: u32, js: impl Into<String>) -> String {
    let js: String = js.into();
    let (tx, rx) = std::sync::mpsc::channel();
    on_main(app, move |a| {
        a.get_webview(&format!("tab-{id}"))
            .expect("tab")
            .eval_with_callback(js, move |v| {
                let _ = tx.send(v);
            })
    })
    .expect("eval");
    rx.recv_timeout(Duration::from_secs(5)).unwrap_or_default()
}

/// Whether tab `id`'s page is the document at an address ending in `suffix`, past its parsing.
/// Asked through the engine (`engine::ask`): on Windows Tauri's eval would be the page's click.
fn document_at(app: &AppHandle, id: u32, suffix: &str) -> bool {
    let (tx, rx) = std::sync::mpsc::channel();
    let asked = on_main(app, move |a| {
        let webview = a.get_webview(&crate::tabs::label(id))?;
        crate::engine::ask(
            &webview,
            "location.href + ' ' + document.readyState",
            move |v| {
                let _ = tx.send(v);
            },
        )
        .ok()
    });
    if asked.is_none() {
        return false;
    }
    let v = rx.recv_timeout(Duration::from_secs(5)).unwrap_or_default();
    serde_json::from_str::<String>(&v)
        .ok()
        .and_then(|s| {
            let (href, state) = s.rsplit_once(' ')?;
            Some(href.ends_with(suffix) && state != "loading")
        })
        .unwrap_or(false)
}

/// A value from window `n`'s overlay page.
fn overlay_eval(app: &AppHandle, n: u32, js: impl Into<String>) -> String {
    let js: String = js.into();
    let (tx, rx) = std::sync::mpsc::channel();
    on_main(app, move |a| {
        a.get_webview(&crate::overlay::label(n))
            .expect("overlay")
            .eval_with_callback(js, move |v| {
                let _ = tx.send(v);
            })
    })
    .expect("eval");
    rx.recv_timeout(Duration::from_secs(5)).unwrap_or_default()
}

/// What the first window's screen says, as text.
fn screen_text(app: &AppHandle) -> String {
    let v = chrome_eval(app, "document.querySelector('ct-screen')?.innerText ?? ''");
    serde_json::from_str::<String>(&v).unwrap_or(v)
}

/// Picks `value` in the dropdown of the screen's row titled `name`; false while there is none.
fn set_select(app: &AppHandle, name: &str, value: &str) -> bool {
    chrome_eval(
        app,
        format!(
            "(() => {{ const r = [...document.querySelectorAll('ct-screen .select-row')].find(r => r.querySelector('.row-title')?.textContent === {name:?}); const s = r?.querySelector('select'); if (!s) return false; s.value = {value:?}; s.dispatchEvent(new Event('change')); return true; }})()"
        ),
    ) == "true"
}

/// What the dropdown of the screen's row titled `name` has picked.
fn select_value(app: &AppHandle, name: &str) -> String {
    let v = chrome_eval(
        app,
        format!(
            "(() => {{ const r = [...document.querySelectorAll('ct-screen .select-row')].find(r => r.querySelector('.row-title')?.textContent === {name:?}); return r?.querySelector('select')?.value ?? null; }})()"
        ),
    );
    serde_json::from_str::<String>(&v).unwrap_or(v)
}

fn open(app: &AppHandle, url: String) -> u32 {
    open_in(app, first(app), url)
}

fn open_in(app: &AppHandle, w: u32, url: String) -> u32 {
    on_main(app, move |a| a.state::<Tabs>().open(a, w, &url, false)).expect("open tab")
}

fn new_window(app: &AppHandle) -> u32 {
    on_main(app, |a| a.state::<Tabs>().new_window(a, None)).expect("new window")
}

fn windows(app: &AppHandle) -> Vec<u32> {
    on_main(app, |a| a.state::<Tabs>().windows())
}

const STRIP: &str = "document.querySelectorAll('ct-tabstrip .tab').length";

/// Windows decides at the first webview whether pages go through the Secure DNS proxy
/// (secure_dns/windows.rs): the modes that turn it on start with it, as after a restart. The
/// boot's settings remove the marker again, so the next mode starts as before.
#[cfg(windows)]
pub fn secure_dns_at_start(app: &AppHandle) {
    let mode = std::env::var("CT_DESKTOP_CHECK").unwrap_or_default();
    if matches!(mode.as_str(), "securedns" | "profiles")
        && let Ok(data) = crate::core::folder(app)
    {
        crate::secure_dns::windows::remember(&data, "https://e2e.test/dns-query", false);
    }
}

/// Settings as the screen saves them, and the scripts they ask for in every tab before the next
/// page: Windows adds them some time after it is asked to.
fn applied(app: &AppHandle) {
    on_main(app, crate::settings_applied);
    settle(app);
}

/// The network as the system tells of it (`tabs::network_changed`), with the same wait.
fn network(app: &AppHandle, expensive: Option<bool>) {
    crate::network_cost::set(expensive);
    on_main(app, |a| a.state::<Tabs>().privacy_changed(a));
    settle(app);
}

fn settle(app: &AppHandle) {
    poll(|| on_main(app, |a| a.state::<crate::Shell>().engine.scripts_settled()));
}

/// Focuses the first window's address field, its view first as Ctrl+L does (menu.rs). Chromium
/// (WebView2) sends no focus event to a page whose window lacks the system's focus, which a window
/// that a scheduled task started may lack: the event then goes by hand.
fn focus_address(app: &AppHandle) {
    #[cfg(windows)]
    {
        let n = first(app);
        let _ = on_main(app, move |a| {
            a.get_webview(&window::chrome(n)).map(|v| v.set_focus())
        });
    }
    chrome_eval(
        app,
        "(() => { const f = document.querySelector('ct-toolbar .address'); let heard = false; const hear = () => { heard = true }; f.addEventListener('focus', hear); f.blur(); f.focus(); f.removeEventListener('focus', hear); if (!heard) f.dispatchEvent(new FocusEvent('focus')); return 1 })()",
    );
}

/// Window `n`'s place in logical px: x, y, width, height.
fn window_place(app: &AppHandle, n: u32) -> [i64; 4] {
    on_main(app, move |a| {
        let Some(w) = a.get_window(&window::label(n)) else {
            return [0; 4];
        };
        let scale = w.scale_factor().unwrap_or(1.0);
        let at = w.outer_position().map(|p| p.to_logical::<f64>(scale)).ok();
        let size = w.inner_size().map(|s| s.to_logical::<f64>(scale)).ok();
        match (at, size) {
            (Some(at), Some(size)) => [
                at.x.round() as i64,
                at.y.round() as i64,
                size.width.round() as i64,
                size.height.round() as i64,
            ],
            _ => [0; 4],
        }
    })
}

fn wait_ready(app: &AppHandle) {
    for _ in 0..240 {
        if on_main(app, |a| a.state::<Shell>().engine.ready()) {
            return;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
}

/// Whether `check` comes true within 10 s.
fn poll(check: impl FnMut() -> bool) -> bool {
    poll_for(Duration::from_secs(10), check)
}

/// Whether `check` comes true within `limit` (checked every 25 ms).
fn poll_for(limit: Duration, mut check: impl FnMut() -> bool) -> bool {
    let end = std::time::Instant::now() + limit;
    loop {
        if check() {
            return true;
        }
        if std::time::Instant::now() >= end {
            return false;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
}

/// WebKit's helper processes now (pid and resident KB), from `ps`.
fn webkit_pids() -> Vec<(u32, u64)> {
    let out = std::process::Command::new("ps")
        .args(["-axo", "pid=,rss=,comm="])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    out.lines()
        .filter(|l| l.contains("com.apple.WebKit"))
        .filter_map(|l| {
            let mut f = l.split_whitespace();
            Some((f.next()?.parse().ok()?, f.next()?.parse().ok()?))
        })
        .collect()
}

/// Resident KB of this app, of the WebKit processes started since `before` (most of them this
/// app's: macOS does not say whose they are), and how many those are.
fn rss(before: &[(u32, u64)]) -> (u64, u64, usize) {
    let me = std::process::Command::new("ps")
        .args(["-o", "rss=", "-p", &std::process::id().to_string()])
        .output()
        .ok()
        .and_then(|o| String::from_utf8_lossy(&o.stdout).trim().parse().ok())
        .unwrap_or(0);
    let new: Vec<(u32, u64)> = webkit_pids()
        .into_iter()
        .filter(|(pid, _)| before.iter().all(|(b, _)| b != pid))
        .collect();
    (me, new.iter().map(|(_, kb)| kb).sum(), new.len())
}

fn seen(log: &fixture::Log, needle: &str) -> usize {
    log.lock()
        .unwrap()
        .iter()
        .filter(|l| l.contains(needle))
        .count()
}

pub fn run(app: AppHandle, mode: String) {
    let (port, log) = fixture::serve();
    let base = format!("http://127.0.0.1:{port}");
    let _ = FIXTURE.set(base.clone());
    ONLINE.store(mode == "shots", std::sync::atomic::Ordering::Relaxed);
    std::thread::spawn(move || {
        wait_ready(&app);
        let pass = match mode.as_str() {
            "screens" => {
                // Task 2: screens open as ctbrowser:// tabs that the chrome draws.
                let blank = reset(&app);
                let shown = |app: &AppHandle| {
                    chrome_eval(
                        app,
                        "(() => { const s = document.querySelector('ct-screen'); const h = s && s.querySelector('h1'); return s && !s.hidden && h ? h.textContent : null })()",
                    )
                };
                on_main(&app, |a| crate::menu::run(a, "settings"));
                let s1 = snapshot(&app);
                let reused = s1.tabs.len() == 1
                    && s1.active == Some(blank)
                    && s1.tabs[0].url == "ctbrowser://settings";
                // Settings opens on its first group, Ad blocking (screens redesign, Task 2).
                let want = format!("{:?}", crate::i18n::tr("ad_blocking"));
                let drawn = poll(|| shown(&app) == want);
                // The page webview is hidden under the screen; ask Tauri where it is.
                let page = on_main(&app, move |a| {
                    a.get_webview(&format!("tab-{blank}"))
                        .and_then(|w| w.url().ok())
                        .map(|u| u.to_string())
                        .unwrap_or_default()
                });
                let open = open(&app, format!("{base}/page.html"));
                on_main(&app, |a| crate::menu::run(a, "settings"));
                let s2 = snapshot(&app);
                let same = s2.tabs.len() == 2 && s2.active == Some(blank);
                let unknown = on_main(&app, move |a| {
                    a.state::<Tabs>().navigate(a, blank, "ctbrowser://nope")
                });
                let kept = snapshot(&app)
                    .tabs
                    .iter()
                    .any(|t| t.id == blank && t.url == "ctbrowser://settings");
                let secret = on_main(&app, move |a| {
                    let w = a.state::<Tabs>().window_of(open).expect("window");
                    a.state::<Tabs>().open(a, w, "", true)
                })
                .expect("incognito");
                on_main(&app, |a| crate::menu::run(a, "history"));
                let s3 = snapshot(&app);
                let history = s3.tabs.iter().find(|t| t.url == "ctbrowser://history");
                let plain = history.is_some_and(|t| !t.incognito && t.id != secret)
                    && s3.active == history.map(|t| t.id);
                let back = on_main(&app, move |a| {
                    a.state::<Tabs>()
                        .navigate(a, blank, &format!("{base}/page.html"))
                })
                .is_ok()
                    && poll(|| {
                        snapshot(&app)
                            .tabs
                            .iter()
                            .any(|t| t.id == blank && t.url.ends_with("/page.html"))
                    });
                // Task 3, redesigned (docs/superpowers/plans/2026-12-12-desktop-screens-redesign.md):
                // the Settings sidebar lists the eight groups (Appearance since P4 Task 7); a switch in a group changes the core's
                // setting.
                let _ = on_main(&app, move |a| {
                    a.state::<Tabs>().activate(a, blank);
                    a.state::<Tabs>().navigate(a, blank, "ctbrowser://settings")
                });
                let titles = |app: &AppHandle| {
                    chrome_eval(
                        app,
                        "JSON.stringify([...document.querySelectorAll('ct-screen:not([hidden]) .shell-item-label')].map(e => e.textContent))",
                    )
                };
                let want_rows = serde_json::to_string(
                    &serde_json::to_string(
                        &[
                            "ad_blocking",
                            "profiles",
                            "search",
                            "privacy_and_security",
                            "appearance",
                            "tabs_and_browsing",
                            "downloads",
                            "accessibility",
                            "backup_and_restore",
                            "about_ctbrowser",
                        ]
                        .into_iter()
                        .map(crate::i18n::tr)
                        .collect::<Vec<_>>(),
                    )
                    .unwrap(),
                )
                .unwrap();
                let groups = poll(|| titles(&app) == want_rows);
                let restore_before = ct_core::api::settings::get_settings()
                    .map(|s| s.restore_tabs)
                    .unwrap_or_default();
                let click = |app: &AppHandle, title: String| {
                    chrome_eval(
                        app,
                        format!(
                            "(() => {{ const r = [...document.querySelectorAll('ct-screen .row')].find(r => r.querySelector('.row-title')?.textContent === {title:?}); if (r) r.click(); return !!r }})()"
                        ),
                    )
                };
                let item = |app: &AppHandle, label: String| {
                    chrome_eval(
                        app,
                        format!(
                            "(() => {{ const r = [...document.querySelectorAll('ct-screen:not([hidden]) .shell-item')].find(r => r.querySelector('.shell-item-label')?.textContent === {label:?}); if (r) r.click(); return !!r }})()"
                        ),
                    )
                };
                let opened = poll(|| item(&app, crate::i18n::tr("tabs_and_browsing")) == "true")
                    && poll(|| {
                        shown(&app) == format!("{:?}", crate::i18n::tr("tabs_and_browsing"))
                    });
                let flipped =
                    poll(|| click(&app, crate::i18n::tr("reopen_tabs_on_start")) == "true")
                        && poll(|| {
                            ct_core::api::settings::get_settings()
                                .is_ok_and(|s| s.restore_tabs != restore_before)
                        });
                if let Ok(mut s) = ct_core::api::settings::get_settings() {
                    s.restore_tabs = restore_before;
                    let _ = ct_core::api::settings::save_settings(s);
                }
                let pass = reused
                    && groups
                    && opened
                    && flipped
                    && drawn
                    && page == "about:blank"
                    && same
                    && unknown.is_err()
                    && kept
                    && plain
                    && back;
                report(
                    json!({"check": "screens", "pass": pass, "reused": reused, "drawn": drawn,
                    "page": page, "same": same, "unknown": unknown.is_err(), "kept": kept,
                    "plain": plain, "back": back, "groups": groups, "opened": opened, "flipped": flipped,
                    "titles": titles(&app), "want": want_rows, "screen": chrome_eval(&app, "document.querySelector('ct-screen')?.innerText?.slice(0, 300)"),
                    "url": snapshot(&app).tabs.iter().find(|t| t.id == blank).map(|t| t.url.clone())}),
                );
                pass
            }
            "adblock" => {
                // Task 4: the Ad blocking screen drives the switches and My filters; the engine
                // picks the new lists up for the next page.
                let blank = reset(&app);
                let go = |app: &AppHandle, url: &'static str| {
                    let _ = on_main(app, move |a| {
                        a.state::<Tabs>().activate(a, blank);
                        a.state::<Tabs>().navigate(a, blank, url)
                    });
                };
                let heading = |app: &AppHandle| {
                    chrome_eval(
                        app,
                        "document.querySelector('ct-screen:not([hidden]) h1')?.textContent ?? ''",
                    )
                };
                let click = |app: &AppHandle, title: String| {
                    chrome_eval(
                        app,
                        format!(
                            "(() => {{ const r = [...document.querySelectorAll('ct-screen .row')].find(r => r.querySelector('.row-title')?.textContent === {title:?}); if (r && !r.disabled) r.click(); return !!r && !r.disabled }})()"
                        ),
                    )
                };
                let setting = |f: fn(&ct_core::domain::model::Settings) -> bool| {
                    ct_core::api::settings::get_settings()
                        .map(|s| f(&s))
                        .unwrap_or_default()
                };
                go(&app, "ctbrowser://adblock");
                let drawn =
                    poll(|| heading(&app) == format!("{:?}", crate::i18n::tr("ad_blocking")));
                let label = chrome_eval(
                    &app,
                    "document.querySelector('ct-screen .stat-label')?.firstChild.textContent ?? ''",
                );
                let stats = label
                    == format!("{:?}", crate::i18n::tr("nothing_blocked_yet_this_week"))
                    || label
                        == format!(
                            "{:?}",
                            crate::i18n::tr("ads_and_trackers_blocked_this_week")
                        );
                // My filters, typed in the screen and saved with its button.
                go(&app, "ctbrowser://adblock/my-filters");
                let typed = poll(|| {
                    chrome_eval(
                        &app,
                        "(() => { const f = document.querySelector('ct-screen textarea'); if (!f) return false; f.value += '\\n##.ct-e2e-myfilter'; document.querySelector('ct-screen .button.primary').click(); return true })()",
                    ) == "true"
                });
                let saved = poll(|| {
                    ct_core::api::adblock::my_filters()
                        .is_ok_and(|m| m.text.contains("##.ct-e2e-myfilter"))
                });
                std::thread::sleep(Duration::from_secs(2));
                let page = open(&app, format!("{base}/cosmetic.html"));
                let hidden = poll(|| {
                    tab_eval(
                        &app,
                        page,
                        "getComputedStyle(document.querySelector('.ct-e2e-myfilter')).display",
                    ) == "\"none\""
                });
                // The main switch: off lets the ad load on the next page.
                go(&app, "ctbrowser://adblock");
                let off = poll(|| heading(&app) == format!("{:?}", crate::i18n::tr("ad_blocking")))
                    && poll(|| click(&app, crate::i18n::tr("block_ads_and_trackers")) == "true")
                    && poll(|| !setting(|s| s.adblock));
                let before = seen(&log, "/ads728x90.png");
                open(&app, format!("{base}/page.html"));
                let loads = poll(|| seen(&log, "/ads728x90.png") > before);
                // Hide empty ad spaces: off, the page gets no generic hiding styles.
                go(&app, "ctbrowser://adblock");
                let on = poll(|| click(&app, crate::i18n::tr("block_ads_and_trackers")) == "true")
                    && poll(|| setting(|s| s.adblock));
                let cosmetic_off =
                    poll(|| click(&app, crate::i18n::tr("hide_empty_ad_spaces")) == "true")
                        && poll(|| !setting(|s| s.cosmetic));
                let plain = open(&app, format!("{base}/cosmetic.html"));
                std::thread::sleep(Duration::from_secs(3));
                let styled = tab_eval(
                    &app,
                    plain,
                    "[...document.querySelectorAll('style')].some(s => s.textContent.includes('.ct-e2e-generic'))",
                );
                if let Ok(mut s) = ct_core::api::settings::get_settings() {
                    s.adblock = true;
                    s.cosmetic = true;
                    let _ = ct_core::api::settings::save_settings(s);
                }
                let pass = drawn
                    && stats
                    && typed
                    && saved
                    && hidden
                    && off
                    && loads
                    && on
                    && cosmetic_off
                    && styled == "false";
                report(
                    json!({"check": "adblock", "pass": pass, "drawn": drawn, "stats": stats,
                    "label": label, "typed": typed, "saved": saved, "hidden": hidden, "off": off,
                    "loads": loads, "on": on, "cosmetic_off": cosmetic_off, "styled": styled}),
                );
                pass
            }
            "filters" => {
                // Task 5: a list downloads through the OS's HTTP, shows on the Filter lists page,
                // turns off from it; a list that cannot be reached shows its failure.
                let blank = reset(&app);
                // Lists must be https: e2e.test maps to the fixture server, other hosts are
                // offline (updater.rs under the e2e feature).
                let list =
                    ct_core::api::filters::add_custom_list("https://e2e.test/list.txt".into())
                        .map(|l| l.id)
                        .unwrap_or_default();
                let dead =
                    ct_core::api::filters::add_custom_list("https://dead.e2e.test/gone.txt".into())
                        .map(|l| l.id)
                        .unwrap_or_default();
                let info = |id: &str| {
                    ct_core::api::filters::list_filters()
                        .ok()
                        .and_then(|all| all.into_iter().find(|l| l.id == id))
                };
                let ran = crate::updater::run(&app, false);
                let rules = info(&list).and_then(|l| l.rule_count);
                let failed = info(&dead).and_then(|l| l.last_error);
                let _ = on_main(&app, move |a| {
                    a.state::<Tabs>().activate(a, blank);
                    a.state::<Tabs>()
                        .navigate(a, blank, "ctbrowser://adblock/lists")
                });
                let text = |app: &AppHandle| {
                    chrome_eval(app, "document.querySelector('ct-screen')?.innerText ?? ''")
                };
                // Open the group of the person's own lists.
                let opened = poll(|| {
                    chrome_eval(
                        &app,
                        format!(
                            "(() => {{ const b = [...document.querySelectorAll('ct-screen .group')].find(b => b.textContent.includes({:?})); if (b && b.getAttribute('aria-expanded') !== 'true') b.click(); return !!b }})()",
                            crate::i18n::tr("your_lists")
                        ),
                    ) == "true"
                });
                let shown = poll(|| {
                    let t = text(&app);
                    t.contains(&crate::i18n::tr_args(
                        "x_rules_updated_x",
                        &["2", &crate::i18n::tr("just_now")],
                    )) && t.contains(&crate::i18n::tr_args(
                        "last_update_failed_x",
                        &[&crate::i18n::tr("could_not_download_the_lists_check")],
                    ))
                });
                let off = poll(|| {
                    chrome_eval(
                        &app,
                        "(() => { const r = [...document.querySelectorAll('ct-screen .row[role=switch]')].find(r => r.querySelector('.row-title')?.textContent === 'e2e.test'); if (r) r.click(); return !!r })()",
                    ) == "true"
                }) && poll(|| info(&list).is_some_and(|l| !l.enabled));
                let pass = ran.as_ref().is_ok_and(|r| r.updated >= 1)
                    && rules == Some(2)
                    && failed.is_some()
                    && opened
                    && shown
                    && off;
                report(
                    json!({"check": "filters", "pass": pass, "ran": format!("{ran:?}"),
                    "rules": rules, "failed": failed, "opened": opened, "shown": shown, "off": off,
                    "text": text(&app).chars().take(400).collect::<String>()}),
                );
                pass
            }
            "history" => {
                // Task 6: pages are recorded (not incognito ones, not screens); the History screen
                // lists, searches and removes them; Clear browsing data clears visits and cookies.
                let blank = reset(&app);
                let url = format!("{base}/page.html");
                let visited = |u: &str| {
                    ct_core::api::history::list_history(None, 50)
                        .map(|v| v.into_iter().filter(|e| e.url == u).count())
                        .unwrap_or(0)
                };
                let page = open(&app, url.clone());
                let recorded = poll(|| visited(&url) > 0);
                let secret_url = format!("{base}/cosmetic.html");
                let w = first(&app);
                let secret = on_main(&app, move |a| {
                    a.state::<Tabs>().open(a, w, &secret_url, true)
                });
                std::thread::sleep(Duration::from_secs(3));
                let private = secret.is_ok() && visited(&format!("{base}/cosmetic.html")) == 0;
                let show = |app: &AppHandle, to: &'static str| {
                    let _ = on_main(app, move |a| {
                        a.state::<Tabs>().activate(a, blank);
                        a.state::<Tabs>().navigate(a, blank, to)
                    });
                };
                let text = |app: &AppHandle| {
                    chrome_eval(
                        app,
                        "document.querySelector('ct-screen:not([hidden])')?.innerText ?? ''",
                    )
                };
                show(&app, "ctbrowser://history");
                let listed = poll(|| {
                    let t = text(&app);
                    t.contains(&crate::i18n::tr("today")) && t.contains("Page")
                });
                let searched = chrome_eval(
                    &app,
                    "(() => { const f = document.querySelector('ct-screen .shell-search input'); if (!f) return false; f.value = 'zzz-nothing'; f.dispatchEvent(new Event('input')); return true })()",
                ) == "true"
                    && poll(|| text(&app).contains(&crate::i18n::tr("no_pages_match")));
                let _ = chrome_eval(
                    &app,
                    "(() => { const f = document.querySelector('ct-screen .shell-search input'); if (!f) return false; f.value = ''; f.dispatchEvent(new Event('input')); return true })()",
                );
                let removed = poll(|| {
                    chrome_eval(
                        &app,
                        "(() => { const b = document.querySelector('ct-screen .row-actions button'); if (b) b.click(); return !!b })()",
                    ) == "true"
                }) && poll(|| visited(&url) == 0);
                // A visit and a cookie, then Clear data (last hour, every kind).
                let _ = on_main(&app, move |a| a.state::<Tabs>().reload(a, page));
                let again = poll(|| visited(&url) > 0);
                let _ = tab_eval(&app, page, "document.cookie = 'ct_e2e=1; max-age=3600'");
                let had = tab_eval(&app, page, "document.cookie").contains("ct_e2e=1");
                show(&app, "ctbrowser://history/clear");
                // The time range is the system's dropdown (screens redesign, Task 7): Last 24
                // hours, which holds the visit made a moment ago.
                let range = poll(|| {
                    chrome_eval(
                        &app,
                        format!(
                            "(() => {{ const r = [...document.querySelectorAll('ct-screen .select-row')].find(r => r.querySelector('.row-title')?.textContent === {:?}); const s = r?.querySelector('select'); if (!s) return false; s.value = 'LastDay'; s.dispatchEvent(new Event('change')); return true }})()",
                            crate::i18n::tr("time_range")
                        ),
                    ) == "true"
                });
                let cleared = range
                    && poll(|| {
                        chrome_eval(
                            &app,
                            "(() => { const b = document.querySelector('ct-screen .button.primary.wide'); if (b && !b.disabled) b.click(); return !!b })()",
                        ) == "true"
                    })
                    && poll(|| visited(&url) == 0);
                std::thread::sleep(Duration::from_secs(1));
                let same = tab_eval(&app, page, "document.cookie");
                let fresh = open(&app, url.clone());
                std::thread::sleep(Duration::from_secs(2));
                let cookie = tab_eval(&app, fresh, "document.cookie");
                let gone = !cookie.contains("ct_e2e=1") && !same.contains("ct_e2e=1");
                let pass = recorded
                    && private
                    && listed
                    && searched
                    && removed
                    && again
                    && had
                    && range
                    && cleared
                    && gone;
                report(
                    json!({"check": "history", "pass": pass, "recorded": recorded, "private": private,
                    "listed": listed, "searched": searched, "removed": removed, "again": again,
                    "had": had, "range": range, "cleared": cleared, "gone": gone, "cookie": cookie, "same": same}),
                );
                pass
            }
            "bookmarks" => {
                // Task 7: Bookmark this page from the menu; the Bookmarks screen makes a folder,
                // moves, renames, deletes with Undo, and exports to the downloads folder.
                let blank = reset(&app);
                let url = format!("{base}/page.html");
                let page = open(&app, url.clone());
                std::thread::sleep(Duration::from_secs(2));
                let marked = {
                    let url = url.clone();
                    move || ct_core::api::bookmarks::is_bookmarked(url.clone())
                };
                let toggle = |app: &AppHandle| {
                    on_main(app, move |a| {
                        a.state::<Tabs>().activate(a, page);
                        crate::menu::run(a, "bookmark-page");
                    })
                };
                toggle(&app);
                let added = poll(&marked);
                // P1 Task 7: on a saved page it opens the edit sheet (as the star); Delete there
                // is the core's delete.
                toggle(&app);
                let w = first(&app);
                let sheet = poll(|| crate::overlay::shown(w).as_deref() == Some("bookmark"));
                on_main(&app, move |a| crate::overlay::hide(a, w));
                if let Ok(Some(b)) = ct_core::api::bookmarks::find_bookmark(url.clone()) {
                    let _ = ct_core::api::bookmarks::delete_bookmark(b.id);
                }
                let removed = sheet && poll(|| !marked());
                toggle(&app);
                let again = poll(&marked);
                let show = |app: &AppHandle, to: String| {
                    let _ = on_main(app, move |a| {
                        a.state::<Tabs>().activate(a, blank);
                        a.state::<Tabs>().navigate(a, blank, &to)
                    });
                };
                // The screen's text, decoded from the JSON the eval answers with.
                let text = |app: &AppHandle| {
                    serde_json::from_str::<String>(&chrome_eval(
                        app,
                        "document.querySelector('ct-screen:not([hidden])')?.innerText ?? ''",
                    ))
                    .unwrap_or_default()
                };
                let js = |app: &AppHandle, code: &str| chrome_eval(app, code.to_string());
                // Clicks the button whose text is `label` inside `scope`.
                let press = |app: &AppHandle, scope: &str, label: String| {
                    chrome_eval(
                        app,
                        format!(
                            "(() => {{ const b = [...document.querySelectorAll('{scope} button')].find(b => b.textContent.trim() === {label:?}); if (b) b.click(); return !!b }})()"
                        ),
                    ) == "true"
                };
                let tr = crate::i18n::tr;
                // Row and header menus are the system's (screens redesign, Tasks 5 and 6): e2e
                // reads the record and picks an item by its label.
                let menu_after = |app: &AppHandle, open_js: &str| {
                    let before = recorded("screenmenu").len();
                    js(app, open_js) == "true" && poll(|| recorded("screenmenu").len() > before)
                };
                let pick = |app: &AppHandle, label: String| {
                    let last = recorded("screenmenu").last().cloned().unwrap_or_default();
                    let Some(i) = last.split('|').position(|l| l == label) else {
                        return false;
                    };
                    on_main(app, move |a| crate::menu::screen_menu_pick(a, i));
                    true
                };
                let header_js = "(() => { const b = document.querySelector('ct-screen:not([hidden]) .shell-actions .icon-button'); if (b) b.click(); return !!b })()";
                show(&app, "ctbrowser://bookmarks".into());
                let listed = poll(|| text(&app).contains("Page"));
                let header_menu = poll(|| menu_after(&app, header_js))
                    && recorded("screenmenu").last().cloned().unwrap_or_default()
                        == [
                            tr("new_folder"),
                            tr("import_bookmarks"),
                            tr("export_bookmarks"),
                        ]
                        .join("|");
                let folder = header_menu
                    && pick(&app, tr("new_folder"))
                    && poll(|| {
                        js(
                            &app,
                            "(() => { const f = document.querySelector('dialog.sheet input'); if (!f) return false; f.value = 'A'; document.querySelector('dialog.sheet .sheet-button.primary').click(); return true })()",
                        ) == "true"
                    });
                let folder_id = || {
                    ct_core::api::bookmarks::list_children(None)
                        .ok()
                        .and_then(|v| v.into_iter().find(|n| n.is_folder && n.title == "A"))
                        .map(|n| n.id)
                };
                let made = poll(|| folder_id().is_some())
                    && poll(|| text(&app).lines().any(|l| l.trim() == "A"));
                // The sidebar lists the new folder one step in.
                let sidebar = poll(|| {
                    js(
                        &app,
                        "(() => { const i = [...document.querySelectorAll('ct-screen:not([hidden]) .shell-item')].find(i => i.querySelector('.shell-item-label')?.textContent === 'A'); return i ? i.style.getPropertyValue('--depth') : '' })()",
                    ) == "\"1\""
                });
                let more = |app: &AppHandle| {
                    menu_after(
                        app,
                        "(() => { const r = [...document.querySelectorAll('ct-screen .row-wrap')].find(r => r.textContent.includes('Page') || r.textContent.includes('Renamed')); const b = r && r.querySelector('.row-actions .row-more'); if (b) b.click(); return !!b })()",
                    )
                };
                let m1 = poll(|| more(&app));
                let m2 = m1 && pick(&app, tr("move_to"));
                let dialog = js(
                    &app,
                    "[...document.querySelectorAll('dialog.sheet button')].map(b => b.textContent).join('|')",
                );
                let m3 = poll(|| press(&app, "dialog.sheet", "A".into()));
                let moved = m1
                    && m2
                    && m3
                    && poll(|| {
                        folder_id().is_some_and(|f| {
                            ct_core::api::bookmarks::list_children(Some(f)).is_ok_and(|v| {
                                v.iter().any(|n| n.url.as_deref() == Some(url.as_str()))
                            })
                        })
                    });
                show(
                    &app,
                    format!("ctbrowser://bookmarks/{}", folder_id().unwrap_or(0)),
                );
                let inside = poll(|| {
                    js(
                        &app,
                        "document.querySelector('ct-screen:not([hidden]) .screen-body h1')?.textContent ?? ''",
                    ) == "\"A\""
                        && text(&app).contains("Page")
                });
                let renamed = poll(|| more(&app))
                    && pick(&app, tr("edit"))
                    && poll(|| {
                        js(
                            &app,
                            "(() => { const f = document.querySelector('dialog.sheet input'); if (!f) return false; f.value = 'Renamed'; document.querySelector('dialog.sheet .sheet-button.primary').click(); return true })()",
                        ) == "true"
                    })
                    && poll(|| {
                        ct_core::api::bookmarks::find_bookmark(url.clone())
                            .is_ok_and(|b| b.is_some_and(|b| b.title == "Renamed"))
                    });
                let deleted = poll(|| more(&app)) && pick(&app, tr("delete")) && poll(|| !marked());
                let undone = poll(|| {
                    js(
                        &app,
                        "(() => { const b = document.querySelector('ct-toolbar .note-action:not([hidden])'); if (b) b.click(); return !!b })()",
                    ) == "true"
                }) && poll(&marked);
                show(&app, "ctbrowser://bookmarks".into());
                let downloads = std::env::var("CT_DESKTOP_DOWNLOADS").unwrap_or_default();
                let exported = poll(|| menu_after(&app, header_js))
                    && pick(&app, tr("export_bookmarks"))
                    && poll(|| {
                        std::fs::read_dir(&downloads).is_ok_and(|d| {
                            d.flatten().any(|e| {
                                e.file_name().to_string_lossy().starts_with("bookmarks")
                                    && std::fs::read_to_string(e.path())
                                        .is_ok_and(|t| t.contains(&url))
                            })
                        })
                    });
                let pass = added
                    && removed
                    && again
                    && listed
                    && header_menu
                    && folder
                    && made
                    && sidebar
                    && moved
                    && inside
                    && renamed
                    && deleted
                    && undone
                    && exported;
                report(
                    json!({"check": "bookmarks", "pass": pass, "added": added, "removed": removed,
                    "again": again, "listed": listed, "header_menu": header_menu, "folder": folder,
                    "made": made, "sidebar": sidebar, "moved": moved,
                    "inside": inside, "renamed": renamed, "deleted": deleted, "undone": undone,
                    "exported": exported, "m": [m1, m2, m3], "dialog": dialog,
                    "children": format!("{:?}", ct_core::api::bookmarks::list_children(None).map(|v| v.into_iter().map(|n| (n.id, n.title, n.is_folder)).collect::<Vec<_>>())),
                    "folders": format!("{:?}", ct_core::api::bookmarks::list_folders().map(|v| v.into_iter().map(|n| (n.id, n.parent_id, n.title)).collect::<Vec<_>>()))}),
                );
                pass
            }
            "downloads" => {
                // Task 8: Ask before downloading answers through CT_DESKTOP_SAVE_AS (cancel, or a
                // name); incognito always asks; the Downloads screen offers Open and Show only for
                // finished files, and Delete file takes file and row.
                use ct_core::domain::model::DownloadStatus;
                let dir = std::path::PathBuf::from(
                    std::env::var("CT_DESKTOP_DOWNLOADS").expect("CT_DESKTOP_DOWNLOADS"),
                );
                let rows = || ct_core::api::downloads::list_downloads(None).unwrap_or_default();
                let set_ask = |on: bool| {
                    if let Ok(mut s) = ct_core::api::settings::get_settings() {
                        s.download_ask = on;
                        let _ = ct_core::api::settings::save_settings(s);
                    }
                };
                let answer = |v: &str| unsafe { std::env::set_var("CT_DESKTOP_SAVE_AS", v) };
                let blank = reset(&app);
                set_ask(true);
                answer("cancel");
                let before = rows().len();
                let files = || {
                    std::fs::read_dir(&dir)
                        .map(|d| d.flatten().count())
                        .unwrap_or(0)
                };
                let files_before = files();
                let a = open(&app, format!("{base}/download.html"));
                std::thread::sleep(Duration::from_secs(2));
                press(&app, a, "#file");
                std::thread::sleep(Duration::from_secs(3));
                let cancelled = rows().len() == before && files() == files_before;
                answer("renamed.bin");
                press(&app, a, "#file");
                let renamed = poll(|| {
                    std::fs::read(dir.join("renamed.bin")).ok().as_deref()
                        == Some(fixture::FILE_BODY)
                }) && poll(|| {
                    rows()
                        .iter()
                        .any(|d| d.file_name == "renamed.bin" && d.status == DownloadStatus::Done)
                });
                // Incognito asks with the switch off.
                set_ask(false);
                answer("cancel");
                let w = first(&app);
                let url = format!("{base}/download.html?incognito");
                let secret = on_main(&app, move |x| x.state::<Tabs>().open(x, w, &url, true))
                    .expect("incognito tab");
                std::thread::sleep(Duration::from_secs(2));
                let count = rows().len();
                press(&app, secret, "#file");
                std::thread::sleep(Duration::from_secs(3));
                let asked = rows().len() == count;
                unsafe { std::env::remove_var("CT_DESKTOP_SAVE_AS") };
                // A failed one, then the screen's menus.
                let failed = ct_core::api::downloads::create_download(
                    format!("{base}/gone.bin"),
                    "gone.bin".into(),
                    None,
                    None,
                    false,
                    None,
                )
                .and_then(|r| {
                    ct_core::api::downloads::update_download_status(
                        r.id,
                        DownloadStatus::Failed,
                        None,
                        None,
                        None,
                    )
                    .map(|_| r.id)
                })
                .is_ok();
                let _ = on_main(&app, move |x| {
                    x.state::<Tabs>().activate(x, blank);
                    x.state::<Tabs>()
                        .navigate(x, blank, "ctbrowser://downloads")
                });
                // A file's ⋮ opens the system's menu (screens redesign, Task 5); e2e reads what
                // it holds from the record instead of popping it.
                let options = |app: &AppHandle, name: &str| {
                    let before = recorded("screenmenu").len();
                    let opened = chrome_eval(
                        app,
                        format!(
                            "(() => {{ const r = [...document.querySelectorAll('ct-screen .row-wrap')].find(r => r.querySelector('.row-title')?.textContent === {name:?}); const b = r && r.querySelector('.row-actions .row-more'); if (b) b.click(); return !!b }})()"
                        ),
                    ) == "true";
                    let shown = poll(|| recorded("screenmenu").len() > before);
                    let list = recorded("screenmenu").last().cloned().unwrap_or_default();
                    (opened && shown, list)
                };
                let tr = crate::i18n::tr;
                let listed = poll(|| {
                    let t = chrome_eval(
                        &app,
                        "document.querySelector('ct-screen:not([hidden])')?.innerText ?? ''",
                    );
                    t.contains("renamed.bin") && t.contains("gone.bin") && t.contains(&tr("failed"))
                });
                let (_, failed_menu) = options(&app, "gone.bin");
                let failed_only_remove = failed_menu == tr("remove_from_list");
                let (_, done_menu) = options(&app, "renamed.bin");
                let done_full = done_menu
                    == [
                        tr("open"),
                        tr("show"),
                        tr("delete_file"),
                        tr("remove_from_list"),
                    ]
                    .join("|");
                // Delete file is the third item of the last menu (renamed.bin's).
                let deleted = done_full
                    && {
                        on_main(&app, |a| crate::menu::screen_menu_pick(a, 2));
                        true
                    }
                    && poll(|| !dir.join("renamed.bin").exists())
                    && poll(|| !rows().iter().any(|d| d.file_name == "renamed.bin"));
                let pass = cancelled
                    && renamed
                    && asked
                    && failed
                    && listed
                    && failed_only_remove
                    && done_full
                    && deleted;
                report(
                    json!({"check": "downloads", "pass": pass, "cancelled": cancelled,
                    "renamed": renamed, "asked": asked, "failed": failed, "listed": listed,
                    "failed_menu": failed_menu, "done_menu": done_menu, "deleted": deleted}),
                );
                pass
            }
            "about" => {
                // Task 10: About shows the version; its licences list the parts the app ships and
                // open their texts; the filter lists' authors are listed.
                let blank = reset(&app);
                let go = |app: &AppHandle, to: &'static str| {
                    let _ = on_main(app, move |a| {
                        a.state::<Tabs>().activate(a, blank);
                        a.state::<Tabs>().navigate(a, blank, to)
                    });
                };
                let text = |app: &AppHandle| {
                    serde_json::from_str::<String>(&chrome_eval(
                        app,
                        "document.querySelector('ct-screen:not([hidden])')?.innerText ?? ''",
                    ))
                    .unwrap_or_default()
                };
                let version = app.package_info().version.to_string();
                go(&app, "ctbrowser://about");
                let about = poll(|| {
                    let t = text(&app);
                    t.contains(&version) && t.contains(&crate::i18n::tr("open_source_licences"))
                });
                go(&app, "ctbrowser://about/licences");
                let listed = poll(|| {
                    let t = text(&app);
                    t.contains("tauri")
                        && t.contains(&crate::i18n::tr("licences_rust"))
                        && !t.lines().any(|l| l.trim() == "ct_core")
                });
                let opened = poll(|| {
                    chrome_eval(
                        &app,
                        "(() => { const r = [...document.querySelectorAll('ct-screen .row')].find(r => r.querySelector('.row-title')?.textContent === 'adblock'); if (r) r.click(); return !!r })()",
                    ) == "true"
                }) && poll(|| {
                    chrome_eval(
                        &app,
                        "document.querySelector('dialog.sheet .reading-text')?.textContent ?? ''",
                    )
                    .contains("Mozilla Public License")
                });
                let _ = chrome_eval(
                    &app,
                    "document.querySelector('dialog.sheet .sheet-button.primary')?.click(); 1",
                );
                go(&app, "ctbrowser://about/lists");
                let lists = poll(|| text(&app).contains("EasyList"));
                let pass = about && listed && opened && lists;
                report(
                    json!({"check": "about", "pass": pass, "about": about, "listed": listed,
                    "opened": opened, "lists": lists}),
                );
                pass
            }
            "i18n" => {
                // tool/desktop_e2e.sh boots this mode with CT_DESKTOP_LOCALE=id-ID.
                reset(&app);
                let back = chrome_eval(
                    &app,
                    "document.querySelector('ct-toolbar button').getAttribute('aria-label')",
                );
                let lang = chrome_eval(&app, "document.documentElement.lang");
                let item = on_main(&app, |a| {
                    let menu = crate::menu::page_menu(a, None, false).ok()?;
                    let items = menu.items().ok()?;
                    items.first()?.as_menuitem()?.text().ok()
                });
                let pass = crate::i18n::locale() == "id"
                    && back == "\"Kembali\""
                    && lang == "\"id\""
                    && item.as_deref() == Some("Tab baru");
                report(
                    json!({"check": "i18n", "pass": pass, "back": back, "lang": lang, "item": item}),
                );
                pass
            }
            "cache" => {
                let compiled = on_main(&app, |a| a.state::<Shell>().engine.compiled());
                // WebKit holds the compiled lists; their JSON (21 MB for Maximum) is gone once they
                // are in, as on iOS (docs/09 §3.8). Linux keeps it (engine::rule_files).
                let dir = crate::core::dir().expect("core dir").join("content_rules");
                let json: Vec<String> = std::fs::read_dir(&dir)
                    .into_iter()
                    .flatten()
                    .flatten()
                    .map(|e| e.file_name().to_string_lossy().into_owned())
                    .filter(|n| n.starts_with("rules-"))
                    .collect();
                let pass = compiled == 0 && (cfg!(target_os = "linux") || json.is_empty());
                report(json!({"check": "cache", "compiled": compiled, "json": json, "pass": pass}));
                pass
            }
            "block" => {
                let url: tauri::Url = format!("{base}/page.html").parse().unwrap();
                let w = first(&app);
                on_main(&app, move |a| {
                    let shell = a.state::<Shell>();
                    let window = a.get_window(&window::label(w)).expect("window");
                    crate::page::create(
                        &window,
                        "e2e-page",
                        0,
                        Some(&url),
                        ct_core::domain::model::MAIN_PROFILE,
                        false,
                        shell.engine.as_ref(),
                        |b| b,
                    )
                    .map(|_| ())
                })
                .expect("page");
                std::thread::sleep(Duration::from_secs(5));
                let (page, ok, ad) = (
                    seen(&log, "/page.html"),
                    seen(&log, "/ok.png"),
                    seen(&log, "/ads728x90.png"),
                );
                let pass = page > 0 && ok > 0 && ad == 0;
                report(json!({"check": "block", "pass": pass, "page": page, "ok": ok, "ad": ad}));
                pass
            }
            "tabs" => {
                let blank = reset(&app);
                let ids: Vec<u32> = (0..3)
                    .map(|_| open(&app, format!("{base}/page.html")))
                    .collect();
                on_main(&app, {
                    let b = ids[1];
                    move |a| a.state::<Tabs>().activate(a, b)
                });
                on_main(&app, {
                    let b = ids[1];
                    move |a| a.state::<Tabs>().close(a, b)
                })
                .expect("close");
                std::thread::sleep(Duration::from_secs(2));
                let s = snapshot(&app);
                let order: Vec<u32> = s.tabs.iter().map(|t| t.id).collect();
                let titled = s
                    .tabs
                    .iter()
                    .filter(|t| t.id != blank)
                    .all(|t| t.title == "Page" && !t.loading);
                let pass =
                    order == vec![blank, ids[0], ids[2]] && s.active == Some(ids[2]) && titled;
                report(
                    json!({"check": "tabs", "pass": pass, "order": order, "active": s.active, "titled": titled}),
                );
                pass
            }
            "last-tab" => {
                // Closing a window's last tab closes the window (Chrome, Safari). macOS keeps the
                // app running without windows, and the Dock (`Reopen`) opens one with a blank tab;
                // elsewhere a second window keeps the app open for the check.
                let blank = reset(&app);
                let w = first(&app);
                #[cfg(not(target_os = "macos"))]
                let other = new_window(&app);
                let id = open(&app, format!("{base}/page.html"));
                for gone in [blank, id] {
                    on_main(&app, move |a| a.state::<Tabs>().close(a, gone)).expect("close");
                }
                std::thread::sleep(Duration::from_secs(1));
                let left = windows(&app);
                let closed = !left.contains(&w);
                #[cfg(target_os = "macos")]
                let (alive, reopened) = {
                    let alive = left.is_empty();
                    let n = new_window(&app);
                    std::thread::sleep(Duration::from_secs(3));
                    let s = snapshot_in(&app, n);
                    let reopened = s.tabs.len() == 1
                        && s.tabs[0].url == "about:blank"
                        && s.active == Some(s.tabs[0].id);
                    (alive, reopened)
                };
                #[cfg(not(target_os = "macos"))]
                let (alive, reopened) = (left == vec![other], true);
                let pass = closed && alive && reopened;
                report(
                    json!({"check": "last-tab", "pass": pass, "closed": closed, "alive": alive, "reopened": reopened}),
                );
                pass
            }
            "session-clear" => {
                // Task 9, run 1 of 2 (tool/desktop_e2e.sh: session-clear, then session-cleared on
                // the same data): Clear data on exit for tabs, history and cookies; a page with a
                // cookie and a visit; then the app quits.
                if let Ok(mut s) = ct_core::api::settings::get_settings() {
                    s.clear_on_exit = true;
                    s.clear_on_exit_types = "tabs,history,cookies".into();
                    let _ = ct_core::api::settings::save_settings(s);
                }
                std::thread::sleep(Duration::from_secs(2));
                let url = format!("{base}/page.html?clear");
                let page = open(&app, url.clone());
                let visited = poll(|| {
                    ct_core::api::history::list_history(None, 20)
                        .is_ok_and(|v| v.iter().any(|e| e.url == url))
                });
                let _ = tab_eval(&app, page, "document.cookie = 'ct_clear=1; max-age=3600'");
                let cookie = tab_eval(&app, page, "document.cookie").contains("ct_clear=1");
                on_main(&app, |a| a.state::<Tabs>().save_now(a));
                let saved = ct_core::api::settings::load_session()
                    .is_ok_and(|s| s.tabs.iter().any(|t| t.url.contains("page.html?clear")));
                let pass = visited && cookie && saved;
                report(
                    json!({"check": "session-clear", "pass": pass, "visited": visited,
                    "cookie": cookie, "saved": saved}),
                );
                pass
            }
            "session-cleared" => {
                // Task 9, run 2: the start cleared tabs, history and cookies before anything came
                // back.
                std::thread::sleep(Duration::from_secs(3));
                let restored = snapshot(&app)
                    .tabs
                    .iter()
                    .any(|t| t.url.contains("page.html?clear"));
                let history = ct_core::api::history::list_history(None, 20)
                    .map(|v| v.len())
                    .unwrap_or(99);
                let page = open(&app, format!("{base}/page.html?after"));
                std::thread::sleep(Duration::from_secs(2));
                let cookie = tab_eval(&app, page, "document.cookie");
                if let Ok(mut s) = ct_core::api::settings::get_settings() {
                    s.clear_on_exit = false;
                    let _ = ct_core::api::settings::save_settings(s);
                }
                let pass = !restored && history <= 1 && !cookie.contains("ct_clear=1");
                report(
                    json!({"check": "session-cleared", "pass": pass, "restored": restored,
                    "history": history, "cookie": cookie}),
                );
                pass
            }
            "session-off" => {
                // Task 9, run 1 of 2: Reopen tabs on start off, with a page in the session.
                std::thread::sleep(Duration::from_secs(2));
                let _ = open(&app, format!("{base}/page.html?kept"));
                std::thread::sleep(Duration::from_secs(2));
                on_main(&app, |a| a.state::<Tabs>().save_now(a));
                if let Ok(mut s) = ct_core::api::settings::get_settings() {
                    s.restore_tabs = false;
                    let _ = ct_core::api::settings::save_settings(s);
                }
                let saved = ct_core::api::settings::load_session()
                    .is_ok_and(|s| s.tabs.iter().any(|t| t.url.contains("page.html?kept")));
                report(json!({"check": "session-off", "pass": saved}));
                saved
            }
            "session-norestore" => {
                // Task 9, run 2: one blank tab; the saved session is still there.
                std::thread::sleep(Duration::from_secs(3));
                let tabs = snapshot(&app).tabs;
                let blank = tabs.len() == 1 && !tabs[0].url.contains("page.html");
                let kept = ct_core::api::settings::load_session()
                    .is_ok_and(|s| s.tabs.iter().any(|t| t.url.contains("page.html?kept")));
                if let Ok(mut s) = ct_core::api::settings::get_settings() {
                    s.restore_tabs = true;
                    let _ = ct_core::api::settings::save_settings(s);
                }
                let pass = blank && kept;
                report(
                    json!({"check": "session-norestore", "pass": pass, "blank": blank,
                    "kept": kept, "tabs": tabs.len()}),
                );
                pass
            }
            "session-save" => {
                // Builds what session-restore expects (tool/desktop_e2e.sh runs them in order on one
                // data folder): window 1 with three pages (the second active), an incognito and a
                // blank tab; window 2 with one page at 900×600 (120, 140). The app then quits as
                // Cmd+Q does, which saves the session.
                reset(&app);
                let w1 = first(&app);
                let ids: Vec<u32> = (1..=3)
                    .map(|i| open_in(&app, w1, format!("{base}/page.html?{i}")))
                    .collect();
                let secret = format!("{base}/page.html?secret");
                on_main(&app, move |a| a.state::<Tabs>().open(a, w1, &secret, true))
                    .expect("incognito");
                // Week 35, Task 2: a closed tab goes to the session's Recent tabs.
                let gone = open_in(&app, w1, format!("{base}/page.html?gone"));
                std::thread::sleep(Duration::from_secs(1));
                on_main(&app, move |a| a.state::<Tabs>().close(a, gone)).expect("close");
                let active = ids[1];
                on_main(&app, move |a| a.state::<Tabs>().activate(a, active));
                // P4 Task 4: the first two pages in a group "Saved", colour 2, expanded.
                let pair = vec![ids[0], ids[1]];
                on_main(&app, move |a| {
                    let tabs = a.state::<Tabs>();
                    let gid = tabs.group_new(a, &pair)?;
                    tabs.group_update(a, gid, Some("Saved".into()), Some(2))
                })
                .expect("group");
                let w2 = new_window(&app);
                std::thread::sleep(Duration::from_secs(3));
                open_in(&app, w2, format!("{base}/page.html?4"));
                on_main(&app, move |a| {
                    if let Some(w) = a.get_window(&window::label(w2)) {
                        let _ = w.set_size(tauri::LogicalSize::new(900.0, 600.0));
                        let _ = w.set_position(tauri::LogicalPosition::new(120.0, 140.0));
                    }
                });
                std::thread::sleep(Duration::from_secs(3));
                let built = windows(&app).len() == 2
                    && snapshot_in(&app, w1).tabs.len() == 5
                    && snapshot_in(&app, w1).groups.len() == 1
                    && snapshot_in(&app, w2).tabs.len() == 2;
                report(json!({"check": "session-save", "pass": built}));
                built
            }
            "session-restore" => {
                // Review Focus 3 and 5, docs/09 §2.6: the windows come back where they were, with
                // their pages in order and the active one; incognito and blank tabs do not; only the
                // active tabs load until another is picked.
                std::thread::sleep(Duration::from_secs(3));
                let ws = windows(&app);
                let (a, b) = (
                    ws.first().copied().unwrap_or(0),
                    ws.get(1).copied().unwrap_or(0),
                );
                let sa = snapshot_in(&app, a);
                let sb = snapshot_in(&app, b);
                let ends = |s: &crate::tabs::Snapshot| -> Vec<String> {
                    s.tabs
                        .iter()
                        .map(|t| t.url.rsplit('/').next().unwrap_or("").to_string())
                        .collect()
                };
                let order = ends(&sa) == ["page.html?1", "page.html?2", "page.html?3"]
                    && ends(&sb) == ["page.html?4"];
                let active = sa.active == sa.tabs.get(1).map(|t| t.id);
                let private = sa.tabs.iter().chain(&sb.tabs).all(|t| !t.incognito);
                let has_view =
                    |id: u32| on_main(&app, move |x| x.get_webview(&format!("tab-{id}")).is_some());
                let lazy = sa.tabs.len() == 3
                    && has_view(sa.tabs[1].id)
                    && !has_view(sa.tabs[0].id)
                    && !has_view(sa.tabs[2].id)
                    && sa.tabs[0].title == "Page";
                let picked = sa.tabs.first().map_or(0, |t| t.id);
                on_main(&app, move |x| x.state::<Tabs>().activate(x, picked));
                let loads = has_view(picked);
                let place = window_place(&app, b);
                let placed = place == [120, 140, 900, 600];
                let recent = on_main(&app, |x| x.state::<Tabs>().closed_list())
                    .iter()
                    .any(|c| c.url.ends_with("page.html?gone"));
                // P4 Task 4: the group came back with its two tabs.
                let group = sa.groups.len() == 1
                    && sb.groups.is_empty()
                    && sa.groups[0].title == "Saved"
                    && sa.groups[0].color == 2
                    && !sa.groups[0].collapsed
                    && sa.tabs.len() == 3
                    && sa.tabs[0].group == Some(sa.groups[0].id)
                    && sa.tabs[1].group == Some(sa.groups[0].id)
                    && sa.tabs[2].group.is_none();
                let pass = ws.len() == 2
                    && group
                    && order
                    && active
                    && private
                    && lazy
                    && loads
                    && placed
                    && recent;
                report(
                    json!({"check": "session-restore", "pass": pass, "windows": ws.len(), "order": order,
                    "active": active, "private": private, "lazy": lazy, "loads": loads, "place": place,
                    "recent": recent, "group": group}),
                );
                // Review Focus 2, checked by session-last: the windows close one by one; the last
                // one stays the session.
                for w in ws {
                    on_main(&app, move |x| {
                        x.get_window(&window::label(w)).map(|w| w.close())
                    });
                    std::thread::sleep(Duration::from_millis(800));
                }
                // macOS: the Dock icon opens a blank window (Reopen); saving that must not wipe the
                // closed window's session.
                if cfg!(target_os = "macos") {
                    new_window(&app);
                    std::thread::sleep(Duration::from_secs(3));
                    on_main(&app, |x| x.state::<Tabs>().save_now(x));
                }
                pass
            }
            "session-last" => {
                std::thread::sleep(Duration::from_secs(3));
                let ws = windows(&app);
                let s = snapshot_in(&app, ws.first().copied().unwrap_or(0));
                let only =
                    ws.len() == 1 && s.tabs.len() == 1 && s.tabs[0].url.ends_with("/page.html?4");
                let place = window_place(&app, ws.first().copied().unwrap_or(0));
                let pass = only && place == [120, 140, 900, 600];
                report(
                    json!({"check": "session-last", "pass": pass, "windows": ws.len(), "only": only, "place": place}),
                );
                pass
            }
            "incognito" => {
                // docs/09 §5, Review Focus 5: incognito tabs share one cookie jar, which normal tabs
                // never see and which is gone once the last incognito tab closes; a blank incognito
                // tab shows what incognito does and does not hide.
                reset(&app);
                let w = first(&app);
                let url = format!("{base}/page.html?incognito");
                let open_private = |app: &AppHandle| {
                    let url = url.clone();
                    on_main(app, move |a| a.state::<Tabs>().open(a, w, &url, true))
                        .expect("incognito tab")
                };
                let a = open_private(&app);
                let b = open_private(&app);
                let normal = open(&app, format!("{base}/page.html?normal"));
                std::thread::sleep(Duration::from_secs(2));
                tab_eval(&app, a, "document.cookie = 'ct_private=1; path=/'; 1");
                let has = |app: &AppHandle, id: u32| {
                    tab_eval(app, id, "document.cookie.includes('ct_private=1')") == "true"
                };
                let shared = has(&app, b);
                let hidden = !has(&app, normal);
                for id in [a, b] {
                    on_main(&app, move |x| x.state::<Tabs>().close(x, id)).expect("close");
                }
                std::thread::sleep(Duration::from_secs(1));
                let c = open_private(&app);
                std::thread::sleep(Duration::from_secs(2));
                let cleared = !has(&app, c);
                let blank = on_main(&app, move |x| x.state::<Tabs>().open(x, w, "", true))
                    .expect("blank incognito tab");
                std::thread::sleep(Duration::from_secs(1));
                let text = chrome_eval(
                    &app,
                    "(() => { const p = document.querySelector('ct-incognito'); return p && !p.hidden ? p.textContent : ''; })()",
                );
                let explained = text.contains("You're incognito")
                    && text.contains("Pages you view here won't be saved in history. Sites, your network, and downloads can still see what you do.")
                    && text.contains("Cookies and site data are deleted when you close the last incognito tab.");
                let full = chrome_eval(&app, "innerHeight")
                    .parse::<f64>()
                    .is_ok_and(|h| h > 88.0);
                let pass = shared && hidden && cleared && explained && full;
                report(
                    json!({"check": "incognito", "pass": pass, "shared": shared, "hidden": hidden,
                    "cleared": cleared, "explained": explained, "full": full, "blank": blank}),
                );
                pass
            }
            "download" => {
                // docs/09 §6, Review Focus 1: a file goes to the Downloads folder (here the e2e
                // one) under its own name, then `name (1)`; the core keeps it as Done; the note
                // shows in the window of the tab that downloaded it, and only there.
                let dir = std::path::PathBuf::from(
                    std::env::var("CT_DESKTOP_DOWNLOADS").expect("CT_DESKTOP_DOWNLOADS"),
                );
                let click = "document.getElementById('file').click(); 1";
                let note = "(() => { const b = document.querySelector('ct-toolbar'); const a = b.querySelector('.note-action'); return b.querySelector('.message').textContent + '|' + (a && !a.hidden ? a.textContent : ''); })()";
                let saved = |path: std::path::PathBuf| {
                    poll(|| std::fs::read(&path).ok().as_deref() == Some(fixture::FILE_BODY))
                };
                // The core asks before downloading by default (as Android); this mode is about
                // downloading without the panel (the `downloads` mode covers asking).
                if let Ok(mut s) = ct_core::api::settings::get_settings() {
                    s.download_ask = false;
                    let _ = ct_core::api::settings::save_settings(s);
                }
                reset(&app);
                let w1 = first(&app);
                let a = open(&app, format!("{base}/download.html"));
                std::thread::sleep(Duration::from_secs(2));
                tab_eval(&app, a, click);
                let first_saved = saved(dir.join("file.bin"));
                let recorded = poll(|| {
                    ct_core::api::downloads::list_downloads(None)
                        .unwrap_or_default()
                        .iter()
                        .any(|d| {
                            d.file_name == "file.bin"
                                && d.status == ct_core::domain::model::DownloadStatus::Done
                                && d.total_bytes == Some(fixture::FILE_BODY.len() as i64)
                                && d.local_uri.as_deref()
                                    == Some(dir.join("file.bin").to_string_lossy().as_ref())
                        })
                });
                let noted =
                    poll(|| chrome_eval_in(&app, w1, note) == "\"Downloaded file.bin|Show\"");
                let w2 = new_window(&app);
                std::thread::sleep(Duration::from_secs(3));
                let b = open_in(&app, w2, format!("{base}/download.html?2"));
                std::thread::sleep(Duration::from_secs(2));
                tab_eval(&app, b, click);
                let second_saved = saved(dir.join("file (1).bin"));
                let there =
                    poll(|| chrome_eval_in(&app, w2, note) == "\"Downloaded file (1).bin|Show\"");
                let not_here = !chrome_eval_in(&app, w1, note).contains("file (1)");
                let pass = first_saved && recorded && noted && second_saved && there && not_here;
                report(
                    json!({"check": "download", "pass": pass, "saved": first_saved,
                    "recorded": recorded, "noted": noted, "second": second_saved, "there": there,
                    "not_here": not_here}),
                );
                pass
            }
            "g3" => {
                // G3 desktop (docs/08): 30 tabs open; switching to a live tab, from activate to the
                // page's first frame, p90 < 100 ms; no tab reloads or crashes. A page notes its
                // frame (visibilitychange, then requestAnimationFrame) when it shows; WebKit may
                // give a hidden window no frames, so the time until the page answers is kept too.
                reset(&app);
                let w = first(&app);
                // G3 switches between 30 live tabs. Past the tab limit (Tabs kept in memory, 3 to
                // 8 by RAM) the oldest would lose their webviews and reload, so this mode lifts
                // the limit and puts it back.
                let set_limit = |n: u32| {
                    if let Ok(mut s) = ct_core::api::settings::get_settings() {
                        s.max_live_tabs = n;
                        let _ = ct_core::api::settings::save_settings(s);
                    }
                };
                let limit_before =
                    ct_core::api::settings::get_settings().map_or(0, |s| s.max_live_tabs);
                set_limit(31);
                let before = webkit_pids();
                let ids: Vec<u32> = (0..30)
                    .map(|i| open_in(&app, w, format!("{base}/page.html?g3={i}")))
                    .collect();
                // Loaded means the page itself says so: a tab's `loading` is false before its
                // first page starts.
                let started = std::time::Instant::now();
                let unloaded: Vec<u32> = ids
                    .iter()
                    .copied()
                    .filter(|&id| {
                        !poll_for(Duration::from_secs(30), || {
                            tab_eval(&app, id, "document.readyState === 'complete' && location.search.startsWith('?g3=')") == "true"
                        })
                    })
                    .collect();
                let loaded = unloaded.is_empty();
                let loaded_ms = started.elapsed().as_millis();
                for &id in &ids {
                    tab_eval(
                        &app,
                        id,
                        "window.ctMark = 7; window.ctShown = 0; document.addEventListener('visibilitychange', () => { if (!document.hidden) requestAnimationFrame(() => { window.ctShown = Date.now(); }); }); 1",
                    );
                }
                let now = || {
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map_or(0, |d| d.as_millis() as i64)
                };
                let (mut frames, mut answers) = (Vec::new(), Vec::new());
                // Ten tabs, none of them active (the last one opened is).
                for &id in ids.iter().step_by(3) {
                    tab_eval(&app, id, "window.ctShown = 0; 1");
                    let t0 = now();
                    on_main(&app, move |a| a.state::<Tabs>().activate(a, id));
                    if tab_eval(&app, id, "1") == "1" {
                        answers.push(now() - t0);
                    }
                    let mut shown = 0;
                    poll_for(Duration::from_secs(1), || {
                        shown = tab_eval(&app, id, "window.ctShown").parse().unwrap_or(0);
                        shown > 0
                    });
                    if shown > 0 {
                        frames.push(shown - t0);
                    }
                    std::thread::sleep(Duration::from_millis(300));
                }
                let live = ids
                    .iter()
                    .all(|&id| tab_eval(&app, id, "window.ctMark") == "7");
                let open_tabs = snapshot_in(&app, w).tabs.len();
                let (rss_app, rss_webkit, webkit) = rss(&before);
                let p = |v: &mut Vec<i64>, q: f64| -> Option<i64> {
                    v.sort_unstable();
                    (!v.is_empty())
                        .then(|| v[((v.len() as f64 * q).ceil() as usize).clamp(1, v.len()) - 1])
                };
                let (f50, f90) = (p(&mut frames, 0.5), p(&mut frames, 0.9));
                let (a50, a90) = (p(&mut answers, 0.5), p(&mut answers, 0.9));
                // Frames when WebKit gives them; otherwise the answer time stands in (docs/08, G3 row).
                // A screen without a GPU (CT_E2E_NO_GPU, Xvfb on CI) draws with the CPU: its frame
                // time is the software rasterizer's, 208 ms at p50 on a 4-core runner while the
                // page answered in 8 ms (28 December 2026), so the answer stands in there too.
                let gpu = std::env::var_os("CT_E2E_NO_GPU").is_none();
                let p90 = if gpu && frames.len() == 10 { f90 } else { a90 };
                set_limit(limit_before);
                let pass = loaded
                    && live
                    && open_tabs == 31
                    && answers.len() == 10
                    && p90.is_some_and(|v| v < 100);
                report(
                    json!({"check": "g3", "pass": pass, "loaded": loaded, "live": live,
                    "tabs": open_tabs, "loaded_ms": loaded_ms, "unloaded": unloaded, "frames": frames.len(),
                    "gpu": gpu,
                    "frame_p50": f50, "frame_p90": f90,
                    "answer_p50": a50, "answer_p90": a90, "rss_app_mb": rss_app / 1024,
                    "rss_webkit_new_mb": rss_webkit / 1024, "webkit_new": webkit}),
                );
                pass
            }
            "windows" => {
                // Review Focus 1: each window's chrome shows its own tabs; a tab moved to a new
                // window keeps its page; closing a window takes its tabs and leaves the others.
                reset(&app);
                let w1 = first(&app);
                let w2 = new_window(&app);
                std::thread::sleep(Duration::from_secs(3));
                let x = open_in(&app, w2, format!("{base}/page.html"));
                let y = open_in(&app, w2, format!("{base}/page.html?y"));
                std::thread::sleep(Duration::from_secs(2));
                let strip1 = chrome_eval_in(&app, w1, STRIP);
                let strip2 = chrome_eval_in(&app, w2, STRIP);
                let own = strip1 == "1" && strip2 == "3";
                tab_eval(&app, x, "window.ctMark = 7; 1");
                let w3 = on_main(&app, move |a| a.state::<Tabs>().move_to_new_window(a, x))
                    .expect("move");
                std::thread::sleep(Duration::from_secs(3));
                let kept = tab_eval(&app, x, "String(window.ctMark)") == "\"7\"";
                let moved = on_main(&app, move |a| a.state::<Tabs>().window_of(x)) == Some(w3)
                    && snapshot_in(&app, w2).tabs.len() == 2
                    && chrome_eval_in(&app, w3, STRIP) == "1";
                on_main(&app, move |a| {
                    a.get_window(&window::label(w2)).map(|w| w.close())
                });
                std::thread::sleep(Duration::from_secs(1));
                let left = windows(&app);
                let gone = !left.contains(&w2)
                    && on_main(&app, move |a| a.state::<Tabs>().window_of(y)).is_none();
                let others = left.contains(&w1) && left.contains(&w3);
                let pass = own && kept && moved && gone && others;
                report(
                    json!({"check": "windows", "pass": pass, "strips": [strip1, strip2], "kept": kept,
                    "moved": moved, "gone": gone, "others": others}),
                );
                pass
            }

            "schemes" => {
                // A page's own way to file: or the app's scheme is refused; another app's scheme
                // asks first (P2 Task 8); a javascript: URL typed in the omnibox is never run (the
                // core searches it as words).
                let id = open(&app, format!("{base}/page.html"));
                std::thread::sleep(Duration::from_secs(2));
                for target in ["file:///etc/hosts", "ctbrowser://new-tab"] {
                    let js = format!("location.href = {target:?}");
                    on_main(&app, move |a| a.state::<Tabs>().eval(a, id, &js)).expect("eval");
                    std::thread::sleep(Duration::from_millis(800));
                }
                // Another app's address from the page itself: its sheet (P2 Task 8), Cancel.
                let w = first(&app);
                let js = "location.href = 'ctbrowser-test:schemes'".to_string();
                on_main(&app, move |a| a.state::<Tabs>().eval(a, id, &js)).expect("eval");
                let external = poll(|| crate::overlay::shown(w).as_deref() == Some("app"));
                on_main(&app, move |a| crate::overlay::hide(a, w));
                let stayed = snapshot(&app)
                    .tabs
                    .iter()
                    .any(|t| t.id == id && t.url.ends_with("/page.html") && t.title == "Page");
                let typed = on_main(&app, move |a| {
                    a.state::<Tabs>()
                        .navigate(a, id, "javascript:document.title='typed'")
                });
                std::thread::sleep(Duration::from_millis(1500));
                let tab = snapshot(&app)
                    .tabs
                    .into_iter()
                    .find(|t| t.id == id)
                    .unwrap();
                let not_run = tab.title != "typed" && !tab.url.starts_with("javascript:");
                let pass = stayed && not_run && typed.is_ok() && external;
                report(
                    json!({"check": "schemes", "pass": pass, "stayed": stayed, "not_run": not_run, "external": external, "url": tab.url}),
                );
                pass
            }
            "omnibox" => {
                // Review Focus: the core decides what typed text is; the UI never guesses.
                let id = reset(&app);
                let typed = format!("127.0.0.1:{port}/page.html");
                on_main(&app, move |a| a.state::<Tabs>().navigate(a, id, &typed)).expect("address");
                std::thread::sleep(Duration::from_secs(2));
                let address = snapshot(&app).tabs[0].url.clone();
                on_main(&app, move |a| {
                    a.state::<Tabs>().navigate(a, id, "riverside daily")
                })
                .expect("search");
                std::thread::sleep(Duration::from_secs(4));
                let search = snapshot(&app).tabs[0].url.clone();
                let pass = address == format!("{base}/page.html")
                    && search.starts_with("https://duckduckgo.com/")
                    && search.contains("riverside");
                report(
                    json!({"check": "omnibox", "pass": pass, "address": address, "search": search}),
                );
                pass
            }
            "ui" => {
                // The chrome shows the active tab's title and its address domain first.
                reset(&app);
                open(&app, format!("{base}/page.html"));
                std::thread::sleep(Duration::from_secs(3));
                let title = chrome_eval(
                    &app,
                    "document.querySelector('ct-tabstrip .tab.active .title').textContent",
                );
                let domain = chrome_eval(
                    &app,
                    "document.querySelector('ct-toolbar .shown .domain')?.textContent ?? ''",
                );
                let tabs =
                    chrome_eval(&app, "document.querySelectorAll('ct-tabstrip .tab').length");
                let pass = title == "\"Page\"" && domain.contains("127.0.0.1") && tabs == "2";
                report(
                    json!({"check": "ui", "pass": pass, "title": title, "domain": domain, "tabs": tabs}),
                );
                pass
            }
            "clicks" => {
                // R-35: every chrome control clicked for real, through the chrome's DOM.
                let blank = reset(&app);
                let page = open(&app, format!("{base}/page.html"));
                std::thread::sleep(Duration::from_secs(2));
                let count = |app: &AppHandle| snapshot(app).tabs.len();
                chrome_eval(
                    &app,
                    "document.querySelector('ct-tabstrip .new-tab').click(); 1",
                );
                std::thread::sleep(Duration::from_secs(1));
                let after_new = count(&app);
                chrome_eval(
                    &app,
                    "document.querySelector('ct-tabstrip .tab.active .close').click(); 1",
                );
                std::thread::sleep(Duration::from_secs(1));
                let after_close = count(&app);
                chrome_eval(
                    &app,
                    "document.querySelectorAll('ct-tabstrip .tab')[0].click(); 1",
                );
                std::thread::sleep(Duration::from_millis(800));
                let picked = snapshot(&app).active == Some(blank);
                let typed = format!(
                    "const i = document.querySelector('ct-toolbar .address'); i.focus(); \
                     i.value = '127.0.0.1:{port}/page.html'; i.dispatchEvent(new Event('input')); i.form.requestSubmit(); 1"
                );
                chrome_eval(&app, typed);
                std::thread::sleep(Duration::from_secs(2));
                let url_of = |app: &AppHandle| {
                    snapshot(app)
                        .tabs
                        .iter()
                        .find(|t| t.id == blank)
                        .map(|t| t.url.clone())
                        .unwrap_or_default()
                };
                let opened = url_of(&app) == format!("{base}/page.html");
                let loads = seen(&log, "/page.html");
                chrome_eval(
                    &app,
                    "document.querySelector('ct-toolbar [aria-label=Reload]').click(); 1",
                );
                std::thread::sleep(Duration::from_secs(2));
                let reloaded = seen(&log, "/page.html") > loads;
                chrome_eval(
                    &app,
                    "document.querySelector('ct-toolbar [aria-label=Back]').click(); 1",
                );
                std::thread::sleep(Duration::from_secs(2));
                let back = url_of(&app) == "about:blank";
                let pass =
                    after_new == 3 && after_close == 2 && picked && opened && reloaded && back;
                report(
                    json!({"check": "clicks", "pass": pass, "new": after_new, "close": after_close, "picked": picked,
                    "opened": opened, "reloaded": reloaded, "back": back, "page": page}),
                );
                pass
            }
            "quit" => {
                // Review Focus: closing the window with tabs open ends the process (the runner times
                // it); on macOS the app stays without windows, and quitting ends it.
                reset(&app);
                for _ in 0..3 {
                    open(&app, format!("{base}/page.html"));
                }
                std::thread::sleep(Duration::from_secs(2));
                let w = first(&app);
                report(
                    json!({"check": "quit", "closing": true, "tabs": snapshot(&app).tabs.len()}),
                );
                on_main(&app, move |a| {
                    a.get_window(&window::label(w)).map(|w| w.close())
                });
                #[cfg(target_os = "macos")]
                {
                    std::thread::sleep(Duration::from_secs(1));
                    let stays = windows(&app).is_empty();
                    report(json!({"check": "quit", "pass": stays, "stays": stays}));
                    app.exit(if stays { 0 } else { 1 });
                }
                return;
            }
            "hardening" => {
                // Review Focus: a page (and its frames) cannot see Tauri's globals, IPC stays
                // refused, the browser's own scripts in a page are not its person's click, and a
                // frame cannot post to the app as its page.
                reset(&app);
                open(&app, format!("{base}/fp.html"));
                open(&app, format!("{base}/ipc.html"));
                open(&app, format!("{base}/act.html"));
                let framed = open(&app, format!("{base}/frame-post.html"));
                std::thread::sleep(Duration::from_secs(4));
                let own_words = seen(&log, "/frame-posted") > 0
                    && snapshot(&app)
                        .tabs
                        .iter()
                        .any(|t| t.id == framed && !t.audible);
                let lines: Vec<String> = log
                    .lock()
                    .unwrap()
                    .iter()
                    .filter(|l| ["/fp?", "/ipc?", "/act"].iter().any(|p| l.starts_with(p)))
                    .cloned()
                    .collect();
                let has = |needle: &str| lines.iter().any(|l| l.contains(needle));
                // Unclicked as it starts and once the browser's scripts ran (an engine without
                // userActivation says "none").
                let unclicked =
                    |at: &str| has(&format!("{at}?false")) || has(&format!("{at}?none"));
                let pass = has("/fp?tauri=0")
                    && has("/fp?frame=0")
                    && has("/ipc?ok=0")
                    && unclicked("/act0")
                    && unclicked("/act")
                    && !has("tauri=1")
                    && !has("frame=1")
                    && !has("ok=1")
                    && own_words;
                report(
                    json!({"check": "hardening", "pass": pass, "own_words": own_words, "seen": lines}),
                );
                pass
            }
            "cosmetic" => {
                // Host CSS and scriptlets before the page's own scripts; generic rules once the
                // names reach the core (docs/09 §3.5).
                reset(&app);
                let id = open(&app, format!("{base}/cosmetic.html"));
                std::thread::sleep(Duration::from_secs(3));
                // The page's own <style> elements: WebKit's list also hides My filters' cosmetic
                // rules, so the computed style alone would not show the scripts at work.
                let styled = |class: &str| {
                    tab_eval(
                        &app,
                        id,
                        format!(
                            "[...document.querySelectorAll('style')].some(s => s.textContent.includes('.{class}'))"
                        ),
                    )
                };
                let (generic, host) = (styled("ct-e2e-generic"), styled("ct-e2e-host"));
                let early = seen(&log, "/cos?const=1");
                // Another site cannot ask for this one's rules: they would tell it which sites the
                // person made rules for.
                let other = base.replace("127.0.0.1", "localhost");
                let spy = open(&app, format!("{other}/titled.html?spy"));
                let asks = poll(|| document_at(&app, spy, "?spy"));
                let ask_for = |h: &str| {
                    tab_eval(
                        &app,
                        spy,
                        format!(
                            "window.__told = ''; window.__ctApply = (p) => {{ window.__told += JSON.stringify(p) }}; window.__ctPost(JSON.stringify({{ k: 'cosmetic', h: {h:?} }})); 1"
                        ),
                    );
                    std::thread::sleep(Duration::from_millis(1500));
                    tab_eval(&app, spy, "window.__told").contains("ct-e2e-host")
                };
                let kept = asks && !ask_for(&format!("{base}/cosmetic.html"));
                // Windows sets a tab's scripts once: a host's CSS comes through fallback.js's
                // message, a little after the page's own first script (engine/windows.rs).
                let pass =
                    (early > 0 || cfg!(windows)) && generic == "true" && host == "true" && kept;
                report(
                    json!({"check": "cosmetic", "pass": pass, "early": early, "generic": generic,
                    "host": host, "kept": kept}),
                );
                pass
            }
            "myscripts" => {
                // Five features (Task 9): a user script runs in a normal tab and not in incognito,
                // and shows on the My scripts screen; a procedural rule hides only the element
                // whose text matches; the chrome reports whether it can speak.
                let blank = reset(&app);
                let source = "// ==UserScript==\n// @name e2e mine\n// @match http://127.0.0.1/*\n// ==/UserScript==\ndocument.documentElement.dataset.mine = '1';";
                let saved = ct_core::api::scripts::save(None, source.into(), None).map(|s| s.id);
                let url = format!("{base}/scripts.html");
                let id = open(&app, url.clone());
                let mine = |app: &AppHandle, id: u32| {
                    tab_eval(app, id, "document.documentElement.dataset.mine ?? ''")
                };
                let ran = poll(|| mine(&app, id) == "\"1\"");
                let display = |app: &AppHandle, el: &str| {
                    tab_eval(
                        app,
                        id,
                        format!("getComputedStyle(document.getElementById('{el}')).display"),
                    )
                };
                let hidden = poll(|| display(&app, "hide") == "\"none\"");
                let kept = display(&app, "keep") != "\"none\"";
                // :has holding a procedural operator (review finding 3).
                let has = poll(|| display(&app, "has-hide") == "\"none\"")
                    && display(&app, "has-keep") != "\"none\"";
                // A redirect to another origin: the fallback runs the procedural rules (finding 2).
                let moved = open(&app, format!("{base}/to-local"));
                let redirected = poll(|| {
                    tab_eval(
                        &app,
                        moved,
                        "location.host.startsWith('localhost') && getComputedStyle(document.getElementById('hide')).display",
                    ) == "\"none\""
                });
                let w = first(&app);
                let secret = on_main(&app, move |a| a.state::<Tabs>().open(a, w, &url, true))
                    .unwrap_or_default();
                std::thread::sleep(Duration::from_secs(3));
                let private = secret != 0 && mine(&app, secret) == "\"\"";
                let _ = on_main(&app, move |a| {
                    a.state::<Tabs>().activate(a, blank);
                    a.state::<Tabs>()
                        .navigate(a, blank, "ctbrowser://adblock/my-scripts")
                });
                let listed = poll(|| {
                    chrome_eval(
                        &app,
                        "[...document.querySelectorAll('ct-screen:not([hidden]) .row-title')].some(r => r.textContent === 'e2e mine')",
                    ) == "true"
                });
                let speech = chrome_eval(&app, "'speechSynthesis' in window");
                let voiced = poll(|| {
                    chrome_eval(
                        &app,
                        "'speechSynthesis' in window && speechSynthesis.getVoices().length > 0",
                    ) == "true"
                });
                let voices = chrome_eval(
                    &app,
                    "'speechSynthesis' in window ? speechSynthesis.getVoices().length : -1",
                );
                chrome_eval(
                    &app,
                    "(() => { if (!('speechSynthesis' in window)) return 0; const u = new SpeechSynthesisUtterance('a'); u.volume = 0; u.onend = () => window.__ctSpoke = 'end'; u.onerror = e => window.__ctSpoke = 'error ' + e.error; speechSynthesis.speak(u); return 1 })()",
                );
                poll(|| chrome_eval(&app, "window.__ctSpoke ?? ''") != "\"\"");
                let spoke = chrome_eval(&app, "window.__ctSpoke ?? ''");
                if let Ok(id) = saved {
                    let _ = ct_core::api::scripts::delete(id);
                }
                // A WebKitGTK built without speech has no speechSynthesis: read aloud stays
                // hidden there (the `readaloud` mode), so there is nothing to hear. Windows
                // without a sound device (the test VMs) has voices but cannot speak: reading
                // then pauses (readaloud.ts).
                let mute = cfg!(windows) && spoke == "\"error synthesis-failed\"";
                let speaks = speech == "false" || (voiced && (spoke == "\"end\"" || mute));
                let pass = saved.is_ok()
                    && ran
                    && hidden
                    && kept
                    && has
                    && redirected
                    && private
                    && listed
                    && speaks;
                report(json!({
                    "check": "myscripts", "pass": pass, "ran": ran, "hidden": hidden, "kept": kept,
                    "has": has, "redirected": redirected,
                    "private": private, "listed": listed, "speech": speech, "voiced": voiced,
                    "voices": voices, "spoke": spoke,
                }));
                pass
            }
            "readaloud" => {
                // Five features (Task 9): the reader shows read aloud and its speed; the button
                // speaks; leaving the reader hides both and stops the speech.
                reset(&app);
                let id = open(&app, format!("{base}/article.html"));
                let tab = |app: &AppHandle| snapshot(app).tabs.into_iter().find(|t| t.id == id);
                let readable = poll(|| tab(&app).is_some_and(|t| t.readerable));
                let _ = on_main(&app, move |a| a.state::<Tabs>().toggle_reader(a, id));
                let reading = poll(|| tab(&app).is_some_and(|t| t.reader));
                let speed = "document.querySelector('ct-toolbar .omni-icon.speed')";
                // Without speechSynthesis (a WebKitGTK built without speech) read aloud and its
                // speed never show; the reader works all the same.
                if chrome_eval(&app, "'speechSynthesis' in window") == "false" {
                    std::thread::sleep(Duration::from_secs(1));
                    let shown = chrome_eval(&app, format!("{speed}?.hidden === false")) == "true";
                    let _ = on_main(&app, move |a| a.state::<Tabs>().toggle_reader(a, id));
                    let left = poll(|| tab(&app).is_some_and(|t| !t.reader));
                    let pass = readable && reading && !shown && left;
                    report(json!({
                        "check": "readaloud", "pass": pass, "readable": readable,
                        "reading": reading, "speech": false, "shown": shown, "left": left,
                    }));
                    pass
                } else {
                    let shown =
                        poll(|| chrome_eval(&app, format!("{speed}?.hidden === false")) == "true");
                    let label = chrome_eval(&app, format!("{speed}?.textContent ?? ''"));
                    // Silent: the e2e runs hidden, so its speech must not be heard.
                    chrome_eval(
                        &app,
                        "window.SpeechSynthesisUtterance = class extends SpeechSynthesisUtterance { constructor(t) { super(t); this.volume = 0 } }; 1",
                    );
                    chrome_eval(
                        &app,
                        format!("{speed}.click(); {speed}.previousElementSibling.click(); 1"),
                    );
                    let speaking = poll(|| chrome_eval(&app, "speechSynthesis.speaking") == "true");
                    let faster = chrome_eval(&app, format!("{speed}?.textContent ?? ''"));
                    let _ = on_main(&app, move |a| a.state::<Tabs>().toggle_reader(a, id));
                    let left = poll(|| tab(&app).is_some_and(|t| !t.reader));
                    let hidden =
                        poll(|| chrome_eval(&app, format!("{speed}?.hidden === true")) == "true");
                    let stopped = poll(|| chrome_eval(&app, "speechSynthesis.speaking") == "false");
                    let pass =
                        readable && reading && shown && speaking && left && hidden && stopped;
                    report(json!({
                        "check": "readaloud", "pass": pass, "readable": readable, "reading": reading,
                        "shown": shown, "label": label, "faster": faster, "speaking": speaking,
                        "left": left, "hidden": hidden, "stopped": stopped,
                    }));
                    pass
                }
            }
            "frames" => {
                // Review Focus: frames from srcdoc and blob: load (only the main frame is held to the web).
                reset(&app);
                open(&app, format!("{base}/frames.html"));
                std::thread::sleep(Duration::from_secs(3));
                let (srcdoc, blob) = (seen(&log, "/frame?srcdoc=1"), seen(&log, "/frame?blob=1"));
                let pass = srcdoc > 0 && blob > 0;
                report(json!({"check": "frames", "pass": pass, "srcdoc": srcdoc, "blob": blob}));
                pass
            }
            "shield" => {
                // The page's blocked requests count for its tab (docs/09 §3.8, an estimate as on iOS).
                reset(&app);
                let id = open(&app, format!("{base}/page.html"));
                std::thread::sleep(Duration::from_secs(3));
                let blocked = snapshot(&app)
                    .tabs
                    .iter()
                    .find(|t| t.id == id)
                    .map_or(0, |t| t.blocked);
                let badge = chrome_eval(
                    &app,
                    "document.querySelector('ct-toolbar .shield-button .badge:not([hidden])')?.textContent ?? ''",
                );
                // Ad block test pages ask with `no-cors`, where any answer counts as "not blocked": a
                // blocked request must fail. It is asked long after the load, and still counts.
                tab_eval(
                    &app,
                    id,
                    "(() => { const ask = (u) => fetch(u, { mode: 'no-cors' }).then(() => 'answered', () => 'failed'); \
                     ask('/ads728x90.png?late').then(async (ad) => { document.title = ad + ' ' + await ask('/ok.png?late') }); return 1 })()",
                );
                let title = || {
                    snapshot(&app)
                        .tabs
                        .iter()
                        .find(|t| t.id == id)
                        .map(|t| (t.title.clone(), t.blocked))
                        .unwrap_or_default()
                };
                let late = poll(|| title() == ("failed answered".into(), blocked + 1));
                let never_asked = seen(&log, "/ads728x90.png?late") == 0;
                // A rule with a replacement (`$redirect`, as the lists have for the common ad
                // scripts): the page gets that one, also when it asks with `crossorigin`, and the
                // site is not asked. WebKit's rules have no replacements.
                let swapped = !cfg!(windows)
                    || {
                        let from = base.replace("127.0.0.1", "localhost");
                        tab_eval(
                            &app,
                            id,
                            format!(
                                "(() => {{ const s = document.createElement('script'); s.crossOrigin = 'anonymous'; s.src = '{from}/e2e-swap.js'; \
                             s.onload = () => {{ document.title = 'loaded ' + (window.ctReal ?? 'replaced') }}; \
                             s.onerror = () => {{ document.title = 'failed' }}; document.head.append(s); return 1 }})()"
                            ),
                        );
                        poll(|| title() == ("loaded replaced".into(), blocked + 2))
                            && seen(&log, "/e2e-swap.js") == 0
                    };
                let pass = blocked >= 1
                    && badge == format!("\"{blocked}\"")
                    && late
                    && never_asked
                    && swapped;
                report(
                    json!({"check": "shield", "pass": pass, "blocked": blocked, "badge": badge,
                    "late": late, "never_asked": never_asked, "swapped": swapped, "after": title()}),
                );
                pass
            }
            "blocked" => {
                // docs/09 §3.7: a $document rule shows the blocked page in the chrome; Go back and
                // Open anyway; Review Focus 4: the blocked page stays with its tab.
                reset(&app);
                let id = open(&app, format!("{base}/page.html"));
                std::thread::sleep(Duration::from_secs(2));
                let blocked_url = format!("{base}/e2e-blocked.html");
                let go = |app: &AppHandle| {
                    let typed = blocked_url.clone();
                    on_main(app, move |a| a.state::<Tabs>().navigate(a, id, &typed))
                        .expect("navigate");
                    std::thread::sleep(Duration::from_secs(2));
                };
                let tab = |app: &AppHandle| {
                    snapshot(app)
                        .tabs
                        .into_iter()
                        .find(|t| t.id == id)
                        .expect("tab")
                };
                let height = |app: &AppHandle| {
                    chrome_eval(app, "innerHeight")
                        .parse::<f64>()
                        .unwrap_or_default()
                };
                go(&app);
                let shown = tab(&app).problem.is_some_and(|p| {
                    p.kind == crate::problem::Kind::Blocked && p.url == blocked_url
                });
                let never_loaded = seen(&log, "/e2e-blocked.html") == 0;
                let h_blocked = height(&app);
                let full = h_blocked > 88.0;
                let text = chrome_eval(
                    &app,
                    "(() => { const b = document.querySelector('ct-problem'); return b && !b.hidden ? b.textContent : ''; })()",
                );
                let titled = text.contains("This page is blocked by your filters");
                let other = open(&app, format!("{base}/page.html"));
                std::thread::sleep(Duration::from_secs(1));
                let h_other = height(&app);
                let other_slim = h_other == 88.0;
                on_main(&app, move |a| a.state::<Tabs>().activate(a, id));
                std::thread::sleep(Duration::from_millis(500));
                let back_full = height(&app) > 88.0;
                on_main(&app, move |a| {
                    a.state::<Tabs>().problem_action(a, id, "back")
                })
                .expect("go back");
                std::thread::sleep(Duration::from_millis(500));
                let t = tab(&app);
                let went_back = t.problem.is_none() && t.url.ends_with("/page.html");
                // A tab made for a blocked address shows the page too, and never asks the site
                // either; Go back leaves it blank.
                let typed = format!("{blocked_url}?new");
                let made = open(&app, typed.clone());
                let made_tab = |app: &AppHandle| {
                    snapshot(app)
                        .tabs
                        .into_iter()
                        .find(|t| t.id == made)
                        .expect("new tab")
                };
                let refused = |app: &AppHandle| {
                    made_tab(app)
                        .problem
                        .is_some_and(|p| p.kind == crate::problem::Kind::Blocked && p.url == typed)
                };
                let made_shown = poll(|| refused(&app));
                std::thread::sleep(Duration::from_secs(1));
                let made_stays = refused(&app) && seen(&log, "/e2e-blocked.html?new") == 0;
                on_main(&app, move |a| {
                    a.state::<Tabs>().problem_action(a, made, "back")
                })
                .expect("go back in the new tab");
                std::thread::sleep(Duration::from_millis(500));
                let left = made_tab(&app);
                let made_back = left.problem.is_none() && left.url == "about:blank";
                let new_tab = made_shown && made_stays && made_back;
                go(&app);
                on_main(&app, move |a| {
                    a.state::<Tabs>().problem_action(a, id, "open_anyway")
                })
                .expect("open anyway");
                std::thread::sleep(Duration::from_secs(2));
                let opened = seen(&log, "/e2e-blocked.html") > 0 && tab(&app).problem.is_none();
                let pass = shown
                    && never_loaded
                    && full
                    && titled
                    && other_slim
                    && back_full
                    && went_back
                    && new_tab
                    && opened;
                report(
                    json!({"check": "blocked", "pass": pass, "shown": shown, "never_loaded": never_loaded,
                    "new_tab": [made_shown, made_stays, made_back], "new_tab_url": left.url,
                    "full": full, "titled": titled, "other_slim": other_slim, "back_full": back_full,
                    "went_back": went_back, "opened": opened, "other": other, "heights": [h_blocked, h_other]}),
                );
                pass
            }
            "geometry" => {
                // The chrome and a page get the size the app gave them, none of it under the title
                // bar (week 32: Tauri's default full-size content view hid the chrome's top 32 px).
                reset(&app);
                let id = open(&app, format!("{base}/page.html"));
                std::thread::sleep(Duration::from_secs(2));
                let n = first(&app);
                let native = on_main(&app, move |a| {
                    let w = a.get_window(&window::label(n)).expect("window");
                    let scale = w.scale_factor().unwrap_or(1.0);
                    let c = a.get_webview(&window::chrome(n)).expect("chrome");
                    let p = a.get_webview(&format!("tab-{id}")).expect("tab");
                    #[cfg(target_os = "macos")]
                    let (mask, transparent) = {
                        let ns =
                            w.ns_window().expect("ns window") as *mut objc2::runtime::AnyObject;
                        let mask: usize = unsafe { objc2::msg_send![ns, styleMask] };
                        let transparent: bool =
                            unsafe { objc2::msg_send![ns, titlebarAppearsTransparent] };
                        (mask, transparent)
                    };
                    #[cfg(not(target_os = "macos"))]
                    let (mask, transparent) = (0usize, false);
                    json!({
                        "style_mask": mask,
                        "full_size_content": mask & (1 << 15) != 0,
                        "titlebar_transparent": transparent,
                        "scale": scale,
                        "window_inner": w.inner_size().ok().map(|s| s.to_logical::<f64>(scale)).map(|s| [s.width, s.height]),
                        "window_outer": w.outer_size().ok().map(|s| s.to_logical::<f64>(scale)).map(|s| [s.width, s.height]),
                        "chrome_pos": c.position().ok().map(|s| s.to_logical::<f64>(scale)).map(|s| [s.x, s.y]),
                        "chrome_size": c.size().ok().map(|s| s.to_logical::<f64>(scale)).map(|s| [s.width, s.height]),
                        "page_pos": p.position().ok().map(|s| s.to_logical::<f64>(scale)).map(|s| [s.x, s.y]),
                        "page_size": p.size().ok().map(|s| s.to_logical::<f64>(scale)).map(|s| [s.width, s.height]),
                    })
                });
                let chrome = chrome_eval(
                    &app,
                    "JSON.stringify([innerWidth, innerHeight, document.documentElement.clientHeight, visualViewport.height, visualViewport.offsetTop])",
                );
                let page = tab_eval(&app, id, "JSON.stringify([innerWidth, innerHeight])");
                // The window's own size: a screen under 1,280 × 800 (a 1,024 × 768 test VM) holds the
                // window smaller. The chrome still takes its width and 88 px, the page the rest.
                let [w, h] =
                    [0, 1].map(|i| native["window_inner"][i].as_f64().unwrap_or(0.0).round());
                let pass = w > 0.0
                    && chrome.starts_with(&format!("\"[{w},88,"))
                    && page == format!("\"[{w},{}]\"", h - 88.0);
                report(
                    json!({"check": "geometry", "pass": pass, "native": native, "chrome_js": chrome, "page_js": page}),
                );
                pass
            }
            "site" => {
                // docs/09 §3.7 per-site switch; Review Focus 3: a link inside a switched-off site
                // loads once (the lists change only when the answer changes).
                reset(&app);
                let id = open(&app, format!("{base}/page.html"));
                std::thread::sleep(Duration::from_secs(2));
                let ads = |log: &fixture::Log| seen(log, "/ads728x90.png");
                let before = ads(&log);
                let set = |app: &AppHandle, on: bool| {
                    on_main(app, move |a| a.state::<Tabs>().set_site(a, id, on)).expect("set site");
                    std::thread::sleep(Duration::from_secs(3));
                };
                set(&app, false);
                let off_loads = ads(&log) > before;
                let switched = snapshot(&app)
                    .tabs
                    .iter()
                    .any(|t| t.id == id && !t.site_enabled);
                let typed = format!("127.0.0.1:{port}/page.html?2");
                on_main(&app, move |a| a.state::<Tabs>().navigate(a, id, &typed))
                    .expect("navigate");
                std::thread::sleep(Duration::from_secs(2));
                let once = seen(&log, "/page.html?2");
                let after_link = ads(&log);
                set(&app, true);
                let on_blocks = ads(&log) == after_link;
                let enabled = snapshot(&app)
                    .tabs
                    .iter()
                    .any(|t| t.id == id && t.site_enabled);
                let pass =
                    before == 0 && off_loads && switched && once == 1 && on_blocks && enabled;
                report(
                    json!({"check": "site", "pass": pass, "before": before, "off_loads": off_loads,
                    "switched": switched, "once": once, "on_blocks": on_blocks, "enabled": enabled}),
                );
                pass
            }
            "popup" => {
                // docs/09 §3.7 pop-up ads; other pop-ups open as tabs next to their opener;
                // Review Focus 5: a pop-up from an incognito tab stays incognito.
                reset(&app);
                let opener = open(&app, format!("{base}/popup.html"));
                std::thread::sleep(Duration::from_secs(2));
                let count = |app: &AppHandle| snapshot(app).tabs.len();
                let before = count(&app);
                tab_eval(&app, opener, "document.getElementById('ad').click(); 1");
                std::thread::sleep(Duration::from_millis(1500));
                let s = snapshot(&app);
                let kept = s.tabs.len() == before;
                let counted = s.tabs.iter().any(|t| t.id == opener && t.blocked >= 1);
                let note = chrome_eval(
                    &app,
                    "document.querySelector('ct-toolbar .message').textContent",
                );
                let noted = note.contains("Pop-up ad blocked");
                let never = seen(&log, "/e2e-blocked.html?popup") == 0;
                tab_eval(&app, opener, "document.getElementById('ok').click(); 1");
                std::thread::sleep(Duration::from_secs(2));
                let s = snapshot(&app);
                let at = s.tabs.iter().position(|t| t.id == opener).unwrap_or(0);
                let next = s.tabs.get(at + 1).cloned();
                let opened = s.tabs.len() == before + 1
                    && next
                        .as_ref()
                        .is_some_and(|t| t.url.ends_with("/page.html") && !t.incognito)
                    && s.active == next.as_ref().map(|t| t.id);
                let private = on_main(&app, {
                    let url = format!("{base}/popup.html");
                    move |a| {
                        let w = a.state::<Tabs>().windows()[0];
                        a.state::<Tabs>().open(a, w, &url, true)
                    }
                })
                .expect("incognito tab");
                std::thread::sleep(Duration::from_secs(2));
                tab_eval(&app, private, "document.getElementById('ok').click(); 1");
                std::thread::sleep(Duration::from_secs(2));
                let s = snapshot(&app);
                let at = s.tabs.iter().position(|t| t.id == private).unwrap_or(0);
                let stays = s
                    .tabs
                    .get(at + 1)
                    .is_some_and(|t| t.incognito && t.url.ends_with("/page.html"));
                let pass = kept && counted && noted && never && opened && stays;
                report(
                    json!({"check": "popup", "pass": pass, "kept": kept, "counted": counted, "note": note,
                    "never": never, "opened": opened, "stays": stays}),
                );
                pass
            }
            "profiles" => profiles::run(&app, &base, &log),
            "profiles-left" => profiles::left(&app, &base),
            "shots" => shots::run(&app),
            "pageshot" => page_shot::run(&app, &base),
            "pageshot-stop" => page_shot::stop(&app, &base),
            other => features::run(&app, other, &base, &log)
                .or_else(|| page::run(&app, other, &base, &log))
                .unwrap_or_else(|| {
                    report(json!({"check": other, "pass": false, "error": "unknown mode"}));
                    false
                }),
        };
        app.exit(if pass { 0 } else { 1 });
    });
}
