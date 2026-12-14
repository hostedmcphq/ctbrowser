//! The Rust core in process (ADR-31): started once, when the chrome reports the system's language
//! and time zone (`boot`), on the app's data folder; then the ad blocking engine loads.
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use ct_core::domain::model::{CoreConfig, Flavor};
use tauri::{AppHandle, Manager};

static STARTED: OnceLock<PathBuf> = OnceLock::new();

/// `<app data>/prod`, or `/dev` in debug builds, so a development run never touches real data.
pub fn data_dir(app: &AppHandle) -> Result<PathBuf, String> {
    let base = app.path().app_data_dir().map_err(|e| e.to_string())?;
    Ok(base.join(if cfg!(debug_assertions) {
        "dev"
    } else {
        "prod"
    }))
}

/// The region of a BCP 47 tag, lower case ("en-US" → "us", "zh-Hant-TW" → "tw"); "" without one.
pub fn country(locale: &str) -> String {
    locale
        .split(['-', '_'])
        .skip(1)
        .find(|p| p.len() == 2 && p.chars().all(|c| c.is_ascii_alphabetic()))
        .map(str::to_ascii_lowercase)
        .unwrap_or_default()
}

/// The core's data folder, once started.
/// The data folder this run uses: CT_DESKTOP_DATA in e2e, else the app's own (`data_dir`).
pub fn folder(app: &AppHandle) -> Result<PathBuf, String> {
    match std::env::var("CT_DESKTOP_DATA") {
        Ok(d) if cfg!(feature = "e2e") => Ok(d.into()),
        _ => data_dir(app),
    }
}

/// The cache folder this run uses: inside CT_DESKTOP_DATA in e2e (never the owner's), else the
/// app's own.
#[cfg_attr(windows, allow(dead_code))] // Share image's folder; Windows shares the address.
pub fn cache_folder(app: &AppHandle) -> Result<PathBuf, String> {
    match std::env::var("CT_DESKTOP_DATA") {
        Ok(d) if cfg!(feature = "e2e") => Ok(PathBuf::from(d).join("cache")),
        _ => app.path().app_cache_dir().map_err(|e| e.to_string()),
    }
}

pub fn dir() -> Option<PathBuf> {
    STARTED.get().cloned()
}

/// Starts the core on `dir` (once; later calls return the first folder) and loads its engine.
pub fn start(dir: &Path, locale: &str, utc_offset_minutes: i32) -> Result<PathBuf, String> {
    if let Some(done) = STARTED.get() {
        return Ok(done.clone());
    }
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    ct_core::api::init::init_core(CoreConfig {
        data_dir: dir.to_string_lossy().into_owned(),
        flavor: if cfg!(debug_assertions) {
            Flavor::Dev
        } else {
            Flavor::Prod
        },
        locale: locale.to_string(),
        country: country(locale),
        total_ram_mb: crate::ram::total_ram_mb(),
        utc_offset_minutes,
    })
    .map_err(|e| format!("core: {e:?}"))?;
    let loaded = ct_core::platform::dispatch::call("adblock.loadEngine", "{}");
    if !loaded.starts_with("{\"ok\"") {
        eprintln!("engine: {loaded}");
    }
    Ok(STARTED.get_or_init(|| dir.to_path_buf()).clone())
}

#[cfg(test)]
mod tests {
    use super::country;

    #[test]
    fn country_is_the_two_letter_region() {
        assert_eq!(country("en-US"), "us");
        assert_eq!(country("pt-BR"), "br");
        assert_eq!(country("zh-Hant-TW"), "tw");
        assert_eq!(country("es-419"), "");
        assert_eq!(country("id"), "");
    }
}
