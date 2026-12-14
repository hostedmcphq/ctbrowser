//! `logs/panic.log` (docs/02 §1, docs/07 §6): one line per panic in the core, without full
//! URLs. Past 256 KB the file moves to `panic.log.1`, so two files at most. It leaves the phone
//! only when the person shares it from Settings → About → Share diagnostics (ADR-27).

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::panic::PanicHookInfo;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use crate::domain::time::{day_key, now_ms};

pub const MAX_BYTES: u64 = 256 * 1024;

static PATH: OnceLock<PathBuf> = OnceLock::new();

/// Records every panic of the process under `data_dir`, then runs the hook that was set before.
/// The first call wins; later calls (a second `init_core`) change nothing.
pub fn install(data_dir: &Path) {
    if PATH.set(data_dir.join("logs").join("panic.log")).is_err() {
        return;
    }
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let line = line(now_ms(), info);
        log::error!("{line}");
        if let Some(path) = PATH.get() {
            let _ = append(path, &line);
        }
        previous(info);
    }));
}

fn line(ms: i64, info: &PanicHookInfo) -> String {
    let message = info
        .payload()
        .downcast_ref::<&str>()
        .map(|s| s.to_string())
        .or_else(|| info.payload().downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "panic".into());
    let at = info
        .location()
        .map(|l| format!("{}:{}", l.file(), l.line()))
        .unwrap_or_default();
    let thread = std::thread::current().name().unwrap_or("?").to_string();
    format!(
        "{} [{thread}] {at}: {}",
        stamp(ms),
        without_urls(&message).replace('\n', " ")
    )
}

/// `2026-12-04 10:22:01Z`
pub fn stamp(ms: i64) -> String {
    let d = day_key(ms, 0);
    let s = ms.div_euclid(1000).rem_euclid(86_400);
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}Z",
        d / 10_000,
        d / 100 % 100,
        d % 100,
        s / 3600,
        s / 60 % 60,
        s % 60
    )
}

/// Adds `line`; a file already at [MAX_BYTES] becomes `panic.log.1` first.
pub fn append(path: &Path, line: &str) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    if fs::metadata(path).is_ok_and(|m| m.len() >= MAX_BYTES) {
        let mut old = path.as_os_str().to_owned();
        old.push(".1");
        fs::rename(path, old)?;
    }
    let mut file = OpenOptions::new().create(true).append(true).open(path)?;
    writeln!(file, "{line}")
}

/// A panic message may quote the page being checked: every `scheme://host/rest` keeps its
/// scheme and host only.
pub fn without_urls(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find("://") {
        let scheme = rest[..i]
            .rfind(|c: char| !(c.is_ascii_alphanumeric() || c == '+' || c == '-' || c == '.'))
            .map_or(0, |j| {
                j + rest[j..].chars().next().map_or(1, char::len_utf8)
            });
        if scheme == i {
            out.push_str(&rest[..i + 3]);
            rest = &rest[i + 3..];
            continue;
        }
        let after = &rest[i + 3..];
        let end = after.find(is_url_end).unwrap_or(after.len());
        let host_end = after[..end].find(['/', '?', '#']).unwrap_or(end);
        out.push_str(&rest[..i + 3]);
        out.push_str(&after[..host_end]);
        if host_end < end {
            out.push_str("/…");
        }
        rest = &after[end..];
    }
    out.push_str(rest);
    out
}

fn is_url_end(c: char) -> bool {
    c.is_whitespace() || matches!(c, '"' | '\'' | '`' | '<' | '>' | ')' | ']' | '}' | ',')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls_keep_scheme_and_host_only() {
        assert_eq!(
            without_urls(
                "bad request https://news.example.co.id/a/b?id=7#x, then \"http://t.co/q\""
            ),
            "bad request https://news.example.co.id/…, then \"http://t.co/…\""
        );
        assert_eq!(without_urls("no address here"), "no address here");
        assert_eq!(without_urls("https://example.com"), "https://example.com");
        assert_eq!(without_urls(":// at the start"), ":// at the start");
    }

    #[test]
    fn stamps_are_utc() {
        assert_eq!(stamp(0), "1970-01-01 00:00:00Z");
        // 2026-11-03 23:30:00 UTC
        assert_eq!(stamp(1_793_748_600_000), "2026-11-03 23:30:00Z");
    }

    #[test]
    fn a_full_log_moves_aside() {
        let dir = std::env::temp_dir().join(format!("ct-panic-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join("logs").join("panic.log");
        append(&path, "first").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "first\n");
        fs::write(&path, vec![b'x'; MAX_BYTES as usize]).unwrap();
        append(&path, "second").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "second\n");
        assert_eq!(
            fs::metadata(dir.join("logs").join("panic.log.1"))
                .unwrap()
                .len(),
            MAX_BYTES
        );
        fs::remove_dir_all(&dir).unwrap();
    }
}
