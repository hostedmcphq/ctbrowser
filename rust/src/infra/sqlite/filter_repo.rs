use rusqlite::{params, OptionalExtension};

use super::Db;
use crate::domain::error::Result;
use crate::domain::ports::{FilterRepo, FilterRow, ListUpdate};

const COLUMNS: &str = "id, grp, presets, lang, title, url, enabled, builtin, etag, last_modified,
    rule_count, expires_hours, last_checked_at, last_updated_at, backoff_until, fail_count, last_error";

/// Retry delays after consecutive failures (docs/03 §9.1): 1 h, 4 h, then 24 h.
const BACKOFF_MS: [i64; 3] = [3_600_000, 4 * 3_600_000, 24 * 3_600_000];

impl FilterRepo for Db {
    fn all(&self) -> Result<Vec<FilterRow>> {
        self.read(|c| {
            let mut st = c.prepare_cached(&format!(
                "SELECT {COLUMNS} FROM filter_lists ORDER BY builtin DESC, grp, id"
            ))?;
            let rows = st.query_map([], row)?;
            rows.collect()
        })
    }

    fn get(&self, id: &str) -> Result<Option<FilterRow>> {
        self.read(|c| {
            c.query_row(
                &format!("SELECT {COLUMNS} FROM filter_lists WHERE id = ?1"),
                [id],
                row,
            )
            .optional()
        })
    }

    fn upsert_catalog(&self, r: &FilterRow) -> Result<bool> {
        self.write(|c| {
            let existed: bool = c
                .query_row("SELECT 1 FROM filter_lists WHERE id = ?1", [&r.id], |_| {
                    Ok(())
                })
                .optional()?
                .is_some();
            c.execute(
                "INSERT INTO filter_lists (id, grp, presets, lang, title, url, enabled, builtin)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                 ON CONFLICT(id) DO UPDATE SET grp = excluded.grp, presets = excluded.presets,
                   lang = excluded.lang, title = excluded.title, url = excluded.url",
                params![r.id, r.group, r.presets, r.lang, r.title, r.url, r.enabled, r.builtin],
            )?;
            Ok(!existed)
        })
    }

    fn set_enabled(&self, id: &str, enabled: bool) -> Result<()> {
        self.write(|c| {
            c.execute(
                "UPDATE filter_lists SET enabled = ?2 WHERE id = ?1",
                params![id, enabled],
            )
            .map(|_| ())
        })
    }

    fn record_update(&self, id: &str, u: &ListUpdate) -> Result<()> {
        self.write(|c| {
            c.execute(
                "UPDATE filter_lists SET etag = ?2, last_modified = ?3, sha256 = ?4, size_bytes = ?5,
                   rule_count = ?6, expires_hours = ?7, last_checked_at = ?8, last_updated_at = ?8,
                   backoff_until = NULL, fail_count = 0, last_error = NULL
                 WHERE id = ?1",
                params![id, u.etag, u.last_modified, u.sha256, u.size_bytes, u.rule_count, u.expires_hours, u.now],
            )
            .map(|_| ())
        })
    }

    fn record_not_modified(&self, id: &str, now: i64) -> Result<()> {
        self.write(|c| {
            c.execute(
                "UPDATE filter_lists SET last_checked_at = ?2, backoff_until = NULL, fail_count = 0,
                   last_error = NULL WHERE id = ?1",
                params![id, now],
            )
            .map(|_| ())
        })
    }

    fn record_failure(&self, id: &str, error: &str, now: i64) -> Result<()> {
        let fails = self.get(id)?.map(|r| r.fail_count).unwrap_or(0) as usize;
        let delay = BACKOFF_MS[fails.min(BACKOFF_MS.len() - 1)];
        self.write(|c| {
            c.execute(
                "UPDATE filter_lists SET last_error = ?2, backoff_until = ?3, fail_count = fail_count + 1
                 WHERE id = ?1",
                params![id, error, now + delay],
            )
            .map(|_| ())
        })
    }
}

fn row(r: &rusqlite::Row) -> rusqlite::Result<FilterRow> {
    Ok(FilterRow {
        id: r.get(0)?,
        group: r.get(1)?,
        presets: r.get(2)?,
        lang: r.get(3)?,
        title: r.get(4)?,
        url: r.get(5)?,
        enabled: r.get(6)?,
        builtin: r.get(7)?,
        etag: r.get(8)?,
        last_modified: r.get(9)?,
        rule_count: r.get(10)?,
        expires_hours: r.get(11)?,
        last_checked_at: r.get(12)?,
        last_updated_at: r.get(13)?,
        backoff_until: r.get(14)?,
        fail_count: r.get(15)?,
        last_error: r.get(16)?,
    })
}
