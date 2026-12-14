//! WebKit content-blocking rules from the converted filter lists (docs/09 §3.8,
//! docs/decisions/2026-12-04-minggu22-ios-spike.md §4.2).

use adblock::content_blocking::{CbRule, CbType};

/// Rules per WKContentRuleList, not counting the exceptions repeated in each.
pub const MAX_RULES: usize = 50_000;

/// Splits converted rules into lists of at most `max` rules plus every `ignore-previous-rules`
/// rule. WebKit applies `ignore-previous-rules` only within its own list, so each list carries all
/// exceptions after its own rules, in their original order. `css-display-none` rules are dropped:
/// cosmetic filtering stays in the page script. An input without blocking rules gives one list.
pub fn split(rules: Vec<CbRule>, max: usize) -> Vec<Vec<CbRule>> {
    let max = max.max(1);
    let (exceptions, blocking): (Vec<CbRule>, Vec<CbRule>) = rules
        .into_iter()
        .filter(|r| r.action.typ != CbType::CssDisplayNone)
        .partition(|r| r.action.typ == CbType::IgnorePreviousRules);
    if blocking.is_empty() {
        return vec![exceptions];
    }
    blocking
        .chunks(max)
        .map(|c| c.iter().chain(exceptions.iter()).cloned().collect())
        .collect()
}

use std::path::Path;

use crate::domain::error::Result;
use crate::domain::model::ContentRulesInfo;

const META: &str = "meta.json";

/// The answer stored with the files. The app may have deleted the files after compiling them.
pub fn read_meta(dir: &Path) -> Option<ContentRulesInfo> {
    serde_json::from_slice(&std::fs::read(dir.join(META)).ok()?).ok()
}

/// Replaces the `rules-<n>.json` files in `dir` with `lists`; returns their names.
pub fn write_lists(dir: &Path, lists: &[Vec<CbRule>]) -> Result<Vec<String>> {
    std::fs::create_dir_all(dir)?;
    let _ = std::fs::remove_file(dir.join(META));
    for entry in std::fs::read_dir(dir)?.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with("rules-") && name.ends_with(".json") {
            std::fs::remove_file(entry.path())?;
        }
    }
    let mut names = Vec::with_capacity(lists.len());
    for (i, list) in lists.iter().enumerate() {
        let name = format!("rules-{i}.json");
        std::fs::write(dir.join(&name), serde_json::to_vec(list)?)?;
        names.push(name);
    }
    Ok(names)
}

/// The list of My filters, `rules-user.json`, or none when `rules` is empty. `write_lists`
/// removes it with the others, so it is written after them.
pub fn write_user(dir: &Path, rules: &[CbRule]) -> Result<Option<String>> {
    const NAME: &str = "rules-user.json";
    if rules.is_empty() {
        match std::fs::remove_file(dir.join(NAME)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()),
            _ => return Ok(None),
        }
    }
    std::fs::create_dir_all(dir)?;
    std::fs::write(dir.join(NAME), serde_json::to_vec(rules)?)?;
    Ok(Some(NAME.to_string()))
}

/// Written last, so a crash midway leaves no meta and the next call converts again.
pub fn write_meta(dir: &Path, info: &ContentRulesInfo) -> Result<()> {
    std::fs::write(dir.join(META), serde_json::to_vec(info)?)?;
    Ok(())
}
