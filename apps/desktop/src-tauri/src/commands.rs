//! The chrome's commands (chrome-only by permission, ADR-31). Async, because on Windows a webview
//! made from a synchronous command deadlocks; the work itself runs on the main thread.
use std::time::Duration;

use tauri::{AppHandle, Manager, Webview};

use crate::main_thread::on_main;
use crate::tabs::{Snapshot, Tabs};
use crate::{Shell, window};

/// The window of the chrome that called.
fn window_of(webview: &Webview) -> Result<u32, String> {
    window::number(webview.label()).ok_or_else(|| format!("not a chrome: {}", webview.label()))
}

/// A core call from the chrome. A saved setting is applied at once (`crate::settings_applied`):
/// sync commands run on the main thread.
#[tauri::command]
pub fn ct_call(app: AppHandle, method: String, args: String) -> String {
    let answer = ct_core::platform::dispatch::call(&method, &args);
    if method == "settings.saveSettings" && answer.starts_with("{\"ok\"") {
        crate::settings_applied(&app);
    }
    if changes_bookmarks(&method) && answer.starts_with("{\"ok\"") {
        bookmarks_changed(&app);
    }
    answer
}

/// Whether core call `method` changes the bookmarks (the bookmarks bar draws again).
fn changes_bookmarks(method: &str) -> bool {
    method.strip_prefix("bookmarks.").is_some_and(|m| {
        matches!(
            m,
            "addBookmark"
                | "addFolder"
                | "updateBookmark"
                | "moveBookmark"
                | "deleteBookmark"
                | "importHtml"
                | "addToReadingList"
                | "setRead"
        )
    })
}

/// The bookmarks changed: every window's bookmarks bar draws again.
pub fn bookmarks_changed(app: &AppHandle) {
    for w in app.state::<Tabs>().windows() {
        let _ = tauri::Emitter::emit_to(
            app,
            tauri::EventTarget::webview(crate::window::chrome(w)),
            "bookmarks-changed",
            (),
        );
    }
}

/// The omnibox's reader icon: simplified view on or off for tab `id` (P2 Task 10).
#[tauri::command]
pub async fn tab_reader(app: AppHandle, id: u32) -> Result<(), String> {
    on_main(&app, move |a| a.state::<Tabs>().toggle_reader(a, id))?
}

/// What read aloud speaks: tab `id`'s article in simplified view as the core's chunks, title first.
#[derive(serde::Serialize)]
pub struct Speech {
    pub chunks: Vec<String>,
    pub lang: String,
}

/// Read aloud in simplified view (docs/superpowers/specs/2026-12-19-five-features-design.md §1).
#[tauri::command]
pub async fn reader_speech(app: AppHandle, id: u32) -> Result<Speech, String> {
    let article = on_main(&app, move |a| a.state::<Tabs>().reading_article(id))?
        .ok_or("not in simplified view")?;
    let title = article.title.trim().to_string();
    let mut chunks: Vec<String> = Some(title).filter(|t| !t.is_empty()).into_iter().collect();
    chunks.extend(ct_core::api::reader::speech_chunks(article.html).map_err(|e| format!("{e:?}"))?);
    Ok(Speech {
        chunks,
        lang: article.lang,
    })
}

/// What the View page source screen in tab `id` shows: its page fetched again (source.rs), off the
/// main thread, with the cookies of the tab it came from.
#[tauri::command]
pub async fn page_source(app: AppHandle, id: u32) -> Result<crate::fetch::Source, String> {
    let (url, webview) = on_main(&app, move |a| {
        let tabs = a.state::<Tabs>();
        let tab = tabs.tab(id)?;
        let (root, page) = crate::screens::parse(&tab.url)?;
        (root == "source").then(|| (page, tabs.source_webview(a, id)))
    })?
    .ok_or("not a source tab")?;
    tauri::async_runtime::spawn_blocking(move || crate::source::fetch(webview.as_ref(), &url))
        .await
        .map_err(|e| e.to_string())?
}

/// The site panel's Privacy report: the report of tab `id`'s page, in a tab after it.
#[tauri::command]
pub async fn privacy_open(app: AppHandle, id: u32) -> Result<(), String> {
    on_main(&app, move |a| {
        a.state::<Tabs>().open_report(a, id).map(|_| ())
    })?
}

/// A privacy report tab with its webviews.
struct ReportViews {
    report: crate::tabs::ReportTab,
    /// The one whose cookie jar is the report's site's.
    jar: Option<Webview>,
    /// The page's, while the tab the report came from still shows it.
    page: Option<Webview>,
    /// That tab's, while it shows a page of the report's origin.
    site: Option<Webview>,
}

fn report_tab(app: &AppHandle, id: u32) -> Result<ReportViews, String> {
    on_main(app, move |a| {
        let tabs = a.state::<Tabs>();
        let report = tabs.report_tab(id)?;
        let view = |tab: Option<u32>| tab.and_then(|t| a.get_webview(&crate::tabs::label(t)));
        Some(ReportViews {
            jar: tabs.source_webview(a, id),
            page: view(report.opener),
            site: view(report.site),
            report,
        })
    })?
    .ok_or_else(|| "not a privacy report".to_string())
}

/// What the privacy report in tab `id` shows (report.rs): the requests it took down when it
/// opened and its site's cookies as they are now.
#[tauri::command]
pub async fn privacy_report(app: AppHandle, id: u32) -> Result<crate::report::Report, String> {
    let ReportViews { report, jar, .. } = report_tab(&app, id)?;
    tauri::async_runtime::spawn_blocking(move || crate::report::Report {
        cookies: crate::report::cookies(jar.as_ref(), &report.page),
        site: report.page,
        requests: report.requests,
        same_page: report.opener.is_some(),
    })
    .await
    .map_err(|e| e.to_string())
}

/// What the report's page keeps in the browser; None once the tab it came from shows another
/// page, or when the page does not answer.
#[tauri::command]
pub async fn privacy_storage(
    app: AppHandle,
    id: u32,
) -> Result<Option<crate::report::Storage>, String> {
    let Some(page) = report_tab(&app, id)?.page else {
        return Ok(None);
    };
    tauri::async_runtime::spawn_blocking(move || crate::report::read_storage(&page))
        .await
        .map_err(|e| e.to_string())
}

/// The report's deletes: a cookie, every cookie, a stored item, or all the site keeps (Android
/// SiteData.delete: the cookies its page sees, and its storage while the tab the report came
/// from shows a page of that origin, which then loads again as after the site panel's Delete).
/// Cookies go from the report's own site even when its page is gone.
#[tauri::command]
pub async fn privacy_delete(
    app: AppHandle,
    id: u32,
    what: crate::report::Delete,
) -> Result<(), String> {
    use crate::report::Delete;
    let ReportViews {
        report,
        jar,
        page,
        site,
    } = report_tab(&app, id)?;
    let shown = report.site;
    // Then the site's pages drop their own copy of those cookies.
    let page_url = report.page.clone();
    let forgetter = app.clone();
    let cookies = |name: Option<String>| async move {
        let Some(jar) = jar else {
            return Ok(());
        };
        let site = page_url.clone();
        let gone = tauri::async_runtime::spawn_blocking(move || {
            crate::report::delete_cookies(&jar, &site, name.as_deref())
        })
        .await
        .map_err(|e| e.to_string())?;
        let host = crate::web_host(&page_url).unwrap_or_default();
        on_main(&forgetter, move |a| {
            a.state::<Tabs>().forget_cookies(a, id, &host, &gone)
        })
    };
    match what {
        Delete::Cookie { name } => cookies(Some(name)).await,
        Delete::Cookies => cookies(None).await,
        Delete::Item { kind, key } => match page {
            Some(page) => crate::engine::run(&page, crate::report::delete_js(kind, &key)),
            None => Ok(()),
        },
        Delete::SiteData => {
            if let Some(site) = &site {
                let _ = crate::engine::run(site, crate::site_info::CLEAR_STORAGE);
            }
            cookies(None).await?;
            if let Some(tab) = shown {
                on_main(&app, move |a| a.state::<Tabs>().reload(a, tab))??;
            }
            Ok(())
        }
    }
}

/// Copy all on the source screen: `text` goes to the clipboard (clipboard.rs records it in e2e).
#[tauri::command]
pub async fn copy_text(app: AppHandle, text: String) -> Result<(), String> {
    on_main(&app, move |_| crate::clipboard::set_text(&text))
}

/// The Share diagnostics report (P4 Task 15), with report `page` of Report a broken site on top when
/// given, its address `full` or its site alone. Reads the core and files, so off the main thread.
#[tauri::command]
pub async fn diagnostics_report(
    app: AppHandle,
    page: Option<u32>,
    full: bool,
) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let rest = crate::diagnostics::report(&app);
        match page.and_then(|n| crate::diagnostics::page_lines(n, full)) {
            Some(lines) => format!("{lines}\n\n{rest}"),
            None => rest,
        }
    })
    .await
    .map_err(|e| e.to_string())
}

/// Shares the report the screen shows, as text.
#[tauri::command]
pub async fn diagnostics_share(
    app: AppHandle,
    webview: Webview,
    text: String,
) -> Result<(), String> {
    let w = window_of(&webview)?;
    let subject = crate::i18n::tr("diagnostics_subject");
    on_main(&app, move |a| {
        crate::share::share(
            a,
            w,
            vec![crate::share::ShareItem::Text { text, subject }],
            None,
        )
    })
}

/// Share tab `id`'s page (the "This page" card).
#[tauri::command]
pub async fn page_share(app: AppHandle, webview: Webview, id: u32) -> Result<(), String> {
    let w = window_of(&webview)?;
    on_main(&app, move |a| crate::menu::share_tab(a, w, id))
}

/// A bookmarks bar item's right-click menu (`id` is a top-level bookmark or folder).
#[tauri::command]
pub async fn bookmarks_bar_context(
    app: AppHandle,
    webview: Webview,
    id: i64,
) -> Result<(), String> {
    let w = window_of(&webview)?;
    on_main(&app, move |a| {
        let node = ct_core::api::bookmarks::list_children(None)
            .map_err(|e| format!("{e:?}"))?
            .into_iter()
            .find(|n| n.id == id)
            .ok_or("no such bookmark")?;
        popup(&webview, crate::menu::bar_context_menu(a, w, &node))
    })?
}

/// A screen row's menu (Downloads, Bookmarks, History): the system's own, at the pointer; the
/// pick comes back as the `screen-menu` event with `key`.
#[tauri::command]
pub async fn screen_menu(
    app: AppHandle,
    webview: Webview,
    key: String,
    items: Vec<crate::menu::ScreenMenuItem>,
) -> Result<(), String> {
    let w = window_of(&webview)?;
    on_main(&app, move |a| {
        let menu = crate::menu::screen_menu(a, w, key, &items);
        if cfg!(feature = "e2e") {
            // e2e reads what the menu holds and picks for itself; nothing pops over the run.
            return menu.map(|_| ()).map_err(|e| e.to_string());
        }
        popup(&webview, menu)
    })?
}

/// The bookmarks bar's native menus (P1 Task 10): folder `folder`'s bookmarks, else the top-level
/// ones in `ids` (those that did not fit, in the bar's order).
#[tauri::command]
pub async fn bookmarks_bar_menu(
    app: AppHandle,
    webview: Webview,
    folder: Option<i64>,
    ids: Vec<i64>,
) -> Result<(), String> {
    on_main(&app, move |a| {
        let err = |e| format!("{e:?}");
        let nodes = match folder {
            Some(f) => ct_core::api::bookmarks::list_children(Some(f)).map_err(err)?,
            None => {
                let all = ct_core::api::bookmarks::list_children(None).map_err(err)?;
                ids.iter()
                    .filter_map(|id| all.iter().find(|n| n.id == *id).cloned())
                    .collect()
            }
        };
        popup(&webview, crate::menu::bar_menu(a, &nodes))
    })?
}

/// The app's text for the chrome (Task 1 of docs/superpowers/plans/2026-12-09-desktop-screens.md):
/// the locale, whether it reads right to left, and every string the desktop uses.
#[derive(serde::Serialize)]
pub struct Strings {
    locale: &'static str,
    rtl: bool,
    strings: std::collections::HashMap<String, String>,
}

#[tauri::command]
pub async fn strings() -> Strings {
    // An overlay asks as its page starts, maybe before the first chrome's `boot` loaded the
    // language: it waits for that rather than draw the keys.
    let _ =
        tauri::async_runtime::spawn_blocking(|| crate::i18n::wait_loaded(Duration::from_secs(10)))
            .await;
    let locale = crate::i18n::locale();
    Strings {
        locale,
        rtl: locale == "ar",
        strings: crate::i18n::strings(),
    }
}

/// What About shows: the app's version.
#[derive(serde::Serialize)]
pub struct AboutInfo {
    version: String,
}

#[tauri::command]
pub fn about_info(app: AppHandle) -> AboutInfo {
    AboutInfo {
        version: app.package_info().version.to_string(),
    }
}

/// A new page waits for the filters, at most 3 s (as iOS), so it does not load unfiltered.
fn wait_engine(app: &AppHandle) {
    for _ in 0..30 {
        if on_main(app, |a| a.state::<Shell>().engine.ready()).unwrap_or(true) {
            return;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

#[tauri::command]
pub async fn tab_open(
    app: AppHandle,
    webview: Webview,
    url: String,
    incognito: bool,
) -> Result<u32, String> {
    let w = window_of(&webview)?;
    wait_engine(&app);
    on_main(&app, move |a| a.state::<Tabs>().open(a, w, &url, incognito))?
}

/// The core's lists changed (Ad blocking screens): the engine loads the new set for the next pages.
#[tauri::command]
pub async fn adblock_refresh(app: AppHandle) -> Result<(), String> {
    let dir = crate::core::dir().ok_or("the core has not started")?;
    on_main(&app, move |a| a.state::<Shell>().engine.refresh(&dir))?
}

/// "Update lists now", a list turned on, a new level: the due lists (all enabled ones with
/// `force`) download; every window's chrome hears `filters-changed` when it ends.
#[tauri::command]
pub async fn filters_update(app: AppHandle, force: bool) -> Result<crate::updater::Report, String> {
    crate::updater::run(&app, force)
}

/// Whether a list update runs now (the Ad blocking screen shows "Updating lists").
#[tauri::command]
pub fn filters_updating() -> bool {
    crate::updater::running()
}

/// Clear browsing data of `profile`, the one on show when the person pressed the button: another one
/// that opened meanwhile keeps its own. History takes Recent tabs and the kept site icons along
/// (pages viewed too).
#[tauri::command]
pub async fn browsing_data_clear(
    app: AppHandle,
    profile: String,
    range: ct_core::domain::model::ClearRange,
    history: bool,
    cookies: bool,
    cache: bool,
) -> Result<(), String> {
    const LEFT: &str = "another profile is open";
    let all = range == ct_core::domain::model::ClearRange::All;
    let since = range.since(crate::tabs::now_ms()).max(0);
    if history {
        crate::profiles::while_active(&profile, || {
            crate::favicons::forget_since(since);
            ct_core::api::history::clear_history(range).map_err(|e| format!("{e:?}"))
        })
        .ok_or(LEFT)??;
        let of = profile.clone();
        let forgot = on_main(&app, move |a| {
            let same = crate::profiles::active_id() == of;
            if same {
                a.state::<Tabs>().forget_closed(a, since);
            }
            same
        })?;
        if !forgot {
            return Err(LEFT.into());
        }
    }
    if !cookies && !cache {
        return Ok(());
    }
    if crate::profiles::active_id() != profile {
        return Err(LEFT.into());
    }
    crate::site_data::clear(&app, &profile, (!all).then_some(since), cookies, cache)
}

/// The last bookmarks file written by Export, for the note's Show.
static EXPORTED: std::sync::Mutex<Option<std::path::PathBuf>> = std::sync::Mutex::new(None);

/// Export bookmarks: an HTML file in the downloads folder (as browsers exchange them); its path.
#[tauri::command]
pub async fn bookmarks_export(app: AppHandle) -> Result<String, String> {
    let html = ct_core::api::bookmarks::export_html().map_err(|e| format!("{e:?}"))?;
    let dir = crate::downloads::folder(&app).ok_or("no downloads folder")?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = crate::downloads::unique_path(&dir, "bookmarks.html", |p| p.exists());
    std::fs::write(&path, html).map_err(|e| e.to_string())?;
    *EXPORTED.lock().unwrap() = Some(path.clone());
    Ok(path.to_string_lossy().into_owned())
}

/// Back up: a file locked with `password` in the downloads folder (docs/09 §11.5); its path.
#[tauri::command]
pub async fn backup_create(app: AppHandle, password: String) -> Result<String, String> {
    let file = ct_core::api::backup::create(password).map_err(|e| format!("{e:?}"))?;
    let dir = crate::downloads::folder(&app).ok_or("no downloads folder")?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = crate::downloads::unique_path(&dir, "ctbrowser.ctbackup", |p| p.exists());
    std::fs::write(&path, file).map_err(|e| e.to_string())?;
    *EXPORTED.lock().unwrap() = Some(path.clone());
    Ok(path.to_string_lossy().into_owned())
}

/// Restore: puts back what `file` holds, then every window follows the settings and bookmarks.
/// An error, with nothing changed, for another password or file.
#[tauri::command]
pub async fn backup_restore(app: AppHandle, file: String, password: String) -> Result<(), String> {
    ct_core::api::backup::restore(file, password).map_err(|e| format!("{e:?}"))?;
    on_main(&app, |a| {
        crate::settings_applied(a);
        bookmarks_changed(a);
    })
}

/// The export note's Show: the exported file in its folder.
#[tauri::command]
pub async fn bookmarks_export_show() -> Result<(), String> {
    let path = EXPORTED.lock().unwrap().clone().ok_or("nothing exported")?;
    crate::downloads::reveal_path(&path)
}

/// Open on a download: a saved page in a tab of the asking window, else the default app.
#[tauri::command]
pub async fn download_open(app: AppHandle, webview: Webview, id: i64) -> Result<(), String> {
    let w = window_of(&webview)?;
    on_main(&app, move |a| crate::downloads::open(a, w, id))?
}

/// The Downloads screen's Remove from list, and Delete file with `delete_file`.
#[tauri::command]
pub async fn download_remove(id: i64, delete_file: bool) -> Result<(), String> {
    crate::wifi_wait::forget(id);
    crate::downloads::remove(id, delete_file)
}

/// The Downloads screen's Cancel on a file waiting for Wi-Fi (P4 Task 17).
#[tauri::command]
pub async fn download_cancel(id: i64) -> Result<(), String> {
    crate::wifi_wait::cancel(id)
}

/// The note's Cancel while a full-page screenshot is taken.
#[tauri::command]
pub async fn shot_cancel() {
    crate::page_shot::cancel();
}

/// The download note's Show: the file in its folder.
#[tauri::command]
pub async fn download_show(id: i64) -> Result<(), String> {
    crate::downloads::reveal(id)
}

/// Drag in the tab strip.
#[tauri::command]
pub async fn tab_move(app: AppHandle, id: u32, index: usize) -> Result<(), String> {
    on_main(&app, move |a| a.state::<Tabs>().move_tab(a, id, index))
}

#[tauri::command]
pub async fn tab_activate(app: AppHandle, id: u32) -> Result<(), String> {
    on_main(&app, move |a| a.state::<Tabs>().activate(a, id))
}

#[tauri::command]
pub async fn tab_close(app: AppHandle, id: u32) -> Result<(), String> {
    on_main(&app, move |a| {
        a.state::<Tabs>()
            .close_tabs(a, &[id], crate::undo::Closing::Tab)
    })?
}

/// The note's Undo after closing tabs (P4 Task 1).
#[tauri::command]
pub async fn tab_undo_close(app: AppHandle) -> Result<(), String> {
    on_main(&app, move |a| a.state::<Tabs>().undo_close(a).map(|_| ()))?
}

/// Close all tabs of the caller's window; one new tab page stays (P4 Task 1).
#[tauri::command]
pub async fn tabs_close_all(app: AppHandle, webview: Webview) -> Result<(), String> {
    let n = window_of(&webview)?;
    on_main(&app, move |a| {
        let tabs = a.state::<Tabs>();
        let ids: Vec<u32> = tabs.snapshot(n).tabs.iter().map(|t| t.id).collect();
        tabs.close_tabs(a, &ids, crate::undo::Closing::All)
    })?
}

#[tauri::command]
pub async fn tab_navigate(app: AppHandle, id: u32, input: String) -> Result<(), String> {
    on_main(&app, move |a| a.state::<Tabs>().navigate(a, id, &input))?
}

#[tauri::command]
pub async fn tab_back(app: AppHandle, id: u32) -> Result<(), String> {
    on_main(&app, move |a| a.state::<Tabs>().back(a, id))?
}

#[tauri::command]
pub async fn tab_forward(app: AppHandle, id: u32) -> Result<(), String> {
    on_main(&app, move |a| a.state::<Tabs>().forward(a, id))?
}

#[tauri::command]
pub async fn tab_reload(app: AppHandle, id: u32) -> Result<(), String> {
    on_main(&app, move |a| a.state::<Tabs>().reload(a, id))?
}

/// What the first window opens when it has no tab (screens::first_page).
#[tauri::command]
pub fn first_url() -> String {
    let done = ct_core::api::settings::get_settings().is_ok_and(|s| s.onboarding_done);
    #[cfg(feature = "e2e")]
    let mode = std::env::var("CT_DESKTOP_CHECK").ok();
    #[cfg(not(feature = "e2e"))]
    let mode: Option<String> = None;
    crate::screens::first_page(done, mode.as_deref()).to_string()
}

/// Unlock incognito tabs (the cover's button): Touch ID or the login password.
#[tauri::command]
pub async fn incognito_unlock(app: AppHandle) -> Result<bool, String> {
    crate::incognito_lock::unlock(&app).await
}

/// The new tab page in tab `id` (Welcome's Start browsing).
#[tauri::command]
pub async fn tab_blank(app: AppHandle, id: u32) -> Result<(), String> {
    on_main(&app, move |a| a.state::<Tabs>().show_new_tab_page(a, id))?
}

/// The toolbar's ⌂: the homepage, or the new tab page (Settings › Tabs and browsing › Homepage).
#[tauri::command]
pub async fn tab_home(app: AppHandle, id: u32) -> Result<(), String> {
    on_main(&app, move |a| a.state::<Tabs>().go_home(a, id))?
}

/// A homepage as Settings keeps it: blank is the new tab page; else only an http(s) address.
pub fn homepage_value(input: &str) -> Result<String, String> {
    let typed = input.trim();
    if typed.is_empty() {
        return Ok(String::new());
    }
    if !(typed.starts_with("http://") || typed.starts_with("https://")) {
        return Err(format!("{typed}: not a web address"));
    }
    ct_core::domain::url::normalize(typed)
        .filter(|home| home.len() <= 2048)
        .ok_or_else(|| format!("{typed}: not a web address"))
}

/// Whether voice search works here (voice.rs): the omnibox, the new tab page, the toolbar button
/// and Settings offer it only then.
#[tauri::command]
pub fn voice_available() -> bool {
    crate::voice::available()
}

/// Voice search for the asking window: what is heard comes back as `voice` events.
#[tauri::command]
pub async fn voice_start(app: AppHandle, webview: Webview) -> Result<(), String> {
    let w = window_of(&webview)?;
    on_main(&app, move |a| crate::voice::start(a, w))?
}

/// Stops listening; the last words still arrive.
#[tauri::command]
pub async fn voice_stop(app: AppHandle) -> Result<(), String> {
    on_main(&app, |_| crate::voice::stop())
}

/// The Homepage row asks before it saves (homepage_value).
#[tauri::command]
pub fn homepage_check(input: String) -> Result<String, String> {
    homepage_value(&input)
}

#[tauri::command]
pub async fn tab_stop(app: AppHandle, id: u32) -> Result<(), String> {
    on_main(&app, move |a| a.state::<Tabs>().stop(a, id))?
}

/// Block element's panel (P3 Task 7): Smaller or Larger.
#[tauri::command]
pub async fn picker_step(app: AppHandle, id: u32, how: String) -> Result<(), String> {
    let larger = match how.as_str() {
        "larger" => true,
        "smaller" => false,
        other => return Err(format!("no such step: {other}")),
    };
    on_main(&app, move |a| crate::picker::step(a, id, larger))?
}

/// Block element's panel: Cancel or Escape.
#[tauri::command]
pub async fn picker_stop(app: AppHandle, id: u32) -> Result<(), String> {
    on_main(&app, move |a| crate::picker::left(a, id))
}

/// Block element's panel: Block.
#[tauri::command]
pub async fn picker_block(app: AppHandle, id: u32) -> Result<(), String> {
    on_main(&app, move |a| crate::picker::block(a, id))?
}

/// Undo on the note after Block element: the rule leaves My filters again.
#[tauri::command]
pub async fn filter_undo(app: AppHandle, rule: String) -> Result<(), String> {
    on_main(&app, move |a| crate::picker::undo(a, &rule))?
}

/// Recent tabs (docs/superpowers/plans/2026-12-09-desktop-features.md, Task 2): newest first.
#[tauri::command]
pub async fn closed_tabs(app: AppHandle) -> Result<Vec<crate::closed::Closed>, String> {
    on_main(&app, |a| a.state::<Tabs>().closed_list())
}

/// Search your tabs (P4 Task 2): every window's tabs; incognito ones only when the panel's
/// window is incognito.
#[tauri::command]
pub async fn tabs_all(
    app: AppHandle,
    webview: Webview,
) -> Result<Vec<crate::tabs::TabHit>, String> {
    let n = window_of(&webview)?;
    on_main(&app, move |a| {
        let tabs = a.state::<Tabs>();
        let s = tabs.snapshot(n);
        let incognito = s
            .active
            .and_then(|id| tabs.tab(id))
            .is_some_and(|t| t.incognito);
        tabs.all_tabs(incognito)
    })
}

/// Search your tabs: shows tab `id` and its window.
#[tauri::command]
pub async fn tab_reveal(app: AppHandle, id: u32) -> Result<(), String> {
    on_main(&app, move |a| a.state::<Tabs>().reveal(a, id))
}

/// Search your tabs: a recent tab comes back where it was.
#[tauri::command]
pub async fn closed_reopen(app: AppHandle, seq: u32) -> Result<(), String> {
    on_main(&app, move |a| {
        a.state::<Tabs>().reopen_closed(a, seq).map(|_| ())
    })?
}

/// The strip's group chip: collapse or expand (P4 Task 4).
#[tauri::command]
pub async fn group_toggle(app: AppHandle, id: u32) -> Result<(), String> {
    on_main(&app, move |a| a.state::<Tabs>().group_toggle(a, id))?
}

/// The group panel: a new name and/or colour (P4 Task 5).
#[tauri::command]
pub async fn group_update(
    app: AppHandle,
    id: u32,
    title: Option<String>,
    color: Option<u8>,
) -> Result<(), String> {
    on_main(&app, move |a| {
        a.state::<Tabs>().group_update(a, id, title, color)
    })?
}

#[tauri::command]
pub async fn group_new_tab(app: AppHandle, id: u32) -> Result<u32, String> {
    on_main(&app, move |a| a.state::<Tabs>().group_new_tab(a, id))?
}

#[tauri::command]
pub async fn group_ungroup(app: AppHandle, id: u32) -> Result<(), String> {
    on_main(&app, move |a| a.state::<Tabs>().group_ungroup(a, id))?
}

#[tauri::command]
pub async fn group_close(app: AppHandle, id: u32) -> Result<(), String> {
    on_main(&app, move |a| a.state::<Tabs>().group_close(a, id))?
}

/// A row of Recent tabs: tab `id` (showing the screen) goes to closed tab `seq`.
#[tauri::command]
pub async fn closed_open(app: AppHandle, id: u32, seq: u32) -> Result<(), String> {
    on_main(&app, move |a| a.state::<Tabs>().open_closed(a, id, seq))?
}

/// Find in page: `action` is search, next, previous or clear; the answer is the page's matches.
#[tauri::command]
pub async fn tab_find(
    app: AppHandle,
    id: u32,
    action: String,
    query: String,
) -> Result<crate::pagekit::Found, String> {
    let (tx, rx) = std::sync::mpsc::channel();
    on_main(&app, move |a| {
        a.state::<Tabs>().find(a, id, &action, &query, move |f| {
            let _ = tx.send(f);
        })
    })??;
    // The answer comes on the main thread; this command waits off it.
    rx.recv_timeout(Duration::from_secs(2))
        .map_err(|_| "the page did not answer".to_string())
}

/// Settings' Secure DNS rows: whether a change waits for the next start (Windows).
#[derive(serde::Serialize)]
pub struct SecureDnsInfo {
    needs_restart: bool,
}

#[tauri::command]
pub async fn secure_dns_info() -> SecureDnsInfo {
    SecureDnsInfo {
        needs_restart: crate::secure_dns::needs_restart(),
    }
}

/// Whether the data saver holds images, videos and list updates back on the network as it is now
/// (Site settings says so next to Images).
#[tauri::command]
pub async fn data_saver_holds() -> bool {
    ct_core::api::settings::saves_data(crate::network_cost::expensive(), None)
}

/// Settings' Make CTBrowser your default row.
#[derive(serde::Serialize)]
pub struct DefaultBrowser {
    supported: bool,
    is_default: bool,
}

#[tauri::command]
pub async fn default_browser(app: AppHandle) -> Result<DefaultBrowser, String> {
    on_main(&app, |_| DefaultBrowser {
        supported: crate::default_browser::supported(),
        is_default: crate::default_browser::is_default(),
    })
}

/// Asks the OS (which asks the person). Never while e2e runs: it would change this Mac's browser.
#[tauri::command]
pub async fn default_browser_set(app: AppHandle) -> Result<(), String> {
    if window::checking() {
        return Err("not while e2e runs".into());
    }
    let (tx, rx) = std::sync::mpsc::channel();
    on_main(&app, move |a| crate::default_browser::set(a, tx))?;
    rx.recv_timeout(Duration::from_secs(300))
        .map_err(|_| "no answer".to_string())?
}

/// Opens `kind` in the caller's window's overlay at `rect` (chrome or overlay webview).
#[tauri::command]
pub async fn overlay_show(
    app: AppHandle,
    webview: Webview,
    kind: String,
    rect: crate::overlay::Rect,
    data: serde_json::Value,
) -> Result<(), String> {
    let w = window_of(&webview)?;
    on_main(&app, move |a| crate::overlay::show(a, w, &kind, rect, data))?
}

/// A sheet a page waits on was answered (prompts.rs): the sign-in sheet's user name and password.
#[tauri::command]
pub async fn prompt_answer(
    app: AppHandle,
    id: u64,
    value: serde_json::Value,
) -> Result<(), String> {
    on_main(&app, move |_| crate::prompts::answer(id, value))
}

/// The overlay page, once it listens: what it should draw now.
#[tauri::command]
pub async fn overlay_current(webview: Webview) -> Result<Option<serde_json::Value>, String> {
    Ok(crate::overlay::current(window_of(&webview)?))
}

/// The overlay closes. `back`: the person closed it from inside (Escape, Cancel), so the keyboard
/// goes back to the chrome, which focuses what opened it.
#[tauri::command]
pub async fn overlay_hide(
    app: AppHandle,
    webview: Webview,
    back: Option<bool>,
) -> Result<(), String> {
    let w = window_of(&webview)?;
    on_main(&app, move |a| {
        crate::overlay::close(a, w, back == Some(true))
    })
}

/// The overlay's sheet drawn: the webview takes its height, so a sheet is as tall as its text.
#[tauri::command]
pub async fn overlay_fit(
    app: AppHandle,
    webview: Webview,
    kind: String,
    height: f64,
) -> Result<(), String> {
    let w = window_of(&webview)?;
    on_main(&app, move |a| crate::overlay::fit(a, w, &kind, height))?
}

/// The overlay's page tells its window's chrome something (a row picked, a switch flipped).
#[tauri::command]
pub async fn overlay_send(
    app: AppHandle,
    webview: Webview,
    event: serde_json::Value,
) -> Result<(), String> {
    let w = window_of(&webview)?;
    use tauri::Emitter;
    app.emit_to(
        tauri::EventTarget::webview(window::chrome(w)),
        "overlay-event",
        event,
    )
    .map_err(|e| e.to_string())
}

/// Site icons for lists (History, Bookmarks, Recent tabs, tiles): host → data URL, for the hosts
/// that have one.
#[tauri::command]
pub async fn favicons(hosts: Vec<String>) -> std::collections::HashMap<String, String> {
    hosts
        .into_iter()
        .take(500)
        .filter_map(|h| {
            let h = h.to_ascii_lowercase();
            crate::favicons::get(&h).map(|d| (h, d))
        })
        .collect()
}

/// The omnibox's suggestions for `text`: history and bookmarks (core) and the engine's (network,
/// never for incognito).
#[derive(serde::Serialize)]
pub struct Suggestions {
    local: Vec<ct_core::domain::model::Suggestion>,
    remote: Vec<String>,
}

#[tauri::command]
pub async fn suggest(text: String, incognito: bool) -> Suggestions {
    tauri::async_runtime::spawn_blocking(move || Suggestions {
        local: ct_core::api::omnibox::local_suggestions(text.clone(), 8).unwrap_or_default(),
        remote: crate::suggest::remote(&text, incognito),
    })
    .await
    .unwrap_or(Suggestions {
        local: Vec::new(),
        remote: Vec::new(),
    })
}

/// Trending searches in the empty omnibox, for the country of `locale` (never for incognito).
#[tauri::command]
pub async fn trending(locale: String, incognito: bool) -> Vec<String> {
    if incognito {
        return Vec::new();
    }
    let geo = crate::core::country(&locale);
    tauri::async_runtime::spawn_blocking(move || crate::suggest::trending(&geo))
        .await
        .unwrap_or_default()
}

/// "Link you copied": a web address alone on the clipboard, read when the omnibox gets focus.
#[tauri::command]
pub async fn clipboard_link(app: AppHandle) -> Result<Option<String>, String> {
    on_main(&app, |_| {
        crate::suggest::clipboard_text().and_then(|t| crate::suggest::web_link(&t))
    })
}

/// The omnibox's zoom icon: the tab goes back to the default size.
#[tauri::command]
pub async fn tab_zoom_reset(app: AppHandle, id: u32) -> Result<(), String> {
    on_main(&app, move |a| a.state::<Tabs>().zoom_reset(a, id))
}

/// A chrome button that does what a menu item does (the toolbar's Downloads button).
#[tauri::command]
pub async fn chrome_action(app: AppHandle, id: String) -> Result<(), String> {
    if !matches!(
        id.as_str(),
        "downloads" | "bookmarks" | "history" | "adblock" | "profiles"
    ) {
        return Err(format!("{id}: not a chrome action"));
    }
    on_main(&app, move |a| crate::menu::run(a, &id))
}

/// The site panel's facts for tab `id` (P1 Task 8).
#[derive(serde::Serialize)]
pub struct SiteInfo {
    id: u32,
    url: String,
    secure: bool,
    certificate: Option<crate::site_info::Certificate>,
    blocked: u32,
    trackers: u32,
    site_enabled: bool,
    cookies: u32,
    /// The person continued past this host's failed certificate (P2 Task 5).
    bypassed: bool,
}

#[tauri::command]
pub async fn site_info(app: AppHandle, id: u32) -> Result<SiteInfo, String> {
    let (cert_tx, cert_rx) = std::sync::mpsc::channel();
    let (count_tx, count_rx) = std::sync::mpsc::channel();
    let tab = on_main(&app, move |a| {
        let tab = a.state::<Tabs>().tab(id).ok_or("no such tab")?;
        let webview = a.get_webview(&format!("tab-{id}")).ok_or("no page")?;
        crate::site_info::certificate(&webview, move |c| {
            let _ = cert_tx.send(c);
        });
        crate::site_info::cookie_count(&webview, tab.url.clone(), move |n| {
            let _ = count_tx.send(n);
        });
        Ok::<_, String>(tab)
    })??;
    let wait = Duration::from_secs(2);
    Ok(SiteInfo {
        id,
        secure: tab.url.starts_with("https://"),
        certificate: cert_rx.recv_timeout(wait).ok().flatten(),
        cookies: count_rx.recv_timeout(wait).unwrap_or(0),
        blocked: tab.blocked,
        trackers: tab.trackers,
        site_enabled: tab.site_enabled,
        bypassed: tab.url.starts_with("https://")
            && crate::web_host(&tab.url).is_some_and(|h| crate::problem::proceeded(&h)),
        url: tab.url,
    })
}

/// The site panel's Delete: the site's cookies in the tab's jar and the storage the page keeps,
/// then the page loads again.
#[tauri::command]
pub async fn site_cookies_delete(app: AppHandle, id: u32) -> Result<u32, String> {
    let (tx, rx) = std::sync::mpsc::channel();
    let (webview, url) = on_main(&app, move |a| {
        let tab = a.state::<Tabs>().tab(id).ok_or("no such tab")?;
        let webview = a.get_webview(&format!("tab-{id}")).ok_or("no page")?;
        Ok::<_, String>((webview, tab.url))
    })??;
    // The cookies that go (those of the host, as site_info's delete takes them), for the pages'
    // own copies after.
    let host = crate::web_host(&url).unwrap_or_default();
    let doomed = {
        let (webview, host) = (webview.clone(), host.clone());
        tauri::async_runtime::spawn_blocking(move || {
            let jar = webview.cookies().unwrap_or_default();
            jar.into_iter()
                .filter(|c| crate::site_info::cookie_matches(c.domain().unwrap_or_default(), &host))
                .collect::<Vec<_>>()
        })
        .await
        .map_err(|e| e.to_string())?
    };
    on_main(&app, move |_| {
        let _ = crate::engine::run(&webview, crate::site_info::CLEAR_STORAGE);
        crate::site_info::delete_cookies(&webview, url, move |n| {
            let _ = tx.send(n);
        });
    })?;
    let gone = rx.recv_timeout(Duration::from_secs(3)).unwrap_or(0);
    on_main(&app, move |a| {
        let tabs = a.state::<Tabs>();
        tabs.forget_cookies(a, id, &host, &doomed);
        tabs.reload(a, id)
    })??;
    Ok(gone)
}

/// The site panel's switch: ad blocking on or off for the tab's site, without the reload.
#[tauri::command]
pub async fn site_set(app: AppHandle, id: u32, enabled: bool) -> Result<(), String> {
    on_main(&app, move |a| {
        a.state::<Tabs>().set_site_only(a, id, enabled)
    })?
}

/// A site's settings changed on its screen (P3 Task 3): its pages load again; `""` is every site
/// (Reset all sites).
#[tauri::command]
pub async fn site_changed(app: AppHandle, site: String) -> Result<(), String> {
    on_main(&app, move |a| {
        a.state::<Tabs>()
            .reload_site(a, (!site.is_empty()).then_some(site.as_str()))
    })
}

/// The site panel's Site settings: the screen of the site tab `id` shows.
#[tauri::command]
pub async fn site_settings_open(app: AppHandle, id: u32) -> Result<(), String> {
    on_main(&app, move |a| {
        let tabs = a.state::<Tabs>();
        let tab = tabs.tab(id).ok_or("no such tab")?;
        let site = crate::web_host(&tab.url)
            .and_then(|_| ct_core::domain::url::registrable_domain(&tab.url))
            .ok_or("not a site")?;
        let window = tabs.window_of(id).ok_or("no window")?;
        let url = format!("{}site-settings/{site}", crate::screens::SCHEME);
        tabs.open_screen(a, window, &url).map(|_| ())
    })?
}

/// The downloads panel (P1 Task 9): the newest five, with what has come so far of running ones.
#[tauri::command]
pub async fn downloads_recent() -> Vec<serde_json::Value> {
    let mut all = ct_core::api::downloads::list_downloads(None).unwrap_or_default();
    all.sort_by_key(|d| std::cmp::Reverse(d.created_at));
    let bytes = crate::downloads::running_bytes();
    all.into_iter()
        .take(5)
        .map(|d| {
            let mut v = serde_json::to_value(&d).unwrap_or_default();
            v["bytes"] = serde_json::json!(bytes.get(&d.id).copied().unwrap_or(0));
            v
        })
        .collect()
}

/// The profiles (the toolbar's avatar, its panel, Settings › Profiles).
#[tauri::command]
pub async fn profiles_list(app: AppHandle) -> Result<ct_core::domain::model::Profiles, String> {
    crate::profiles::list(&app)
}

/// A new profile, not opened yet.
#[tauri::command]
pub async fn profile_create(
    app: AppHandle,
    name: String,
    color: u8,
) -> Result<ct_core::domain::model::Profile, String> {
    crate::profiles::create(&app, name, color)
}

#[tauri::command]
pub async fn profile_update(
    app: AppHandle,
    id: String,
    name: String,
    color: u8,
) -> Result<ct_core::domain::model::Profile, String> {
    crate::profiles::update(&app, id, name, color)
}

/// Deletes a profile that is not active, with its logins, tabs, history and bookmarks.
#[tauri::command]
pub async fn profile_delete(app: AppHandle, id: String) -> Result<(), String> {
    crate::profiles::delete(&app, &id)
}

/// Opens profile `id` in every window; false when incognito tabs would close and `force` is not
/// set (the chrome asks, then calls again).
#[tauri::command]
pub async fn profile_switch(app: AppHandle, id: String, force: bool) -> Result<bool, String> {
    crate::profiles::switch(&app, id, force)
}

/// A button of the status page (ui/src/problem.ts): retry, back, home, open_anyway,
/// clear_cookies_retry, secure_dns.
#[tauri::command]
pub async fn tab_problem_action(app: AppHandle, id: u32, action: String) -> Result<(), String> {
    on_main(&app, move |a| {
        a.state::<Tabs>().problem_action(a, id, &action)
    })?
}

#[tauri::command]
pub async fn tabs(app: AppHandle, webview: Webview) -> Result<Snapshot, String> {
    let w = window_of(&webview)?;
    on_main(&app, move |a| a.state::<Tabs>().snapshot(w))
}

/// A native popup menu in the calling chrome's window, where the pointer is.
fn popup(
    webview: &Webview,
    menu: tauri::Result<tauri::menu::Menu<tauri::Wry>>,
) -> Result<(), String> {
    let menu = menu.map_err(|e| e.to_string())?;
    webview
        .window()
        .popup_menu(&menu)
        .map_err(|e| e.to_string())
}

/// The site button: what was blocked and the per-site switch.
#[tauri::command]
pub async fn site_menu(app: AppHandle, webview: Webview, id: u32) -> Result<(), String> {
    on_main(&app, move |a| {
        let tabs = a.state::<Tabs>();
        let tab = tabs.tab(id).ok_or("no such tab")?;
        tabs.set_menu_tab(id);
        popup(&webview, crate::menu::site_menu(a, &tab))
    })?
}

/// A tab's own menu (right click in the strip): reload, move to a new window, close.
#[tauri::command]
pub async fn tab_menu(
    app: AppHandle,
    webview: Webview,
    id: u32,
    ids: Option<Vec<u32>>,
) -> Result<(), String> {
    on_main(&app, move |a| {
        let tabs = a.state::<Tabs>();
        let w = tabs.window_of(id).ok_or("no such tab")?;
        // The strip's selection when the menu opened on one of its tabs (P4 Task 3).
        let mut ids: Vec<u32> = ids
            .unwrap_or_default()
            .into_iter()
            .filter(|&t| tabs.window_of(t) == Some(w))
            .collect();
        if !ids.contains(&id) {
            ids = vec![id];
        }
        let snap = tabs.snapshot(w);
        // Incognito tabs group among themselves (P4 Task 4).
        let incognito = tabs.tab(id).is_some_and(|t| t.incognito);
        let groups = snap
            .groups
            .into_iter()
            .filter(|g| {
                snap.tabs
                    .iter()
                    .find(|t| t.group == Some(g.id))
                    .is_some_and(|t| t.incognito == incognito)
            })
            .collect();
        let m = crate::menu::TabMenu {
            count: ids.len(),
            alone: snap.tabs.len() <= ids.len(),
            closed: !tabs.closed_list().is_empty(),
            groups,
            in_group: ids
                .iter()
                .any(|&t| tabs.tab(t).is_some_and(|t| t.group.is_some())),
        };
        tabs.set_menu_tabs(ids);
        popup(&webview, crate::menu::tab_menu(a, &m))
    })?
}

/// The toolbar's ⋮.
#[tauri::command]
pub async fn chrome_menu(app: AppHandle, webview: Webview) -> Result<(), String> {
    let w = window_of(&webview)?;
    on_main(&app, move |a| {
        let tabs = a.state::<Tabs>();
        let active = tabs.snapshot(w).active.and_then(|id| tabs.tab(id));
        let closed = !tabs.closed_list().is_empty();
        popup(&webview, crate::menu::page_menu(a, active.as_ref(), closed))
    })?
}

/// The tab strip's window buttons on Windows and Linux, which have no title bar: `minimize`,
/// `maximize` (or restore), `close`, or `state` alone. The answer: whether the window is
/// maximized now.
#[tauri::command]
pub async fn window_control(
    app: AppHandle,
    webview: Webview,
    action: String,
) -> Result<bool, String> {
    let n = window_of(&webview)?;
    on_main(&app, move |a| {
        let w = a
            .get_window(&crate::window::label(n))
            .ok_or("no such window")?;
        let maximized = w.is_maximized().unwrap_or(false);
        match action.as_str() {
            "minimize" => w.minimize(),
            "maximize" if maximized => w.unmaximize(),
            "maximize" => w.maximize(),
            "close" => w.close(),
            _ => Ok(()),
        }
        .map_err(|e| e.to_string())?;
        Ok(w.is_maximized().unwrap_or(false))
    })?
}

#[cfg(test)]
mod bar_tests {
    use super::changes_bookmarks;

    #[test]
    fn only_bookmark_changes_redraw_the_bar() {
        for m in [
            "bookmarks.addBookmark",
            "bookmarks.deleteBookmark",
            "bookmarks.moveBookmark",
            "bookmarks.importHtml",
            "bookmarks.addToReadingList",
            "bookmarks.setRead",
        ] {
            assert!(changes_bookmarks(m), "{m}");
        }
        for m in [
            "bookmarks.listChildren",
            "bookmarks.listReadingList",
            "bookmarks.isBookmarked",
            "bookmarks.exportHtml",
            "history.addVisit",
            "addBookmark",
        ] {
            assert!(!changes_bookmarks(m), "{m}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A command the UI calls needs all three: the handler (main.rs), a permission of its own
    /// (build.rs) and the chrome's leave to use it (capabilities/chrome.json). One that misses the
    /// last is refused at run time only.
    #[test]
    fn every_command_is_allowed_to_the_chrome() {
        use std::collections::BTreeSet;
        let between = |text: &str, from: &str, to: &str| {
            let start = text.find(from).expect("start") + from.len();
            let len = text[start..].find(to).expect("end");
            text[start..start + len].to_string()
        };
        let handled: BTreeSet<String> =
            between(include_str!("main.rs"), "generate_handler![", "])")
                .split(',')
                .filter_map(|c| c.trim().rsplit("::").next())
                .filter(|c| !c.is_empty())
                .map(str::to_string)
                .collect();
        let declared: BTreeSet<String> = between(include_str!("../build.rs"), "commands(&[", "])")
            .split(',')
            .map(|c| c.trim().trim_matches('"').to_string())
            .filter(|c| !c.is_empty())
            .collect();
        let capability: serde_json::Value =
            serde_json::from_str(include_str!("../capabilities/chrome.json")).expect("json");
        let allowed: BTreeSet<String> = capability["permissions"]
            .as_array()
            .expect("permissions")
            .iter()
            .filter_map(|p| p.as_str()?.strip_prefix("allow-"))
            .map(|p| p.replace('-', "_"))
            .collect();
        assert_eq!(handled, declared, "main.rs and build.rs");
        assert_eq!(declared, allowed, "build.rs and capabilities/chrome.json");
    }

    #[test]
    fn homepage_must_be_http() {
        assert_eq!(homepage_value(""), Ok(String::new()));
        assert!(
            homepage_value("https://example.com")
                .unwrap()
                .starts_with("https://example.com")
        );
        assert!(homepage_value("example.com").is_err());
        assert!(homepage_value("file:///etc").is_err());
    }
}
