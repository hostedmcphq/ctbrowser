//! Omnibox input → URL or search (docs/09 §4.1). Pure string work, no storage.

use super::engines::{by_id, fill};
use crate::domain::model::InputKind;
use crate::domain::url::has_known_suffix;

pub fn classify(input: &str, engine: &str) -> InputKind {
    let text = input.trim();
    if text.is_empty() {
        return InputKind::Empty;
    }
    let search = |q: &str| InputKind::Search {
        url: fill(by_id(engine).search, q),
    };
    let lower = text.to_ascii_lowercase();

    // 2. Explicit http(s)
    if lower.starts_with("http://") || lower.starts_with("https://") {
        return match url::Url::parse(text) {
            Ok(u) if u.host_str().is_some() => InputKind::Url { url: u.into() },
            _ => search(text),
        };
    }
    // 3, 4. Other schemes are never loaded from the omnibox, except about:blank.
    if lower == "about:blank" {
        return InputKind::Url {
            url: "about:blank".into(),
        };
    }
    for scheme in [
        "about:",
        "data:",
        "javascript:",
        "file:",
        "intent:",
        "content:",
        "blob:",
        "view-source:",
    ] {
        if lower.starts_with(scheme) {
            return search(text);
        }
    }
    // Keyword + space: one search with that engine (docs/09 §11.2), e.g. `w jakarta`.
    if let Some((word, rest)) = text.split_once(char::is_whitespace) {
        let query = rest.trim();
        let template = KEYWORDS
            .iter()
            .find(|(k, _)| word.eq_ignore_ascii_case(k))
            .map(|(_, t)| *t);
        if let (Some(template), false) = (template, query.is_empty()) {
            return InputKind::Search {
                url: fill(template, query),
            };
        }
    }
    // 5. Spaces mean words.
    if text.chars().any(char::is_whitespace) {
        return search(text);
    }
    // 9. A question mark at either end forces a search.
    if text.starts_with('?') || text.ends_with('?') {
        return search(text.trim_matches('?'));
    }
    let host_end = text.find(['/', '?', '#']).unwrap_or(text.len());
    let authority = &text[..host_end];
    let host = match authority.strip_prefix('[') {
        Some(v6) => match v6.find(']') {
            Some(close) => &authority[..close + 2],
            None => return search(text),
        },
        None => authority
            .rsplit_once(':')
            .filter(|(_, p)| p.chars().all(|c| c.is_ascii_digit()))
            .map_or(authority, |(h, _)| h),
    };
    let host_lower = host.to_ascii_lowercase();
    // 6. localhost, 7. IP literals: plain http.
    let is_ip = host_lower
        .trim_start_matches('[')
        .trim_end_matches(']')
        .parse::<std::net::IpAddr>()
        .is_ok();
    if host_lower == "localhost" || is_ip {
        return as_url(&format!("http://{text}")).unwrap_or_else(|| search(text));
    }
    // 8. Domain with a known public suffix: https.
    let valid_chars = host_lower
        .chars()
        .all(|c| c.is_alphanumeric() || c == '-' || c == '.');
    if valid_chars && host_lower.contains('.') && has_known_suffix(&host_lower) {
        return as_url(&format!("https://{text}")).unwrap_or_else(|| search(text));
    }
    // 10.
    search(text)
}

/// Search engine keywords: the word, then a space, then the query.
pub const KEYWORDS: [(&str, &str); 4] = [
    ("g", "https://www.google.com/search?q={q}"),
    ("ddg", "https://duckduckgo.com/?q={q}"),
    ("b", "https://www.bing.com/search?q={q}"),
    (
        "w",
        "https://en.wikipedia.org/wiki/Special:Search?search={q}",
    ),
];

fn as_url(candidate: &str) -> Option<InputKind> {
    let u = url::Url::parse(candidate).ok()?;
    u.host_str()?;
    Some(InputKind::Url { url: u.into() })
}

#[cfg(test)]
mod tests {
    use super::classify;
    use crate::domain::model::InputKind::{self, *};

    fn url(s: &str) -> InputKind {
        Url { url: s.into() }
    }
    fn ddg(q: &str) -> InputKind {
        Search {
            url: format!("https://duckduckgo.com/?q={q}"),
        }
    }

    #[test]
    fn rules_of_docs_09_4_1() {
        assert_eq!(classify("   ", "duckduckgo"), Empty);
        assert_eq!(
            classify("https://Example.com/a b", "duckduckgo"),
            url("https://example.com/a%20b")
        );
        assert_eq!(classify("about:blank", "duckduckgo"), url("about:blank"));
        assert_eq!(
            classify("javascript:alert(1)", "duckduckgo"),
            ddg("javascript%3Aalert%281%29")
        );
        assert_eq!(
            classify("data:text/html,x", "duckduckgo"),
            ddg("data%3Atext%2Fhtml%2Cx")
        );
        assert_eq!(
            classify("cuaca jakarta", "duckduckgo"),
            ddg("cuaca+jakarta")
        );
        assert_eq!(
            classify("localhost:8080/app", "duckduckgo"),
            url("http://localhost:8080/app")
        );
        assert_eq!(
            classify("192.168.1.1", "duckduckgo"),
            url("http://192.168.1.1/")
        );
        assert_eq!(
            classify("[::1]:3000", "duckduckgo"),
            url("http://[::1]:3000/")
        );
        assert_eq!(
            classify("kompas.com", "duckduckgo"),
            url("https://kompas.com/")
        );
        assert_eq!(
            classify("detik.com/news?x=1", "duckduckgo"),
            url("https://detik.com/news?x=1")
        );
        assert_eq!(
            classify("example.co.id:8443", "duckduckgo"),
            url("https://example.co.id:8443/")
        );
        assert_eq!(classify("readme.md?", "duckduckgo"), ddg("readme.md"));
        assert_eq!(classify("flutter", "duckduckgo"), ddg("flutter"));
        assert_eq!(
            classify("g  cuaca jakarta ", "duckduckgo"),
            Search {
                url: "https://www.google.com/search?q=cuaca+jakarta".into()
            }
        );
        assert_eq!(classify("DDG rust", "google"), ddg("rust"));
        assert_eq!(
            classify("b kompas.com", "duckduckgo"),
            Search {
                url: "https://www.bing.com/search?q=kompas.com".into()
            }
        );
        assert_eq!(
            classify("w Borobudur", "duckduckgo"),
            Search {
                url: "https://en.wikipedia.org/wiki/Special:Search?search=Borobudur".into()
            }
        );
        // A keyword alone, or a word that only starts like one, is an ordinary input.
        assert_eq!(classify("g ", "duckduckgo"), ddg("g"));
        assert_eq!(classify("go home", "duckduckgo"), ddg("go+home"));
        assert_eq!(classify("file.notatld", "duckduckgo"), ddg("file.notatld"));
        assert_eq!(
            classify("flutter", "google"),
            Search {
                url: "https://www.google.com/search?q=flutter".into()
            }
        );
    }
}
