//! Profiles (docs/superpowers/specs/2026-12-19-profiles-design.md): one database file per
//! profile, one profile active. Settings, filters, scripts and statistics stay shared in
//! [`AppContext`]; everything that tells who the person is on a site lives in [`ProfileData`].

use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::{bookmarks, downloads, history, omnibox, session, sites, AppContext};
use crate::domain::error::{DomainError, Result};
use crate::domain::model::{Profile, Profiles, TabSession, MAIN_PROFILE, MAX_PROFILES};
use crate::domain::ports::{HistoryRepo, ProfileRepo, SettingsRepo};
use crate::domain::time::now_ms;
use crate::infra::sqlite::Db;

const MAX_NAME: usize = 30;
const COLORS: u8 = 6;

/// The services of one profile, on its own database.
pub struct ProfileData {
    pub id: String,
    pub history: history::HistoryService,
    pub bookmarks: bookmarks::BookmarkService,
    pub omnibox: omnibox::OmniboxService,
    pub downloads: downloads::DownloadService,
    pub sites: sites::SiteService,
    pub session: session::SessionService,
}

impl ProfileData {
    pub(super) fn open(id: &str, db: Arc<Db>, utc_offset_minutes: i32) -> Result<Self> {
        Ok(ProfileData {
            id: id.into(),
            history: history::HistoryService::new(db.clone(), utc_offset_minutes),
            bookmarks: bookmarks::BookmarkService::new(db.clone())?,
            omnibox: omnibox::OmniboxService::new(db.clone()),
            downloads: downloads::DownloadService::new(db.clone()),
            sites: sites::SiteService::new(db.clone())?,
            session: session::SessionService::new(db),
        })
    }
}

fn root(data_dir: &str) -> PathBuf {
    Path::new(data_dir).join("profiles")
}

/// A lower-case UUID: the id names a folder and a WebKit data store, so nothing else passes.
fn valid_id(id: &str) -> bool {
    id.len() == 36
        && id.bytes().enumerate().all(|(i, b)| match i {
            8 | 13 | 18 | 23 => b == b'-',
            _ => matches!(b, b'0'..=b'9' | b'a'..=b'f'),
        })
}

fn invalid<T>(what: &str) -> Result<T> {
    Err(DomainError::InvalidInput(what.into()))
}

/// The name as stored; "" passes for Main only.
fn checked(id: &str, name: &str, color: u8) -> Result<String> {
    let name = name.trim();
    if name.chars().count() > MAX_NAME || (name.is_empty() && id != MAIN_PROFILE) {
        return invalid("profile name: 1 to 30 characters");
    }
    if color >= COLORS {
        return invalid("profile colour: 0 to 5");
    }
    Ok(name.into())
}

/// The profile to start in. An active profile whose folder is gone gives way to Main, and
/// folders without a row (a delete that was cut short) go.
pub(super) fn at_start(main: &Arc<Db>, data_dir: &str, utc: i32) -> Result<ProfileData> {
    let (active, rows) = main.profiles()?;
    let root = root(data_dir);
    if let Ok(entries) = std::fs::read_dir(&root) {
        for e in entries.flatten() {
            if !rows.iter().any(|p| *p.id == *e.file_name()) {
                let _ = std::fs::remove_dir_all(e.path());
            }
        }
    }
    if active != MAIN_PROFILE {
        let file = root.join(&active).join("ct.db");
        if valid_id(&active) && file.exists() {
            match Db::open(&file).and_then(|db| ProfileData::open(&active, Arc::new(db), utc)) {
                Ok(p) => return Ok(p),
                Err(e) => log::warn!("profile {active}: {e}"),
            }
        }
        main.activate_profile(MAIN_PROFILE)?;
    }
    ProfileData::open(MAIN_PROFILE, main.clone(), utc)
}

impl AppContext {
    /// The active profile's services. Keep the `Arc` for one operation only: a switch swaps it.
    pub fn profile(&self) -> Arc<ProfileData> {
        self.active.load_full()
    }

    pub fn profiles(&self) -> Result<Profiles> {
        let (_, profiles) = self.db.profiles()?;
        Ok(Profiles {
            active: self.profile().id.clone(),
            max: MAX_PROFILES,
            profiles,
        })
    }

    fn row(&self, id: &str) -> Result<Profile> {
        match self.db.profiles()?.1.into_iter().find(|p| p.id == id) {
            Some(p) => Ok(p),
            None => invalid("no such profile"),
        }
    }

    /// The database of profile `id`, which has a row; made when it is not there yet.
    fn database(&self, id: &str) -> Result<Arc<Db>> {
        if id == MAIN_PROFILE {
            return Ok(self.db.clone());
        }
        let dir = root(&self.config.data_dir).join(id);
        std::fs::create_dir_all(&dir)?;
        Ok(Arc::new(Db::open(&dir.join("ct.db"))?))
    }

    pub fn create_profile(&self, id: &str, name: &str, color: u8) -> Result<Profile> {
        let _one = self.switching.lock();
        let name = checked(id, name, color)?;
        if !valid_id(id) {
            return invalid("profile id: a lower-case UUID");
        }
        let (_, rows) = self.db.profiles()?;
        if rows.len() >= MAX_PROFILES as usize {
            return invalid("too many profiles");
        }
        if rows.iter().any(|p| p.id == id) {
            return invalid("profile exists");
        }
        self.database(id)?;
        self.db.insert_profile(&Profile {
            id: id.into(),
            name,
            color,
            tabs: 0,
        })?;
        self.row(id)
    }

    pub fn update_profile(&self, id: &str, name: &str, color: u8) -> Result<Profile> {
        let name = checked(id, name, color)?;
        self.row(id)?;
        self.db.update_profile(id, &name, color)?;
        self.row(id)
    }

    /// Makes `id` the active profile. The app has saved the old one's session before.
    pub fn switch_profile(&self, id: &str) -> Result<()> {
        let _one = self.switching.lock();
        let old = self.profile();
        if old.id == id {
            return Ok(());
        }
        self.row(id)?;
        let next = ProfileData::open(id, self.database(id)?, self.config.utc_offset_minutes)?;
        old.history.flush()?;
        self.db.activate_profile(id)?;
        self.adblock
            .set_allowlist(next.sites.disabled().into_iter().collect());
        self.active.store(Arc::new(next));
        self.close(old);
        Ok(())
    }

    /// The profile left closes on a thread of its own: its history writer ends and its database's
    /// last connection writes the log into the file and syncs it, which took up to 320 ms on a
    /// slow disk, and the desktop switches on its main thread (e2e profiles, 28 December 2026).
    fn close(&self, old: Arc<ProfileData>) {
        let mut closing = self.closing.lock();
        closing.retain(|t| !t.is_finished());
        // Without a thread it closes here.
        if let Ok(t) = std::thread::Builder::new()
            .name("ct-close".into())
            .spawn(move || drop(old))
        {
            closing.push(t);
        }
    }

    /// Every profile left is closed: Windows cannot delete the folder of an open database.
    fn closed(&self) {
        for t in std::mem::take(&mut *self.closing.lock()) {
            let _ = t.join();
        }
    }

    /// Deletes an inactive profile and everything in its folder.
    pub fn delete_profile(&self, id: &str) -> Result<()> {
        let _one = self.switching.lock();
        if id == MAIN_PROFILE || self.profile().id == id {
            return invalid("the main and the active profile stay");
        }
        self.row(id)?;
        self.closed();
        self.db.remove_profile(id)?;
        // What cannot go now goes at the next start (`at_start`).
        if let Err(e) = std::fs::remove_dir_all(root(&self.config.data_dir).join(id)) {
            log::warn!("profile folder {id}: {e}");
        }
        Ok(())
    }

    /// Saves the session of the active profile. `profile` is the one the tabs belong to: a save
    /// still on its way when the profile changed is refused, not written to the new one.
    pub fn save_session(&self, profile: Option<&str>, session: TabSession) -> Result<()> {
        let _one = self.switching.lock();
        let active = self.profile();
        if profile.is_some_and(|p| p != active.id) {
            return invalid("the session of another profile");
        }
        let open = active.session.save(session)?;
        self.db.set_profile_tabs(&active.id, open)
    }

    /// Runs `f` on the downloads of `profile` (the active one when `None`): a transfer can end
    /// after its profile was left, and record ids repeat between profiles.
    pub fn with_downloads<T>(
        &self,
        profile: Option<&str>,
        f: impl FnOnce(&downloads::DownloadService) -> Result<T>,
    ) -> Result<T> {
        let active = self.profile();
        match profile {
            Some(id) if id != active.id => {
                self.row(id)?;
                f(&downloads::DownloadService::new(self.database(id)?))
            }
            _ => f(&active.downloads),
        }
    }

    /// Clear data on exit, for the profiles that are not active: `history` and `tabs` of
    /// `CLEAR_ON_EXIT_TYPES`; cookies and cache are the platform's.
    pub fn clear_other_profiles(&self, types: &[String]) -> Result<()> {
        let _one = self.switching.lock();
        let active = self.profile();
        for p in self.db.profiles()?.1.iter().filter(|p| p.id != active.id) {
            let db = self.database(&p.id)?;
            if types.iter().any(|t| t == "history") {
                HistoryRepo::clear(&*db, 0)?;
            }
            if types.iter().any(|t| t == "tabs") {
                db.save_session(&TabSession::default(), now_ms())?;
                self.db.set_profile_tabs(&p.id, 0)?;
            }
        }
        Ok(())
    }
}
