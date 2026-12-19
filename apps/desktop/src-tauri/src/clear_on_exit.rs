//! Clear data on exit (docs/decisions/2026-12-07-setelan-via.md §5.3; Android ClearOnExit): quitting
//! clears what goes at once (history, the saved tabs), and every start clears every chosen kind,
//! cookies and the cache too, before tabs come back and before any page loads. A crash or a forced
//! quit therefore still leaves nothing behind at the next start. It covers every profile.
use ct_core::domain::model::{ClearRange, TabSession};
use tauri::AppHandle;

/// The kinds, in the core's order (`CLEAR_ON_EXIT_TYPES`).
pub const ALL: [&str; 4] = ["tabs", "history", "cookies", "cache"];

/// `clear_on_exit_types` as kinds in the core's order; unknown ones are dropped.
pub fn kinds(csv: &str) -> Vec<&'static str> {
    ALL.into_iter()
        .filter(|k| csv.split(',').any(|p| p.trim() == *k))
        .collect()
}

/// The chosen kinds, or none when Clear data on exit is off.
fn chosen() -> Vec<&'static str> {
    match ct_core::api::settings::get_settings() {
        Ok(s) if s.clear_on_exit => kinds(&s.clear_on_exit_types),
        _ => Vec::new(),
    }
}

/// The core's part, in every profile: history and the saved tabs. True when the tabs went.
fn clear_core(kinds: &[&str]) -> bool {
    let types = kinds.iter().map(|k| k.to_string()).collect();
    if let Err(e) = ct_core::api::profiles::clear_others(types) {
        eprintln!("clear on exit, other profiles: {e:?}");
    }
    if kinds.contains(&"history") {
        if let Err(e) = ct_core::api::history::clear_history(ClearRange::All) {
            eprintln!("clear on exit, history: {e:?}");
        }
        // The kept site icons name the sites visited.
        crate::favicons::forget_all();
    }
    let tabs = kinds.contains(&"tabs");
    if tabs && let Err(e) = ct_core::api::settings::save_session(TabSession::default(), None) {
        eprintln!("clear on exit, tabs: {e:?}");
    }
    tabs
}

/// The app quits: history and the saved tabs go now (after the session was saved).
pub fn at_quit() {
    clear_core(&chosen());
}

/// The app starts: every chosen kind goes before the session comes back. True when the tabs were
/// cleared (the session is then not restored).
pub fn at_start(app: &AppHandle) -> bool {
    let kinds = chosen();
    if kinds.is_empty() {
        return false;
    }
    let tabs = clear_core(&kinds);
    let (cookies, cache) = (kinds.contains(&"cookies"), kinds.contains(&"cache"));
    if (cookies || cache)
        && let Err(e) = crate::site_data::clear_all(app, cookies, cache)
    {
        eprintln!("clear on exit, site data: {e}");
    }
    tabs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_keep_known_in_order() {
        assert_eq!(
            kinds("cache, tabs,nope,history"),
            vec!["tabs", "history", "cache"]
        );
        assert_eq!(kinds(""), Vec::<&str>::new());
        assert_eq!(kinds("cookies"), vec!["cookies"]);
    }
}
