//! Services (use cases) and the process-wide context built by `init` (docs/01 §6.2).

pub mod adblock;
pub mod backup;
pub mod bookmarks;
pub mod capture;
pub mod downloads;
pub mod filters;
pub mod history;
pub mod my_filters;
pub mod omnibox;
pub mod procedural;
pub mod profiles;
pub mod session;
pub mod settings;
pub mod sites;
pub mod speech;
pub mod stats;
pub mod user_scripts;

use std::path::PathBuf;
use std::sync::{Arc, OnceLock};
use std::thread;
use std::time::Duration;

use arc_swap::ArcSwap;
use parking_lot::Mutex;

use crate::domain::error::{DomainError, Result};
use crate::domain::model::{CoreConfig, FilterPreset, InitResult, Settings};
use crate::infra::fs::FsFilterStore;
use crate::infra::sqlite::{Db, SCHEMA_VERSION};

pub const API_VERSION: u32 = 1;

pub struct AppContext {
    pub config: CoreConfig,
    pub adblock: Arc<adblock::AdblockService>,
    pub filters: filters::FilterService,
    pub my_filters: my_filters::MyFiltersService,
    pub settings: settings::SettingsService,
    pub scripts: user_scripts::UserScriptService,
    pub stats: Arc<stats::StatsService>,
    /// The main database: shared data, the profile registry, and Main's own data.
    db: Arc<Db>,
    active: ArcSwap<profiles::ProfileData>,
    /// One change of profile at a time, and no session save in the middle of one.
    switching: Mutex<()>,
    /// Profiles left that are still closing, each on a thread of its own (`profiles.rs`).
    closing: Mutex<Vec<thread::JoinHandle<()>>>,
    first_run: bool,
}

static CTX: OnceLock<AppContext> = OnceLock::new();

pub fn ctx() -> Result<&'static AppContext> {
    CTX.get()
        .ok_or_else(|| DomainError::Storage("core not initialized".into()))
}

pub fn is_initialized() -> bool {
    CTX.get().is_some()
}

/// Opens storage and wires the services. Idempotent: a Flutter hot restart calls it again and
/// gets the same context. Does not load the engine (docs/01 §5.1).
pub fn init(config: CoreConfig) -> Result<InitResult> {
    if let Some(c) = CTX.get() {
        return c.init_result();
    }
    crate::infra::panic_log::install(std::path::Path::new(&config.data_dir));
    let built = AppContext::build(config)?;
    let ctx = match CTX.set(built) {
        Ok(()) => CTX.get().expect("just set"),
        Err(_) => CTX.get().expect("set by a concurrent init"),
    };
    ctx.start_background();
    ctx.init_result()
}

impl AppContext {
    /// Builds a context without registering it globally (tests use this directly).
    pub fn build(config: CoreConfig) -> Result<AppContext> {
        std::fs::create_dir_all(&config.data_dir)?;
        let db = Arc::new(Db::open(&PathBuf::from(&config.data_dir).join("ct.db"))?);
        let store = Arc::new(FsFilterStore::new(&config.data_dir));

        let preset = FilterPreset::for_ram(config.total_ram_mb);
        let defaults = Settings {
            filter_preset: preset.key().into(),
            ..Settings::default()
        };
        let settings = settings::SettingsService::new(db.clone(), defaults)?;

        let stats = Arc::new(stats::StatsService::new(
            db.clone(),
            config.utc_offset_minutes,
        ));
        let adblock = Arc::new(adblock::AdblockService::new(stats.clone()));
        let s = settings.get();
        adblock.set_enabled(s.adblock, s.cosmetic);
        let active = profiles::at_start(&db, &config.data_dir, config.utc_offset_minutes)?;
        adblock.set_allowlist(active.sites.disabled().into_iter().collect());

        let my_filters = my_filters::MyFiltersService::new(store.clone(), adblock.clone());
        let filters = filters::FilterService::new(db.clone(), store, adblock.clone());
        let first_run = filters.sync_catalog(preset, &config.locale, &config.country)?;

        Ok(AppContext {
            adblock,
            filters,
            my_filters,
            settings,
            scripts: user_scripts::UserScriptService::new(db.clone())?,
            stats,
            config,
            db,
            active: ArcSwap::from_pointee(active),
            switching: Mutex::new(()),
            closing: Mutex::new(Vec::new()),
            first_run,
        })
    }

    fn init_result(&self) -> Result<InitResult> {
        Ok(InitResult {
            api_version: API_VERSION,
            schema_version: SCHEMA_VERSION,
            engine_cached: self.filters.engine_cached()?,
            first_run: self.first_run,
        })
    }

    /// Stats flush every 5 s; history purge once per process start, after a minute. The public
    /// suffix list is read now, off the UI thread that classifies omnibox input (1–2 ms on a
    /// desktop, docs/09 §8.4).
    fn start_background(&'static self) {
        let _ = thread::Builder::new().name("ct-psl".into()).spawn(|| {
            let _ = crate::domain::psl::parse("example.com");
        });
        let _ = thread::Builder::new()
            .name("ct-stats".into())
            .spawn(move || loop {
                thread::sleep(Duration::from_secs(5));
                if let Err(e) = self.stats.flush() {
                    log::warn!("stats flush: {e}");
                }
            });
        let _ = thread::Builder::new()
            .name("ct-purge".into())
            .spawn(move || {
                thread::sleep(Duration::from_secs(60));
                if let Err(e) = self.profile().history.purge() {
                    log::warn!("history purge: {e}");
                }
            });
    }

    /// Writes queued history and statistics (app going to background).
    pub fn flush(&self) -> Result<()> {
        self.profile().history.flush()?;
        self.stats.flush()
    }
}
