use std::collections::HashSet;

use rusqlite::{params, params_from_iter};

use super::Db;
use crate::domain::error::Result;
use crate::domain::model::HistoryEntry;
use crate::domain::ports::{Candidate, HistoryRepo, VisitInput};

const RETENTION_MS: i64 = 90 * DAY_MS;
const DAY_MS: i64 = 86_400_000;

impl HistoryRepo for Db {
    fn record(&self, visits: &[VisitInput]) -> Result<()> {
        self.write(|c| {
            let tx = c.transaction()?;
            for v in visits {
                let typed = v.typed as i64;
                tx.execute(
                    "INSERT INTO history (url, host, title, visit_count, typed_count, first_visit_at, last_visit_at)
                     VALUES (?1, ?2, ?3, 1, ?4, ?5, ?5)
                     ON CONFLICT(url) DO UPDATE SET
                       visit_count = visit_count + 1,
                       typed_count = typed_count + ?4,
                       last_visit_at = max(last_visit_at, ?5),
                       title = COALESCE(NULLIF(?3, ''), title)",
                    params![v.url, v.host, v.title, typed, v.at],
                )?;
                let id: i64 =
                    tx.query_row("SELECT id FROM history WHERE url = ?1", [&v.url], |r| r.get(0))?;
                tx.execute(
                    "INSERT INTO visits (history_id, visited_at, transition) VALUES (?1, ?2, ?3)",
                    params![id, v.at, v.transition],
                )?;
            }
            tx.commit()
        })
    }

    fn update_title(&self, url: &str, title: &str) -> Result<()> {
        self.write(|c| {
            c.execute(
                "UPDATE history SET title = ?2 WHERE url = ?1 AND title != ?2",
                params![url, title],
            )
            .map(|_| ())
        })
    }

    fn list(
        &self,
        before_ms: Option<i64>,
        limit: u32,
        utc_offset_ms: i64,
    ) -> Result<Vec<HistoryEntry>> {
        let before = before_ms.unwrap_or(i64::MAX);
        let day = |t: i64| (t + utc_offset_ms).div_euclid(DAY_MS);
        self.read(|c| {
            // One row per page and local day, its newest visit (as Chrome lists history). A page
            // whose newer visit that day was on the previous page stays out of this one.
            let mut seen: HashSet<(i64, i64)> = HashSet::new();
            if before != i64::MAX {
                let mut st = c.prepare_cached(
                    "SELECT history_id, visited_at FROM visits WHERE visited_at >= ?1 AND visited_at < ?2",
                )?;
                let rows = st.query_map(params![before, before.saturating_add(DAY_MS)], |r| {
                    Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?))
                })?;
                for r in rows {
                    let (id, at) = r?;
                    if day(at) == day(before) {
                        seen.insert((id, day(at)));
                    }
                }
            }
            // Walks the time index newest first and stops once the page is full.
            let mut st = c.prepare_cached(
                "SELECT h.id, h.url, h.title, v.visited_at FROM visits v
                 JOIN history h ON h.id = v.history_id
                 WHERE v.visited_at < ?1 ORDER BY v.visited_at DESC",
            )?;
            let mut rows = st.query(params![before])?;
            let mut out = Vec::new();
            while out.len() < limit as usize {
                let Some(r) = rows.next()? else { break };
                let e = entry(r)?;
                if seen.insert((e.id, day(e.visited_at))) {
                    out.push(e);
                }
            }
            Ok(out)
        })
    }

    fn search(&self, fts_query: &str, limit: u32) -> Result<Vec<HistoryEntry>> {
        self.read(|c| {
            let mut st = c.prepare_cached(
                "SELECT h.id, h.url, h.title, h.last_visit_at FROM omnibox_fts f
                 JOIN history h ON h.id = f.rowid
                 WHERE omnibox_fts MATCH ?1 AND f.rowid > 0
                 ORDER BY h.last_visit_at DESC LIMIT ?2",
            )?;
            let rows = st.query_map(params![fts_query, limit], entry)?;
            rows.collect()
        })
    }

    fn delete(&self, ids: &[i64]) -> Result<()> {
        if ids.is_empty() {
            return Ok(());
        }
        self.write(|c| {
            let tx = c.transaction()?;
            for chunk in ids.chunks(500) {
                let marks = vec!["?"; chunk.len()].join(",");
                tx.execute(
                    &format!("DELETE FROM history WHERE id IN ({marks})"),
                    params_from_iter(chunk),
                )?;
            }
            tx.commit()
        })
    }

    fn delete_url(&self, url: &str) -> Result<()> {
        self.write(|c| {
            c.execute("DELETE FROM history WHERE url = ?1", [url])?;
            Ok(())
        })
    }

    fn delete_host(&self, host: &str) -> Result<()> {
        self.write(|c| {
            c.execute("DELETE FROM history WHERE host = ?1", [host])?;
            Ok(())
        })
    }

    fn clear(&self, since: i64) -> Result<u32> {
        self.write(|c| {
            let tx = c.transaction()?;
            tx.execute("DELETE FROM visits WHERE visited_at >= ?1", [since])?;
            let removed = tx.execute(
                "DELETE FROM history WHERE id NOT IN (SELECT DISTINCT history_id FROM visits)",
                [],
            )?;
            // Rows that kept older visits get their counters back in line.
            tx.execute(
                "UPDATE history SET
                   last_visit_at = (SELECT max(visited_at) FROM visits WHERE history_id = history.id),
                   visit_count = (SELECT count(*) FROM visits WHERE history_id = history.id)
                 WHERE last_visit_at >= ?1",
                [since],
            )?;
            tx.commit()?;
            Ok(removed as u32)
        })
    }

    fn purge(&self, now: i64, max_rows: u32) -> Result<u32> {
        self.write(|c| {
            let tx = c.transaction()?;
            let cutoff = now - RETENTION_MS;
            tx.execute("DELETE FROM visits WHERE visited_at < ?1", [cutoff])?;
            let mut removed = tx.execute(
                "DELETE FROM history WHERE last_visit_at < ?1
                   AND url NOT IN (SELECT url FROM bookmarks WHERE kind = 0)",
                [cutoff],
            )?;
            removed += tx.execute(
                "DELETE FROM history WHERE id IN (
                   SELECT id FROM history ORDER BY (visit_count + 4 * typed_count) DESC, last_visit_at DESC
                   LIMIT -1 OFFSET ?1)",
                [max_rows],
            )?;
            tx.commit()?;
            Ok(removed as u32)
        })
    }

    fn candidates(&self, fts_query: &str, limit: u32) -> Result<Vec<Candidate>> {
        self.read(|c| {
            let mut st = c.prepare_cached(
                "SELECT COALESCE(h.title, b.title), COALESCE(h.url, b.url),
                        COALESCE(h.visit_count, 0), COALESCE(h.typed_count, 0),
                        COALESCE(h.last_visit_at, b.updated_at),
                        f.rowid < 0 OR EXISTS (SELECT 1 FROM bookmarks x WHERE x.kind = 0 AND x.url = h.url)
                 FROM omnibox_fts f
                 LEFT JOIN history h ON f.rowid > 0 AND h.id = f.rowid
                 LEFT JOIN bookmarks b ON f.rowid < 0 AND b.id = -f.rowid
                 WHERE omnibox_fts MATCH ?1 LIMIT ?2",
            )?;
            let rows = st.query_map(params![fts_query, limit], |r| {
                Ok(Candidate {
                    title: r.get(0)?,
                    url: r.get(1)?,
                    visit_count: r.get(2)?,
                    typed_count: r.get(3)?,
                    last_visit_at: r.get(4)?,
                    is_bookmark: r.get(5)?,
                })
            })?;
            rows.collect()
        })
    }

    fn top_sites(&self, since: i64, limit: u32) -> Result<Vec<(String, String, String)>> {
        self.read(|c| {
            let mut st = c.prepare_cached(
                "SELECT host, url, title FROM (
                   SELECT host, url, title, visit_count + 4 * typed_count AS score,
                          sum(visit_count + 4 * typed_count) OVER (PARTITION BY host) AS host_score,
                          row_number() OVER (PARTITION BY host ORDER BY visit_count + 4 * typed_count DESC, length(url)) AS rn
                   FROM history WHERE last_visit_at >= ?1)
                 WHERE rn = 1 ORDER BY host_score DESC, host LIMIT ?2",
            )?;
            let rows = st.query_map(params![since, limit], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
            rows.collect()
        })
    }

    fn host_prefix(&self, prefix: &str, limit: u32) -> Result<Vec<(String, String)>> {
        let prefix = prefix.to_ascii_lowercase();
        self.read(|c| {
            let mut st = c.prepare_cached(
                "SELECT host, url FROM history
                 WHERE host >= ?1 AND host < ?1 || x'FF'
                 ORDER BY typed_count DESC, visit_count DESC, length(url) ASC LIMIT ?2",
            )?;
            let rows = st.query_map(params![prefix, limit], |r| Ok((r.get(0)?, r.get(1)?)))?;
            rows.collect()
        })
    }
}

fn entry(r: &rusqlite::Row) -> rusqlite::Result<HistoryEntry> {
    Ok(HistoryEntry {
        id: r.get(0)?,
        url: r.get(1)?,
        title: r.get(2)?,
        visited_at: r.get(3)?,
    })
}
