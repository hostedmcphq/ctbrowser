//! Storage ports used by app services, implemented in `infra` (docs/01 §6.2).

use super::error::Result;
use super::model::{
    BookmarkNode, DailyStat, DownloadRecord, DownloadStatus, HistoryEntry, Profile, SiteSettings,
    TabSession,
};

pub struct VisitInput {
    pub url: String,
    pub host: String,
    pub title: String,
    pub transition: i64,
    pub typed: bool,
    pub at: i64,
}

/// One omnibox candidate before ranking (docs/02 §4).
pub struct Candidate {
    pub title: String,
    pub url: String,
    pub visit_count: i64,
    pub typed_count: i64,
    pub last_visit_at: i64,
    pub is_bookmark: bool,
}

pub trait HistoryRepo: Send + Sync {
    fn record(&self, visits: &[VisitInput]) -> Result<()>;
    fn update_title(&self, url: &str, title: &str) -> Result<()>;
    /// One entry per page and local day (its newest visit), newest first, older than `before_ms`.
    fn list(
        &self,
        before_ms: Option<i64>,
        limit: u32,
        utc_offset_ms: i64,
    ) -> Result<Vec<HistoryEntry>>;
    fn search(&self, fts_query: &str, limit: u32) -> Result<Vec<HistoryEntry>>;
    fn delete(&self, ids: &[i64]) -> Result<()>;
    fn delete_url(&self, url: &str) -> Result<()>;
    fn delete_host(&self, host: &str) -> Result<()>;
    /// Removes visits at or after `since`; returns the number of history rows removed.
    fn clear(&self, since: i64) -> Result<u32>;
    /// Retention of docs/02 §12; returns removed history rows.
    fn purge(&self, now: i64, max_rows: u32) -> Result<u32>;
    fn candidates(&self, fts_query: &str, limit: u32) -> Result<Vec<Candidate>>;
    /// Typed hosts starting with `prefix`, best first: (host, url).
    fn host_prefix(&self, prefix: &str, limit: u32) -> Result<Vec<(String, String)>>;
    /// One row per host, best frecency first (docs/02 §4): (host, url of its best page, title).
    fn top_sites(&self, since: i64, limit: u32) -> Result<Vec<(String, String, String)>>;
}

pub trait BookmarkRepo: Send + Sync {
    fn children(&self, parent_id: i64) -> Result<Vec<BookmarkNode>>;
    fn get(&self, id: i64) -> Result<Option<BookmarkNode>>;
    fn insert(
        &self,
        parent_id: i64,
        url: Option<&str>,
        title: &str,
        now: i64,
    ) -> Result<BookmarkNode>;
    fn update(&self, id: i64, title: &str, url: Option<&str>, now: i64) -> Result<()>;
    /// Moves `id` under `parent_id` at `index` among its new siblings, renumbering them.
    fn move_to(&self, id: i64, parent_id: i64, index: u32, now: i64) -> Result<()>;
    fn delete(&self, id: i64) -> Result<()>;
    /// Bookmarked URLs outside folder `except` (the Reading list).
    fn all_urls(&self, except: Option<i64>) -> Result<Vec<String>>;
    fn all(&self) -> Result<Vec<BookmarkNode>>;
    fn by_url(&self, url: &str) -> Result<Option<BookmarkNode>>;
    /// The Reading list folder from `schema_meta('reading_list_folder')`; with `create` (title,
    /// time) it is made under the root on first use, row and key in one transaction.
    fn reading_list_folder(&self, create: Option<(&str, i64)>) -> Result<Option<i64>>;
    fn set_unread(&self, id: i64, unread: bool, now: i64) -> Result<()>;
}

#[derive(Debug, Clone, Default)]
pub struct FilterRow {
    pub id: String,
    pub group: String,
    pub presets: String,
    pub lang: Option<String>,
    pub title: String,
    pub url: String,
    pub enabled: bool,
    pub builtin: bool,
    pub etag: Option<String>,
    pub last_modified: Option<String>,
    pub rule_count: Option<u32>,
    pub expires_hours: u32,
    pub last_checked_at: Option<i64>,
    pub last_updated_at: Option<i64>,
    pub backoff_until: Option<i64>,
    pub fail_count: u32,
    pub last_error: Option<String>,
}

pub struct ListUpdate<'a> {
    pub etag: Option<&'a str>,
    pub last_modified: Option<&'a str>,
    pub sha256: &'a str,
    pub size_bytes: i64,
    pub rule_count: u32,
    pub expires_hours: u32,
    pub now: i64,
}

pub trait FilterRepo: Send + Sync {
    fn all(&self) -> Result<Vec<FilterRow>>;
    fn get(&self, id: &str) -> Result<Option<FilterRow>>;
    /// Inserts a new row, or refreshes title/url/group/presets/lang of an existing one while
    /// keeping the user's `enabled`. Returns true when the row is new.
    fn upsert_catalog(&self, row: &FilterRow) -> Result<bool>;
    fn set_enabled(&self, id: &str, enabled: bool) -> Result<()>;
    fn record_update(&self, id: &str, update: &ListUpdate) -> Result<()>;
    fn record_not_modified(&self, id: &str, now: i64) -> Result<()>;
    fn record_failure(&self, id: &str, error: &str, now: i64) -> Result<()>;
}

pub trait SettingsRepo: Send + Sync {
    fn get_all(&self) -> Result<Vec<(String, String)>>;
    fn set_many(&self, entries: &[(String, String)]) -> Result<()>;
    /// Replaces the saved session: tabs (open and closed) and groups.
    fn save_session(&self, session: &TabSession, now: i64) -> Result<()>;
    fn load_session(&self) -> Result<TabSession>;
}

/// The profile registry, in the main database only (docs/02 §2.5).
pub trait ProfileRepo: Send + Sync {
    /// The active profile's id ("" when no row has the mark) and every profile in order.
    fn profiles(&self) -> Result<(String, Vec<Profile>)>;
    fn insert_profile(&self, p: &Profile) -> Result<()>;
    fn update_profile(&self, id: &str, name: &str, color: u8) -> Result<()>;
    fn set_profile_tabs(&self, id: &str, tabs: u32) -> Result<()>;
    fn activate_profile(&self, id: &str) -> Result<()>;
    fn remove_profile(&self, id: &str) -> Result<()>;
}

/// `site_settings` rows (docs/02 §2.3); the service keeps them in memory.
pub trait SiteRepo: Send + Sync {
    fn sites(&self) -> Result<Vec<SiteSettings>>;
    /// Writes every column of the row.
    fn put_site(&self, site: &SiteSettings, now: i64) -> Result<()>;
    fn delete_site(&self, host: &str) -> Result<()>;
    fn delete_all_sites(&self) -> Result<()>;
}

pub trait ScriptRepo: Send + Sync {
    /// `(id, source, enabled)`, oldest first.
    fn scripts(&self) -> Result<Vec<(i64, String, bool)>>;
    fn insert_script(&self, source: &str, now_ms: i64) -> Result<i64>;
    /// False when no row has the id.
    fn update_script(&self, id: i64, source: &str) -> Result<bool>;
    fn set_script_enabled(&self, id: i64, enabled: bool) -> Result<bool>;
    fn delete_script(&self, id: i64) -> Result<()>;
}

pub trait StatsRepo: Send + Sync {
    /// Adds the counts of `s` to its day.
    fn add(&self, s: &DailyStat) -> Result<()>;
    fn since(&self, day: u32) -> Result<Vec<DailyStat>>;
}

pub struct NewDownload<'a> {
    pub url: &'a str,
    pub file_name: &'a str,
    pub mime_type: Option<&'a str>,
    pub system_id: Option<i64>,
    pub incognito: bool,
    pub now: i64,
}

pub trait DownloadRepo: Send + Sync {
    fn create(&self, d: &NewDownload) -> Result<DownloadRecord>;
    fn update_status(
        &self,
        id: i64,
        status: DownloadStatus,
        total: Option<i64>,
        local_uri: Option<&str>,
        now: i64,
    ) -> Result<()>;
    /// The name the system gave the file (it adds "-1" when the name is taken).
    fn rename(&self, id: i64, file_name: &str) -> Result<()>;
    fn list(&self) -> Result<Vec<DownloadRecord>>;
    fn delete(&self, id: i64) -> Result<()>;
}

/// Engine metadata stored next to `engine.dat` (docs/02 §1).
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
pub struct EngineMeta {
    pub crate_version: String,
    pub lists: u32,
    pub rules: u32,
    pub sha256: String,
    pub built_at: i64,
    /// Hosts of `||host^$popup` rules (docs/09 §3.7); absent in files from before them, which
    /// are then rebuilt.
    #[serde(default)]
    pub popup_hosts: Option<Vec<String>>,
}

pub trait FilterStore: Send + Sync {
    fn read_list(&self, id: &str) -> Result<Option<String>>;
    fn write_list(&self, id: &str, text: &str) -> Result<()>;
    fn has_any_list(&self) -> Result<bool>;
    /// Staging area for `!#include` assembly: `name` is "_root", "_meta" or a sub-file path.
    fn write_part(&self, id: &str, name: &str, bytes: &[u8]) -> Result<()>;
    fn read_part(&self, id: &str, name: &str) -> Result<Option<Vec<u8>>>;
    fn clear_parts(&self, id: &str) -> Result<()>;
    fn read_engine(&self) -> Result<Option<(Vec<u8>, EngineMeta)>>;
    fn write_engine(&self, bytes: &[u8], meta: &EngineMeta) -> Result<()>;
    /// `my-filters.txt`, the user's own rules; not a list (docs/decisions/2026-12-07-setelan-via.md §5.1).
    fn read_my_filters(&self) -> Result<Option<String>>;
    fn write_my_filters(&self, text: &str) -> Result<()>;
}
