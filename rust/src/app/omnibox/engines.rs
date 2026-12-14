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
