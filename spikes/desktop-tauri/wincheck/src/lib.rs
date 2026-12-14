//! The Engine trait as in src-tauri/src/engine/mod.rs, and the Windows engine file itself.
use std::path::Path;

pub trait Engine: Send + Sync {
    fn prepare(&self, core_dir: &Path) -> Result<(), String>;
    fn install(&self, webview: &tauri::Webview) -> Result<(), String>;
    fn ready(&self) -> bool {
        true
    }
}

#[cfg(windows)]
#[path = "../../src-tauri/src/engine/windows.rs"]
pub mod windows;
