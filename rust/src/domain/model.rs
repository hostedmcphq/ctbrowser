//! Data types of the core. The bridge exposes them as they are (docs/03 §8), so names and
//! fields here are the Dart-facing contract.

use serde::{Deserialize, Serialize};

// ---------- init ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Flavor {
    Dev,
    Staging,
    Prod,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CoreConfig {
    pub data_dir: String,
    pub flavor: Flavor,
    /// System locale, e.g. "id", "de", "pt-BR": picks regional lists (docs/09 §3.2).
    pub locale: String,
    /// ISO 3166 country of the SIM or network ("id", "de"), lower case; empty when unknown.
    /// Picks regional lists for people whose phone language differs from the sites they read.
    pub country: String,
    /// Device RAM: max live tabs and the default filter preset.
    pub total_ram_mb: u32,
    /// For day buckets of the local statistics.
    pub utc_offset_minutes: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InitResult {
    pub api_version: u32,
    pub schema_version: u32,
    pub engine_cached: bool,
    pub first_run: bool,
}

// ---------- adblock ----------

/// WebKit content-blocking rules written for iOS and macOS (docs/09 §3.8): `files` are
/// `rules-<n>.json` in the requested folder, one `WKContentRuleList` each. `key` changes when the
/// lists change; `cached` = the files were already there for this key and nothing was converted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContentRulesInfo {
    pub key: String,
    pub files: Vec<String>,
    /// Network filters in the enabled lists, and how many of them WebKit can express.
    pub network_filters: u32,
    pub converted_filters: u32,
    /// Rules in all files, exceptions counted once per file.
    pub rules: u32,
    pub cached: bool,
    pub ms: u32,
    /// `rules-user.json` with My filters' blocks and element rules, None without any
    /// (docs/decisions/2026-12-07-setelan-via.md §5.1). Written on every call.
    #[serde(default)]
    pub user_file: Option<String>,
    /// Changes with My filters only: the app compiles the user list again when it changes.
    #[serde(default)]
    pub user_key: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RequestInfo {
    pub url: String,
    /// Top-level document URL of the tab.
    pub source_url: String,
    pub is_main_frame: bool,
    /// `Accept` header, used to guess the resource type (docs/09 §3.3).
    pub accept: Option<String>,
    pub tab_id: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Verdict {
    Allow,
    Block,
    /// Replacement body for `$redirect` rules (resources land in Fase 2, ADR-15).
    Redirect {
        data_url: String,
    },
    /// `removeparam` result (Fase 5).
    Rewrite {
        url: String,
    },
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CosmeticPayload {
    /// `sel1,sel2{display:none!important}` blocks, ready to inject.
    pub css: String,
    /// Scriptlets, empty until resources are loaded.
    pub script: String,
    pub generichide: bool,
    /// Procedural rules (`:has-text` …), adblock-rust's JSON for each, sorted.
    #[serde(default)]
    pub procedural: Vec<String>,
}

impl CosmeticPayload {
    /// Nothing to inject: no CSS, scriptlets, generic-hide switch or procedural rules.
    pub fn is_empty(&self) -> bool {
        self.css.is_empty()
            && self.script.is_empty()
            && !self.generichide
            && self.procedural.is_empty()
    }
}

/// When a user script runs: at document start, or once the DOM is parsed (the default).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RunAt {
    Start,
    End,
}

/// A user script (docs/superpowers/specs/2026-12-19-five-features-design.md §5); the fields
/// besides `id`, `enabled` and `source` are read from its `==UserScript==` header.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserScript {
    pub id: i64,
    pub name: String,
    pub matches: Vec<String>,
    pub excludes: Vec<String>,
    pub run_at: RunAt,
    pub enabled: bool,
    pub source: String,
}

/// The user's own rules (docs/decisions/2026-12-07-setelan-via.md §5.1): the text as typed and
/// how many of its lines are rules the engine took.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MyFilters {
    pub text: String,
    pub rules: u32,
}

/// What saving My filters did: rules built, and lines kept in the text but left out because
/// they do not parse (the user may still be typing them).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct MyFiltersResult {
    pub rules: u32,
    pub invalid: Vec<InvalidLine>,
}

/// A line of My filters that is not a rule, numbered from 1.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InvalidLine {
    pub line: u32,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum EngineStatus {
    Empty,
    Starter {
        rules: u32,
    },
    Loading,
    Ready {
        rules: u32,
        lists: u32,
        built_at_ms: i64,
    },
    Failed {
        message: String,
    },
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TabStats {
    pub blocked: u32,
    /// Blocked non-visual requests (beacon, XHR, websocket, other): the tracker estimate.
    pub trackers: u32,
}

/// What the page of a tab asked for, per registrable domain: the privacy report
/// (docs/decisions/2026-12-05-laporan-privasi.md §5.1).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TabRequests {
    pub page_site: String,
    pub sites: Vec<SiteRequests>,
    /// Requests to hosts past the 500 a tab keeps.
    pub overflow: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SiteRequests {
    pub site: String,
    pub allowed: u32,
    pub blocked: u32,
    /// Blocked requests of a tracker-like kind (beacon, XHR, websocket, other).
    pub tracker_like: u32,
    /// The site is not the page's own.
    pub third_party: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DailyStat {
    /// yyyymmdd, device local time.
    pub day: u32,
    pub requests_blocked: u32,
    pub trackers_blocked: u32,
    pub bytes_saved_est: u64,
    /// Images and videos the data saver held back.
    pub held: u32,
}

// ---------- filters ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FilterPreset {
    Standar,
    Maksimal,
}

impl FilterPreset {
    pub fn key(self) -> &'static str {
        match self {
            FilterPreset::Standar => "standar",
            FilterPreset::Maksimal => "maksimal",
        }
    }

    /// docs/09 §3.2: Standar up to 4 GB of RAM, Maksimal above.
    pub fn for_ram(total_ram_mb: u32) -> Self {
        if total_ram_mb <= 4096 {
            FilterPreset::Standar
        } else {
            FilterPreset::Maksimal
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FilterListInfo {
    pub id: String,
    pub title: String,
    pub url: String,
    /// ads | privacy | fixes | annoyances_light | annoyances | security | regional | custom
    pub group: String,
    pub enabled: bool,
    pub builtin: bool,
    pub rule_count: Option<u32>,
    pub last_updated_at: Option<i64>,
    pub last_error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FetchPlan {
    pub id: String,
    pub url: String,
    pub if_none_match: Option<String>,
    pub if_modified_since: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ApplyOutcome {
    Updated {
        rules: u32,
    },
    NotModified,
    /// uBO `!#include` sub-files still to download (docs/04 §4.3).
    NeedsIncludes {
        urls: Vec<String>,
    },
    Rejected {
        reason: String,
    },
}

// ---------- history ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Transition {
    Link,
    Typed,
    Bookmark,
    Reload,
    Redirect,
}

impl Transition {
    pub fn code(self) -> i64 {
        match self {
            Transition::Link => 0,
            Transition::Typed => 1,
            Transition::Bookmark => 2,
            Transition::Reload => 3,
            Transition::Redirect => 4,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub id: i64,
    pub url: String,
    pub title: String,
    pub visited_at: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClearRange {
    LastHour,
    LastDay,
    LastWeek,
    All,
}

impl ClearRange {
    /// Lower bound (unix ms) of the range ending at `now`.
    pub fn since(self, now: i64) -> i64 {
        match self {
            ClearRange::LastHour => now - 3_600_000,
            ClearRange::LastDay => now - 86_400_000,
            ClearRange::LastWeek => now - 7 * 86_400_000,
            ClearRange::All => i64::MIN,
        }
    }
}

/// One frequently visited site for the new tab page (docs/09 §2.4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TopSite {
    pub host: String,
    pub url: String,
    pub title: String,
}

// ---------- bookmarks ----------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BookmarkNode {
    pub id: i64,
    pub parent_id: Option<i64>,
    pub is_folder: bool,
    pub url: Option<String>,
    pub title: String,
    pub position: i64,
    /// Only meaningful in the Reading list (docs/03 §6.5): not opened since it was added.
    #[serde(default)]
    pub unread: bool,
}

// ---------- omnibox ----------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum InputKind {
    Empty,
    Url { url: String },
    Search { url: String },
}

/// URL split for the domain-first display of DESIGN.md §2: `sub` and `rest` are drawn muted,
/// `domain` (the registrable domain, or the whole host for IPs and localhost) in full ink.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DisplayUrl {
    pub sub: String,
    pub domain: String,
    pub rest: String,
    pub secure: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SuggestionSource {
    History,
    Bookmark,
    Search,
    Clipboard,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Suggestion {
    pub title: String,
    pub url: String,
    pub source: SuggestionSource,
    /// Rest of the text for inline autocomplete (`kom` → `pas.com`).
    pub inline_completion: Option<String>,
}

// ---------- downloads ----------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DownloadStatus {
    Pending,
    Running,
    Paused,
    Done,
    Failed,
    Cancelled,
}

impl DownloadStatus {
    pub fn code(self) -> i64 {
        self as i64
    }

    pub fn from_code(code: i64) -> Self {
        match code {
            1 => DownloadStatus::Running,
            2 => DownloadStatus::Paused,
            3 => DownloadStatus::Done,
            4 => DownloadStatus::Failed,
            5 => DownloadStatus::Cancelled,
            _ => DownloadStatus::Pending,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DownloadRecord {
    pub id: i64,
    pub system_id: Option<i64>,
    pub url: String,
    pub file_name: String,
    pub mime_type: Option<String>,
    pub total_bytes: Option<i64>,
    pub status: DownloadStatus,
    pub local_uri: Option<String>,
    pub created_at: i64,
    pub incognito: bool,
}

// ---------- settings ----------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub search_engine: String,
    pub suggestions: bool,
    pub adblock: bool,
    pub cosmetic: bool,
    /// standar | maksimal | kustom
    pub filter_preset: String,
    /// 0 = from RAM (docs/09 §2.3).
    pub max_live_tabs: u32,
    pub crash_reports: bool,
    pub theme: String,
    /// The app's language as a BCP 47 tag (desktop, Appearance); "" follows the device.
    pub language: String,
    pub desktop_mode_default: bool,
    pub javascript: bool,
    /// First-run choices made (docs/09 §7).
    pub onboarding_done: bool,
    /// Browser bar at the bottom instead of the top (ADR-19, Appearance).
    pub address_bar_bottom: bool,
    /// Reopen the last session's tabs at start (docs/09 §2.6).
    pub restore_tabs: bool,
    /// DNS over HTTPS (ADR-22): Cloudflare by default; off, another resolver, or an https:// URL.
    pub secure_dns: String,
    /// With Secure DNS on, never fall back to the network's DNS (docs/07 §12).
    pub secure_dns_strict: bool,
    /// Ask for the file name before a download starts (docs/09 §6).
    pub download_ask: bool,
    /// Downloads of at least this many MB wait for an unmetered network; 0 = off.
    pub download_wifi_only_mb: u32,
    /// Site default: pages may open windows without a tap (docs/03 §6.9). Off = only on a tap.
    pub popups: bool,
    /// Site default: cookies of other sites inside a page.
    pub third_party_cookies: bool,
    /// Site default: pages may play sound.
    pub sound: bool,
    /// Links to http:// pages try https:// first (docs/09 §11.4).
    pub https_first: bool,
    /// `DNT: 1` on page loads.
    pub do_not_track: bool,
    /// Page text size in percent, 50..=300.
    pub text_zoom: u32,
    /// Pinch zoom even where a page turns it off (`user-scalable=no`).
    pub force_zoom: bool,
    /// Pages without a dark style are darkened when the app is dark.
    pub dark_sites: bool,
    /// Incognito tabs ask for the screen lock when the app comes back.
    pub incognito_lock: bool,
    /// "" = the new tab page, else an http(s) URL.
    pub homepage: String,
    /// User-pinned websites on the new tab page.
    pub home_shortcuts: Vec<HomeShortcut>,
    /// The button beside the address: new_tab | share | bookmark | voice | none.
    pub toolbar_shortcut: String,
    /// The new tab page's "Rate CTBrowser" card was tapped or closed; it never shows again.
    pub rate_card_done: bool,
    /// Browsing data goes when the app is left with Exit (Android) and at every cold start
    /// (docs/decisions/2026-12-07-setelan-via.md §5.3).
    pub clear_on_exit: bool,
    /// What `clear_on_exit` clears: a comma list of tabs, history, cookies, cache.
    pub clear_on_exit_types: String,
    /// Global Privacy Control: `Sec-GPC: 1` and `navigator.globalPrivacyControl` (§5.4).
    pub gpc: bool,
    /// Pages get no WebRTC (`RTCPeerConnection`), so they cannot learn the IP addresses (§5.4).
    pub block_webrtc: bool,
    /// Images: always | wifi (not on a metered network) | never (§5.5).
    pub images: String,
    /// Data saver: off | mobile (on a metered network) | always. Holds images, videos that start
    /// by themselves and list updates nobody asked for
    /// (docs/superpowers/specs/2026-12-19-data-saver-design.md).
    pub data_saver: String,
    /// The browser bar hides while the page scrolls down (§5.6).
    pub hide_toolbar_on_scroll: bool,
    /// A light vibration on taps and switches (docs/decisions/2026-12-07-settings-kategori.md).
    pub haptics: bool,
    /// Trending searches of the person's country in the empty omnibox (docs/decisions/2026-12-07-trending.md).
    pub trending: bool,
    /// Desktop: the bookmarks bar under the toolbar on every page, not only the new tab page
    /// (docs/superpowers/plans/2026-12-09-desktop-p1-ui.md, Task 10). Phones ignore it.
    pub bookmarks_bar: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HomeShortcut {
    pub title: String,
    pub url: String,
}

/// The kinds `Settings.clear_on_exit_types` may name.
pub const CLEAR_ON_EXIT_TYPES: [&str; 4] = ["tabs", "history", "cookies", "cache"];

impl Default for Settings {
    fn default() -> Self {
        Settings {
            // ADR-20: DuckDuckGo. Where a network blocks it, Secure DNS (ADR-22) is the answer.
            search_engine: "duckduckgo".into(),
            suggestions: true,
            adblock: true,
            cosmetic: true,
            filter_preset: FilterPreset::Standar.key().into(),
            max_live_tabs: 0,
            crash_reports: false,
            theme: "system".into(),
            language: String::new(),
            desktop_mode_default: false,
            javascript: true,
            onboarding_done: false,
            address_bar_bottom: false,
            restore_tabs: true,
            secure_dns: "cloudflare".into(),
            secure_dns_strict: false,
            download_ask: true,
            download_wifi_only_mb: 0,
            popups: false,
            third_party_cookies: false,
            sound: true,
            https_first: true,
            do_not_track: false,
            text_zoom: 100,
            force_zoom: false,
            dark_sites: false,
            incognito_lock: false,
            homepage: String::new(),
            home_shortcuts: Vec::new(),
            toolbar_shortcut: "new_tab".into(),
            rate_card_done: false,
            clear_on_exit: false,
            clear_on_exit_types: CLEAR_ON_EXIT_TYPES.join(","),
            gpc: true,
            block_webrtc: false,
            images: "always".into(),
            data_saver: "off".into(),
            hide_toolbar_on_scroll: true,
            haptics: true,
            trending: true,
            bookmarks_bar: false,
        }
    }
}

impl Settings {
    /// Whether the data saver holds things back, on a network that costs money or not.
    pub fn saves_data(&self, metered: bool) -> bool {
        match self.data_saver.as_str() {
            "always" => true,
            "mobile" => metered,
            _ => false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TabSnapshot {
    /// UUID v4. RequestInfo.tab_id is a runtime index and is not stored.
    pub tab_id: String,
    pub position: u32,
    pub url: String,
    pub title: String,
    #[serde(default)]
    pub scroll_y: i32,
    #[serde(default)]
    pub is_active: bool,
    /// Tab group (week 16); None = no group.
    #[serde(default)]
    pub group_id: Option<String>,
    /// Some = a recently closed tab, unix ms (docs/09 §11.1).
    #[serde(default)]
    pub closed_at: Option<i64>,
    /// The desktop window the tab is in (`TabSession.windows`); 0 on phones, and then left out
    /// of the JSON, so the phones' session reads and writes as before.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub window: u32,
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

/// Where a desktop window was, in logical px (week 33, docs/09 §2.6).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowState {
    pub window: u32,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    #[serde(default)]
    pub maximized: bool,
}

/// A tab group (docs/09 §11.1, week 16).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TabGroup {
    pub group_id: String,
    #[serde(default)]
    pub title: String,
    /// Index 0..5 into the DESIGN.md tints.
    #[serde(default)]
    pub color: u8,
    #[serde(default)]
    pub collapsed: bool,
}

// ---------- profiles ----------

/// Main included (docs/superpowers/specs/2026-12-19-profiles-design.md).
pub const MAX_PROFILES: u32 = 5;
/// The first profile: the data every install started with.
pub const MAIN_PROFILE: &str = "main";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Profile {
    /// [`MAIN_PROFILE`] or a lower-case UUID from the app.
    pub id: String,
    /// "" only for Main: the app shows its own translated name.
    pub name: String,
    /// Index into the six tab group colours.
    pub color: u8,
    /// Open tabs at the last saved session.
    pub tabs: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Profiles {
    pub active: String,
    pub max: u32,
    pub profiles: Vec<Profile>,
}

// ---------- session ----------

/// What `save_session` keeps: open normal tabs, the last closed ones, groups, and desktop windows.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TabSession {
    #[serde(default)]
    pub tabs: Vec<TabSnapshot>,
    #[serde(default)]
    pub groups: Vec<TabGroup>,
    /// Desktop windows; none on phones (left out of the JSON when empty).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub windows: Vec<WindowState>,
}

/// What a site may do (docs/03 §6.9), one `site_settings` column each.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SitePermission {
    Javascript,
    Popups,
    ThirdPartyCookies,
    Sound,
    Camera,
    Microphone,
    Location,
    /// DRM playback (WebView `RESOURCE_PROTECTED_MEDIA_ID`): asks, like camera and location.
    ProtectedMedia,
    /// Images (docs/decisions/2026-12-07-setelan-via.md §5.5). Last: the typed JNI call numbers
    /// permissions by position.
    Images,
}

impl SitePermission {
    pub const ALL: [SitePermission; 9] = [
        SitePermission::Javascript,
        SitePermission::Popups,
        SitePermission::ThirdPartyCookies,
        SitePermission::Sound,
        SitePermission::Camera,
        SitePermission::Microphone,
        SitePermission::Location,
        SitePermission::ProtectedMedia,
        SitePermission::Images,
    ];

    /// Position in [`SitePermission::ALL`], the number the typed JNI call takes.
    pub fn from_index(i: u32) -> Option<SitePermission> {
        Self::ALL.get(i as usize).copied()
    }
}

/// A site's choice for one permission; stored as 0, 1, 2.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum PermissionState {
    /// Follows the default in `Settings`, or asks (camera, microphone, location).
    #[default]
    Default,
    Allow,
    Block,
}

impl PermissionState {
    pub fn code(self) -> i64 {
        match self {
            PermissionState::Default => 0,
            PermissionState::Allow => 1,
            PermissionState::Block => 2,
        }
    }

    pub fn from_code(code: i64) -> PermissionState {
        match code {
            1 => PermissionState::Allow,
            2 => PermissionState::Block,
            _ => PermissionState::Default,
        }
    }
}

/// One row of `site_settings`, keyed by registrable domain (docs/02 §2.3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SiteSettings {
    pub host: String,
    pub adblock: bool,
    pub cosmetic: bool,
    pub javascript: PermissionState,
    pub popups: PermissionState,
    pub third_party_cookies: PermissionState,
    pub sound: PermissionState,
    pub camera: PermissionState,
    pub microphone: PermissionState,
    pub location: PermissionState,
    pub protected_media: PermissionState,
    /// "" (the browser's), desktop, iphone, android or custom:<text> (§5.2).
    #[serde(default)]
    pub user_agent: String,
    #[serde(default)]
    pub images: PermissionState,
}

impl SiteSettings {
    /// What a site without a row gets.
    pub fn new(host: &str) -> SiteSettings {
        SiteSettings {
            host: host.to_string(),
            adblock: true,
            cosmetic: true,
            javascript: PermissionState::Default,
            popups: PermissionState::Default,
            third_party_cookies: PermissionState::Default,
            sound: PermissionState::Default,
            camera: PermissionState::Default,
            microphone: PermissionState::Default,
            location: PermissionState::Default,
            protected_media: PermissionState::Default,
            user_agent: String::new(),
            images: PermissionState::Default,
        }
    }

    pub fn get(&self, p: SitePermission) -> PermissionState {
        match p {
            SitePermission::Javascript => self.javascript,
            SitePermission::Popups => self.popups,
            SitePermission::ThirdPartyCookies => self.third_party_cookies,
            SitePermission::Sound => self.sound,
            SitePermission::Camera => self.camera,
            SitePermission::Microphone => self.microphone,
            SitePermission::Location => self.location,
            SitePermission::ProtectedMedia => self.protected_media,
            SitePermission::Images => self.images,
        }
    }

    pub fn set(&mut self, p: SitePermission, state: PermissionState) {
        let slot = match p {
            SitePermission::Javascript => &mut self.javascript,
            SitePermission::Popups => &mut self.popups,
            SitePermission::ThirdPartyCookies => &mut self.third_party_cookies,
            SitePermission::Sound => &mut self.sound,
            SitePermission::Camera => &mut self.camera,
            SitePermission::Microphone => &mut self.microphone,
            SitePermission::Location => &mut self.location,
            SitePermission::ProtectedMedia => &mut self.protected_media,
            SitePermission::Images => &mut self.images,
        };
        *slot = state;
    }

    /// Nothing differs from a site without a row.
    pub fn is_default(&self) -> bool {
        *self == SiteSettings::new(&self.host)
    }
}
