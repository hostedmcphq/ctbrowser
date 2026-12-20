//! The app's text in 13 languages (docs/superpowers/plans/2026-12-09-desktop-screens.md, Task 1):
//! `ui/i18n/<tag>.json`, made from Android's strings.xml by tool/make_desktop_strings.py, read from the
//! app's own assets (as ui/ship.mjs writes them) once the system's language is known. The native menus use it here; the chrome
//! gets the same map through the `strings` command.
use std::collections::HashMap;
use std::sync::{Condvar, Mutex, RwLock};
use std::time::Duration;

use tauri::AppHandle;

/// The 13 locales (tool/locales.json): primary language subtag -> our tag.
const LOCALES: [(&str, &str); 13] = [
    ("en", "en"),
    ("id", "id"),
    ("es", "es-419"),
    ("pt", "pt-BR"),
    ("de", "de"),
    ("fr", "fr"),
    ("ru", "ru"),
    ("tr", "tr"),
    ("ja", "ja"),
    ("ko", "ko"),
    ("hi", "hi"),
    ("vi", "vi"),
    ("ar", "ar"),
];

/// The languages Settings › Appearance offers: Android's `Language.kt` SUPPORTED, in its order,
/// each in its own words (data, not keys). The chrome draws the list (ui/src/screens/settings.ts);
/// the tests check that each tag picks its own text.
#[cfg(test)]
pub const LANGUAGES: [(&str, &str); 13] = [
    ("en", "English"),
    ("id", "Bahasa Indonesia"),
    ("es-419", "Español (Latinoamérica)"),
    ("pt-BR", "Português (Brasil)"),
    ("de", "Deutsch"),
    ("fr", "Français"),
    ("ru", "Русский"),
    ("tr", "Türkçe"),
    ("ja", "日本語"),
    ("ko", "한국어"),
    ("hi", "हिन्दी"),
    ("vi", "Tiếng Việt"),
    ("ar", "العربية"),
];

struct Strings {
    locale: &'static str,
    map: HashMap<String, String>,
}

/// The text in use: set by `load` at boot, replaced by `switch` (Settings › Appearance).
static STRINGS: RwLock<Option<Strings>> = RwLock::new(None);

/// The system's language tag, as the first chrome reported it at boot.
static SYSTEM: Mutex<String> = Mutex::new(String::new());

/// The language the app shows: the setting when it is not empty, else the system's.
pub fn effective(setting: &str, system: &str) -> String {
    if setting.is_empty() {
        system.to_string()
    } else {
        setting.to_string()
    }
}

pub fn set_system(tag: &str) {
    *SYSTEM.lock().unwrap() = tag.to_string();
}

pub fn system() -> String {
    SYSTEM.lock().unwrap().clone()
}

/// Shut until something happens, then open for good.
struct Gate {
    open: Mutex<bool>,
    changed: Condvar,
}

impl Gate {
    const fn new() -> Self {
        Self {
            open: Mutex::new(false),
            changed: Condvar::new(),
        }
    }

    fn open(&self) {
        *self.open.lock().unwrap() = true;
        self.changed.notify_all();
    }

    /// Whether it is open, waiting `timeout` at most.
    fn wait(&self, timeout: Duration) -> bool {
        let open = self.open.lock().unwrap();
        let (open, _) = self
            .changed
            .wait_timeout_while(open, timeout, |open| !*open)
            .unwrap();
        *open
    }
}

/// `load` ran, whether it found the text or not.
static LOADED: Gate = Gate::new();

/// Waits until the language's text was loaded (`timeout` at most); whether it was. A window's
/// overlay asks for the text when its page starts, which can be before the first chrome's `boot`.
pub fn wait_loaded(timeout: Duration) -> bool {
    LOADED.wait(timeout)
}

/// Our locale for a system language tag (`id-ID`, `pt_PT`, the old `in`); English when we lack it.
pub fn pick(tag: &str) -> &'static str {
    let primary = tag
        .split(['-', '_'])
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    let primary = if primary == "in" {
        "id".to_string()
    } else {
        primary
    };
    LOCALES
        .iter()
        .find(|(p, _)| *p == primary)
        .map_or("en", |(_, t)| t)
}

/// Loads the text of `tag`'s locale at boot (once; later calls keep the first).
pub fn load(app: &AppHandle, tag: &str) -> Result<(), String> {
    let loaded = if STRINGS.read().unwrap().is_some() {
        Ok(())
    } else {
        read(app, tag)
    };
    LOADED.open();
    loaded
}

/// Settings › Appearance › Language: the text of `tag`'s locale replaces the text in use; whether
/// the locale changed (the menus and the chrome then draw again).
pub fn switch(app: &AppHandle, tag: &str) -> Result<bool, String> {
    if STRINGS
        .read()
        .unwrap()
        .as_ref()
        .is_some_and(|s| s.locale == pick(tag))
    {
        return Ok(false);
    }
    read(app, tag).map(|_| true)
}

fn read(app: &AppHandle, tag: &str) -> Result<(), String> {
    let locale = pick(tag);
    let list = |name: &str| -> Result<Vec<String>, String> {
        let path = format!("i18n/{name}.json");
        let asset = app
            .asset_resolver()
            .get(path.clone())
            .ok_or_else(|| format!("no {path}"))?;
        serde_json::from_slice(&asset.bytes).map_err(|e| format!("{path}: {e}"))
    };
    let map = named(list("keys")?, list(locale)?);
    *STRINGS.write().unwrap() = Some(Strings { locale, map });
    Ok(())
}

/// The texts of a language by their names: both lists are in the same order, with an empty text where the
/// language has none.
fn named(keys: Vec<String>, texts: Vec<String>) -> HashMap<String, String> {
    let all = keys.into_iter().zip(texts);
    all.filter(|(_, text)| !text.is_empty()).collect()
}

/// Tests read English straight from the generated file (no app to resolve assets).
#[cfg(test)]
pub fn english() {
    let map = serde_json::from_str(include_str!("../../ui/i18n/en.json")).expect("en.json");
    let mut strings = STRINGS.write().unwrap();
    if strings.is_none() {
        *strings = Some(Strings { locale: "en", map });
    }
}

/// The locale in use ("en" before `load`).
pub fn locale() -> &'static str {
    STRINGS.read().unwrap().as_ref().map_or("en", |s| s.locale)
}

/// The whole map, for the chrome.
pub fn strings() -> HashMap<String, String> {
    STRINGS
        .read()
        .unwrap()
        .as_ref()
        .map(|s| s.map.clone())
        .unwrap_or_default()
}

/// The text of `key`; the key itself when it is unknown (a missing string shows, not a blank).
pub fn tr(key: &str) -> String {
    STRINGS
        .read()
        .unwrap()
        .as_ref()
        .and_then(|s| s.map.get(key).cloned())
        .unwrap_or_else(|| key.to_string())
}

/// `key` with `{1}`, `{2}`, … filled from `args`.
pub fn tr_args(key: &str, args: &[&str]) -> String {
    fill(&tr(key), args)
}

/// The plural form of `key` for `n`, with n in `{1}`.
pub fn tr_plural(key: &str, n: u64) -> String {
    match STRINGS.read().unwrap().as_ref() {
        Some(s) => plural_in(&s.map, s.locale, key, n),
        None => key.to_string(),
    }
}

fn plural_in(map: &HashMap<String, String>, locale: &str, key: &str, n: u64) -> String {
    let form = map
        .get(&format!("{key}.{}", category(locale, n)))
        .or_else(|| map.get(key));
    match form {
        Some(text) => fill(text, &[&n.to_string()]),
        None => key.to_string(),
    }
}

/// Replaces `{1}`, `{2}`, … with `args`; a place without an argument stays as it is.
fn fill(text: &str, args: &[&str]) -> String {
    let mut out = text.to_string();
    for (i, arg) in args.iter().enumerate() {
        out = out.replace(&format!("{{{}}}", i + 1), arg);
    }
    out
}

/// The CLDR plural category of the whole number `n` in `locale` (the 13 of tool/locales.json).
pub fn category(locale: &str, n: u64) -> &'static str {
    let lang = locale.split('-').next().unwrap_or_default();
    let (n10, n100) = (n % 10, n % 100);
    let millions = n != 0 && n.is_multiple_of(1_000_000);
    match lang {
        "ja" | "ko" | "vi" | "id" => "other",
        "en" | "de" | "tr" => {
            if n == 1 {
                "one"
            } else {
                "other"
            }
        }
        "hi" => {
            if n <= 1 {
                "one"
            } else {
                "other"
            }
        }
        "fr" | "pt" => {
            if n <= 1 {
                "one"
            } else if millions {
                "many"
            } else {
                "other"
            }
        }
        "es" => {
            if n == 1 {
                "one"
            } else if millions {
                "many"
            } else {
                "other"
            }
        }
        "ru" => {
            if n10 == 1 && n100 != 11 {
                "one"
            } else if (2..=4).contains(&n10) && !(12..=14).contains(&n100) {
                "few"
            } else {
                "many"
            }
        }
        "ar" => match n {
            0 => "zero",
            1 => "one",
            2 => "two",
            _ if (3..=10).contains(&n100) => "few",
            _ if (11..=99).contains(&n100) => "many",
            _ => "other",
        },
        _ => "other",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn effective_language_prefers_the_setting() {
        assert_eq!(effective("de", "id-ID"), "de");
        assert_eq!(effective("", "id-ID"), "id-ID");
    }

    #[test]
    fn texts_get_their_names_back_and_empty_ones_none() {
        let list = |l: &[&str]| l.iter().map(|s| s.to_string()).collect();
        let map = named(list(&["a", "a.few", "b"]), list(&["A", "", "B"]));
        assert_eq!(map.len(), 2);
        assert_eq!((map["a"].as_str(), map["b"].as_str()), ("A", "B"));
    }

    #[test]
    fn switch_to_unknown_language_falls_back_to_english() {
        assert_eq!(pick("xx-YY"), "en");
    }

    #[test]
    fn the_languages_are_androids_thirteen_in_order() {
        let tags: Vec<&str> = LANGUAGES.iter().map(|(t, _)| *t).collect();
        assert_eq!(
            tags,
            [
                "en", "id", "es-419", "pt-BR", "de", "fr", "ru", "tr", "ja", "ko", "hi", "vi", "ar"
            ]
        );
        assert!(
            LANGUAGES.iter().all(|(t, _)| pick(t) == *t),
            "each one picks itself"
        );
    }

    #[test]
    fn a_gate_holds_until_it_opens_then_stays_open() {
        let gate = std::sync::Arc::new(Gate::new());
        assert!(!gate.wait(std::time::Duration::from_millis(20)));
        let waiting = gate.clone();
        let waiter = std::thread::spawn(move || waiting.wait(std::time::Duration::from_secs(5)));
        std::thread::sleep(std::time::Duration::from_millis(20));
        gate.open();
        assert!(waiter.join().unwrap());
        assert!(gate.wait(std::time::Duration::ZERO));
    }

    #[test]
    fn pick_maps_system_tags_to_our_locales() {
        assert_eq!(pick("id-ID"), "id");
        assert_eq!(pick("in"), "id");
        assert_eq!(pick("es-MX"), "es-419");
        assert_eq!(pick("pt-PT"), "pt-BR");
        assert_eq!(pick("en-GB"), "en");
        assert_eq!(pick("zh-CN"), "en");
        assert_eq!(pick("ar-EG"), "ar");
        assert_eq!(pick("de_DE"), "de");
        assert_eq!(pick(""), "en");
    }

    #[test]
    fn plural_categories_follow_cldr() {
        assert_eq!(category("en", 1), "one");
        assert_eq!(category("en", 2), "other");
        assert_eq!(category("ru", 3), "few");
        assert_eq!(category("ru", 5), "many");
        assert_eq!(category("ru", 21), "one");
        assert_eq!(category("ru", 11), "many");
        assert_eq!(category("ar", 0), "zero");
        assert_eq!(category("ar", 2), "two");
        assert_eq!(category("ar", 103), "few");
        assert_eq!(category("ar", 11), "many");
        assert_eq!(category("ar", 100), "other");
        assert_eq!(category("fr", 0), "one");
        assert_eq!(category("fr", 1_000_000), "many");
        assert_eq!(category("es-419", 1_000_000), "many");
        assert_eq!(category("pt-BR", 0), "one");
        assert_eq!(category("hi", 0), "one");
        assert_eq!(category("ja", 1), "other");
        assert_eq!(category("id", 1), "other");
    }

    #[test]
    fn args_fill_numbered_places() {
        assert_eq!(fill("{2} of {1}", &["a", "b"]), "b of a");
        assert_eq!(fill("{1}%", &["5"]), "5%");
        assert_eq!(fill("{3}", &["a"]), "{3}");
    }

    #[test]
    fn plural_text_picks_category_and_fills_n() {
        let map: std::collections::HashMap<String, String> = [
            ("ads".to_string(), "{1} ads".to_string()),
            ("ads.one".to_string(), "{1} ad".to_string()),
        ]
        .into();
        assert_eq!(plural_in(&map, "en", "ads", 1), "1 ad");
        assert_eq!(plural_in(&map, "en", "ads", 7), "7 ads");
        assert_eq!(plural_in(&map, "ru", "ads", 3), "3 ads");
        assert_eq!(plural_in(&map, "en", "nope", 2), "nope");
    }
}
