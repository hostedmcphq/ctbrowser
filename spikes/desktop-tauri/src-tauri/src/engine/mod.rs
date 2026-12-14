//! Ad blocking per OS (docs/decisions/2026-12-07-desktop-tauri.md §3): `prepare` once with the
//! core's data folder, `install` on each page webview before its first navigation.
use std::path::Path;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
mod windows;

pub trait Engine: Send + Sync {
    fn prepare(&self, core_dir: &Path) -> Result<(), String>;
    fn install(&self, webview: &tauri::Webview) -> Result<(), String>;
    /// The blocking is ready to install (macOS compiles its lists asynchronously).
    fn ready(&self) -> bool {
        true
    }
}

/// No blocking: the `baseline` measurement, and OSes whose adapter is not written yet.
pub struct NoEngine;

impl Engine for NoEngine {
    fn prepare(&self, _: &Path) -> Result<(), String> {
        Ok(())
    }
    fn install(&self, _: &tauri::Webview) -> Result<(), String> {
        Ok(())
    }
}

/// The OS's engine; `CT_SPIKE=baseline` measures without one.
pub fn engine() -> Box<dyn Engine> {
    if std::env::var("CT_SPIKE").as_deref() == Ok("baseline") {
        return Box::new(NoEngine);
    }
    #[cfg(target_os = "macos")]
    return Box::new(macos::MacEngine::default());
    #[cfg(target_os = "linux")]
    return Box::new(linux::LinuxEngine::default());
    #[cfg(windows)]
    return Box::new(windows::WinEngine);
    #[allow(unreachable_code)]
    Box::new(NoEngine)
}
