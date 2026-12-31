//! Tabs as page webviews (docs/superpowers/plans/2026-12-08-desktop-app.md, Task 3; windows:
//! 2026-12-08-desktop-daily.md, Task 3): `TabList` holds the data, this module keeps one webview
//! per tab in step with it and tells each window's chrome (`tabs-changed`, sent to that chrome
//! only). Everything here runs on the main thread.
use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use ct_core::domain::model::WindowState;

use serde::Serialize;
use tauri::webview::{NewWindowResponse, PageLoadEvent};
use tauri::{AppHandle, Emitter, EventTarget, LogicalPosition, LogicalSize, Manager, Url, Webview};

use crate::closed::{Closed, ClosedList};
use crate::pagekit::{self, Reply, allowed};
use crate::problem::{self, Kind, Problem};
use crate::screens::{self, Place};
use crate::session::{self, OpenWindow};
use crate::tab_groups::{Group, Groups};
use crate::tablist::{TabInfo, TabList};
use crate::undo::{Closing, UndoBatch, UndoTab};
use crate::{Shell, layout, page, window};

mod profile;
#[cfg(feature = "e2e")]
pub use profile::{SWITCH_HELD, SWITCH_PARTS};
pub use profile::{download_ended, profile_of};

/// One window's tabs, as its chrome draws them.
#[derive(Clone, Debug, Serialize)]
pub struct Snapshot {
    pub window: u32,
    pub tabs: Vec<TabInfo>,
    pub active: Option<u32>,
    pub groups: Vec<Group>,
    /// The window's incognito tabs are locked (P4 Task 14): the chrome covers them.
    pub locked: bool,
}

#[derive(Default)]
pub struct Tabs {
    list: Mutex<TabList>,
    /// When each tab was last shown, unix ms: the oldest background webview goes first (P4 Task 6).
    used: Mutex<HashMap<u32, i64>>,
    /// Tabs whose page asks before it is left (`beforeunload`), until their next load.
    guarded: Mutex<std::collections::HashSet<u32>>,
    /// Windows whose incognito tabs are locked until Touch ID or the password (P4 Task 14).
    locked: Mutex<std::collections::HashSet<u32>>,
    /// The tab groups of every window (P4 Task 4); a group goes with its last tab.
    groups: Mutex<Groups>,
    /// Per window: the active tab and whether the chrome fills the window, as last applied to the
    /// webviews.
    view: Mutex<HashMap<u32, (u32, bool)>>,
    /// The tabs whose site or tab menu is open (a selection for the tab menu).
    menu_tabs: Mutex<Vec<u32>>,
    /// The window that last had the focus: menu items and shortcuts act on it.
    focused: Mutex<Option<u32>>,
    /// Windows on their way out: on the list until the system has taken them away.
    closing: Mutex<std::collections::HashSet<u32>>,
    /// Each window's place as last reported: a closed window can no longer say.
    bounds: Mutex<HashMap<u32, WindowState>>,
    /// The session changed since it was last saved.
    dirty: AtomicBool,
    /// The last window closed: what was open then stays the session (Review Focus 2) until a
    /// window holds a tab worth keeping.
    frozen: AtomicBool,
    /// The app is quitting: the session saved at that moment is final.
    quitting: AtomicBool,
    /// A close of several tabs runs: the tab it leaves active gets its page at the end, not each
    /// tab that is active for a moment on the way (`sync_view`).
    closing_many: AtomicBool,
    /// Tabs whose next page came from the omnibox (a typed visit in history).
    typed: Mutex<std::collections::HashSet<u32>>,
    /// Recently closed tabs, for Reopen closed tab and Recent tabs.
    closed: Mutex<ClosedList>,
    /// Tabs zoomed with the keys, in percent; the others follow Settings → Accessibility.
    zoom: Mutex<HashMap<u32, u32>>,
    /// Tabs in simplified view (P2 Task 10).
    reading: Mutex<HashMap<u32, Reading>>,
    /// View page source and privacy report tabs, and the tab each came from: its cookie jar is
    /// theirs (P2 Task 11, P3 Task 6).
    sources: Mutex<HashMap<u32, u32>>,
    /// Privacy report tabs: the requests each took down when it opened (report.rs).
    reports: Mutex<HashMap<u32, crate::report::Requests>>,
    /// What the person's last close took, for the note's Undo (P4 Task 1).
    undo: Mutex<Option<UndoBatch>>,
    /// Tabs whose page webview is being made. WebView2 (Windows) runs the window's messages while
    /// it makes one, so other tabs' events reach `sync_view` before that tab has its page.
    opening: Mutex<std::collections::HashSet<u32>>,
}

/// One open tab in Search your tabs.
#[derive(Debug, Clone, Serialize)]
pub struct TabHit {
    pub window: u32,
    pub id: u32,
    pub title: String,
    pub url: String,
    pub favicon: String,
    pub incognito: bool,
}

/// A privacy report tab: its page, the requests it took down, and the tab it came from, while
/// that tab still shows the page (`opener`) or a page of its origin (`site`).
pub struct ReportTab {
    pub page: String,
    pub requests: crate::report::Requests,
    pub opener: Option<u32>,
    pub site: Option<u32>,
}

/// A tab in simplified view: its page's address and article, and how far its reader document is.
struct Reading {
    url: String,
    article: crate::reader::Article,
    step: Step,
}

/// How far a reader document is: asked for, its load begun, shown.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    Asked,
    Loading,
    Shown,
}

impl Reading {
    /// A load event of the tab (`finished` or started) at `url`: Some(true) for the reader
    /// document's own, Some(false) when another page takes its place, None for neither.
    fn event(&mut self, url: &str, finished: bool, webview2: bool) -> Option<bool> {
        // WebView2 shows a document loaded from a string as about:blank, and can tell the end of
        // one after the next was asked for (text size pressed again): each event at about:blank is
        // one of the reader's documents.
        let blank = webview2 && url.starts_with("about:blank");
        match (finished, self.step) {
            (false, _) if blank => self.step = Step::Loading,
            (true, step) if blank => {
                if step == Step::Loading {
                    self.step = Step::Shown;
                }
            }
            (true, _) if webview2 => return None,
            // The end of the page before, after the reader document was asked for.
            (true, Step::Asked) => {}
            (true, Step::Loading) => self.step = Step::Shown,
            (true, Step::Shown) => return None,
            (false, Step::Asked) if !webview2 => self.step = Step::Loading,
            // A link pressed while the document's pictures still load leads to another page.
            (false, Step::Loading) if !webview2 && crate::report::same_page(url, &self.url) => {}
            (false, _) => return Some(false),
        }
        Some(true)
    }
}

/// The simplified view's own text size in percent, kept while the app runs (Android's `scale`).
static READER_SIZE: AtomicU32 = AtomicU32::new(100);

/// Settings → Accessibility → Text size, the zoom of a tab nobody zoomed.
fn default_zoom() -> u32 {
    ct_core::api::settings::get_settings().map_or(100, |s| s.text_zoom)
}

/// The device's memory in MB, read once (Tabs kept in memory, Automatic).
fn device_ram_mb() -> u32 {
    static RAM: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    *RAM.get_or_init(crate::ram::total_ram_mb)
}

pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

/// Sessions are kept, except in e2e modes that are not about them.
fn sessions_on() -> bool {
    !window::checking()
        || std::env::var("CT_DESKTOP_CHECK")
            .is_ok_and(|m| m.starts_with("session") || m.starts_with("profiles"))
}

/// The monitors as (x, y, width, height) in logical px.
fn monitors(app: &AppHandle) -> Vec<(i32, i32, u32, u32)> {
    app.available_monitors()
        .unwrap_or_default()
        .iter()
        .map(|m| {
            let scale = m.scale_factor();
            let at = m.position().to_logical::<f64>(scale);
            let size = m.size().to_logical::<f64>(scale);
            (
                at.x.round() as i32,
                at.y.round() as i32,
                size.width.round() as u32,
                size.height.round() as u32,
            )
        })
        .collect()
}

/// Saves the session every 10 s while it changes (docs/09 §2.6); once, for the app's life.
pub fn start_saver() {
    static STARTED: OnceLock<()> = OnceLock::new();
    if !sessions_on() || STARTED.set(()).is_err() {
        return;
    }
    std::thread::spawn(|| {
        loop {
            std::thread::sleep(Duration::from_secs(10));
            on_app(|a| {
                let t = tabs(a);
                if t.dirty.load(Ordering::Relaxed) {
                    t.save_now(a);
                }
            });
        }
    });
}

/// Whether ad blocking is on for the site of `url` (true for pages without a site).
fn site_enabled(url: &str) -> bool {
    !(url.starts_with("http://") || url.starts_with("https://"))
        || ct_core::api::adblock::is_site_enabled(url.into())
}

/// An address that goes in history.
fn is_web(url: &str) -> bool {
    url.starts_with("http://") || url.starts_with("https://")
}

/// A title change in tab `t` names its page in history: a web page of a normal tab, not simplified
/// view's own document, whose load is no visit (its blank title at load blanked the page's row).
fn titles_history(t: &crate::tablist::TabInfo) -> bool {
    !t.incognito && is_web(&t.url) && !t.reader
}

pub fn label(id: u32) -> String {
    format!("tab-{id}")
}

/// `url` as an address a tab may show ("" is the blank tab).
fn web_address(url: &str) -> Result<Url, String> {
    let target: Url = if url.is_empty() { "about:blank" } else { url }
        .parse()
        .map_err(|e| format!("{url}: {e}"))?;
    if !allowed(&target) {
        return Err(format!("{url}: not a web address"));
    }
    Ok(target)
}

fn tabs(app: &AppHandle) -> tauri::State<'_, Tabs> {
    app.state::<Tabs>()
}

static APP: OnceLock<AppHandle> = OnceLock::new();

/// Tabs Print was asked for while e2e runs (the print panel is modal).
pub static PRINTED: Mutex<Vec<u32>> = Mutex::new(Vec::new());

/// The app, for engine callbacks that get no handle (WebKit delegates, message handlers).
pub fn set_app(app: AppHandle) {
    let _ = APP.set(app);
}

fn on_app(f: impl FnOnce(&AppHandle) + Send + 'static) {
    if let Some(app) = APP.get() {
        let a = app.clone();
        let _ = app.run_on_main_thread(move || f(&a));
    }
}

/// Whether tab `id` is incognito (main thread); an unknown tab counts as one, so no user script
/// reaches it.
pub fn incognito(id: u32) -> bool {
    APP.get()
        .is_none_or(|a| tabs(a).tab(id).is_none_or(|t| t.incognito))
}

/// The address of the document in tab `id`'s webview, as the engine has it (any thread but the
/// main one).
pub fn page_address(id: u32) -> Option<String> {
    let webview = APP.get()?.get_webview(&label(id))?;
    webview.url().ok().map(|u| u.to_string())
}

/// The network changed (Windows, any thread): the tabs take the data saver's script or drop it, so
/// the next page finds it as it should be.
#[cfg(windows)]
pub fn network_changed() {
    on_app(|a| tabs(a).privacy_changed(a));
}

/// Tab `id` finished `url` with error `status` (Windows, any thread): the empty page check.
#[cfg(windows)]
pub fn http_error(id: u32, url: String, status: u16) {
    on_app(move |a| {
        if let Some(webview) = a.get_webview(&label(id)) {
            tabs(a).check_empty(a, &webview, id, &url, status);
        }
    });
}

/// Whether tab `id` must not load `target`, a load the app starts; it shows the status page instead.
/// Linux learns that a document is blocked only from its answer, once the site has the request
/// (engine/linux/nav.rs), and a cancel in WebView2's NavigationStarting may still let the request
/// out: what the app loads itself is checked first and never asked for.
fn refused(id: u32, target: &Url) -> bool {
    if cfg!(target_os = "macos")
        || pagekit::opened_anyway(target.as_str())
        || !matches!(
            ct_core::api::adblock::check_navigation(target.to_string()),
            ct_core::domain::model::Verdict::Block
        )
    {
        return false;
    }
    let url = target.to_string();
    // After the caller's own changes to the tab (navigate clears its problem).
    std::thread::spawn(move || blocked(id, url));
    true
}

/// Tab `id`'s load ended without a page load event (stopped, or a download, macOS): it stops
/// loading and shows `url`, the page its webview has (any thread).
#[cfg(target_os = "macos")]
pub fn settled(id: u32, url: Option<String>) {
    on_app(move |a| {
        tabs(a).set(a, id, |t| {
            if screens::parse(&t.url).is_some() {
                return;
            }
            t.loading = false;
            if let Some(url) = url.filter(|u| is_web(u)) {
                t.url = url;
            }
        })
    });
}

/// Tab `id`'s page asks for a user name and password for `host` (main thread): the sign-in sheet
/// (prompts.rs); `reply` gets the answer, or Dismissed.
pub fn sign_in(id: u32, host: String, http: bool, reply: crate::prompts::Reply) {
    match APP.get() {
        Some(app) => {
            let data = serde_json::json!({ "host": host, "http": http });
            crate::prompts::ask(app, id, "signin", data, reply);
        }
        None => reply(crate::prompts::Answer::Dismissed),
    }
}

/// Tab `id`'s page at `origin` wants the camera, microphone or location (main thread): the site's
/// setting or the sheet (prompts.rs); `done` gets whether it may.
pub fn permission(
    id: u32,
    origin: String,
    wanted: Vec<ct_core::domain::model::SitePermission>,
    done: Box<dyn FnOnce(bool) + Send>,
) {
    match APP.get() {
        Some(app) => crate::prompts::ask_permission(app, id, &origin, wanted, done),
        None => done(false),
    }
}

/// Tab `id`'s page went to another app's address (main thread): opened at once after a click,
/// else after the sheet (apps.rs).
pub fn external(id: u32, url: String, gesture: bool) {
    if let Some(app) = APP.get() {
        crate::apps::open(app, id, url, gesture);
    }
}

/// A filter blocked the page tab `id` was going to (any thread).
pub fn blocked(id: u32, url: String) {
    on_app(move |a| tabs(a).problem(a, id, Problem::new(Kind::Blocked, url, None)));
}

/// `kind` of a failure at `url`, or what Secure DNS's proxy knows about it.
fn explained(kind: Kind, url: &str) -> Kind {
    let host = crate::web_host(url).filter(|_| crate::secure_dns::active());
    problem::with_secure_dns(kind, host.and_then(|h| crate::secure_dns::unfound(&h)))
}

/// The page tab `id` was loading failed (any thread): its status page, for `url` (else the
/// address the tab shows); `reason`, a failed certificate's (problem::reason_text). While Secure
/// DNS is on every engine reports a failed tunnel; a name its proxy found no address for explains it.
pub fn failed(
    id: u32,
    kind: Kind,
    url: Option<String>,
    code: Option<String>,
    reason: Option<&'static str>,
) {
    if kind != Kind::Crashed && problem::just_downloaded(id) {
        return;
    }
    // Before the https try is judged: a name that does not exist is not a site without https.
    let kind = url.as_deref().map_or(kind, |u| explained(kind, u));
    // The tab's https try failed (Always use secure connections): the warning for the http
    // address. Asked here, before the engine's next event can end the try.
    let tried = url
        .as_deref()
        .and_then(|u| crate::https_first::failed(id, u, kind));
    on_app(move |a| {
        let tabs = tabs(a);
        if let Some(original) = tried {
            tabs.problem(a, id, Problem::new(Kind::NoHttps, original, None));
            return;
        }
        let Some(url) = url.or_else(|| tabs.tab(id).map(|t| t.url)) else {
            return;
        };
        let mut p = Problem::new(explained(kind, &url), url, code);
        p.reason = reason.map(problem::reason_text);
        tabs.problem(a, id, p);
    });
}

/// The core counted requests of tab `id`: the shield shows its new count (any thread).
pub fn counted(id: u32) {
    on_app(move |a| tabs(a).counted(a, id));
}

/// Tab `id` goes to `url` in place of a navigation the engine dropped (any thread).
/// The engine asks from inside its own events, on the main thread, where tauri would run the
/// task at once: the load starts once the event is over.
#[cfg_attr(not(windows), allow(dead_code))] // The Windows engine's `removeparam`.
pub fn load(id: u32, url: String) {
    std::thread::spawn(move || {
        on_app(move |a| {
            let _ = tabs(a).navigate(a, id, &url);
        })
    });
}

/// Whether the load tab `id` starts at `url` is its simplified view. Then its document loads again,
/// in place of the one the engine dropped because the tab's rules changed just before it (new
/// lists, a network that costs money now).
#[cfg_attr(not(target_os = "macos"), allow(dead_code))] // Only macOS starts a load again for them.
pub fn reader_again(id: u32, url: &str) -> bool {
    let its_own = APP.get().is_some_and(|a| {
        let reading = &tabs(a).reading;
        let reading = reading.lock().unwrap();
        reading
            .get(&id)
            .is_some_and(|r| r.step != Step::Shown && r.url == url)
    });
    if its_own {
        on_app(move |a| {
            let _ = tabs(a).reader_text(a, id, 0);
        });
    }
    its_own
}

/// A `ct` message from tab `id`'s main frame (any thread). One worker answers them in order, off
/// the main thread, because a batch checks up to 500 requests.
pub fn page_message(id: u32, body: String) {
    static WORKER: OnceLock<Mutex<Sender<(u32, String)>>> = OnceLock::new();
    let worker = WORKER.get_or_init(|| {
        let (tx, rx) = channel::<(u32, String)>();
        std::thread::spawn(move || {
            for (id, body) in rx {
                match pagekit::on_message(id, &body) {
                    Some(Reply::Eval(js)) => {
                        if let Some(webview) = APP.get().and_then(|a| a.get_webview(&label(id))) {
                            let _ = crate::engine::run(&webview, js);
                        }
                    }
                    Some(Reply::Counted) => counted(id),
                    Some(Reply::Favicon(data)) => {
                        on_app(move |a| tabs(a).favicon(a, id, data));
                    }
                    Some(Reply::Audible(on)) => {
                        on_app(move |a| tabs(a).set(a, id, |t| t.audible = on));
                    }
                    Some(Reply::Guarded) => {
                        on_app(move |a| {
                            tabs(a).guarded.lock().unwrap().insert(id);
                        });
                    }
                    Some(Reply::Menu(menu)) => on_app(move |a| {
                        if let Some(w) = tabs(a).window_of(id) {
                            crate::menu::page_context_menu(a, w, id, menu);
                        }
                    }),
                    Some(Reply::Image(url)) => on_app(move |a| tabs(a).show_image(a, id, &url)),
                    Some(Reply::Picked {
                        token,
                        selector,
                        count,
                    }) => on_app(move |a| {
                        crate::picker::show_pick(a, id, &token, &selector, count);
                    }),
                    None => {}
                }
            }
        });
        Mutex::new(tx)
    });
    let _ = worker.lock().unwrap().send((id, body));
}

impl Tabs {
    pub fn snapshot(&self, window: u32) -> Snapshot {
        let list = self.list.lock().unwrap();
        let locked = self.locked.lock().unwrap().contains(&window);
        let mut tabs = list.list(window);
        // Locked, the window shows nothing of what was browsed incognito: no title, address or
        // icon in the strip, the toolbar or the hover card.
        if locked {
            for t in tabs.iter_mut().filter(|t| t.incognito) {
                t.title = crate::i18n::tr("you_re_incognito");
                t.url.clear();
                t.favicon.clear();
            }
        }
        Snapshot {
            window,
            tabs,
            active: list.active(window),
            groups: self.groups.lock().unwrap().of_window(window),
            locked,
        }
    }

    /// Locks window `n`'s incognito tabs: while one is active its page hides and the chrome covers
    /// the page area. False when the window has none.
    pub fn lock_window(&self, app: &AppHandle, n: u32) -> bool {
        if !self
            .list
            .lock()
            .unwrap()
            .list(n)
            .iter()
            .any(|t| t.incognito)
        {
            return false;
        }
        self.locked.lock().unwrap().insert(n);
        self.view.lock().unwrap().remove(&n);
        self.changed(app, n);
        true
    }

    /// An incognito tab moved out of locked window `from` keeps its lock in window `to`.
    fn carry_lock(&self, from: u32, to: u32, id: u32) {
        let mut locked = self.locked.lock().unwrap();
        if locked.contains(&from) && self.tab(id).is_some_and(|t| t.incognito) {
            locked.insert(to);
            self.view.lock().unwrap().remove(&to);
        }
    }

    /// Opens every locked window's incognito tabs again.
    pub fn unlock_all(&self, app: &AppHandle) {
        let windows: Vec<u32> = self.locked.lock().unwrap().drain().collect();
        for n in windows {
            self.view.lock().unwrap().remove(&n);
            self.changed(app, n);
        }
    }

    pub fn tab(&self, id: u32) -> Option<TabInfo> {
        self.list.lock().unwrap().get(id)
    }

    pub fn window_of(&self, id: u32) -> Option<u32> {
        self.list.lock().unwrap().window_of(id)
    }

    pub fn windows(&self) -> Vec<u32> {
        self.list.lock().unwrap().windows()
    }

    pub fn set_focused(&self, window: u32) {
        *self.focused.lock().unwrap() = Some(window);
    }

    /// The windows that stay: without those that are closing.
    fn staying(&self) -> Vec<u32> {
        let closing = self.closing.lock().unwrap();
        let mut windows = self.windows();
        windows.retain(|w| !closing.contains(w));
        windows
    }

    /// The window menu items act on: the last focused one while it is open, else the newest.
    pub fn focused(&self) -> Option<u32> {
        let windows = self.staying();
        self.focused
            .lock()
            .unwrap()
            .filter(|w| windows.contains(w))
            .or_else(|| windows.last().copied())
    }

    fn changed(&self, app: &AppHandle, window: u32) {
        // A group goes with its last tab, however that tab went.
        let used = self.list.lock().unwrap().used_groups();
        self.groups.lock().unwrap().prune(&used);
        self.dirty.store(true, Ordering::Relaxed);
        self.sync_view(app, window);
        let _ = app.emit_to(
            EventTarget::webview(window::chrome(window)),
            "tabs-changed",
            self.snapshot(window),
        );
    }

    /// Opens a window (where `bounds` says, else at the default size). Its chrome opens the first
    /// tab when it starts and finds none.
    pub fn new_window(
        &self,
        app: &AppHandle,
        bounds: Option<&ct_core::domain::model::WindowState>,
    ) -> Result<u32, String> {
        let n = self.list.lock().unwrap().add_window();
        window::create(app, n, bounds).map_err(|e| e.to_string())?;
        self.set_focused(n);
        self.placed(app, n);
        Ok(n)
    }

    /// Window `n` moved or changed size: the session keeps its place.
    pub fn placed(&self, app: &AppHandle, n: u32) {
        let Some(w) = app.get_window(&window::label(n)) else {
            return;
        };
        let scale = w.scale_factor().unwrap_or(1.0);
        let (Ok(at), Ok(size)) = (w.outer_position(), w.inner_size()) else {
            return;
        };
        let (at, size) = (at.to_logical::<f64>(scale), size.to_logical::<f64>(scale));
        let state = WindowState {
            window: n,
            x: at.x.round() as i32,
            y: at.y.round() as i32,
            width: size.width.round() as u32,
            height: size.height.round() as u32,
            maximized: w.is_maximized().unwrap_or(false),
        };
        self.bounds.lock().unwrap().insert(n, state);
        self.dirty.store(true, Ordering::Relaxed);
    }

    /// Window `n` is gone (closed by the person, or its last tab closed): its tabs go with it. The
    /// last window's tabs stay the session: saved now, and saving stops until a window opens.
    pub fn window_closed(&self, app: &AppHandle, n: u32) {
        // Its tabs go to Recent tabs, the leftmost newest, so reopening them one by one puts
        // them back in order.
        if !self.quitting.load(Ordering::Relaxed) {
            let tabs = self.list.lock().unwrap().list(n);
            let mut closed = self.closed.lock().unwrap();
            let mut any = false;
            for (i, t) in tabs.iter().enumerate().rev() {
                any |= closed
                    .push(&t.url, &t.title, None, i, t.incognito, None, now_ms())
                    .is_some();
            }
            drop(closed);
            if any {
                self.closed_changed(app);
            }
        }
        if self.windows() == [n] {
            self.save_now(app);
            self.freeze();
        }
        let gone = self.list.lock().unwrap().remove_window(n);
        self.closing.lock().unwrap().remove(&n);
        let shell = app.state::<Shell>();
        for id in gone {
            shell.engine.forget(id);
        }
        self.lost_with_window(app);
        self.view.lock().unwrap().remove(&n);
        self.locked.lock().unwrap().remove(&n);
        self.bounds.lock().unwrap().remove(&n);
        self.release_incognito();
        self.dirty.store(true, Ordering::Relaxed);
    }

    /// Saves the open windows and tabs to the core. While frozen (the last window closed), only a
    /// session with a tab worth keeping replaces the saved one, and saving resumes with it: a blank
    /// window from the Dock does not wipe the closed window (Review Focus 2).
    pub fn save_now(&self, app: &AppHandle) {
        if let Err(e) = self.save(app) {
            eprintln!("session: {e}");
        }
    }

    fn save(&self, app: &AppHandle) -> Result<(), String> {
        // While a profile's other windows still open, its stored session is the whole one.
        if !sessions_on() || self.quitting.load(Ordering::Relaxed) || profile::windows_waiting() {
            return Ok(());
        }
        for n in self.windows() {
            self.placed(app, n);
        }
        self.dirty.store(false, Ordering::Relaxed);
        let open: Vec<OpenWindow> = {
            let list = self.list.lock().unwrap();
            let bounds = self.bounds.lock().unwrap();
            let groups = self.groups.lock().unwrap();
            let used = self.used.lock().unwrap();
            let shown = |id: u32| used.get(&id).copied().unwrap_or(0);
            list.windows()
                .into_iter()
                .map(|n| OpenWindow {
                    bounds: bounds.get(&n).cloned().unwrap_or(WindowState {
                        window: n,
                        x: 0,
                        y: 0,
                        width: window::DEFAULT_W as u32,
                        height: window::DEFAULT_H as u32,
                        maximized: false,
                    }),
                    tabs: list.list(n),
                    active: session::front(&list.list(n), list.active(n), shown),
                    groups: groups.of_window(n),
                })
                .collect()
        };
        let closed = self.closed.lock().unwrap().snapshots();
        let session = session::to_session(&open, &closed);
        if self.frozen.load(Ordering::Relaxed) {
            if !session::has_open_tabs(&session) {
                return Ok(());
            }
            self.frozen.store(false, Ordering::Relaxed);
        }
        // Named, so the core refuses a session that is not the active profile's.
        let profile = Some(crate::profiles::active_id());
        ct_core::api::settings::save_session(session, profile).map_err(|e| format!("{e:?}"))
    }

    /// No incognito tab is left in any window: its cookies and site data go (docs/09 §5).
    fn release_incognito(&self) {
        let list = self.list.lock().unwrap();
        let any = list
            .windows()
            .into_iter()
            .any(|w| list.list(w).iter().any(|t| t.incognito));
        drop(list);
        if !any {
            crate::incognito::release();
        }
    }

    /// Stops saving: what was saved last stays the session until a window holds a tab worth keeping.
    pub fn freeze(&self) {
        self.frozen.store(true, Ordering::Relaxed);
    }

    /// Opens the saved session at the first boot. The first window takes the first saved window's
    /// place and tabs.
    pub fn restore(&self, app: &AppHandle) -> Result<(), String> {
        for (i, plan) in self.saved_windows()?.into_iter().enumerate() {
            self.restore_window(app, plan, i == 0, true)?;
        }
        Ok(())
    }

    /// The windows the active profile's session opens.
    fn saved_windows(&self) -> Result<Vec<session::RestoreWindow>, String> {
        if !sessions_on() {
            return Ok(Vec::new());
        }
        let saved = ct_core::api::settings::load_session().map_err(|e| format!("{e:?}"))?;
        Ok(session::restore_plan(&saved))
    }

    /// One window of a session with its tabs; the `first` goes into the window already open, which
    /// also takes its place when `place` (in a profile switch the window in use does not move).
    /// Only its active tab gets a page now, the others when picked (docs/09 §2.6). A place off
    /// every monitor is dropped (Review Focus 3).
    fn restore_window(
        &self,
        app: &AppHandle,
        plan: session::RestoreWindow,
        first: bool,
        place: bool,
    ) -> Result<(), String> {
        let bounds = plan
            .bounds
            .filter(|b| session::on_screen(b, &monitors(app)));
        let n = match self.windows().first().copied().filter(|_| first) {
            Some(n) => {
                if let (Some(b), Some(w), true) =
                    (&bounds, app.get_window(&window::label(n)), place)
                {
                    let _ = w.set_size(LogicalSize::new(b.width, b.height));
                    let _ = w.set_position(LogicalPosition::new(b.x, b.y));
                    if b.maximized {
                        let _ = w.maximize();
                    }
                    self.placed(app, n);
                }
                n
            }
            None => self.new_window(app, bounds.as_ref())?,
        };
        let ids: Vec<u32> = {
            let mut list = self.list.lock().unwrap();
            let ids: Vec<u32> = plan
                .tabs
                .iter()
                .map(|(url, title)| {
                    let id = list.open(n, url, false);
                    list.update(id, |t| {
                        t.title = title.clone();
                        t.site_enabled = site_enabled(url);
                    });
                    id
                })
                .collect();
            // The saved groups, under new ids.
            let mut groups = self.groups.lock().unwrap();
            for (g, members) in &plan.groups {
                let gid = groups.restore(Group {
                    id: 0,
                    window: n,
                    title: g.title.clone(),
                    color: g.color.min(5),
                    collapsed: g.collapsed,
                });
                for id in members.iter().filter_map(|&i| ids.get(i)) {
                    list.update(*id, |t| t.group = Some(gid));
                }
            }
            ids
        };
        if let Some(&active) = ids.get(plan.active) {
            self.list.lock().unwrap().activate(active);
            self.webview(app, active)?;
        }
        self.changed(app, n);
        Ok(())
    }

    /// The app quits: the session as it is now (while frozen, unless it has a tab worth keeping),
    /// and nothing after it, not the windows closing as the app goes.
    pub fn on_exit(&self, app: &AppHandle) {
        self.save_now(app);
        self.quitting.store(true, Ordering::Relaxed);
        // Clear data on exit: history and the saved tabs now; the rest at the next start.
        crate::clear_on_exit::at_quit();
    }

    /// Tab `id`'s page webview, made now for a tab restored without one.
    fn webview(&self, app: &AppHandle, id: u32) -> Result<Webview, String> {
        if let Some(w) = app.get_webview(&label(id)) {
            return Ok(w);
        }
        let tab = self.tab(id).ok_or("no such tab")?;
        let window = self.window_of(id).ok_or("no such tab")?;
        let target = web_address(&tab.url).or_else(|_| web_address(""))?;
        self.create_webview(app, window, id, &target, tab.incognito)?;
        app.get_webview(&label(id))
            .ok_or_else(|| "no webview".to_string())
    }

    /// Tab `id`'s webview, made again when the tab limit dropped it; true when it was made now.
    pub fn page(&self, app: &AppHandle, id: u32) -> Result<(Webview, bool), String> {
        let made = app.get_webview(&label(id)).is_none();
        self.webview(app, id).map(|w| (w, made))
    }

    /// Tab `id` goes to a new window of its own; its page keeps running (no reload).
    pub fn move_to_new_window(&self, app: &AppHandle, id: u32) -> Result<u32, String> {
        let from = self.window_of(id).ok_or("no such tab")?;
        if crate::prompts::dismiss_tab(id) {
            self.dismiss_sheet(app, from);
        }
        if self.list.lock().unwrap().list(from).len() < 2 {
            return Err("the tab is alone in its window".into());
        }
        let webview = self.webview(app, id)?;
        let n = self.new_window(app, None)?;
        let target = app.get_window(&window::label(n)).ok_or("no new window")?;
        webview.reparent(&target).map_err(|e| e.to_string())?;
        self.list.lock().unwrap().move_to(id, n, 0);
        self.carry_lock(from, n, id);
        self.changed(app, from);
        self.changed(app, n);
        self.relayout(app, n);
        Ok(n)
    }

    /// The tab menu on a selection: its tabs, in order, into one new window. The window they
    /// leave keeps at least one tab.
    pub fn move_tabs_to_new_window(&self, app: &AppHandle, ids: &[u32]) -> Result<u32, String> {
        let (&first, rest) = ids.split_first().ok_or("no tabs")?;
        let from = self.window_of(first).ok_or("no such tab")?;
        if self.list.lock().unwrap().list(from).len() <= ids.len() {
            return Err("the tabs are all of their window".into());
        }
        let n = self.move_to_new_window(app, first)?;
        let target = app.get_window(&window::label(n)).ok_or("no new window")?;
        for (i, &id) in rest.iter().enumerate() {
            if self.window_of(id) != Some(from) {
                continue;
            }
            if crate::prompts::dismiss_tab(id) {
                self.dismiss_sheet(app, from);
            }
            let webview = self.webview(app, id)?;
            webview.reparent(&target).map_err(|e| e.to_string())?;
            self.list.lock().unwrap().move_to(id, n, i + 1);
            self.carry_lock(from, n, id);
        }
        self.list.lock().unwrap().activate(first);
        self.changed(app, from);
        self.changed(app, n);
        self.relayout(app, from);
        self.relayout(app, n);
        Ok(n)
    }

    /// Drag in the tab strip: tab `id` to `index` of its window.
    pub fn move_tab(&self, app: &AppHandle, id: u32, index: usize) {
        let Some(w) = self.window_of(id) else {
            return;
        };
        let mut list = self.list.lock().unwrap();
        let before = list.get(id).and_then(|t| t.group);
        if !list.move_to(id, w, index) {
            return;
        }
        // Dropped into a group's run of tabs it joins; dropped out of its own it leaves.
        let strip: Vec<(u32, Option<u32>)> = list.list(w).iter().map(|t| (t.id, t.group)).collect();
        let group = crate::tab_groups::after_move(&strip, id, before);
        list.update(id, |t| t.group = group);
        drop(list);
        self.changed(app, w);
    }

    /// The tabs of group `gid`, in strip order.
    fn group_tabs(&self, gid: u32) -> Vec<TabInfo> {
        let Some(w) = self.groups.lock().unwrap().get(gid).map(|g| g.window) else {
            return Vec::new();
        };
        let list = self.list.lock().unwrap().list(w);
        list.into_iter().filter(|t| t.group == Some(gid)).collect()
    }

    /// Tabs `ids` (of the group's window, normal or incognito as its tabs are) join group `gid`,
    /// each after the group's last tab; the first tab of an empty group stays where it is.
    fn join(&self, ids: &[u32], gid: u32) {
        let Some(w) = self.groups.lock().unwrap().get(gid).map(|g| g.window) else {
            return;
        };
        let mut list = self.list.lock().unwrap();
        for &id in ids {
            let strip = list.list(w);
            let Some(from) = strip.iter().position(|t| t.id == id) else {
                continue;
            };
            let tab = &strip[from];
            let members: Vec<&TabInfo> = strip.iter().filter(|t| t.group == Some(gid)).collect();
            if tab.group == Some(gid)
                || members
                    .first()
                    .is_some_and(|m| m.incognito != tab.incognito)
            {
                continue;
            }
            let last = strip.iter().rposition(|t| t.group == Some(gid));
            list.update(id, |t| t.group = Some(gid));
            if let Some(last) = last {
                list.reorder(id, if from < last { last } else { last + 1 });
            }
        }
    }

    /// Add tab(s) to new group (the tab menu): a new group of the tabs' window, colour the first
    /// one free.
    pub fn group_new(&self, app: &AppHandle, ids: &[u32]) -> Result<u32, String> {
        let w = ids
            .first()
            .and_then(|&id| self.window_of(id))
            .ok_or("no such tab")?;
        let ids: Vec<u32> = ids
            .iter()
            .copied()
            .filter(|&id| self.window_of(id) == Some(w))
            .collect();
        let gid = self.groups.lock().unwrap().create(w);
        self.join(&ids, gid);
        self.changed(app, w);
        Ok(gid)
    }

    /// The group panel under group `gid`'s chip (its window's chrome knows where the chip is);
    /// `focus`: the name field takes the typing.
    pub fn group_panel(&self, app: &AppHandle, gid: u32, focus: bool) {
        if let Some(w) = self.groups.lock().unwrap().get(gid).map(|g| g.window) {
            let _ = app.emit_to(
                EventTarget::webview(window::chrome(w)),
                "group-panel",
                serde_json::json!({ "id": gid, "focus": focus }),
            );
        }
    }

    /// Add to group › `gid` (the tab menu).
    pub fn group_add(&self, app: &AppHandle, ids: &[u32], gid: u32) -> Result<(), String> {
        let w = self
            .groups
            .lock()
            .unwrap()
            .get(gid)
            .map(|g| g.window)
            .ok_or("no such group")?;
        self.join(ids, gid);
        self.changed(app, w);
        Ok(())
    }

    /// Remove from group (the tab menu): each tab leaves its group and stands after it (Android's
    /// removeFromGroup).
    pub fn group_remove(&self, app: &AppHandle, ids: &[u32]) -> Result<(), String> {
        let mut windows = Vec::new();
        let mut list = self.list.lock().unwrap();
        for &id in ids {
            let (Some(w), Some(gid)) = (list.window_of(id), list.get(id).and_then(|t| t.group))
            else {
                continue;
            };
            list.update(id, |t| t.group = None);
            let strip = list.list(w);
            if let (Some(from), Some(last)) = (
                strip.iter().position(|t| t.id == id),
                strip.iter().rposition(|t| t.group == Some(gid)),
            ) {
                list.reorder(id, if from < last { last } else { last + 1 });
            }
            windows.push(w);
        }
        drop(list);
        windows.dedup();
        for w in windows {
            self.changed(app, w);
        }
        Ok(())
    }

    /// The chip: collapses group `gid` to its chip, or expands it.
    pub fn group_toggle(&self, app: &AppHandle, gid: u32) -> Result<(), String> {
        let w = self
            .groups
            .lock()
            .unwrap()
            .get(gid)
            .map(|g| g.window)
            .ok_or("no such group")?;
        self.groups.lock().unwrap().toggle(gid);
        self.changed(app, w);
        Ok(())
    }

    /// The group panel: a new name and/or colour.
    pub fn group_update(
        &self,
        app: &AppHandle,
        gid: u32,
        title: Option<String>,
        color: Option<u8>,
    ) -> Result<(), String> {
        let w = {
            let mut groups = self.groups.lock().unwrap();
            let w = groups.get(gid).map(|g| g.window).ok_or("no such group")?;
            if let Some(title) = title {
                groups.rename(gid, &title);
            }
            if let Some(color) = color {
                groups.recolor(gid, color);
            }
            w
        };
        self.changed(app, w);
        Ok(())
    }

    /// Ungroup: the tabs stay, the group goes.
    pub fn group_ungroup(&self, app: &AppHandle, gid: u32) -> Result<(), String> {
        let ids: Vec<u32> = self.group_tabs(gid).iter().map(|t| t.id).collect();
        let w = self
            .groups
            .lock()
            .unwrap()
            .remove(gid)
            .map(|g| g.window)
            .ok_or("no such group")?;
        let mut list = self.list.lock().unwrap();
        for id in ids {
            list.update(id, |t| t.group = None);
        }
        drop(list);
        self.changed(app, w);
        Ok(())
    }

    /// Close group: its tabs close with one note, Group closed, and one Undo.
    pub fn group_close(&self, app: &AppHandle, gid: u32) -> Result<(), String> {
        let ids: Vec<u32> = self.group_tabs(gid).iter().map(|t| t.id).collect();
        self.close_tabs(app, &ids, Closing::Group(gid))
    }

    /// New tab in group: a new tab page at the group's end.
    pub fn group_new_tab(&self, app: &AppHandle, gid: u32) -> Result<u32, String> {
        let members = self.group_tabs(gid);
        let first = members.first().ok_or("no such group")?;
        let w = self.window_of(first.id).ok_or("no such tab")?;
        let id = self.open(app, w, "", first.incognito)?;
        self.join(&[id], gid);
        self.changed(app, w);
        Ok(id)
    }

    /// Open in new tab in group (the link menu): behind, after its opener, in the opener's group.
    pub fn open_in_group(&self, app: &AppHandle, opener: u32, url: &str) -> Result<u32, String> {
        let group = self
            .tab(opener)
            .and_then(|t| t.group)
            .ok_or("the tab has no group")?;
        let id = self.open_behind(app, opener, url)?;
        self.join(&[id], group);
        if let Some(w) = self.window_of(id) {
            self.changed(app, w);
        }
        Ok(id)
    }

    /// The page of tab `opener` wants a new window for `url` (a click: WebKit drops the rest).
    /// A pop-up ad is dropped and counted (docs/09 §3.7); any other opens as a tab.
    fn popup(&self, opener: u32, url: Url) {
        if !allowed(&url) {
            return;
        }
        let Some(from) = self.tab(opener) else {
            return;
        };
        let target = url.to_string();
        if ct_core::api::adblock::check_popup(target.clone(), from.url, opener) {
            on_app(move |a| {
                tabs(a).counted(a, opener);
                if let Some(w) = tabs(a).window_of(opener) {
                    let _ = a.emit_to(
                        EventTarget::webview(window::chrome(w)),
                        "popup-blocked",
                        serde_json::json!({"tab": opener}),
                    );
                }
            });
        } else {
            // Not inside WebKit's delegate call: the new webview comes after it returns.
            on_app(move |a| {
                // Windows: the engine hears of the window after this call, and says here that
                // the page asked without a click (Site settings, Pop-ups and redirects).
                #[cfg(windows)]
                if crate::site_policy::window_refused(opener, &target) {
                    return;
                }
                if let Err(e) = tabs(a).open_from(a, opener, &target) {
                    eprintln!("pop-up from tab {opener}: {e}");
                }
            });
        }
    }

    /// The tab's shield counters from the core.
    pub fn counted(&self, app: &AppHandle, id: u32) {
        let stats = ct_core::api::adblock::tab_stats(id);
        self.set(app, id, |t| {
            t.blocked = stats.blocked;
            t.trackers = stats.trackers;
        });
    }

    /// The chrome shows the status page `p` in tab `id` (docs/09 §3.7, P2 Task 4); the omnibox
    /// keeps the address that did not load. A tab showing a screen keeps it.
    pub fn problem(&self, app: &AppHandle, id: u32, p: Problem) {
        self.set(app, id, |t| {
            if screens::parse(&t.url).is_some() {
                return;
            }
            t.url = p.url.clone();
            t.problem = Some(p);
            t.loading = false;
        });
    }

    /// A button of the status page in tab `id` (ui/src/problem.ts).
    pub fn problem_action(&self, app: &AppHandle, id: u32, action: &str) -> Result<(), String> {
        let tab = self.tab(id).ok_or("no such tab")?;
        let p = tab.problem.clone().ok_or("no status page")?;
        match action {
            "retry" => self.load_again(app, id, &p.url),
            "home" => {
                let home = problem::home(&p.url).ok_or("already home")?;
                self.load_again(app, id, &home)
            }
            "back" => self.problem_back(app, id, &p, tab.can_back),
            // Continue past the certificate: the host is trusted for this run, on every engine
            // (macOS's challenge, Linux's TLS error handler, Windows's certificate event).
            "proceed" if p.kind == Kind::Certificate => {
                let host = crate::web_host(&p.url).ok_or("no host")?;
                problem::proceed(&host);
                self.load_again(app, id, &p.url)
            }
            // Continue to a site without https: http for that site until the app quits.
            "proceed" if p.kind == Kind::NoHttps => {
                crate::https_first::allow(&p.url);
                self.load_again(app, id, &p.url)
            }
            "open_anyway" if p.kind == Kind::Blocked => {
                pagekit::open_anyway(&p.url);
                self.load_again(app, id, &p.url)
            }
            // The site's cookies only (as Android's `CookieManager` for the host), then again.
            "clear_cookies_retry" => {
                let webview = self.webview(app, id)?;
                let (a, url) = (app.clone(), p.url.clone());
                crate::site_info::delete_cookies(&webview, p.url.clone(), move |_| {
                    let inner = a.clone();
                    let _ = a.run_on_main_thread(move || {
                        let _ = tabs(&inner).load_again(&inner, id, &url);
                    });
                });
                Ok(())
            }
            // Turn on Secure DNS (Cloudflare, Android's default choice), then try again.
            "secure_dns" => {
                let mut s = ct_core::api::settings::get_settings().map_err(|e| e.to_string())?;
                s.secure_dns = "cloudflare".into();
                ct_core::api::settings::save_settings(s).map_err(|e| e.to_string())?;
                crate::settings_applied(app);
                self.load_again(app, id, &p.url)
            }
            _ => Err(format!("{action}: not a status page action")),
        }
    }

    /// Tab `id` loads `target`, a load the app starts: with the privacy headers (Android
    /// `privacyHeaders`), which a link the page follows never carries.
    fn load(&self, app: &AppHandle, id: u32, target: &Url) -> Result<(), String> {
        if refused(id, target) {
            return Ok(());
        }
        let webview = self.webview(app, id)?;
        let headers = crate::privacy::load_headers(target);
        app.state::<Shell>().engine.load(&webview, target, &headers)
    }

    /// The status page goes and tab `id` loads `url`.
    fn load_again(&self, app: &AppHandle, id: u32, url: &str) -> Result<(), String> {
        let target: Url = url.parse().map_err(|e| format!("{url}: {e}"))?;
        self.set(app, id, |t| {
            t.problem = None;
            t.url = target.to_string();
            t.loading = true;
        });
        self.load(app, id, &target)
    }

    /// Back from the status page. A page that failed before it showed (blocked, offline, ...)
    /// never replaced the one before: the webview still shows it (or the blank new tab). An error
    /// page that showed nothing did load: the tab goes back past it.
    fn problem_back(
        &self,
        app: &AppHandle,
        id: u32,
        p: &Problem,
        can_back: bool,
    ) -> Result<(), String> {
        let webview = self.webview(app, id)?;
        // A new tab whose first address failed has no document at all: the blank page.
        let url = webview
            .url()
            .map(|u| u.to_string())
            .ok()
            .filter(|u| !u.is_empty())
            .unwrap_or_else(|| "about:blank".into());
        // Windows: a failure leaves WebView2's own error page in the history at that address.
        let engine_page = cfg!(windows) && problem::at_failed_address(&url, &p.url);
        if engine_page
            || matches!(
                p.kind,
                Kind::HttpNotFound | Kind::HttpServer | Kind::HttpOther
            )
        {
            self.set(app, id, |t| t.problem = None);
            return if can_back {
                crate::engine::step(&webview, true)
            } else {
                self.load_again(app, id, "about:blank")
            };
        }
        self.set(app, id, |t| {
            t.problem = None;
            t.url = url;
        });
        Ok(())
    }

    fn set(&self, app: &AppHandle, id: u32, f: impl FnOnce(&mut TabInfo)) {
        let window = self.list.lock().unwrap().update(id, |t| {
            let before = t.url.clone();
            f(t);
            if t.url != before {
                t.site_enabled = site_enabled(&t.url);
                t.offline = t.url.starts_with("file:");
                // A new site: its icon if one is kept, else the letter until the page sends one.
                if crate::web_host(&t.url) != crate::web_host(&before) {
                    t.favicon = crate::web_host(&t.url)
                        .and_then(|h| crate::favicons::get(&h))
                        .unwrap_or_default();
                }
            }
        });
        if let Some(w) = window {
            self.changed(app, w);
        }
    }

    /// The per-site switch (docs/09 §3.7): blocking on or off for the tab's site, then a reload,
    /// at which the engine puts the filter lists on or off.
    pub fn set_site(&self, app: &AppHandle, id: u32, enabled: bool) -> Result<(), String> {
        self.set_site_only(app, id, enabled)?;
        self.reload(app, id)
    }

    /// The per-site switch without the reload: the site panel offers Reload page instead (Android).
    pub fn set_site_only(&self, app: &AppHandle, id: u32, enabled: bool) -> Result<(), String> {
        let url = self.tab(id).map(|t| t.url).ok_or("no such tab")?;
        ct_core::api::adblock::set_site_enabled(url.clone(), enabled).map_err(|e| e.to_string())?;
        self.set(app, id, |t| t.site_enabled = site_enabled(&url));
        Ok(())
    }

    /// The tab the site button's menu was opened for.
    /// The tab the open menu is about (the first of a selection).
    pub fn menu_tab(&self) -> Option<u32> {
        self.menu_tabs.lock().unwrap().first().copied()
    }

    pub fn set_menu_tab(&self, id: u32) {
        *self.menu_tabs.lock().unwrap() = vec![id];
    }

    /// The tabs the tab menu acts on: the strip's selection, or the one tab (P4 Task 3).
    pub fn menu_tabs(&self) -> Vec<u32> {
        self.menu_tabs.lock().unwrap().clone()
    }

    pub fn set_menu_tabs(&self, ids: Vec<u32>) {
        *self.menu_tabs.lock().unwrap() = ids;
    }

    /// A new tab in `window` after its active one, showing `url` ("" for a blank tab); it
    /// becomes active.
    pub fn open(
        &self,
        app: &AppHandle,
        window: u32,
        url: &str,
        incognito: bool,
    ) -> Result<u32, String> {
        let target = web_address(url)?;
        let id = self
            .list
            .lock()
            .unwrap()
            .open(window, target.as_str(), incognito);
        self.create_webview(app, window, id, &target, incognito)?;
        self.changed(app, window);
        Ok(id)
    }

    /// A pop-up the page `opener` opened: a tab right after it, incognito when the opener is.
    /// The page loses `window.opener` (one webview per tab; OAuth pop-up windows are deferred,
    /// see the plan).
    pub fn open_from(&self, app: &AppHandle, opener: u32, url: &str) -> Result<u32, String> {
        let target = web_address(url)?;
        let incognito = self.tab(opener).is_some_and(|t| t.incognito);
        let id = self
            .list
            .lock()
            .unwrap()
            .open_after(opener, target.as_str(), incognito)
            .ok_or("the opener is gone")?;
        let window = self.window_of(id).ok_or("no such tab")?;
        self.create_webview(app, window, id, &target, incognito)?;
        self.changed(app, window);
        Ok(id)
    }

    /// `url` in a new tab right after `opener`, incognito when it is, not shown (the page's menu).
    pub fn open_behind(&self, app: &AppHandle, opener: u32, url: &str) -> Result<u32, String> {
        let target = web_address(url)?;
        let incognito = self.tab(opener).is_some_and(|t| t.incognito);
        let id = self
            .list
            .lock()
            .unwrap()
            .open_behind(opener, target.as_str(), incognito)
            .ok_or("the opener is gone")?;
        let window = self.window_of(id).ok_or("no such tab")?;
        self.create_webview(app, window, id, &target, incognito)?;
        self.changed(app, window);
        Ok(id)
    }

    /// View page source of tab `tab`'s page (P2 Task 11): a new tab right after it, incognito when
    /// it is, at `ctbrowser://source/<page address>`. Only a web page has a source.
    pub fn open_source(&self, app: &AppHandle, tab: u32) -> Result<u32, String> {
        let page = self.tab(tab).ok_or("no such tab")?;
        if !is_web(&page.url) {
            return Err(format!("{}: no source to show", page.url));
        }
        let address = format!("{}source/{}", screens::SCHEME, page.url);
        let id = self
            .list
            .lock()
            .unwrap()
            .open_after(tab, &address, page.incognito)
            .ok_or("the opener is gone")?;
        self.sources.lock().unwrap().insert(id, tab);
        self.set(app, id, |t| t.title = screens::title("source"));
        Ok(id)
    }

    /// The privacy report of tab `tab`'s page (P3 Task 6): a new tab right after it, incognito
    /// when it is, at `ctbrowser://privacy/<page address>`, with the page's requests as they are
    /// now. Only a web page that loaded has one.
    pub fn open_report(&self, app: &AppHandle, tab: u32) -> Result<u32, String> {
        let page = self.tab(tab).ok_or("no such tab")?;
        if !is_web(&page.url) || page.problem.is_some() {
            return Err(format!("{}: no report to show", page.url));
        }
        let address = format!("{}privacy/{}", screens::SCHEME, page.url);
        let requests = crate::report::requests(tab, &page.url);
        let id = self
            .list
            .lock()
            .unwrap()
            .open_after(tab, &address, page.incognito)
            .ok_or("the opener is gone")?;
        self.sources.lock().unwrap().insert(id, tab);
        self.reports.lock().unwrap().insert(id, requests);
        self.set(app, id, |t| t.title = screens::title("privacy"));
        Ok(id)
    }

    /// The privacy report in tab `id`, or None for any other tab. A report without its snapshot
    /// (its address was typed) lists no requests.
    pub fn report_tab(&self, id: u32) -> Option<ReportTab> {
        let tab = self.tab(id)?;
        let (root, page) = screens::parse(&tab.url)?;
        if root != "privacy" {
            return None;
        }
        let requests = self.reports.lock().unwrap().get(&id).cloned();
        // The tab it came from, while its webview holds a page of its own (no status page, no
        // simplified view).
        let from = self.sources.lock().unwrap().get(&id).copied();
        let from = from
            .and_then(|o| self.tab(o))
            .filter(|t| t.incognito == tab.incognito && t.problem.is_none() && !t.reader);
        let showing = |same: fn(&str, &str) -> bool| {
            from.as_ref().filter(|t| same(&t.url, &page)).map(|t| t.id)
        };
        Some(ReportTab {
            opener: showing(crate::report::same_page),
            site: showing(crate::report::same_origin),
            requests: requests.unwrap_or_default(),
            page,
        })
    }

    /// Pages of `host` in the tabs of `tab`'s kind (normal or incognito) drop their own copy of the
    /// cookies `gone`, deleted from the jar (report::forget_js). WebKit's copy: macOS only.
    pub fn forget_cookies(
        &self,
        app: &AppHandle,
        tab: u32,
        host: &str,
        gone: &[tauri::webview::Cookie<'_>],
    ) {
        if !cfg!(target_os = "macos") {
            return;
        }
        let (Some(kind), Some(js)) = (
            self.tab(tab).map(|t| t.incognito),
            crate::report::forget_js(host, gone),
        ) else {
            return;
        };
        let list = self.list.lock().unwrap();
        let pages: Vec<Webview> = list
            .windows()
            .into_iter()
            .flat_map(|w| list.list(w))
            .filter(|t| t.incognito == kind)
            .filter_map(|t| app.get_webview(&label(t.id)))
            .collect();
        drop(list);
        for page in pages {
            let _ = crate::engine::run(&page, js.as_str());
        }
    }

    /// The page webview whose cookies and User-Agent View page source in tab `id` takes: the tab
    /// it came from while that tab is open and of the same kind, else any page webview of that
    /// kind (normal or incognito), which shares its cookie jar.
    pub fn source_webview(&self, app: &AppHandle, id: u32) -> Option<Webview> {
        let incognito = self.tab(id)?.incognito;
        let opener = self.sources.lock().unwrap().get(&id).copied();
        if let Some(o) = opener.filter(|o| self.tab(*o).is_some_and(|t| t.incognito == incognito))
            && let Some(webview) = app.get_webview(&label(o))
        {
            return Some(webview);
        }
        let list = self.list.lock().unwrap();
        list.windows()
            .into_iter()
            .flat_map(|w| list.list(w))
            .filter(|t| t.incognito == incognito)
            .find_map(|t| app.get_webview(&label(t.id)))
    }

    /// The offline copy at `path` (Download page) in a new tab of `window`, which becomes active.
    /// History keeps no visit of it (`record` keeps the web only).
    pub fn open_offline(&self, app: &AppHandle, window: u32, path: &Path) -> Result<u32, String> {
        crate::offline::register(path);
        let target = Url::from_file_path(path).map_err(|_| "not a file path".to_string())?;
        let id = self
            .list
            .lock()
            .unwrap()
            .open(window, target.as_str(), false);
        self.create_webview(app, window, id, &target, false)?;
        self.changed(app, window);
        Ok(id)
    }

    /// The page webview of tab `id` in `window`, showing `target`; one at a time per tab.
    fn create_webview(
        &self,
        app: &AppHandle,
        window: u32,
        id: u32,
        target: &Url,
        incognito: bool,
    ) -> Result<(), String> {
        if !self.opening.lock().unwrap().insert(id) {
            return Err(format!("tab {id}: its page is on its way"));
        }
        let made = self.make_webview(app, window, id, target, incognito);
        self.opening.lock().unwrap().remove(&id);
        made
    }

    fn make_webview(
        &self,
        app: &AppHandle,
        window: u32,
        id: u32,
        target: &Url,
        incognito: bool,
    ) -> Result<(), String> {
        let window = app
            .get_window(&window::label(window))
            .ok_or("no such window")?;
        let shell = app.state::<Shell>();
        let (on_load, on_title, on_popup) = (app.clone(), app.clone(), app.clone());
        #[cfg(not(target_os = "linux"))]
        let on_download = app.clone();
        // A new tab whose first address is blocked stays blank under the status page.
        let first = (!refused(id, target)).then_some(target);
        page::create(
            &window,
            &label(id),
            id,
            first,
            &profile_of(id),
            incognito,
            shell.engine.as_ref(),
            move |b| {
                // Tauri asks this about every frame. On Linux it is the frames' rule; the main
                // frame's own (`allowed`) is applied when its document answers (engine/linux/nav).
                // Windows decides in the engine's NavigationStarting (engine/windows.rs).
                // Linux: wry answers every navigation here and stops the signal, so another app's
                // address is caught here too, without knowing about a click: the sheet asks.
                #[cfg(target_os = "linux")]
                let b = b.on_navigation(move |u| {
                    if crate::pagekit::external(u.as_str()) {
                        crate::tabs::external(id, u.to_string(), false);
                        return false;
                    }
                    // An offline copy Open showed is the one file the main frame may load.
                    crate::pagekit::subframe_allowed(u.as_str()) || crate::offline::allowed(u)
                });
                #[cfg(target_os = "macos")]
                let b = b.on_navigation(allowed);
                let b = b
                    .on_page_load(move |webview, payload| {
                        let (url, event) = (payload.url().to_string(), payload.event());
                        let loaded = url.clone();
                        let started = event == PageLoadEvent::Started;
                        // Simplified view's own document (reader.rs): the tab keeps its page's
                        // address and the load is no visit. Any other page ends simplified view.
                        if tabs(&on_load).reader_event(id, &url, !started) {
                            tabs(&on_load).set(&on_load, id, |t| t.loading = started);
                            return;
                        }
                        if started {
                            // A new document (commit on macOS): the shield counts from 0, and a
                            // picker on the page before ends; its guard (beforeunload) is gone.
                            ct_core::api::adblock::reset_tab_stats(id);
                            tabs(&on_load).guarded.lock().unwrap().remove(&id);
                            crate::picker::left(&on_load, id);
                        }
                        tabs(&on_load).set(&on_load, id, |t| {
                            // While the tab shows a screen its webview only rests (about:blank, or the
                            // last events of the page before): the tab keeps the screen. `navigate`
                            // sets the next page's address first, so its events count again.
                            if screens::parse(&t.url).is_some() {
                                return;
                            }
                            // A new tab starts on about:blank: its events never take the place
                            // of the status page of the blocked address it was opened with.
                            if url == "about:blank"
                                && t.problem.as_ref().is_some_and(|p| p.kind == Kind::Blocked)
                            {
                                return;
                            }
                            // Linux ends a failed load too: the status page keeps its address.
                            if !started && t.problem.is_some() {
                                t.loading = false;
                                return;
                            }
                            t.url = url;
                            t.loading = started;
                            if started {
                                t.blocked = 0;
                                t.trackers = 0;
                                t.problem = None;
                                t.audible = false;
                                t.reader = false;
                                t.readerable = false;
                            }
                        });
                        if event == PageLoadEvent::Finished {
                            let list = tabs(&on_load);
                            // A failed load ends too (Linux): no history for it, and its https try
                            // did not end well.
                            if list.tab(id).is_some_and(|t| t.problem.is_none()) {
                                // On Windows this comes for a failed load too, before the engine
                                // hears of the failure: there the engine ends the try itself.
                                #[cfg(not(windows))]
                                crate::https_first::landed(id, &loaded);
                                list.record(id, &loaded, incognito);
                            }
                            // An error status: Android's check for a page that shows nothing.
                            if let Some(status) = problem::take_status(id).filter(|s| *s >= 400) {
                                list.check_empty(&on_load, &webview, id, &loaded, status);
                            }
                            // Readability's quick check: an article offers simplified view.
                            if is_web(&loaded)
                                && list
                                    .tab(id)
                                    .is_some_and(|t| t.problem.is_none() && t.url == loaded)
                            {
                                let (app, page) = (on_load.clone(), loaded.clone());
                                let _ = crate::engine::ask(
                                    &webview,
                                    crate::reader::readerable_script(),
                                    move |answer| {
                                        let ok = answer.trim() == "true";
                                        let (inner, page) = (app.clone(), page.clone());
                                        let _ = app.run_on_main_thread(move || {
                                            tabs(&inner).set(&inner, id, |t| {
                                                if t.url == page && !t.reader {
                                                    t.readerable = ok;
                                                }
                                            })
                                        });
                                    },
                                );
                            }
                            // Tauri keeps no history: the page's length says whether Back has somewhere to go.
                            let app = on_load.clone();
                            let _ = crate::engine::ask(&webview, "history.length", move |len| {
                                let back = len.trim().parse::<u32>().is_ok_and(|n| n > 1);
                                let inner = app.clone();
                                let _ = app.run_on_main_thread(move || {
                                    tabs(&inner).set(&inner, id, |t| {
                                        if screens::parse(&t.url).is_none() {
                                            t.can_back = back;
                                            t.can_forward = true;
                                        }
                                    })
                                });
                            });
                        }
                    })
                    .on_document_title_changed(move |_, title| {
                        let tabs = tabs(&on_title);
                        if let Some(t) = tabs.tab(id).filter(titles_history) {
                            let _ = ct_core::api::history::update_title(t.url, title.clone());
                        }
                        tabs.set(&on_title, id, |t| {
                            if screens::parse(&t.url).is_none() {
                                t.title = title
                            }
                        })
                    })
                    .on_new_window(move |url, _| {
                        tabs(&on_popup).popup(id, url);
                        NewWindowResponse::Deny
                    });
                // Linux hooks downloads on the web context instead (downloads::watch).
                #[cfg(not(target_os = "linux"))]
                let b = b.on_download(move |_, event| {
                    crate::downloads::handle(&on_download, id, incognito, event)
                });
                b
            },
        )
        .map_err(|e| e.to_string())?;
        self.apply_zoom(app, id);
        // A new webview is the newest: past the limit an older background one goes.
        self.used.lock().unwrap().insert(id, now_ms());
        self.trim_live(app);
        Ok(())
    }

    /// In window `window`, the active tab's page shows, unless it is blocked: then the chrome
    /// takes the window and draws the blocked page. Applied when that changes.
    fn sync_view(&self, app: &AppHandle, window: u32) {
        let (tabs, active) = {
            let list = self.list.lock().unwrap();
            (list.list(window), list.active(window))
        };
        let Some(active) = active else {
            self.view.lock().unwrap().remove(&window);
            return;
        };
        // Its page is being made, and another tab's event came meanwhile (Windows): the view
        // follows once the page is there, from the `changed` of whoever makes it.
        if self.opening.lock().unwrap().contains(&active) {
            return;
        }
        let locked = self.locked.lock().unwrap().contains(&window);
        let full = tabs
            .iter()
            .any(|t| t.id == active && (layout::chrome_fills(t) || (locked && t.incognito)));
        // The tab a close or a move made active may have no page: the tab limit dropped it (Tabs
        // kept in memory) or a restored session never opened it. It gets one now, except on the
        // way through a close of several tabs and while quitting.
        if !full
            && app.get_webview(&label(active)).is_none()
            && !self.closing_many.load(Ordering::Relaxed)
            && !self.quitting.load(Ordering::Relaxed)
            && let Err(e) = self.webview(app, active)
        {
            eprintln!("tab {active}: {e}");
        }
        if self.view.lock().unwrap().get(&window) == Some(&(active, full)) {
            return;
        }
        self.view.lock().unwrap().insert(window, (active, full));
        // Another tab, or the chrome taking the window: what was open over the page closes.
        crate::overlay::hide(app, window);
        for t in &tabs {
            if let Some(webview) = app.get_webview(&label(t.id)) {
                let _ = if t.id == active && !full {
                    webview.show()
                } else {
                    webview.hide()
                };
            }
        }
        self.size_chrome(app, window, full);
    }

    fn size_chrome(&self, app: &AppHandle, n: u32, full: bool) {
        let (Some(window), Some(chrome)) = (
            app.get_window(&window::label(n)),
            app.get_webview(&window::chrome(n)),
        ) else {
            return;
        };
        let scale = window.scale_factor().unwrap_or(1.0);
        if let Ok(size) = window.inner_size().map(|s| s.to_logical::<f64>(scale)) {
            let _ = chrome.set_size(LogicalSize::new(
                size.width,
                layout::chrome_height(size.height, full),
            ));
        }
    }

    /// Whether tab `id` is the one its window shows.
    pub fn is_active(&self, id: u32) -> bool {
        let list = self.list.lock().unwrap();
        list.window_of(id)
            .is_some_and(|w| list.active(w) == Some(id))
    }

    pub fn activate(&self, app: &AppHandle, id: u32) {
        let before = {
            let list = self.list.lock().unwrap();
            list.window_of(id).and_then(|w| list.active(w))
        };
        let window = self.list.lock().unwrap().activate(id);
        if let Some(w) = window {
            // Another tab shows: the sheet the one before waited on goes, and its picker.
            if before != Some(id) {
                self.dismiss_sheet(app, w);
                if let Some(b) = before {
                    crate::picker::left(app, b);
                }
            }
            self.used.lock().unwrap().insert(id, now_ms());
            if let Err(e) = self.webview(app, id) {
                eprintln!("tab {id}: {e}");
            }
            self.changed(app, w);
            self.trim_live(app);
        }
    }

    /// Tabs kept in memory (P4 Task 6): past the limit, the least recently shown background tabs
    /// lose their webviews. Never the active tab of a window, an incognito tab, one playing sound,
    /// one with a sheet, a page that asks before it is left, or one with a download on its way.
    pub fn trim_live(&self, app: &AppHandle) {
        let setting = ct_core::api::settings::get_settings().map_or(0, |s| s.max_live_tabs);
        let limit = crate::tab_memory::limit(setting, device_ram_mb());
        let live: Vec<crate::tab_memory::Live> = {
            let list = self.list.lock().unwrap();
            let used = self.used.lock().unwrap();
            let guarded = self.guarded.lock().unwrap();
            list.windows()
                .into_iter()
                .flat_map(|w| {
                    let active = list.active(w);
                    list.list(w).into_iter().map(move |t| (t, active))
                })
                .filter(|(t, _)| app.get_webview(&label(t.id)).is_some())
                .map(|(t, active)| crate::tab_memory::Live {
                    id: t.id,
                    used_ms: used.get(&t.id).copied().unwrap_or(0),
                    kept: active == Some(t.id)
                        || t.incognito
                        || t.audible
                        || guarded.contains(&t.id)
                        || crate::prompts::has_sheet(t.id)
                        || crate::downloads::running_in(t.id),
                })
                .collect()
        };
        for id in crate::tab_memory::to_drop(&live, limit) {
            self.sleep(app, id);
        }
    }

    /// Whether tab `id`'s page asked before it is left (e2e).
    #[cfg(feature = "e2e")]
    pub fn is_guarded(&self, id: u32) -> bool {
        self.guarded.lock().unwrap().contains(&id)
    }

    /// Tab `id` loses its webview; it keeps its title, icon, address and zoom in the strip, and
    /// `webview` makes the page again when it is picked.
    fn sleep(&self, app: &AppHandle, id: u32) {
        crate::picker::left(app, id);
        self.guarded.lock().unwrap().remove(&id);
        if let Some(w) = app.get_webview(&label(id)) {
            let _ = w.close();
        }
        if let Some(w) = self.window_of(id) {
            self.set(app, id, |t| t.loading = false);
            self.changed(app, w);
        }
    }

    /// Window `w`'s waiting sheet goes: its overlay hides when it shows one (which dismisses it).
    fn dismiss_sheet(&self, app: &AppHandle, w: u32) {
        if crate::overlay::shown(w).is_some_and(|k| crate::prompts::is_sheet(&k)) {
            crate::overlay::hide(app, w);
        } else {
            crate::prompts::dismiss_window(w);
        }
    }

    /// Closes `id`. The last tab of a window closes the window, as in Chrome and Safari.
    pub fn close(&self, app: &AppHandle, id: u32) -> Result<(), String> {
        self.close_one(app, id).map(|_| ())
    }

    /// Closes the person's tabs `ids` (one window's) and shows the note with Undo: Tab closed,
    /// N tabs closed or Group closed. Close all leaves one new tab page. Closing every tab of a
    /// window any other way closes the window, with nothing to undo.
    pub fn close_tabs(&self, app: &AppHandle, ids: &[u32], kind: Closing) -> Result<(), String> {
        let Some(w) = ids.first().and_then(|&id| self.window_of(id)) else {
            return Ok(());
        };
        let strip = self.list.lock().unwrap().list(w);
        let mut going: Vec<(usize, u32)> = strip
            .iter()
            .enumerate()
            .filter(|(_, t)| ids.contains(&t.id))
            .map(|(i, t)| (i, t.id))
            .collect();
        if going.is_empty() {
            return Ok(());
        }
        let everything = going.len() == strip.len();
        if everything && kind != Closing::All {
            for &(_, id) in going.iter().rev() {
                self.close(app, id)?;
            }
            return Ok(());
        }
        let active = self.list.lock().unwrap().active(w);
        // The groups this close empties: Undo puts them back with their tabs.
        let emptied: Vec<Group> = {
            let groups = self.groups.lock().unwrap();
            groups
                .of_window(w)
                .into_iter()
                .filter(|g| {
                    let mut members = strip.iter().filter(|t| t.group == Some(g.id));
                    let any = strip.iter().any(|t| t.group == Some(g.id));
                    any && members.all(|t| ids.contains(&t.id))
                })
                .collect()
        };
        let placeholder = if everything {
            let p = self.open(app, w, "", strip[0].incognito)?;
            self.list.lock().unwrap().move_to(p, w, usize::MAX);
            Some(p)
        } else {
            None
        };
        // Highest index first: each tab keeps the index it had in the whole strip.
        going.sort_by_key(|&(i, _)| std::cmp::Reverse(i));
        let mut tabs = Vec::new();
        self.closing_many.store(true, Ordering::Relaxed);
        let mut result = Ok(());
        for (_, id) in going {
            match self.close_one(app, id) {
                Ok(Some(mut t)) => {
                    t.active = active == Some(id);
                    tabs.push(t);
                }
                Ok(None) => {}
                Err(e) => {
                    result = Err(e);
                    break;
                }
            }
        }
        self.closing_many.store(false, Ordering::Relaxed);
        // The tab left active gets its page now.
        if self.list.lock().unwrap().active(w).is_some() {
            self.changed(app, w);
        }
        result?;
        if tabs.is_empty() {
            return Ok(());
        }
        let text = crate::undo::note_text(&kind, tabs.len());
        *self.undo.lock().unwrap() = Some(UndoBatch {
            window: w,
            tabs,
            placeholder,
            groups: emptied,
        });
        crate::menu::note_closed(app, w, text);
        Ok(())
    }

    /// Undo on the last close's note: the tabs come back where they were, and an untouched new
    /// tab page Close all left goes. Once; nothing when the window has gone.
    pub fn undo_close(&self, app: &AppHandle) -> Result<Vec<u32>, String> {
        let Some(batch) = self.undo.lock().unwrap().take() else {
            return Ok(Vec::new());
        };
        let w = batch.window;
        if !self.windows().contains(&w) {
            return Ok(Vec::new());
        }
        let mut opened = Vec::new();
        let mut grouped = Vec::new();
        let mut active = None;
        let mut recent = false;
        for t in crate::undo::reopen_order(&batch) {
            if let Some(seq) = t.seq {
                recent |= self.closed.lock().unwrap().take(seq).is_some();
            }
            let id = if screens::parse(&t.url).is_some() {
                self.list.lock().unwrap().open(w, &t.url, t.incognito)
            } else {
                self.open(app, w, &t.url, t.incognito)?
            };
            self.list.lock().unwrap().move_to(id, w, t.index);
            self.set(app, id, |x| x.title = t.title.clone());
            if t.active {
                active = Some(id);
            }
            opened.push(id);
            grouped.push((id, t.group));
        }
        // The groups the close emptied come back (new ids), then each tab rejoins its group.
        {
            let mut groups = self.groups.lock().unwrap();
            let mut back: HashMap<u32, u32> = HashMap::new();
            for g in &batch.groups {
                if groups.get(g.id).is_none() {
                    back.insert(g.id, groups.restore(g.clone()));
                }
            }
            let mut list = self.list.lock().unwrap();
            for (id, group) in grouped {
                let group = group
                    .map(|g| back.get(&g).copied().unwrap_or(g))
                    .filter(|&g| groups.get(g).is_some_and(|x| x.window == w));
                list.update(id, |t| t.group = group);
            }
        }
        if recent {
            self.closed_changed(app);
        }
        if let Some(p) = batch.placeholder
            && self.tab(p).is_some_and(|t| crate::undo::blank(&t.url))
        {
            self.close(app, p)?;
        }
        if let Some(id) = active.or(opened.last().copied()) {
            self.activate(app, id);
        }
        Ok(opened)
    }

    /// Closes `id` and answers what Undo needs to bring it back; None for a blank tab, which
    /// nobody misses, and while quitting.
    fn close_one(&self, app: &AppHandle, id: u32) -> Result<Option<UndoTab>, String> {
        let mut undo = None;
        crate::picker::left(app, id);
        crate::https_first::forget(id);
        self.reading.lock().unwrap().remove(&id);
        self.sources.lock().unwrap().remove(&id);
        self.reports.lock().unwrap().remove(&id);
        self.used.lock().unwrap().remove(&id);
        self.guarded.lock().unwrap().remove(&id);
        if crate::prompts::dismiss_tab(id)
            && let Some(w) = self.window_of(id)
        {
            self.dismiss_sheet(app, w);
        }
        if !self.quitting.load(Ordering::Relaxed)
            && let Some(t) = self.tab(id)
            && let Some(w) = self.window_of(id)
        {
            let index = self
                .list
                .lock()
                .unwrap()
                .list(w)
                .iter()
                .position(|x| x.id == id);
            let index = index.unwrap_or(usize::MAX);
            let seq = self.closed.lock().unwrap().push(
                &t.url,
                &t.title,
                Some(w),
                index,
                t.incognito,
                t.group,
                now_ms(),
            );
            if seq.is_some() {
                self.closed_changed(app);
            }
            if !crate::undo::blank(&t.url) {
                undo = Some(UndoTab {
                    url: t.url.clone(),
                    title: t.title.clone(),
                    index,
                    incognito: t.incognito,
                    group: t.group,
                    seq,
                    active: false,
                });
            }
        }
        self.close_page(app, id);
        self.zoom.lock().unwrap().remove(&id);
        let closed = self.list.lock().unwrap().close(id);
        self.release_incognito();
        match closed {
            Some((w, None)) => {
                self.closing.lock().unwrap().insert(w);
                if let Some(window) = app.get_window(&window::label(w)) {
                    window.close().map_err(|e| e.to_string())?;
                }
            }
            Some((w, Some(_))) => self.changed(app, w),
            None => {}
        }
        Ok(undo)
    }

    /// What was typed in the omnibox, through the core: an address, or a search with the chosen engine.
    /// A `ctbrowser://` address is a screen (`show_screen`), never a page.
    pub fn navigate(&self, app: &AppHandle, id: u32, input: &str) -> Result<(), String> {
        if input.trim().starts_with(screens::SCHEME) {
            return self.show_screen(app, id, input.trim());
        }
        let answer = ct_core::platform::dispatch::call(
            "omnibox.classifyInput",
            &serde_json::json!({"text": input}).to_string(),
        );
        let v: serde_json::Value = serde_json::from_str(&answer).map_err(|e| e.to_string())?;
        let kind = v
            .get("ok")
            .ok_or_else(|| format!("classifyInput: {answer}"))?;
        let Some(url) = kind
            .get("Url")
            .or_else(|| kind.get("Search"))
            .and_then(|k| k["url"].as_str())
        else {
            return Ok(()); // Empty
        };
        let target: Url = url.parse().map_err(|e| format!("{url}: {e}"))?;
        if !allowed(&target) {
            return Err(format!("{url}: not a web address"));
        }
        // Always use secure connections: the https address is asked for first, so the http one
        // never leaves this computer unless the person continues to it.
        let target = match crate::https_first::start(id, target.as_str()) {
            Some(secure) => secure.parse().map_err(|e| format!("{secure}: {e}"))?,
            None => target,
        };
        self.load(app, id, &target)?;
        self.typed.lock().unwrap().insert(id);
        // The omnibox shows where the tab is going at once, before the page answers.
        self.set(app, id, |t| {
            t.url = target.to_string();
            t.loading = true;
            t.problem = None;
        });
        Ok(())
    }

    /// A page of tab `id` finished loading: a visit in history (docs/07 §3), not for incognito
    /// tabs, screens or anything but http(s). Typed when it came from the omnibox.
    fn record(&self, id: u32, url: &str, incognito: bool) {
        let typed = self.typed.lock().unwrap().remove(&id);
        let Some(tab) = self.tab(id) else {
            return;
        };
        // While the tab shows a screen, its webview's loads are not the person's pages.
        if incognito || !is_web(url) || tab.url != url {
            return;
        }
        let transition = if typed {
            ct_core::domain::model::Transition::Typed
        } else {
            ct_core::domain::model::Transition::Link
        };
        if let Err(e) =
            ct_core::api::history::record_visit(url.to_string(), tab.title, transition, false)
        {
            eprintln!("history: {e:?}");
        }
    }

    /// Tab `id` shows the screen at `url`; its page webview, if any, rests on about:blank. An
    /// incognito tab opens the screen in a normal tab of its window instead. An address of no
    /// screen changes nothing.
    pub fn show_screen(&self, app: &AppHandle, id: u32, url: &str) -> Result<(), String> {
        let (root, _) = screens::parse(url).ok_or_else(|| format!("{url}: no such screen"))?;
        let tab = self.tab(id).ok_or("no such tab")?;
        if tab.incognito {
            let w = self.window_of(id).ok_or("no such tab")?;
            return self.open_screen(app, w, url).map(|_| ());
        }
        if let Some(webview) = app.get_webview(&label(id))
            && webview.url().is_ok_and(|u| u.as_str() != "about:blank")
        {
            webview
                .navigate(web_address("")?)
                .map_err(|e| e.to_string())?;
        }
        self.set(app, id, |t| {
            t.url = url.to_string();
            t.title = screens::title(root);
            t.loading = false;
            t.can_back = false;
            t.can_forward = false;
            t.blocked = 0;
            t.trackers = 0;
            t.problem = None;
        });
        Ok(())
    }

    /// The screen at `url` in `window`: in the tab already showing it, else the active tab when it
    /// is blank, else a new tab (screens::place). Returns the tab.
    pub fn open_screen(&self, app: &AppHandle, window: u32, url: &str) -> Result<u32, String> {
        let (root, _) = screens::parse(url).ok_or_else(|| format!("{url}: no such screen"))?;
        let (tabs, active) = {
            let list = self.list.lock().unwrap();
            (list.list(window), list.active(window))
        };
        match screens::place(&tabs, active, root) {
            Place::Existing(id) | Place::Reuse(id) => {
                self.list.lock().unwrap().activate(id);
                self.show_screen(app, id, url)?;
                Ok(id)
            }
            Place::New => {
                let id = self.list.lock().unwrap().open(window, url, false);
                self.set(app, id, |t| t.title = screens::title(root));
                Ok(id)
            }
        }
    }

    /// The page of tab `id` sent its icon: the tab shows it and, for a normal tab, it is kept.
    pub fn favicon(&self, app: &AppHandle, id: u32, data: String) {
        let Some(tab) = self.tab(id) else {
            return;
        };
        if let Some(host) = crate::web_host(&tab.url) {
            crate::favicons::remember(&host, &data, tab.incognito);
        }
        self.set(app, id, |t| t.favicon = data);
    }

    /// The held image at `url` on the page of tab `id` loads: a tap on its box, or Load image.
    pub fn show_image(&self, app: &AppHandle, id: u32, url: &str) {
        let Some(webview) = app.get_webview(&label(id)) else {
            return;
        };
        if let Err(e) = app
            .state::<crate::Shell>()
            .engine
            .show_image(&webview, id, url)
        {
            eprintln!("image: {e}");
        }
    }

    /// A site's settings changed (P3 Task 3; Android `siteSettingsChanged`): its pages load again,
    /// and with `None` every web page. Tabs on other sites and on screens are left as they are.
    pub fn reload_site(&self, app: &AppHandle, site: Option<&str>) {
        let ids: Vec<u32> = {
            let list = self.list.lock().unwrap();
            list.windows()
                .into_iter()
                .flat_map(|w| list.list(w))
                .filter(|t| on_site(&t.url, site))
                .map(|t| t.id)
                .collect()
        };
        let again = move |a: &AppHandle| {
            for id in &ids {
                // A tab whose page was never loaded has nothing to load again.
                let _ = tabs(a).reload(a, *id);
            }
        };
        // Windows: the data saver's script names the sites it lets through, and a new one takes a
        // moment to be in.
        #[cfg(windows)]
        {
            self.privacy_changed(app);
            let app = app.clone();
            std::thread::spawn(move || {
                for _ in 0..100 {
                    if app.state::<crate::Shell>().engine.scripts_settled() {
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
                on_app(again);
            });
        }
        #[cfg(not(windows))]
        again(app);
    }

    /// Every page webview (Secure DNS sets their proxy on Linux).
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub fn page_webviews(&self, app: &AppHandle) -> Vec<Webview> {
        let list = self.list.lock().unwrap();
        list.windows()
            .into_iter()
            .flat_map(|w| list.list(w))
            .filter_map(|t| app.get_webview(&label(t.id)))
            .collect()
    }

    /// Every chrome: the Recent tabs list changed.
    fn closed_changed(&self, app: &AppHandle) {
        for n in self.windows() {
            let _ = app.emit_to(
                EventTarget::webview(window::chrome(n)),
                "closed-changed",
                (),
            );
        }
    }

    /// Recently closed tabs, newest first.
    pub fn closed_list(&self) -> Vec<Closed> {
        self.closed.lock().unwrap().list()
    }

    /// The saved session's closed tabs (at start, after Clear data on exit).
    pub fn load_closed(&self, saved: &ct_core::domain::model::TabSession) {
        if sessions_on() {
            self.closed.lock().unwrap().load(saved);
        }
    }

    /// Clear browsing data: tabs closed at or after `since_ms` leave Recent tabs.
    pub fn forget_closed(&self, app: &AppHandle, since_ms: i64) {
        self.closed.lock().unwrap().forget_since(since_ms);
        self.closed_changed(app);
        self.dirty.store(true, Ordering::Relaxed);
    }

    /// Reopen closed tab: the newest one, back in its window and place while that window is open,
    /// else in the focused window, else in a new window. Returns the tab, None when none was closed.
    pub fn reopen(&self, app: &AppHandle) -> Result<Option<u32>, String> {
        let Some(c) = self.closed.lock().unwrap().newest() else {
            return Ok(None);
        };
        self.reopen_entry(app, c).map(Some)
    }

    /// Search your tabs: closed tab `seq` comes back where it was, as Reopen closed tab does.
    pub fn reopen_closed(&self, app: &AppHandle, seq: u32) -> Result<u32, String> {
        let c = self
            .closed
            .lock()
            .unwrap()
            .take(seq)
            .ok_or("no such closed tab")?;
        self.reopen_entry(app, c)
    }

    /// Closed tab `c`, already out of the list, opens in its window (or the focused one, or a new
    /// one) at its old index.
    fn reopen_entry(&self, app: &AppHandle, c: Closed) -> Result<u32, String> {
        self.closed_changed(app);
        let windows = self.staying();
        let w = match c
            .window
            .filter(|w| windows.contains(w))
            .or_else(|| self.focused())
        {
            Some(w) => w,
            None => self.new_window(app, None)?,
        };
        let id = if screens::parse(&c.url).is_some() {
            self.list.lock().unwrap().open(w, &c.url, false)
        } else {
            self.open(app, w, &c.url, false)?
        };
        self.list.lock().unwrap().move_to(id, w, c.index);
        let group = c.group.filter(|&g| {
            self.groups
                .lock()
                .unwrap()
                .get(g)
                .is_some_and(|x| x.window == w)
        });
        self.set(app, id, |t| {
            t.title = c.title.clone();
            t.group = group;
        });
        Ok(id)
    }

    /// Search your tabs (P4 Task 2): every window's tabs, window by window in strip order;
    /// incognito ones only for a panel opened from an incognito window.
    pub fn all_tabs(&self, from_incognito: bool) -> Vec<TabHit> {
        let list = self.list.lock().unwrap();
        let locked = self.locked.lock().unwrap().clone();
        list.windows()
            .into_iter()
            .flat_map(|w| {
                // A locked window's incognito tabs stay out of sight until it opens again.
                let hide = locked.contains(&w);
                list.list(w)
                    .into_iter()
                    .filter(move |t| (from_incognito || !t.incognito) && !(hide && t.incognito))
                    .map(move |t| TabHit {
                        window: w,
                        id: t.id,
                        title: t.title,
                        url: t.url,
                        favicon: t.favicon,
                        incognito: t.incognito,
                    })
            })
            .collect()
    }

    /// Shows tab `id` in its window and brings that window forward (not under e2e on the Mac,
    /// which never takes the focus).
    pub fn reveal(&self, app: &AppHandle, id: u32) {
        let Some(w) = self.window_of(id) else {
            return;
        };
        self.activate(app, id);
        self.set_focused(w);
        if !window::hide_windows()
            && let Some(win) = app.get_window(&window::label(w))
        {
            let _ = win.unminimize();
            let _ = win.set_focus();
        }
    }

    /// Recent tabs: tab `id` (showing the screen) goes to closed tab `seq`, which leaves the list.
    pub fn open_closed(&self, app: &AppHandle, id: u32, seq: u32) -> Result<(), String> {
        let c = self
            .closed
            .lock()
            .unwrap()
            .take(seq)
            .ok_or("no such closed tab")?;
        self.closed_changed(app);
        self.navigate(app, id, &c.url)
    }

    pub fn eval(&self, app: &AppHandle, id: u32, js: &str) -> Result<(), String> {
        crate::engine::run(&self.webview(app, id)?, js)
    }

    /// Reload; on a status page, the address that did not load (the webview has the page before).
    pub fn reload(&self, app: &AppHandle, id: u32) -> Result<(), String> {
        if let Some(p) = self.tab(id).and_then(|t| t.problem) {
            return self.load_again(app, id, &p.url);
        }
        // Simplified view: its document again (the engines would reload the page or nothing).
        if self.reading.lock().unwrap().contains_key(&id) {
            return self.reader_text(app, id, 0);
        }
        self.webview(app, id)?.reload().map_err(|e| e.to_string())
    }

    /// `js` in tab `id`'s page, unless the tab shows a screen: its webview only rests there.
    fn page_eval(&self, app: &AppHandle, id: u32, js: &str) -> Result<(), String> {
        match self.tab(id) {
            Some(t) if screens::parse(&t.url).is_none() => self.eval(app, id, js),
            _ => Ok(()),
        }
    }

    /// Back or forward in tab `id`'s history, unless the tab shows a screen: going back would
    /// load the page before it unseen.
    fn step(&self, app: &AppHandle, id: u32, back: bool) -> Result<(), String> {
        match self.tab(id) {
            Some(t) if screens::parse(&t.url).is_none() => {
                crate::engine::step(&self.webview(app, id)?, back)
            }
            _ => Ok(()),
        }
    }

    /// Back; in simplified view, the page it simplified.
    pub fn back(&self, app: &AppHandle, id: u32) -> Result<(), String> {
        if self.reading.lock().unwrap().contains_key(&id) {
            return self.close_reader(app, id);
        }
        self.step(app, id, true)
    }

    /// The article tab `id` shows in simplified view, for read aloud.
    pub fn reading_article(&self, id: u32) -> Option<crate::reader::Article> {
        self.reading
            .lock()
            .unwrap()
            .get(&id)
            .map(|r| r.article.clone())
    }

    /// Show simplified view (P2 Task 10): Readability runs in tab `id`'s page; its article shows
    /// in the page webview as a document of its own, or a note says the page has none.
    pub fn show_reader(&self, app: &AppHandle, id: u32) -> Result<(), String> {
        let page = self
            .tab(id)
            .filter(|t| is_web(&t.url) && t.problem.is_none() && !t.reader)
            .map(|t| t.url)
            .ok_or("not a web page")?;
        let a = app.clone();
        crate::engine::ask(
            &self.webview(app, id)?,
            crate::reader::script(),
            move |answer| {
                let article = crate::reader::parse_result(&answer);
                let (inner, page) = (a.clone(), page.clone());
                let _ = a.run_on_main_thread(move || {
                    let tabs = tabs(&inner);
                    // Only while the tab still shows that page.
                    if !tabs.tab(id).is_some_and(|t| t.url == page && !t.reader) {
                        return;
                    }
                    let shown = match article {
                        Some(article) => tabs.load_reader(&inner, id, page, article).is_ok(),
                        None => false,
                    };
                    if !shown && let Some(w) = tabs.window_of(id) {
                        crate::menu::note(
                            &inner,
                            w,
                            crate::i18n::tr("this_page_can_t_be_simplified"),
                        );
                    }
                });
            },
        )
    }

    /// Simplified view on or off (the omnibox's reader icon).
    pub fn toggle_reader(&self, app: &AppHandle, id: u32) -> Result<(), String> {
        if self.tab(id).is_some_and(|t| t.reader) {
            self.close_reader(app, id)
        } else {
            self.show_reader(app, id)
        }
    }

    /// The reader document for `article` from `url`, at the reader's text size.
    fn load_reader(
        &self,
        app: &AppHandle,
        id: u32,
        url: String,
        article: crate::reader::Article,
    ) -> Result<(), String> {
        let html = crate::reader::document(&article, &url, READER_SIZE.load(Ordering::Relaxed));
        let webview = self.webview(app, id)?;
        self.reading.lock().unwrap().insert(
            id,
            Reading {
                url: url.clone(),
                article,
                step: Step::Asked,
            },
        );
        self.set(app, id, |t| {
            t.reader = true;
            t.readerable = true;
        });
        let shown = app.state::<Shell>().engine.load_html(&webview, &html, &url);
        if shown.is_err() {
            self.reading.lock().unwrap().remove(&id);
            self.set(app, id, |t| t.reader = false);
        }
        shown
    }

    /// Close simplified view: the page again, from its address.
    pub fn close_reader(&self, app: &AppHandle, id: u32) -> Result<(), String> {
        let Some(r) = self.reading.lock().unwrap().remove(&id) else {
            return Ok(());
        };
        self.set(app, id, |t| t.reader = false);
        let target: Url = r.url.parse().map_err(|e| format!("{}: {e}", r.url))?;
        self.load(app, id, &target)
    }

    /// Smaller (`by` -1) or larger (1) text in simplified view, 0 for the same: the document
    /// again at that size.
    pub fn reader_text(&self, app: &AppHandle, id: u32, by: i32) -> Result<(), String> {
        let size = crate::reader::step(READER_SIZE.load(Ordering::Relaxed), by);
        READER_SIZE.store(size, Ordering::Relaxed);
        let found = self
            .reading
            .lock()
            .unwrap()
            .get(&id)
            .map(|r| (r.url.clone(), r.article.clone()));
        match found {
            Some((url, article)) => self.load_reader(app, id, url, article),
            None => Ok(()),
        }
    }

    /// A load event of tab `id` (`finished` or started) at `url`: true when it is the reader
    /// document's own. Another page ends simplified view.
    fn reader_event(&self, id: u32, url: &str, finished: bool) -> bool {
        let mut reading = self.reading.lock().unwrap();
        let Some(r) = reading.get_mut(&id) else {
            return false;
        };
        let own = r.event(url, finished, cfg!(windows));
        if own == Some(false) {
            reading.remove(&id);
        }
        own == Some(true)
    }

    pub fn forward(&self, app: &AppHandle, id: u32) -> Result<(), String> {
        self.step(app, id, false)
    }

    /// The new tab page in tab `id`: the chrome draws it over a blank page, and the page before
    /// stays in the tab's history.
    pub fn show_new_tab_page(&self, app: &AppHandle, id: u32) -> Result<(), String> {
        self.load_again(app, id, "about:blank")
    }

    /// Home (⌂, ⌘⇧H): the homepage in tab `id`, or the new tab page when Settings has none. The
    /// page before stays in the tab's history, so Back returns to it.
    pub fn go_home(&self, app: &AppHandle, id: u32) -> Result<(), String> {
        let home = ct_core::api::settings::get_settings().map_or(String::new(), |s| s.homepage);
        if home.is_empty() {
            self.show_new_tab_page(app, id)
        } else {
            self.navigate(app, id, &home)
        }
    }

    /// The page tab `id` finished at `url` with error `status`: when it shows nothing, the status
    /// page shows instead (Android `EMPTY_PAGE_JS`).
    fn check_empty(&self, app: &AppHandle, webview: &Webview, id: u32, url: &str, status: u16) {
        let (a, url) = (app.clone(), url.to_string());
        let _ = crate::engine::ask(webview, problem::EMPTY_PAGE_JS, move |empty| {
            if empty.trim() != "true" {
                return;
            }
            let (inner, url) = (a.clone(), url.clone());
            let _ = a.run_on_main_thread(move || {
                let tabs = tabs(&inner);
                // Only while the tab still shows that page.
                if tabs
                    .tab(id)
                    .is_some_and(|t| t.url == url && t.problem.is_none())
                {
                    let p = Problem::new(
                        problem::from_http(status),
                        url,
                        Some(format!("HTTP {status}")),
                    );
                    tabs.problem(&inner, id, p);
                }
            });
        });
    }

    pub fn stop(&self, app: &AppHandle, id: u32) -> Result<(), String> {
        self.page_eval(app, id, "window.stop()")
    }

    /// A web page shows in tab `id` (not a screen, the blocked page or a blank tab).
    fn shows_page(&self, id: u32) -> bool {
        self.tab(id)
            .is_some_and(|t| is_web(&t.url) && t.problem.is_none())
    }

    /// Find in page (Task 3 of the week 35 plan): runs the find script in tab `id` and hands its
    /// answer to `done`; a tab without a web page answers no matches at once.
    pub fn find(
        &self,
        app: &AppHandle,
        id: u32,
        action: &str,
        query: &str,
        done: impl FnOnce(pagekit::Found) + Send + 'static,
    ) -> Result<(), String> {
        if !self.shows_page(id) {
            done(pagekit::Found::default());
            return Ok(());
        }
        // Tauri takes an Fn; the answer comes once.
        let done = Mutex::new(Some(done));
        crate::engine::ask(
            &self.webview(app, id)?,
            pagekit::find_script(action, query),
            move |answer| {
                if let Some(done) = done.lock().unwrap().take() {
                    done(pagekit::found(&answer));
                }
            },
        )
    }

    /// Print: the OS's print panel for tab `id`'s page. In e2e the panel (modal) is not opened;
    /// the tab is noted instead.
    pub fn print(&self, app: &AppHandle, id: u32) -> Result<(), String> {
        if !self.shows_page(id) {
            return Ok(());
        }
        if window::checking() {
            PRINTED.lock().unwrap().push(id);
            return Ok(());
        }
        crate::engine::print(&self.webview(app, id)?)
    }

    pub fn zoom_of(&self, id: u32) -> u32 {
        self.zoom
            .lock()
            .unwrap()
            .get(&id)
            .copied()
            .unwrap_or_else(default_zoom)
    }

    /// Tab `id`'s page at its zoom (Task 4 of the week 35 plan).
    fn apply_zoom(&self, app: &AppHandle, id: u32) {
        if let Some(webview) = app.get_webview(&label(id)) {
            let _ = webview.set_zoom(f64::from(self.zoom_of(id)) / 100.0);
        }
    }

    /// The new zoom of a web tab, shown as a note in its window ("115%").
    fn zoomed(&self, app: &AppHandle, id: u32) {
        self.apply_zoom(app, id);
        if let Some(w) = self.window_of(id) {
            let text = crate::i18n::tr_args("x_percent", &[&self.zoom_of(id).to_string()]);
            crate::menu::note(app, w, text);
        }
    }

    /// Zoom in or out: the next Text size up or down, for this tab only.
    pub fn zoom_by(&self, app: &AppHandle, id: u32, up: bool) {
        if !self.shows_page(id) {
            return;
        }
        let next = crate::zoom::step(self.zoom_of(id), up);
        self.zoom.lock().unwrap().insert(id, next);
        self.set(app, id, |t| t.zoom = next);
        self.zoomed(app, id);
    }

    /// Actual size: the tab follows the default again.
    pub fn zoom_reset(&self, app: &AppHandle, id: u32) {
        if !self.shows_page(id) {
            return;
        }
        self.zoom.lock().unwrap().remove(&id);
        self.set(app, id, |t| t.zoom = 0);
        self.zoomed(app, id);
    }

    /// The default changed: every tab nobody zoomed takes it.
    pub fn apply_default_zoom(&self, app: &AppHandle) {
        let ids: Vec<u32> = {
            let list = self.list.lock().unwrap();
            list.windows()
                .into_iter()
                .flat_map(|w| list.list(w))
                .map(|t| t.id)
                .collect()
        };
        let own = self.zoom.lock().unwrap().clone();
        for id in ids.into_iter().filter(|id| !own.contains_key(id)) {
            self.apply_zoom(app, id);
        }
    }

    /// The settings were saved or the network changed: engines that hold the scripts for every
    /// frame per tab take the new ones (`Engine::privacy_changed`).
    pub fn privacy_changed(&self, app: &AppHandle) {
        let ids: Vec<u32> = {
            let list = self.list.lock().unwrap();
            list.windows()
                .into_iter()
                .flat_map(|w| list.list(w))
                .map(|t| t.id)
                .collect()
        };
        let shell = app.state::<Shell>();
        for id in ids {
            if let Some(webview) = app.get_webview(&label(id)) {
                shell.engine.privacy_changed(&webview, id);
            }
        }
    }

    /// Move tab left or right (`delta` places) in its window's strip; at either end it stays.
    pub fn move_by(&self, app: &AppHandle, id: u32, delta: isize) {
        let Some(w) = self.window_of(id) else {
            return;
        };
        let ids: Vec<u32> = self
            .list
            .lock()
            .unwrap()
            .list(w)
            .iter()
            .map(|t| t.id)
            .collect();
        let Some(at) = ids.iter().position(|&i| i == id) else {
            return;
        };
        let to = at as isize + delta;
        if to < 0 || to >= ids.len() as isize {
            return;
        }
        self.move_tab(app, id, to as usize);
    }

    /// After a resize of window `n`: the chrome keeps its height, the tabs take the rest.
    pub fn relayout(&self, app: &AppHandle, n: u32) {
        let Some(window) = app.get_window(&window::label(n)) else {
            return;
        };
        let scale = window.scale_factor().unwrap_or(1.0);
        let Ok(size) = window.inner_size().map(|s| s.to_logical::<f64>(scale)) else {
            return;
        };
        let (x, y, w, h) = layout::page_bounds(size.width, size.height);
        let full = self
            .view
            .lock()
            .unwrap()
            .get(&n)
            .is_some_and(|&(_, full)| full);
        if let Some(chrome) = app.get_webview(&window::chrome(n)) {
            let _ = chrome.set_size(LogicalSize::new(
                w,
                layout::chrome_height(size.height, full),
            ));
        }
        for t in self.list.lock().unwrap().list(n) {
            if let Some(webview) = app.get_webview(&label(t.id)) {
                let _ = webview.set_position(LogicalPosition::new(x, y));
                let _ = webview.set_size(LogicalSize::new(w, h));
            }
        }
    }
}

/// Whether the page at `url` is a web page of `site` (its registrable domain); `None` is any site.
fn on_site(url: &str, site: Option<&str>) -> bool {
    crate::web_host(url).is_some()
        && site.is_none_or(|s| ct_core::domain::url::registrable_domain(url).as_deref() == Some(s))
}

#[cfg(test)]
mod tests {
    use super::{Reading, Step, on_site, titles_history};

    #[test]
    fn simplified_views_own_title_stays_out_of_history() {
        let page = crate::tablist::TabInfo {
            id: 1,
            url: "https://example.com/a".into(),
            title: "A".into(),
            loading: false,
            incognito: false,
            can_back: false,
            can_forward: false,
            blocked: 0,
            trackers: 0,
            problem: None,
            site_enabled: true,
            favicon: String::new(),
            audible: false,
            zoom: 0,
            offline: false,
            reader: false,
            readerable: true,
            group: None,
        };
        assert!(titles_history(&page));
        // Its document's blank title at load took the page's row out of a title search for a
        // moment (amd64 runner, 28 December 2026).
        let reading = crate::tablist::TabInfo {
            reader: true,
            ..page.clone()
        };
        assert!(!titles_history(&reading));
        let private = crate::tablist::TabInfo {
            incognito: true,
            ..page.clone()
        };
        assert!(!titles_history(&private));
        let screen = crate::tablist::TabInfo {
            url: "ctbrowser://settings".into(),
            ..page
        };
        assert!(!titles_history(&screen));
    }

    const PAGE: &str = "https://example.com/a";
    const BLANK: &str = "about:blank";

    /// What each load event ("+" started, "-" ended, then its address) is to a tab whose reader
    /// document was just asked for.
    fn events(webview2: bool, list: &[&str]) -> (Vec<Option<bool>>, Step) {
        let article = crate::reader::Article {
            title: "A".into(),
            byline: String::new(),
            site: String::new(),
            html: String::new(),
            lang: String::new(),
            rtl: false,
        };
        let url = PAGE.to_string();
        let mut r = Reading {
            url,
            article,
            step: Step::Asked,
        };
        let got = list
            .iter()
            .map(|e| r.event(&e[1..], e.starts_with('-'), webview2));
        (got.collect(), r.step)
    }

    #[test]
    fn a_webkit_reader_document_keeps_the_tab_in_simplified_view() {
        let own = Some(true);
        let base = format!("+{PAGE}#part");
        // The page before ends after its reader document was asked for.
        let got = events(
            false,
            &["-https://example.com/a", &base, "-https://example.com/a"],
        );
        assert_eq!(got, (vec![own, own, own], Step::Shown));
        // A link pressed while the document's pictures still load, and a page after it is shown.
        let got = events(false, &["+https://example.com/a", "+https://example.com/b"]);
        assert_eq!(got.0, [own, Some(false)]);
        let got = events(
            false,
            &["+https://example.com/a", "-https://example.com/a", &base],
        );
        assert_eq!(got.0, [own, own, Some(false)]);
    }

    #[test]
    fn a_webview2_reader_document_keeps_the_tab_in_simplified_view() {
        let (own, start, end) = (Some(true), format!("+{BLANK}"), format!("-{BLANK}"));
        // Text size pressed again: the document before ends after the new one was asked for.
        let got = events(true, &[&end, &start, &end]);
        assert_eq!(got, (vec![own, own, own], Step::Shown));
        // Pressed twice quickly: the document before starts and ends late.
        let got = events(true, &[&start, &end, &start, &end]);
        assert_eq!(got, (vec![own; 4], Step::Shown));
        // The page before ends late, and a link leaves for another page.
        let got = events(
            true,
            &["-https://example.com/a", &start, "+https://example.com/b"],
        );
        assert_eq!(got.0, [None, own, Some(false)]);
    }

    #[test]
    fn only_the_site_s_pages_reload() {
        assert!(on_site("https://news.bbc.co.uk/x", Some("bbc.co.uk")));
        assert!(on_site("http://bbc.co.uk/", Some("bbc.co.uk")));
        assert!(!on_site("https://bbc.com/", Some("bbc.co.uk")));
        assert!(!on_site("https://notbbc.co.uk/", Some("bbc.co.uk")));
        assert!(on_site("http://a.example/", None));
        assert!(!on_site(
            "ctbrowser://site-settings/bbc.co.uk",
            Some("bbc.co.uk")
        ));
        assert!(!on_site("about:blank", None));
    }
}
