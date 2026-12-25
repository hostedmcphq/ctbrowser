//! Links from other apps (docs/09 §11.5, default browser; Task 7 of the week 35 plan): the
//! addresses macOS hands over (`RunEvent::Opened`) and those on the command line (Linux and Windows
//! start the browser with the link). They open as new tabs once the session is back; web
//! addresses only.
use std::sync::Mutex;

use tauri::{AppHandle, Manager};

use crate::tabs::Tabs;

/// Links that came before the app finished starting; None once it has.
static PENDING: Mutex<Option<Vec<String>>> = Mutex::new(Some(Vec::new()));

fn web(url: &str) -> bool {
    (url.starts_with("http://") || url.starts_with("https://"))
        && url::Url::parse(url).is_ok_and(|u| u.host_str().is_some_and(|h| !h.is_empty()))
}

/// The web addresses among the program's arguments (the first is the program itself).
pub fn from_args(args: &[String]) -> Vec<String> {
    args.iter().skip(1).filter(|a| web(a)).cloned().collect()
}

/// Opens `urls` (web addresses only) as new tabs in the focused window, or a new window; the
/// last one is active. Before the app has started they wait for `booted`. Any thread.
pub fn open(app: &AppHandle, urls: Vec<String>) {
    let urls: Vec<String> = urls.into_iter().filter(|u| web(u)).collect();
    if urls.is_empty() {
        return;
    }
    if let Some(waiting) = PENDING.lock().unwrap().as_mut() {
        waiting.extend(urls);
        return;
    }
    let a = app.clone();
    let _ = app.run_on_main_thread(move || {
        let tabs = a.state::<Tabs>();
        let window = match tabs.focused() {
            Some(w) => Ok(w),
            None => tabs.new_window(&a, None),
        };
        let Ok(w) = window else {
            return;
        };
        for url in urls {
            // Not the error itself: it carries the address, and stderr may end up in the
            // system's log.
            if tabs.open(&a, w, &url, false).is_err() {
                eprintln!("open: an address another app gave was not opened");
            }
        }
    });
}

/// The session is back: links that waited open now.
pub fn booted(app: &AppHandle) {
    let waiting = PENDING.lock().unwrap().take().unwrap_or_default();
    open(app, waiting);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn from_args_keeps_web_addresses() {
        let args: Vec<String> = [
            "ctbrowser",
            "-psn_0_1",
            "https://a.example/",
            "file:///etc/passwd",
            "http://b.example",
            "https://",
        ]
        .map(String::from)
        .to_vec();
        assert_eq!(from_args(&args), ["https://a.example/", "http://b.example"]);
        assert!(from_args(&["https://only-the-program.example/".to_string()]).is_empty());
    }
}
