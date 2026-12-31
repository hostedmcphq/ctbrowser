//! CTBrowser desktop (ADR-31): windows with the chrome webview on top and a page webview per tab.
//! Plans: docs/superpowers/plans/2026-12-08-desktop-app.md, 2026-12-08-desktop-daily.md (windows).
// Windows: no console window beside the browser in release builds (debug keeps it for logs and e2e).
#![cfg_attr(
    all(not(debug_assertions), target_os = "windows"),
    windows_subsystem = "windows"
)]
mod appearance;
mod apps;
mod clear_on_exit;
mod clipboard;
mod closed;
mod commands;
mod core;
mod default_browser;
mod diagnostics;
#[cfg(target_os = "macos")]
mod dock;
mod downloads;
#[cfg(feature = "e2e")]
mod e2e;
mod engine;
mod favicons;
mod fetch;
mod https_first;
mod i18n;
mod incognito;
mod incognito_lock;
mod layout;
mod main_thread;
mod menu;
mod network_cost;
mod offline;
mod opened;
mod overlay;
mod page;
mod page_menu;
mod page_shot;
mod pagekit;
mod picker;
mod privacy;
mod problem;
mod profiles;
mod prompts;
mod ram;
mod reader;
mod report;
mod save_panel;
mod screens;
mod secure_dns;
mod session;
mod share;
// macOS has its menu bar for the keys.
#[cfg(any(test, not(target_os = "macos")))]
mod shortcuts;
mod single;
mod site_data;
mod site_info;
mod site_policy;
mod source;
mod suggest;
mod tab_groups;
mod tab_memory;
mod tablist;
mod tabs;
mod undo;
mod updater;
mod voice;
mod web_cache;
mod wifi_wait;
mod window;
mod zoom;

use std::sync::{Mutex, mpsc};

use tauri::{AppHandle, Manager, RunEvent, State};

/// What the app keeps for its whole life.
pub struct Shell {
    pub engine: Box<dyn engine::Engine>,
}

/// The first chrome reports the system's language and time zone; every other window's chrome gets
/// the same answer.
#[tauri::command]
async fn boot(app: AppHandle, locale: String, utc_offset_minutes: i32) -> Result<(), String> {
    boot_once(&app, &locale, utc_offset_minutes)
}

/// Once, with the first language and time zone reported: the core starts, the engine prepares, and
/// the saved session opens (docs/09 §2.6).
fn boot_once(app: &AppHandle, locale: &str, utc_offset_minutes: i32) -> Result<(), String> {
    static BOOTED: Mutex<Option<Result<(), String>>> = Mutex::new(None);
    let mut booted = BOOTED.lock().unwrap();
    if booted.is_none() {
        #[cfg(feature = "e2e")]
        let forced = std::env::var("CT_DESKTOP_LOCALE")
            .ok()
            .filter(|l| !l.is_empty());
        #[cfg(feature = "e2e")]
        let locale = forced.as_deref().unwrap_or(locale);
        // The core first: the language comes from Settings › Appearance, else the system's.
        i18n::set_system(locale);
        let started = start(app, locale, utc_offset_minutes);
        // WebKit's cache stays under 100 MB (web_cache.rs), checked from now on.
        #[cfg(target_os = "macos")]
        if started.is_ok() {
            web_cache::start(app);
        }
        let language = ct_core::api::settings::get_settings()
            .map(|s| s.language)
            .unwrap_or_default();
        if let Err(e) = i18n::load(app, &i18n::effective(&language, locale)) {
            eprintln!("i18n: {e}");
        }
        // The menu bar was made before the language was known; the theme as saved.
        let _ = main_thread::on_main(app, |a| {
            #[cfg(target_os = "macos")]
            if let Ok(menu) = menu::app_menu(a) {
                let _ = a.set_menu(menu);
            }
            appearance::apply(a);
        });
        if started.is_ok() {
            // Clear data on exit: what the last run left goes before anything comes back; then the
            // session, unless its tabs were cleared or Reopen tabs on start is off.
            // Secure DNS before any page loads (docs/09 §10.4).
            let _ = main_thread::on_main(app, secure_dns::apply_settings);
            // The bookmarks bar as saved: the first window was made before the core started.
            let _ = main_thread::on_main(app, bookmarks_bar_applied);
            let cleared = clear_on_exit::at_start(app);
            profiles::started(app);
            // Recent tabs come back whether or not the tabs do (Task 2 of the week 35 plan).
            if let Ok(saved) = ct_core::api::settings::load_session() {
                let _ =
                    main_thread::on_main(app, move |a| a.state::<tabs::Tabs>().load_closed(&saved));
            }
            let reopen = ct_core::api::settings::get_settings().is_ok_and(|s| s.restore_tabs);
            if reopen && !cleared {
                let restored = main_thread::on_main(app, |a| a.state::<tabs::Tabs>().restore(a));
                if let Err(e) = restored.and_then(|r| r) {
                    eprintln!("session: {e}");
                }
            }
            tabs::start_saver();
            // Links that started the app, from other apps or the command line, then the session.
            opened::open(
                app,
                opened::from_args(&std::env::args().collect::<Vec<_>>()),
            );
            opened::booted(app);
            // Due filter lists, once the first window has settled (Android waits 2 s after the
            // engine; restore and the first pages come first here).
            #[cfg(feature = "e2e")]
            let checking = std::env::var("CT_DESKTOP_CHECK").is_ok();
            #[cfg(not(feature = "e2e"))]
            let checking = false;
            if !checking {
                let app = app.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_secs(10));
                    loop {
                        if let Err(e) = updater::run(&app, false) {
                            eprintln!("filters: {e}");
                        }
                        // Lists that fell due while the app stays open (five-features §2).
                        std::thread::sleep(updater::PERIOD);
                    }
                });
            }
        }
        *booted = Some(started);
    }
    booted.clone().expect("booted")
}

/// The host of a web address, lower case; None for anything else.
pub fn web_host(url: &str) -> Option<String> {
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return None;
    }
    url.parse::<tauri::Url>()
        .ok()?
        .host_str()
        .map(str::to_ascii_lowercase)
}

/// The settings were saved (the chrome's `settings.saveSettings`): what the app applies itself
/// follows at once. Main thread.
pub fn settings_applied(app: &AppHandle) {
    // Theme and language first: a new language reloads the chrome (P4 Task 7).
    appearance::apply(app);
    app.state::<tabs::Tabs>().apply_default_zoom(app);
    secure_dns::apply_settings(app);
    bookmarks_bar_applied(app);
    toolbar_button_applied(app);
    app.state::<tabs::Tabs>().privacy_changed(app);
    // Tabs kept in memory may have gone down (P4 Task 6).
    app.state::<tabs::Tabs>().trim_live(app);
}

/// Settings › Appearance › Toolbar button (P4 Task 9): every chrome shows the one picked.
fn toolbar_button_applied(app: &AppHandle) {
    let value = ct_core::api::settings::get_settings()
        .map(|s| s.toolbar_shortcut)
        .unwrap_or_default();
    for w in app.state::<tabs::Tabs>().windows() {
        let _ = tauri::Emitter::emit_to(
            app,
            tauri::EventTarget::webview(window::chrome(w)),
            "toolbar-button",
            serde_json::json!({ "value": value }),
        );
    }
}

/// The bookmarks bar setting (P1 Task 10): pages move down 28 px while it shows, the View menu's
/// check follows, and every chrome shows or hides its bar. Main thread.
pub fn bookmarks_bar_applied(app: &AppHandle) {
    let on = ct_core::api::settings::get_settings().is_ok_and(|s| s.bookmarks_bar);
    menu::bar_checked(on);
    if layout::set_bar(on) {
        let tabs = app.state::<tabs::Tabs>();
        for w in tabs.windows() {
            tabs.relayout(app, w);
            let _ = tauri::Emitter::emit_to(
                app,
                tauri::EventTarget::webview(window::chrome(w)),
                "bookmarks-bar",
                serde_json::json!({ "on": on }),
            );
        }
    }
}

fn start(app: &AppHandle, locale: &str, utc_offset_minutes: i32) -> Result<(), String> {
    let dir = core::start(&core::folder(app)?, locale, utc_offset_minutes)?;
    profiles::core_started()?;
    // The e2e fixture's ads, cosmetics and blocked page (also the pop-up ad) match these; a fresh
    // core has only the starter list.
    #[cfg(feature = "e2e")]
    if std::env::var("CT_DESKTOP_CHECK").is_ok() {
        let rules = [
            "/ads728x90.",
            "/e2e-swap.js$script,redirect=noop.js",
            "##.ct-e2e-generic",
            "127.0.0.1##.ct-e2e-host",
            "127.0.0.1##+js(set-constant, ctE2E, 7)",
            "/e2e-blocked.html$document",
            "127.0.0.1##.ct-e2e-proc:has-text(hide me)",
            "localhost##.ct-e2e-proc:has-text(hide me)",
            "127.0.0.1##.ct-e2e-has:has(> span:has-text(Sponsored))",
        ];
        let args = serde_json::json!({"text": rules.join("\n")}).to_string();
        ct_core::platform::dispatch::call("adblock.setMyFilters", &args);
    }
    let (tx, rx) = mpsc::channel();
    app.run_on_main_thread({
        let app = app.clone();
        move || {
            let shell: State<Shell> = app.state();
            let _ = tx.send(shell.engine.prepare(&dir));
        }
    })
    .map_err(|e| e.to_string())?;
    rx.recv().map_err(|e| e.to_string())?
}

fn main() {
    let builder = tauri::Builder::default()
        .manage(Shell {
            engine: engine::engine(),
        })
        .manage(tabs::Tabs::default())
        .invoke_handler(tauri::generate_handler![
            commands::ct_call,
            boot,
            commands::strings,
            commands::about_info,
            commands::adblock_refresh,
            commands::filters_update,
            commands::filters_updating,
            commands::browsing_data_clear,
            commands::bookmarks_export,
            commands::bookmarks_export_show,
            commands::backup_create,
            commands::backup_restore,
            commands::download_open,
            commands::download_remove,
            commands::download_cancel,
            commands::shot_cancel,
            commands::tab_open,
            commands::download_show,
            commands::tab_move,
            commands::tab_menu,
            commands::tab_activate,
            commands::tab_close,
            commands::tab_undo_close,
            commands::tabs_close_all,
            commands::tabs_all,
            commands::tab_reveal,
            commands::closed_reopen,
            commands::group_toggle,
            commands::group_update,
            commands::group_new_tab,
            commands::group_ungroup,
            commands::group_close,
            commands::tab_navigate,
            commands::tab_back,
            commands::tab_forward,
            commands::tab_reload,
            commands::tab_home,
            commands::homepage_check,
            commands::voice_available,
            commands::voice_start,
            commands::voice_stop,
            commands::first_url,
            commands::tab_blank,
            commands::incognito_unlock,
            commands::tab_stop,
            commands::tab_problem_action,
            commands::tabs,
            commands::chrome_menu,
            commands::site_menu,
            commands::prompt_answer,
            commands::page_share,
            commands::tab_reader,
            commands::reader_speech,
            commands::page_source,
            commands::privacy_open,
            commands::privacy_report,
            commands::privacy_storage,
            commands::privacy_delete,
            commands::copy_text,
            commands::diagnostics_report,
            commands::diagnostics_share,
            commands::bookmarks_bar_context,
            commands::screen_menu,
            commands::bookmarks_bar_menu,
            commands::downloads_recent,
            commands::profiles_list,
            commands::profile_create,
            commands::profile_update,
            commands::profile_delete,
            commands::profile_switch,
            commands::site_info,
            commands::site_cookies_delete,
            commands::picker_step,
            commands::picker_stop,
            commands::picker_block,
            commands::filter_undo,
            commands::site_set,
            commands::site_changed,
            commands::site_settings_open,
            commands::chrome_action,
            commands::tab_zoom_reset,
            commands::suggest,
            commands::trending,
            commands::clipboard_link,
            commands::favicons,
            commands::overlay_current,
            commands::overlay_show,
            commands::overlay_hide,
            commands::overlay_fit,
            commands::overlay_send,
            commands::default_browser,
            commands::default_browser_set,
            commands::secure_dns_info,
            commands::data_saver_holds,
            commands::tab_find,
            commands::closed_tabs,
            commands::closed_open,
            commands::window_control,
        ]);
    // Windows and Linux have no menu bar, as Chrome there: ⋮ has its items, shortcuts.rs its keys.
    #[cfg(target_os = "macos")]
    let builder = builder.menu(menu::app_menu);
    let app = builder
        .on_menu_event(menu::handle)
        .setup(|app| {
            #[cfg(target_os = "macos")]
            if window::checking() {
                app.handle()
                    .set_activation_policy(tauri::ActivationPolicy::Accessory)?;
            }
            tabs::set_app(app.handle().clone());
            // The Dock icon's menu: New tab, New incognito tab (P4 Task 13).
            #[cfg(target_os = "macos")]
            dock::install(app.handle());
            // Incognito tabs lock when the screen locks, the Mac sleeps or the app hides (P4 Task 14).
            #[cfg(target_os = "macos")]
            incognito_lock::observe(app.handle());
            network_cost::start();
            // e2e: the Secure DNS checks need this run's webviews to start through the proxy.
            #[cfg(all(feature = "e2e", windows))]
            e2e::secure_dns_at_start(app.handle());
            // One app per data folder (Windows and Linux): a later start hands over its links and
            // leaves before it has a window.
            let data = core::folder(app.handle()).map_err(std::io::Error::other)?;
            if single::hand_over(
                &data,
                &opened::from_args(&std::env::args().collect::<Vec<_>>()),
            ) {
                std::process::exit(0);
            }
            single::listen(app.handle(), &data);
            app.state::<tabs::Tabs>()
                .new_window(app.handle(), None)
                .map_err(std::io::Error::other)?;
            #[cfg(feature = "e2e")]
            if let Ok(mode) = std::env::var("CT_DESKTOP_CHECK") {
                let handle = app.handle().clone();
                std::thread::spawn(move || {
                    if let Err(e) = boot_once(&handle, "en-US", 0) {
                        e2e::report(
                            serde_json::json!({"check": "boot", "pass": false, "error": e}),
                        );
                        handle.exit(1);
                        return;
                    }
                    e2e::run(handle, mode);
                });
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("tauri build");
    app.run(|app, event| match event {
        // macOS: the app keeps running after its last window closes (this request comes only then;
        // Cmd+Q goes straight to Exit), and the Dock icon opens a new window.
        #[cfg(target_os = "macos")]
        RunEvent::ExitRequested {
            code: None, api, ..
        } => api.prevent_exit(),
        // Quitting (Cmd+Q, the menu, `exit`): the session as it is now.
        RunEvent::ExitRequested { code: Some(_), .. } | RunEvent::Exit => {
            app.state::<tabs::Tabs>().on_exit(app)
        }
        // A link from another app (CTBrowser as the default browser, Info.plist).
        #[cfg(target_os = "macos")]
        RunEvent::Opened { urls } => {
            opened::open(app, urls.iter().map(|u| u.to_string()).collect());
        }
        #[cfg(target_os = "macos")]
        RunEvent::Reopen {
            has_visible_windows: false,
            ..
        } => {
            if let Err(e) = app.state::<tabs::Tabs>().new_window(app, None) {
                eprintln!("reopen: {e}");
            }
        }
        _ => {}
    });
}
