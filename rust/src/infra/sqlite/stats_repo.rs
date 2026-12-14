use rusqlite::params;

use super::Db;
use crate::domain::error::Result;
use crate::domain::model::DailyStat;
use crate::domain::ports::StatsRepo;

impl StatsRepo for Db {
    fn add(&self, day: u32, blocked: u32, trackers: u32, bytes: u64) -> Result<()> {
        self.write(|c| {
            c.execute(
                "INSERT INTO stats_daily (day, requests_blocked, trackers_blocked, bytes_saved_est)
                 VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(day) DO UPDATE SET
                   requests_blocked = requests_blocked + excluded.requests_blocked,
                   trackers_blocked = trackers_blocked + excluded.trackers_blocked,
                   bytes_saved_est = bytes_saved_est + excluded.bytes_saved_est",
                params![day, blocked, trackers, bytes as i64],
            )
            .map(|_| ())
        })
    }

    fn since(&self, day: u32) -> Result<Vec<DailyStat>> {
        self.read(|c| {
            let mut st = c.prepare_cached(
                "SELECT day, requests_blocked, trackers_blocked, bytes_saved_est FROM stats_daily
                 WHERE day >= ?1 ORDER BY day",
            )?;
            let rows = st.query_map([day], |r| {
                Ok(DailyStat {
                    day: r.get(0)?,
                    requests_blocked: r.get(1)?,
                    trackers_blocked: r.get(2)?,
                    bytes_saved_est: r.get::<_, i64>(3)? as u64,
                })
            })?;
            rows.collect()
        })
    }
}
