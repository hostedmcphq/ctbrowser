//! Adapters behind the domain ports: SQLite, files, the adblock crate (docs/01 §3).

pub mod adblock;
pub mod fs;
pub mod panic_log;
pub mod sqlite;
