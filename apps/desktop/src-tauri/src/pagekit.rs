//! What a page gets from the browser, the same on every engine (docs/superpowers/plans/
//! 2026-12-08-desktop-blocking.md): document-start scripts for a main-frame navigation, the
//! decision about that navigation, and the answers to the page's `ct` messages.

use std::collections::HashSet;
use std::sync::Mutex;

use ct_core::api::adblock;
use ct_core::domain::model::{RequestInfo, Verdict};
use serde::Deserialize;
use tauri::Url;

/// The cosmetic script shared with Android and iOS (docs/09 §3.5).
const GENERIC_HIDE: &str = include_str!("../../../android/app/src/main/assets/js/generic_hide.js");
/// iOS Shield.script, posting through `__ctPost` (docs/09 §3.8).
const SHIELD: &str = include_str!("pagekit/shield.js");
/// Asks for the host's CSS, scriptlets and procedural rules when no host script ran (a redirect
/// to another host); `__CT_RUNNER__` becomes the core's procedural runner (fallback()).
const FALLBACK: &str = include_str!("pagekit/fallback.js");

fn fallback() -> &'static str {
    static SOURCE: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| {
        FALLBACK.replace("__CT_RUNNER__", &ct_core::app::adblock::procedural_runner())
    });
    &SOURCE
}
/// The page's icon, fetched in the page (P1 Task 2).
const FAVICON: &str = include_str!("pagekit/favicon.js");
/// Sound playing in the page, for the tab strip (P1 Task 3).
const MEDIA: &str = include_str!("pagekit/media.js");
/// A page that asks before it is left: Tabs kept in memory keeps it (P4 Task 6).
const GUARD: &str = include_str!("pagekit/guard.js");
/// The page's own menu: what a right click is on (P2 Task 2).
const MENU: &str = include_str!("pagekit/menu.js");
/// Keeps a page silent when its site has Sound blocked (macOS; the others mute the view).
const MUTE: &str = include_str!("pagekit/mute.js");
/// Find in page: counts and paints matches (Task 3 of the week 35 plan).
const FIND: &str = include_str!("pagekit/find.js");
/// generic_hide.js talks to `ctGeneric` (Android's WebMessageListener); here it goes through `ct`.
const SHIM: &str = "window.ctGeneric={onmessage:null,postMessage:function(m){window.__ctPost(JSON.stringify({k:'generic',m:m}))}};";

/// Message limits (docs/07 §4.1, as iOS).
const MAX_BODY: usize = 1024 * 1024;
const MAX_HREF: usize = 2048;
const MAX_NAMES: usize = 500;
const MAX_NAME: usize = 256;
const MAX_ROWS: usize = 500;
const MAX_URL: usize = 4096;
const MAX_LINK_TEXT: usize = 300;
const MAX_SELECTION: usize = 1000;
/// The pointer, in CSS pixels; anything past this is a page lying.
const MAX_POINT: f64 = 100_000.0;

/// How the page reaches the app: WebKit's script message handler, or DevTools' binding in WebView2.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Post {
    /// macOS: WebKit says which frame posted, and only the main frame's messages are read.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    WebKit,
    /// Linux: WebKitGTK's message handler is in every frame and does not say which one posted. A
    /// post only knocks; the app takes what the main frame queued (`TAKE`, engine/linux/nav.rs).
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    Knock,
    #[cfg_attr(not(windows), allow(dead_code))] // The Windows engine's.
    WebView2,
}

/// What the app runs in a Linux page's main frame when something knocks: the messages its page
/// queued (`Post::Knock`), as a JSON list.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub const TAKE: &str = "typeof window.__ctTake==='function'?window.__ctTake():'[]'";

/// The DevTools binding the Windows engine's pages post through (engine/windows.rs). WebView2's
/// web message would reach Tauri too, which answers a message it cannot read with an
/// ExecuteScript, and that counts as the page's person's click.
#[cfg_attr(not(windows), allow(dead_code))]
pub const BINDING: &str = "__ctSend";

/// What sends the messages a page posted before its document had the binding. DevTools adds a
/// binding to documents made later only while its Runtime domain is on, and a page can tell
/// that it is on; engine/windows.rs adds it to each new document instead, then runs this.
#[cfg_attr(not(windows), allow(dead_code))]
pub const FLUSH: &str = "typeof window.__ctFlush==='function'&&window.__ctFlush()";

fn prelude(post: Post) -> String {
    match post {
        Post::WebKit => "if(typeof window.__ctPost!=='function')Object.defineProperty(window,'__ctPost',{value:function(m){try{webkit.messageHandlers.ct.postMessage(m)}catch(e){}}});".into(),
        // The messages wait in the main frame, at most 500, until the app takes them (TAKE).
        Post::Knock => "(function(){if(typeof window.__ctPost==='function')return;var q=[];Object.defineProperty(window,'__ctTake',{value:function(){var t=JSON.stringify(q);q=[];return t}});Object.defineProperty(window,'__ctPost',{value:function(m){if(q.length<500)q.push(m);try{webkit.messageHandlers.ct.postMessage('')}catch(e){}}})})();".into(),
        // In a scope of its own: the messages wait in order until the document has the binding
        // (FLUSH), at most 500 of them. The page's eval as it was, for My scripts
        // (`my_scripts_run`).
        Post::WebView2 => format!(
            "(function(){{if(typeof window.__ctPost==='function')return;Object.defineProperty(window,'__ctEval',{{value:eval}});var q=[];function send(){{var s=window.{BINDING};if(typeof s!=='function')return;while(q.length){{try{{s(q.shift())}}catch(e){{}}}}}}Object.defineProperty(window,'__ctFlush',{{value:send}});Object.defineProperty(window,'__ctPost',{{value:function(m){{if(q.length<500)q.push(m);send()}}}})}})();"
        ),
    }
}

/// Windows' My scripts in the cosmetic reply to a page at `href`, in a tab whose document is at
/// `shown`. Any page can post any address: the scripts come only when `href` is on the site the
/// tab shows, and run only while the page's own address is on that site still.
fn my_scripts_run(href: &str, shown: Option<&str>, scripts: &[String]) -> String {
    let Some(origin) = shared_origin(href, shown) else {
        return String::new();
    };
    let runs: String = scripts
        .iter()
        .filter_map(|source| serde_json::to_string(source).ok())
        .map(|source| format!("try{{__ctEval({source})}}catch(e){{}}"))
        .collect();
    if runs.is_empty() {
        return String::new();
    }
    format!(
        ";if(location.origin==={}&&typeof __ctEval==='function'){{{runs}}}",
        js_string(&origin)
    )
}

/// The web origin of `href` when the tab's document at `shown` is on it too. A page can post any
/// address, so what it is told about a site is only what its own site's pages may know.
fn shared_origin(href: &str, shown: Option<&str>) -> Option<String> {
    let site = |u: &str| {
        let u = url::Url::parse(u).ok()?;
        matches!(u.scheme(), "http" | "https").then(|| u.origin().ascii_serialization())
    };
    site(href).filter(|o| shown.and_then(site).as_ref() == Some(o))
}

/// An address from the network, within its limits.
fn web_address(url: String) -> Option<String> {
    let web = url.starts_with("http://") || url.starts_with("https://");
    (web && url.len() <= MAX_URL).then_some(url)
}

/// The other message of the data saver's script (`video.js`): `+3`, three things more were held.
fn held(s: &str) -> Option<u32> {
    s.strip_prefix('+')?.parse().ok()
}

/// Tells the page's data saver script that the image at `url` may load now (`images.js`).
pub fn image_event(url: &str) -> String {
    format!(
        "dispatchEvent(new CustomEvent('ct-image',{{detail:{}}}))",
        js_string(url)
    )
}

fn js_string(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into())
}

/// The find script with `action` (search, next, previous, clear) and `query` as JSON literals.
pub fn find_script(action: &str, query: &str) -> String {
    let body = FIND
        .lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");
    format!("({body})({}, {})", js_string(action), js_string(query))
}

/// The page's find answer: matches and the current one.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize)]
pub struct Found {
    pub total: u32,
    pub index: u32,
}

/// The find script's answer as the page gave it, read as numbers: at most 1000 matches, and the
/// current one inside them (a page could answer anything).
pub fn found(answer: &str) -> Found {
    let v: serde_json::Value = serde_json::from_str(answer).unwrap_or_default();
    let total = v["total"].as_u64().unwrap_or(0).min(1000) as u32;
    let index = v["index"].as_u64().unwrap_or(0);
    Found {
        total,
        index: if index < u64::from(total) {
            index as u32
        } else {
            0
        },
    }
}

/// `script` runs only on `host_port` (a user script has no origin of its own).
fn guard(host_port: &str, script: &str) -> String {
    format!(
        "if(location.host==={}){{\n{script}\n}}",
        js_string(host_port)
    )
}

/// The main frame's document-start scripts for a navigation to `url`, in order. My scripts for
/// its origin come last, each behind its own address guard, never in an incognito tab
/// (docs/superpowers/specs/2026-12-19-five-features-design.md §5).
pub fn page_scripts(url: &str, post: Post, incognito: bool) -> Vec<String> {
    let mut out = vec![prelude(post)];
    if post != Post::WebView2 {
        out.push(SHIELD.into());
    }
    out.push(SHIM.into());
    out.push(GENERIC_HIDE.into());
    if let Ok(u) = url.parse::<Url>()
        && matches!(u.scheme(), "http" | "https")
        && let Some(host) = u.host_str()
    {
        let script = adblock::host_script(url.into());
        if !script.is_empty() {
            let host_port = match u.port() {
                Some(p) => format!("{host}:{p}"),
                None => host.to_string(),
            };
            out.push(guard(&host_port, &script));
        }
    }
    out.push(fallback().into());
    out.push(FAVICON.into());
    out.push(MEDIA.into());
    out.push(GUARD.into());
    out.push(MENU.into());
    if !incognito {
        out.extend(ct_core::api::scripts::for_url(url.into()).unwrap_or_default());
    }
    out
}

/// Document-start scripts for every frame of a page (P3): what its site's settings need a script
/// for, then the scripts of the privacy switches and the data saver (privacy.rs).
#[cfg_attr(windows, allow(dead_code))] // Windows keeps its privacy scripts per tab.
pub fn frame_scripts_for(
    policy: &crate::site_policy::Policy,
    settings: &ct_core::domain::model::Settings,
    metered: bool,
) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    // Linux and Windows mute the view; WebKit on macOS has no public way to.
    if cfg!(target_os = "macos") && !policy.sound {
        out.push(MUTE.into());
    }
    out.extend(crate::privacy::scripts(settings, metered));
    out
}

/// `frame_scripts_for` with the settings as saved, on the network as it is.
#[cfg_attr(windows, allow(dead_code))]
pub fn frame_scripts(policy: &crate::site_policy::Policy) -> Vec<String> {
    let settings = ct_core::api::settings::get_settings().unwrap_or_default();
    frame_scripts_for(policy, &settings, crate::network_cost::expensive())
}

/// `page_scripts` without the host script, for engines that set their scripts once per tab.
#[cfg_attr(target_os = "macos", allow(dead_code))] // Linux and Windows.
pub fn static_scripts(post: Post) -> Vec<String> {
    page_scripts("about:blank", post, true)
}

/// Pages may go to the web, to about:blank and to the offline copies Open showed (offline.rs);
/// no other file:, no javascript:, no app schemes.
pub fn allowed(url: &Url) -> bool {
    matches!(url.scheme(), "http" | "https")
        || url.as_str() == "about:blank"
        || crate::offline::allowed(url)
}

/// A link to another app (P2 Task 8): an absolute address whose scheme the web, the page itself,
/// local files, the app and the engines' own pages do not use (mailto:, tel:, zoommtg:).
pub fn external(url: &str) -> bool {
    let Ok(u) = url.parse::<Url>() else {
        return false;
    };
    !matches!(
        u.scheme(),
        "http"
            | "https"
            | "about"
            | "data"
            | "blob"
            | "javascript"
            | "file"
            | "ctbrowser"
            | "view-source"
            | "chrome"
            | "webkit"
            | "tauri"
            | "ipc"
            | "asset"
    )
}

/// Frames inside a page: anything but local files and the app's own schemes.
pub fn subframe_allowed(url: &str) -> bool {
    let scheme = url.split(':').next().unwrap_or("").to_ascii_lowercase();
    !matches!(
        scheme.as_str(),
        "file" | "ctbrowser" | "tauri" | "ipc" | "asset"
    )
}

/// What started a main-frame navigation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
// Linux does not know it (engine/linux/nav.rs); WebView2 has no form kind.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub enum NavKind {
    Link,
    Other,
    BackForward,
    Reload,
    Form,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Decision {
    /// Load it; `rules` says whether the filter lists apply.
    Allow { rules: bool },
    /// Not a web address.
    Deny,
    /// A `$document` rule or a host rule blocks the page (docs/09 §3.7).
    Blocked,
    /// `removeparam`: load this address instead.
    Rewrite(String),
    /// A link to another app: the navigation stops and the system opens it (apps.rs).
    External(String),
    /// Always use secure connections: load this https address instead (https_first.rs).
    Upgrade(String),
    /// The tab's https try was sent back to http: the site has no working https. The warning
    /// shows for this http address.
    NoHttps(String),
}

/// Hosts opened with "Open anyway", for as long as the app runs.
static OPENED: Mutex<Option<HashSet<String>>> = Mutex::new(None);

fn host(url: &str) -> Option<String> {
    url.parse::<Url>()
        .ok()?
        .host_str()
        .map(|h| h.to_ascii_lowercase())
}

pub fn open_anyway(url: &str) {
    if let Some(h) = host(url) {
        OPENED
            .lock()
            .unwrap()
            .get_or_insert_with(HashSet::new)
            .insert(h);
    }
}

/// Another profile opens: the hosts the person let through were the old one's.
pub fn forget_opened() {
    *OPENED.lock().unwrap() = None;
}

pub fn opened_anyway(url: &str) -> bool {
    host(url).is_some_and(|h| {
        OPENED
            .lock()
            .unwrap()
            .as_ref()
            .is_some_and(|s| s.contains(&h))
    })
}

/// The main frame of tab `tab` is about to load `url`. Typed or opened addresses, links and GET
/// redirects are checked as documents and tried over https first (https_first.rs); back/forward,
/// reload and form posts are not (as iOS).
pub fn decide(url: &str, kind: NavKind, get: bool, tab: u32) -> Decision {
    let Ok(parsed) = url.parse::<Url>() else {
        return Decision::Deny;
    };
    if external(url) {
        return Decision::External(parsed.to_string());
    }
    if !allowed(&parsed) {
        return Decision::Deny;
    }
    if parsed.as_str() == "about:blank" {
        return Decision::Allow { rules: true };
    }
    let moved = matches!(kind, NavKind::Link | NavKind::Other) && get;
    if moved {
        if let Some(original) = crate::https_first::sent_back(tab, url) {
            return Decision::NoHttps(original);
        }
        if let Some(secure) = crate::https_first::start(tab, url) {
            return Decision::Upgrade(secure);
        }
    }
    let opened = opened_anyway(url);
    if moved && !opened {
        match adblock::check_navigation(url.into()) {
            Verdict::Block => return Decision::Blocked,
            Verdict::Rewrite { url } => return Decision::Rewrite(url),
            _ => {}
        }
    }
    Decision::Allow {
        rules: !opened && adblock::is_site_enabled(url.into()),
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Reply {
    /// Run this in the page.
    Eval(String),
    /// The tab's counters changed.
    Counted,
    /// The page's icon, as a clean data URL (favicons::accept).
    Favicon(String),
    /// The page plays sound, or stopped.
    Audible(bool),
    /// The page asks before it is left (`beforeunload`): its webview stays (P4 Task 6).
    Guarded,
    /// A right click on a link, an image or selected text: the page's own menu.
    Menu(crate::page_menu::PageMenu),
    /// A tap on the box of an image that the data saver holds (`images.js`): its address.
    Image(String),
    /// Block element: what the picker chose (picker.rs checks the token).
    Picked {
        token: String,
        selector: String,
        count: u32,
    },
}

#[derive(Deserialize)]
struct Message {
    k: String,
    #[serde(default)]
    m: Option<serde_json::Value>,
    #[serde(default)]
    h: Option<String>,
    #[serde(default)]
    r: Option<Vec<Vec<String>>>,
    /// A data URL (the page's icon).
    #[serde(default)]
    d: Option<String>,
    /// Sound on or off.
    #[serde(default)]
    a: Option<bool>,
    /// The menu's link text, image source, selection and pointer.
    #[serde(default)]
    t: Option<String>,
    #[serde(default)]
    s: Option<String>,
    #[serde(default)]
    q: Option<String>,
    #[serde(default)]
    x: Option<f64>,
    #[serde(default)]
    y: Option<f64>,
    /// The menu's image has not loaded.
    #[serde(default)]
    w: bool,
    /// Block element: the session's token, the selector and its matches.
    #[serde(default)]
    token: Option<String>,
    #[serde(default)]
    selector: Option<String>,
    #[serde(default)]
    count: Option<f64>,
}

#[derive(Deserialize)]
struct Generic {
    href: String,
    #[serde(default)]
    classes: Vec<serde_json::Value>,
    #[serde(default)]
    ids: Vec<serde_json::Value>,
}

/// At most 500 names of 1 to 256 characters.
fn names(values: Vec<serde_json::Value>) -> Vec<String> {
    values
        .into_iter()
        .filter_map(|v| v.as_str().map(str::to_string))
        .filter(|n| !n.is_empty() && n.chars().count() <= MAX_NAME)
        .take(MAX_NAMES)
        .collect()
}

fn generic_eval(css: &str) -> String {
    format!("window.__ctGenericCss&&__ctGenericCss({})", js_string(css))
}

/// The `Accept` that makes the core guess the element's type (docs/09 §3.3).
fn accept(kind: &str) -> &'static str {
    match kind {
        "img" => "image/*",
        "css" => "text/css",
        "frame" => "text/html",
        "xhr" => "application/json",
        _ => "*/*",
    }
}

/// At most `max` characters of `s` without the spaces around it; None when nothing is left.
fn clip(s: Option<String>, max: usize) -> Option<String> {
    let s = s?;
    let t = s.trim();
    (!t.is_empty()).then(|| t.chars().take(max).collect())
}

fn point(v: Option<f64>) -> Option<f64> {
    v.filter(|v| v.is_finite()).map(|v| v.clamp(0.0, MAX_POINT))
}

/// The menu message within its limits; None without a pointer or without a link, image or
/// selection left. Script links do nothing outside their page.
fn menu(msg: Message) -> Option<crate::page_menu::PageMenu> {
    let address = |a: Option<String>| a.filter(|a| a.len() <= MAX_URL && !a.is_empty());
    let href = address(msg.h).filter(|h| {
        !h.trim_start()
            .get(..11)
            .is_some_and(|p| p.eq_ignore_ascii_case("javascript:"))
    });
    let m = crate::page_menu::PageMenu {
        text: href.as_ref().and(clip(msg.t, MAX_LINK_TEXT)),
        href,
        src: address(msg.s),
        waits: msg.w,
        selection: clip(msg.q, MAX_SELECTION),
        x: point(msg.x)?,
        y: point(msg.y)?,
    };
    (m.href.is_some() || m.src.is_some() || m.selection.is_some()).then_some(m)
}

/// The most matches a pick reports.
const MAX_MATCHES: f64 = 100_000.0;

/// A `ct` message of tab `tab_id`'s main frame. Anything outside the limits gets no answer.
pub fn on_message(tab_id: u32, body: &str) -> Option<Reply> {
    if body.len() > MAX_BODY {
        return None;
    }
    let msg: Message = serde_json::from_str(body).ok()?;
    match msg.k.as_str() {
        "generic" => {
            let m: Generic = serde_json::from_str(msg.m?.as_str()?).ok()?;
            if m.href.len() > MAX_HREF {
                return None;
            }
            let css = adblock::hidden_selectors(m.href, names(m.classes), names(m.ids));
            (!css.is_empty()).then(|| Reply::Eval(generic_eval(&css)))
        }
        "cosmetic" => {
            let href = msg.h.filter(|h| h.len() <= MAX_HREF)?;
            // A site's element rules and scriptlets go only to a page of that site.
            let shown = crate::tabs::page_address(tab_id);
            shared_origin(&href, shown.as_deref())?;
            // Windows sets a tab's scripts once, so My scripts come here with the page's
            // cosmetics, a little after the page starts (WebKit has them as the page's own user
            // scripts, `page_scripts`). Each runs on its own, as a user script does.
            let mine = if cfg!(windows) && !crate::tabs::incognito(tab_id) {
                let scripts = ct_core::api::scripts::for_url(href.clone()).unwrap_or_default();
                my_scripts_run(&href, shown.as_deref(), &scripts)
            } else {
                String::new()
            };
            let payload = adblock::cosmetic_for_url(href);
            if payload.is_empty() && mine.is_empty() {
                return None;
            }
            let json = serde_json::to_string(&payload).ok()?;
            Some(Reply::Eval(format!(
                "try{{window.__ctApply&&__ctApply({json})}}catch(e){{}}{mine}"
            )))
        }
        "res" => {
            let source = msg.h.filter(|h| h.len() <= MAX_HREF)?;
            let mut checked = 0;
            for row in msg.r?.into_iter().take(MAX_ROWS) {
                let [url, kind] = row.as_slice() else {
                    continue;
                };
                if url.len() > MAX_URL {
                    continue;
                }
                adblock::check_request(RequestInfo {
                    url: url.clone(),
                    source_url: source.clone(),
                    is_main_frame: false,
                    accept: Some(accept(kind).into()),
                    tab_id,
                });
                checked += 1;
            }
            (checked > 0).then_some(Reply::Counted)
        }
        "favicon" => crate::favicons::accept(msg.d.as_deref()?).map(Reply::Favicon),
        "audible" => msg.a.map(Reply::Audible),
        "guard" => Some(Reply::Guarded),
        "menu" => menu(msg).map(Reply::Menu),
        "image" => {
            let s = msg.s?;
            if let Some(n) = held(&s) {
                adblock::count_held(n);
                return None;
            }
            web_address(s).map(Reply::Image)
        }
        "picker" => Some(Reply::Picked {
            token: msg.token?,
            selector: msg.selector?,
            count: msg.count.unwrap_or(0.0).clamp(0.0, MAX_MATCHES) as u32,
        }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn https_sent_back_to_http_is_no_https() {
        crate::https_first::begin(7007, "http://sentback.example/a");
        assert_eq!(
            decide("http://sentback.example/", NavKind::Other, true, 7007),
            Decision::NoHttps("http://sentback.example/a".into())
        );
        // Back, Forward and Reload are the person's own moves, not the site's.
        crate::https_first::begin(7008, "http://sentback.example/a");
        assert_ne!(
            decide("http://sentback.example/", NavKind::BackForward, true, 7008),
            Decision::NoHttps("http://sentback.example/a".into())
        );
    }

    #[test]
    fn only_a_muted_page_gets_the_mute_script() {
        let quiet = crate::site_policy::Policy {
            sound: false,
            ..Default::default()
        };
        let settings = ct_core::domain::model::Settings::default();
        // Linux and Windows mute the view itself; macOS has only the page script.
        assert_eq!(
            frame_scripts_for(&quiet, &settings, false)
                .iter()
                .any(|s| s == MUTE),
            cfg!(target_os = "macos")
        );
        let loud = crate::site_policy::Policy::default();
        assert!(
            !frame_scripts_for(&loud, &settings, false)
                .iter()
                .any(|s| s == MUTE)
        );
    }

    #[test]
    fn frame_scripts_carry_the_privacy_scripts() {
        use ct_core::domain::model::Settings;
        let policy = crate::site_policy::Policy::default();
        let on = Settings {
            gpc: true,
            ..Default::default()
        };
        assert!(
            frame_scripts_for(&policy, &on, false)
                .iter()
                .any(|s| s == crate::privacy::GPC_JS)
        );
        let off = Settings {
            gpc: false,
            ..Default::default()
        };
        assert!(frame_scripts_for(&policy, &off, true).is_empty());
    }

    #[test]
    fn mailto_tel_and_app_schemes_are_external() {
        for u in [
            "mailto:a@b.example",
            "tel:+6212345678",
            "zoommtg://zoom.us/join?confno=1",
            "spotify:track:1",
            "ctbrowser-test:x",
            "itms-apps://apps.apple.com/app/id1",
            "MAILTO:a@b.example",
        ] {
            assert!(external(u), "{u}");
        }
        assert_eq!(
            decide("mailto:a@b.example", NavKind::Link, true, 0),
            Decision::External("mailto:a@b.example".into())
        );
    }

    #[test]
    fn web_data_blob_javascript_file_are_not() {
        for u in [
            "https://a.example/",
            "http://a.example/",
            "about:blank",
            "data:text/html,x",
            "blob:https://a.example/1",
            "javascript:void(0)",
            "file:///etc/hosts",
            "ctbrowser://newtab",
            "view-source:https://a.example/",
            "chrome://settings",
            "webkit://x",
            "tauri://localhost",
            "ipc://localhost",
            "asset://localhost/x",
            "not a url",
            "",
        ] {
            assert!(!external(u), "{u}");
        }
        // A page's way to a local file stays refused.
        assert_eq!(
            decide("file:///etc/hosts", NavKind::Link, true, 0),
            Decision::Deny
        );
    }

    const U: &str = "https://a.example/x";

    #[test]
    fn find_script_quotes_the_query() {
        let q = "a\"b\\c</script>";
        let script = find_script("search", q);
        assert!(script.ends_with(&format!(
            "(\"search\", {})",
            serde_json::to_string(q).unwrap()
        )));
        assert!(
            !script.contains("a\"b\\c"),
            "the raw query never reaches the page"
        );
        assert!(script.contains("ctbrowser.find"));
    }

    #[test]
    fn menu_message_is_clamped() {
        let long = format!("https://a.example/{}", "x".repeat(4100));
        let text = "t".repeat(400);
        let sel = "s".repeat(1200);
        let body =
            serde_json::json!({"k": "menu", "h": long, "t": text, "s": "https://a.example/i.png",
            "q": sel, "x": 10.5, "y": 20.0})
            .to_string();
        let Some(Reply::Menu(m)) = on_message(1, &body) else {
            panic!("a menu");
        };
        assert_eq!(m.href, None, "a href over 4096 characters is dropped");
        assert_eq!(m.text, None, "and its text with it");
        assert_eq!(m.src.as_deref(), Some("https://a.example/i.png"));
        assert_eq!(
            m.selection.as_deref().map(|t| t.chars().count()),
            Some(1000)
        );
        assert_eq!((m.x, m.y), (10.5, 20.0));
        let body =
            serde_json::json!({"k": "menu", "h": "https://a.example/", "t": text, "x": 1, "y": 1})
                .to_string();
        let Some(Reply::Menu(m)) = on_message(1, &body) else {
            panic!("a menu");
        };
        assert_eq!(m.text.as_deref().map(|t| t.chars().count()), Some(300));
        let js = on_message(
            1,
            r#"{"k":"menu","h":"javascript:alert(1)","t":"x","x":1,"y":1}"#,
        );
        assert_eq!(js, None, "a script link alone gives no menu");
        let odd = on_message(1, r#"{"k":"menu","q":"hi","x":-5,"y":1e12}"#);
        let Some(Reply::Menu(m)) = odd else {
            panic!("a menu");
        };
        assert_eq!((m.x, m.y), (0.0, 100_000.0));
    }

    #[test]
    fn an_image_message_names_a_web_address() {
        let of = |s: &str| on_message(1, &serde_json::json!({"k": "image", "s": s}).to_string());
        let url = "https://a.example/i.png?a='b'";
        assert_eq!(of(url), Some(Reply::Image(url.into())));
        assert_eq!(of("data:image/png;base64,AA=="), None);
        assert_eq!(of("file:///etc/hosts"), None);
        assert_eq!(
            of(&format!("https://a.example/{}", "x".repeat(MAX_URL))),
            None
        );
        assert_eq!(on_message(1, r#"{"k":"image"}"#), None);
        // How many things more were held comes the same way (`video.js`), for the week's summary.
        assert_eq!((held("+3"), held("+"), held("3")), (Some(3), None, None));
        assert_eq!(
            (held("+-3"), held("+99999999999"), held(url)),
            (None, None, None)
        );
        assert!(image_event(url).ends_with(r#"{detail:"https://a.example/i.png?a='b'"}))"#));
    }

    #[test]
    fn menu_message_without_target_is_dropped() {
        assert_eq!(on_message(1, r#"{"k":"menu","x":1,"y":1}"#), None);
        assert_eq!(on_message(1, r#"{"k":"menu","q":"   ","x":1,"y":1}"#), None);
        assert_eq!(
            on_message(1, r#"{"k":"menu","h":"https://a.example/"}"#),
            None
        );
    }

    #[test]
    fn a_picker_message_is_read() {
        assert_eq!(
            on_message(
                1,
                r##"{"k":"picker","token":"t","selector":"#ad","count":2}"##
            ),
            Some(Reply::Picked {
                token: "t".into(),
                selector: "#ad".into(),
                count: 2
            })
        );
        let Some(Reply::Picked { count, .. }) = on_message(
            1,
            r##"{"k":"picker","token":"t","selector":"#ad","count":1e9}"##,
        ) else {
            panic!("a pick");
        };
        assert_eq!(count, 100_000, "capped");
        let Some(Reply::Picked { count, .. }) = on_message(
            1,
            r##"{"k":"picker","token":"t","selector":"#ad","count":-3}"##,
        ) else {
            panic!("a pick");
        };
        assert_eq!(count, 0);
        assert_eq!(
            on_message(1, r##"{"k":"picker","selector":"#ad"}"##),
            None,
            "no token"
        );
        assert_eq!(
            on_message(1, r##"{"k":"picker","token":"t"}"##),
            None,
            "no selector"
        );
    }

    #[test]
    fn audible_message_reports_sound() {
        assert_eq!(
            on_message(1, r#"{"k":"audible","a":true}"#),
            Some(Reply::Audible(true))
        );
        assert_eq!(
            on_message(1, r#"{"k":"audible","a":false}"#),
            Some(Reply::Audible(false))
        );
        assert_eq!(on_message(1, r#"{"k":"audible"}"#), None);
    }

    #[test]
    fn found_is_clamped() {
        assert_eq!(
            found(r#"{"total":3,"index":1}"#),
            Found { total: 3, index: 1 }
        );
        assert_eq!(
            found(r#"{"total":99999,"index":5}"#),
            Found {
                total: 1000,
                index: 5
            }
        );
        assert_eq!(
            found(r#"{"total":2,"index":7}"#),
            Found { total: 2, index: 0 }
        );
        assert_eq!(
            found(r#"{"total":-1,"index":"x"}"#),
            Found { total: 0, index: 0 }
        );
        assert_eq!(found("not json"), Found { total: 0, index: 0 });
    }

    /// My scripts come for a normal tab's page and never for an incognito one
    /// (docs/superpowers/specs/2026-12-19-five-features-design.md §5).
    #[test]
    fn user_scripts_join_normal_tabs_only() {
        let dir = std::env::temp_dir().join(format!("ct-pagekit-scripts-{}", std::process::id()));
        crate::core::start(&dir, "en", 0).unwrap();
        let source =
            "// ==UserScript==\n// @match https://a.example/*\n// ==/UserScript==\nwindow.__mine=1";
        let saved = ct_core::api::scripts::save(None, source.into(), None).unwrap();
        let normal = page_scripts(U, Post::WebKit, false);
        let incognito = page_scripts(U, Post::WebKit, true);
        let other = page_scripts("https://b.example/", Post::WebKit, false);
        ct_core::api::scripts::delete(saved.id).unwrap();
        assert!(normal.iter().any(|s| s.contains("window.__mine=1")));
        assert!(!incognito.iter().any(|s| s.contains("window.__mine=1")));
        assert!(!other.iter().any(|s| s.contains("window.__mine=1")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_fallback_runs_procedural_rules() {
        let scripts = page_scripts(U, Post::WebKit, false);
        let fallback = scripts.iter().find(|s| s.contains("__ctApply")).unwrap();
        assert!(fallback.contains(&ct_core::app::adblock::procedural_runner()));
        assert!(fallback.contains("p.procedural"));
        assert!(!fallback.contains("__CT_RUNNER__"));
    }

    #[test]
    fn scripts_post_through_the_os() {
        let webkit = page_scripts(U, Post::WebKit, false);
        assert!(webkit[0].contains("webkit.messageHandlers.ct.postMessage"));
        assert!(webkit.iter().any(|s| s.contains("__ctRes")));
        // Linux: only a knock goes through the handler every frame has; the messages stay in the
        // main frame until the app takes them.
        let knock = page_scripts(U, Post::Knock, false);
        assert!(knock[0].contains("webkit.messageHandlers.ct.postMessage('')"));
        assert!(knock[0].contains("Object.defineProperty(window,'__ctTake'"));
        assert!(knock.iter().any(|s| s == SHIELD));
        assert!(TAKE.contains("window.__ctTake()"));
        let webview2 = page_scripts(U, Post::WebView2, false);
        // DevTools' binding: WebView2's web message would also reach Tauri, whose answer is an
        // ExecuteScript, and that counts as the page's person's click.
        assert!(webview2[0].contains(&format!("window.{BINDING}")));
        assert!(webview2.iter().all(|s| !s.contains("chrome.webview")));
        // Its own function, in its own scope: nothing new on the page's globals but __ctPost.
        assert!(webview2[0].starts_with("(function(){"));
        assert!(!webview2.iter().any(|s| s.contains("__ctRes")));
        // A new document has no binding until engine/windows.rs adds it: what the page posted
        // before waits, and FLUSH sends it.
        assert!(webview2[0].contains("Object.defineProperty(window,'__ctFlush'"));
        assert!(FLUSH.contains("window.__ctFlush()"));
        // The page's eval as it was before the page's own scripts, for My scripts (Windows).
        assert!(webview2[0].contains("Object.defineProperty(window,'__ctEval',{value:eval})"));
    }

    #[test]
    fn cosmetics_come_only_for_the_site_the_tab_shows() {
        let shown = Some("https://a.example/b?x");
        assert_eq!(
            shared_origin("https://a.example/a", shown).as_deref(),
            Some("https://a.example")
        );
        // Any page can post any address: another site's element rules never reach it.
        assert_eq!(shared_origin("https://bank.example/", shown), None);
        assert_eq!(shared_origin("https://a.example:8443/", shown), None);
        assert_eq!(shared_origin("http://a.example/", shown), None);
        assert_eq!(shared_origin("https://a.example/", None), None);
        let file = Some("file:///C:/a.html");
        assert_eq!(shared_origin("file:///C:/a.html", file), None);
    }

    #[test]
    fn my_scripts_come_only_for_the_site_the_tab_shows() {
        let scripts = vec!["window.mine=1".to_string()];
        let run = my_scripts_run(
            "https://bank.example/a",
            Some("https://bank.example/b?x"),
            &scripts,
        );
        assert!(run.contains(r#"location.origin==="https://bank.example""#));
        assert!(run.contains(r#"__ctEval("window.mine=1")"#));
        // Any page can post any address: another site's scripts never reach it.
        let evil = Some("https://evil.example/");
        assert_eq!(my_scripts_run("https://bank.example/", evil, &scripts), "");
        assert_eq!(my_scripts_run("https://bank.example/", None, &scripts), "");
        let file = Some("file:///C:/a.html");
        assert_eq!(my_scripts_run("file:///C:/a.html", file, &scripts), "");
        let bank = Some("https://bank.example/");
        assert_eq!(my_scripts_run("https://bank.example/", bank, &[]), "");
    }

    #[test]
    fn scripts_carry_generic_hide() {
        let generic = include_str!("../../../android/app/src/main/assets/js/generic_hide.js");
        assert!(
            page_scripts(U, Post::WebKit, false)
                .iter()
                .any(|s| s == generic)
        );
        assert!(static_scripts(Post::WebView2).iter().any(|s| s == generic));
    }

    #[test]
    fn host_guard_quotes_the_host() {
        assert_eq!(
            guard("a.example:8080", "X"),
            "if(location.host===\"a.example:8080\"){\nX\n}"
        );
        assert_eq!(guard("a\"b", "X"), "if(location.host===\"a\\\"b\"){\nX\n}");
    }

    #[test]
    fn non_web_main_frames_are_denied() {
        for no in [
            "file:///x",
            "javascript:1",
            "ctbrowser://x",
            "data:text/html,x",
        ] {
            assert_eq!(decide(no, NavKind::Link, true, 0), Decision::Deny, "{no}");
        }
        assert_eq!(
            decide("https://a.example/", NavKind::Link, true, 0),
            Decision::Allow { rules: true }
        );
    }

    #[test]
    fn subframes_keep_srcdoc_blob_and_data() {
        for ok in [
            "about:srcdoc",
            "blob:https://a.example/1",
            "data:text/html,x",
            "https://a.example/",
        ] {
            assert!(subframe_allowed(ok), "{ok}");
        }
        for no in [
            "file:///etc/hosts",
            "ctbrowser://new-tab",
            "tauri://localhost",
            "ipc://localhost/x",
            "asset://localhost/x",
        ] {
            assert!(!subframe_allowed(no), "{no}");
        }
    }

    #[test]
    fn opened_anyway_drops_rules() {
        open_anyway("https://b.example/x");
        assert_eq!(
            decide("https://b.example/y", NavKind::Link, true, 0),
            Decision::Allow { rules: false }
        );
        assert!(opened_anyway("https://b.example/"));
        assert!(!opened_anyway("https://c.example/"));
    }

    #[test]
    fn messages_outside_the_limits_are_dropped() {
        let res = |h: &str, url: &str, pad: usize| {
            format!(
                r#"{{"k":"res","h":"{h}","r":[["{url}","script"]],"pad":"{}"}}"#,
                "x".repeat(pad)
            )
        };
        let ad = "https://ads.example/x.js";
        let long_href = res(
            &format!("https://a.example/{}", "x".repeat(2049 - 18)),
            ad,
            0,
        );
        let huge = res("https://a.example/", ad, 1024 * 1024);
        let long_url = res(
            "https://a.example/",
            &format!("https://ads.example/{}", "x".repeat(4097)),
            0,
        );
        for body in [
            "not json",
            r#"{"k":"nope"}"#,
            huge.as_str(),
            long_href.as_str(),
            long_url.as_str(),
            r#"{"k":"generic","m":5}"#,
            r#"{"k":"res","h":"https://a.example/"}"#,
        ] {
            assert!(
                on_message(1, body).is_none(),
                "{}",
                &body[..body.len().min(60)]
            );
        }
        // The same message inside the limits is answered.
        assert_eq!(
            on_message(1, &res("https://a.example/", ad, 10)),
            Some(Reply::Counted)
        );
    }

    #[test]
    fn generic_reply_targets_generic_css() {
        let m = r#"{"href":"https://a.example/","classes":["ad"],"ids":[]}"#;
        let body = serde_json::json!({"k": "generic", "m": m}).to_string();
        assert!(on_message(1, &body).is_none(), "no CSS without the core");
        assert_eq!(
            generic_eval("a{}"),
            "window.__ctGenericCss&&__ctGenericCss(\"a{}\")"
        );
    }

    #[test]
    fn res_counts() {
        let body =
            r#"{"k":"res","h":"https://a.example/","r":[["https://ads.example/x.js","script"]]}"#;
        assert_eq!(on_message(1, body), Some(Reply::Counted));
    }

    #[test]
    fn only_web_addresses_and_blank() {
        for ok in [
            "https://a.example/",
            "http://127.0.0.1:8080/x",
            "about:blank",
        ] {
            assert!(allowed(&ok.parse().unwrap()), "{ok}");
        }
        for no in [
            "file:///etc/hosts",
            "javascript:alert(1)",
            "ctbrowser://new-tab",
            "data:text/html,x",
            "about:config",
        ] {
            assert!(!allowed(&no.parse().unwrap()), "{no}");
        }
    }
}
