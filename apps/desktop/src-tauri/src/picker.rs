//! Block element (docs/decisions/2026-12-07-setelan-via.md §5.1; Android `ElementPicker`): the
//! Android picker script in the page and a panel under it with the selector, its matches, Smaller,
//! Larger, Cancel and Block. The script runs in the page's own world, so a pick counts only with
//! this session's token, from the tab the session is for.
use std::sync::Mutex;

use serde_json::json;
use tauri::{AppHandle, Emitter, EventTarget, Manager};

use crate::overlay::{self, Rect};
use crate::tabs::Tabs;

const PICKER: &str = include_str!("../../../android/app/src/main/assets/js/picker.js");
const STOP: &str = "window.__ctPicker&&window.__ctPicker.stop()";
/// The panel's size in the overlay (ui/src/picker.ts draws it), 16 px over the window's bottom.
const PANEL_WIDTH: f64 = 520.0;
const PANEL_HEIGHT: f64 = 132.0;

/// What the person picked, as the panel shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pick {
    pub selector: String,
    pub count: u32,
}

/// The longest selector a pick may carry.
const MAX_SELECTOR: usize = 1_000;

/// The one session there is: picking in another tab or window ends the earlier one.
struct Session {
    tab: u32,
    token: String,
    page: String,
    selector: Option<String>,
}

static SESSION: Mutex<Option<Session>> = Mutex::new(None);

/// 128 random bits as hex.
fn token() -> String {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).expect("the system's random source");
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// A session for tab `tab` on `page`: its token.
pub fn begin(tab: u32, page: &str) -> String {
    let token = token();
    *SESSION.lock().unwrap() = Some(Session {
        tab,
        token: token.clone(),
        page: page.to_string(),
        selector: None,
    });
    token
}

/// The session ends (tests; the app ends it with `stop`).
#[cfg(test)]
fn end() {
    SESSION.lock().unwrap().take();
}

/// The session, taken out when it is tab `tab`'s (any tab for `None`).
fn take(tab: Option<u32>) -> Option<Session> {
    let mut session = SESSION.lock().unwrap();
    if tab.is_some() && session.as_ref().map(|s| s.tab) != tab {
        return None;
    }
    session.take()
}

fn session_tab() -> Option<u32> {
    SESSION.lock().unwrap().as_ref().map(|s| s.tab)
}

/// The picker for `token`: Android's script, its picks posted as `ct` messages of kind `picker`.
pub fn script(token: &str) -> String {
    let token = serde_json::to_string(token).unwrap_or_default();
    format!(
        "({PICKER})(function(m){{m.k='picker';window.__ctPost&&window.__ctPost(JSON.stringify(m))}},{token});"
    )
}

/// ⋮ › Block element on tab `tab` (main thread): the picker in its page and the panel under it.
/// Web pages that finished loading only; another session ends first.
pub fn start(app: &AppHandle, tab: u32) -> Result<(), String> {
    let tabs = app.state::<Tabs>();
    let info = tabs.tab(tab).ok_or("no such tab")?;
    let web = info.url.starts_with("http://") || info.url.starts_with("https://");
    if !web || info.loading {
        return Ok(());
    }
    let n = tabs.window_of(tab).ok_or("no such window")?;
    stop(app);
    let token = begin(tab, &info.url);
    tabs.eval(app, tab, &script(&token))?;
    let data = json!({ "id": tab, "selector": "", "count": 0 });
    overlay::show(app, n, "picker", panel_rect(app, n)?, data)
}

/// The panel: centred at the bottom of window `n`.
fn panel_rect(app: &AppHandle, n: u32) -> Result<Rect, String> {
    let window = app
        .get_window(&crate::window::label(n))
        .ok_or("no such window")?;
    let scale = window.scale_factor().unwrap_or(1.0);
    let size = window
        .inner_size()
        .map_err(|e| e.to_string())?
        .to_logical::<f64>(scale);
    let w = PANEL_WIDTH.min(size.width - 32.0).max(1.0);
    Ok(Rect {
        x: (size.width - w) / 2.0,
        y: size.height - PANEL_HEIGHT - 16.0,
        w,
        h: PANEL_HEIGHT,
    })
}

/// Tab `tab`'s panel, when its window shows it, goes (which ends nothing more: `panel_closed`).
fn hide_panel(app: &AppHandle, tab: u32) {
    if let Some(n) = app.state::<Tabs>().window_of(tab)
        && overlay::shown(n).as_deref() == Some("picker")
    {
        overlay::hide(app, n);
    }
}

/// The session ends (main thread): the picker leaves its page and the panel goes.
pub fn stop(app: &AppHandle) {
    if let Some(s) = take(None) {
        let _ = app.state::<Tabs>().eval(app, s.tab, STOP);
        hide_panel(app, s.tab);
    }
}

/// The panel closed (Escape, Cancel, another panel): the picker leaves its page.
pub fn panel_closed(app: &AppHandle) {
    if let Some(s) = take(None) {
        let _ = app.state::<Tabs>().eval(app, s.tab, STOP);
    }
}

/// Tab `tab` navigated, went behind another tab or closes: its session ends.
pub fn left(app: &AppHandle, tab: u32) {
    if session_tab() == Some(tab) {
        stop(app);
    }
}

/// A pick from tab `tab`'s page (main thread): the panel shows it when the token is the session's.
pub fn show_pick(app: &AppHandle, tab: u32, token: &str, selector: &str, count: u32) {
    let Some(pick) = picked(tab, token, selector, count) else {
        return;
    };
    if let Some(n) = app.state::<Tabs>().window_of(tab) {
        let _ = app.emit_to(
            EventTarget::webview(overlay::label(n)),
            "picker",
            json!({ "id": tab, "selector": pick.selector, "count": pick.count }),
        );
        // The click went to the page: the panel takes the keys again (Escape, Tab to Block).
        if let Some(panel) = app.get_webview(&overlay::label(n)) {
            let _ = panel.set_focus();
        }
    }
}

/// Smaller or Larger: the picker walks down or up the page's elements.
pub fn step(app: &AppHandle, tab: u32, larger: bool) -> Result<(), String> {
    if session_tab() != Some(tab) {
        return Ok(());
    }
    let js = if larger {
        "window.__ctPicker&&window.__ctPicker.larger()"
    } else {
        "window.__ctPicker&&window.__ctPicker.smaller()"
    };
    app.state::<Tabs>().eval(app, tab, js)
}

/// The last rule Block stored, and its tab: Undo shows the matches there again.
static BLOCKED: Mutex<Option<(String, u32)>> = Mutex::new(None);

/// Block (main thread): the rule for the session's pick goes into My filters, the engine's lists
/// follow, the matches hide at once and the note offers Undo. The page must still be the one the
/// session began on. A rule the core refuses notes the core's message and stores nothing.
pub fn block(app: &AppHandle, tab: u32) -> Result<(), String> {
    let Some(s) = take(Some(tab)) else {
        return Ok(());
    };
    let tabs = app.state::<Tabs>();
    let n = tabs.window_of(tab);
    let same = tabs.tab(tab).is_some_and(|t| t.url == s.page);
    let rule = s.selector.as_deref().and_then(|sel| rule(&s.page, sel));
    let Some(rule) = rule.filter(|_| same) else {
        let _ = tabs.eval(app, tab, STOP);
        hide_panel(app, tab);
        return Ok(());
    };
    if let Err(e) = ct_core::api::adblock::add_my_filter(rule.clone()) {
        let _ = tabs.eval(app, tab, STOP);
        hide_panel(app, tab);
        if let Some(n) = n {
            crate::menu::note(app, n, e.to_string());
        }
        return Ok(());
    }
    refresh(app)?;
    let _ = tabs.eval(app, tab, "window.__ctPicker&&window.__ctPicker.hide()");
    hide_panel(app, tab);
    *BLOCKED.lock().unwrap() = Some((rule.clone(), tab));
    if let Some(n) = n {
        crate::menu::note_undo(app, n, crate::i18n::tr("element_blocked"), rule);
    }
    Ok(())
}

/// The engine's lists follow My filters.
fn refresh(app: &AppHandle) -> Result<(), String> {
    let dir = crate::core::dir().ok_or("the core has not started")?;
    app.state::<crate::Shell>().engine.refresh(&dir)
}

/// Undo after a block (main thread): `rule` leaves My filters, the engine's lists follow, and the
/// page Block hid shows its matches again.
pub fn undo(app: &AppHandle, rule: &str) -> Result<(), String> {
    ct_core::api::adblock::remove_my_filter(rule.to_string()).map_err(|e| e.to_string())?;
    refresh(app)?;
    let blocked = BLOCKED.lock().unwrap().take();
    match blocked {
        Some((r, tab)) if r == rule => {
            let _ =
                app.state::<Tabs>()
                    .eval(app, tab, "window.__ctPicker&&window.__ctPicker.undo()");
        }
        other => *BLOCKED.lock().unwrap() = other,
    }
    Ok(())
}

/// A pick the page sent: `None` without a session, from another tab, with another token, or
/// with a selector that is empty or longer than 1,000 characters.
pub fn picked(tab: u32, token: &str, selector: &str, count: u32) -> Option<Pick> {
    let mut session = SESSION.lock().unwrap();
    let s = session
        .as_mut()
        .filter(|s| s.tab == tab && s.token == token)?;
    let selector = selector.trim();
    if selector.is_empty() || selector.chars().count() > MAX_SELECTOR {
        return None;
    }
    s.selector = Some(selector.to_string());
    Some(Pick {
        selector: selector.to_string(),
        count,
    })
}

/// The My filters line that hides `selector` on the page's site: `<host>##<selector>`, the host
/// without `www.`; web pages only (Android `MyFilterRules.element`).
pub fn rule(page_url: &str, selector: &str) -> Option<String> {
    let url = url::Url::parse(page_url).ok()?;
    if !matches!(url.scheme(), "http" | "https") {
        return None;
    }
    let host = url.host_str()?.to_ascii_lowercase();
    let host = host.strip_prefix("www.").unwrap_or(&host);
    let selector = selector.trim();
    if host.is_empty() || selector.is_empty() || selector.contains(['\n', '\r']) {
        return None;
    }
    Some(format!("{host}##{selector}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_forged_pick_changes_nothing() {
        end();
        assert_eq!(picked(3, "t", "#ad", 2), None, "no session");
        let token = begin(3, "https://news.example/a");
        assert_eq!(token.len(), 32, "128 bits as hex");
        assert_ne!(
            begin(3, "https://news.example/a"),
            token,
            "a fresh token each time"
        );
        let token = begin(3, "https://news.example/a");
        assert_eq!(picked(4, &token, "#ad", 2), None, "another tab");
        assert_eq!(picked(3, "T2", "#ad", 2), None, "another token");
        assert_eq!(picked(3, &token, "", 2), None, "an empty selector");
        assert_eq!(picked(3, &token, "  ", 2), None, "a blank selector");
        assert_eq!(
            picked(3, &token, &"a".repeat(1001), 2),
            None,
            "1,001 characters"
        );
        assert_eq!(
            picked(3, &token, "#ad", 2),
            Some(Pick {
                selector: "#ad".into(),
                count: 2
            })
        );
        end();
        assert_eq!(picked(3, &token, "#ad", 2), None, "the session ended");
    }

    #[test]
    fn the_rule_names_the_host() {
        assert_eq!(
            rule("https://www.news.example/a", "#ad").as_deref(),
            Some("news.example###ad")
        );
        assert_eq!(
            rule("http://127.0.0.1:8080/picker.html", " #ad-box ").as_deref(),
            Some("127.0.0.1###ad-box")
        );
        assert_eq!(
            rule("https://News.Example/", "div.a > p").as_deref(),
            Some("news.example##div.a > p")
        );
        assert_eq!(rule("file:///tmp/a.html", "#ad"), None, "off the web");
        assert_eq!(rule("ctbrowser://settings", "#ad"), None);
        assert_eq!(rule("https://news.example/", ""), None);
        assert_eq!(rule("https://news.example/", "#a\n#b"), None, "one line");
    }
}
