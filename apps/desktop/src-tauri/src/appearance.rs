//! Appearance (P4 Task 7): the theme and the language Settings › Appearance picks.
use tauri::{AppHandle, Manager};

use crate::{i18n, overlay, tabs::Tabs, window};

/// The app's theme for the `theme` setting: light or dark; anything else follows the device.
pub fn theme(setting: &str) -> Option<tauri::Theme> {
    match setting {
        "light" => Some(tauri::Theme::Light),
        "dark" => Some(tauri::Theme::Dark),
        _ => None,
    }
}

/// The saved theme and language, applied (main thread): the theme at once; a new language draws
/// the app menu again and reloads every chrome and overlay, which ask for the text as they start.
pub fn apply(app: &AppHandle) {
    let Ok(s) = ct_core::api::settings::get_settings() else {
        return;
    };
    app.set_theme(theme(&s.theme));
    match i18n::switch(app, &i18n::effective(&s.language, &i18n::system())) {
        Ok(true) => {
            #[cfg(target_os = "macos")]
            if let Ok(m) = crate::menu::app_menu(app) {
                let _ = app.set_menu(m);
            }
            for n in app.state::<Tabs>().windows() {
                for label in [window::chrome(n), overlay::label(n)] {
                    if let Some(w) = app.get_webview(&label) {
                        let _ = w.reload();
                    }
                }
            }
        }
        Ok(false) => {}
        Err(e) => eprintln!("language: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_follows_the_setting() {
        assert_eq!(theme("dark"), Some(tauri::Theme::Dark));
        assert_eq!(theme("light"), Some(tauri::Theme::Light));
        assert_eq!(theme("system"), None);
        assert_eq!(theme(""), None);
    }
}
