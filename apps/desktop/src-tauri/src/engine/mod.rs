//! Ad blocking per OS (ADR-31, docs/decisions/2026-12-08-g-desktop.md): `prepare` once on the main
//! thread with the core's data folder, `install` on each page webview before its first navigation.
use std::path::Path;

use crate::page_shot::{Picture, Shot};

#[cfg(any(windows, test))]
mod frame_scripts;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
mod windows;
#[cfg(all(feature = "e2e", target_os = "macos"))]
pub use macos::shot::flashing;

/// How a page save went (`Engine::save_page`).
pub type Saved = Box<dyn FnOnce(Result<(), String>) + Send>;

/// `done`, once, from whichever of the engine's paths gets there first.
#[cfg_attr(
    not(any(target_os = "macos", target_os = "linux", windows)),
    allow(dead_code)
)]
pub(crate) fn once(done: Saved) -> impl Fn(Result<(), String>) + Clone + Send + Sync + 'static {
    let done = std::sync::Arc::new(std::sync::Mutex::new(Some(done)));
    move |r| {
        if let Some(d) = done.lock().unwrap().take() {
            d(r)
        }
    }
}

pub trait Engine: Send + Sync {
    fn prepare(&self, core_dir: &Path) -> Result<(), String>;
    /// Sets up the page webview of tab `tab`: blocking, the page's scripts and its messages.
    fn install(&self, webview: &tauri::Webview, tab: u32) -> Result<(), String>;
    /// The core's lists changed (My filters, a list update, a list on or off): load the new set.
    /// Open pages get it at their next main-frame navigation. Windows asks the core per request,
    /// so the rebuilt engine is already in use there.
    fn refresh(&self, _core_dir: &Path) -> Result<(), String> {
        Ok(())
    }
    /// Downloads `url` in `webview`'s page, through the same `downloads::handle` flow (Requested,
    /// then Finished) as a download the page starts (the page menu's Download rows).
    fn download(&self, _webview: &tauri::Webview, url: &str) -> Result<(), String> {
        Err(format!("{url}: no download here"))
    }
    /// Saves `webview`'s page as one file at `path` (Download page, P2 Task 9): a web archive on
    /// macOS, MHTML elsewhere. `done` hears how it went, on any thread.
    fn save_page(&self, _webview: &tauri::Webview, path: &Path, done: Saved) {
        done(Err(format!("{}: no saving here", path.display())))
    }
    /// Full-page screenshot (page_shot.rs), off the main thread: `shot`'s page stands still from here,
    /// under a picture of itself where the OS lets the app put one over it.
    fn hold(&self, _shot: &Shot) -> Result<(), String> {
        Ok(())
    }
    /// The image at `url` on `webview`'s page, which the data saver holds, loads now and no other
    /// (docs/superpowers/specs/2026-12-31-image-boxes-design.md).
    fn show_image(&self, _webview: &tauri::Webview, _tab: u32, _url: &str) -> Result<(), String> {
        Ok(())
    }
    /// The whole page, once it was scrolled through.
    fn picture(&self, _shot: &Shot) -> Result<Picture, String> {
        Err("no pictures here".into())
    }
    /// Ends `hold`.
    fn let_go(&self, _webview: &tauri::Webview) {}
    /// A load the app starts (a typed address, a bookmark, Retry): `url` in `webview`, its
    /// request carrying `headers` (privacy.rs). A link the page follows never comes here.
    fn load(
        &self,
        webview: &tauri::Webview,
        url: &url::Url,
        _headers: &[(&str, &str)],
    ) -> Result<(), String> {
        webview.navigate(url.clone()).map_err(|e| e.to_string())
    }
    /// The privacy switches or the data saver may have changed (Settings saved, another network).
    /// Engines that read them at each navigation do nothing; Windows sets its scripts once per tab
    /// and replaces them here.
    fn privacy_changed(&self, _webview: &tauri::Webview, _tab: u32) {}
    /// Whether every tab has the scripts `privacy_changed` asked for. Windows adds them some time
    /// after it is asked to: a page that starts before then has the ones before.
    #[cfg_attr(not(any(windows, feature = "e2e")), allow(dead_code))]
    fn scripts_settled(&self) -> bool {
        true
    }
    /// Shows the offline copy at `path` (offline.rs lets it load) in `webview`.
    fn open_file(&self, webview: &tauri::Webview, path: &Path) -> Result<(), String> {
        let url = url::Url::from_file_path(path).map_err(|_| "not a file path".to_string())?;
        webview.navigate(url).map_err(|e| e.to_string())
    }
    /// Shows `html` (the simplified view's document, reader.rs) in `webview` as if it came from
    /// `base_url`, the page's address.
    fn load_html(
        &self,
        _webview: &tauri::Webview,
        _html: &str,
        base_url: &str,
    ) -> Result<(), String> {
        Err(format!("{base_url}: no simplified view here"))
    }
    /// Tab `tab` closed.
    fn forget(&self, _tab: u32) {}
    /// The blocking is ready to install (WebKit compiles or loads its lists asynchronously).
    fn ready(&self) -> bool {
        true
    }
    /// Lists compiled in this run; the rest came from the store.
    fn compiled(&self) -> usize {
        0
    }
}

/// No blocking (an OS without an adapter).
pub struct NoEngine;

impl Engine for NoEngine {
    fn prepare(&self, _: &Path) -> Result<(), String> {
        Ok(())
    }
    fn install(&self, _: &tauri::Webview, _: u32) -> Result<(), String> {
        Ok(())
    }
}

/// The WebKit lists for the enabled filter lists and My filters: (store identifier, JSON file).
/// Identifiers carry the core's key (`ct-<key>-<n>`, `ct-user-<key>`), so a list is compiled once per
/// content and loaded from the store afterwards. With an unchanged key the core names the files
/// without writing them; `force` writes them again (macOS deletes them once WebKit has the lists).
#[cfg(any(target_os = "macos", target_os = "linux"))]
pub(crate) fn content_rules(
    core_dir: &Path,
    force: bool,
) -> Result<Vec<(String, std::path::PathBuf)>, String> {
    let dir = core_dir.join("content_rules");
    {
        let args = serde_json::json!({"dir": dir.to_string_lossy(), "force": force}).to_string();
        let answer = ct_core::platform::dispatch::call("adblock.contentRules", &args);
        let v: serde_json::Value = serde_json::from_str(&answer).map_err(|e| e.to_string())?;
        let info = v
            .get("ok")
            .ok_or_else(|| format!("contentRules: {answer}"))?;
        let short = |k: &str| k.chars().take(16).collect::<String>();
        let path = |f: &str| {
            if Path::new(f).is_absolute() {
                f.into()
            } else {
                dir.join(f)
            }
        };
        let key = short(info["key"].as_str().unwrap_or_default());
        let mut out: Vec<_> = info["files"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|f| f.as_str())
            .enumerate()
            .map(|(n, f)| (format!("ct-{key}-{n}"), path(f)))
            .collect();
        if let Some(f) = info["user_file"].as_str() {
            out.push((
                format!(
                    "ct-user-{}",
                    short(info["user_key"].as_str().unwrap_or_default())
                ),
                path(f),
            ));
        }
        Ok(out)
    }
}

/// [`content_rules`], written again (`force`) when a file it names is gone: Linux keeps the JSON.
#[cfg(target_os = "linux")]
pub(crate) fn rule_files(core_dir: &Path) -> Result<Vec<(String, std::path::PathBuf)>, String> {
    let files = content_rules(core_dir, false)?;
    if files.iter().all(|(_, p)| p.exists()) {
        Ok(files)
    } else {
        content_rules(core_dir, true)
    }
}

pub fn engine() -> Box<dyn Engine> {
    #[cfg(target_os = "macos")]
    return Box::new(macos::MacEngine::default());
    #[cfg(target_os = "linux")]
    return Box::new(linux::LinuxEngine::default());
    #[cfg(windows)]
    return Box::new(windows::WinEngine);
    #[allow(unreachable_code)]
    Box::new(NoEngine)
}

/// Runs the browser's own `js` in a page. It is never the page's person's click: WebView2 gives
/// ExecuteScript a user gesture (for 5 s the page could open windows, start sound or open another
/// app), so Windows runs it as DevTools does, without one.
pub fn run(webview: &tauri::Webview, js: impl Into<String>) -> Result<(), String> {
    #[cfg(windows)]
    return windows::evaluate(webview, js.into(), None);
    #[cfg(not(windows))]
    webview.eval(js).map_err(|e| e.to_string())
}

/// The same, with the script's value as JSON for `done` ("null" when it has none or it threw).
pub fn ask(
    webview: &tauri::Webview,
    js: impl Into<String>,
    done: impl Fn(String) + Send + 'static,
) -> Result<(), String> {
    #[cfg(windows)]
    return windows::evaluate(webview, js.into(), Some(Box::new(done)));
    #[cfg(not(windows))]
    webview
        .eval_with_callback(js, done)
        .map_err(|e| e.to_string())
}

/// The print panel for `webview`'s page.
pub fn print(webview: &tauri::Webview) -> Result<(), String> {
    #[cfg(windows)]
    return windows::print(webview);
    #[cfg(not(windows))]
    webview.print().map_err(|e| e.to_string())
}

/// Back (or forward) in `webview`'s history, as the toolbar's button does.
pub fn step(webview: &tauri::Webview, back: bool) -> Result<(), String> {
    #[cfg(windows)]
    return windows::step(webview, back);
    #[cfg(not(windows))]
    run(
        webview,
        if back {
            "history.back()"
        } else {
            "history.forward()"
        },
    )
}

/// DevTools' `method` on `webview`: the e2e's input, which WebView2 takes for the person's.
#[cfg(all(windows, feature = "e2e"))]
pub fn devtools(
    webview: &tauri::Webview,
    method: &'static str,
    params: serde_json::Value,
) -> Result<(), String> {
    windows::devtools(webview, method, params, |_, _| {})
}

/// What a `$redirect` rule puts in a request's place: the type and the body of the core's
/// `data:<type>;base64,<body>`. WebKit's rules have no replacements.
#[cfg(any(windows, test))]
fn replacement(data_url: &str) -> Option<(&str, Vec<u8>)> {
    use base64::Engine as _;
    let (kind, body) = data_url.strip_prefix("data:")?.split_once(";base64,")?;
    let body = base64::engine::general_purpose::STANDARD
        .decode(body)
        .ok()?;
    Some((kind, body))
}

/// The context that called and its message in DevTools' Runtime.bindingCalled event, when a
/// page called the binding the pages post through (pagekit::BINDING).
#[cfg(any(windows, test))]
fn binding_payload(json: &str) -> Option<(i64, String)> {
    let v = serde_json::from_str::<serde_json::Value>(json).ok()?;
    if v.get("name")?.as_str()? != crate::pagekit::BINDING {
        return None;
    }
    let context = v.get("executionContextId")?.as_i64()?;
    Some((context, v.get("payload")?.as_str()?.to_string()))
}

/// DevTools' Runtime.evaluate answer as ExecuteScript gives one (engine/windows.rs): the value as
/// JSON, else "null".
#[cfg(any(windows, test))]
fn devtools_value(ok: bool, json: &str) -> String {
    let value = ok
        .then(|| serde_json::from_str::<serde_json::Value>(json).ok())
        .flatten()
        .filter(|v| v.get("exceptionDetails").is_none())
        .and_then(|v| v.pointer("/result/value").cloned());
    value.map_or_else(|| "null".to_string(), |v| v.to_string())
}

#[cfg(test)]
mod tests {
    use super::{binding_payload, devtools_value, replacement};

    #[test]
    fn a_replacement_is_the_type_and_the_body_of_its_address() {
        assert_eq!(
            replacement("data:application/javascript;base64,KGZ1bmN0aW9uKCl7fSkoKQ=="),
            Some(("application/javascript", b"(function(){})()".to_vec()))
        );
        assert_eq!(
            replacement("data:text/plain;base64,"),
            Some(("text/plain", vec![]))
        );
        assert_eq!(replacement("data:text/plain,hello"), None);
        assert_eq!(replacement("https://a.example/ad.js"), None);
    }

    #[test]
    fn binding_calls_read_as_page_messages() {
        let call = |name: &str, payload: &str| {
            serde_json::json!({"name": name, "payload": payload, "executionContextId": 3})
                .to_string()
        };
        let body = r#"{"k":"cosmetic","h":"https://a.example/"}"#;
        assert_eq!(
            binding_payload(&call(crate::pagekit::BINDING, body)),
            Some((3, body.to_string()))
        );
        assert_eq!(binding_payload(&call("other", body)), None);
        assert_eq!(
            binding_payload(r#"{"name":"__ctSend","executionContextId":3}"#),
            None
        );
        // Without the context it came from, nobody can tell whether a frame posted it.
        assert_eq!(
            binding_payload(r#"{"name":"__ctSend","payload":"{}"}"#),
            None
        );
        assert_eq!(binding_payload("not json"), None);
    }

    #[test]
    fn devtools_answers_read_as_execute_script_ones() {
        let v = |json| devtools_value(true, json);
        assert_eq!(v(r#"{"result":{"type":"boolean","value":true}}"#), "true");
        assert_eq!(
            v(r#"{"result":{"type":"number","value":3,"description":"3"}}"#),
            "3"
        );
        assert_eq!(
            v(r#"{"result":{"type":"string","value":"a\"b"}}"#),
            r#""a\"b""#
        );
        assert_eq!(v(r#"{"result":{"type":"undefined"}}"#), "null");
        let threw = r#"{"result":{"type":"object","subtype":"error"},"exceptionDetails":{"exceptionId":1}}"#;
        assert_eq!(v(threw), "null");
        assert_eq!(devtools_value(false, ""), "null");
    }
}
