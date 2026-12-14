//! Per-host `exceptions` from `url_cosmetic_resources`, kept for the generic selector calls that
//! follow on the same page (docs/04 §3.3).

use std::collections::{HashSet, VecDeque};

use parking_lot::Mutex;

const CAPACITY: usize = 32;

#[derive(Default)]
pub struct CosmeticCache {
    entries: Mutex<VecDeque<(String, HashSet<String>)>>,
}

impl CosmeticCache {
    pub fn remember(&self, host: &str, exceptions: HashSet<String>) {
        let mut e = self.entries.lock();
        e.retain(|(h, _)| h != host);
        e.push_front((host.to_string(), exceptions));
        e.truncate(CAPACITY);
    }

    pub fn exceptions_for(&self, host: &str) -> HashSet<String> {
        self.entries
            .lock()
            .iter()
            .find(|(h, _)| h == host)
            .map(|(_, x)| x.clone())
            .unwrap_or_default()
    }

    pub fn clear(&self) {
        self.entries.lock().clear();
    }
}
