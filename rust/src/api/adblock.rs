use super::dto::{ctx, CtError};
use crate::domain::model::{
    ContentRulesInfo, CosmeticPayload, DailyStat, EngineStatus, MyFilters, MyFiltersResult,
    RequestInfo, TabRequests, TabStats, Verdict,
};
use crate::domain::url::registrable_domain;

/// engine.dat → memory; rebuilds from stored lists or falls back to the starter list. My
/// filters load with it.
pub fn load_engine() -> Result<EngineStatus, CtError> {
    let c = ctx()?;
    let status = c.filters.load_engine()?;
    if let Err(e) = c.my_filters.load() {
        log::warn!("my filters: {e}");
    }
    Ok(status)
}

/// My filters as typed, and how many lines are rules
/// (docs/decisions/2026-12-07-setelan-via.md §5.1).
pub fn my_filters() -> Result<MyFilters, CtError> {
    Ok(ctx()?.my_filters.get()?)
}

/// Stores the text as typed; lines that are not rules are kept and reported in `invalid`.
pub fn set_my_filters(text: String) -> Result<MyFiltersResult, CtError> {
    Ok(ctx()?.my_filters.set(&text)?)
}

/// Appends one rule unless the text already has that line.
pub fn add_my_filter(rule: String) -> Result<MyFiltersResult, CtError> {
    Ok(ctx()?.my_filters.add(&rule)?)
}

/// Takes out every line that is `rule` (Undo after a block).
pub fn remove_my_filter(rule: String) -> Result<MyFiltersResult, CtError> {
    Ok(ctx()?.my_filters.remove(&rule)?)
}

pub fn engine_status() -> EngineStatus {
    ctx()
        .map(|c| c.adblock.status())
        .unwrap_or(EngineStatus::Empty)
}

/// HOT PATH (docs/03 §6.2). Never fails: anything unexpected is `Allow`.
pub fn check_request(req: RequestInfo) -> Verdict {
    match ctx() {
        Ok(c) => c.adblock.check(&req),
        Err(_) => Verdict::Allow,
    }
}

/// A main-frame navigation (docs/09 §3.7): `Block` for a page a rule blocks itself, `Rewrite`
/// without tracking parameters (`removeparam`), else `Allow`. Never fails.
pub fn check_navigation(url: String) -> Verdict {
    match ctx() {
        Ok(c) => c.adblock.check_navigation(&url),
        Err(_) => Verdict::Allow,
    }
}

/// A page opened `url` in a new tab (docs/09 §3.7): true for a pop-up ad to close. Never fails.
pub fn check_popup(url: String, opener: String, tab_id: u32) -> bool {
    ctx().is_ok_and(|c| c.adblock.check_popup(&url, &opener, tab_id))
}

pub fn cosmetic_for_url(url: String) -> CosmeticPayload {
    ctx().map(|c| c.adblock.cosmetic(&url)).unwrap_or_default()
}

/// Document-start script for `url`'s host, "" when there is nothing to inject.
/// `function(R){…}` that runs procedural rules, for the fallback scripts (docs/09 §3.5).
pub fn procedural_runner() -> String {
    crate::app::adblock::procedural_runner()
}

pub fn host_script(url: String) -> String {
    ctx()
        .map(|c| c.adblock.host_script(&url))
        .unwrap_or_default()
}

/// WebKit content-blocking rules for the enabled lists, written as `rules-<n>.json` in `dir`
/// (docs/09 §3.8). WebKit platforms only (iOS, macOS, Linux; ADR-31); others get `InvalidInput`.
/// `force` writes the files again although the key is unchanged.
pub fn content_rules(dir: String, force: Option<bool>) -> Result<ContentRulesInfo, CtError> {
    #[cfg(any(target_os = "ios", target_os = "macos", target_os = "linux"))]
    return Ok(ctx()?
        .filters
        .content_rules(std::path::Path::new(&dir), force.unwrap_or(false))?);
    #[cfg(not(any(target_os = "ios", target_os = "macos", target_os = "linux")))]
    {
        let _ = (dir, force);
        Err(CtError::InvalidInput(
            "content rules are for WebKit platforms".into(),
        ))
    }
}

/// CSS for generic rules matching the classes and ids seen on the page (≤ 500 of each).
pub fn hidden_selectors(url: String, classes: Vec<String>, ids: Vec<String>) -> String {
    ctx()
        .map(|c| c.adblock.hidden(&url, &classes, &ids))
        .unwrap_or_default()
}

pub fn tab_stats(tab_id: u32) -> TabStats {
    ctx().map(|c| c.stats.tab(tab_id)).unwrap_or_default()
}

/// The privacy report's requests of the tab, per site, as seen from `page_url`
/// (docs/decisions/2026-12-05-laporan-privasi.md §5.1). Memory only; never fails.
pub fn tab_requests(tab_id: u32, page_url: String) -> TabRequests {
    ctx()
        .map(|c| c.adblock.tab_requests(tab_id, &page_url))
        .unwrap_or_default()
}

/// Call on every new main-frame navigation of the tab, and when the tab closes.
pub fn reset_tab_stats(tab_id: u32) {
    if let Ok(c) = ctx() {
        c.stats.reset_tab(tab_id);
    }
}

/// Turns blocking on or off for the site of `url_or_host` (registrable domain).
pub fn set_site_enabled(url_or_host: String, enabled: bool) -> Result<(), CtError> {
    let c = ctx()?;
    let site = registrable_domain(&url_or_host)
        .ok_or_else(|| CtError::InvalidInput(format!("no host in {url_or_host}")))?;
    c.profile().sites.set_adblock(&site, enabled)?;
    c.adblock.allow_site(&site, !enabled);
    Ok(())
}

pub fn is_site_enabled(url_or_host: String) -> bool {
    ctx()
        .map(|c| c.adblock.site_enabled(&url_or_host))
        .unwrap_or(true)
}

pub fn stats_summary(days: u32) -> Result<Vec<DailyStat>, CtError> {
    Ok(ctx()?.stats.summary(days.clamp(1, 365))?)
}

/// The data saver held `count` images and videos more on a page: its script says so.
pub fn count_held(count: u32) {
    if let Ok(c) = ctx() {
        c.stats.count_held(count);
    }
}
