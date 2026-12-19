//! The Engine trait as in src-tauri/src/engine/mod.rs, and the Windows engine file itself, checked
//! from a Mac (`cargo check --target x86_64-pc-windows-msvc`): the full Windows build needs the
//! Windows SDK for SQLite's C code and tauri-build's resources.
use std::path::Path;

pub type Saved = Box<dyn FnOnce(Result<(), String>) + Send>;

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
    fn install(&self, webview: &tauri::Webview, tab: u32) -> Result<(), String>;
    fn refresh(&self, _core_dir: &Path) -> Result<(), String> {
        Ok(())
    }
    fn download(&self, _webview: &tauri::Webview, url: &str) -> Result<(), String> {
        Err(format!("{url}: no download here"))
    }
    fn save_page(&self, _webview: &tauri::Webview, path: &Path, done: Saved) {
        done(Err(format!("{}: no saving here", path.display())))
    }
    fn open_file(&self, _webview: &tauri::Webview, _path: &Path) -> Result<(), String> {
        Ok(())
    }
    fn load(
        &self,
        webview: &tauri::Webview,
        url: &url::Url,
        _headers: &[(&str, &str)],
    ) -> Result<(), String> {
        webview.navigate(url.clone()).map_err(|e| e.to_string())
    }
    fn privacy_changed(&self, _webview: &tauri::Webview, _tab: u32) {}
    fn load_html(
        &self,
        _webview: &tauri::Webview,
        _html: &str,
        base_url: &str,
    ) -> Result<(), String> {
        Err(format!("{base_url}: no simplified view here"))
    }
    fn forget(&self, _tab: u32) {}
    fn ready(&self) -> bool {
        true
    }
    fn compiled(&self) -> usize {
        0
    }
}

#[cfg(windows)]
#[path = "../../src-tauri/src/engine/windows.rs"]
pub mod windows;

/// The page logic the Windows engine runs on, the real file.
#[path = "../../src-tauri/src/pagekit.rs"]
pub mod pagekit;

/// The offline copies a page may load (pagekit::allowed), the real file.
#[path = "../../src-tauri/src/offline.rs"]
pub mod offline;

/// The file name rule offline.rs uses.
pub mod downloads {
    pub fn safe_name(name: &str) -> String {
        name.into()
    }
}

/// What the Windows engine calls in src-tauri/src/tabs.rs, with the real signatures.
pub mod tabs {
    /// The tab list, as far as site_data.rs asks it.
    pub struct Tabs;
    impl Tabs {
        pub fn windows(&self) -> Vec<u32> {
            Vec::new()
        }
        pub fn window_of(&self, _id: u32) -> Option<u32> {
            None
        }
        pub fn is_active(&self, _id: u32) -> bool {
            false
        }
        pub fn tab(&self, _id: u32) -> Option<TabInfo> {
            None
        }
    }
    pub struct TabInfo {
        pub incognito: bool,
    }
    pub fn profile_of(_id: u32) -> String {
        crate::profiles::active_id()
    }
    pub fn sign_in(_id: u32, _host: String, _http: bool, _reply: crate::prompts::Reply) {}
    pub fn external(_id: u32, _url: String, _gesture: bool) {}
    pub fn permission(
        _id: u32,
        _origin: String,
        _wanted: Vec<ct_core::domain::model::SitePermission>,
        _done: Box<dyn FnOnce(bool) + Send>,
    ) {
    }
    pub fn blocked(_id: u32, _url: String) {}
    pub fn page_message(_id: u32, _body: String) {}
    pub fn counted(_id: u32) {}
    pub fn load(_id: u32, _url: String) {}
    pub fn failed(
        _id: u32,
        _kind: crate::problem::Kind,
        _url: Option<String>,
        _code: Option<String>,
        _reason: Option<&'static str>,
    ) {
    }
    pub fn http_error(_id: u32, _url: String, _status: u16) {}
}

/// What the Windows files ask of src-tauri/src/profiles.rs, with the real signatures.
pub mod profiles {
    use std::path::{Path, PathBuf};

    use tauri::webview::WebviewBuilder;

    pub fn active_id() -> String {
        ct_core::domain::model::MAIN_PROFILE.into()
    }
    pub fn while_active<T>(_id: &str, act: impl FnOnce() -> T) -> Option<T> {
        Some(act())
    }
    pub fn icons_in(data: &Path, _id: &str) -> PathBuf {
        data.join("favicons")
    }
    pub fn icon_dirs() -> Vec<PathBuf> {
        Vec::new()
    }
    pub fn ids() -> Vec<String> {
        Vec::new()
    }
    pub fn web_kept(_app: &tauri::AppHandle, _id: &str) -> bool {
        false
    }
    pub fn on_web_data(
        _app: &tauri::AppHandle,
        builder: WebviewBuilder<tauri::Wry>,
        _profile: &str,
    ) -> tauri::Result<WebviewBuilder<tauri::Wry>> {
        Ok(builder)
    }
}

/// main.rs's `web_host`, with its body.
pub fn web_host(url: &str) -> Option<String> {
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return None;
    }
    url.parse::<tauri::Url>()
        .ok()?
        .host_str()
        .map(str::to_ascii_lowercase)
}

/// What a page may do (Site settings), the real file.
#[path = "../../src-tauri/src/site_policy.rs"]
pub mod site_policy;

/// Always use secure connections, the real file.
#[path = "../../src-tauri/src/https_first.rs"]
pub mod https_first;

/// Do Not Track, Global Privacy Control and Block WebRTC, the real file.
#[path = "../../src-tauri/src/privacy.rs"]
pub mod privacy;

/// Whether the network costs money, the real file.
#[path = "../../src-tauri/src/network_cost.rs"]
pub mod network_cost;

/// Sheets a page waits on, the real file.
#[path = "../../src-tauri/src/prompts.rs"]
pub mod prompts;

/// What a failed load shows, the real file.
#[path = "../../src-tauri/src/problem.rs"]
pub mod problem;

#[path = "../../src-tauri/src/ram.rs"]
pub mod ram;

/// The filter lists' HTTP: WinHTTP on Windows, the real file.
#[path = "../../src-tauri/src/fetch.rs"]
pub mod fetch;

/// Clearing site data: the WebView2 profile on Windows, the real file.
#[path = "../../src-tauri/src/site_data.rs"]
pub mod site_data;

/// The data folder, as src-tauri/src/core.rs gives it to Secure DNS.
pub mod core {
    pub fn folder(_app: &tauri::AppHandle) -> Result<std::path::PathBuf, String> {
        Err("wincheck".into())
    }
    pub fn dir() -> Option<std::path::PathBuf> {
        None
    }
}

/// Omnibox suggestions and the clipboard (Win32), the real file.
#[path = "../../src-tauri/src/suggest.rs"]
pub mod suggest;

/// The site panel's cookies (WebView2 cookie manager), the real file.
#[path = "../../src-tauri/src/site_info.rs"]
pub mod site_info;

/// Site icons the page logic keeps, the real file.
#[path = "../../src-tauri/src/favicons.rs"]
pub mod favicons;

/// Secure DNS: the proxy and DNS over HTTPS (through fetch.rs), the real files.
#[path = "../../src-tauri/src/secure_dns/mod.rs"]
pub mod secure_dns;

#[path = "../../src-tauri/src/main_thread.rs"]
pub mod main_thread;

pub mod window {
    pub fn chrome(n: u32) -> String {
        format!("chrome-w{n}")
    }
    pub fn label(n: u32) -> String {
        format!("w{n}")
    }
}

/// Ask before downloading: the Windows save dialog, the real file.
#[path = "../../src-tauri/src/save_panel.rs"]
pub mod save_panel;

/// Writing the clipboard (Win32), the real file.
#[path = "../../src-tauri/src/clipboard.rs"]
pub mod clipboard;

/// Share (Windows's share UI), the real file.
#[path = "../../src-tauri/src/share.rs"]
pub mod share;

/// The page's own menu (P2 Task 2), which pagekit's `menu` message fills in: the real file.
#[path = "../../src-tauri/src/page_menu.rs"]
pub mod page_menu;

/// src-tauri/src/i18n.rs, with the real signatures (the strings come from the app's resources).
pub mod i18n {
    pub fn tr(key: &str) -> String {
        key.into()
    }
    pub fn tr_args(key: &str, _args: &[&str]) -> String {
        key.into()
    }
}

/// Links to other apps: ShellExecuteW on Windows, the real file.
#[path = "../../src-tauri/src/apps.rs"]
pub mod apps;

/// The chrome's note, as apps.rs calls it.
pub mod menu {
    pub fn note(_app: &tauri::AppHandle, _n: u32, _text: String) {}
}
