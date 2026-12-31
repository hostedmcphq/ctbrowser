//! Blocked-request counters: per tab in memory, per day flushed to SQLite every 5 s (docs/04 §9).

use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::Arc;

use parking_lot::Mutex;

use crate::domain::error::Result;
use crate::domain::model::{DailyStat, TabStats};
use crate::domain::ports::StatsRepo;
use crate::domain::time::{day_key, now_ms};
use crate::infra::adblock::kind::ResourceKind;

/// Hosts a tab keeps for its privacy report; later hosts only count in `overflow`.
pub const MAX_HOSTS: usize = 500;

/// Requests to one host from the page of a tab.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HostCount {
    pub allowed: u32,
    pub blocked: u32,
    pub tracker_like: u32,
}

/// A tab's counters and, for the privacy report, its requests per host. Memory only.
#[derive(Default)]
struct TabLog {
    stats: TabStats,
    hosts: HashMap<Box<str>, HostCount>,
    overflow: u32,
}

pub struct StatsService {
    repo: Arc<dyn StatsRepo>,
    utc_offset_minutes: i32,
    tabs: Mutex<HashMap<u32, TabLog>>,
    blocked: AtomicU32,
    trackers: AtomicU32,
    bytes: AtomicU64,
    held: AtomicU32,
}

impl StatsService {
    pub fn new(repo: Arc<dyn StatsRepo>, utc_offset_minutes: i32) -> Self {
        StatsService {
            repo,
            utc_offset_minutes,
            tabs: Mutex::default(),
            blocked: AtomicU32::new(0),
            trackers: AtomicU32::new(0),
            bytes: AtomicU64::new(0),
            held: AtomicU32::new(0),
        }
    }

    pub fn blocked(&self, tab_id: u32, kind: ResourceKind) {
        self.request(tab_id, "", Some(kind));
    }

    /// One request of the page of `tab_id` to `host` (empty: not logged), `blocked` with its kind
    /// when a rule blocked it. One lock; a host seen before allocates nothing (HOT PATH, ADR-16).
    pub fn request(&self, tab_id: u32, host: &str, blocked: Option<ResourceKind>) {
        let tracker = blocked.is_some_and(|k| k.is_tracker_like());
        {
            let mut tabs = self.tabs.lock();
            let t = tabs.entry(tab_id).or_default();
            if blocked.is_some() {
                t.stats.blocked += 1;
                t.stats.trackers += tracker as u32;
            }
            if !host.is_empty() {
                let known = t.hosts.contains_key(host);
                if !known && t.hosts.len() >= MAX_HOSTS {
                    t.overflow += 1;
                } else {
                    let c = match t.hosts.get_mut(host) {
                        Some(c) => c,
                        None => t.hosts.entry(host.into()).or_default(),
                    };
                    if blocked.is_some() {
                        c.blocked += 1;
                        c.tracker_like += tracker as u32;
                    } else {
                        c.allowed += 1;
                    }
                }
            }
        }
        if let Some(kind) = blocked {
            self.blocked.fetch_add(1, Ordering::Relaxed);
            self.trackers.fetch_add(tracker as u32, Ordering::Relaxed);
            self.bytes
                .fetch_add(kind.estimated_bytes(), Ordering::Relaxed);
        }
    }

    /// `n` images and videos more that the data saver held back on a page, by the page's own count.
    pub fn count_held(&self, n: u32) {
        self.held.fetch_add(n.min(1000), Ordering::Relaxed);
    }

    pub fn tab(&self, tab_id: u32) -> TabStats {
        self.tabs
            .lock()
            .get(&tab_id)
            .map(|t| t.stats)
            .unwrap_or_default()
    }

    /// The hosts the page of `tab_id` asked for, and the requests past the kept hosts.
    pub fn hosts(&self, tab_id: u32) -> (Vec<(String, HostCount)>, u32) {
        self.tabs
            .lock()
            .get(&tab_id)
            .map(|t| {
                (
                    t.hosts.iter().map(|(h, c)| (h.to_string(), *c)).collect(),
                    t.overflow,
                )
            })
            .unwrap_or_default()
    }

    pub fn reset_tab(&self, tab_id: u32) {
        self.tabs.lock().remove(&tab_id);
    }

    /// Moves the in-memory daily counters to `stats_daily`.
    pub fn flush(&self) -> Result<()> {
        let blocked = self.blocked.swap(0, Ordering::Relaxed);
        let trackers = self.trackers.swap(0, Ordering::Relaxed);
        let bytes = self.bytes.swap(0, Ordering::Relaxed);
        let held = self.held.swap(0, Ordering::Relaxed);
        if blocked == 0 && held == 0 {
            return Ok(());
        }
        self.repo
            .add(&DailyStat {
                day: day_key(now_ms(), self.utc_offset_minutes),
                requests_blocked: blocked,
                trackers_blocked: trackers,
                bytes_saved_est: bytes,
                held,
            })
            .inspect_err(|_| {
                // Keep the counts for the next attempt.
                self.blocked.fetch_add(blocked, Ordering::Relaxed);
                self.trackers.fetch_add(trackers, Ordering::Relaxed);
                self.bytes.fetch_add(bytes, Ordering::Relaxed);
                self.held.fetch_add(held, Ordering::Relaxed);
            })
    }

    pub fn summary(&self, days: u32) -> Result<Vec<DailyStat>> {
        self.flush()?;
        let from = day_key(
            now_ms() - (days.saturating_sub(1) as i64) * 86_400_000,
            self.utc_offset_minutes,
        );
        self.repo.since(from)
    }
}
