mod filter_store;

pub use filter_store::FsFilterStore;

use std::fs::{self, File};
use std::io::Write;
use std::path::Path;

/// Write to `<path>.tmp`, fsync, then rename over `path`: readers see the old or the new file,
/// never a half-written one.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension(match path.extension() {
        Some(e) => format!("{}.tmp", e.to_string_lossy()),
        None => "tmp".into(),
    });
    let mut f = File::create(&tmp)?;
    f.write_all(bytes)?;
    f.sync_all()?;
    fs::rename(&tmp, path)
}
