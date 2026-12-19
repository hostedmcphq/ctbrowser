//! Cookies, site storage and the cache of the normal (not incognito) tabs, cleared since a moment
//! (docs/superpowers/plans/2026-12-09-desktop-screens.md, Task 6: Clear browsing data and Clear data
//! on exit). Each OS keeps the time data was written, so a range clears only that range: WebKit's
//! data store of the profile on macOS, WebKitGTK's data manager on Linux, the WebView2 profile on Windows.
//! Called off the main thread; it waits for the OS to finish.
use std::sync::mpsc;
use std::time::Duration;

use tauri::AppHandle;
#[cfg(not(target_os = "macos"))]
use tauri::Manager;

#[cfg(not(target_os = "macos"))]
use crate::window;

/// Clears the data `profile` wrote since `since_ms` (unix ms; None = all of it).
pub fn clear(
    app: &AppHandle,
    profile: &str,
    since_ms: Option<i64>,
    cookies: bool,
    cache: bool,
) -> Result<(), String> {
    clear_in(app, Some(profile.into()), since_ms, cookies, cache)
}

/// Clears every profile's data (Clear data on exit, the cache limit).
pub fn clear_all(app: &AppHandle, cookies: bool, cache: bool) -> Result<(), String> {
    clear_in(app, None, None, cookies, cache)
}

/// `of`: one profile, or every one.
fn clear_in(
    app: &AppHandle,
    of: Option<String>,
    since_ms: Option<i64>,
    cookies: bool,
    cache: bool,
) -> Result<(), String> {
    if !cookies && !cache {
        return Ok(());
    }
    let (tx, rx) = mpsc::channel::<Result<(), String>>();
    // Linux and Windows have one profile, Main.
    #[cfg(not(target_os = "macos"))]
    let _ = of;
    #[cfg(not(target_os = "macos"))]
    os::clear(app, since_ms, cookies, cache, tx)?;
    #[cfg(target_os = "macos")]
    os::clear(app, of, since_ms, cookies, cache, tx)?;
    rx.recv_timeout(Duration::from_secs(60))
        .map_err(|_| "the data was not cleared in time".to_string())?
}

/// A webview of the app on the shared (not incognito) data: the first window's chrome.
#[cfg(not(target_os = "macos"))]
fn any_chrome(app: &AppHandle) -> Result<tauri::Webview, String> {
    let n = crate::main_thread::on_main(app, |a| {
        a.state::<crate::tabs::Tabs>().windows().first().copied()
    })?
    .ok_or("no window")?;
    app.get_webview(&window::chrome(n))
        .ok_or_else(|| "no chrome".to_string())
}

#[cfg(target_os = "macos")]
mod os {
    use std::cell::Cell;
    use std::rc::Rc;
    use std::sync::mpsc::Sender;

    use block2::RcBlock;
    use objc2::MainThreadMarker;
    use objc2_foundation::{NSDate, NSSet, NSString};
    use objc2_web_kit::*;
    use tauri::AppHandle;

    pub fn clear(
        app: &AppHandle,
        of: Option<String>,
        since_ms: Option<i64>,
        cookies: bool,
        cache: bool,
        done: Sender<Result<(), String>>,
    ) -> Result<(), String> {
        app.run_on_main_thread(move || {
            let Some(mtm) = MainThreadMarker::new() else {
                let _ = done.send(Err("not the main thread".into()));
                return;
            };
            let mut kinds: Vec<&NSString> = Vec::new();
            unsafe {
                if cookies {
                    kinds.extend([
                        WKWebsiteDataTypeCookies,
                        WKWebsiteDataTypeLocalStorage,
                        WKWebsiteDataTypeSessionStorage,
                        WKWebsiteDataTypeIndexedDBDatabases,
                        WKWebsiteDataTypeWebSQLDatabases,
                        WKWebsiteDataTypeServiceWorkerRegistrations,
                    ]);
                }
                if cache {
                    kinds.extend([
                        WKWebsiteDataTypeDiskCache,
                        WKWebsiteDataTypeMemoryCache,
                        WKWebsiteDataTypeFetchCache,
                        WKWebsiteDataTypeOfflineWebApplicationCache,
                    ]);
                }
                let types = NSSet::from_slice(&kinds);
                let since = match since_ms {
                    Some(ms) => NSDate::dateWithTimeIntervalSince1970(ms as f64 / 1000.0),
                    None => NSDate::distantPast(),
                };
                let stores = match &of {
                    None => crate::profiles::stores(mtm),
                    Some(id) => vec![crate::profiles::page_store(id, mtm)],
                };
                // The last store to finish answers.
                let left = Rc::new(Cell::new(stores.len()));
                let finished = RcBlock::new(move || {
                    left.set(left.get() - 1);
                    if left.get() == 0 {
                        let _ = done.send(Ok(()));
                    }
                });
                for store in &stores {
                    store.removeDataOfTypes_modifiedSince_completionHandler(
                        &types, &since, &finished,
                    );
                }
            }
        })
        .map_err(|e| e.to_string())
    }
}

#[cfg(target_os = "linux")]
mod os {
    use std::sync::mpsc::Sender;

    use tauri::AppHandle;
    use webkit2gtk::{WebContextExt, WebViewExt, WebsiteDataManagerExtManual, WebsiteDataTypes};

    pub fn clear(
        app: &AppHandle,
        since_ms: Option<i64>,
        cookies: bool,
        cache: bool,
        done: Sender<Result<(), String>>,
    ) -> Result<(), String> {
        let chrome = super::any_chrome(app)?;
        let mut types = WebsiteDataTypes::empty();
        if cookies {
            types |= WebsiteDataTypes::COOKIES
                | WebsiteDataTypes::LOCAL_STORAGE
                | WebsiteDataTypes::SESSION_STORAGE
                | WebsiteDataTypes::INDEXEDDB_DATABASES
                | WebsiteDataTypes::WEBSQL_DATABASES
                | WebsiteDataTypes::SERVICE_WORKER_REGISTRATIONS;
        }
        if cache {
            types |= WebsiteDataTypes::DISK_CACHE
                | WebsiteDataTypes::MEMORY_CACHE
                | WebsiteDataTypes::OFFLINE_APPLICATION_CACHE;
        }
        // A time span back from now; 0 clears everything.
        let span = since_ms.map_or(0, |ms| {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_millis() as i64);
            (now - ms).max(0) * 1000
        });
        chrome
            .with_webview(move |platform| {
                let manager = platform
                    .inner()
                    .context()
                    .and_then(|c| c.website_data_manager());
                let Some(manager) = manager else {
                    let _ = done.send(Err("no website data manager".into()));
                    return;
                };
                manager.clear(
                    types,
                    glib::TimeSpan::from_microseconds(span),
                    None::<&webkit2gtk::gio::Cancellable>,
                    move |result| {
                        let _ = done.send(result.map_err(|e| e.to_string()));
                    },
                );
            })
            .map_err(|e| e.to_string())
    }
}

#[cfg(windows)]
mod os {
    use std::sync::mpsc::Sender;

    use tauri::AppHandle;
    use webview2_com::ClearBrowsingDataCompletedHandler;
    use webview2_com::Microsoft::Web::WebView2::Win32::*;
    use windows_core::Interface;

    pub fn clear(
        app: &AppHandle,
        since_ms: Option<i64>,
        cookies: bool,
        cache: bool,
        done: Sender<Result<(), String>>,
    ) -> Result<(), String> {
        let chrome = super::any_chrome(app)?;
        let mut kinds = COREWEBVIEW2_BROWSING_DATA_KINDS(0);
        if cookies {
            kinds.0 |= COREWEBVIEW2_BROWSING_DATA_KINDS_COOKIES.0
                | COREWEBVIEW2_BROWSING_DATA_KINDS_ALL_DOM_STORAGE.0;
        }
        if cache {
            kinds.0 |= COREWEBVIEW2_BROWSING_DATA_KINDS_DISK_CACHE.0
                | COREWEBVIEW2_BROWSING_DATA_KINDS_CACHE_STORAGE.0;
        }
        // WebView2 counts seconds since 1970; the end is far ahead.
        let start = since_ms.map_or(0.0, |ms| ms as f64 / 1000.0);
        let end = 4_102_444_800.0; // 2100-01-01
        chrome
            .with_webview(move |platform| unsafe {
                let result = (|| -> windows_core::Result<()> {
                    let core = platform.controller().CoreWebView2()?;
                    let profile = core.cast::<ICoreWebView2_13>()?.Profile()?;
                    let profile = profile.cast::<ICoreWebView2Profile2>()?;
                    let done = done.clone();
                    let handler = ClearBrowsingDataCompletedHandler::create(Box::new(move |hr| {
                        let _ = done.send(hr.map_err(|e| e.to_string()));
                        Ok(())
                    }));
                    profile.ClearBrowsingDataInTimeRange(kinds, start, end, &handler)
                })();
                if let Err(e) = result {
                    let _ = done.send(Err(e.to_string()));
                }
            })
            .map_err(|e| e.to_string())
    }
}
