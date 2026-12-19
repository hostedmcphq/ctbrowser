use super::dto::{ctx, CtError};
use crate::domain::model::{ClearRange, HistoryEntry, TopSite, Transition};

/// Queued and written in batches. `incognito = true` is accepted and dropped (docs/07 §3).
pub fn record_visit(
    url: String,
    title: String,
    transition: Transition,
    incognito: bool,
) -> Result<(), CtError> {
    Ok(ctx()?
        .profile()
        .history
        .record_visit(&url, &title, transition, incognito)?)
}

pub fn update_title(url: String, title: String) -> Result<(), CtError> {
    Ok(ctx()?.profile().history.update_title(&url, &title)?)
}

/// Newest first; page with `before_ms` = `visited_at` of the last entry.
pub fn list_history(before_ms: Option<i64>, limit: u32) -> Result<Vec<HistoryEntry>, CtError> {
    Ok(ctx()?.profile().history.list(before_ms, limit)?)
}

pub fn search_history(query: String, limit: u32) -> Result<Vec<HistoryEntry>, CtError> {
    Ok(ctx()?.profile().history.search(&query, limit)?)
}

/// Hosts visited most in the last 90 days, for the new tab page.
pub fn top_sites(limit: u32) -> Result<Vec<TopSite>, CtError> {
    Ok(ctx()?.profile().history.top_sites(limit)?)
}

pub fn delete_history(ids: Vec<i64>) -> Result<(), CtError> {
    Ok(ctx()?.profile().history.delete(&ids)?)
}

pub fn delete_history_for_url(url: String) -> Result<(), CtError> {
    Ok(ctx()?.profile().history.delete_url(&url)?)
}

pub fn delete_history_for_host(host: String) -> Result<(), CtError> {
    Ok(ctx()?.profile().history.delete_host(&host)?)
}

pub fn clear_history(range: ClearRange) -> Result<u32, CtError> {
    Ok(ctx()?.profile().history.clear(range)?)
}
