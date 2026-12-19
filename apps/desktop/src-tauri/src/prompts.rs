//! Sheets a page asks for (docs/superpowers/plans/2026-12-09-desktop-p2-page.md, Task 6): the
//! engine's request waits here while the overlay shows the sheet in the tab's window, and gets
//! one answer — the person's, or Dismissed when the sheet goes (Cancel, Escape, another overlay,
//! tab switch or close). A tab in the background is answered Dismissed at once, and a second
//! request from a tab dismisses its first.
use std::sync::Mutex;

use ct_core::domain::model::{PermissionState, SitePermission};
use tauri::{AppHandle, Emitter, EventTarget, Manager};

pub enum Answer {
    Dismissed,
    Value(serde_json::Value),
}

pub type Reply = Box<dyn FnOnce(Answer) + Send>;

struct Pending {
    id: u64,
    tab: u32,
    window: u32,
    reply: Reply,
}

/// What `Book::ask` decided: the request's id, whether to show its sheet, and the requests it
/// dismissed (the tab's earlier one, or itself for a tab in the background).
struct Asked {
    id: u64,
    show: bool,
    dismissed: Vec<Reply>,
}

#[derive(Default)]
struct Book {
    next: u64,
    pending: Vec<Pending>,
}

impl Book {
    fn ask(&mut self, tab: u32, window: u32, active: bool, reply: Reply) -> Asked {
        self.next += 1;
        let id = self.next;
        let mut dismissed = self.take(|p| p.tab == tab);
        if !active {
            dismissed.push(reply);
            return Asked {
                id,
                show: false,
                dismissed,
            };
        }
        self.pending.push(Pending {
            id,
            tab,
            window,
            reply,
        });
        Asked {
            id,
            show: true,
            dismissed,
        }
    }

    fn answer(&mut self, id: u64) -> Option<Reply> {
        let i = self.pending.iter().position(|p| p.id == id)?;
        Some(self.pending.remove(i).reply)
    }

    fn take(&mut self, mut which: impl FnMut(&Pending) -> bool) -> Vec<Reply> {
        let (gone, kept) = std::mem::take(&mut self.pending)
            .into_iter()
            .partition(|p| which(p));
        self.pending = kept;
        gone.into_iter().map(|p: Pending| p.reply).collect()
    }
}

static BOOK: Mutex<Book> = Mutex::new(Book {
    next: 0,
    pending: Vec::new(),
});

fn dismiss(replies: Vec<Reply>) {
    for reply in replies {
        reply(Answer::Dismissed);
    }
}

/// The overlay kinds that are sheets a page waits on (the chrome shows them for `prompt`).
pub fn is_sheet(kind: &str) -> bool {
    matches!(kind, "signin" | "permission" | "app")
}

/// Tab `tab` asks for sheet `kind` with `data` (main thread). Its window's chrome places the
/// sheet in the overlay (`prompt` event, then `overlay_show`); `reply` gets the one answer.
pub fn ask(app: &AppHandle, tab: u32, kind: &str, data: serde_json::Value, reply: Reply) -> u64 {
    let tabs = app.state::<crate::tabs::Tabs>();
    let window = tabs.window_of(tab);
    let active = window.is_some() && tabs.is_active(tab);
    let asked = BOOK
        .lock()
        .unwrap()
        .ask(tab, window.unwrap_or(0), active, reply);
    dismiss(asked.dismissed);
    if let (true, Some(w)) = (asked.show, window) {
        let _ = app.emit_to(
            EventTarget::webview(crate::window::chrome(w)),
            "prompt",
            serde_json::json!({ "id": asked.id, "kind": kind, "data": data }),
        );
    }
    asked.id
}

/// The person answered sheet `id` (main thread).
pub fn answer(id: u64, value: serde_json::Value) {
    let reply = BOOK.lock().unwrap().answer(id);
    if let Some(reply) = reply {
        reply(Answer::Value(value));
    }
}

/// Whether tab `tab` waits on a sheet (Tabs kept in memory keeps its webview).
pub fn has_sheet(tab: u32) -> bool {
    BOOK.lock().unwrap().pending.iter().any(|p| p.tab == tab)
}

/// Tab `tab`'s sheet goes (closed, moved): Dismissed. Whether there was one.
pub fn dismiss_tab(tab: u32) -> bool {
    let gone = BOOK.lock().unwrap().take(|p| p.tab == tab);
    let any = !gone.is_empty();
    dismiss(gone);
    any
}

/// Window `window`'s sheet goes (its overlay hid, another tab shows): Dismissed.
pub fn dismiss_window(window: u32) {
    let gone = BOOK.lock().unwrap().take(|p| p.window == window);
    dismiss(gone);
}

/// An engine object that is only touched on the main thread, carried through `Reply` (which is
/// Send). Prompts' replies run on the main thread: engine callbacks, `on_main` commands, the
/// overlay and tab changes.
pub struct OnMain<T>(T);

unsafe impl<T> Send for OnMain<T> {}

impl<T> OnMain<T> {
    pub fn new(value: T) -> Self {
        Self(value)
    }

    pub fn into_inner(self) -> T {
        #[cfg(target_os = "macos")]
        assert!(
            objc2::MainThreadMarker::new().is_some(),
            "a prompt's reply off the main thread"
        );
        self.0
    }
}

/// The sign-in sheet's answer: user name and password, or None.
pub fn credentials(answer: Answer) -> Option<(String, String)> {
    let Answer::Value(v) = answer else {
        return None;
    };
    let user = v.get("user")?.as_str()?.to_string();
    let password = v.get("password")?.as_str()?.to_string();
    Some((user, password))
}

/// What a page's camera, microphone or location request gets (P2 Task 7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Grant,
    Deny,
    Ask,
}

/// Android `PermissionBroker.decide`: a stored Block wins; all allowed grants; otherwise the tab
/// in view asks and a tab behind is refused. Incognito keeps Block but asks where normal tabs
/// allowed.
pub fn permission_decision(states: &[PermissionState], incognito: bool, active: bool) -> Decision {
    let states = states.iter().map(|s| match s {
        PermissionState::Allow if incognito => PermissionState::Default,
        s => *s,
    });
    let states: Vec<_> = states.collect();
    if states.contains(&PermissionState::Block) {
        Decision::Deny
    } else if states.iter().all(|s| *s == PermissionState::Allow) {
        Decision::Grant
    } else if active {
        Decision::Ask
    } else {
        Decision::Deny
    }
}

/// Pages on https or on this computer, where browsers offer these features at all.
pub fn may_ask(origin: &str) -> bool {
    let Ok(url) = url::Url::parse(origin) else {
        return false;
    };
    match url.scheme() {
        "https" => true,
        "http" => matches!(url.host_str(), Some("localhost" | "127.0.0.1")),
        _ => false,
    }
}

/// A page address's origin, `scheme://host[:port]`, for engines that give only the page's
/// address; None for one with no host (about:blank).
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub fn page_origin(url: &str) -> Option<String> {
    let url = url::Url::parse(url).ok()?;
    url.host_str()?;
    Some(url.origin().ascii_serialization())
}

/// The sheet's "your …" words, as a name the chrome turns into text.
fn wanted_name(wanted: &[SitePermission]) -> &'static str {
    let has = |p| wanted.contains(&p);
    if has(SitePermission::Location) {
        "location"
    } else if has(SitePermission::Camera) && has(SitePermission::Microphone) {
        "camera_and_microphone"
    } else if has(SitePermission::Camera) {
        "camera"
    } else {
        "microphone"
    }
}

/// The answer becomes the site's setting, for what had none yet; normal tabs only.
fn remember(
    origin: &str,
    wanted: &[SitePermission],
    states: &[PermissionState],
    incognito: bool,
    allow: Option<bool>,
    mut save: impl FnMut(&str, SitePermission, PermissionState),
) {
    let (false, Some(allow)) = (incognito, allow) else {
        return;
    };
    let state = if allow {
        PermissionState::Allow
    } else {
        PermissionState::Block
    };
    for (p, s) in wanted.iter().zip(states) {
        if *s == PermissionState::Default {
            save(origin, *p, state);
        }
    }
}

type Done = Box<dyn FnOnce(bool) + Send>;

/// A permission sheet that waits, so that a request from the same tab and site joins it.
struct Waiting {
    key: u64,
    prompt: u64,
    tab: u32,
    origin: String,
    /// The profile that was asked: the answer is a site setting of it, never of one opened since.
    profile: String,
    incognito: bool,
    wanted: Vec<SitePermission>,
    states: Vec<PermissionState>,
    done: Vec<Done>,
}

static WAITING: Mutex<Vec<Waiting>> = Mutex::new(Vec::new());

/// What a waiting sheet asks for once a second request joins it: each permission once, with its
/// setting.
fn join(
    (mut wanted, mut states): (Vec<SitePermission>, Vec<PermissionState>),
    (more, more_states): (Vec<SitePermission>, Vec<PermissionState>),
) -> (Vec<SitePermission>, Vec<PermissionState>) {
    for (p, s) in more.into_iter().zip(more_states) {
        if !wanted.contains(&p) {
            wanted.push(p);
            states.push(s);
        }
    }
    (wanted, states)
}

/// Tab `tab`'s page at `origin` wants `wanted` (main thread): the site's setting decides, or the
/// sheet asks. `done` gets whether the page may have it.
pub fn ask_permission(
    app: &AppHandle,
    tab: u32,
    origin: &str,
    wanted: Vec<SitePermission>,
    done: Done,
) {
    if wanted.is_empty() || !may_ask(origin) {
        return done(false);
    }
    let tabs = app.state::<crate::tabs::Tabs>();
    let incognito = tabs.tab(tab).is_some_and(|t| t.incognito);
    let active = tabs.is_active(tab);
    let states: Vec<_> = wanted
        .iter()
        .map(|p| ct_core::api::sites::site_permission(origin.to_string(), *p))
        .collect();
    match permission_decision(&states, incognito, active) {
        Decision::Grant => done(true),
        Decision::Deny => done(false),
        Decision::Ask => {
            // WebView2 asks for the camera and the microphone of one call one at a time: the
            // second joins the sheet that waits, which then asks for both.
            let earlier = {
                let mut waiting = WAITING.lock().unwrap();
                let i = waiting
                    .iter()
                    .position(|w| w.tab == tab && w.origin == origin);
                i.map(|i| waiting.remove(i))
            };
            let (wanted, states, mut all) = match earlier {
                Some(e) => {
                    // Its sheet goes without an answer: this one replaces it.
                    drop(BOOK.lock().unwrap().take(|p| p.id == e.prompt));
                    let (w, s) = join((e.wanted, e.states), (wanted, states));
                    (w, s, e.done)
                }
                None => (wanted, states, Vec::new()),
            };
            all.push(done);
            let data = serde_json::json!({
                "site": crate::web_host(origin).unwrap_or_else(|| origin.to_string()),
                "wanted": wanted_name(&wanted),
                "incognito": incognito,
            });
            let key = {
                let mut book = BOOK.lock().unwrap();
                book.next += 1;
                book.next
            };
            WAITING.lock().unwrap().push(Waiting {
                key,
                prompt: 0,
                tab,
                origin: origin.to_string(),
                profile: crate::tabs::profile_of(tab),
                incognito,
                wanted,
                states,
                done: all,
            });
            let prompt = ask(
                app,
                tab,
                "permission",
                data,
                Box::new(move |answer| finish(key, answer)),
            );
            if let Some(w) = WAITING.lock().unwrap().iter_mut().find(|w| w.key == key) {
                w.prompt = prompt;
            }
        }
    }
}

/// Sheet `key` was answered or dismissed: the answer is saved (normal tabs) and every request
/// that waited on it gets it.
fn finish(key: u64, answer: Answer) {
    let waited = {
        let mut waiting = WAITING.lock().unwrap();
        let i = waiting.iter().position(|w| w.key == key);
        i.map(|i| waiting.remove(i))
    };
    let Some(w) = waited else { return };
    let allow = match answer {
        Answer::Value(v) => v.as_bool(),
        Answer::Dismissed => None,
    };
    let mut saves = Vec::new();
    remember(
        &w.origin,
        &w.wanted,
        &w.states,
        w.incognito,
        allow,
        |o, p, s| saves.push((o.to_string(), p, s)),
    );
    if !saves.is_empty() {
        // SQLite off the main thread.
        std::thread::spawn(move || {
            crate::profiles::while_active(&w.profile, || {
                for (o, p, s) in saves {
                    let _ = ct_core::api::sites::set_site_permission(o, p, s);
                }
            })
        });
    }
    for done in w.done {
        done(allow == Some(true));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    type Log = Arc<Mutex<Vec<String>>>;

    fn reply(log: &Log, name: &'static str) -> Reply {
        let log = log.clone();
        Box::new(move |a| {
            let what = match a {
                Answer::Dismissed => "dismissed".to_string(),
                Answer::Value(v) => v.to_string(),
            };
            log.lock().unwrap().push(format!("{name} {what}"));
        })
    }

    fn run(replies: Vec<Reply>) {
        dismiss(replies);
    }

    #[test]
    fn second_request_dismisses_the_first() {
        let log = Log::default();
        let mut book = Book::default();
        let first = book.ask(1, 10, true, reply(&log, "a"));
        run(first.dismissed);
        let second = book.ask(1, 10, true, reply(&log, "b"));
        assert!(second.show);
        assert_ne!(first.id, second.id);
        run(second.dismissed);
        assert_eq!(*log.lock().unwrap(), ["a dismissed"]);
        assert!(book.answer(first.id).is_none());
        assert!(book.answer(second.id).is_some());
    }

    #[test]
    fn background_tab_is_dismissed_at_once() {
        let log = Log::default();
        let mut book = Book::default();
        let asked = book.ask(2, 10, false, reply(&log, "a"));
        assert!(!asked.show);
        run(asked.dismissed);
        assert_eq!(*log.lock().unwrap(), ["a dismissed"]);
        assert!(book.pending.is_empty());
    }

    #[test]
    fn answer_reaches_only_its_request() {
        let log = Log::default();
        let mut book = Book::default();
        let a = book.ask(1, 10, true, reply(&log, "a"));
        let _b = book.ask(2, 20, true, reply(&log, "b"));
        book.answer(a.id).unwrap()(Answer::Value(serde_json::json!({"user": "u"})));
        assert_eq!(*log.lock().unwrap(), [r#"a {"user":"u"}"#]);
        assert_eq!(book.pending.len(), 1);
    }

    #[test]
    fn dismiss_tab_answers_dismissed() {
        let log = Log::default();
        let mut book = Book::default();
        let _a = book.ask(1, 10, true, reply(&log, "a"));
        let _b = book.ask(2, 10, true, reply(&log, "b"));
        run(book.take(|p| p.tab == 1));
        assert_eq!(*log.lock().unwrap(), ["a dismissed"]);
        // The window's sheet goes: the other tab's request too.
        run(book.take(|p| p.window == 10));
        assert_eq!(*log.lock().unwrap(), ["a dismissed", "b dismissed"]);
    }

    #[test]
    fn credentials_from_the_sheet() {
        let v = serde_json::json!({"user": "ct", "password": "pw"});
        assert_eq!(
            credentials(Answer::Value(v)),
            Some(("ct".into(), "pw".into()))
        );
        assert_eq!(credentials(Answer::Dismissed), None);
        assert_eq!(credentials(Answer::Value(serde_json::json!(null))), None);
    }

    use ct_core::domain::model::{PermissionState as S, SitePermission as P};

    #[test]
    fn stored_block_denies() {
        assert_eq!(
            permission_decision(&[S::Block], false, true),
            Decision::Deny
        );
        assert_eq!(
            permission_decision(&[S::Allow, S::Block], false, true),
            Decision::Deny
        );
        // Incognito keeps a site's Block.
        assert_eq!(permission_decision(&[S::Block], true, true), Decision::Deny);
    }

    #[test]
    fn stored_allow_grants() {
        assert_eq!(
            permission_decision(&[S::Allow, S::Allow], false, true),
            Decision::Grant
        );
        // No sheet is needed, so a tab behind may have it too.
        assert_eq!(
            permission_decision(&[S::Allow], false, false),
            Decision::Grant
        );
    }

    #[test]
    fn incognito_asks_where_normal_allowed() {
        assert_eq!(permission_decision(&[S::Allow], true, true), Decision::Ask);
        assert_eq!(
            permission_decision(&[S::Allow], true, false),
            Decision::Deny
        );
    }

    #[test]
    fn background_tab_is_denied() {
        assert_eq!(
            permission_decision(&[S::Default], false, false),
            Decision::Deny
        );
    }

    #[test]
    fn default_asks() {
        assert_eq!(
            permission_decision(&[S::Default, S::Allow], false, true),
            Decision::Ask
        );
    }

    #[test]
    fn answer_saved_only_for_normal_tabs() {
        let wanted = [P::Camera, P::Microphone];
        let states = [S::Default, S::Allow];
        let saved = |incognito, allow| {
            let mut out = Vec::new();
            remember(
                "https://a.example",
                &wanted,
                &states,
                incognito,
                allow,
                |o, p, s| out.push((o.to_string(), p, s)),
            );
            out
        };
        // Only what had no setting yet takes the answer.
        assert_eq!(
            saved(false, Some(false)),
            [("https://a.example".to_string(), P::Camera, S::Block)]
        );
        assert_eq!(
            saved(false, Some(true)),
            [("https://a.example".to_string(), P::Camera, S::Allow)]
        );
        assert!(saved(true, Some(true)).is_empty());
        // Closed without an answer: nothing is saved.
        assert!(saved(false, None).is_empty());
    }

    #[test]
    fn only_secure_origins_ask() {
        assert!(may_ask("https://meet.example"));
        assert!(may_ask("http://localhost:3000"));
        assert!(may_ask("http://127.0.0.1:8080"));
        assert!(may_ask("http://localhost"));
        assert!(!may_ask("http://example.com"));
        assert!(!may_ask("http://localhost.evil.example"));
        assert!(!may_ask("http://127.0.0.1.evil.example"));
        assert!(!may_ask("file:///tmp/x.html"));
        assert!(!may_ask(""));
    }

    #[test]
    fn camera_then_microphone_share_one_sheet() {
        let (wanted, states) = join(
            (vec![P::Camera], vec![S::Default]),
            (vec![P::Microphone, P::Camera], vec![S::Allow, S::Default]),
        );
        assert_eq!(wanted, [P::Camera, P::Microphone]);
        assert_eq!(states, [S::Default, S::Allow]);
        assert_eq!(wanted_name(&wanted), "camera_and_microphone");
    }

    #[test]
    fn origin_of_a_page() {
        assert_eq!(
            page_origin("https://a.example:8443/x?y#z").as_deref(),
            Some("https://a.example:8443")
        );
        assert_eq!(
            page_origin("http://127.0.0.1:5000/media.html").as_deref(),
            Some("http://127.0.0.1:5000")
        );
        assert_eq!(
            page_origin("https://a.example/").as_deref(),
            Some("https://a.example")
        );
        assert_eq!(page_origin("about:blank"), None);
        assert_eq!(page_origin(""), None);
    }

    #[test]
    fn sheet_names_what_is_wanted() {
        assert_eq!(
            wanted_name(&[P::Camera, P::Microphone]),
            "camera_and_microphone"
        );
        assert_eq!(
            wanted_name(&[P::Microphone, P::Camera]),
            "camera_and_microphone"
        );
        assert_eq!(wanted_name(&[P::Camera]), "camera");
        assert_eq!(wanted_name(&[P::Microphone]), "microphone");
        assert_eq!(wanted_name(&[P::Location]), "location");
    }
}
