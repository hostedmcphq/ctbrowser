//! URL value helpers shared by history, omnibox and adblock (docs/04 §5).

use url::Url;

/// History form of a URL: http(s) only, no fragment. `None` for URLs that are never recorded
/// (`about:`, `data:`, `blob:`, `javascript:`, `file:`, garbage).
pub fn normalize(input: &str) -> Option<String> {
    let mut url = Url::parse(input).ok()?;
    if !matches!(url.scheme(), "http" | "https") || url.host_str().is_none() {
        return None;
    }
    url.set_fragment(None);
    Some(url.into())
}

/// Host without a leading `www.`.
pub fn display_host(url: &str) -> Option<String> {
    let host = Url::parse(url).ok()?.host_str()?.to_ascii_lowercase();
    Some(
        host.strip_prefix("www.")
            .map(str::to_string)
            .unwrap_or(host),
    )
}

/// eTLD+1 of a URL or bare host (`news.bbc.co.uk` → `bbc.co.uk`). IPs and single-label hosts
/// return themselves.
pub fn registrable_domain(url_or_host: &str) -> Option<String> {
    let host = if url_or_host.contains("://") {
        Url::parse(url_or_host)
            .ok()?
            .host_str()?
            .to_ascii_lowercase()
    } else {
        url_or_host.trim_end_matches('.').to_ascii_lowercase()
    };
    if host.is_empty() {
        return None;
    }
    let host = host
        .trim_start_matches('[')
        .trim_end_matches(']')
        .to_string();
    if host.parse::<std::net::IpAddr>().is_ok() || !host.contains('.') {
        return Some(host);
    }
    match super::psl::parse(&host) {
        Some(name) => Some(name.root().unwrap_or(&host).to_string()),
        None => Some(host),
    }
}

/// True when the last label of `host` is a known public suffix (PSL), e.g. `kompas.com`.
pub fn has_known_suffix(host: &str) -> bool {
    super::psl::parse(host).is_some_and(|n| n.has_known_suffix() && n.root().is_some())
}

/// Query parameters that only follow the person who opens the link: the names that start so, and
/// the whole names. None of them changes what a page shows.
const TRACKING_PREFIXES: [&str; 4] = ["utm_", "hsa_", "mtm_", "pk_"];
const TRACKING: &[&str] = &[
    "_branch_match_id",
    "_branch_referrer",
    "_ga",
    "_gl",
    "_hsenc",
    "_hsmi",
    "_openstat",
    "dclid",
    "epik",
    "fbclid",
    "gad_campaignid",
    "gad_source",
    "gbraid",
    "gclid",
    "gclsrc",
    "igsh",
    "igshid",
    "li_fat_id",
    "mc_cid",
    "mc_eid",
    "mkt_tok",
    "msclkid",
    "oly_anon_id",
    "oly_enc_id",
    "rb_clickid",
    "srsltid",
    "ttclid",
    "twclid",
    "vero_id",
    "wbraid",
    "wickedid",
    "yclid",
    "ysclid",
];
/// Sites whose Share button adds `si`, the sharer's mark; elsewhere the name may mean something.
const SHARE_MARK: [&str; 3] = ["youtube.com", "youtu.be", "spotify.com"];

/// A link as it is copied or shared: without its tracking parameters, every other byte as it was.
/// Anything that is not an http(s) address comes back whole.
pub fn clean_link(link: &str) -> String {
    let web = ["http://", "https://"].iter().any(|s| {
        link.get(..s.len())
            .is_some_and(|h| h.eq_ignore_ascii_case(s))
    });
    let (address, fragment) = link.split_at(link.find('#').unwrap_or(link.len()));
    let Some((page, query)) = address.split_once('?').filter(|_| web) else {
        return link.to_string();
    };
    let marked = registrable_domain(page).is_some_and(|d| SHARE_MARK.contains(&d.as_str()));
    let kept: Vec<&str> = query
        .split('&')
        .filter(|pair| {
            let name = pair.split('=').next().unwrap_or("").to_ascii_lowercase();
            !(TRACKING_PREFIXES.iter().any(|p| name.starts_with(p))
                || TRACKING.contains(&name.as_str())
                || marked && name == "si")
        })
        .collect();
    if kept.is_empty() {
        format!("{page}{fragment}")
    } else {
        format!("{page}?{}{fragment}", kept.join("&"))
    }
}

/// Splits a URL for display: no scheme, `www.` kept as part of `sub`, path/query in `rest`.
/// Non-http URLs come back whole in `rest`.
pub fn display_parts(input: &str) -> crate::domain::model::DisplayUrl {
    use crate::domain::model::DisplayUrl;
    let Ok(url) = Url::parse(input) else {
        return DisplayUrl {
            rest: input.to_string(),
            ..DisplayUrl::default()
        };
    };
    let (Some(host), true) = (url.host_str(), matches!(url.scheme(), "http" | "https")) else {
        return DisplayUrl {
            rest: input.to_string(),
            ..DisplayUrl::default()
        };
    };
    let domain = registrable_domain(host).unwrap_or_else(|| host.to_string());
    let sub = host.strip_suffix(&domain).unwrap_or("").to_string();
    let port = url.port().map(|p| format!(":{p}")).unwrap_or_default();
    let mut rest = format!("{port}{}", url.path());
    if rest == "/" {
        rest.clear();
    }
    if let Some(q) = url.query() {
        rest.push('?');
        rest.push_str(q);
    }
    DisplayUrl {
        sub,
        domain,
        rest,
        secure: url.scheme() == "https",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_drops_fragment_and_rejects_non_http() {
        assert_eq!(
            normalize("HTTPS://Example.COM:443/a?b=1#top").unwrap(),
            "https://example.com/a?b=1"
        );
        assert!(normalize("javascript:alert(1)").is_none());
        assert!(normalize("data:text/html,hi").is_none());
        assert!(normalize("about:blank").is_none());
    }

    #[test]
    fn a_copied_link_loses_only_its_tracking() {
        for (link, clean) in [
            (
                "https://a.example/p?utm_source=x&id=7&UTM_Medium=y&fbclid=z#part",
                "https://a.example/p?id=7#part",
            ),
            ("https://a.example/?gclid=1", "https://a.example/"),
            // Everything else keeps its bytes: order, escapes, empty and repeated parameters.
            (
                "HTTPS://A.example/%7Ex?b=%20&a&&a=1&q=utm_source",
                "HTTPS://A.example/%7Ex?b=%20&a&&a=1&q=utm_source",
            ),
            ("https://a.example/?", "https://a.example/?"),
            (
                "https://youtu.be/abc?si=me&t=10",
                "https://youtu.be/abc?t=10",
            ),
            (
                "https://www.youtube.com/watch?v=abc&si=me",
                "https://www.youtube.com/watch?v=abc",
            ),
            ("https://a.example/?si=unit", "https://a.example/?si=unit"),
            // A question mark in the fragment is not a query.
            (
                "https://a.example/#/x?utm_source=1",
                "https://a.example/#/x?utm_source=1",
            ),
            ("a@b.c?utm_source=1", "a@b.c?utm_source=1"),
            ("\u{1f600}\u{1f600}\u{1f600}", "\u{1f600}\u{1f600}\u{1f600}"),
        ] {
            assert_eq!(clean_link(link), clean);
        }
    }

    #[test]
    fn registrable_domain_uses_psl() {
        assert_eq!(
            registrable_domain("https://news.bbc.co.uk/x").unwrap(),
            "bbc.co.uk"
        );
        assert_eq!(registrable_domain("www.kompas.com").unwrap(), "kompas.com");
        assert_eq!(
            registrable_domain("http://192.168.1.1/").unwrap(),
            "192.168.1.1"
        );
        assert_eq!(registrable_domain("localhost").unwrap(), "localhost");
    }

    #[test]
    fn display_parts_split() {
        let d = display_parts("https://news.bbc.co.uk/sport/x?y=1#f");
        assert_eq!(
            (d.sub.as_str(), d.domain.as_str(), d.rest.as_str(), d.secure),
            ("news.", "bbc.co.uk", "/sport/x?y=1", true)
        );
        let d = display_parts("http://paypa1-login.com/paypal/signin");
        assert_eq!(
            (d.sub.as_str(), d.domain.as_str(), d.secure),
            ("", "paypa1-login.com", false)
        );
        assert_eq!(display_parts("https://example.com/").rest, "");
        assert_eq!(
            display_parts("http://192.168.1.1:8080/a").domain,
            "192.168.1.1"
        );
        assert_eq!(display_parts("about:blank").rest, "about:blank");
    }

    #[test]
    fn known_suffix() {
        assert!(has_known_suffix("detik.com"));
        assert!(has_known_suffix("example.co.id"));
        assert!(!has_known_suffix("flutter"));
        assert!(!has_known_suffix("readme.notatld"));
    }
}
