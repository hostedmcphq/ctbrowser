//! User agent per site (docs/decisions/2026-12-07-setelan-via.md §5.2). The presets for the other
//! platform live here, in one place, and are updated with each release; on its own platform a
//! preset comes from the device's own user agent instead.

/// Safari on an iPhone (iOS 27.2; Safari keeps the OS part at 18_6 since iOS 26).
pub const IPHONE: &str = "Mozilla/5.0 (iPhone; CPU iPhone OS 18_6 like Mac OS X) \
    AppleWebKit/605.1.15 (KHTML, like Gecko) Version/27.2 Mobile/15E148 Safari/604.1";

/// Chrome on Android in its reduced form (Chrome 158).
pub const ANDROID: &str = "Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 \
    (KHTML, like Gecko) Chrome/158.0.0.0 Mobile Safari/537.36";

/// Longest custom user agent kept.
pub const MAX_CUSTOM: usize = 512;

/// `""` (the browser's own), `desktop`, `iphone`, `android`, or `custom:` followed by 1 to
/// [`MAX_CUSTOM`] characters without control characters and not only spaces.
pub fn valid(value: &str) -> bool {
    match value {
        "" | "desktop" | "iphone" | "android" => true,
        _ => value.strip_prefix("custom:").is_some_and(|t| {
            !t.trim().is_empty()
                && t.chars().count() <= MAX_CUSTOM
                && !t.chars().any(char::is_control)
        }),
    }
}
