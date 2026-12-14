use rusqlite::{params, Row};

use super::Db;
use crate::domain::error::Result;
use crate::domain::model::{PermissionState, SiteSettings};
use crate::domain::ports::SiteRepo;

const COLUMNS: &str = "host, adblock_enabled, cosmetic_enabled, javascript, popups, \
    third_party_cookies, sound, camera, microphone, location, protected_media, user_agent, images";

fn site(r: &Row) -> rusqlite::Result<SiteSettings> {
    let p = |i: usize| -> rusqlite::Result<PermissionState> {
        Ok(PermissionState::from_code(r.get(i)?))
    };
    Ok(SiteSettings {
        host: r.get(0)?,
        adblock: r.get(1)?,
        cosmetic: r.get(2)?,
        javascript: p(3)?,
        popups: p(4)?,
        third_party_cookies: p(5)?,
        sound: p(6)?,
        camera: p(7)?,
        microphone: p(8)?,
        location: p(9)?,
        protected_media: p(10)?,
        user_agent: r.get(11)?,
        images: p(12)?,
    })
}

impl SiteRepo for Db {
    fn sites(&self) -> Result<Vec<SiteSettings>> {
        self.read(|c| {
            let mut st = c.prepare(&format!(
                "SELECT {COLUMNS} FROM site_settings ORDER BY host"
            ))?;
            let rows = st.query_map([], site)?;
            rows.collect()
        })
    }

    fn put_site(&self, s: &SiteSettings, now: i64) -> Result<()> {
        self.write(|c| {
            c.execute(
                &format!(
                    "INSERT INTO site_settings ({COLUMNS}, updated_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)
                     ON CONFLICT(host) DO UPDATE SET
                       adblock_enabled = excluded.adblock_enabled,
                       cosmetic_enabled = excluded.cosmetic_enabled,
                       javascript = excluded.javascript,
                       popups = excluded.popups,
                       third_party_cookies = excluded.third_party_cookies,
                       sound = excluded.sound,
                       camera = excluded.camera,
                       microphone = excluded.microphone,
                       location = excluded.location,
                       protected_media = excluded.protected_media,
                       user_agent = excluded.user_agent,
                       images = excluded.images,
                       updated_at = excluded.updated_at"
                ),
                params![
                    s.host,
                    s.adblock,
                    s.cosmetic,
                    s.javascript.code(),
                    s.popups.code(),
                    s.third_party_cookies.code(),
                    s.sound.code(),
                    s.camera.code(),
                    s.microphone.code(),
                    s.location.code(),
                    s.protected_media.code(),
                    s.user_agent,
                    s.images.code(),
                    now
                ],
            )
            .map(|_| ())
        })
    }

    fn delete_site(&self, host: &str) -> Result<()> {
        self.write(|c| {
            c.execute("DELETE FROM site_settings WHERE host = ?1", [host])
                .map(|_| ())
        })
    }

    fn delete_all_sites(&self) -> Result<()> {
        self.write(|c| c.execute("DELETE FROM site_settings", []).map(|_| ()))
    }
}
