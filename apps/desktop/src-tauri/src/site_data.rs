//! Cookies, site storage and the cache of the normal (not incognito) tabs, cleared since a moment
//! (docs/superpowers/plans/2026-12-09-desktop-screens.md, Task 6: Clear browsing data and Clear data
//! on exit). Each OS keeps the time data was written, so a range clears only that range: WebKit's
//! data store of the profile on macOS, WebKitGTK's data manager on Linux, the WebView2 profile on
//! Windows. Linux and Windows reach it through a webview on that data: the chrome's for Main, a
//! hidden blank one for any other profile. Called off the main thread; it waits for the OS to finish.
use std::sync::mpsc;
use std::time::Duration;

#[cfg(not(target_os = "macos"))]
use ct_core::domain::model::MAIN_PROFILE;
use tauri::AppHandle;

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

/// How many cookies `profile` still has.
#[cfg(all(windows, feature = "e2e"))]
pub fn cookies(app: &AppHandle, profile: &str) -> Result<usize, String> {
    let count = std::cell::Cell::new(0);
    view::with(app, profile, |v| {
        count.set(v.cookies().map_err(|e| e.to_string())?.len());
        Ok(())
    })?;
    Ok(count.get())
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
    #[cfg(target_os = "macos")]
    return wait(|done| os::clear(app, of, since_ms, cookies, cache, done));
    #[cfg(not(target_os = "macos"))]
    {
        let one = |id: &str| {
            view::with(app, id, |v| {
                wait(|done| os::clear(v, since_ms, cookies, cache, done))
            })
        };
        match of {
            Some(id) => one(&id),
            // One that fails keeps none of the others from being cleared.
            None => crate::profiles::ids()
                .iter()
                .filter(|id| *id == MAIN_PROFILE || crate::profiles::web_kept(app, id))
                .map(|id| one(id))
                .fold(Ok(()), Result::and),
        }
    }
}

/// Starts `clear` and waits for the OS to say it is done.
fn wait(
    clear: impl FnOnce(mpsc::Sender<Result<(), String>>) -> Result<(), String>,
) -> Result<(), String> {
    let (tx, rx) = mpsc::channel();
    clear(tx)?;
    rx.recv_timeout(Duration::from_secs(60))
        .map_err(|_| "the data was not cleared in time".to_string())?
}

/// A webview on a profile's web data.
#[cfg(not(target_os = "macos"))]
mod view {
    use std::sync::atomic::{AtomicU32, Ordering};

    use tauri::webview::WebviewBuilder;
    use tauri::{AppHandle, LogicalPosition, LogicalSize, Manager, Webview, WebviewUrl};

    use super::MAIN_PROFILE;
    use crate::main_thread::on_main;
    use crate::{profiles, secure_dns, window};

    /// Runs `act` with a webview on the data of `profile`.
    pub fn with(
        app: &AppHandle,
        profile: &str,
        act: impl FnOnce(&Webview) -> Result<(), String>,
    ) -> Result<(), String> {
        let first = on_main(app, |a| {
            a.state::<crate::tabs::Tabs>().windows().first().copied()
        })?
        .ok_or("no window")?;
        if profile == MAIN_PROFILE {
            let chrome = app.get_webview(&window::chrome(first));
            return act(&chrome.ok_or("no chrome")?);
        }
        let id = profile.to_string();
        let blank = on_main(app, move |a| blank(a, first, &id))?.map_err(|e| e.to_string())?;
        let done = act(&blank);
        let _ = on_main(app, move |_| blank.close());
        done
    }

    /// A hidden blank webview in window `n`. Its label is in no capability, so it may call nothing.
    fn blank(app: &AppHandle, n: u32, profile: &str) -> tauri::Result<Webview> {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let label = format!("data-{}", NEXT.fetch_add(1, Ordering::Relaxed));
        let window = app
            .get_window(&window::label(n))
            .ok_or(tauri::Error::WindowNotFound)?;
        let url = "about:blank".parse().expect("about:blank");
        let builder = WebviewBuilder::new(label, WebviewUrl::External(url)).focused(false);
        let builder = profiles::on_web_data(app, builder, profile)?;
        let view = window.add_child(
            secure_dns::with_arguments(app, builder),
            LogicalPosition::new(0.0, 0.0),
            LogicalSize::new(1.0, 1.0),
        )?;
        view.hide()?;
        Ok(view)
    }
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

    use tauri::Webview;
    use webkit2gtk::{WebContextExt, WebViewExt, WebsiteDataManagerExtManual, WebsiteDataTypes};

    pub fn clear(
        view: &Webview,
        since_ms: Option<i64>,
        cookies: bool,
        cache: bool,
        done: Sender<Result<(), String>>,
    ) -> Result<(), String> {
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
        view.with_webview(move |platform| {
            let manager = platform
                .inner()
                .context()
                .and_then(|c| c.website_data_manager());
            let Some(manager) = manager else {
                let _ = done.send(Err("no website data manager".into()));
                return;
            };
            // WebKitGTK keeps no dates for cookies and leaves them all when given a time span:
            // they go whole whatever the range, as on Android; the rest goes by the range.
            let cookies = WebsiteDataTypes::COOKIES;
            let parts: Vec<(WebsiteDataTypes, i64)> = if span != 0 && types.contains(cookies) {
                vec![(cookies, 0), (types - cookies, span)]
            } else {
                vec![(types, span)]
            };
            let parts: Vec<_> = parts.into_iter().filter(|(t, _)| !t.is_empty()).collect();
            if parts.is_empty() {
                let _ = done.send(Ok(()));
                return;
            }
            // The last part to finish answers, with the first failure if any.
            let left = std::sync::Arc::new(std::sync::Mutex::new((parts.len(), Ok(()))));
            for (kinds, span) in parts {
                let (left, done) = (left.clone(), done.clone());
                manager.clear(
                    kinds,
                    glib::TimeSpan::from_microseconds(span),
                    None::<&webkit2gtk::gio::Cancellable>,
                    move |result| {
                        let mut l = left.lock().unwrap();
                        if let Err(e) = result
                            && l.1.is_ok()
                        {
                            l.1 = Err(e.to_string());
                        }
                        l.0 -= 1;
                        if l.0 == 0 {
                            let _ = done.send(std::mem::replace(&mut l.1, Ok(())));
                        }
                    },
                );
            }
        })
        .map_err(|e| e.to_string())
    }
}

#[cfg(windows)]
mod os {
    use std::sync::mpsc::Sender;

    use tauri::Webview;
    use webview2_com::ClearBrowsingDataCompletedHandler;
    use webview2_com::Microsoft::Web::WebView2::Win32::*;
    use windows_core::Interface;

    pub fn clear(
        view: &Webview,
        since_ms: Option<i64>,
        cookies: bool,
        cache: bool,
        done: Sender<Result<(), String>>,
    ) -> Result<(), String> {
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
        view.with_webview(move |platform| unsafe {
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
