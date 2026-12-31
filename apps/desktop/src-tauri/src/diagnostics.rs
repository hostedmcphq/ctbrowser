//! Share diagnostics (P4 Task 15; Android About.kt `Diagnostics`, docs/07 §6, ADR-27): versions, the
//! settings that change how pages load, the health of each filter list and the core's error log.
//! No web address, history, bookmark or anything typed; an address inside an error keeps its site.
use std::path::Path;
use std::sync::Mutex;

use tauri::{AppHandle, Manager};

/// The page of Report a broken site (docs/superpowers/specs/2026-12-31-site-report-and-week-design.md):
/// its address, its blocked requests, and what holds on it.
struct Page {
    url: tauri::Url,
    blocked: u32,
    adblock: bool,
    data_saver: bool,
}

/// The last reported page and its number, in memory only. The screen's own address has the number
/// alone, so the session and the omnibox never show the page's.
static REPORTED: Mutex<(u32, Option<Page>)> = Mutex::new((0, None));

/// Takes the page of tab `id` for a report: the address of the screen that shows it. None without a
/// web page.
pub fn report_page(app: &AppHandle, id: u32) -> Option<String> {
    let tab = app.state::<crate::tabs::Tabs>().tab(id)?;
    let url = tauri::Url::parse(&tab.url).ok()?;
    crate::web_host(&tab.url)?;
    let page = Page {
        blocked: ct_core::api::adblock::tab_stats(id).blocked,
        adblock: ct_core::api::adblock::is_site_enabled(tab.url.clone()),
        data_saver: ct_core::api::settings::saves_data(
            crate::network_cost::expensive(),
            Some(tab.url),
        ),
        url,
    };
    let mut last = REPORTED.lock().unwrap();
    *last = (last.0 + 1, Some(page));
    Some(format!("ctbrowser://about/report/{}", last.0))
}

/// The lines of reported page `n`, its address `full` or its site alone; None once another took its
/// place or the app was started again.
pub fn page_lines(n: u32, full: bool) -> Option<String> {
    let last = REPORTED.lock().unwrap();
    last.1
        .as_ref()
        .filter(|_| last.0 == n)
        .map(|p| p.lines(full))
}

impl Page {
    /// Never a name or password in the address.
    fn lines(&self, full: bool) -> String {
        let mut url = self.url.clone();
        let _ = url.set_username("");
        let _ = url.set_password(None);
        let address = if full {
            url.to_string()
        } else {
            format!("{}/…", url.origin().ascii_serialization())
        };
        format!(
            "Page {address}\n  blocked {}, ad blocking here {}, data saver here {}",
            self.blocked,
            on_off(self.adblock),
            on_off(self.data_saver)
        )
    }
}

/// Android's `URL_REST`, `([A-Za-z][A-Za-z0-9+.\-]*://[^/\s?#"'<>]+)[/?#][^\s"'<>]*` → `$1/…`:
/// `scheme://host` stays, the path, query and fragment after it become `/…`.
pub fn without_paths(text: &str) -> String {
    let b = text.as_bytes();
    let scheme = |c: u8| c.is_ascii_alphanumeric() || matches!(c, b'+' | b'.' | b'-');
    let ends_host =
        |c: char| c.is_whitespace() || matches!(c, '/' | '?' | '#' | '"' | '\'' | '<' | '>');
    let ends_rest = |c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '<' | '>');
    let mut out = String::with_capacity(text.len());
    let (mut copied, mut from) = (0, 0);
    while let Some(found) = text[from..].find("://") {
        let at = from + found;
        let mut start = at;
        while start > copied && scheme(b[start - 1]) {
            start -= 1;
        }
        // The scheme starts at its first letter.
        while start < at && !b[start].is_ascii_alphabetic() {
            start += 1;
        }
        let host = at + 3;
        let host_end = text[host..]
            .find(ends_host)
            .map_or(text.len(), |i| host + i);
        if start == at || host_end == host || !matches!(b.get(host_end), Some(b'/' | b'?' | b'#')) {
            from = host;
            continue;
        }
        let rest_end = text[host_end..]
            .find(ends_rest)
            .map_or(text.len(), |i| host_end + i);
        out.push_str(&text[copied..host_end]);
        out.push_str("/…");
        (copied, from) = (rest_end, rest_end);
    }
    out.push_str(&text[copied..]);
    out
}

/// The last `n` lines of `text`.
pub fn last_lines(text: &str, n: usize) -> Vec<&str> {
    let lines: Vec<&str> = text.lines().collect();
    lines[lines.len().saturating_sub(n)..].to_vec()
}

/// A day as `yyyy-MM-dd`, UTC, from unix ms (Hinnant's civil-from-days).
fn day(ms: i64) -> String {
    let z = ms.div_euclid(86_400_000) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

fn on_off(on: bool) -> &'static str {
    if on { "on" } else { "off" }
}

/// The system's name and version.
fn system() -> String {
    #[cfg(target_os = "macos")]
    {
        let v = objc2_foundation::NSProcessInfo::processInfo().operatingSystemVersion();
        format!(
            "macOS {}.{}.{}",
            v.majorVersion, v.minorVersion, v.patchVersion
        )
    }
    #[cfg(target_os = "linux")]
    {
        std::fs::read_to_string("/etc/os-release")
            .ok()
            .and_then(|f| {
                f.lines()
                    .find_map(|l| l.strip_prefix("PRETTY_NAME="))
                    .map(|v| v.trim_matches('"').to_string())
            })
            .unwrap_or_else(|| "Linux".into())
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        "Windows".into()
    }
}

/// The page engine and its version.
fn engine() -> String {
    let name = if cfg!(windows) {
        "WebView2"
    } else if cfg!(target_os = "linux") {
        "WebKitGTK"
    } else {
        "WebKit"
    };
    format!(
        "{name} {}",
        tauri::webview_version().unwrap_or_else(|_| "?".into())
    )
}

/// The last 100 lines of `panic.log` and the file it moved aside (rust infra::panic_log).
fn panic_log(dir: &Path) -> String {
    let text: String = ["panic.log.1", "panic.log"]
        .iter()
        .filter_map(|f| std::fs::read_to_string(dir.join(f)).ok())
        .collect::<Vec<_>>()
        .join("\n");
    last_lines(&text, 100).join("\n")
}

/// The whole report. Reads the core and files: off the main thread.
pub fn report(app: &AppHandle) -> String {
    let mut out = vec![
        format!(
            "CTBrowser {}, {}",
            app.package_info().version,
            if cfg!(debug_assertions) {
                "dev"
            } else {
                "prod"
            }
        ),
        format!(
            "{}, {}, {} MB RAM",
            system(),
            std::env::consts::ARCH,
            crate::ram::total_ram_mb()
        ),
        engine(),
    ];
    let settings = ct_core::api::settings::get_settings().ok();
    let language = settings.as_ref().map_or("", |s| s.language.as_str());
    out.push(format!(
        "Language {}",
        crate::i18n::effective(language, &crate::i18n::system())
    ));
    out.push(String::new());
    if let Some(s) = settings {
        let dns = if s.secure_dns.starts_with("https://") {
            "custom"
        } else {
            s.secure_dns.as_str()
        };
        let tabs = app.state::<crate::tabs::Tabs>();
        let open: usize = tabs
            .windows()
            .into_iter()
            .map(|w| {
                tabs.snapshot(w)
                    .tabs
                    .iter()
                    .filter(|t| !t.incognito)
                    .count()
            })
            .sum();
        out.push("Settings".into());
        out.push(format!(
            "  ad blocking {}, hide empty ad spaces {}, level {}",
            on_off(s.adblock),
            on_off(s.cosmetic),
            s.filter_preset
        ));
        out.push(format!(
            "  secure DNS {dns}{}, https-first {}, do not track {}",
            if dns != "off" && s.secure_dns_strict {
                " (only)"
            } else {
                ""
            },
            on_off(s.https_first),
            on_off(s.do_not_track)
        ));
        out.push(format!("  theme {}, text size {}%", s.theme, s.text_zoom));
        out.push(format!(
            "  tabs kept in memory {}, tabs open {open}",
            if s.max_live_tabs == 0 {
                "automatic".to_string()
            } else {
                s.max_live_tabs.to_string()
            }
        ));
        out.push(String::new());
    }
    let lists = ct_core::api::filters::list_filters().unwrap_or_default();
    let on: Vec<_> = lists.iter().filter(|l| l.enabled).collect();
    out.push(format!("Filter lists ({} of {} on)", on.len(), lists.len()));
    for l in on {
        let rules = l
            .rule_count
            .map_or("no rules yet".into(), |n| format!("{n} rules"));
        let updated = l
            .last_updated_at
            .map_or("never updated".into(), |ms| format!("updated {}", day(ms)));
        let error = l
            .last_error
            .as_deref()
            .map_or(String::new(), |e| format!(", error: {}", without_paths(e)));
        out.push(format!("  {}: {rules}, {updated}{error}", l.id));
    }
    out.push(String::new());
    out.push("Error log".into());
    let log = crate::core::dir()
        .map(|d| panic_log(&d.join("logs")))
        .unwrap_or_default();
    let lines: Vec<String> = log
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| format!("  {}", without_paths(l)))
        .collect();
    if lines.is_empty() {
        out.push("  (empty)".into());
    } else {
        out.extend(lines);
    }
    out.join("\n")
}

#[cfg(test)]
mod tests {
    use super::{Page, day, last_lines, without_paths};

    #[test]
    fn a_reported_page_shows_its_site_and_the_whole_address_only_when_asked() {
        let page = Page {
            url: "https://me:secret@news.example:8443/it's/story?id=7#a"
                .parse()
                .unwrap(),
            blocked: 12,
            adblock: true,
            data_saver: false,
        };
        assert_eq!(
            page.lines(false),
            "Page https://news.example:8443/…\n  blocked 12, ad blocking here on, data saver here off"
        );
        assert!(
            page.lines(true)
                .starts_with("Page https://news.example:8443/it's/story?id=7#a\n")
        );
    }

    #[test]
    fn addresses_keep_only_their_site() {
        assert_eq!(
            without_paths("panic at https://bank.example/account?id=7 now"),
            "panic at https://bank.example/… now"
        );
        assert_eq!(without_paths("no address"), "no address");
        assert_eq!(
            without_paths("see 'http://a.example?q=1' and ftp://b.example"),
            "see 'http://a.example/…' and ftp://b.example"
        );
        assert_eq!(without_paths("x 9ws://h.example#f"), "x 9ws://h.example/…");
        assert_eq!(without_paths("bad ://h.example/p"), "bad ://h.example/p");
    }

    #[test]
    fn only_the_last_lines() {
        assert_eq!(last_lines("a\nb\nc", 2), vec!["b", "c"]);
        assert_eq!(last_lines("a", 5), vec!["a"]);
    }

    #[test]
    fn days_are_utc_dates() {
        assert_eq!(day(0), "1970-01-01");
        assert_eq!(day(1_765_670_400_000), "2025-12-14");
    }
}
