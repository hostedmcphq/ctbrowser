//! The WebKit cache of the normal tabs, kept under [`LIMIT`] as on Android and iOS (docs/09 §2.3
//! rule 6): WebKit sizes it from the free disk space and has no setting for it, so the app counts it
//! at start and every [`EVERY`], and clears it (`site_data::clear`) once it grew past the limit.
#![cfg_attr(not(target_os = "macos"), allow(dead_code))] // Linux and Windows: later.
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const LIMIT: u64 = 100 * 1024 * 1024;
pub const EVERY: Duration = Duration::from_secs(6 * 3600);

/// Bytes in the files below `dir`; 0 when it is not there.
pub fn size(dir: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    entries
        .flatten()
        .map(|e| match e.file_type() {
            Ok(t) if t.is_dir() => size(&e.path()),
            Ok(t) if t.is_file() => e.metadata().map(|m| m.len()).unwrap_or(0),
            _ => 0,
        })
        .sum()
}

pub fn over(dir: &Path, limit: u64) -> bool {
    size(dir) > limit
}

/// WebKit's cache folder: `<Caches>/<bundle identifier>/WebKit`, the executable's name for a run
/// outside an app bundle (e2e).
pub fn webkit_dir(caches: &Path, bundle: Option<&str>, exe: &str) -> PathBuf {
    caches.join(bundle.unwrap_or(exe)).join("WebKit")
}

/// Counts and trims the cache on its own thread for the app's life.
#[cfg(target_os = "macos")]
pub fn start(app: &tauri::AppHandle) {
    use tauri::Manager;
    let Ok(caches) = app.path().cache_dir() else {
        return;
    };
    let bundle = objc2_foundation::NSBundle::mainBundle()
        .bundleIdentifier()
        .map(|s| s.to_string());
    let exe = std::env::current_exe()
        .ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
        .unwrap_or_default();
    let dir = webkit_dir(&caches, bundle.as_deref(), &exe);
    let app = app.clone();
    let _ = std::thread::Builder::new()
        .name("web-cache".into())
        .spawn(move || {
            loop {
                if over(&dir, LIMIT)
                    && let Err(e) = crate::site_data::clear(&app, None, false, true)
                {
                    eprintln!("web cache: {e}");
                }
                std::thread::sleep(EVERY);
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("ct-web-cache-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn size_counts_every_file_below_the_folder() {
        let dir = folder("size");
        std::fs::create_dir_all(dir.join("NetworkCache/Records")).unwrap();
        std::fs::write(dir.join("salt"), [0u8; 100]).unwrap();
        std::fs::write(dir.join("NetworkCache/Records/a"), [0u8; 500]).unwrap();
        assert_eq!(size(&dir), 600);
    }

    #[test]
    fn a_missing_folder_is_empty() {
        assert_eq!(size(std::path::Path::new("/no/such/ct-folder")), 0);
    }

    #[test]
    fn over_only_past_the_limit() {
        let dir = folder("over");
        std::fs::write(dir.join("a"), [0u8; 300]).unwrap();
        assert!(!over(&dir, 300));
        assert!(over(&dir, 299));
    }

    #[test]
    fn the_limit_is_100_mib_checked_every_6_hours() {
        assert_eq!(LIMIT, 100 * 1024 * 1024);
        assert_eq!(EVERY, std::time::Duration::from_secs(6 * 3600));
    }

    #[test]
    fn webkit_keeps_its_cache_under_the_bundle_identifier() {
        let caches = std::path::Path::new("/Users/me/Library/Caches");
        assert_eq!(
            webkit_dir(caches, Some("com.ctbrowser"), "ctbrowser"),
            caches.join("com.ctbrowser/WebKit")
        );
        assert_eq!(
            webkit_dir(caches, None, "ctbrowser"),
            caches.join("ctbrowser/WebKit")
        );
    }
}
