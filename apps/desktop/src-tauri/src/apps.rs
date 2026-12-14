//! Links to other apps (docs/superpowers/plans/2026-12-09-desktop-p2-page.md, Task 8): mailto:,
//! tel:, zoommtg: and the like. A tapped link opens with the system at once; one a page starts
//! by itself waits for the `app` sheet (Cancel or Open), one sheet per tab, later ones dropped.
//! The navigation itself never happens: the page stays. In the e2e build nothing opens: the
//! address is recorded as `open-with-os`.
use std::collections::HashSet;
use std::sync::Mutex;

use tauri::{AppHandle, Manager};

/// Tabs with an app sheet waiting.
#[derive(Default)]
struct Asking(Option<HashSet<u32>>);

impl Asking {
    /// Whether tab `tab` may show a sheet now (none of its own waits).
    fn start(&mut self, tab: u32) -> bool {
        self.0.get_or_insert_with(HashSet::new).insert(tab)
    }

    fn end(&mut self, tab: u32) {
        if let Some(s) = self.0.as_mut() {
            s.remove(&tab);
        }
    }
}

static ASKING: Mutex<Asking> = Mutex::new(Asking(None));

/// The sheet's words: the scheme, and the host when the address has one.
fn scheme_and_host(url: &str) -> (String, String) {
    match url.parse::<url::Url>() {
        Ok(u) => (
            u.scheme().to_string(),
            u.host_str().unwrap_or_default().to_string(),
        ),
        Err(_) => (
            url.split(':').next().unwrap_or_default().to_string(),
            String::new(),
        ),
    }
}

/// Tab `tab`'s page went to `url`, another app's address (main thread). `gesture`: the person
/// clicked it.
pub fn open(app: &AppHandle, tab: u32, url: String, gesture: bool) {
    if gesture {
        return launch(app, tab, &url);
    }
    if !ASKING.lock().unwrap().start(tab) {
        return;
    }
    #[cfg(feature = "e2e")]
    crate::e2e::record("app-sheet", &url);
    let (scheme, host) = scheme_and_host(&url);
    let data = serde_json::json!({ "scheme": scheme, "host": host });
    let a = app.clone();
    crate::prompts::ask(
        app,
        tab,
        "app",
        data,
        Box::new(move |answer| {
            ASKING.lock().unwrap().end(tab);
            if let crate::prompts::Answer::Value(v) = answer
                && v.as_bool() == Some(true)
            {
                launch(&a, tab, &url);
            }
        }),
    );
}

/// Opens `url` with the system; when no app takes it, the note says so.
fn launch(app: &AppHandle, tab: u32, url: &str) {
    if os_open(url) {
        return;
    }
    let (scheme, _) = scheme_and_host(url);
    if let Some(w) = app.state::<crate::tabs::Tabs>().window_of(tab) {
        crate::menu::note(
            app,
            w,
            crate::i18n::tr_args("x_could_not_be_opened", &[&scheme]),
        );
    }
}

#[cfg(feature = "e2e")]
fn os_open(url: &str) -> bool {
    crate::e2e::record("open-with-os", url);
    // An address the fixture names as having no app: the note's path.
    !url.starts_with("ctbrowser-none:")
}

#[cfg(all(target_os = "macos", not(feature = "e2e")))]
fn os_open(url: &str) -> bool {
    use objc2_app_kit::NSWorkspace;
    use objc2_foundation::{NSString, NSURL};
    let Some(u) = NSURL::URLWithString(&NSString::from_str(url)) else {
        return false;
    };
    let workspace = NSWorkspace::sharedWorkspace();
    workspace.URLForApplicationToOpenURL(&u).is_some() && workspace.openURL(&u)
}

#[cfg(all(target_os = "linux", not(feature = "e2e")))]
fn os_open(url: &str) -> bool {
    gtk::gio::AppInfo::launch_default_for_uri(url, None::<&gtk::gio::AppLaunchContext>).is_ok()
}

#[cfg(all(windows, not(feature = "e2e")))]
fn os_open(url: &str) -> bool {
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    use windows::core::{HSTRING, w};
    // Above 32 is success; an address no app takes gives SE_ERR_NOASSOC (31).
    let done = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            &HSTRING::from(url),
            None,
            None,
            SW_SHOWNORMAL,
        )
    };
    done.0 as usize > 32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_sheet_per_tab() {
        let mut asking = Asking::default();
        assert!(asking.start(1));
        assert!(
            !asking.start(1),
            "a second request while the sheet waits is dropped"
        );
        assert!(asking.start(2), "another tab has its own sheet");
        asking.end(1);
        assert!(asking.start(1), "after the answer the tab may ask again");
    }

    #[test]
    fn sheet_names_scheme_and_host() {
        assert_eq!(
            scheme_and_host("zoommtg://zoom.us/join?x=1"),
            ("zoommtg".into(), "zoom.us".into())
        );
        assert_eq!(
            scheme_and_host("mailto:a@b.example"),
            ("mailto".into(), String::new())
        );
        assert_eq!(
            scheme_and_host("ctbrowser-test:x"),
            ("ctbrowser-test".into(), String::new())
        );
    }
}
