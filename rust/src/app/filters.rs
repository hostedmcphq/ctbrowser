//! Filter lists: catalog, update plan, validation, `!#include` assembly, engine build and load
//! (docs/04 §4, docs/09 §3.2, ADR-15). Dart only transports bytes (ADR-07).

use std::sync::Arc;

use adblock::lists::{FilterSet, ParseOptions};
use adblock::Engine;
use parking_lot::Mutex;
use serde::Deserialize;
use sha2::{Digest, Sha256};

use super::adblock::AdblockService;
use crate::domain::error::{DomainError, Result};
#[cfg(any(target_os = "ios", target_os = "macos", target_os = "linux"))]
use crate::domain::model::ContentRulesInfo;
use crate::domain::model::{ApplyOutcome, EngineStatus, FetchPlan, FilterListInfo, FilterPreset};
use crate::domain::ports::{EngineMeta, FilterRepo, FilterRow, FilterStore, ListUpdate};
use crate::domain::time::now_ms;
use crate::infra::adblock::popup::popup_hosts;
use crate::infra::adblock::resources::{is_trusted_list, TRUSTED};
use crate::infra::adblock::ADBLOCK_VERSION;

const CATALOG_JSON: &str = include_str!("../../assets/catalog.json");
const STARTER_LIST: &str = include_str!("../../assets/starter.txt");
const EXCEPTIONS_LIST: &str = include_str!("../../assets/exceptions.txt");

const MAX_LIST_BYTES: usize = 15 * 1024 * 1024;
const DEFAULT_EXPIRES_HOURS: u32 = 96;

#[derive(Debug, Deserialize)]
pub struct CatalogEntry {
    pub id: String,
    pub title: String,
    pub group: String,
    pub presets: Vec<String>,
    pub url: String,
    pub lang: Option<String>,
}

pub fn catalog() -> Vec<CatalogEntry> {
    serde_json::from_str(CATALOG_JSON).expect("rust/assets/catalog.json is valid")
}

#[derive(serde::Serialize, Deserialize)]
struct PendingMeta {
    etag: Option<String>,
    last_modified: Option<String>,
    includes: Vec<(String, String)>, // (include path, absolute URL)
}

pub struct FilterService {
    repo: Arc<dyn FilterRepo>,
    store: Arc<dyn FilterStore>,
    adblock: Arc<AdblockService>,
    build_lock: Mutex<()>,
}

impl FilterService {
    pub fn new(
        repo: Arc<dyn FilterRepo>,
        store: Arc<dyn FilterStore>,
        adblock: Arc<AdblockService>,
    ) -> Self {
        FilterService {
            repo,
            store,
            adblock,
            build_lock: Mutex::new(()),
        }
    }

    /// Adds catalog lists that are new to this install and refreshes the metadata of known
    /// ones. New lists are enabled by `preset` or, for regional lists, by `locale`. Returns true
    /// when the table was empty (first run).
    pub fn sync_catalog(&self, preset: FilterPreset, locale: &str, country: &str) -> Result<bool> {
        let first_run = self.repo.all()?.is_empty();
        let mut langs = vec![locale
            .split(['-', '_'])
            .next()
            .unwrap_or("")
            .to_ascii_lowercase()];
        if let Some(l) = country_language(country) {
            langs.push(l.to_string());
        }
        for e in catalog() {
            let regional_match = e.group == "regional"
                && e.lang
                    .as_deref()
                    .is_some_and(|l| l.split_whitespace().any(|c| langs.iter().any(|x| x == c)));
            let row = FilterRow {
                enabled: e.presets.iter().any(|p| p == preset.key()) || regional_match,
                builtin: true,
                presets: e.presets.join(","),
                id: e.id,
                group: e.group,
                lang: e.lang,
                title: e.title,
                url: e.url,
                expires_hours: DEFAULT_EXPIRES_HOURS,
                ..FilterRow::default()
            };
            self.repo.upsert_catalog(&row)?;
        }
        Ok(first_run)
    }

    pub fn list(&self) -> Result<Vec<FilterListInfo>> {
        Ok(self.repo.all()?.into_iter().map(info).collect())
    }

    /// Enables the lists of `preset`; regional, security and custom lists keep their state.
    pub fn set_preset(&self, preset: FilterPreset) -> Result<()> {
        for row in self.repo.all()? {
            if !row.builtin || matches!(row.group.as_str(), "regional" | "security") {
                continue;
            }
            let on = row.presets.split(',').any(|p| p == preset.key());
            if on != row.enabled {
                self.repo.set_enabled(&row.id, on)?;
            }
        }
        Ok(())
    }

    pub fn set_enabled(&self, id: &str, enabled: bool) -> Result<()> {
        if self.repo.get(id)?.is_none() {
            return Err(DomainError::InvalidInput(format!("unknown list {id}")));
        }
        self.repo.set_enabled(id, enabled)
    }

    pub fn add_custom(&self, url: &str) -> Result<FilterListInfo> {
        let parsed = url::Url::parse(url).map_err(|e| DomainError::InvalidInput(e.to_string()))?;
        if parsed.scheme() != "https" {
            return Err(DomainError::InvalidInput(
                "filter lists must use https".into(),
            ));
        }
        let digest = hex(&Sha256::digest(url.as_bytes()));
        let row = FilterRow {
            id: format!("custom-{}", &digest[..8]),
            group: "custom".into(),
            title: parsed.host_str().unwrap_or(url).to_string(),
            url: url.to_string(),
            enabled: true,
            builtin: false,
            expires_hours: DEFAULT_EXPIRES_HOURS,
            ..FilterRow::default()
        };
        self.repo.upsert_catalog(&row)?;
        Ok(info(self.repo.get(&row.id)?.unwrap_or(row)))
    }

    /// Enabled lists that are due (docs/04 §4.2), with conditional request headers. `hold` (the
    /// data saver) leaves only those never fetched: without them nothing would be blocked.
    pub fn plan_update(&self, force: bool, hold: bool) -> Result<Vec<FetchPlan>> {
        let now = now_ms();
        Ok(self
            .repo
            .all()?
            .into_iter()
            .filter(|l| l.enabled)
            .filter(|l| force || l.backoff_until.is_none_or(|t| now >= t))
            .filter(|l| force || !hold || l.last_checked_at.is_none())
            .filter(|l| {
                force
                    || l.last_checked_at
                        .is_none_or(|t| now - t > l.expires_hours as i64 * 3_600_000)
            })
            .map(|l| FetchPlan {
                id: l.id,
                url: l.url,
                if_none_match: l.etag,
                if_modified_since: l.last_modified,
            })
            .collect())
    }

    pub fn apply(
        &self,
        id: &str,
        status: u16,
        body: &[u8],
        etag: Option<&str>,
        last_modified: Option<&str>,
    ) -> Result<ApplyOutcome> {
        let row = self
            .repo
            .get(id)?
            .ok_or_else(|| DomainError::InvalidInput(format!("unknown list {id}")))?;
        let now = now_ms();
        match status {
            304 => {
                self.repo.record_not_modified(id, now)?;
                return Ok(ApplyOutcome::NotModified);
            }
            200 => {}
            other => {
                let reason = format!("HTTP {other}");
                self.repo.record_failure(id, &reason, now)?;
                return Ok(ApplyOutcome::Rejected { reason });
            }
        }
        if body.len() > MAX_LIST_BYTES {
            return self.reject(id, "list larger than 15 MB", now);
        }
        let text = String::from_utf8_lossy(body);
        let includes = match include_targets(&text, &row.url) {
            Ok(i) => i,
            Err(reason) => return self.reject(id, &reason, now),
        };
        if includes.is_empty() {
            return self.finish(&row, &text, etag, last_modified, now);
        }
        self.store.clear_parts(id)?;
        self.store.write_part(id, "_root", text.as_bytes())?;
        let meta = PendingMeta {
            etag: etag.map(str::to_string),
            last_modified: last_modified.map(str::to_string),
            includes: includes.clone(),
        };
        self.store
            .write_part(id, "_meta", &serde_json::to_vec(&meta)?)?;
        Ok(ApplyOutcome::NeedsIncludes {
            urls: includes.into_iter().map(|(_, u)| u).collect(),
        })
    }

    /// Stores one `!#include` sub-file; assembles and validates the list once all are in.
    pub fn apply_include(&self, id: &str, url: &str, body: &[u8]) -> Result<ApplyOutcome> {
        let row = self
            .repo
            .get(id)?
            .ok_or_else(|| DomainError::InvalidInput(format!("unknown list {id}")))?;
        let meta: PendingMeta = match self.store.read_part(id, "_meta")? {
            Some(b) => serde_json::from_slice(&b)?,
            None => {
                return Err(DomainError::InvalidInput(format!(
                    "no pending includes for {id}"
                )))
            }
        };
        let Some((path, _)) = meta.includes.iter().find(|(_, u)| u == url) else {
            return Err(DomainError::InvalidInput(format!(
                "{url} is not an include of {id}"
            )));
        };
        let now = now_ms();
        if body.len() > MAX_LIST_BYTES {
            return self.reject(id, "include larger than 15 MB", now);
        }
        self.store.write_part(id, path, body)?;

        let mut missing = Vec::new();
        for (p, u) in &meta.includes {
            if self.store.read_part(id, p)?.is_none() {
                missing.push(u.clone());
            }
        }
        if !missing.is_empty() {
            return Ok(ApplyOutcome::NeedsIncludes { urls: missing });
        }
        let root = self.store.read_part(id, "_root")?.unwrap_or_default();
        let mut assembled = String::with_capacity(root.len() * 8);
        for line in String::from_utf8_lossy(&root).lines() {
            match line.trim().strip_prefix("!#include ") {
                Some(p) => {
                    let part = self.store.read_part(id, p.trim())?.unwrap_or_default();
                    assembled.push_str(&String::from_utf8_lossy(&part));
                    assembled.push('\n');
                }
                None => {
                    assembled.push_str(line);
                    assembled.push('\n');
                }
            }
        }
        let outcome = self.finish(
            &row,
            &assembled,
            meta.etag.as_deref(),
            meta.last_modified.as_deref(),
            now,
        )?;
        self.store.clear_parts(id)?;
        Ok(outcome)
    }

    fn reject(&self, id: &str, reason: &str, now: i64) -> Result<ApplyOutcome> {
        self.repo.record_failure(id, reason, now)?;
        Ok(ApplyOutcome::Rejected {
            reason: reason.to_string(),
        })
    }

    /// Steps 4–6 of docs/04 §4.3 on the complete text.
    fn finish(
        &self,
        row: &FilterRow,
        text: &str,
        etag: Option<&str>,
        last_modified: Option<&str>,
        now: i64,
    ) -> Result<ApplyOutcome> {
        if !text
            .lines()
            .take(20)
            .any(|l| l.starts_with('!') || l.starts_with("[Adblock"))
        {
            return self.reject(&row.id, "not an Adblock Plus / uBO list", now);
        }
        let rules = count_rules(text);
        if let Some(prev) = row.rule_count {
            if (rules as u64) * 10 < prev as u64 {
                return self.reject(
                    &row.id,
                    &format!("{rules} rules, {prev} before: looks truncated"),
                    now,
                );
            }
        }
        self.store.write_list(&row.id, text)?;
        self.repo.record_update(
            &row.id,
            &ListUpdate {
                etag,
                last_modified,
                sha256: &hex(&Sha256::digest(text.as_bytes())),
                size_bytes: text.len() as i64,
                rule_count: rules,
                expires_hours: expires_hours(text),
                now,
            },
        )?;
        Ok(ApplyOutcome::Updated { rules })
    }

    /// Builds the engine from every enabled list on disk plus `exceptions.txt`, stores it and
    /// installs it (docs/04 §4.4). The old engine keeps serving during the build.
    pub fn rebuild(&self) -> Result<EngineStatus> {
        let Some(_guard) = self.build_lock.try_lock() else {
            return Err(DomainError::Engine("build in progress".into()));
        };
        let mut set = FilterSet::new(false);
        let (mut lists, mut rules) = (0u32, 0u32);
        let mut texts = Vec::new();
        for row in self.repo.all()?.into_iter().filter(|r| r.enabled) {
            if let Some(text) = self.store.read_list(&row.id)? {
                let opts = parse_options(&row.id);
                // Only the lines `popup_hosts` reads, so the lists are not held twice.
                texts.push(
                    text.lines()
                        .filter(|l| l.contains("popup"))
                        .collect::<Vec<_>>()
                        .join("\n"),
                );
                set.add_filter_list(text, opts);
                lists += 1;
                rules += row.rule_count.unwrap_or(0);
            }
        }
        if lists == 0 {
            return Err(DomainError::Engine("no list downloaded yet".into()));
        }
        set.add_filter_list(EXCEPTIONS_LIST.to_string(), ParseOptions::default());
        let popups = popup_hosts(texts.iter().map(String::as_str));
        drop(texts);
        let engine = Engine::new_with_filter_set(set);
        let bytes = engine.serialize();
        let built_at = now_ms();
        self.store.write_engine(
            &bytes,
            &EngineMeta {
                crate_version: ADBLOCK_VERSION.into(),
                lists,
                rules,
                sha256: hex(&Sha256::digest(&bytes)),
                built_at,
                popup_hosts: Some(popups.clone()),
            },
        )?;
        let status = EngineStatus::Ready {
            rules,
            lists,
            built_at_ms: built_at,
        };
        self.adblock.set_popup_hosts(popups);
        self.adblock.install(engine, status.clone());
        Ok(status)
    }

    /// Startup load (docs/04 §3.4): `engine.dat`, else rebuild from stored lists, else starter.
    pub fn load_engine(&self) -> Result<EngineStatus> {
        self.adblock.set_status(EngineStatus::Loading);
        if let Some((bytes, meta)) = self.store.read_engine()? {
            let current = meta.crate_version == ADBLOCK_VERSION && meta.popup_hosts.is_some();
            if current && meta.sha256 == hex(&Sha256::digest(&bytes)) {
                let mut engine = Engine::default();
                match engine.deserialize(&bytes) {
                    Ok(()) => {
                        self.adblock
                            .set_popup_hosts(meta.popup_hosts.clone().unwrap_or_default());
                        let status = EngineStatus::Ready {
                            rules: meta.rules,
                            lists: meta.lists,
                            built_at_ms: meta.built_at,
                        };
                        self.adblock.install(engine, status.clone());
                        return Ok(status);
                    }
                    Err(e) => log::warn!("engine.dat rejected: {e:?}"),
                }
            }
        }
        if self.store.has_any_list()? {
            if let Ok(status) = self.rebuild() {
                return Ok(status);
            }
        }
        let status = EngineStatus::Starter {
            rules: count_rules(STARTER_LIST),
        };
        self.adblock.set_popup_hosts(popup_hosts([STARTER_LIST]));
        self.adblock.install(build(STARTER_LIST), status.clone());
        Ok(status)
    }

    pub fn engine_cached(&self) -> Result<bool> {
        Ok(self
            .store
            .read_engine()?
            .is_some_and(|(_, m)| m.crate_version == ADBLOCK_VERSION && m.popup_hosts.is_some()))
    }
}

/// Trusted lists may run privileged scriptlets (docs/09 §3.6).
fn parse_options(id: &str) -> ParseOptions {
    ParseOptions {
        permissions: if is_trusted_list(id) {
            TRUSTED
        } else {
            Default::default()
        },
        ..ParseOptions::default()
    }
}

#[cfg(any(target_os = "ios", target_os = "macos", target_os = "linux"))]
impl FilterService {
    /// WebKit content-blocking rules for the enabled lists, written to `dir` (docs/09 §3.8).
    /// A matching `key` in `dir` gives the cached answer even when the app already deleted the
    /// JSON files after compiling them; `force` writes them again (WebKit lost its lists).
    pub fn content_rules(&self, dir: &std::path::Path, force: bool) -> Result<ContentRulesInfo> {
        self.content_rules_with_max(dir, crate::infra::adblock::content_rules::MAX_RULES, force)
    }

    /// [`Self::content_rules`] with `max` rules per list; tests use a small `max`.
    #[doc(hidden)]
    pub fn content_rules_with_max(
        &self,
        dir: &std::path::Path,
        max: usize,
        force: bool,
    ) -> Result<ContentRulesInfo> {
        use crate::infra::adblock::content_rules::{
            read_meta, split, write_lists, write_meta, write_user,
        };
        use adblock::lists::{parse_filters, RuleTypes};

        // One writer at a time: a second call would delete the files the first is writing.
        static WRITING: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _writing = WRITING
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let started = std::time::Instant::now();
        let elapsed = || started.elapsed().as_millis().min(u32::MAX as u128) as u32;
        // Same sources as the engine: enabled lists and exceptions.txt, or the starter list.
        let mut lists = Vec::new();
        for row in self.repo.all()?.into_iter().filter(|r| r.enabled) {
            if let Some(text) = self.store.read_list(&row.id)? {
                lists.push((row.id, text));
            }
        }
        if lists.is_empty() {
            lists.push(("starter".to_string(), STARTER_LIST.to_string()));
        } else {
            lists.push(("exceptions".to_string(), EXCEPTIONS_LIST.to_string()));
        }
        // My filters (docs/decisions/2026-12-07-setelan-via.md §5.1): their own list, and
        // their `@@` in every list of the lists, where WebKit applies an exception.
        let user_text = self.store.read_my_filters()?.unwrap_or_default();
        let (user_rules, _) = super::my_filters::parse(&user_text);
        let user_exceptions: Vec<&str> = user_rules
            .iter()
            .copied()
            .filter(|l| l.starts_with("@@"))
            .collect();
        let user = user_list(&user_rules)?;
        let user_key = if user.is_empty() {
            String::new()
        } else {
            hex(&Sha256::digest(
                format!("{ADBLOCK_VERSION}\n{}", user_rules.join("\n")).as_bytes(),
            ))
        };

        let mut hash = Sha256::new();
        hash.update(format!("{ADBLOCK_VERSION}\n{max}\n"));
        for (id, text) in &lists {
            hash.update(id.as_bytes());
            hash.update(b"\n");
            hash.update(text.as_bytes());
        }
        if !user_exceptions.is_empty() {
            hash.update(b"my-filters\n");
            hash.update(user_exceptions.join("\n").as_bytes());
        }
        let key = hex(&hash.finalize());
        if let Some(meta) = read_meta(dir).filter(|m| !force && m.key == key) {
            let info = ContentRulesInfo {
                cached: true,
                ms: elapsed(),
                user_file: write_user(dir, &user)?,
                user_key,
                ..meta
            };
            write_meta(dir, &info)?;
            return Ok(info);
        }

        let mut set = FilterSet::new(true);
        let mut network_filters = 0usize;
        for (id, text) in lists {
            let opts = ParseOptions {
                rule_types: RuleTypes::NetworkOnly,
                ..parse_options(&id)
            };
            network_filters += parse_filters(text.lines(), false, opts).0.len();
            set.add_filter_list(text, opts);
        }
        let (mut rules, converted) = set
            .into_content_blocking()
            .map_err(|()| DomainError::Engine("content blocking needs a debug FilterSet".into()))?;
        if !user_exceptions.is_empty() {
            let mut own = FilterSet::new(true);
            own.add_filter_list(user_exceptions.join("\n"), ParseOptions::default());
            if let Ok((exceptions, _)) = own.into_content_blocking() {
                rules.extend(exceptions);
            }
        }
        let chunks = split(rules, max);
        let files = write_lists(dir, &chunks)?;
        let info = ContentRulesInfo {
            key,
            files,
            network_filters: network_filters as u32,
            converted_filters: converted.len() as u32,
            rules: chunks.iter().map(Vec::len).sum::<usize>() as u32,
            cached: false,
            ms: elapsed(),
            user_file: write_user(dir, &user)?,
            user_key,
        };
        write_meta(dir, &info)?;
        Ok(info)
    }
}

/// My filters as WebKit rules: blocks, their own exceptions and element rules.
#[cfg(any(target_os = "ios", target_os = "macos", target_os = "linux"))]
fn user_list(rules: &[&str]) -> Result<Vec<adblock::content_blocking::CbRule>> {
    if rules.is_empty() {
        return Ok(Vec::new());
    }
    let mut set = FilterSet::new(true);
    set.add_filter_list(rules.join("\n"), ParseOptions::default());
    Ok(set
        .into_content_blocking()
        .map_err(|()| DomainError::Engine("content blocking needs a debug FilterSet".into()))?
        .0)
}

/// Main language of a country's sites, for regional lists (docs/09 §3.2). Countries whose web
/// is mostly in a language the global lists already cover are left out.
fn country_language(country: &str) -> Option<&'static str> {
    Some(match country.to_ascii_lowercase().as_str() {
        "id" => "id",
        "my" | "bn" => "ms",
        "de" | "at" | "ch" | "li" => "de",
        "fr" | "be" | "lu" | "mc" | "sn" | "ci" => "fr",
        "es" | "mx" | "ar" | "co" | "cl" | "pe" | "ve" | "ec" | "uy" => "es",
        "br" | "pt" | "ao" | "mz" => "pt",
        "ru" | "by" | "kz" | "kg" => "ru",
        "ua" => "uk",
        "jp" => "ja",
        "kr" => "ko",
        "cn" | "tw" | "hk" | "mo" => "zh",
        "vn" => "vi",
        "th" => "th",
        "tr" => "tr",
        "it" | "sm" => "it",
        "nl" => "nl",
        "pl" => "pl",
        "cz" => "cs",
        "sk" => "sk",
        "hu" => "hu",
        "ro" | "md" => "ro",
        "gr" | "cy" => "el",
        "il" => "he",
        "ir" | "af" => "fa",
        "in" | "np" => "hi",
        "bd" => "bn",
        "bg" => "bg",
        "ee" => "et",
        "lv" => "lv",
        "lt" => "lt",
        "fi" => "fi",
        "se" => "sv",
        "no" => "nb",
        "dk" => "da",
        "is" => "is",
        "hr" | "ba" | "rs" | "me" => "hr",
        "si" => "sl",
        "al" | "xk" => "sq",
        "mk" => "mk",
        "sa" | "ae" | "eg" | "ma" | "dz" | "iq" | "jo" | "kw" | "qa" | "om" | "bh" | "lb"
        | "tn" | "ly" => "ar",
        _ => return None,
    })
}

fn build(text: &str) -> Engine {
    // Requests against the engine need the domain resolver (docs/09 §8.4).
    crate::infra::adblock::domains::install();
    let mut set = FilterSet::new(false);
    set.add_filter_list(text.to_string(), ParseOptions::default());
    Engine::new_with_filter_set(set)
}

fn info(r: FilterRow) -> FilterListInfo {
    FilterListInfo {
        id: r.id,
        title: r.title,
        url: r.url,
        group: r.group,
        enabled: r.enabled,
        builtin: r.builtin,
        rule_count: r.rule_count,
        last_updated_at: r.last_updated_at,
        last_error: r.last_error,
    }
}

/// `!#include` targets resolved against the list URL. Only relative paths on the same origin,
/// one level deep, as uBO does.
fn include_targets(
    text: &str,
    list_url: &str,
) -> std::result::Result<Vec<(String, String)>, String> {
    let base = url::Url::parse(list_url).map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for line in text.lines() {
        let Some(path) = line.trim().strip_prefix("!#include ") else {
            continue;
        };
        let path = path.trim();
        if path.is_empty() || path.contains("..") || path.contains("://") || path.starts_with('/') {
            return Err(format!("unsafe include {path}"));
        }
        let target = base.join(path).map_err(|e| e.to_string())?;
        if target.origin() != base.origin() {
            return Err(format!("include {path} leaves the origin"));
        }
        out.push((path.to_string(), target.to_string()));
    }
    Ok(out)
}

fn count_rules(text: &str) -> u32 {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('!') && !l.starts_with('['))
        .count() as u32
}

/// `! Expires: 4 days` / `12 hours`, clamped to 1–14 days; default 96 h (docs/04 §4.2).
fn expires_hours(text: &str) -> u32 {
    for line in text.lines().take(40) {
        let Some(rest) = line.strip_prefix("! Expires:") else {
            continue;
        };
        let mut words = rest.split_whitespace();
        let Some(n) = words.next().and_then(|n| n.parse::<u32>().ok()) else {
            break;
        };
        let hours = match words.next() {
            Some(u) if u.starts_with("hour") => n,
            _ => n * 24,
        };
        return hours.clamp(24, 14 * 24);
    }
    DEFAULT_EXPIRES_HOURS
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_is_valid() {
        let c = catalog();
        assert!(c
            .iter()
            .any(|e| e.id == "ublock-filters" && e.presets.len() == 2));
        assert!(c.iter().all(|e| e.url.starts_with("https://")));
        assert!(c.iter().filter(|e| e.group == "regional").count() >= 30);
    }

    #[test]
    fn includes_stay_on_origin() {
        let base = "https://ublockorigin.github.io/uAssets/filters/filters.txt";
        let ok = include_targets("! x\n!#include filters-2024.txt\n||a^\n", base).unwrap();
        assert_eq!(
            ok[0].1,
            "https://ublockorigin.github.io/uAssets/filters/filters-2024.txt"
        );
        assert!(include_targets("!#include ../secret.txt", base).is_err());
        assert!(include_targets("!#include https://evil.example/x.txt", base).is_err());
        assert!(include_targets("!#include /root.txt", base).is_err());
    }

    #[test]
    fn countries_map_to_regional_languages() {
        let c = catalog();
        for (country, list) in [
            ("id", "IDN-0"),
            ("de", "DEU-0"),
            ("br", "spa-0"),
            ("jp", "JPN-1"),
            ("vn", "VIE-1"),
        ] {
            let lang = country_language(country).unwrap();
            let covered = c.iter().any(|e| {
                e.id == list
                    || e.lang
                        .as_deref()
                        .is_some_and(|l| l.split_whitespace().any(|x| x == lang))
            });
            assert!(covered, "{country} → {lang} has a regional list");
        }
        assert_eq!(country_language("us"), None);
        assert_eq!(country_language(""), None);
    }

    #[test]
    fn expires_header() {
        assert_eq!(
            expires_hours("! Title: x\n! Expires: 4 days (update frequency)\n"),
            96
        );
        assert_eq!(expires_hours("! Expires: 12 hours\n"), 24);
        assert_eq!(expires_hours("! Expires: 30 days\n"), 336);
        assert_eq!(expires_hours("! Title: none\n"), 96);
    }

    #[test]
    fn starter_list_builds() {
        assert!(count_rules(STARTER_LIST) > 100);
        let engine = build(STARTER_LIST);
        let r = adblock::request::Request::new(
            "https://securepubads.g.doubleclick.net/tag/js/gpt.js",
            "https://www.kompas.com/",
            "script",
            "GET",
        )
        .unwrap();
        assert!(engine.check_network_request(&r).should_block());
    }
}
