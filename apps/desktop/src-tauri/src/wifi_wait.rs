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
struct Waiting {
    id: i64,
    url: String,
    tab: u32,
    /// The profile it was asked for in, which keeps its row.
    profile: String,
}

static QUEUE: Mutex<Vec<Waiting>> = Mutex::new(Vec::new());
/// Addresses the gate started again itself: let through once.
static PASSED: Mutex<Vec<String>> = Mutex::new(Vec::new());
/// A thread is looking at the network for the queue.
static CHECKING: AtomicBool = AtomicBool::new(false);
/// How often the queue looks, in ms.
static EVERY_MS: AtomicU64 = AtomicU64::new(30_000);

/// e2e: looks at the network every `ms` instead of 30 s.
#[cfg(feature = "e2e")]
pub fn check_every(ms: u64) {
    EVERY_MS.store(ms, Ordering::SeqCst);
}

/// The `Requested` handler asks first. True: the gate holds this download (refuse it now): it
/// starts again by itself once its size shows it may, or once the network is not expensive.
pub fn holds(app: &AppHandle, tab: u32, incognito: bool, url: &str) -> bool {
    {
        let mut passed = PASSED.lock().unwrap();
        if let Some(i) = passed.iter().position(|u| u == url) {
            passed.remove(i);
            return false;
        }
    }
    let mb = ct_core::api::settings::get_settings().map_or(0, |s| s.download_wifi_only_mb);
    let web = url.starts_with("https://") || url.starts_with("http://");
    if mb == 0 || !web || !crate::network_cost::expensive() {
        return false;
    }
    let (app, url, profile) = (app.clone(), url.to_string(), crate::profiles::active_id());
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
    true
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

/// Every `EVERY_MS` while something waits: once the network is not expensive, all of it starts.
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
        if crate::network_cost::expensive() {
            continue;
        }
        let ready = std::mem::take(&mut *QUEUE.lock().unwrap());
        for w in ready {
            start(&app, w);
        }
    }
}

/// Starts the download again in the tab it came from, as the person's click did: the page clicks a
/// link to it, so the page's address and cookies go with it and an `<a download>` saves rather than
/// shows. A tab the tab limit dropped gets its page back first. Never another tab: when the tab is
/// gone the file fails. A waiting row (`id` > 0) gives way to the row the download makes.
fn start(app: &AppHandle, w: Waiting) {
    let app = app.clone();
    std::thread::spawn(move || {
        let tab = w.tab;
        let page = crate::main_thread::on_main(&app, move |a| {
            let tabs = a.state::<Tabs>();
            tabs.tab(tab).map(|_| tabs.page(a, tab))
        });
        let Ok(Some(Ok((webview, made)))) = page else {
            if w.id > 0 {
                let _ = core::update_download_status(
                    w.id,
                    DownloadStatus::Failed,
                    None,
                    None,
                    Some(w.profile),
                );
            }
            return;
        };
        if made {
            wait_loaded(&app, tab);
        }
        if w.id > 0 {
            let _ = core::delete_download(w.id);
        }
        PASSED.lock().unwrap().push(w.url.clone());
        let link = serde_json::to_string(&w.url).unwrap_or_default();
        let _ = webview.eval(format!(
            "(() => {{ const l = document.createElement('a'); l.href = {link}; l.download = ''; l.rel = 'noopener'; (document.body || document.documentElement).append(l); l.click(); l.remove(); }})()"
        ));
    });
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
    use super::waits;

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
