//! The browser's own User-Agent on macOS. WKWebView's default ends before the two tokens Safari
//! adds, and sites then take a page for an app's embedded view: Google serves its plain results
//! page and some sign-ins refuse. Android does the same for WebView (TabWebViews `browserUa`).
use std::sync::OnceLock;

use objc2_foundation::{NSBundle, NSProcessInfo, NSString};

/// WebKit's own part, the same on every Mac since macOS 11.
const WEBKIT: &str =
    "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko)";

/// WebKit's User-Agent with Safari's two tokens, for Safari `version`.
pub fn with_safari(version: &str) -> String {
    format!("{WEBKIT} Version/{version} Safari/605.1.15")
}

/// The Safari that ships with macOS `major.minor`, for a Mac whose Safari cannot be read: the
/// system's own number since macOS 26, three ahead before it (macOS 15 has Safari 18).
pub fn safari_of(major: i64, minor: i64) -> String {
    let major = if major >= 26 { major } else { major + 3 };
    format!("{major}.{minor}")
}

/// A version as Safari's Info.plist gives it ("27.2", "18.5.1"), when it is one.
pub fn clean(version: &str) -> Option<&str> {
    let version = version.trim();
    let number = |part: &str| !part.is_empty() && part.chars().all(|c| c.is_ascii_digit());
    (version.contains('.') && version.split('.').all(number)).then_some(version)
}

/// The User-Agent of a page whose site asks for no other (Site settings).
pub fn own() -> &'static str {
    static OWN: OnceLock<String> = OnceLock::new();
    OWN.get_or_init(|| {
        let key = NSString::from_str("CFBundleShortVersionString");
        let installed = NSBundle::bundleWithPath(&NSString::from_str("/Applications/Safari.app"))
            .and_then(|safari| safari.objectForInfoDictionaryKey(&key))
            .and_then(|v| v.downcast_ref::<NSString>().map(|s| s.to_string()));
        let version = match installed.as_deref().and_then(clean) {
            Some(v) => v.to_string(),
            None => {
                let os = NSProcessInfo::processInfo().operatingSystemVersion();
                safari_of(os.majorVersion as i64, os.minorVersion as i64)
            }
        };
        with_safari(&version)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_own_agent_ends_as_safari_s() {
        assert_eq!(
            with_safari("27.2"),
            "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/27.2 Safari/605.1.15"
        );
    }

    #[test]
    fn safari_follows_the_system_s_number() {
        assert_eq!(safari_of(27, 2), "27.2");
        assert_eq!(safari_of(26, 0), "26.0");
        assert_eq!(safari_of(15, 5), "18.5");
        assert_eq!(safari_of(13, 0), "16.0");
    }

    #[test]
    fn only_a_version_is_taken_from_safari() {
        assert_eq!(clean("27.2"), Some("27.2"));
        assert_eq!(clean(" 18.5.1 "), Some("18.5.1"));
        for no in [
            "",
            "beta",
            "18.5 (Preview)",
            "1..2",
            ".5",
            "5.",
            "1.2\r\nX: y",
        ] {
            assert_eq!(clean(no), None, "{no:?}");
        }
    }

    /// This Mac's own: Safari's tokens, with a version.
    #[test]
    fn this_mac_has_an_own_agent() {
        let own = own();
        assert!(own.starts_with("Mozilla/5.0 (Macintosh;"), "{own}");
        assert!(own.ends_with(" Safari/605.1.15"), "{own}");
        let version = own
            .split(" Version/")
            .nth(1)
            .and_then(|r| r.split(' ').next());
        assert!(version.and_then(clean).is_some(), "{own}");
    }
}
