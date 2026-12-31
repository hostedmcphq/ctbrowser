//! The page's own menu (P2 Tasks 2–3): what a right click on a link, an image or selected text
//! offers, in Android `PageActions.menu`'s order, and the rules "Block domain" and "Block link"
//! write into My filters (Android `MyFilterRules`). Pure: menu.rs shows the rows and runs them.
use std::sync::Mutex;

use tauri::Url;

use crate::i18n::{tr, tr_args};

/// What `menu.js` found under the pointer (pagekit clamps it).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PageMenu {
    pub href: Option<String>,
    pub text: Option<String>,
    pub src: Option<String>,
    /// The image is held by the data saver: Load image (menu.rs asks whether the saver holds now).
    pub waits: bool,
    pub selection: Option<String>,
    /// The pointer in the page's CSS pixels.
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    OpenNewTab,
    /// A tab in a group: the link in a new tab of that group (P4 Task 4).
    OpenInGroup,
    ReadLater,
    OpenIncognito,
    CopyLink,
    CopyLinkText,
    DownloadLink,
    ShareLink,
    LoadImage,
    OpenImage,
    DownloadImage,
    CopyImage,
    ShareImage,
    /// The search engine's reverse image search for the image: its address.
    SearchImage(String),
    CopySelection,
    SearchSelection,
    /// `||host^` for this host.
    BlockDomain(String),
    BlockLink,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Row {
    Item(Action, String),
    Separator,
}

fn web(url: &str) -> bool {
    url.starts_with("http://") || url.starts_with("https://")
}

fn same_origin(a: &str, b: &str) -> bool {
    match (Url::parse(a), Url::parse(b)) {
        (Ok(a), Ok(b)) => a.origin() == b.origin(),
        _ => false,
    }
}

/// Whether "Download" can fetch `target` from the page at `page_url`. Windows downloads through a
/// click on `<a download>` in the page, which works for the page's own origin and `data:` only
/// (WebView2 has no call that downloads an address); macOS and Linux download any web address.
pub fn downloadable(page_url: &str, target: &str) -> bool {
    if target.starts_with("data:") {
        return true;
    }
    web(target) && (!cfg!(windows) || same_origin(page_url, target))
}

/// The site people know a host by (the registrable domain), lower case.
fn site(url: &str) -> String {
    ct_core::api::omnibox::display_url(url.to_string())
        .domain
        .to_lowercase()
}

/// Reverse image search for the engines that take an image address (Android `imageSearch`).
fn image_search(engine: &str, src: &str) -> Option<(&'static str, String)> {
    let q: String = url::form_urlencoded::byte_serialize(src.as_bytes()).collect();
    match engine {
        "google" => Some((
            "Google",
            format!("https://lens.google.com/uploadbyurl?url={q}"),
        )),
        "bing" => Some((
            "Bing",
            format!("https://www.bing.com/images/search?view=detailv2&iss=sbi&q=imgurl:{q}"),
        )),
        _ => None,
    }
}

/// The rows for `menu` on the page at `page_url`.
pub fn items(
    menu: &PageMenu,
    page_url: &str,
    incognito: bool,
    engine: &str,
    in_group: bool,
) -> Vec<Row> {
    let item = Row::Item;
    // Script links do nothing outside their page.
    let href = menu
        .href
        .as_deref()
        .filter(|h| !h.to_ascii_lowercase().starts_with("javascript:"));
    let image = menu.src.as_deref();
    let mut rows = Vec::new();
    if href.is_none() && image.is_none() {
        if menu.selection.is_some() {
            rows.push(item(Action::CopySelection, tr("copy")));
            rows.push(item(Action::SearchSelection, tr("search")));
        }
        return rows;
    }
    let link = href.filter(|h| web(h));
    if href.is_some() {
        if link.is_some() {
            let open = if incognito {
                tr("open_in_new_incognito_tab")
            } else {
                tr("open_in_new_tab")
            };
            rows.push(item(Action::OpenNewTab, open));
            if in_group {
                rows.push(item(Action::OpenInGroup, tr("open_in_new_tab_in_group")));
            }
            if !incognito {
                rows.push(item(Action::ReadLater, tr("read_later")));
                rows.push(item(Action::OpenIncognito, tr("open_in_incognito_tab")));
            }
        }
        rows.push(item(Action::CopyLink, tr("copy_link_address")));
        if menu.text.is_some() && image.is_none() {
            rows.push(item(Action::CopyLinkText, tr("copy_link_text")));
        }
        if let Some(link) = link {
            if downloadable(page_url, link) {
                rows.push(item(Action::DownloadLink, tr("download_link")));
            }
            rows.push(item(Action::ShareLink, tr("share_link")));
        }
    }
    if let Some(src) = image {
        if href.is_some() {
            rows.push(Row::Separator);
        }
        let fetchable = web(src);
        if fetchable && menu.waits {
            rows.push(item(Action::LoadImage, tr("load_image")));
        }
        if fetchable {
            rows.push(item(Action::OpenImage, tr("open_image_in_new_tab")));
        }
        if downloadable(page_url, src) {
            rows.push(item(Action::DownloadImage, tr("download_image")));
        }
        if fetchable {
            rows.push(item(Action::CopyImage, tr("copy_image")));
            if !crate::share::linux_copies() {
                rows.push(item(Action::ShareImage, tr("share_image")));
            }
            if let Some((name, url)) = image_search(engine, src) {
                let label = tr_args("search_image_with_x", &[name]);
                rows.push(item(Action::SearchImage(url), label));
            }
        }
    }
    rows.extend(block_rows(page_url, link, image.filter(|s| web(s))));
    rows
}

/// "Block domain" for a link or image of another site, "Block link" for a link (Android
/// `blockRows`). The page's own site is never offered.
fn block_rows(page_url: &str, link: Option<&str>, image: Option<&str>) -> Vec<Row> {
    if !web(page_url) {
        return Vec::new();
    }
    let page_site = site(page_url);
    let mut hosts: Vec<String> = Vec::new();
    for host in [link, image].into_iter().flatten().filter_map(rule_host) {
        if !hosts.contains(&host) && offers_domain(&page_site, &site(&format!("https://{host}/"))) {
            hosts.push(host);
        }
    }
    let link_rule = link.and_then(rule_link);
    if hosts.is_empty() && link_rule.is_none() {
        return Vec::new();
    }
    let mut rows = vec![Row::Separator];
    for h in hosts {
        let label = tr_args("block_domain_x", &[h.strip_prefix("www.").unwrap_or(&h)]);
        rows.push(Row::Item(Action::BlockDomain(h), label));
    }
    if link_rule.is_some() {
        rows.push(Row::Item(Action::BlockLink, tr("block_link")));
    }
    rows
}

/// `||host^`: requests to the host and its subdomains, and pages there.
pub fn rule_domain(host: &str) -> String {
    let host = host.to_lowercase();
    format!("||{}^", host.strip_prefix("www.").unwrap_or(&host))
}

/// The exact address as a page or a frame; None for an address a rule cannot hold (`$` starts
/// the options, `|` ends the pattern).
pub fn rule_link(url: &str) -> Option<String> {
    if !web(url) || url.contains('$') || url.contains('|') {
        return None;
    }
    Some(format!("|{url}|$document,subdocument"))
}

/// "Block domain" is offered for another site only, never the page's own.
pub fn offers_domain(page_site: &str, target_site: &str) -> bool {
    !target_site.is_empty() && target_site != page_site
}

/// The host of an http(s) address, lower case; None for anything else.
pub fn rule_host(url: &str) -> Option<String> {
    let u = Url::parse(url).ok()?;
    if u.scheme() != "http" && u.scheme() != "https" {
        return None;
    }
    u.host_str().map(str::to_lowercase)
}

/// Copy link address leaves out `mailto:` and `tel:` (Android), and tracking parameters.
pub fn copied_link(href: &str) -> String {
    let link = href
        .strip_prefix("mailto:")
        .or_else(|| href.strip_prefix("tel:"))
        .unwrap_or(href);
    ct_core::api::omnibox::clean_link(link.into())
}

/// At most one menu per 500 ms per tab: a page cannot pop menus up by itself (Review Focus 5).
pub struct Gate(Mutex<Vec<(u32, i64)>>);

impl Gate {
    pub const fn new() -> Self {
        Self(Mutex::new(Vec::new()))
    }

    pub fn allow(&self, tab: u32, now_ms: i64) -> bool {
        let mut seen = self.0.lock().unwrap();
        match seen.iter_mut().find(|(t, _)| *t == tab) {
            Some((_, last)) if now_ms - *last < 500 => false,
            Some((_, last)) => {
                *last = now_ms;
                true
            }
            None => {
                seen.push((tab, now_ms));
                if seen.len() > 64 {
                    seen.remove(0);
                }
                true
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn actions(rows: &[Row]) -> Vec<Action> {
        rows.iter()
            .filter_map(|r| match r {
                Row::Item(a, _) => Some(a.clone()),
                Row::Separator => None,
            })
            .collect()
    }

    fn link(href: &str, text: Option<&str>) -> PageMenu {
        PageMenu {
            href: Some(href.into()),
            text: text.map(Into::into),
            ..Default::default()
        }
    }

    const PAGE: &str = "https://news.example/a";

    /// A tab in a group offers its link in a new tab of that group, after Open in new tab.
    #[test]
    fn a_grouped_tab_offers_open_in_group() {
        use Action::*;
        let m = link("https://news.example/b", Some("B"));
        let rows = actions(&items(&m, PAGE, false, "duckduckgo", true));
        assert_eq!(&rows[..3], [OpenNewTab, OpenInGroup, ReadLater]);
        let rows = actions(&items(&m, PAGE, false, "duckduckgo", false));
        assert!(!rows.contains(&OpenInGroup));
    }

    #[test]
    fn a_web_link_gives_android_order() {
        use Action::*;
        let m = link("https://news.example/b", Some("B"));
        assert_eq!(
            actions(&items(&m, PAGE, false, "duckduckgo", false)),
            [
                OpenNewTab,
                ReadLater,
                OpenIncognito,
                CopyLink,
                CopyLinkText,
                DownloadLink,
                ShareLink,
                BlockLink
            ]
        );
        assert_eq!(
            actions(&items(&m, PAGE, true, "duckduckgo", false)),
            [
                OpenNewTab,
                CopyLink,
                CopyLinkText,
                DownloadLink,
                ShareLink,
                BlockLink
            ]
        );
    }

    #[test]
    fn mailto_copies_without_scheme() {
        let m = link("mailto:a@b.c", None);
        assert_eq!(
            actions(&items(&m, PAGE, false, "google", false)),
            [Action::CopyLink]
        );
        assert_eq!(copied_link("mailto:a@b.c"), "a@b.c");
        assert_eq!(copied_link("tel:+62123"), "+62123");
        assert_eq!(copied_link("https://a.example/"), "https://a.example/");
        assert_eq!(
            copied_link("https://a.example/?id=1&utm_source=x"),
            "https://a.example/?id=1"
        );
    }

    #[test]
    fn javascript_links_give_no_menu() {
        let m = link("JavaScript:void(0)", Some("x"));
        assert!(items(&m, PAGE, false, "google", false).is_empty());
    }

    #[test]
    fn selection_rows_only_without_link_or_image() {
        let sel = PageMenu {
            selection: Some("hello".into()),
            ..Default::default()
        };
        assert_eq!(
            actions(&items(&sel, PAGE, false, "google", false)),
            [Action::CopySelection, Action::SearchSelection]
        );
        let both = PageMenu {
            selection: Some("hello".into()),
            ..link("https://news.example/b", None)
        };
        assert!(
            !actions(&items(&both, PAGE, false, "google", false)).contains(&Action::CopySelection)
        );
    }

    #[test]
    fn block_rows_skip_the_page_own_site() {
        let own = link("https://www.news.example/b", None);
        let rows = items(&own, PAGE, false, "google", false);
        assert!(
            !actions(&rows)
                .iter()
                .any(|a| matches!(a, Action::BlockDomain(_)))
        );
        assert!(actions(&rows).contains(&Action::BlockLink));
        let other = link("https://www.ads.example/x", None);
        let rows = items(&other, PAGE, false, "google", false);
        assert!(actions(&rows).contains(&Action::BlockDomain("www.ads.example".into())));
        let label = rows
            .iter()
            .find_map(|r| match r {
                Row::Item(Action::BlockDomain(_), l) => Some(l.clone()),
                _ => None,
            })
            .unwrap();
        assert_eq!(label, tr_args("block_domain_x", &["ads.example"]));
    }

    #[test]
    fn image_rows_follow_android() {
        use Action::*;
        let img = PageMenu {
            src: Some("https://cdn.example/a.png".into()),
            ..Default::default()
        };
        let q = "https%3A%2F%2Fcdn.example%2Fa.png";
        let mut want = vec![OpenImage];
        // Windows downloads the page's own origin only (`downloadable`).
        if downloadable(PAGE, "https://cdn.example/a.png") {
            want.push(DownloadImage);
        }
        want.push(CopyImage);
        if !crate::share::linux_copies() {
            want.push(ShareImage);
        }
        want.push(SearchImage(format!(
            "https://lens.google.com/uploadbyurl?url={q}"
        )));
        want.push(BlockDomain("cdn.example".into()));
        assert_eq!(actions(&items(&img, PAGE, false, "google", false)), want);
        // Held by the data saver: Load image comes first.
        let held = PageMenu {
            waits: true,
            ..img.clone()
        };
        want.insert(0, LoadImage);
        assert_eq!(actions(&items(&held, PAGE, false, "google", false)), want);
        let bing = actions(&items(&img, PAGE, false, "bing", false));
        assert!(bing.contains(&SearchImage(format!(
            "https://www.bing.com/images/search?view=detailv2&iss=sbi&q=imgurl:{q}"
        ))));
        let ddg = actions(&items(&img, PAGE, false, "duckduckgo", false));
        assert!(!ddg.iter().any(|a| matches!(a, SearchImage(_))));
        // A linked image: the link's rows, a separator, the image's; no link text.
        let linked = PageMenu {
            text: Some("t".into()),
            ..PageMenu {
                src: img.src.clone(),
                ..link("https://news.example/b", Some("t"))
            }
        };
        let rows = items(&linked, PAGE, false, "duckduckgo", false);
        assert!(!actions(&rows).contains(&CopyLinkText));
        assert!(rows.contains(&Row::Separator));
    }

    #[test]
    fn downloads_follow_the_page_origin_on_windows() {
        assert!(same_origin(
            "https://a.example/x",
            "https://a.example:443/y"
        ));
        assert!(!same_origin("https://a.example/x", "http://a.example/y"));
        assert!(!same_origin("https://a.example/x", "https://b.example/y"));
        assert!(downloadable(PAGE, "data:image/png;base64,AAAA"));
        assert!(downloadable(PAGE, "https://news.example/f.zip"));
        assert!(!downloadable(PAGE, "mailto:a@b.c"));
        assert_eq!(
            downloadable(PAGE, "https://cdn.example/f.zip"),
            !cfg!(windows)
        );
        let m = link("https://cdn.example/f.zip", None);
        let rows = actions(&items(&m, PAGE, false, "google", false));
        assert_eq!(rows.contains(&Action::DownloadLink), !cfg!(windows));
    }

    #[test]
    fn data_images_download_only() {
        let img = PageMenu {
            src: Some("data:image/png;base64,AAAA".into()),
            ..Default::default()
        };
        assert_eq!(
            actions(&items(&img, PAGE, false, "google", false)),
            [Action::DownloadImage]
        );
    }

    #[test]
    fn my_filter_rules_as_android() {
        assert_eq!(rule_domain("WWW.Ads.Example"), "||ads.example^");
        assert_eq!(
            rule_link("https://a.example/x?y=1").as_deref(),
            Some("|https://a.example/x?y=1|$document,subdocument")
        );
        assert_eq!(rule_link("https://a.example/$x"), None);
        assert_eq!(rule_link("https://a.example/|x"), None);
        assert_eq!(rule_link("ftp://a.example/"), None);
        assert_eq!(
            rule_host("https://A.Example/x").as_deref(),
            Some("a.example")
        );
        assert_eq!(rule_host("mailto:a@b.c"), None);
        assert!(offers_domain("news.example", "ads.example"));
        assert!(!offers_domain("news.example", "news.example"));
        assert!(!offers_domain("news.example", ""));
    }

    #[test]
    fn gate_allows_one_menu_per_half_second() {
        let g = Gate::new();
        assert!(g.allow(1, 1_000));
        assert!(!g.allow(1, 1_400));
        assert!(g.allow(2, 1_400));
        assert!(g.allow(1, 1_500));
    }
}
