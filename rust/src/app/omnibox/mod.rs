//! Omnibox: classification, local suggestions, remote suggestion URLs (docs/04 §7).

pub mod classify;
pub mod engines;
pub mod rank;

use std::sync::Arc;

use crate::domain::error::Result;
use crate::domain::model::{InputKind, Suggestion, SuggestionSource};
use crate::domain::ports::HistoryRepo;
use crate::domain::time::now_ms;
use crate::domain::url::display_host;
use crate::infra::sqlite::fts_query;

pub struct OmniboxService {
    history: Arc<dyn HistoryRepo>,
}

impl OmniboxService {
    pub fn new(history: Arc<dyn HistoryRepo>) -> Self {
        OmniboxService { history }
    }

    pub fn classify(&self, text: &str, engine: &str) -> InputKind {
        classify::classify(text, engine)
    }

    /// History and bookmark matches ranked by frecency; the first carries the inline completion
    /// when a typed host starts with the input.
    pub fn local(&self, text: &str, limit: u32) -> Result<Vec<Suggestion>> {
        let text = text.trim();
        let Some(query) = fts_query(text) else {
            return Ok(vec![]);
        };
        let lower = text.to_ascii_lowercase();
        let now = now_ms();
        let mut ranked: Vec<(f64, Suggestion)> = self
            .history
            .candidates(&query, 50)?
            .into_iter()
            .map(|c| {
                let prefix = display_host(&c.url).is_some_and(|h| h.starts_with(&lower));
                let s = rank::score(&c, now, prefix);
                (
                    s,
                    Suggestion {
                        title: c.title,
                        url: c.url,
                        source: if c.is_bookmark {
                            SuggestionSource::Bookmark
                        } else {
                            SuggestionSource::History
                        },
                        inline_completion: None,
                    },
                )
            })
            .collect();
        ranked.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut out: Vec<Suggestion> = ranked
            .into_iter()
            .map(|(_, s)| s)
            .take(limit as usize)
            .collect();

        if !lower.contains(['/', ' ']) {
            if let Some((host, url)) = self.history.host_prefix(&lower, 1)?.into_iter().next() {
                if host.len() > lower.len() {
                    let completion = host[lower.len()..].to_string();
                    match out.iter().position(|s| s.url == url) {
                        Some(i) => {
                            let mut s = out.remove(i);
                            s.inline_completion = Some(completion);
                            out.insert(0, s);
                        }
                        None => out.insert(
                            0,
                            Suggestion {
                                title: host.clone(),
                                url,
                                source: SuggestionSource::History,
                                inline_completion: Some(completion),
                            },
                        ),
                    }
                    out.truncate(limit as usize);
                }
            }
        }
        Ok(out)
    }

    /// URL for remote suggestions, or None when off, too short, or the engine has none.
    pub fn suggest_url(&self, text: &str, engine: &str, enabled: bool) -> Option<String> {
        let text = text.trim();
        if !enabled || text.chars().count() < 2 {
            return None;
        }
        engines::by_id(engine)
            .suggest
            .map(|t| engines::fill(t, text))
    }

    pub fn parse_remote(&self, body: &str) -> Vec<String> {
        engines::parse_suggestions(body)
    }
}
