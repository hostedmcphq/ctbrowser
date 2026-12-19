//! The WebKit cache of the normal tabs, in every profile together, kept under [`LIMIT`] as on Android and iOS (docs/09 §2.3
//! rule 6): WebKit sizes it from the free disk space and has no setting for it, so the app counts it
//! at start and every [`EVERY`], and clears it (`site_data::clear_all`) once it grew past the limit.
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

/// Main's cache in `main` and the other profiles' below `stores`, where WebKit keeps a folder per
/// data store with its cache beside its storage.
pub fn total(main: &Path, stores: &Path) -> u64 {
    let others = std::fs::read_dir(stores).into_iter().flatten().flatten();
    let caches =
        |store: PathBuf| size(&store.join("NetworkCache")) + size(&store.join("CacheStorage"));
    size(main) + others.map(|e| caches(e.path())).sum::<u64>()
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
    let (Ok(caches), Ok(home)) = (app.path().cache_dir(), app.path().home_dir()) else {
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
    let stores = home
        .join("Library/WebKit")
        .join(bundle.as_deref().unwrap_or(&exe))
        .join("WebsiteDataStore");
    let app = app.clone();
    let _ = std::thread::Builder::new()
        .name("web-cache".into())
        .spawn(move || {
            loop {
                if total(&dir, &stores) > LIMIT
                    && let Err(e) = crate::site_data::clear_all(&app, false, true)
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
    fn the_limit_is_100_mib_checked_every_6_hours() {
        assert_eq!(LIMIT, 100 * 1024 * 1024);
        assert_eq!(EVERY, std::time::Duration::from_secs(6 * 3600));
    }

    #[test]
    fn every_profile_counts_towards_the_limit() {
        let dir = folder("profiles");
        let (main, stores) = (dir.join("main"), dir.join("stores"));
        std::fs::create_dir_all(&main).unwrap();
        std::fs::write(main.join("a"), [0u8; 10]).unwrap();
        for id in ["one", "two"] {
            for part in ["NetworkCache", "CacheStorage", "LocalStorage"] {
                std::fs::create_dir_all(stores.join(id).join(part)).unwrap();
                std::fs::write(stores.join(id).join(part).join("b"), [0u8; 100]).unwrap();
            }
        }
        assert_eq!(
            total(&main, &stores),
            10 + 2 * 200,
            "caches only, no storage"
        );
        assert_eq!(total(&main, &dir.join("none")), 10);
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
