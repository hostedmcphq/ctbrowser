//! Search engines: one table for search URLs, suggestion URLs and their response format
//! (docs/03 §9.2).

pub struct SearchEngine {
    pub id: &'static str,
    pub search: &'static str,
    pub suggest: Option<&'static str>,
}

pub const ENGINES: &[SearchEngine] = &[
    SearchEngine {
        id: "duckduckgo",
        search: "https://duckduckgo.com/?q={q}",
        suggest: Some("https://duckduckgo.com/ac/?q={q}&type=list"),
    },
    SearchEngine {
        id: "google",
        search: "https://www.google.com/search?q={q}",
        suggest: Some("https://suggestqueries.google.com/complete/search?client=firefox&q={q}"),
    },
    SearchEngine {
        id: "bing",
        search: "https://www.bing.com/search?q={q}",
        suggest: Some("https://api.bing.com/osjson.aspx?query={q}"),
    },
    SearchEngine {
        id: "brave",
        search: "https://search.brave.com/search?q={q}",
        suggest: Some("https://search.brave.com/api/suggest?q={q}"),
    },
    SearchEngine {
        id: "startpage",
        search: "https://www.startpage.com/do/search?q={q}",
        suggest: None,
    },
    SearchEngine {
        id: "ecosia",
        search: "https://www.ecosia.org/search?q={q}",
        suggest: None,
    },
];

pub fn by_id(id: &str) -> &'static SearchEngine {
    ENGINES
        .iter()
        .find(|e| e.id == id)
        .or_else(|| ENGINES.iter().find(|e| e.id == "duckduckgo"))
        .expect("duckduckgo is in ENGINES")
}

pub fn fill(template: &str, query: &str) -> String {
    let q: String = url::form_urlencoded::byte_serialize(query.as_bytes()).collect();
    template.replace("{q}", &q)
}

/// Where the search words go in the address of an engine the person added.
const WORDS: &str = "%s";

/// Whether `engine` is an address of the person's own, not one of [`ENGINES`].
fn is_own(engine: &str) -> bool {
    engine.contains("://") && engine.contains(WORDS)
}

/// The search address for `query`. In an own address a space is `%20`, right in a path too.
pub fn search(engine: &str, query: &str) -> String {
    if !is_own(engine) {
        return fill(by_id(engine).search, query);
    }
    let words = percent_encoding::utf8_percent_encode(query, percent_encoding::NON_ALPHANUMERIC);
    engine.replace(WORDS, &words.to_string())
}

/// The suggestion address of the engine, when it has one; an own engine has none.
pub fn suggest(engine: &str) -> Option<&'static str> {
    if is_own(engine) {
        return None;
    }
    by_id(engine).suggest
}

/// What the person typed as a search engine's address: http(s), `https://` added when left out,
/// with `%s` (or OpenSearch's `{searchTerms}`) somewhere after the host. `None` when it is not one.
pub fn own_address(typed: &str) -> Option<String> {
    let typed = typed.trim().replace("{searchTerms}", WORDS);
    let address = if typed.contains("://") {
        typed
    } else {
        format!("https://{typed}")
    };
    let url = url::Url::parse(&address.replace(WORDS, "x")).ok()?;
    let host_at = address.find("://")? + 3;
    let after_host = address[host_at..].find(['/', '?', '#'])? + host_at;
    let ok = matches!(url.scheme(), "http" | "https")
        && url.host_str().is_some()
        && address.find(WORDS)? > after_host
        && address.len() <= 2048
        && !address.chars().any(|c| c.is_whitespace() || c.is_control());
    ok.then_some(address)
}

/// What the settings may hold: an id of [`ENGINES`], or an address as [`own_address`] gives it.
pub fn known(engine: &str) -> bool {
    ENGINES.iter().any(|e| e.id == engine) || own_address(engine).as_deref() == Some(engine)
}

/// Every supported engine answers in OpenSearch JSON: `["query", ["s1", "s2", ...]]`.
pub fn parse_suggestions(body: &str) -> Vec<String> {
    match serde_json::from_str::<serde_json::Value>(body) {
        Ok(serde_json::Value::Array(a)) => a
            .get(1)
            .and_then(|v| v.as_array())
            .map(|list| {
                list.iter()
                    .filter_map(|s| s.as_str().map(str::to_string))
                    .take(8)
                    .collect()
            })
            .unwrap_or_default(),
        _ => vec![],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_own_engine_is_an_address_with_the_words_after_the_host() {
        for (typed, stored) in [
            (
                " example.com/search?q=%s ",
                Some("https://example.com/search?q=%s"),
            ),
            (
                "http://192.168.1.5:8080/?q=%s&l=id",
                Some("http://192.168.1.5:8080/?q=%s&l=id"),
            ),
            (
                "https://a.example/{searchTerms}",
                Some("https://a.example/%s"),
            ),
            ("https://a.example/search?q=", None),
            ("https://%s.example/", None),
            ("https://%s", None),
            ("%s", None),
            ("javascript://a/%s", None),
            ("https://a.example/a b?q=%s", None),
            ("", None),
        ] {
            assert_eq!(own_address(typed).as_deref(), stored, "{typed}");
            assert!(stored.is_none_or(known), "{typed}");
        }
        assert!(known("bing"));
        assert!(!known("altavista"));
        assert!(!known("example.com/?q=%s"));
    }

    #[test]
    fn an_own_engine_searches_and_suggests_nothing() {
        let own = "https://a.example/find/%s?again=%s";
        assert_eq!(
            search(own, "kopi & t%s"),
            "https://a.example/find/kopi%20%26%20t%25s?again=kopi%20%26%20t%25s"
        );
        assert_eq!(suggest(own), None);
        assert!(suggest("google").is_some());
        assert_eq!(
            search("ecosia", "a b"),
            "https://www.ecosia.org/search?q=a+b"
        );
        // An id nobody knows searches with the default.
        assert!(search("altavista", "a").starts_with("https://duckduckgo.com/"));
    }
}
