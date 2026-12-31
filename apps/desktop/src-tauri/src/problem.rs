//! What a tab shows instead of a page that did not load (P2 Task 4): the failure's kind from each
//! engine's error codes (iOS `PageProblem.of`), and the HTTP status of the main document for an
//! error page that shows nothing (Android `EMPTY_PAGE_JS`). The chrome words it, as Android's
//! `ProblemPage` does (ui/src/problem.ts).
use serde::Serialize;

use crate::secure_dns::Unfound;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Offline,
    NotFound,
    TimedOut,
    Refused,
    Redirects,
    SecureDns,
    Other,
    HttpNotFound,
    HttpServer,
    HttpOther,
    Crashed,
    Certificate,
    Blocked,
    /// The site has no working https (Always use secure connections): `url` is the http address.
    NoHttps,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Problem {
    pub kind: Kind,
    /// The address that did not load: the omnibox keeps it.
    pub url: String,
    /// The engine's code as people can look it up ("NSURLErrorDomain -1003", "HTTP 404").
    pub code: Option<String>,
    /// Why the certificate failed (Certificate only).
    pub reason: Option<String>,
}

impl Problem {
    pub fn new(kind: Kind, url: impl Into<String>, code: Option<String>) -> Self {
        Self {
            kind,
            url: url.into(),
            code,
            reason: None,
        }
    }
}

/// The error's code as iOS shows it: the domain, then the number.
pub fn code(domain: &str, code: impl std::fmt::Display) -> String {
    format!("{domain} {code}")
}

/// macOS (NSURLErrorDomain, WebKitErrorDomain), iOS `PageProblem.of`'s codes. None: not a
/// failure to show (cancelled, or the load became a download or was stopped by a policy).
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn from_nsurl(domain: &str, code: i64) -> Option<Kind> {
    use Kind::*;
    Some(match (domain, code) {
        ("NSURLErrorDomain", -999) => return None,
        // 101 can't show the URL, 102 frame load interrupted (a download), 104 dropped by the
        // content blocker (the blocked page has its own path), 204 handed to a plug-in.
        ("WebKitErrorDomain", 101 | 102 | 104 | 204) => return None,
        ("NSURLErrorDomain", -1009 | -1020 | -1018) => Offline,
        ("NSURLErrorDomain", -1003 | -1006) => NotFound,
        ("NSURLErrorDomain", -1001) => TimedOut,
        ("NSURLErrorDomain", -1004 | -1005 | -1014) => Refused,
        ("NSURLErrorDomain", -1007) => Redirects,
        ("NSURLErrorDomain", -1206..=-1200) => Certificate,
        _ => Other,
    })
}

/// Linux (GLib error domains as WebKitGTK reports them). None as for `from_nsurl`.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn from_gerror(domain: &str, code: i32) -> Option<Kind> {
    use Kind::*;
    Some(match (domain, code) {
        // GIOErrorEnum CANCELLED; WebKitNetworkError CANCELLED; WebKitPolicyError
        // CANNOT_SHOW_MIME_TYPE and FRAME_LOAD_INTERRUPTED_BY_POLICY_CHANGE (a download).
        ("g-io-error-quark", 19)
        | ("WebKitNetworkError", 302)
        | ("WebKitPolicyError", 100 | 102) => {
            return None;
        }
        ("g-resolver-error-quark", 0) => NotFound,
        ("g-io-error-quark", 24) => TimedOut,
        ("g-io-error-quark", 37 | 39) => Refused,
        ("g-io-error-quark", 38) => Offline,
        // libsoup 3 SoupSessionError TOO_MANY_REDIRECTS; WebKit's own checks of a redirect (more
        // than 20 of them, or one to an address it will not follow) have no domain and no number.
        ("soup-session-error-quark", 2) | ("", 0) => Redirects,
        _ => Other,
    })
}

/// Windows (`COREWEBVIEW2_WEB_ERROR_STATUS`; engine/windows.rs checks the numbers against
/// webview2-com's constants). None as for `from_nsurl`.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn from_webview2(status: i32) -> Option<Kind> {
    use Kind::*;
    Some(match status {
        14 => return None,          // OPERATION_CANCELED
        1..=5 => Certificate,       // the certificate ones
        11 => Offline,              // DISCONNECTED
        13 => NotFound,             // HOST_NAME_NOT_RESOLVED
        7 => TimedOut,              // TIMEOUT
        6 | 9 | 10 | 12 => Refused, // SERVER_UNREACHABLE, CONNECTION_ABORTED, _RESET, CANNOT_CONNECT
        15 => Redirects,            // REDIRECT_FAILED
        _ => Other,
    })
}

/// What a main-frame navigation that WebView2 finished means for the tab (engine/windows.rs).
#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Debug, PartialEq, Eq)]
pub enum Ended {
    /// The site answered: a page loaded, or it asks for a sign-in (its sheet is up).
    Answered,
    /// An error status with a page of the site's: the status page only if it shows nothing.
    HttpError(u16),
    /// An error status with nothing in it, which WebView2 covers with its own page.
    HttpFailed(u16),
    /// The network failed.
    Failed(Kind),
    /// Nothing to show: stopped, a link that is a download, a cancel, a proxy sign-in.
    Nothing,
}

/// The ending from NavigationCompleted's `http` status, IsSuccess `ok` and WebErrorStatus `error`,
/// with `own_page` when ContentLoading said WebView2 put its own error page up. WebView2 commits
/// that page at the failed address, so a page check (`EMPTY_PAGE_JS`) would find its text.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn webview2_end(http: i32, ok: bool, error: i32, own_page: bool) -> Ended {
    match error {
        17 => return Ended::Answered, // VALID_AUTHENTICATION_CREDENTIALS_REQUIRED
        18 => return Ended::Nothing,  // VALID_PROXY_AUTHENTICATION_REQUIRED
        _ => {}
    }
    if http >= 400 {
        let status = u16::try_from(http).unwrap_or(0);
        return match own_page {
            true => Ended::HttpFailed(status),
            false => Ended::HttpError(status),
        };
    }
    if ok {
        return Ended::Answered;
    }
    // CONNECTION_ABORTED without WebView2's page: window.stop(), or the answer was a download.
    if error == 9 && !own_page {
        return Ended::Nothing;
    }
    from_webview2(error).map_or(Ended::Nothing, Ended::Failed)
}

/// Whether the engine shows `shown` at `failed`, the address a status page is for: WebView2 puts
/// its own error page there, so that page is not one to go back to. An https try fails as its
/// http address, so the scheme does not count, nor does the fragment.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn at_failed_address(shown: &str, failed: &str) -> bool {
    let place = |url: &str| {
        let u = tauri::Url::parse(url).ok()?;
        matches!(u.scheme(), "http" | "https").then(|| {
            let host = u.host_str().unwrap_or_default().to_string();
            (
                host,
                u.port(),
                u.path().to_string(),
                u.query().map(str::to_string),
            )
        })
    };
    place(shown).is_some_and(|p| Some(p) == place(failed))
}

/// An error status whose page shows nothing.
pub fn from_http(status: u16) -> Kind {
    match status {
        404 | 410 => Kind::HttpNotFound,
        500..=599 => Kind::HttpServer,
        _ => Kind::HttpOther,
    }
}

/// While Secure DNS is on, a lookup it could not do explains a failure better than the failure
/// itself (Android ADR-20, ADR-22).
pub fn with_secure_dns(kind: Kind, unfound: Option<Unfound>) -> Kind {
    match (kind, unfound) {
        (Kind::NotFound | Kind::Refused | Kind::Other, Some(Unfound::Missing)) => Kind::NotFound,
        (Kind::NotFound | Kind::Refused | Kind::Other, Some(Unfound::Unanswered)) => {
            Kind::SecureDns
        }
        (k, _) => k,
    }
}

/// The site's home page for "Go to <host>", or None when `url` is already there (Android
/// `ProblemPage.home`).
pub fn home(url: &str) -> Option<String> {
    let u = tauri::Url::parse(url).ok()?;
    if !matches!(u.scheme(), "http" | "https") {
        return None;
    }
    let host = u.host_str()?;
    if u.path().trim_end_matches('/').is_empty() && u.query().is_none() {
        return None;
    }
    Some(match u.port() {
        Some(p) => format!("{}://{host}:{p}/", u.scheme()),
        None => format!("{}://{host}/", u.scheme()),
    })
}

/// Android's `EMPTY_PAGE_JS`: true when the page shows no text and nothing to look at or use.
pub const EMPTY_PAGE_JS: &str = "(function(){var b=document.body;if(!b)return true;if((b.innerText||'').trim())return false;\
return !document.querySelector('img,video,audio,iframe,frame,canvas,svg,object,embed,picture,input,textarea,select,button');})()";

/// The main document's HTTP status per tab, until the page finishes loading.
static STATUS: std::sync::Mutex<Vec<(u32, u16)>> = std::sync::Mutex::new(Vec::new());

/// The main frame's document of tab `tab` answered `status` (any thread).
#[cfg_attr(windows, allow(dead_code))]
pub fn set_status(tab: u32, status: u16) {
    let mut all = STATUS.lock().unwrap();
    all.retain(|(t, _)| *t != tab);
    all.push((tab, status));
}

/// The status recorded for tab `tab`, once.
pub fn take_status(tab: u32) -> Option<u16> {
    let mut all = STATUS.lock().unwrap();
    let i = all.iter().position(|(t, _)| *t == tab)?;
    Some(all.remove(i).1)
}

/// Why a certificate failed, as the Android string key `the_certificate_of_x_x_someone` takes
/// (TabWebViews `certReason`), from macOS's NSURL error code.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn cert_reason_nsurl(code: i64) -> &'static str {
    match code {
        -1201 => "has_an_invalid_date", // HasBadDate: expired or not yet valid
        -1202 | -1203 => "is_not_from_a_trusted_authority", // Untrusted, HasUnknownRoot
        -1204 => "is_not_valid_yet",    // NotYetValid
        _ => "could_not_be_verified",
    }
}

/// The same from Linux's GTlsCertificateFlags: the first flag set, in Android's order.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn cert_reason_tls(flags: u32) -> &'static str {
    const UNKNOWN_CA: u32 = 1;
    const BAD_IDENTITY: u32 = 2;
    const NOT_ACTIVATED: u32 = 4;
    const EXPIRED: u32 = 8;
    if flags & EXPIRED != 0 {
        "has_expired"
    } else if flags & BAD_IDENTITY != 0 {
        "belongs_to_a_different_site"
    } else if flags & UNKNOWN_CA != 0 {
        "is_not_from_a_trusted_authority"
    } else if flags & NOT_ACTIVATED != 0 {
        "is_not_valid_yet"
    } else {
        "could_not_be_verified"
    }
}

/// The same from Windows's `COREWEBVIEW2_WEB_ERROR_STATUS` (1..=5, the certificate ones).
#[cfg_attr(not(windows), allow(dead_code))]
pub fn cert_reason_webview2(status: i32) -> &'static str {
    match status {
        1 => "belongs_to_a_different_site", // COMMON_NAME_IS_INCORRECT
        2 => "has_expired",                 // EXPIRED
        5 => "is_not_from_a_trusted_authority", // IS_INVALID (an unknown authority, self-signed)
        _ => "could_not_be_verified",       // client certificate, revoked
    }
}

/// The reason's words in the app's language.
pub fn reason_text(key: &str) -> String {
    use crate::i18n::tr;
    match key {
        "has_expired" => tr("has_expired"),
        "belongs_to_a_different_site" => tr("belongs_to_a_different_site"),
        "is_not_from_a_trusted_authority" => tr("is_not_from_a_trusted_authority"),
        "is_not_valid_yet" => tr("is_not_valid_yet"),
        "has_an_invalid_date" => tr("has_an_invalid_date"),
        _ => tr("could_not_be_verified"),
    }
}

/// Hosts the person continued to past a failed certificate: for as long as the app runs, normal
/// and incognito tabs alike (Android's `certBypass`).
static PROCEEDED: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

/// Continue to `host` anyway.
pub fn proceed(host: &str) {
    let host = host.to_ascii_lowercase();
    let mut all = PROCEEDED.lock().unwrap();
    if !host.is_empty() && !all.contains(&host) {
        all.push(host);
    }
}

/// Another profile opens: the hosts the person let through were the old one's.
pub fn forget_proceeded() {
    PROCEEDED.lock().unwrap().clear();
}

/// Whether the person continued to `host` past its certificate in this run.
pub fn proceeded(host: &str) -> bool {
    let host = host.to_ascii_lowercase();
    !host.is_empty() && PROCEEDED.lock().unwrap().contains(&host)
}

/// What macOS answers an authentication challenge (WKNavigationDelegate).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub enum TrustDecision {
    /// The server's certificate, though it failed the check: the person continued.
    Accept,
    /// WebKit's own check, which fails the load with the certificate warning.
    Default,
    /// Not about the server's certificate.
    Other,
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn trust_decision(host: &str, method: &str) -> TrustDecision {
    if method != "NSURLAuthenticationMethodServerTrust" {
        TrustDecision::Other
    } else if proceeded(host) {
        TrustDecision::Accept
    } else {
        TrustDecision::Default
    }
}

/// When each tab last started a download: WebView2 ends that navigation as aborted.
static DOWNLOADS: std::sync::Mutex<Vec<(u32, u64)>> = std::sync::Mutex::new(Vec::new());
/// How long after a download a failure counts as its own.
const DOWNLOAD_WINDOW_MS: u64 = 3_000;

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

fn note_download_at(tab: u32, at: u64) {
    let mut all = DOWNLOADS.lock().unwrap();
    all.retain(|(t, _)| *t != tab);
    all.push((tab, at));
}

fn download_within(tab: u32, now: u64) -> bool {
    DOWNLOADS
        .lock()
        .unwrap()
        .iter()
        .any(|(t, at)| *t == tab && now.saturating_sub(*at) <= DOWNLOAD_WINDOW_MS)
}

/// Tab `tab` started a download (any thread).
pub fn download_started(tab: u32) {
    note_download_at(tab, now_ms());
}

/// Whether a failure in tab `tab` is the end of a download it just started.
pub fn just_downloaded(tab: u32) -> bool {
    download_within(tab, now_ms())
}

#[cfg(test)]
mod tests {
    use super::*;
    use Kind::*;

    #[test]
    fn nsurl_codes_get_their_kind() {
        let n = |c| from_nsurl("NSURLErrorDomain", c);
        for c in [-1009, -1020, -1018] {
            assert_eq!(n(c), Some(Offline), "{c}");
        }
        for c in [-1003, -1006] {
            assert_eq!(n(c), Some(NotFound), "{c}");
        }
        assert_eq!(n(-1001), Some(TimedOut));
        for c in [-1004, -1005, -1014] {
            assert_eq!(n(c), Some(Refused), "{c}");
        }
        assert_eq!(n(-1007), Some(Redirects));
        for c in -1206..=-1200 {
            assert_eq!(n(c), Some(Certificate), "{c}");
        }
        assert_eq!(n(-1100), Some(Other));
        assert_eq!(from_nsurl("WebKitErrorDomain", 300), Some(Other));
        assert_eq!(code("NSURLErrorDomain", -1003), "NSURLErrorDomain -1003");
    }

    #[test]
    fn cancelled_and_interrupted_are_ignored() {
        assert_eq!(from_nsurl("NSURLErrorDomain", -999), None);
        for c in [101, 102, 104, 204] {
            assert_eq!(from_nsurl("WebKitErrorDomain", c), None, "{c}");
        }
        assert_eq!(from_gerror("g-io-error-quark", 19), None);
        assert_eq!(from_gerror("WebKitNetworkError", 302), None);
        assert_eq!(from_gerror("WebKitPolicyError", 102), None);
        assert_eq!(from_webview2(14), None);
    }

    #[test]
    fn webview2_statuses_get_their_kind() {
        assert_eq!(from_webview2(11), Some(Offline));
        assert_eq!(from_webview2(13), Some(NotFound));
        assert_eq!(from_webview2(7), Some(TimedOut));
        for s in [6, 9, 10, 12] {
            assert_eq!(from_webview2(s), Some(Refused), "{s}");
        }
        assert_eq!(from_webview2(15), Some(Redirects));
        for s in 1..=5 {
            assert_eq!(from_webview2(s), Some(Certificate), "{s}");
        }
        assert_eq!(from_webview2(0), Some(Other));
        assert_eq!(from_webview2(16), Some(Other));
    }

    #[test]
    fn gerror_codes_get_their_kind() {
        assert_eq!(from_gerror("g-resolver-error-quark", 0), Some(NotFound));
        assert_eq!(from_gerror("g-io-error-quark", 24), Some(TimedOut));
        assert_eq!(from_gerror("g-io-error-quark", 39), Some(Refused));
        assert_eq!(from_gerror("g-io-error-quark", 37), Some(Refused));
        assert_eq!(from_gerror("g-io-error-quark", 38), Some(Offline));
        assert_eq!(from_gerror("soup-session-error-quark", 2), Some(Redirects));
        assert_eq!(from_gerror("", 0), Some(Redirects));
        assert_eq!(from_gerror("WebKitNetworkError", 300), Some(Other));
    }

    #[test]
    fn webview2_endings() {
        let end = |http, ok, error, own_page| webview2_end(http, ok, error, own_page);
        // A page that loaded, and an error answer with a page of the site's own.
        assert_eq!(end(200, true, 0, false), Ended::Answered);
        assert_eq!(end(404, false, 0, false), Ended::HttpError(404));
        // WebView2's own page for an error answer with nothing in it: the status page.
        assert_eq!(end(404, false, 0, true), Ended::HttpFailed(404));
        assert_eq!(end(500, false, 0, true), Ended::HttpFailed(500));
        // Stop and a link that is a download end as CONNECTION_ABORTED without WebView2's page.
        assert_eq!(end(0, false, 9, false), Ended::Nothing);
        assert_eq!(end(0, false, 9, true), Ended::Failed(Refused));
        assert_eq!(end(0, false, 12, true), Ended::Failed(Refused));
        assert_eq!(end(0, false, 13, true), Ended::Failed(NotFound));
        assert_eq!(end(0, false, 14, false), Ended::Nothing);
        // A sign-in the site asks for is answered on its sheet, not a status page.
        assert_eq!(end(401, false, 17, true), Ended::Answered);
        assert_eq!(end(0, false, 18, true), Ended::Nothing);
    }

    #[test]
    fn an_engine_page_at_the_failed_address() {
        assert!(at_failed_address(
            "http://127.0.0.1:5/later",
            "http://127.0.0.1:5/later"
        ));
        // An https try fails as its http address; the fragment and a bare host's slash aside.
        assert!(at_failed_address(
            "https://a.example/x#top",
            "http://a.example/x"
        ));
        assert!(at_failed_address("http://a.example", "http://a.example/"));
        assert!(!at_failed_address(
            "http://a.example/before",
            "http://a.example/x"
        ));
        assert!(!at_failed_address(
            "http://a.example/x?b",
            "http://a.example/x?a"
        ));
        assert!(!at_failed_address("about:blank", "http://a.example/x"));
    }

    /// The GLib numbers above are the crates' (only Linux has them).
    #[cfg(target_os = "linux")]
    #[test]
    fn gerror_numbers_match_glib() {
        use glib::error::ErrorDomain;
        use glib::translate::IntoGlib;
        assert_eq!(
            webkit2gtk::gio::IOErrorEnum::domain().as_str(),
            "g-io-error-quark"
        );
        assert_eq!(
            webkit2gtk::gio::ResolverError::domain().as_str(),
            "g-resolver-error-quark"
        );
        assert_eq!(webkit2gtk::gio::IOErrorEnum::Cancelled.into_glib(), 19);
        assert_eq!(webkit2gtk::gio::IOErrorEnum::TimedOut.into_glib(), 24);
        assert_eq!(
            webkit2gtk::gio::IOErrorEnum::HostUnreachable.into_glib(),
            37
        );
        assert_eq!(
            webkit2gtk::gio::IOErrorEnum::NetworkUnreachable.into_glib(),
            38
        );
        assert_eq!(
            webkit2gtk::gio::IOErrorEnum::ConnectionRefused.into_glib(),
            39
        );
        assert_eq!(webkit2gtk::gio::ResolverError::NotFound.into_glib(), 0);
        assert_eq!(
            webkit2gtk::NetworkError::domain().as_str(),
            "WebKitNetworkError"
        );
        assert_eq!(
            webkit2gtk::PolicyError::domain().as_str(),
            "WebKitPolicyError"
        );
        assert_eq!(webkit2gtk::NetworkError::Cancelled.into_glib(), 302);
        assert_eq!(
            webkit2gtk::PolicyError::FrameLoadInterruptedByPolicyChange.into_glib(),
            102
        );
    }

    #[test]
    fn http_statuses() {
        assert_eq!(from_http(404), HttpNotFound);
        assert_eq!(from_http(410), HttpNotFound);
        assert_eq!(from_http(503), HttpServer);
        assert_eq!(from_http(418), HttpOther);
    }

    #[test]
    fn secure_dns_explains_a_failed_lookup() {
        for kind in [NotFound, Refused, Other] {
            assert_eq!(with_secure_dns(kind, Some(Unfound::Missing)), NotFound);
            assert_eq!(with_secure_dns(kind, Some(Unfound::Unanswered)), SecureDns);
            assert_eq!(with_secure_dns(kind, None), kind);
        }
        assert_eq!(with_secure_dns(TimedOut, Some(Unfound::Missing)), TimedOut);
        assert_eq!(
            with_secure_dns(Certificate, Some(Unfound::Unanswered)),
            Certificate
        );
    }

    #[test]
    fn home_only_off_the_home_page() {
        assert_eq!(
            home("https://a.example/x/y?z").as_deref(),
            Some("https://a.example/")
        );
        assert_eq!(
            home("http://127.0.0.1:8080/missing").as_deref(),
            Some("http://127.0.0.1:8080/")
        );
        assert_eq!(home("https://a.example/"), None);
        assert_eq!(home("https://a.example"), None);
        assert_eq!(
            home("https://a.example/?q=1").as_deref(),
            Some("https://a.example/")
        );
        assert_eq!(home("about:blank"), None);
    }

    #[test]
    fn a_download_hides_the_failure_it_causes() {
        note_download_at(9, 1_000);
        assert!(download_within(9, 3_999));
        assert!(!download_within(9, 4_001));
        assert!(!download_within(10, 1_500));
    }

    #[test]
    fn certificate_reasons_follow_android() {
        assert_eq!(cert_reason_nsurl(-1201), "has_an_invalid_date");
        assert_eq!(cert_reason_nsurl(-1202), "is_not_from_a_trusted_authority");
        assert_eq!(cert_reason_nsurl(-1203), "is_not_from_a_trusted_authority");
        assert_eq!(cert_reason_nsurl(-1204), "is_not_valid_yet");
        assert_eq!(cert_reason_nsurl(-1200), "could_not_be_verified");
        // GTlsCertificateFlags: the first flag set, in Android's order.
        assert_eq!(cert_reason_tls(8), "has_expired");
        assert_eq!(cert_reason_tls(2 | 1), "belongs_to_a_different_site");
        assert_eq!(cert_reason_tls(1), "is_not_from_a_trusted_authority");
        assert_eq!(cert_reason_tls(4), "is_not_valid_yet");
        assert_eq!(cert_reason_tls(16), "could_not_be_verified");
        assert_eq!(cert_reason_webview2(1), "belongs_to_a_different_site");
        assert_eq!(cert_reason_webview2(2), "has_expired");
        assert_eq!(cert_reason_webview2(5), "is_not_from_a_trusted_authority");
        assert_eq!(cert_reason_webview2(4), "could_not_be_verified");
    }

    #[test]
    fn continuing_past_a_certificate_is_per_host_for_this_run() {
        assert!(!proceeded("cert-a.example"));
        proceed("cert-a.example");
        assert!(proceeded("cert-a.example"));
        assert!(proceeded("CERT-A.example"));
        assert!(!proceeded("cert-b.example"));
        assert!(!proceeded(""));
    }

    #[test]
    fn server_trust_is_accepted_only_for_a_host_continued_to() {
        proceed("trust-a.example");
        let trust = "NSURLAuthenticationMethodServerTrust";
        assert_eq!(
            trust_decision("trust-a.example", trust),
            TrustDecision::Accept
        );
        assert_eq!(
            trust_decision("trust-b.example", trust),
            TrustDecision::Default
        );
        // Sign-in and client certificates are not server trust (Task 6 and WebKit's own).
        let basic = "NSURLAuthenticationMethodHTTPBasic";
        assert_eq!(
            trust_decision("trust-a.example", basic),
            TrustDecision::Other
        );
    }

    #[test]
    fn status_is_taken_once() {
        set_status(7, 404);
        set_status(7, 500);
        assert_eq!(take_status(7), Some(500));
        assert_eq!(take_status(7), None);
    }
}
