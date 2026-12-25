//! Visit recording through a batching writer thread, search, clear and purge (docs/04 §5).

use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use crate::domain::error::{DomainError, Result};
use crate::domain::model::{ClearRange, HistoryEntry, Transition};
use crate::domain::ports::{HistoryRepo, VisitInput};
use crate::domain::time::now_ms;
use crate::domain::url::{display_host, normalize};
use crate::infra::sqlite::fts_query;

const FLUSH_EVERY: Duration = Duration::from_secs(1);
const FLUSH_AT: usize = 20;
pub const MAX_ROWS: u32 = 50_000;

enum Msg {
    Visit(VisitInput),
    Flush(Sender<Result<()>>),
}

pub struct HistoryService {
    repo: Arc<dyn HistoryRepo>,
    tx: Sender<Msg>,
    utc_offset_ms: i64,
    /// The writer, which holds the database until it has written the last visits.
    writer: Option<thread::JoinHandle<()>>,
}

impl Drop for HistoryService {
    /// The writer ends with the service, so the database is closed once the profile is left
    /// (Windows cannot delete the folder of an open one).
    fn drop(&mut self) {
        // Its channel closes: the writer writes what is left and stops.
        self.tx = mpsc::channel().0;
        if let Some(writer) = self.writer.take() {
            let _ = writer.join();
        }
    }
}

impl HistoryService {
    pub fn new(repo: Arc<dyn HistoryRepo>, utc_offset_minutes: i32) -> Self {
        let (tx, rx) = mpsc::channel();
        let writer_repo = repo.clone();
        let writer = thread::Builder::new()
            .name("ct-history".into())
            .spawn(move || writer(writer_repo, rx))
            .expect("spawn history writer");
        HistoryService {
            repo,
            tx,
            utc_offset_ms: utc_offset_minutes as i64 * 60_000,
            writer: Some(writer),
        }
    }

    /// Queues a visit. Incognito visits and non-http(s) URLs are dropped here as well as in
    /// Dart (docs/07 §3).
    pub fn record_visit(
        &self,
        url: &str,
        title: &str,
        transition: Transition,
        incognito: bool,
    ) -> Result<()> {
        if incognito {
            return Ok(());
        }
        let Some(url) = normalize(url) else {
            return Ok(());
        };
        let host = display_host(&url).unwrap_or_default();
        let visit = VisitInput {
            url,
            host,
            title: title.to_string(),
            transition: transition.code(),
            typed: transition == Transition::Typed,
            at: now_ms(),
        };
        self.tx
            .send(Msg::Visit(visit))
            .map_err(|_| DomainError::Storage("history writer stopped".into()))
    }

    /// Writes every queued visit now (also before reads, so lists include the latest visits).
    pub fn flush(&self) -> Result<()> {
        let (done_tx, done_rx) = mpsc::channel();
        self.tx
            .send(Msg::Flush(done_tx))
            .map_err(|_| DomainError::Storage("history writer stopped".into()))?;
        done_rx
            .recv()
            .map_err(|_| DomainError::Storage("history writer stopped".into()))?
    }

    pub fn update_title(&self, url: &str, title: &str) -> Result<()> {
        let Some(url) = normalize(url) else {
            return Ok(());
        };
        self.flush()?;
        self.repo.update_title(&url, title)
    }

    pub fn list(&self, before_ms: Option<i64>, limit: u32) -> Result<Vec<HistoryEntry>> {
        self.flush()?;
        self.repo
            .list(before_ms, limit.min(500), self.utc_offset_ms)
    }

    pub fn search(&self, query: &str, limit: u32) -> Result<Vec<HistoryEntry>> {
        self.flush()?;
        match fts_query(query) {
            Some(q) => self.repo.search(&q, limit.min(500)),
            None => Ok(vec![]),
        }
    }

    /// Hosts visited most in the last 90 days.
    pub fn top_sites(&self, limit: u32) -> Result<Vec<crate::domain::model::TopSite>> {
        self.flush()?;
        let since = now_ms() - 90 * 86_400_000;
        Ok(self
            .repo
            .top_sites(since, limit.min(24))?
            .into_iter()
            .map(|(host, url, title)| crate::domain::model::TopSite { host, url, title })
            .collect())
    }

    pub fn delete(&self, ids: &[i64]) -> Result<()> {
        self.flush()?;
        self.repo.delete(ids)
    }

    pub fn delete_url(&self, url: &str) -> Result<()> {
        self.flush()?;
        self.repo.delete_url(url)
    }

    pub fn delete_host(&self, host: &str) -> Result<()> {
        self.flush()?;
        self.repo.delete_host(host)
    }

    pub fn clear(&self, range: ClearRange) -> Result<u32> {
        self.flush()?;
        self.repo.clear(range.since(now_ms()))
    }

    pub fn purge(&self) -> Result<u32> {
        self.flush()?;
        self.repo.purge(now_ms(), MAX_ROWS)
    }
}

fn writer(repo: Arc<dyn HistoryRepo>, rx: Receiver<Msg>) {
    let mut pending: Vec<VisitInput> = Vec::new();
    let mut since = Instant::now();
    loop {
        let wait = FLUSH_EVERY.saturating_sub(since.elapsed());
        match rx.recv_timeout(wait) {
            Ok(Msg::Visit(v)) => {
                if pending.is_empty() {
                    since = Instant::now();
                }
                pending.push(v);
                if pending.len() >= FLUSH_AT {
                    let _ = write(&*repo, &mut pending); // failure already logged
                }
            }
            Ok(Msg::Flush(done)) => {
                let _ = done.send(write(&*repo, &mut pending));
            }
            Err(RecvTimeoutError::Timeout) => {
                let _ = write(&*repo, &mut pending); // failure already logged
                since = Instant::now();
            }
            Err(RecvTimeoutError::Disconnected) => {
                let _ = write(&*repo, &mut pending); // failure already logged
                return;
            }
        }
    }
}

fn write(repo: &dyn HistoryRepo, pending: &mut Vec<VisitInput>) -> Result<()> {
    if pending.is_empty() {
        return Ok(());
    }
    let batch = std::mem::take(pending);
    let result = repo.record(&batch);
    if let Err(e) = &result {
        log::warn!("history batch of {} visits lost: {e}", batch.len());
    }
    result
}
