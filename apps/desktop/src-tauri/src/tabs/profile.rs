//! A profile switch (docs/superpowers/specs/2026-12-19-profiles-design.md): the whole app, every
//! window, goes from one profile to another. The old profile's windows and tabs are saved, every
//! page webview goes, one window stays, and the new profile's tabs open in it. That runs in one
//! piece on the main thread, so nothing of the old profile is left to write into the new one; the
//! new profile's other windows follow one by one, so the one in use answers at once.
use std::collections::{HashMap, VecDeque};
use std::sync::LazyLock;

use super::*;

/// Tabs that are gone while their downloads are still on their way (closed, or of a profile that
/// was left), with their profile. WebKit goes on without the webview that started a download, but
/// nobody hears how it ends, so the webview stays, hidden, until then. Main thread.
static RESTING: LazyLock<Mutex<HashMap<u32, String>>> = LazyLock::new(Mutex::default);

/// Every normal tab that went with its profile in this run, with that profile: what comes from one
/// later (a file that waited for Wi-Fi, an engine's late word) is never the active profile's.
static WENT: LazyLock<Mutex<HashMap<u32, String>>> = LazyLock::new(Mutex::default);

/// The new profile's windows still to open (`open_next_window`).
static WAITING: Mutex<VecDeque<session::RestoreWindow>> = Mutex::new(VecDeque::new());

pub fn windows_waiting() -> bool {
    !WAITING.lock().unwrap().is_empty()
}

/// How long the last switch held the main thread, in ms (e2e profiles).
#[cfg(feature = "e2e")]
pub static SWITCH_HELD: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Its parts, in ms: the old session saved, the core in the new profile, the old tabs gone, the new
/// session read, its first window back, the rest (e2e profiles).
#[cfg(feature = "e2e")]
pub static SWITCH_PARTS: Mutex<Vec<u64>> = Mutex::new(Vec::new());

impl Tabs {
    /// Whether an incognito tab is open in any window (a switch closes them).
    pub fn incognito_open(&self) -> bool {
        let list = self.list.lock().unwrap();
        list.windows()
            .into_iter()
            .any(|w| list.list(w).iter().any(|t| t.incognito))
    }

    /// Open tabs the session keeps, in every window: the active profile's count in the menu.
    pub fn kept_count(&self) -> u32 {
        let list = self.list.lock().unwrap();
        let kept = |w| list.list(w).iter().filter(|t| session::kept(t)).count();
        list.windows().into_iter().map(kept).sum::<usize>() as u32
    }

    /// Opens profile `id`. When the old session cannot be saved, or the core cannot open the new
    /// profile, nothing has changed yet and everything stays as it was.
    pub fn switch_profile(&self, app: &AppHandle, id: &str) -> Result<(), String> {
        let old = crate::profiles::active_id();
        if old == id {
            return Ok(());
        }
        #[cfg(feature = "e2e")]
        let mut laps = vec![std::time::Instant::now()];
        self.save(app)?;
        #[cfg(feature = "e2e")]
        laps.push(std::time::Instant::now());
        crate::profiles::activate(id)?;
        #[cfg(feature = "e2e")]
        laps.push(std::time::Instant::now());

        let keep = self.focused();
        self.take_down(app, &old, keep);
        #[cfg(feature = "e2e")]
        laps.push(std::time::Instant::now());
        // Tabs left in this run always come back; a profile opened for the first time follows
        // Reopen tabs on start, as the app's start does.
        let reopen = !crate::profiles::opening(id)
            || ct_core::api::settings::get_settings().is_ok_and(|s| s.restore_tabs);
        match ct_core::api::settings::load_session() {
            Ok(saved) => self.load_closed(&saved),
            Err(e) => eprintln!("profile {id}, recent tabs: {e:?}"),
        }
        let mut windows = match self.saved_windows() {
            Ok(saved) if reopen => VecDeque::from(saved),
            Ok(_) => VecDeque::new(),
            Err(e) => {
                eprintln!("profile {id}, tabs: {e}");
                // What is stored stays until a window holds a tab worth keeping.
                self.freeze();
                VecDeque::new()
            }
        };
        #[cfg(feature = "e2e")]
        laps.push(std::time::Instant::now());
        if let Some(first) = windows.pop_front()
            && let Err(e) = self.restore_window(app, first, true, false)
        {
            eprintln!("profile {id}, tabs: {e}");
        }
        #[cfg(feature = "e2e")]
        laps.push(std::time::Instant::now());
        *WAITING.lock().unwrap() = windows;
        if let Some(n) = keep
            && self.list.lock().unwrap().list(n).is_empty()
            && let Err(e) = self.open(app, n, "", false)
        {
            eprintln!("profile {id}, new tab: {e}");
        }
        crate::profiles::changed(app);
        crate::commands::bookmarks_changed(app);
        self.closed_changed(app);
        #[cfg(feature = "e2e")]
        {
            laps.push(std::time::Instant::now());
            *SWITCH_PARTS.lock().unwrap() = laps
                .windows(2)
                .map(|w| (w[1] - w[0]).as_millis() as u64)
                .collect();
            SWITCH_HELD.store(laps[0].elapsed().as_millis() as u64, Ordering::Relaxed);
        }
        Ok(())
    }

    /// Opens the next of the new profile's other windows, behind the one in use; false when there
    /// is none. Each is a turn of the main thread of its own (`profiles::switch`): a window takes
    /// about as long as everything else in a switch.
    pub fn open_next_window(&self, app: &AppHandle) -> bool {
        let Some(plan) = WAITING.lock().unwrap().pop_front() else {
            return false;
        };
        let keep = self.focused();
        if let Err(e) = self.restore_window(app, plan, false, false) {
            eprintln!("profile window: {e}");
        }
        // The new window took the focus. It goes back to the one in use, also under e2e where the
        // windows show (Windows, Linux): the system's focus would move the next tabs there.
        if let Some(n) = keep {
            self.set_focused(n);
            if !window::hide_windows()
                && let Some(w) = app.get_window(&window::label(n))
            {
                let _ = w.set_focus();
            }
        }
        true
    }

    /// Every tab of profile `old` goes, and every window but `keep`, with all this module knows of
    /// them. Nothing goes to Recent tabs: the session has the tabs.
    fn take_down(&self, app: &AppHandle, old: &str, keep: Option<u32>) {
        let windows = self.windows();
        let strips: Vec<(u32, Vec<TabInfo>)> = {
            let list = self.list.lock().unwrap();
            windows.iter().map(|&n| (n, list.list(n))).collect()
        };
        for (n, tabs) in &strips {
            // The overlay first: a sheet, the suggestions or the picker's panel.
            crate::overlay::hide(app, *n);
            for t in tabs {
                crate::picker::left(app, t.id);
                crate::https_first::forget(t.id);
                crate::prompts::dismiss_tab(t.id);
            }
        }
        // Off the list before their windows close, so `window_closed` finds nothing to save.
        {
            let mut list = self.list.lock().unwrap();
            for n in windows.iter().filter(|n| keep != Some(**n)) {
                list.remove_window(*n);
            }
            for (n, tabs) in strips.iter().filter(|(n, _)| keep == Some(*n)) {
                for t in tabs {
                    list.close(t.id);
                }
                debug_assert!(list.windows().contains(n));
            }
        }
        for t in strips.iter().flat_map(|(_, tabs)| tabs) {
            if !t.incognito {
                WENT.lock().unwrap().insert(t.id, old.into());
            }
            if crate::downloads::running_in(t.id) {
                RESTING.lock().unwrap().insert(t.id, old.into());
            } else {
                self.drop_page(app, t.id);
            }
        }
        if let Some(home) = keep {
            self.rest(app, |_| true, home);
        }

        self.used.lock().unwrap().clear();
        self.guarded.lock().unwrap().clear();
        self.locked.lock().unwrap().clear();
        *self.groups.lock().unwrap() = Groups::default();
        self.view.lock().unwrap().clear();
        self.menu_tabs.lock().unwrap().clear();
        self.typed.lock().unwrap().clear();
        *self.closed.lock().unwrap() = ClosedList::default();
        self.zoom.lock().unwrap().clear();
        self.reading.lock().unwrap().clear();
        self.sources.lock().unwrap().clear();
        self.reports.lock().unwrap().clear();
        *self.undo.lock().unwrap() = None;
        self.frozen.store(false, Ordering::Relaxed);
        self.release_incognito();
        // What the person let through in this run was the old profile's.
        crate::https_first::forget_allowed();
        crate::problem::forget_proceeded();
        pagekit::forget_opened();
        crate::favicons::profile_left();

        for n in windows.into_iter().filter(|n| keep != Some(*n)) {
            self.bounds.lock().unwrap().remove(&n);
            if let Some(w) = app.get_window(&window::label(n)) {
                let _ = w.close();
            }
        }
    }

    fn drop_page(&self, app: &AppHandle, id: u32) {
        if let Some(webview) = app.get_webview(&label(id)) {
            let _ = webview.close();
        }
        app.state::<Shell>().engine.forget(id);
    }

    /// The resting webviews `which` (by window) keeps, hidden and blank in window `home`.
    fn rest(&self, app: &AppHandle, which: impl Fn(&str) -> bool, home: u32) {
        let Some(home) = app.get_window(&window::label(home)) else {
            return;
        };
        let ids: Vec<u32> = RESTING.lock().unwrap().keys().copied().collect();
        for webview in ids.iter().filter_map(|id| app.get_webview(&label(*id))) {
            let in_window = webview.window().label().to_string();
            if !which(&in_window) {
                continue;
            }
            let _ = webview.hide();
            if let Ok(blank) = web_address("") {
                let _ = webview.navigate(blank);
            }
            if in_window != home.label() {
                let _ = webview.reparent(&home);
                let _ = webview.hide();
            }
        }
    }

    /// Tab `id` closed: its webview goes, or rests in its window while it still downloads.
    pub(super) fn close_page(&self, app: &AppHandle, id: u32) {
        let window = app.get_webview(&label(id)).map(|w| w.window());
        match window.and_then(|w| window::number(w.label())) {
            Some(home) if crate::downloads::running_in(id) => {
                let profile = profile_of(id);
                RESTING.lock().unwrap().insert(id, profile);
                let own = window::label(home);
                self.rest(app, |w| w == own, home);
                app.state::<Shell>().engine.forget(id);
            }
            _ => self.drop_page(app, id),
        }
    }

    /// Window `n` is about to close: what still downloads in it goes on in another window.
    /// Without one it is lost (`lost_with_window`).
    pub fn window_closing(&self, app: &AppHandle, n: u32) {
        self.closing.lock().unwrap().insert(n);
        let tabs = self.list.lock().unwrap().list(n);
        for t in tabs {
            if crate::downloads::running_in(t.id) {
                let profile = profile_of(t.id);
                RESTING.lock().unwrap().insert(t.id, profile);
            }
        }
        let own = window::label(n);
        if let Some(home) = self.staying().first().copied() {
            self.rest(app, |w| w == own, home);
        }
    }

    /// A window is gone: the downloads whose webview went with it say they failed.
    pub(super) fn lost_with_window(&self, app: &AppHandle) {
        let gone: Vec<u32> = {
            let mut resting = RESTING.lock().unwrap();
            let ids = resting.keys().copied();
            let gone: Vec<u32> = ids
                .filter(|id| app.get_webview(&label(*id)).is_none())
                .collect();
            resting.retain(|id, _| !gone.contains(id));
            gone
        };
        for id in gone {
            crate::downloads::lost(id);
        }
    }

    /// Profile `id` is being deleted: its downloads still on their way end here.
    pub fn drop_left(&self, app: &AppHandle, id: &str) {
        let ids: Vec<u32> = {
            let mut resting = RESTING.lock().unwrap();
            let ids = resting.iter().filter(|(_, p)| *p == id).map(|(t, _)| *t);
            let ids: Vec<u32> = ids.collect();
            resting.retain(|_, p| p != id);
            ids
        };
        for id in ids {
            crate::downloads::abandon(id);
            self.drop_page(app, id);
        }
    }

    /// The webview to download with for tab `id`, which went with its profile: the one that still
    /// rests, or a blank hidden one on that profile's data, gone when the download ends. None for
    /// any other tab, and without a window.
    pub fn left_page(&self, app: &AppHandle, id: u32) -> Option<Webview> {
        let profile = WENT.lock().unwrap().get(&id).cloned()?;
        if let Some(webview) = app.get_webview(&label(id)) {
            return Some(webview);
        }
        // Deleted since: nothing of it opens again.
        let all = ct_core::api::profiles::list().ok()?.profiles;
        if !all.iter().any(|p| p.id == profile) {
            return None;
        }
        let home = self.focused()?;
        let blank = web_address("").ok()?;
        RESTING.lock().unwrap().insert(id, profile);
        if let Err(e) = self.create_webview(app, home, id, &blank, false) {
            eprintln!("a left tab's download: {e}");
            RESTING.lock().unwrap().remove(&id);
            return None;
        }
        self.rest(app, |_| true, home);
        app.get_webview(&label(id))
    }
}

/// The profile of tab `id`: the one it went with, or the active one.
pub fn profile_of(id: u32) -> String {
    let resting = RESTING.lock().unwrap().get(&id).cloned();
    resting
        .or_else(|| WENT.lock().unwrap().get(&id).cloned())
        .unwrap_or_else(crate::profiles::active_id)
}

/// A download of tab `id` ended, or never came: the webview of a tab that is gone goes with the last
/// one. Not inside the engine's call: the webview is the one calling.
pub fn download_ended(id: u32) {
    if !RESTING.lock().unwrap().contains_key(&id) {
        return;
    }
    on_app(move |a| {
        if crate::downloads::running_in(id) {
            return;
        }
        RESTING.lock().unwrap().remove(&id);
        tabs(a).drop_page(a, id);
    });
}
