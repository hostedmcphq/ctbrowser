use rusqlite::{params, OptionalExtension};

use super::Db;
use crate::domain::error::{DomainError, Result};
use crate::domain::model::BookmarkNode;
use crate::domain::ports::BookmarkRepo;

pub const ROOT_ID: i64 = 1;
const GAP: i64 = 1024;

const COLUMNS: &str = "id, parent_id, kind, url, title, position, unread";
const READING_LIST_KEY: &str = "reading_list_folder";

impl BookmarkRepo for Db {
    fn children(&self, parent_id: i64) -> Result<Vec<BookmarkNode>> {
        self.read(|c| {
            let mut st = c.prepare_cached(&format!(
                "SELECT {COLUMNS} FROM bookmarks WHERE parent_id = ?1 ORDER BY position, id"
            ))?;
            let rows = st.query_map([parent_id], node)?;
            rows.collect()
        })
    }

    fn get(&self, id: i64) -> Result<Option<BookmarkNode>> {
        self.read(|c| {
            c.query_row(
                &format!("SELECT {COLUMNS} FROM bookmarks WHERE id = ?1"),
                [id],
                node,
            )
            .optional()
        })
    }

    fn insert(
        &self,
        parent_id: i64,
        url: Option<&str>,
        title: &str,
        now: i64,
    ) -> Result<BookmarkNode> {
        let parent = self.get(parent_id)?;
        if !parent.map(|p| p.is_folder).unwrap_or(false) {
            return Err(DomainError::InvalidInput(format!(
                "folder {parent_id} not found"
            )));
        }
        self.write(|c| {
            let position: i64 = c.query_row(
                "SELECT COALESCE(max(position), 0) + ?2 FROM bookmarks WHERE parent_id = ?1",
                params![parent_id, GAP],
                |r| r.get(0),
            )?;
            c.execute(
                "INSERT INTO bookmarks (parent_id, kind, url, title, position, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
                params![parent_id, url.is_none() as i64, url, title, position, now],
            )?;
            Ok(BookmarkNode {
                id: c.last_insert_rowid(),
                parent_id: Some(parent_id),
                is_folder: url.is_none(),
                url: url.map(str::to_string),
                title: title.to_string(),
                position,
                unread: false,
            })
        })
        .map_err(|e| match e {
            DomainError::Storage(m) if m.contains("UNIQUE") => {
                DomainError::InvalidInput("already bookmarked".into())
            }
            other => other,
        })
    }

    fn update(&self, id: i64, title: &str, url: Option<&str>, now: i64) -> Result<()> {
        let changed = self.write(|c| {
            c.execute(
                "UPDATE bookmarks SET title = ?2, url = CASE WHEN kind = 0 THEN COALESCE(?3, url) END,
                   updated_at = ?4 WHERE id = ?1 AND id != ?5",
                params![id, title, url, now, ROOT_ID],
            )
        })?;
        if changed == 0 {
            return Err(DomainError::InvalidInput(format!(
                "bookmark {id} not found"
            )));
        }
        Ok(())
    }

    fn move_to(&self, id: i64, parent_id: i64, index: u32, now: i64) -> Result<()> {
        if id == ROOT_ID {
            return Err(DomainError::InvalidInput(
                "the root folder cannot move".into(),
            ));
        }
        // A folder cannot move into itself or one of its descendants.
        let mut cursor = Some(parent_id);
        while let Some(at) = cursor {
            if at == id {
                return Err(DomainError::InvalidInput(
                    "cannot move a folder into itself".into(),
                ));
            }
            cursor = self.get(at)?.and_then(|n| n.parent_id);
        }
        if !self.get(parent_id)?.map(|p| p.is_folder).unwrap_or(false) {
            return Err(DomainError::InvalidInput(format!(
                "folder {parent_id} not found"
            )));
        }
        let mut siblings: Vec<i64> = self
            .children(parent_id)?
            .into_iter()
            .map(|n| n.id)
            .filter(|&s| s != id)
            .collect();
        siblings.insert((index as usize).min(siblings.len()), id);
        self.write(|c| {
            let tx = c.transaction()?;
            tx.execute(
                "UPDATE bookmarks SET parent_id = ?2, updated_at = ?3 WHERE id = ?1",
                params![id, parent_id, now],
            )?;
            for (i, sid) in siblings.iter().enumerate() {
                tx.execute(
                    "UPDATE bookmarks SET position = ?2 WHERE id = ?1",
                    params![sid, (i as i64 + 1) * GAP],
                )?;
            }
            tx.commit()
        })
    }

    fn delete(&self, id: i64) -> Result<()> {
        if id == ROOT_ID {
            return Err(DomainError::InvalidInput(
                "the root folder cannot be deleted".into(),
            ));
        }
        self.write(|c| {
            c.execute("DELETE FROM bookmarks WHERE id = ?1", [id])
                .map(|_| ())
        })
    }

    fn all_urls(&self, except: Option<i64>) -> Result<Vec<String>> {
        self.read(|c| {
            let mut st =
                c.prepare("SELECT url FROM bookmarks WHERE kind = 0 AND parent_id IS NOT ?1")?;
            let rows = st.query_map([except], |r| r.get(0))?;
            rows.collect()
        })
    }

    fn by_url(&self, url: &str) -> Result<Option<BookmarkNode>> {
        self.read(|c| {
            c.query_row(
                &format!("SELECT {COLUMNS} FROM bookmarks WHERE kind = 0 AND url = ?1"),
                [url],
                node,
            )
            .optional()
        })
    }

    fn reading_list_folder(&self, create: Option<(&str, i64)>) -> Result<Option<i64>> {
        let found: Option<i64> = self.read(|c| {
            c.query_row(
                "SELECT b.id FROM schema_meta m JOIN bookmarks b
                   ON b.id = CAST(m.value AS INTEGER) AND b.kind = 1
                 WHERE m.key = ?1",
                [READING_LIST_KEY],
                |r| r.get(0),
            )
            .optional()
        })?;
        let Some((title, now)) = create.filter(|_| found.is_none()) else {
            return Ok(found);
        };
        self.write(|c| {
            let tx = c.transaction()?;
            let position: i64 = tx.query_row(
                "SELECT COALESCE(max(position), 0) + ?2 FROM bookmarks WHERE parent_id = ?1",
                params![ROOT_ID, GAP],
                |r| r.get(0),
            )?;
            tx.execute(
                "INSERT INTO bookmarks (parent_id, kind, url, title, position, created_at, updated_at)
                 VALUES (?1, 1, NULL, ?2, ?3, ?4, ?4)",
                params![ROOT_ID, title, position, now],
            )?;
            let id = tx.last_insert_rowid();
            tx.execute(
                "INSERT INTO schema_meta (key, value) VALUES (?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![READING_LIST_KEY, id.to_string()],
            )?;
            tx.commit()?;
            Ok(Some(id))
        })
    }

    fn set_unread(&self, id: i64, unread: bool, now: i64) -> Result<()> {
        let changed = self.write(|c| {
            c.execute(
                "UPDATE bookmarks SET unread = ?2, updated_at = ?3 WHERE id = ?1 AND kind = 0",
                params![id, unread as i64, now],
            )
        })?;
        if changed == 0 {
            return Err(DomainError::InvalidInput(format!(
                "bookmark {id} not found"
            )));
        }
        Ok(())
    }

    fn all(&self) -> Result<Vec<BookmarkNode>> {
        self.read(|c| {
            let mut st = c.prepare(&format!(
                "SELECT {COLUMNS} FROM bookmarks ORDER BY parent_id, position, id"
            ))?;
            let rows = st.query_map([], node)?;
            rows.collect()
        })
    }
}

fn node(r: &rusqlite::Row) -> rusqlite::Result<BookmarkNode> {
    Ok(BookmarkNode {
        id: r.get(0)?,
        parent_id: r.get(1)?,
        is_folder: r.get::<_, i64>(2)? == 1,
        url: r.get(3)?,
        title: r.get(4)?,
        position: r.get(5)?,
        unread: r.get::<_, i64>(6)? == 1,
    })
}
