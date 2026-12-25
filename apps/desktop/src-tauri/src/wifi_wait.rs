//! Large files wait for Wi-Fi (P4 Task 17; Android `download_wifi_only_mb`): on a network the system
//! marks expensive (network_cost.rs), a download whose size is known and at least the setting's MB
//! waits, Paused in Downloads, until the network is not; then it starts again from its tab. A file
//! of unknown size starts at once. The size comes from a HEAD request without the tab's cookies, so
//! a file behind a sign-in has none and starts at once too.
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use ct_core::api::downloads as core;
use ct_core::domain::model::DownloadStatus;
use tauri::{AppHandle, Manager};

use crate::tabs::Tabs;

/// Whether a file of `size` bytes waits: the setting is on, the network is expensive and the size
/// is known and at least `threshold_mb`.
pub fn waits(size: Option<u64>, threshold_mb: u32, expensive: bool) -> bool {
    threshold_mb > 0 && expensive && size.is_some_and(|s| s >= u64::from(threshold_mb) * 1_048_576)
}

/// A download waiting for the network: its row in Downloads (`id`, Paused) and where it came from.
#[derive(Clone)]
struct Waiting {
    id: i64,
    url: String,
    tab: u32,
    /// The profile it was asked for in, which keeps its row.
    profile: String,
}

static QUEUE: Mutex<Vec<Waiting>> = Mutex::new(Vec::new());
/// Downloads the gate started again itself, let through once: address, profile and the row that
/// waited (0 without one).
static PASSED: Mutex<Vec<(String, String, i64)>> = Mutex::new(Vec::new());
/// A thread is looking at the network for the queue.
static CHECKING: AtomicBool = AtomicBool::new(false);
/// How often the queue looks, in ms.
static EVERY_MS: AtomicU64 = AtomicU64::new(30_000);

/// e2e: looks at the network every `ms` instead of 30 s.
#[cfg(feature = "e2e")]
pub fn check_every(ms: u64) {
    EVERY_MS.store(ms, Ordering::SeqCst);
}

/// What the gate says of a download.
pub enum Gate {
    /// Refuse it now: it starts again by itself once its size shows it may, or once the network is
    /// not expensive.
    Held,
    /// Let it run, in the row that waited for it if there is one.
    Go(Option<i64>),
}

/// The `Requested` handler asks first.
pub fn gate(app: &AppHandle, tab: u32, incognito: bool, url: &str) -> Gate {
    let profile = crate::tabs::profile_of(tab);
    if let Some(row) = passed(url, &profile) {
        // The file came: nothing more to allow in its tab.
        starting_in(tab);
        return Gate::Go((row > 0).then_some(row));
    }
    let mb = ct_core::api::settings::get_settings().map_or(0, |s| s.download_wifi_only_mb);
    let web = url.starts_with("https://") || url.starts_with("http://");
    if mb == 0 || !web || !crate::network_cost::expensive() {
        return Gate::Go(None);
    }
    let (app, url) = (app.clone(), url.to_string());
    std::thread::spawn(move || {
        let size = crate::fetch::head(&url)
            .ok()
            .filter(|r| (200..300).contains(&r.status))
            .and_then(|r| r.content_length);
        if waits(size, mb, crate::network_cost::expensive()) {
            hold(&app, tab, incognito, url, size, profile);
        } else {
            start(
                &app,
                Waiting {
                    id: 0,
                    url,
                    tab,
                    profile,
                },
            );
        }
    });
    Gate::Held
}

/// Takes the pass of `url` in `profile`, with the row that waited.
fn passed(url: &str, profile: &str) -> Option<i64> {
    let mut passed = PASSED.lock().unwrap();
    let i = passed
        .iter()
        .position(|(u, p, _)| u == url && p == profile)?;
    Some(passed.remove(i).2)
}

/// Puts the download in Downloads as Paused, waiting for the network.
fn hold(
    app: &AppHandle,
    tab: u32,
    incognito: bool,
    url: String,
    size: Option<u64>,
    profile: String,
) {
    let name = core::suggest_file_name(url.clone(), None, None);
    let Ok(row) = core::create_download(
        url.clone(),
        name.clone(),
        None,
        None,
        incognito,
        Some(profile.clone()),
    ) else {
        return;
    };
    let total = size.and_then(|s| i64::try_from(s).ok());
    let _ = core::update_download_status(
        row.id,
        DownloadStatus::Paused,
        total,
        None,
        Some(profile.clone()),
    );
    crate::downloads::note(app, &profile, tab, row.id, "waiting", &name);
    QUEUE.lock().unwrap().push(Waiting {
        id: row.id,
        url,
        tab,
        profile,
    });
    if !CHECKING.swap(true, Ordering::SeqCst) {
        let app = app.clone();
        std::thread::spawn(move || check(app));
    }
}

/// Every `EVERY_MS` while something waits: once the network is not expensive and a window is open,
/// all of it starts.
fn check(app: AppHandle) {
    loop {
        std::thread::sleep(Duration::from_millis(EVERY_MS.load(Ordering::SeqCst)));
        if QUEUE.lock().unwrap().is_empty() {
            CHECKING.store(false, Ordering::SeqCst);
            // Something queued meanwhile keeps the look going.
            if QUEUE.lock().unwrap().is_empty() || CHECKING.swap(true, Ordering::SeqCst) {
                return;
            }
        }
        if crate::network_cost::expensive() || app.state::<Tabs>().windows().is_empty() {
            continue;
        }
        let ready = std::mem::take(&mut *QUEUE.lock().unwrap());
        for w in ready {
            start(&app, w);
        }
    }
}

/// Where a waiting download starts again.
enum Place {
    /// Its tab, whose page was made again (and still loads) when true.
    Tab(bool),
    /// Its profile was left: started in a hidden page on that profile's data.
    Left,
    Gone,
}

/// Starts the download again in the tab it came from, as the person's click did: the page clicks a
/// link to it, so the page's address and cookies go with it and an `<a download>` saves rather than
/// shows. A tab the tab limit dropped gets its page back first. Never another tab: when the tab was
/// closed the file fails. A tab that went with its profile, though, left the file waiting there: it
/// is fetched with that profile's cookies, whichever profile is open now.
fn start(app: &AppHandle, w: Waiting) {
    let app = app.clone();
    std::thread::spawn(move || {
        loop {
            let again = w.clone();
            match crate::main_thread::on_main(&app, move |a| place(a, &again)) {
                Ok(Place::Tab(made)) => {
                    if made {
                        wait_loaded(&app, w.tab);
                    }
                    // The tab can close, or go with its profile, while its page loads.
                    if press(&app, &w) {
                        break;
                    }
                }
                Ok(Place::Left) => break,
                _ => return failed(&w),
            }
        }
        // The engine asks `gate` when the site answers. It may never.
        for _ in 0..60 {
            std::thread::sleep(Duration::from_secs(1));
            let here = |(u, p, _): &(String, String, i64)| *u == w.url && *p == w.profile;
            if !PASSED.lock().unwrap().iter().any(here) {
                return;
            }
        }
        if gave_up(&w) {
            failed(&w);
            crate::tabs::download_ended(w.tab);
        }
    });
}

/// Finds the page to start `w` in; one that was left starts it here.
fn place(app: &AppHandle, w: &Waiting) -> Place {
    let tabs = app.state::<Tabs>();
    if tabs.tab(w.tab).is_some() {
        let page = tabs.page(app, w.tab);
        return page.map_or(Place::Gone, |(_, made)| Place::Tab(made));
    }
    let Some(webview) = tabs.left_page(app, w.tab) else {
        return Place::Gone;
    };
    pass(w);
    if let Err(e) = app
        .state::<crate::Shell>()
        .engine
        .download(&webview, &w.url)
    {
        eprintln!("waiting download: {e}");
    }
    Place::Left
}

/// Tabs whose page `press` made click a file that waited. WebView2 counts that click as the
/// site's next download without its person, and asks whether the site may download several files:
/// this one the person asked for already.
static STARTING: Mutex<Vec<u32>> = Mutex::new(Vec::new());

/// Whether tab `tab`'s page is starting a file that waited; true once for each start.
pub fn starting_in(tab: u32) -> bool {
    let mut starting = STARTING.lock().unwrap();
    let at = starting.iter().position(|t| *t == tab);
    at.map(|i| starting.remove(i)).is_some()
}

/// `w` may start: the engine's next question about it is answered with yes.
fn pass(w: &Waiting) {
    let pass = (w.url.clone(), w.profile.clone(), w.id);
    PASSED.lock().unwrap().push(pass);
}

/// The site never answered `w`'s start: its pass goes (true when it was still there), and so does
/// the mark of its tab's click, or the page's next file without its person would be taken for it.
fn gave_up(w: &Waiting) -> bool {
    let gone = passed(&w.url, &w.profile).is_some();
    if gone {
        starting_in(w.tab);
    }
    gone
}

/// The page of `w`'s tab clicks a link to the file; false when the tab is not there any more.
fn press(app: &AppHandle, w: &Waiting) -> bool {
    let link = serde_json::to_string(&w.url).unwrap_or_default();
    let js = format!(
        "(() => {{ const l = document.createElement('a'); l.href = {link}; l.download = ''; l.rel = 'noopener'; (document.body || document.documentElement).append(l); l.click(); l.remove(); }})()"
    );
    let w = w.clone();
    crate::main_thread::on_main(app, move |a| {
        let tabs = a.state::<Tabs>();
        let Some(Ok((webview, _))) = tabs.tab(w.tab).map(|_| tabs.page(a, w.tab)) else {
            return false;
        };
        pass(&w);
        if cfg!(windows) {
            STARTING.lock().unwrap().push(w.tab);
        }
        let _ = crate::engine::run(&webview, js);
        true
    })
    .unwrap_or(false)
}

/// The row of `w` says it failed.
fn failed(w: &Waiting) {
    if w.id > 0 {
        let of = Some(w.profile.clone());
        let _ = core::update_download_status(w.id, DownloadStatus::Failed, None, None, of);
    }
}

/// Waits, up to 30 s, for tab `id`'s page made again to finish loading.
fn wait_loaded(app: &AppHandle, id: u32) {
    let tabs = app.state::<Tabs>();
    let began = std::time::Instant::now();
    let mut started = false;
    while began.elapsed() < Duration::from_secs(30) {
        if tabs.tab(id).is_some_and(|t| t.loading) {
            started = true;
        } else if started || began.elapsed() > Duration::from_secs(3) {
            return;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Downloads › Cancel on a waiting file: it never starts.
pub fn cancel(id: i64) -> Result<(), String> {
    forget(id);
    core::update_download_status(id, DownloadStatus::Cancelled, None, None, None)
        .map_err(|e| format!("{e:?}"))
}

/// Profile `id` is being deleted: nothing of it waits any more.
pub fn profile_gone(id: &str) {
    QUEUE.lock().unwrap().retain(|w| w.profile != id);
}

/// A waiting file left the list (Remove from list): it never starts.
pub fn forget(id: i64) {
    // Ids repeat between profiles; the list the person sees is the active one's.
    let active = crate::profiles::active_id();
    QUEUE
        .lock()
        .unwrap()
        .retain(|w| w.id != id || w.profile != active);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_start_the_site_never_answered_leaves_no_mark() {
        let w = Waiting {
            id: 7,
            url: "https://a.example/never".into(),
            tab: 4242,
            profile: "p".into(),
        };
        pass(&w);
        STARTING.lock().unwrap().push(w.tab);
        assert!(gave_up(&w));
        // The page's next file without its person is not taken for this one.
        assert!(!starting_in(w.tab));
        assert!(!gave_up(&w));
    }

    #[test]
    fn only_big_known_files_on_expensive_networks_wait() {
        let mb = 1_048_576;
        assert!(waits(Some(30 * mb), 20, true));
        assert!(!waits(Some(10 * mb), 20, true));
        assert!(!waits(None, 20, true));
        assert!(!waits(Some(30 * mb), 20, false));
        assert!(!waits(Some(30 * mb), 0, true));
    }
}
