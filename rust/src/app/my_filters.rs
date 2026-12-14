//! My filters (docs/decisions/2026-12-07-setelan-via.md §5.1): the user's own rules in
//! `my-filters.txt`, built into a small second engine that `AdblockService` checks before the
//! lists. Building it takes milliseconds; the lists' engine is not touched.

use std::sync::Arc;

use adblock::lists::{parse_filter, FilterSet, ParseOptions};
use adblock::Engine;
use parking_lot::Mutex;

use super::adblock::AdblockService;
use crate::domain::error::{DomainError, Result};
use crate::domain::model::{InvalidLine, MyFilters, MyFiltersResult};
use crate::domain::ports::FilterStore;

/// Longer texts are refused: the editor is for a person's own rules, not for a list.
pub const MAX_LINES: usize = 10_000;

pub struct MyFiltersService {
    store: Arc<dyn FilterStore>,
    adblock: Arc<AdblockService>,
    /// One change at a time: add and remove read, change and write the text.
    lock: Mutex<()>,
}

impl MyFiltersService {
    pub fn new(store: Arc<dyn FilterStore>, adblock: Arc<AdblockService>) -> Self {
        MyFiltersService {
            store,
            adblock,
            lock: Mutex::new(()),
        }
    }

    /// Builds the engine from the stored text; at startup, with the lists' engine.
    pub fn load(&self) -> Result<MyFiltersResult> {
        let _one = self.lock.lock();
        Ok(self.install(&self.text()?))
    }

    pub fn get(&self) -> Result<MyFilters> {
        let text = self.text()?;
        let rules = parse(&text).0.len() as u32;
        Ok(MyFilters { text, rules })
    }

    /// Stores `text` as typed; lines that are not rules stay in it and are reported.
    pub fn set(&self, text: &str) -> Result<MyFiltersResult> {
        let _one = self.lock.lock();
        self.save(text)
    }

    /// Appends `rule` unless the text already has that line.
    pub fn add(&self, rule: &str) -> Result<MyFiltersResult> {
        let rule = one_line(rule)?;
        let _one = self.lock.lock();
        let text = self.text()?;
        if text.lines().any(|l| l.trim() == rule) {
            return Ok(report(&text));
        }
        let mut next = text.trim_end_matches(['\n', '\r']).to_string();
        if !next.is_empty() {
            next.push('\n');
        }
        next.push_str(rule);
        self.save(&next)
    }

    /// Takes out every line that is `rule` and nothing else (Undo after a block).
    pub fn remove(&self, rule: &str) -> Result<MyFiltersResult> {
        let rule = one_line(rule)?;
        let _one = self.lock.lock();
        let text = self.text()?;
        if !text.lines().any(|l| l.trim() == rule) {
            return Ok(report(&text));
        }
        let next = text
            .lines()
            .filter(|l| l.trim() != rule)
            .collect::<Vec<_>>()
            .join("\n");
        self.save(&next)
    }

    fn text(&self) -> Result<String> {
        Ok(self.store.read_my_filters()?.unwrap_or_default())
    }

    fn save(&self, text: &str) -> Result<MyFiltersResult> {
        if text.lines().count() > MAX_LINES {
            return Err(DomainError::InvalidInput(format!(
                "my filters: more than {MAX_LINES} lines"
            )));
        }
        self.store.write_my_filters(text)?;
        Ok(self.install(text))
    }

    fn install(&self, text: &str) -> MyFiltersResult {
        let (rules, invalid) = parse(text);
        let engine = (!rules.is_empty()).then(|| {
            let mut set = FilterSet::new(false);
            set.add_filter_list(rules.join("\n"), ParseOptions::default());
            Engine::new_with_filter_set(set)
        });
        self.adblock.install_user(engine);
        MyFiltersResult {
            rules: rules.len() as u32,
            invalid,
        }
    }
}

fn one_line(rule: &str) -> Result<&str> {
    let rule = rule.trim();
    if rule.is_empty() || rule.contains(['\n', '\r']) {
        return Err(DomainError::InvalidInput("rule: one line".into()));
    }
    Ok(rule)
}

fn report(text: &str) -> MyFiltersResult {
    let (rules, invalid) = parse(text);
    MyFiltersResult {
        rules: rules.len() as u32,
        invalid,
    }
}

/// The lines of `text` that are rules, and those that are neither rules nor comments (numbered
/// from 1). Empty lines, `!` comments, `# ` comments and `[Adblock Plus]` headers are neither.
pub fn parse(text: &str) -> (Vec<&str>, Vec<InvalidLine>) {
    let mut rules = Vec::new();
    let mut invalid = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let t = line.trim();
        if t.is_empty() || t.starts_with('!') || t.starts_with('[') || t.starts_with("# ") {
            continue;
        }
        match parse_filter(t, false, ParseOptions::default()) {
            Ok(_) => rules.push(t),
            Err(_) => invalid.push(InvalidLine {
                line: i as u32 + 1,
                text: t.to_string(),
            }),
        }
    }
    (rules, invalid)
}
