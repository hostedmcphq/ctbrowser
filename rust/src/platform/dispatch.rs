//! One JSON door to every `api` function that is not on a hot path (ADR-25, docs/03 §1).
//! Platform wrappers (JNI on Android, C ABI on Apple) pass a method name and a JSON object of
//! arguments named as in Rust, and get `{"ok": value}` or `{"err": {"kind", "message"}}` back.
//! Pure Rust, so `rust/tests/dispatch.rs` exercises it without a JVM.

use std::panic::{catch_unwind, AssertUnwindSafe};

use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::{json, Value};

use crate::api::dto::CtError;
use crate::api::{
    adblock, backup, bookmarks, capture, downloads, filters, history, init, omnibox, profiles,
    reader, scripts, settings, sites,
};

/// Runs `method` with `args` (a JSON object). Never panics: a panic inside the core comes back
/// as `{"err": {"kind": "Panic"}}`.
pub fn call(method: &str, args: &str) -> String {
    let outcome = catch_unwind(AssertUnwindSafe(|| {
        let args: Value = if args.trim().is_empty() {
            Value::Object(Default::default())
        } else {
            serde_json::from_str(args)
                .map_err(|e| CtError::InvalidInput(format!("arguments: {e}")))?
        };
        route(method, &args)
    }));
    let value = match outcome {
        Ok(Ok(v)) => json!({ "ok": v }),
        Ok(Err(e)) => json!({ "err": { "kind": kind(&e), "message": e.to_string() } }),
        Err(_) => {
            log::error!("panic in {method}");
            json!({ "err": { "kind": "Panic", "message": format!("panic in {method}") } })
        }
    };
    value.to_string()
}

/// `CtError` variant name, the `kind` Kotlin maps to a message (docs/03 §3).
pub fn kind(e: &CtError) -> &'static str {
    match e {
        CtError::NotInitialized => "NotInitialized",
        CtError::Storage(_) => "Storage",
        CtError::InvalidInput(_) => "InvalidInput",
        CtError::FilterRejected(_) => "FilterRejected",
        CtError::Engine(_) => "Engine",
    }
}

/// Argument `name` of the call; a missing key reads as null, so `Option` arguments may be left out.
fn arg<T: DeserializeOwned>(args: &Value, name: &str) -> Result<T, CtError> {
    serde_json::from_value(args.get(name).cloned().unwrap_or(Value::Null))
        .map_err(|e| CtError::InvalidInput(format!("{name}: {e}")))
}

fn out<T: Serialize>(v: T) -> Result<Value, CtError> {
    serde_json::to_value(v).map_err(|e| CtError::InvalidInput(format!("result: {e}")))
}

/// Every method callable through the dispatcher, for the contract test.
pub const METHODS: &[&str] = &[
    "init.flush",
    "adblock.loadEngine",
    "adblock.engineStatus",
    "adblock.checkRequest",
    "adblock.checkNavigation",
    "adblock.checkPopup",
    "adblock.cosmeticForUrl",
    "adblock.hostScript",
    "adblock.proceduralRunner",
    "adblock.hiddenSelectors",
    "adblock.tabStats",
    "adblock.tabRequests",
    "adblock.resetTabStats",
    "adblock.setSiteEnabled",
    "adblock.isSiteEnabled",
    "adblock.statsSummary",
    "adblock.countHeld",
    "adblock.contentRules",
    "adblock.myFilters",
    "adblock.setMyFilters",
    "adblock.addMyFilter",
    "adblock.removeMyFilter",
    "filters.listFilters",
    "filters.planUpdate",
    "filters.applyList",
    "filters.applyInclude",
    "filters.rebuildEngine",
    "filters.setPreset",
    "filters.setListEnabled",
    "filters.addCustomList",
    "history.recordVisit",
    "history.updateTitle",
    "history.listHistory",
    "history.searchHistory",
    "history.topSites",
    "history.deleteHistory",
    "history.deleteHistoryForUrl",
    "history.deleteHistoryForHost",
    "history.clearHistory",
    "bookmarks.listChildren",
    "bookmarks.addBookmark",
    "bookmarks.addFolder",
    "bookmarks.updateBookmark",
    "bookmarks.moveBookmark",
    "bookmarks.deleteBookmark",
    "bookmarks.isBookmarked",
    "bookmarks.findBookmark",
    "bookmarks.listFolders",
    "bookmarks.exportHtml",
    "bookmarks.importHtml",
    "bookmarks.addToReadingList",
    "bookmarks.listReadingList",
    "bookmarks.setRead",
    "backup.create",
    "backup.restore",
    "omnibox.classifyInput",
    "omnibox.searchUrl",
    "omnibox.localSuggestions",
    "omnibox.suggestRequestUrl",
    "omnibox.displayUrl",
    "omnibox.parseRemoteSuggestions",
    "omnibox.cleanLink",
    "omnibox.engineAddress",
    "downloads.suggestFileName",
    "downloads.createDownload",
    "downloads.updateDownloadStatus",
    "downloads.listDownloads",
    "downloads.renameDownload",
    "downloads.deleteDownload",
    "reader.speechChunks",
    "capture.plan",
    "capture.scripts",
    "scripts.list",
    "scripts.save",
    "scripts.setEnabled",
    "scripts.delete",
    "scripts.forUrl",
    "scripts.allEnabled",
    "sites.getSiteSettings",
    "sites.setSitePermission",
    "sites.listSiteSettings",
    "sites.resetSiteSettings",
    "sites.resetAllSiteSettings",
    "sites.sitePermission",
    "sites.setSiteUserAgent",
    "sites.userAgentPresets",
    "settings.getSettings",
    "settings.saveSettings",
    "settings.savesData",
    "settings.videoScript",
    "settings.saveSession",
    "settings.loadSession",
    "profiles.list",
    "profiles.create",
    "profiles.update",
    "profiles.switch",
    "profiles.delete",
    "profiles.clearOthers",
];

fn route(method: &str, a: &Value) -> Result<Value, CtError> {
    match method {
        "init.flush" => out(init::flush()?),

        "adblock.loadEngine" => out(adblock::load_engine()?),
        "adblock.engineStatus" => out(adblock::engine_status()),
        "adblock.checkRequest" => out(adblock::check_request(arg(a, "req")?)),
        "adblock.checkNavigation" => out(adblock::check_navigation(arg(a, "url")?)),
        "adblock.checkPopup" => out(adblock::check_popup(
            arg(a, "url")?,
            arg(a, "opener")?,
            arg(a, "tab_id")?,
        )),
        "adblock.cosmeticForUrl" => out(adblock::cosmetic_for_url(arg(a, "url")?)),
        "adblock.hostScript" => out(adblock::host_script(arg(a, "url")?)),
        "adblock.proceduralRunner" => out(adblock::procedural_runner()),
        "adblock.contentRules" => out(adblock::content_rules(arg(a, "dir")?, arg(a, "force")?)?),
        "adblock.hiddenSelectors" => out(adblock::hidden_selectors(
            arg(a, "url")?,
            arg(a, "classes")?,
            arg(a, "ids")?,
        )),
        "adblock.tabStats" => out(adblock::tab_stats(arg(a, "tab_id")?)),
        "adblock.tabRequests" => out(adblock::tab_requests(
            arg(a, "tab_id")?,
            arg(a, "page_url")?,
        )),
        "adblock.resetTabStats" => {
            adblock::reset_tab_stats(arg(a, "tab_id")?);
            out(())
        }
        "adblock.setSiteEnabled" => out(adblock::set_site_enabled(
            arg(a, "url_or_host")?,
            arg(a, "enabled")?,
        )?),
        "adblock.isSiteEnabled" => out(adblock::is_site_enabled(arg(a, "url_or_host")?)),
        "adblock.statsSummary" => out(adblock::stats_summary(arg(a, "days")?)?),
        "adblock.countHeld" => {
            adblock::count_held(arg(a, "count")?);
            out(())
        }
        "adblock.myFilters" => out(adblock::my_filters()?),
        "adblock.setMyFilters" => out(adblock::set_my_filters(arg(a, "text")?)?),
        "adblock.addMyFilter" => out(adblock::add_my_filter(arg(a, "rule")?)?),
        "adblock.removeMyFilter" => out(adblock::remove_my_filter(arg(a, "rule")?)?),

        "filters.listFilters" => out(filters::list_filters()?),
        "filters.planUpdate" => out(filters::plan_update(
            arg(a, "force")?,
            arg::<Option<bool>>(a, "metered")?.unwrap_or(false),
        )?),
        "filters.applyList" => out(filters::apply_list(
            arg(a, "id")?,
            arg(a, "status")?,
            arg(a, "body")?,
            arg(a, "etag")?,
            arg(a, "last_modified")?,
        )?),
        "filters.applyInclude" => out(filters::apply_include(
            arg(a, "id")?,
            arg(a, "url")?,
            arg(a, "body")?,
        )?),
        "filters.rebuildEngine" => out(filters::rebuild_engine()?),
        "filters.setPreset" => out(filters::set_preset(arg(a, "preset")?)?),
        "filters.setListEnabled" => out(filters::set_list_enabled(
            arg(a, "id")?,
            arg(a, "enabled")?,
        )?),
        "filters.addCustomList" => out(filters::add_custom_list(arg(a, "url")?)?),

        "history.recordVisit" => out(history::record_visit(
            arg(a, "url")?,
            arg(a, "title")?,
            arg(a, "transition")?,
            arg(a, "incognito")?,
        )?),
        "history.updateTitle" => out(history::update_title(arg(a, "url")?, arg(a, "title")?)?),
        "history.listHistory" => out(history::list_history(
            arg(a, "before_ms")?,
            arg(a, "limit")?,
        )?),
        "history.searchHistory" => {
            out(history::search_history(arg(a, "query")?, arg(a, "limit")?)?)
        }
        "history.topSites" => out(history::top_sites(arg(a, "limit")?)?),
        "history.deleteHistory" => out(history::delete_history(arg(a, "ids")?)?),
        "history.deleteHistoryForUrl" => out(history::delete_history_for_url(arg(a, "url")?)?),
        "history.deleteHistoryForHost" => out(history::delete_history_for_host(arg(a, "host")?)?),
        "history.clearHistory" => out(history::clear_history(arg(a, "range")?)?),

        "bookmarks.listChildren" => out(bookmarks::list_children(arg(a, "parent_id")?)?),
        "bookmarks.addBookmark" => out(bookmarks::add_bookmark(
            arg(a, "parent_id")?,
            arg(a, "url")?,
            arg(a, "title")?,
        )?),
        "bookmarks.addFolder" => out(bookmarks::add_folder(
            arg(a, "parent_id")?,
            arg(a, "title")?,
        )?),
        "bookmarks.updateBookmark" => out(bookmarks::update_bookmark(
            arg(a, "id")?,
            arg(a, "title")?,
            arg(a, "url")?,
        )?),
        "bookmarks.moveBookmark" => out(bookmarks::move_bookmark(
            arg(a, "id")?,
            arg(a, "new_parent")?,
            arg(a, "new_index")?,
        )?),
        "bookmarks.deleteBookmark" => out(bookmarks::delete_bookmark(arg(a, "id")?)?),
        "bookmarks.isBookmarked" => out(bookmarks::is_bookmarked(arg(a, "url")?)),
        "bookmarks.findBookmark" => out(bookmarks::find_bookmark(arg(a, "url")?)?),
        "bookmarks.listFolders" => out(bookmarks::list_folders()?),
        "bookmarks.addToReadingList" => out(bookmarks::add_to_reading_list(
            arg(a, "url")?,
            arg(a, "title")?,
        )?),
        "bookmarks.listReadingList" => out(bookmarks::list_reading_list()?),
        "bookmarks.setRead" => out(bookmarks::set_read(arg(a, "id")?, arg(a, "read")?)?),
        "bookmarks.exportHtml" => out(bookmarks::export_html()?),
        "bookmarks.importHtml" => out(bookmarks::import_html(arg(a, "html")?)?),

        "backup.create" => out(backup::create(arg(a, "password")?)?),
        "backup.restore" => out(backup::restore(arg(a, "file")?, arg(a, "password")?)?),

        "omnibox.classifyInput" => out(omnibox::classify_input(arg(a, "text")?)),
        "omnibox.searchUrl" => out(omnibox::search_url(arg(a, "text")?)),
        "omnibox.localSuggestions" => out(omnibox::local_suggestions(
            arg(a, "text")?,
            arg(a, "limit")?,
        )?),
        "omnibox.suggestRequestUrl" => out(omnibox::suggest_request_url(arg(a, "text")?)),
        "omnibox.displayUrl" => out(omnibox::display_url(arg(a, "url")?)),
        "omnibox.engineAddress" => out(omnibox::engine_address(arg(a, "text")?)),
        "omnibox.cleanLink" => out(omnibox::clean_link(arg(a, "link")?)),
        "omnibox.parseRemoteSuggestions" => out(omnibox::parse_remote_suggestions(arg(a, "body")?)),

        "downloads.suggestFileName" => out(downloads::suggest_file_name(
            arg(a, "url")?,
            arg(a, "content_disposition")?,
            arg(a, "mime")?,
        )),
        "downloads.createDownload" => out(downloads::create_download(
            arg(a, "url")?,
            arg(a, "file_name")?,
            arg(a, "mime")?,
            arg(a, "system_id")?,
            arg(a, "incognito")?,
            arg(a, "profile")?,
        )?),
        "downloads.updateDownloadStatus" => out(downloads::update_download_status(
            arg(a, "id")?,
            arg(a, "status")?,
            arg(a, "total")?,
            arg(a, "local_uri")?,
            arg(a, "profile")?,
        )?),
        "downloads.listDownloads" => out(downloads::list_downloads(arg(a, "profile")?)?),
        "downloads.renameDownload" => out(downloads::rename_download(
            arg(a, "id")?,
            arg(a, "file_name")?,
            arg(a, "profile")?,
        )?),
        "downloads.deleteDownload" => out(downloads::delete_download(arg(a, "id")?)?),

        "reader.speechChunks" => out(reader::speech_chunks(arg(a, "html")?)?),

        "capture.plan" => out(capture::plan(
            arg(a, "width")?,
            arg(a, "height")?,
            arg(a, "density")?,
            arg(a, "max_pixels")?,
            arg(a, "max_side")?,
        )),
        "capture.scripts" => out(capture::scripts()),
        "scripts.list" => out(scripts::list()?),
        "scripts.save" => out(scripts::save(
            arg(a, "id")?,
            arg(a, "source")?,
            arg(a, "enabled")?,
        )?),
        "scripts.setEnabled" => out(scripts::set_enabled(arg(a, "id")?, arg(a, "enabled")?)?),
        "scripts.delete" => out(scripts::delete(arg(a, "id")?)?),
        "scripts.forUrl" => out(scripts::for_url(arg(a, "url")?)?),
        "scripts.allEnabled" => out(scripts::all_enabled()?),
        "sites.getSiteSettings" => out(sites::get_site_settings(arg(a, "url_or_host")?)?),
        "sites.setSitePermission" => out(sites::set_site_permission(
            arg(a, "url_or_host")?,
            arg(a, "permission")?,
            arg(a, "state")?,
        )?),
        "sites.listSiteSettings" => out(sites::list_site_settings()?),
        "sites.setSiteUserAgent" => out(sites::set_site_user_agent(
            arg(a, "url_or_host")?,
            arg(a, "value")?,
        )?),
        "sites.userAgentPresets" => out(sites::user_agent_presets()),
        "sites.resetSiteSettings" => out(sites::reset_site_settings(arg(a, "url_or_host")?)?),
        "sites.resetAllSiteSettings" => out(sites::reset_all_site_settings()?),
        "sites.sitePermission" => out(sites::site_permission(
            arg(a, "url")?,
            arg(a, "permission")?,
        )),

        "settings.getSettings" => out(settings::get_settings()?),
        "settings.saveSettings" => out(settings::save_settings(arg(a, "settings")?)?),
        "settings.savesData" => out(settings::saves_data(arg(a, "metered")?, arg(a, "url")?)),
        "settings.videoScript" => out(settings::video_script()),
        "settings.saveSession" => out(settings::save_session(
            arg(a, "session")?,
            arg(a, "profile")?,
        )?),
        "settings.loadSession" => out(settings::load_session()?),

        "profiles.list" => out(profiles::list()?),
        "profiles.create" => out(profiles::create(
            arg(a, "id")?,
            arg(a, "name")?,
            arg(a, "color")?,
        )?),
        "profiles.update" => out(profiles::update(
            arg(a, "id")?,
            arg(a, "name")?,
            arg(a, "color")?,
        )?),
        "profiles.switch" => out(profiles::switch(arg(a, "id")?)?),
        "profiles.delete" => out(profiles::delete(arg(a, "id")?)?),
        "profiles.clearOthers" => out(profiles::clear_others(arg(a, "types")?)?),

        _ => Err(CtError::InvalidInput(format!("unknown method {method}"))),
    }
}
