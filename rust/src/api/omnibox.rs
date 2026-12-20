use super::dto::{ctx, CtError};
use crate::domain::model::{DisplayUrl, InputKind, Suggestion};

/// URL or search with the user's engine (docs/09 §4.1); < 50 µs.
pub fn classify_input(text: String) -> InputKind {
    let engine = ctx()
        .map(|c| c.settings.get().search_engine)
        .unwrap_or_default();
    crate::app::omnibox::classify::classify(&text, &engine)
}

/// A search for [text] with the user's engine, whatever it looks like (selected text, docs/09
/// §11.3): no URL rules, no keywords.
pub fn search_url(text: String) -> String {
    let engine = ctx()
        .map(|c| c.settings.get().search_engine)
        .unwrap_or_default();
    let q: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let q: String = q.chars().take(500).collect();
    crate::app::omnibox::engines::search(&engine, &q)
}

pub fn local_suggestions(text: String, limit: u32) -> Result<Vec<Suggestion>, CtError> {
    Ok(ctx()?.profile().omnibox.local(&text, limit.min(20))?)
}

/// Remote suggestion URL for the user's engine, or None when off or too short. Dart must not
/// call it for incognito tabs (docs/09 §4.2).
pub fn suggest_request_url(text: String) -> Option<String> {
    let c = ctx().ok()?;
    let s = c.settings.get();
    c.profile()
        .omnibox
        .suggest_url(&text, &s.search_engine, s.suggestions)
}

/// Domain-first split of a URL for the omnibox, tab cards and lists (DESIGN.md §2).
pub fn display_url(url: String) -> DisplayUrl {
    crate::domain::url::display_parts(&url)
}

/// [text] as the address of a search engine of the person's own, ready for the `search_engine`
/// setting (docs/09 §11.2); None when it has no `%s` after the host.
pub fn engine_address(text: String) -> Option<String> {
    crate::app::omnibox::engines::own_address(&text)
}

/// [link] as it is copied or shared: without `utm_…`, `fbclid` and the like (docs/09 §11.3).
pub fn clean_link(link: String) -> String {
    crate::domain::url::clean_link(&link)
}

pub fn parse_remote_suggestions(body: String) -> Vec<String> {
    crate::app::omnibox::engines::parse_suggestions(&body)
}
