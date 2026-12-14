//! What the page about to load may do (docs/03 §6.9, Android `applySite`): the site's row in
//! Site settings, settled against the defaults in Settings. Engines apply it before the page's
//! first script runs.

use ct_core::api::sites;
use ct_core::domain::model::{PermissionState, SitePermission};

/// One page's rights, read once per main-frame navigation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Policy {
    pub javascript: bool,
    /// The page may open windows without a click.
    pub popups: bool,
    /// The site's own user agent; `None` is the browser's.
    pub user_agent: Option<String>,
    pub sound: bool,
    /// Images from the network load (`data:` images always do).
    pub images: bool,
}

impl Default for Policy {
    fn default() -> Self {
        Policy {
            javascript: true,
            popups: false,
            user_agent: None,
            sound: true,
            images: true,
        }
    }
}

/// Images for a site (docs/decisions/2026-12-07-setelan-via.md §5.5, iOS `ImageRules.blocks`):
/// Allow and Block decide; `Default` is "Only on Wi-Fi", which holds them on a network that
/// costs money.
pub fn images_allowed(state: PermissionState, expensive: bool) -> bool {
    match state {
        PermissionState::Allow => true,
        PermissionState::Block => false,
        PermissionState::Default => !expensive,
    }
}

/// The policy of the site of `url`; a page that is not on the web gets the defaults.
pub fn for_url(url: &str) -> Policy {
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return Policy::default();
    }
    let state = |p| sites::site_permission(url.to_string(), p);
    Policy {
        javascript: state(SitePermission::Javascript) != PermissionState::Block,
        popups: state(SitePermission::Popups) == PermissionState::Allow,
        user_agent: site_user_agent(url),
        sound: state(SitePermission::Sound) != PermissionState::Block,
        images: images_allowed(
            state(SitePermission::Images),
            crate::network_cost::expensive(),
        ),
    }
}

fn site_user_agent(url: &str) -> Option<String> {
    let choice = sites::get_site_settings(url.to_string()).ok()?.user_agent;
    if choice.is_empty() {
        return None;
    }
    user_agent(&choice, &sites::user_agent_presets())
}

/// The string a site's choice stands for (docs/decisions/2026-12-07-setelan-via.md §5.2): `""`
/// and `desktop` are the desktop browser's own, `iphone` and `android` the core's presets,
/// `custom:<text>` the text.
pub fn user_agent(choice: &str, presets: &serde_json::Value) -> Option<String> {
    if let Some(text) = choice.strip_prefix("custom:") {
        let text = text.trim();
        return (!text.is_empty()).then(|| text.to_string());
    }
    match choice {
        "iphone" | "android" => presets.get(choice)?.as_str().map(str::to_string),
        _ => None,
    }
}

/// Windows asked for by a page without a click where pop-ups are not allowed (Windows: WebView2
/// tells the engine only after the app has the address; tabs.rs `popup` asks here before it
/// opens the tab).
#[cfg_attr(not(windows), allow(dead_code))]
static REFUSED: std::sync::Mutex<Vec<(u32, String)>> = std::sync::Mutex::new(Vec::new());

#[cfg_attr(not(windows), allow(dead_code))]
fn same_address(url: &str) -> String {
    url.parse::<tauri::Url>()
        .map_or_else(|_| url.to_string(), |u| u.to_string())
}

/// The engine refuses the window tab `tab` asked for at `url`.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn refuse_window(tab: u32, url: &str) {
    let mut refused = REFUSED.lock().unwrap();
    if refused.len() >= 64 {
        refused.remove(0);
    }
    refused.push((tab, same_address(url)));
}

/// True, once, for a window the engine refused.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn window_refused(tab: u32, url: &str) -> bool {
    let key = same_address(url);
    let mut refused = REFUSED.lock().unwrap();
    match refused.iter().position(|(t, u)| *t == tab && *u == key) {
        Some(i) => {
            refused.remove(i);
            true
        }
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn presets() -> serde_json::Value {
        serde_json::json!({ "iphone": "Mozilla/5.0 (iPhone)", "android": "Mozilla/5.0 (Linux; Android 16)" })
    }

    #[test]
    fn the_desktop_choice_is_the_browser_s_own() {
        assert_eq!(user_agent("", &presets()), None);
        assert_eq!(user_agent("desktop", &presets()), None);
    }

    #[test]
    fn presets_and_custom_strings() {
        assert_eq!(
            user_agent("iphone", &presets()).as_deref(),
            Some("Mozilla/5.0 (iPhone)")
        );
        assert_eq!(
            user_agent("android", &presets()).as_deref(),
            Some("Mozilla/5.0 (Linux; Android 16)")
        );
        assert_eq!(
            user_agent("custom:Foo/1.0", &presets()).as_deref(),
            Some("Foo/1.0")
        );
        assert_eq!(user_agent("custom:", &presets()), None);
        assert_eq!(user_agent("custom:  ", &presets()), None);
        assert_eq!(user_agent("blackberry", &presets()), None);
    }

    #[test]
    fn a_refused_window_is_refused_once_for_its_tab() {
        refuse_window(901, "https://ads.example");
        assert!(!window_refused(902, "https://ads.example/"));
        assert!(!window_refused(901, "https://other.example/"));
        assert!(window_refused(901, "https://ads.example/"));
        assert!(!window_refused(901, "https://ads.example/"));
    }

    #[test]
    fn images_follow_the_site_then_the_network() {
        assert!(!images_allowed(PermissionState::Block, false));
        assert!(images_allowed(PermissionState::Allow, true));
        assert!(!images_allowed(PermissionState::Default, true));
        assert!(images_allowed(PermissionState::Default, false));
    }

    #[test]
    fn a_page_off_the_web_gets_the_defaults() {
        assert_eq!(for_url("about:blank"), Policy::default());
        assert_eq!(for_url("file:///x"), Policy::default());
        assert!(Policy::default().javascript);
        assert!(!Policy::default().popups);
        assert_eq!(Policy::default().user_agent, None);
        assert!(Policy::default().sound);
        assert!(Policy::default().images);
    }
}
