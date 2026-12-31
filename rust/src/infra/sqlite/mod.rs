//! SQLite storage (docs/02). One write connection and one read connection on the same WAL file.

mod bookmark_repo;
mod download_repo;
mod filter_repo;
mod history_repo;
mod profile_repo;
mod script_repo;
mod settings_repo;
mod site_repo;
mod stats_repo;

use std::path::Path;

use parking_lot::Mutex;
use rusqlite::Connection;

use crate::domain::error::{DomainError, Result};

const MIGRATIONS: &[(u32, &str)] = &[
    (1, include_str!("migrations/0001_init.sql")),
    (2, include_str!("migrations/0002_site_settings.sql")),
    (3, include_str!("migrations/0003_tabs_reading_list.sql")),
    (4, include_str!("migrations/0004_protected_media.sql")),
    (5, include_str!("migrations/0005_site_ua_images.sql")),
    (6, include_str!("migrations/0006_tab_windows.sql")),
    (7, include_str!("migrations/0007_user_scripts.sql")),
    (8, include_str!("migrations/0008_profiles.sql")),
    (9, include_str!("migrations/0009_held.sql")),
];

pub const SCHEMA_VERSION: u32 = 9;

impl From<rusqlite::Error> for DomainError {
    fn from(e: rusqlite::Error) -> Self {
        DomainError::Storage(e.to_string())
    }
}

pub struct Db {
    write: Mutex<Connection>,
    read: Mutex<Connection>,
}

impl Db {
    /// Opens (creating if needed) the database and runs pending migrations.
    pub fn open(path: &Path) -> Result<Db> {
        let mut write = Connection::open(path)?;
        configure(&write)?;
        migrate(&mut write)?;
        let read = Connection::open(path)?;
        configure(&read)?;
        Ok(Db {
            write: Mutex::new(write),
            read: Mutex::new(read),
        })
    }

    pub fn write<T>(&self, f: impl FnOnce(&mut Connection) -> rusqlite::Result<T>) -> Result<T> {
        Ok(f(&mut self.write.lock())?)
    }

    pub fn read<T>(&self, f: impl FnOnce(&Connection) -> rusqlite::Result<T>) -> Result<T> {
        Ok(f(&self.read.lock())?)
    }

    pub fn schema_version(&self) -> Result<u32> {
        self.read(current_version)
    }
}

fn configure(c: &Connection) -> rusqlite::Result<()> {
    c.execute_batch(
        "PRAGMA journal_mode = WAL;
         PRAGMA synchronous = NORMAL;
         PRAGMA foreign_keys = ON;
         PRAGMA temp_store = MEMORY;
         PRAGMA cache_size = -2000;
         PRAGMA mmap_size = 0;
         PRAGMA busy_timeout = 2000;",
    )
}

fn current_version(c: &Connection) -> rusqlite::Result<u32> {
    let has_meta: bool = c.query_row(
        "SELECT count(*) > 0 FROM sqlite_master WHERE type = 'table' AND name = 'schema_meta'",
        [],
        |r| r.get(0),
    )?;
    if !has_meta {
        return Ok(0);
    }
    c.query_row(
        "SELECT CAST(value AS INTEGER) FROM schema_meta WHERE key = 'version'",
        [],
        |r| r.get(0),
    )
    .or(Ok(0))
}

/// docs/02 §11: one transaction per file; a failure rolls that file back and stops.
fn migrate(c: &mut Connection) -> Result<()> {
    let from = current_version(c)?;
    for (version, sql) in MIGRATIONS.iter().filter(|(v, _)| *v > from) {
        let tx = c.transaction()?;
        tx.execute_batch(sql)?;
        tx.execute(
            "INSERT INTO schema_meta (key, value) VALUES ('version', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            [version.to_string()],
        )?;
        tx.commit()?;
    }
    Ok(())
}

/// FTS5 MATCH expression from free text: every word becomes a quoted prefix term.
pub fn fts_query(text: &str) -> Option<String> {
    let terms: Vec<String> = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| !t.is_empty())
        .take(8)
        .map(|t| format!("\"{}\"*", t.to_lowercase()))
        .collect();
    (!terms.is_empty()).then(|| terms.join(" "))
}

#[cfg(test)]
mod tests {
    #[test]
    fn fts_query_quotes_terms() {
        assert_eq!(
            super::fts_query("kompas berita").unwrap(),
            "\"kompas\"* \"berita\"*"
        );
        assert_eq!(
            super::fts_query("a\"b OR c").unwrap(),
            "\"a\"* \"b\"* \"or\"* \"c\"*"
        );
        assert!(super::fts_query("  ...  ").is_none());
    }
}
