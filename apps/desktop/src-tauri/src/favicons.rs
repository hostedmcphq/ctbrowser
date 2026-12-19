//! Site icons (docs/superpowers/plans/2026-12-09-desktop-p1-ui.md, Task 2): the page fetches its own
//! icon in its own connection (pagekit/favicon.js, so Secure DNS and its cookie rules hold) and
//! posts it as a data URL. Only real images of at most 64 KB are kept: in memory for 500 hosts, and
//! on disk for normal tabs, in the active profile's folder (`<data>/favicons` for Main). Incognito icons stay with their tab.
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// The largest icon kept.
pub const MAX_BYTES: usize = 64 * 1024;
/// Hosts kept in memory and on disk.
pub const MAX_HOSTS: usize = 500;

/// A data URL from the page, as a clean data URL of its real image type; None otherwise.
pub fn accept(data_url: &str) -> Option<String> {
    use base64::Engine;
    let engine = base64::engine::general_purpose::STANDARD;
    let (_, encoded) = data_url.strip_prefix("data:")?.split_once(";base64,")?;
    if encoded.len() > MAX_BYTES / 3 * 4 + 8 {
        return None;
    }
    let bytes = engine.decode(encoded.trim()).ok()?;
    if bytes.is_empty() || bytes.len() > MAX_BYTES {
        return None;
    }
    Some(format!(
        "data:{};base64,{}",
        kind(&bytes)?,
        engine.encode(&bytes)
    ))
}

/// The image type by the file's first bytes (what it says it is does not count).
fn kind(b: &[u8]) -> Option<&'static str> {
    if b.starts_with(&[0x89, b'P', b'N', b'G']) {
        return Some("image/png");
    }
    if b.starts_with(&[0, 0, 1, 0]) {
        return Some("image/x-icon");
    }
    if b.starts_with(b"GIF8") {
        return Some("image/gif");
    }
    if b.starts_with(&[0xff, 0xd8, 0xff]) {
        return Some("image/jpeg");
    }
    if b.len() > 12 && &b[..4] == b"RIFF" && &b[8..12] == b"WEBP" {
        return Some("image/webp");
    }
    // SVG: text that starts as XML or SVG and holds an <svg> element (an <img> never runs its scripts).
    let head = String::from_utf8_lossy(&b[..b.len().min(512)]);
    let head = head.trim_start_matches('\u{feff}').trim_start();
    ((head.starts_with("<svg") || head.starts_with("<?xml")) && head.contains("<svg"))
        .then_some("image/svg+xml")
}

/// The file name for `host`: lower case, letters, digits, dots and hyphens only; None for
/// anything else (no paths out of the folder).
fn file_name(host: &str) -> Option<String> {
    let name = host.to_ascii_lowercase();
    let ok = !name.is_empty()
        && name.len() <= 253
        && !name.starts_with('.')
        && !name.contains("..")
        && name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'.' || c == b'-');
    ok.then_some(name)
}

/// Memory cache: newest last.
static MEMORY: Mutex<VecDeque<(String, String)>> = Mutex::new(VecDeque::new());

fn remember_in(
    memory: &mut VecDeque<(String, String)>,
    disk: Option<&Path>,
    host: &str,
    data: &str,
    incognito: bool,
) {
    if incognito {
        return;
    }
    memory.retain(|(h, _)| h != host);
    memory.push_back((host.to_string(), data.to_string()));
    while memory.len() > MAX_HOSTS {
        memory.pop_front();
    }
    let (Some(dir), Some(name)) = (disk, file_name(host)) else {
        return;
    };
    if std::fs::create_dir_all(dir).is_err() || std::fs::write(dir.join(name), data).is_err() {
        return;
    }
    // The oldest go once there are more than MAX_HOSTS.
    let mut files: Vec<(std::time::SystemTime, PathBuf)> = std::fs::read_dir(dir)
        .map(|entries| {
            entries
                .flatten()
                .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
                .collect()
        })
        .unwrap_or_default();
    if files.len() > MAX_HOSTS {
        files.sort();
        for (_, path) in files.iter().take(files.len() - MAX_HOSTS) {
            let _ = std::fs::remove_file(path);
        }
    }
}

fn get_in(memory: &VecDeque<(String, String)>, disk: Option<&Path>, host: &str) -> Option<String> {
    if let Some((_, data)) = memory.iter().rev().find(|(h, _)| h == host) {
        return Some(data.clone());
    }
    let data = std::fs::read_to_string(disk?.join(file_name(host)?)).ok()?;
    data.starts_with("data:image/").then_some(data)
}

fn dir() -> Option<PathBuf> {
    crate::core::dir().map(|d| crate::profiles::icons_in(&d, &crate::profiles::active_id()))
}

/// Another profile opens: the icons in memory are the old one's.
pub fn profile_left() {
    MEMORY.lock().unwrap().clear();
}

/// Clear data on exit: the icons of every profile.
pub fn forget_all() {
    for dir in crate::profiles::icon_dirs() {
        forget_in(&mut MEMORY.lock().unwrap(), Some(&dir), 0);
    }
}

fn forget_in(memory: &mut VecDeque<(String, String)>, disk: Option<&Path>, since_ms: i64) {
    memory.clear();
    let Some(dir) = disk else {
        return;
    };
    let since = std::time::UNIX_EPOCH + std::time::Duration::from_millis(since_ms.max(0) as u64);
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let newer = entry
            .metadata()
            .and_then(|m| m.modified())
            .is_ok_and(|t| t >= since);
        if newer {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

/// History was cleared from `since_ms` (0: all of it): icons kept since then go, and the memory
/// cache empties (its hosts are the sites visited).
pub fn forget_since(since_ms: i64) {
    forget_in(&mut MEMORY.lock().unwrap(), dir().as_deref(), since_ms);
}

/// Keeps `host`'s icon (a data URL from `accept`); incognito ones are not kept at all.
pub fn remember(host: &str, data: &str, incognito: bool) {
    remember_in(
        &mut MEMORY.lock().unwrap(),
        dir().as_deref(),
        host,
        data,
        incognito,
    );
}

/// `host`'s icon, from memory or disk.
pub fn get(host: &str) -> Option<String> {
    get_in(&MEMORY.lock().unwrap(), dir().as_deref(), host)
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::Engine;

    fn url(mime: &str, bytes: &[u8]) -> String {
        format!(
            "data:{mime};base64,{}",
            base64::engine::general_purpose::STANDARD.encode(bytes)
        )
    }

    const PNG: &[u8] = &[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 13];

    #[test]
    fn accept_takes_images_by_their_bytes() {
        assert_eq!(
            accept(&url("application/octet-stream", PNG)),
            Some(url("image/png", PNG))
        );
        assert_eq!(accept(&url("image/png", b"<!doctype html><title>x")), None);
        let big = [PNG, &vec![0u8; 70 * 1024]].concat();
        assert_eq!(accept(&url("image/png", &big)), None);
        let svg = b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>";
        assert_eq!(
            accept(&url("text/plain", svg)),
            Some(url("image/svg+xml", svg))
        );
        let ico = [0u8, 0, 1, 0, 1, 0, 16, 16];
        assert_eq!(
            accept(&url("image/x-icon", &ico)),
            Some(url("image/x-icon", &ico))
        );
        assert_eq!(accept("javascript:alert(1)"), None);
        assert_eq!(accept("data:image/png;base64,***"), None);
    }

    #[test]
    fn cache_keeps_500_hosts() {
        let mut memory = VecDeque::new();
        let icon = url("image/png", PNG);
        for i in 0..510 {
            remember_in(&mut memory, None, &format!("h{i}.example"), &icon, false);
        }
        assert_eq!(memory.len(), MAX_HOSTS);
        assert_eq!(get_in(&memory, None, "h0.example"), None);
        assert_eq!(get_in(&memory, None, "h509.example"), Some(icon));
    }

    #[test]
    fn forget_since_clears_memory_and_newer_files() {
        let dir = std::env::temp_dir().join(format!("ct-favicons-forget-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut memory = VecDeque::new();
        let icon = url("image/png", PNG);
        remember_in(&mut memory, Some(&dir), "seen.example", &icon, false);
        forget_in(&mut memory, Some(&dir), 0);
        assert!(memory.is_empty());
        assert_eq!(get_in(&memory, Some(&dir), "seen.example"), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn incognito_never_reaches_disk() {
        let dir = std::env::temp_dir().join(format!("ct-favicons-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut memory = VecDeque::new();
        let icon = url("image/png", PNG);
        remember_in(&mut memory, Some(&dir), "secret.example", &icon, true);
        assert!(memory.is_empty());
        assert!(!dir.exists() || std::fs::read_dir(&dir).unwrap().next().is_none());
        remember_in(&mut memory, Some(&dir), "open.example", &icon, false);
        let fresh = VecDeque::new();
        assert_eq!(
            get_in(&fresh, Some(&dir), "open.example"),
            Some(icon),
            "read back from disk"
        );
        assert_eq!(get_in(&fresh, Some(&dir), "../etc/passwd"), None);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
