use rusqlite::params;

use super::Db;
use crate::domain::error::Result;
use crate::domain::ports::ScriptRepo;

impl ScriptRepo for Db {
    fn scripts(&self) -> Result<Vec<(i64, String, bool)>> {
        self.read(|c| {
            let mut st =
                c.prepare_cached("SELECT id, source, enabled FROM user_scripts ORDER BY id")?;
            let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
            rows.collect()
        })
    }

    fn insert_script(&self, source: &str, now_ms: i64) -> Result<i64> {
        self.write(|c| {
            c.execute(
                "INSERT INTO user_scripts (source, enabled, created_ms) VALUES (?1, 1, ?2)",
                params![source, now_ms],
            )?;
            Ok(c.last_insert_rowid())
        })
    }

    fn update_script(&self, id: i64, source: &str) -> Result<bool> {
        self.write(|c| {
            c.execute(
                "UPDATE user_scripts SET source = ?2 WHERE id = ?1",
                params![id, source],
            )
            .map(|n| n > 0)
        })
    }

    fn set_script_enabled(&self, id: i64, enabled: bool) -> Result<bool> {
        self.write(|c| {
            c.execute(
                "UPDATE user_scripts SET enabled = ?2 WHERE id = ?1",
                params![id, enabled],
            )
            .map(|n| n > 0)
        })
    }

    fn delete_script(&self, id: i64) -> Result<()> {
        self.write(|c| {
            c.execute("DELETE FROM user_scripts WHERE id = ?1", [id])
                .map(|_| ())
        })
    }
}
