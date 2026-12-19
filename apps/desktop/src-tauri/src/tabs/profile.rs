//! A profile switch (docs/superpowers/specs/2026-12-19-profiles-design.md): the whole app, every
//! window, goes from one profile to another. The old profile's windows and tabs are saved, every
//! page webview goes, one window stays, and the new profile's tabs open in it. That runs in one
//! piece on the main thread, so nothing of the old profile is left to write into the new one; the
//! new profile's other windows follow one by one, so the one in use answers at once.
use std::collections::{HashMap, VecDeque};

use super::*;

/// Tabs of a profile that was left whose downloads are still on their way, with that profile: the
/// engine's download goes with the webview that started it, so the webview stays, hidden, until the
/// download ends. Main thread.
static LEFT: Mutex<Option<HashMap<u32, String>>> = Mutex::new(None);

/// The new profile's windows still to open (`open_next_window`).
static WAITING: Mutex<VecDeque<session::RestoreWindow>> = Mutex::new(VecDeque::new());

pub fn windows_waiting() -> bool {
    !WAITING.lock().unwrap().is_empty()
}

/// How long the last switch held the main thread, in ms (e2e profiles).
#[cfg(feature = "e2e")]
pub static SWITCH_HELD: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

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
        let start = std::time::Instant::now();
        self.save(app)?;
        ct_core::api::profiles::switch(id.into()).map_err(|e| format!("{e:?}"))?;

        let keep = self.focused();
        self.take_down(app, &old, keep);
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
        if let Some(first) = windows.pop_front()
            && let Err(e) = self.restore_window(app, first, true, false)
        {
            eprintln!("profile {id}, tabs: {e}");
        }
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
        SWITCH_HELD.store(start.elapsed().as_millis() as u64, Ordering::Relaxed);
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
        // The new window took the focus.
        if let Some(n) = keep {
            self.set_focused(n);
            if !window::checking()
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
            if crate::downloads::running_in(t.id) {
                let mut left = LEFT.lock().unwrap();
                left.get_or_insert_default().insert(t.id, old.into());
                continue;
            }
            self.drop_page(app, t.id);
        }
        self.rehome(app, keep);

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

    /// The webviews that still download rest, hidden and blank, in the window that stays.
    fn rehome(&self, app: &AppHandle, keep: Option<u32>) {
        let Some(home) = keep.and_then(|n| app.get_window(&window::label(n))) else {
            return;
        };
        let ids: Vec<u32> = LEFT
            .lock()
            .unwrap()
            .iter()
            .flat_map(|l| l.keys().copied())
            .collect();
        for id in ids {
            let Some(webview) = app.get_webview(&label(id)) else {
                continue;
            };
            let _ = webview.hide();
            if let Ok(blank) = web_address("") {
                let _ = webview.navigate(blank);
            }
            if webview.window().label() != home.label() {
                let _ = webview.reparent(&home);
                let _ = webview.hide();
            }
        }
    }

    /// Profile `id` is being deleted: its downloads still on their way end here.
    pub fn drop_left(&self, app: &AppHandle, id: &str) {
        let ids: Vec<u32> = {
            let mut left = LEFT.lock().unwrap();
            let Some(left) = left.as_mut() else {
                return;
            };
            let ids = left.iter().filter(|(_, p)| *p == id).map(|(t, _)| *t);
            let ids: Vec<u32> = ids.collect();
            left.retain(|_, p| p != id);
            ids
        };
        for id in ids {
            crate::downloads::abandon(id);
            self.drop_page(app, id);
        }
    }
}

/// A download of tab `id` ended: the webview of a tab its profile left goes with the last one. Not
/// inside the engine's call: the webview is the one calling.
pub fn download_ended(id: u32) {
    let left = LEFT.lock().unwrap();
    if !left.as_ref().is_some_and(|l| l.contains_key(&id)) {
        return;
    }
    drop(left);
    on_app(move |a| {
        if crate::downloads::running_in(id) {
            return;
        }
        if let Some(left) = LEFT.lock().unwrap().as_mut() {
            left.remove(&id);
        }
        tabs(a).drop_page(a, id);
    });
}
