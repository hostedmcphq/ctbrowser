#![allow(dead_code)]

use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use ct_core::app::AppContext;
use ct_core::domain::model::{CoreConfig, Flavor};

static N: AtomicU32 = AtomicU32::new(0);

/// Fresh data directory, removed when dropped.
pub struct TempDir(pub PathBuf);

impl TempDir {
    pub fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "ct_core_test_{tag}_{}_{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }

    pub fn path(&self) -> String {
        self.0.to_string_lossy().into_owned()
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub fn config(dir: &TempDir, locale: &str, ram_mb: u32) -> CoreConfig {
    CoreConfig {
        data_dir: dir.path(),
        flavor: Flavor::Dev,
        locale: locale.into(),
        country: String::new(),
        total_ram_mb: ram_mb,
        utc_offset_minutes: 420,
    }
}

pub fn context(dir: &TempDir) -> AppContext {
    AppContext::build(config(dir, "en", 3000)).unwrap()
}

/// Compiled in, so the tests also run on an emulator (tool/check.sh rust-device).
pub fn fixture(name: &str) -> String {
    match name {
        "adblock_cases.tsv" => include_str!("../fixtures/adblock_cases.tsv"),
        "adblock_fixture.txt" => include_str!("../fixtures/adblock_fixture.txt"),
        _ => panic!("unknown fixture {name}"),
    }
    .to_string()
}
