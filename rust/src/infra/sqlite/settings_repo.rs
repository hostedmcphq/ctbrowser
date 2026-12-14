use rusqlite::params;

use super::Db;
use crate::domain::error::Result;
use crate::domain::model::{TabGroup, TabSession, TabSnapshot, WindowState};
use crate::domain::ports::SettingsRepo;

impl SettingsRepo for Db {
    fn get_all(&self) -> Result<Vec<(String, String)>> {
        self.read(|c| {
            let mut st = c.prepare_cached("SELECT key, value FROM settings")?;
            let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
            rows.collect()
        })
    }

    fn set_many(&self, entries: &[(String, String)]) -> Result<()> {
        self.write(|c| {
            let tx = c.transaction()?;
            for (k, v) in entries {
                tx.execute(
                    "INSERT INTO settings (key, value) VALUES (?1, ?2)
                     ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                    params![k, v],
                )?;
            }
            tx.commit()
        })
    }

    fn save_session(&self, session: &TabSession, now: i64) -> Result<()> {
        self.write(|c| {
            let tx = c.transaction()?;
            tx.execute("DELETE FROM tab_session", [])?;
            tx.execute("DELETE FROM tab_groups", [])?;
            tx.execute("DELETE FROM tab_windows", [])?;
            for t in &session.tabs {
                tx.execute(
                    "INSERT INTO tab_session (tab_id, position, url, title, scroll_y, is_active, updated_at, group_id, closed_at, window_id)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                    params![t.tab_id, t.position, t.url, t.title, t.scroll_y, t.is_active, now, t.group_id, t.closed_at, t.window],
                )?;
            }
            for w in &session.windows {
                tx.execute(
                    "INSERT INTO tab_windows (window_id, x, y, width, height, maximized) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    params![w.window, w.x, w.y, w.width, w.height, w.maximized],
                )?;
            }
            for g in &session.groups {
                tx.execute(
                    "INSERT INTO tab_groups (group_id, title, color, collapsed) VALUES (?1, ?2, ?3, ?4)",
                    params![g.group_id, g.title, g.color, g.collapsed],
                )?;
            }
            tx.commit()
        })
    }

    fn load_session(&self) -> Result<TabSession> {
        self.read(|c| {
            let mut st = c.prepare(
                "SELECT tab_id, position, url, title, scroll_y, is_active, group_id, closed_at, window_id
                 FROM tab_session
                 ORDER BY closed_at IS NOT NULL,
                          CASE WHEN closed_at IS NULL THEN window_id ELSE 0 END,
                          CASE WHEN closed_at IS NULL THEN position ELSE -closed_at END",
            )?;
            let tabs = st
                .query_map([], |r| {
                    Ok(TabSnapshot {
                        tab_id: r.get(0)?,
                        position: r.get(1)?,
                        url: r.get(2)?,
                        title: r.get(3)?,
                        scroll_y: r.get(4)?,
                        is_active: r.get(5)?,
                        group_id: r.get(6)?,
                        closed_at: r.get(7)?,
                        window: r.get(8)?,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            let mut st = c.prepare("SELECT group_id, title, color, collapsed FROM tab_groups")?;
            let groups = st
                .query_map([], |r| {
                    Ok(TabGroup {
                        group_id: r.get(0)?,
                        title: r.get(1)?,
                        color: r.get(2)?,
                        collapsed: r.get(3)?,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            let mut st = c.prepare(
                "SELECT window_id, x, y, width, height, maximized FROM tab_windows ORDER BY window_id",
            )?;
            let windows = st
                .query_map([], |r| {
                    Ok(WindowState {
                        window: r.get(0)?,
                        x: r.get(1)?,
                        y: r.get(2)?,
                        width: r.get(3)?,
                        height: r.get(4)?,
                        maximized: r.get(5)?,
                    })
                })?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            Ok(TabSession {
                tabs,
                groups,
                windows,
            })
        })
    }
}
