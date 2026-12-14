//! The privacy report of a page (docs/decisions/2026-12-05-laporan-privasi.md §5.3; Android
//! PrivacyReport.kt): what was blocked on it, which other sites it contacted, its cookies and
//! what it keeps in the browser. It is a tab at `ctbrowser://privacy/<page address>`, next to the
//! tab it reports on. The requests are a snapshot of when it opened.
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use ct_core::domain::model::TabRequests;
use serde::{Deserialize, Serialize};
use tauri::Webview;
use tauri::webview::Cookie as JarCookie;

/// The most rows of one kind of storage the report takes from a page.
const MAX_ROWS: usize = 500;
/// The most characters of a stored value the report shows.
const MAX_VALUE: usize = 200;

/// One site of the report: its requests, and how many of the blocked ones were tracker-like.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SiteRow {
    pub site: String,
    pub count: u32,
    pub trackers: u32,
}

/// The requests of a page as the report lists them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Requests {
    pub blocked: u32,
    pub blocked_sites: Vec<SiteRow>,
    pub other_sites: Vec<SiteRow>,
    pub overflow: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Cookie {
    pub name: String,
    pub value: String,
}

/// What the report screen shows (command `privacy_report`).
#[derive(Clone, Debug, Serialize)]
pub struct Report {
    /// The page's address.
    pub site: String,
    #[serde(flatten)]
    pub requests: Requests,
    pub cookies: Vec<Cookie>,
    /// The tab the report came from still shows this page: its storage can be read.
    pub same_page: bool,
}

/// One stored thing: a storage key with its size in bytes and the start of its value, or the
/// name of a database, a cache or a service worker's scope.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Item {
    pub key: String,
    pub size: Option<u64>,
    pub value: Option<String>,
}

/// What a page keeps in the browser (command `privacy_storage`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Storage {
    pub local: Vec<Item>,
    pub session: Vec<Item>,
    pub idb: Vec<Item>,
    pub caches: Vec<Item>,
    pub sw: Vec<Item>,
}

/// A kind of storage, by its key in what the page answers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Local,
    Session,
    Idb,
    Caches,
    Sw,
}

/// What the report deletes (command `privacy_delete`).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(tag = "what", rename_all = "snake_case")]
pub enum Delete {
    /// One cookie of the report's site, by name.
    Cookie { name: String },
    /// Every cookie of the report's site.
    Cookies,
    /// One stored item, database, cache or service worker of the page.
    Item { kind: Kind, key: String },
    /// The site's cookies and everything its page stores.
    SiteData,
}

/// Android's `readJs`: sets `window[slot]` to the page's storage as JSON once the asynchronous
/// parts answered.
pub fn read_js(slot: &str) -> String {
    let slot = quoted(slot);
    [
        "(function(){var o={local:[],session:[],idb:[],caches:[],sw:[]};",
        "function st(s,out){for(var i=0;i<s.length;i++){var k=s.key(i),v=s.getItem(k)||'';out.push({k:k,n:new Blob([k,v]).size,v:v.slice(0,200)})}}",
        "try{st(localStorage,o.local)}catch(e){}try{st(sessionStorage,o.session)}catch(e){}",
        "var w=[];try{if(indexedDB.databases)w.push(indexedDB.databases().then(function(d){o.idb=d.map(function(x){return x.name})}))}catch(e){}",
        "try{if(window.caches)w.push(caches.keys().then(function(k){o.caches=k}))}catch(e){}",
        "try{if(navigator.serviceWorker)w.push(navigator.serviceWorker.getRegistrations().then(function(r){o.sw=r.map(function(x){return x.scope})}))}catch(e){}",
        &format!("window[{slot}]=null;Promise.all(w.map(function(p){{return p.catch(function(){{}})}})).then(function(){{window[{slot}]=JSON.stringify(o)}});return 1}})()"),
    ]
    .concat()
}

/// Takes what `read_js` left in `window[slot]`: the JSON, or null while it is not there.
pub fn take_js(slot: &str) -> String {
    let slot = quoted(slot);
    format!("(function(){{var v=window[{slot}];if(v)delete window[{slot}];return v}})()")
}

/// Android's `deleteJs`: removes one item, database, cache or service worker.
pub fn delete_js(kind: Kind, key: &str) -> String {
    let k = quoted(key);
    match kind {
        Kind::Local => format!("try{{localStorage.removeItem({k})}}catch(e){{}}"),
        Kind::Session => format!("try{{sessionStorage.removeItem({k})}}catch(e){{}}"),
        Kind::Idb => format!("try{{indexedDB.deleteDatabase({k})}}catch(e){{}}"),
        Kind::Caches => format!("try{{caches.delete({k})}}catch(e){{}}"),
        Kind::Sw => format!(
            "try{{navigator.serviceWorker.getRegistrations().then(function(r){{r.forEach(function(x){{if(x.scope==={k})x.unregister()}})}})}}catch(e){{}}"
        ),
    }
}

/// `text` as a string of a script.
fn quoted(text: &str) -> String {
    serde_json::Value::from(text).to_string()
}

/// Whether the tab showing `shown` still shows the report's page `page` (the fragment aside).
pub fn same_page(shown: &str, page: &str) -> bool {
    let plain = |url: &str| url.split('#').next().unwrap_or_default().to_string();
    plain(shown) == plain(page)
}

/// Whether the tab showing `shown` shows a page of `page`'s origin: its storage is that site's.
pub fn same_origin(shown: &str, page: &str) -> bool {
    let origin = |url: &str| {
        let url = tauri::Url::parse(url).ok()?;
        matches!(url.scheme(), "http" | "https").then(|| url.origin())
    };
    origin(shown).is_some_and(|o| Some(o) == origin(page))
}

/// The requests of tab `tab`'s page `page` as the core counted them, now.
pub fn requests(tab: u32, page: &str) -> Requests {
    let all = ct_core::api::adblock::tab_requests(tab, page.to_string());
    let (blocked_sites, other_sites) = rows(&all);
    Requests {
        blocked: ct_core::api::adblock::tab_stats(tab).blocked,
        blocked_sites,
        other_sites,
        overflow: all.overflow,
    }
}

/// The cookies of `webview`'s jar that go with a request to `page` (blocking: off the main
/// thread).
pub fn cookies(webview: Option<&Webview>, page: &str) -> Vec<Cookie> {
    let jar = webview.and_then(|w| w.cookies().ok()).unwrap_or_default();
    crate::source::pairs(&jar, page)
        .into_iter()
        .map(|(name, value)| Cookie { name, value })
        .collect()
}

/// Deletes the cookies of `page` from `webview`'s jar, all of them or those called `name`
/// (blocking: off the main thread). Gives those that went.
pub fn delete_cookies(
    webview: &Webview,
    page: &str,
    name: Option<&str>,
) -> Vec<JarCookie<'static>> {
    let Ok(url) = tauri::Url::parse(page) else {
        return Vec::new();
    };
    let jar = webview.cookies().unwrap_or_default();
    jar.into_iter()
        .filter(|c| name.is_none_or(|n| c.name() == n) && crate::source::goes_with(c, &url))
        .filter(|c| webview.delete_cookie(c.clone()).is_ok())
        .collect()
}

/// A script by which a page of `host` drops its own copy of `gone`, cookies deleted from the jar.
/// WebKit gives each page's process a copy of the cookies it read, which a delete in the jar does
/// not reach: its scripts would still read them in `document.cookie`, even after a reload.
/// Expiring them from the page clears that copy (the jar has nothing left to drop). None when no
/// cookie is the page's to expire: HttpOnly ones are not in its copy.
pub fn forget_js(host: &str, gone: &[JarCookie<'_>]) -> Option<String> {
    let mut lines = Vec::new();
    for c in gone.iter().filter(|c| c.http_only() != Some(true)) {
        let path = c.path().filter(|p| !p.is_empty()).unwrap_or("/");
        let secure = if c.secure() == Some(true) {
            "; secure"
        } else {
            ""
        };
        let line = format!(
            "{}=; expires=Thu, 01 Jan 1970 00:00:00 GMT; path={path}{secure}",
            c.name()
        );
        let domain = c.domain().unwrap_or_default().trim_start_matches('.');
        // A cookie of the host itself may be a host cookie: no domain then.
        if domain.eq_ignore_ascii_case(host) {
            lines.push(line.clone());
        }
        if !domain.is_empty() {
            lines.push(format!("{line}; domain={domain}"));
        }
    }
    if lines.is_empty() {
        return None;
    }
    Some(format!(
        "(() => {{ if (location.hostname !== {}) return; for (const c of {}) document.cookie = c; }})()",
        quoted(host),
        serde_json::Value::from(lines)
    ))
}

/// What the page in `webview` keeps (blocking: off the main thread); None when it does not
/// answer in 3 s.
pub fn read_storage(webview: &Webview) -> Option<Storage> {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.subsec_nanos());
    let slot = format!(
        "__ctStorage{nanos:x}{:x}",
        NEXT.fetch_add(1, Ordering::Relaxed)
    );
    webview.eval(read_js(&slot)).ok()?;
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        let (tx, rx) = mpsc::channel();
        webview
            .eval_with_callback(take_js(&slot), move |answer| {
                let _ = tx.send(answer);
            })
            .ok()?;
        let answer = rx.recv_timeout(Duration::from_secs(1)).ok();
        let json = answer.and_then(|a| serde_json::from_str::<Option<String>>(a.trim()).ok()?);
        if let Some(json) = json {
            return storage(&json);
        }
        if Instant::now() > deadline {
            return None;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Android's split and order: the sites with something blocked, as the core lists them; then the
/// other sites the page contacted, most requests first, then by name.
pub fn rows(requests: &TabRequests) -> (Vec<SiteRow>, Vec<SiteRow>) {
    let blocked = requests
        .sites
        .iter()
        .filter(|s| s.blocked > 0)
        .map(|s| SiteRow {
            site: s.site.clone(),
            count: s.blocked,
            trackers: s.tracker_like,
        })
        .collect();
    let mut others: Vec<SiteRow> = requests
        .sites
        .iter()
        .filter(|s| s.third_party && s.allowed > 0)
        .map(|s| SiteRow {
            site: s.site.clone(),
            count: s.allowed,
            trackers: 0,
        })
        .collect();
    others.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.site.cmp(&b.site)));
    (blocked, others)
}

/// What the page's script answered (`READ_JS`), as data: sizes, the start of each value, at most
/// `MAX_ROWS` of each kind. None for text that is not the expected object.
pub fn storage(json: &str) -> Option<Storage> {
    let answer: serde_json::Value = serde_json::from_str(json).ok()?;
    let answer = answer.as_object()?;
    let kind = |key: &str| -> Vec<Item> {
        let rows = answer.get(key).and_then(|v| v.as_array());
        rows.into_iter()
            .flatten()
            .filter_map(item)
            .take(MAX_ROWS)
            .collect()
    };
    Some(Storage {
        local: kind("local"),
        session: kind("session"),
        idb: kind("idb"),
        caches: kind("caches"),
        sw: kind("sw"),
    })
}

/// One row of what the page answered: `{k, n, v}` for a storage item, a name for the rest.
fn item(row: &serde_json::Value) -> Option<Item> {
    if let Some(name) = row.as_str() {
        return Some(Item {
            key: name.to_string(),
            size: None,
            value: None,
        });
    }
    let row = row.as_object()?;
    Some(Item {
        key: row.get("k")?.as_str()?.to_string(),
        size: row.get("n").and_then(|n| n.as_u64()),
        value: row
            .get("v")
            .and_then(|v| v.as_str())
            .map(|v| v.chars().take(MAX_VALUE).collect()),
    })
}

#[cfg(test)]
mod tests {
    use ct_core::domain::model::SiteRequests;

    use super::*;

    fn site(
        name: &str,
        allowed: u32,
        blocked: u32,
        tracker_like: u32,
        third: bool,
    ) -> SiteRequests {
        SiteRequests {
            site: name.into(),
            allowed,
            blocked,
            tracker_like,
            third_party: third,
        }
    }

    fn row(site: &str, count: u32, trackers: u32) -> SiteRow {
        SiteRow {
            site: site.into(),
            count,
            trackers,
        }
    }

    #[test]
    fn rows_split_blocked_from_other_sites() {
        let requests = TabRequests {
            page_site: "page.example".into(),
            sites: vec![
                // The page's own site, with a tracker of its own blocked.
                site("page.example", 9, 3, 2, false),
                site("few.example", 2, 0, 0, true),
                site("many.example", 5, 0, 0, true),
                site("also-few.example", 2, 0, 0, true),
            ],
            overflow: 0,
        };
        let (blocked, others) = rows(&requests);
        assert_eq!(blocked, [row("page.example", 3, 2)]);
        assert_eq!(
            others,
            [
                row("many.example", 5, 0),
                row("also-few.example", 2, 0),
                row("few.example", 2, 0),
            ]
        );
    }

    #[test]
    fn the_page_s_own_requests_are_in_neither_list() {
        let requests = TabRequests {
            page_site: "page.example".into(),
            sites: vec![site("page.example", 9, 0, 0, false)],
            overflow: 0,
        };
        assert_eq!(rows(&requests), (Vec::new(), Vec::new()));
    }

    #[test]
    fn a_blocked_other_site_with_nothing_let_through_is_only_blocked() {
        let requests = TabRequests {
            page_site: "page.example".into(),
            sites: vec![site("ads.example", 0, 4, 0, true)],
            overflow: 0,
        };
        assert_eq!(
            rows(&requests),
            (vec![row("ads.example", 4, 0)], Vec::new())
        );
    }

    #[test]
    fn storage_is_read_as_data() {
        let long = "x".repeat(300);
        let many: Vec<String> = (0..600).map(|i| format!("\"db{i}\"")).collect();
        let json = format!(
            r#"{{"local":[{{"k":"a","n":12,"v":"hello"}},{{"k":"long","n":304,"v":"{long}"}}],"session":[],"idb":[{}],"caches":["c1"],"sw":["https://a.example/"]}}"#,
            many.join(",")
        );
        let s = storage(&json).expect("the expected object");
        assert_eq!(
            s.local[0],
            Item {
                key: "a".into(),
                size: Some(12),
                value: Some("hello".into())
            }
        );
        assert_eq!(
            s.local[1].value.as_deref().map(|v| v.chars().count()),
            Some(200)
        );
        assert!(s.session.is_empty());
        assert_eq!(s.idb.len(), 500);
        assert_eq!(
            s.idb[0],
            Item {
                key: "db0".into(),
                size: None,
                value: None
            }
        );
        assert_eq!(s.caches.len(), 1);
        assert_eq!(s.sw[0].key, "https://a.example/");
    }

    #[test]
    fn the_read_script_is_android_s() {
        let js = read_js("__ctS1");
        assert!(js.starts_with("(function(){var o={local:[],session:[],idb:[],caches:[],sw:[]};"));
        assert!(js.contains("out.push({k:k,n:new Blob([k,v]).size,v:v.slice(0,200)})"));
        assert!(js.contains(r#"window["__ctS1"]=null;"#));
        assert!(js.ends_with(r#"window["__ctS1"]=JSON.stringify(o)});return 1})()"#));
        assert_eq!(
            take_js("__ctS1"),
            r#"(function(){var v=window["__ctS1"];if(v)delete window["__ctS1"];return v})()"#
        );
    }

    #[test]
    fn a_delete_script_quotes_the_key() {
        // The key comes from the page: it is a string in the script, never script.
        assert_eq!(
            delete_js(Kind::Local, r#"a"+alert(1)+""#),
            r#"try{localStorage.removeItem("a\"+alert(1)+\"")}catch(e){}"#
        );
        assert_eq!(
            delete_js(Kind::Session, "k"),
            r#"try{sessionStorage.removeItem("k")}catch(e){}"#
        );
        assert_eq!(
            delete_js(Kind::Idb, "db"),
            r#"try{indexedDB.deleteDatabase("db")}catch(e){}"#
        );
        assert_eq!(
            delete_js(Kind::Caches, "c"),
            r#"try{caches.delete("c")}catch(e){}"#
        );
        assert_eq!(
            delete_js(Kind::Sw, "https://a.example/"),
            r#"try{navigator.serviceWorker.getRegistrations().then(function(r){r.forEach(function(x){if(x.scope==="https://a.example/")x.unregister()})})}catch(e){}"#
        );
    }

    #[test]
    fn a_delete_is_read_from_the_chrome() {
        let read = |json: &str| serde_json::from_str::<Delete>(json).ok();
        assert_eq!(
            read(r#"{"what":"cookie","name":"sid"}"#),
            Some(Delete::Cookie { name: "sid".into() })
        );
        assert_eq!(read(r#"{"what":"cookies"}"#), Some(Delete::Cookies));
        assert_eq!(
            read(r#"{"what":"item","kind":"idb","key":"db"}"#),
            Some(Delete::Item {
                kind: Kind::Idb,
                key: "db".into()
            })
        );
        assert_eq!(read(r#"{"what":"site_data"}"#), Some(Delete::SiteData));
        assert_eq!(read(r#"{"what":"item","kind":"disk","key":"x"}"#), None);
    }

    #[test]
    fn the_same_page_ignores_the_fragment() {
        assert!(same_page("https://a.example/x#top", "https://a.example/x"));
        assert!(same_page("https://a.example/x", "https://a.example/x#top"));
        assert!(!same_page("https://a.example/y", "https://a.example/x"));
        assert!(!same_page("ctbrowser://settings", "https://a.example/x"));
    }

    fn jar_cookie(
        name: &str,
        domain: &str,
        path: &str,
        secure: bool,
        http_only: bool,
    ) -> tauri::webview::Cookie<'static> {
        tauri::webview::cookie::Cookie::build((name.to_string(), "v".to_string()))
            .domain(domain.to_string())
            .path(path.to_string())
            .secure(secure)
            .http_only(http_only)
            .build()
    }

    const PAST: &str = "expires=Thu, 01 Jan 1970 00:00:00 GMT";

    #[test]
    fn a_page_forgets_a_cookie_of_its_host() {
        let gone = [jar_cookie("ct", "127.0.0.1", "/", false, false)];
        let js = forget_js("127.0.0.1", &gone).unwrap();
        // Only a page of that host acts.
        assert!(
            js.contains(r#"if (location.hostname !== "127.0.0.1") return;"#),
            "{js}"
        );
        // As a host cookie and as its domain's: the engines do not say which it was.
        assert!(js.contains(&format!(r#""ct=; {PAST}; path=/""#)), "{js}");
        assert!(
            js.contains(&format!(r#""ct=; {PAST}; path=/; domain=127.0.0.1""#)),
            "{js}"
        );
        assert!(js.contains("document.cookie = c"), "{js}");
    }

    #[test]
    fn a_page_forgets_its_domain_s_cookie_by_the_domain_only() {
        let gone = [jar_cookie("sid", ".example.com", "/app", true, false)];
        let js = forget_js("www.example.com", &gone).unwrap();
        assert!(
            js.contains(&format!(
                r#"["sid=; {PAST}; path=/app; secure; domain=example.com"]"#
            )),
            "{js}"
        );
    }

    #[test]
    fn an_http_only_cookie_is_not_a_page_s_to_forget() {
        let gone = [jar_cookie("sid", "example.com", "/", false, true)];
        assert_eq!(forget_js("example.com", &gone), None);
        assert_eq!(forget_js("example.com", &[]), None);
    }

    #[test]
    fn a_forget_script_quotes_the_cookie() {
        let gone = [jar_cookie(
            r#"a"+alert(1)+""#,
            "example.com",
            "",
            false,
            false,
        )];
        let js = forget_js("example.com", &gone).unwrap();
        assert!(js.contains(r#""a\"+alert(1)+\"=; "#), "{js}");
        // No path is the root.
        assert!(js.contains("; path=/\""), "{js}");
    }

    #[test]
    fn the_same_origin_is_scheme_host_and_port() {
        assert!(same_origin(
            "https://a.example/other?x#y",
            "https://a.example/x"
        ));
        assert!(same_origin(
            "http://127.0.0.1:8080/a",
            "http://127.0.0.1:8080/b"
        ));
        assert!(!same_origin("http://a.example/x", "https://a.example/x"));
        assert!(!same_origin("https://b.a.example/x", "https://a.example/x"));
        assert!(!same_origin(
            "http://127.0.0.1:8081/a",
            "http://127.0.0.1:8080/a"
        ));
        assert!(!same_origin("ctbrowser://settings", "https://a.example/x"));
        assert!(!same_origin("about:blank", "about:blank"));
        assert!(!same_origin("not an address", "not an address"));
    }

    #[test]
    fn storage_takes_only_the_expected_object() {
        for no in ["", "nope", "[1,2]", "\"text\"", "null", "42"] {
            assert_eq!(storage(no), None, "{no}");
        }
        // A kind that is missing or of another shape is empty; rows of another shape are left out.
        let odd = storage(r#"{"local":"x","idb":[1,{"k":2},{"k":"kept"},null,"name"]}"#).unwrap();
        assert!(odd.local.is_empty());
        let names: Vec<&str> = odd.idb.iter().map(|i| i.key.as_str()).collect();
        assert_eq!(names, ["kept", "name"]);
    }
}
