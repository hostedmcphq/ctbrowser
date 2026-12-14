use rusqlite::params;

use super::Db;
use crate::domain::error::{DomainError, Result};
use crate::domain::model::{DownloadRecord, DownloadStatus};
use crate::domain::ports::{DownloadRepo, NewDownload};

impl DownloadRepo for Db {
    fn create(&self, d: &NewDownload) -> Result<DownloadRecord> {
        self.write(|c| {
            c.execute(
                "INSERT INTO downloads (system_id, url, file_name, mime_type, status, incognito, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    d.system_id,
                    d.url,
                    d.file_name,
                    d.mime_type,
                    DownloadStatus::Pending.code(),
                    d.incognito,
                    d.now
                ],
            )?;
            Ok(DownloadRecord {
                id: c.last_insert_rowid(),
                system_id: d.system_id,
                url: d.url.to_string(),
                file_name: d.file_name.to_string(),
                mime_type: d.mime_type.map(str::to_string),
                total_bytes: None,
                status: DownloadStatus::Pending,
                local_uri: None,
                created_at: d.now,
                incognito: d.incognito,
            })
        })
    }

    fn update_status(
        &self,
        id: i64,
        status: DownloadStatus,
        total: Option<i64>,
        local_uri: Option<&str>,
        now: i64,
    ) -> Result<()> {
        let finished = matches!(
            status,
            DownloadStatus::Done | DownloadStatus::Failed | DownloadStatus::Cancelled
        );
        let changed = self.write(|c| {
            c.execute(
                "UPDATE downloads SET status = ?2, total_bytes = COALESCE(?3, total_bytes),
                   local_uri = COALESCE(?4, local_uri),
                   finished_at = CASE WHEN ?5 THEN ?6 ELSE finished_at END
                 WHERE id = ?1",
                params![id, status.code(), total, local_uri, finished, now],
            )
        })?;
        if changed == 0 {
            return Err(DomainError::InvalidInput(format!(
                "download {id} not found"
            )));
        }
        Ok(())
    }

    fn list(&self) -> Result<Vec<DownloadRecord>> {
        self.read(|c| {
            let mut st = c.prepare_cached(
                "SELECT id, system_id, url, file_name, mime_type, total_bytes, status, local_uri,
                        created_at, incognito
                 FROM downloads ORDER BY created_at DESC, id DESC",
            )?;
            let rows = st.query_map([], |r| {
                Ok(DownloadRecord {
                    id: r.get(0)?,
                    system_id: r.get(1)?,
                    url: r.get(2)?,
                    file_name: r.get(3)?,
                    mime_type: r.get(4)?,
                    total_bytes: r.get(5)?,
                    status: DownloadStatus::from_code(r.get(6)?),
                    local_uri: r.get(7)?,
                    created_at: r.get(8)?,
                    incognito: r.get(9)?,
                })
            })?;
            rows.collect()
        })
    }

    fn rename(&self, id: i64, file_name: &str) -> Result<()> {
        let changed = self.write(|c| {
            c.execute(
                "UPDATE downloads SET file_name = ?2 WHERE id = ?1",
                params![id, file_name],
            )
        })?;
        if changed == 0 {
            return Err(DomainError::InvalidInput(format!(
                "download {id} not found"
            )));
        }
        Ok(())
    }

    fn delete(&self, id: i64) -> Result<()> {
        self.write(|c| {
            c.execute("DELETE FROM downloads WHERE id = ?1", [id])
                .map(|_| ())
        })
    }
}
