//! Linux: the core's WebKit content blocker JSON (the same as iOS and macOS) in a
//! WebKitUserContentFilterStore of the app's own. Each filter is loaded by its identifier first and
//! saved (compiled) only when the store does not have it; filters of older content are removed.
//! webkit2gtk 3.1.0 leaves these functions out of its safe API, so they go through webkit2gtk-sys
//! (WebKitGTK 2.24+ C API, docs/decisions/2026-12-08-g-desktop.md).
//! A tab's main-frame documents, scripts and page messages are in `nav`.
mod nav;
mod shot;

use std::ffi::{CStr, CString};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use glib::translate::ToGlibPtr;
use webkit2gtk::WebViewExt;
use webkit2gtk_sys as wk;

use super::Engine;
use crate::pagekit::{self, Post};

/// Ready filters as raw `WebKitUserContentFilter*` (one reference each, kept while the app runs).
/// Only touched on the GTK main thread: in the store callbacks and in `with_webview`.
type Filters = Arc<Mutex<Vec<usize>>>;

#[derive(Default)]
pub struct LinuxEngine {
    filters: Filters,
    /// The filter that holds network images back (`hold_images`).
    images: Filters,
    /// Bumped when a load or refresh has every filter in; tabs put the set on again at their next
    /// main-frame document (nav.rs).
    generation: Arc<AtomicU64>,
    pending: Arc<AtomicUsize>,
    compiled: Arc<AtomicUsize>,
    started: AtomicBool,
}

/// One filter's way through the store: load, else save from its JSON file.
struct Job {
    store: usize,
    id: CString,
    path: PathBuf,
    filters: Filters,
    pending: Arc<AtomicUsize>,
    compiled: Arc<AtomicUsize>,
    generation: Arc<AtomicU64>,
}

impl Job {
    /// One filter less to wait for; the last one makes the set new for the tabs.
    fn done(&self) {
        if self.pending.fetch_sub(1, Ordering::SeqCst) == 1 {
            self.generation.fetch_add(1, Ordering::SeqCst);
        }
    }
}

fn take_error(error: *mut glib_sys::GError) -> String {
    if error.is_null() {
        return "unknown".into();
    }
    let message = unsafe { CStr::from_ptr((*error).message) }
        .to_string_lossy()
        .into_owned();
    unsafe { glib_sys::g_error_free(error) };
    message
}

unsafe extern "C" fn loaded(
    source: *mut gobject_sys::GObject,
    result: *mut gio_sys::GAsyncResult,
    data: glib_sys::gpointer,
) {
    let job = unsafe { Box::from_raw(data as *mut Job) };
    let mut error = std::ptr::null_mut();
    let filter = unsafe {
        wk::webkit_user_content_filter_store_load_finish(source as *mut _, result, &mut error)
    };
    if !filter.is_null() {
        job.filters.lock().unwrap().push(filter as usize);
        job.done();
        return;
    }
    let _ = take_error(error); // not in the store yet
    let json = match std::fs::read(&job.path) {
        Ok(j) => j,
        Err(e) => {
            eprintln!("{}: {e}", job.path.display());
            job.done();
            return;
        }
    };
    unsafe {
        let bytes = glib_sys::g_bytes_new(json.as_ptr() as glib_sys::gconstpointer, json.len());
        let (store, id) = (
            job.store as *mut wk::WebKitUserContentFilterStore,
            job.id.as_ptr(),
        );
        wk::webkit_user_content_filter_store_save(
            store,
            id,
            bytes,
            std::ptr::null_mut(),
            Some(saved),
            Box::into_raw(job) as _,
        );
        glib_sys::g_bytes_unref(bytes);
    }
}

unsafe extern "C" fn saved(
    source: *mut gobject_sys::GObject,
    result: *mut gio_sys::GAsyncResult,
    data: glib_sys::gpointer,
) {
    let job = unsafe { Box::from_raw(data as *mut Job) };
    let mut error = std::ptr::null_mut();
    let filter = unsafe {
        wk::webkit_user_content_filter_store_save_finish(source as *mut _, result, &mut error)
    };
    if filter.is_null() {
        eprintln!("save {:?} failed: {}", job.id, take_error(error));
    } else {
        job.compiled.fetch_add(1, Ordering::SeqCst);
        job.filters.lock().unwrap().push(filter as usize);
    }
    job.done();
}

/// Every image from the network, as macOS's list: a `data:` image still shows. Its name has no
/// `ct-`, so the sweep of older filters leaves it.
const IMAGES_ID: &str = "images-v1";
const IMAGES_RULES: &str = r#"[{"trigger":{"url-filter":"^https?://","resource-type":["image"]},"action":{"type":"block"}}]"#;
/// On a manager that has the image filter.
const IMAGES_HELD: &str = "ct-images-held";

/// Whether `manager` holds images back.
fn holds_images(manager: &webkit2gtk::UserContentManager) -> bool {
    use glib::prelude::ObjectExt;
    unsafe { manager.data::<()>(IMAGES_HELD) }.is_some()
}

/// Puts the image filter on `manager` or takes it off. WebKitGTK's own setting (auto-load-images)
/// lets all images go or none.
fn hold_images(manager: &webkit2gtk::UserContentManager, images: &Filters, on: bool) {
    use glib::prelude::ObjectExt;
    // One that is not compiled yet goes on with the next page.
    if on == holds_images(manager) || images.lock().unwrap().is_empty() {
        return;
    }
    let raw: *mut wk::WebKitUserContentManager = manager.to_glib_none().0;
    for f in images.lock().unwrap().iter() {
        let filter = *f as *mut wk::WebKitUserContentFilter;
        unsafe {
            if on {
                wk::webkit_user_content_manager_add_filter(raw, filter);
            } else {
                wk::webkit_user_content_manager_remove_filter(raw, filter);
            }
        }
    }
    unsafe {
        if on {
            manager.set_data(IMAGES_HELD, ());
        } else {
            let _ = manager.steal_data::<()>(IMAGES_HELD);
        }
    }
}

/// Puts every ready filter on `manager`.
fn add_filters(manager: &webkit2gtk::UserContentManager, filters: &Filters) {
    let raw: *mut wk::WebKitUserContentManager = manager.to_glib_none().0;
    for f in filters.lock().unwrap().iter() {
        unsafe {
            wk::webkit_user_content_manager_add_filter(raw, *f as *mut wk::WebKitUserContentFilter)
        };
    }
}

/// A swept filter is off the disk.
unsafe extern "C" fn removed(
    source: *mut gobject_sys::GObject,
    result: *mut gio_sys::GAsyncResult,
    _: glib_sys::gpointer,
) {
    let store = source as *mut wk::WebKitUserContentFilterStore;
    let mut error = std::ptr::null_mut();
    let ok =
        unsafe { wk::webkit_user_content_filter_store_remove_finish(store, result, &mut error) };
    if ok == glib_sys::GFALSE {
        eprintln!("remove filter: {}", take_error(error));
    }
}

/// Removes our filters (ct-) that the current lists no longer use.
unsafe extern "C" fn swept(
    source: *mut gobject_sys::GObject,
    result: *mut gio_sys::GAsyncResult,
    data: glib_sys::gpointer,
) {
    let wanted = unsafe { Box::from_raw(data as *mut Vec<String>) };
    let store = source as *mut wk::WebKitUserContentFilterStore;
    let ids =
        unsafe { wk::webkit_user_content_filter_store_fetch_identifiers_finish(store, result) };
    if ids.is_null() {
        return;
    }
    let mut n = 0;
    loop {
        let p = unsafe { *ids.add(n) };
        if p.is_null() {
            break;
        }
        let id = unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned();
        if id.starts_with("ct-") && !wanted.contains(&id) {
            unsafe {
                // WebKit refuses a remove without a callback (and keeps the list on disk).
                wk::webkit_user_content_filter_store_remove(
                    store,
                    p,
                    std::ptr::null_mut(),
                    Some(removed),
                    std::ptr::null_mut(),
                )
            };
        }
        n += 1;
    }
    unsafe { glib_sys::g_strfreev(ids) };
}

impl Engine for LinuxEngine {
    fn prepare(&self, core_dir: &Path) -> Result<(), String> {
        let files = super::rule_files(core_dir)?;
        let store_dir = core_dir.join("wk_filters");
        std::fs::create_dir_all(&store_dir).map_err(|e| e.to_string())?;
        let path =
            CString::new(store_dir.to_string_lossy().into_owned()).map_err(|e| e.to_string())?;
        // Kept for the app's life: the store backs the filters it hands out.
        let store = unsafe { wk::webkit_user_content_filter_store_new(path.as_ptr()) };
        if store.is_null() {
            return Err("no WebKitUserContentFilterStore".into());
        }
        let wanted: Vec<String> = files.iter().map(|(id, _)| id.clone()).collect();
        unsafe {
            wk::webkit_user_content_filter_store_fetch_identifiers(
                store,
                std::ptr::null_mut(),
                Some(swept),
                Box::into_raw(Box::new(wanted)) as _,
            )
        };
        let mut files: Vec<_> = files
            .into_iter()
            .map(|(id, path)| (id, path, &self.filters))
            .collect();
        if self.images.lock().unwrap().is_empty() {
            let path = core_dir.join(IMAGES_ID).with_extension("json");
            std::fs::write(&path, IMAGES_RULES).map_err(|e| e.to_string())?;
            files.push((IMAGES_ID.into(), path, &self.images));
        }
        for (id, path, filters) in files {
            let id = CString::new(id).map_err(|e| e.to_string())?;
            self.pending.fetch_add(1, Ordering::SeqCst);
            let job = Box::new(Job {
                store: store as usize,
                id,
                path,
                filters: filters.clone(),
                pending: self.pending.clone(),
                compiled: self.compiled.clone(),
                generation: self.generation.clone(),
            });
            let id_ptr = job.id.as_ptr();
            unsafe {
                wk::webkit_user_content_filter_store_load(
                    store,
                    id_ptr,
                    std::ptr::null_mut(),
                    Some(loaded),
                    Box::into_raw(job) as _,
                )
            };
        }
        self.started.store(true, Ordering::SeqCst);
        Ok(())
    }

    /// The set is emptied and loaded again; pages that navigate meanwhile get what is in, and every
    /// tab gets the whole set at its next document once the last filter is in.
    fn refresh(&self, core_dir: &Path) -> Result<(), String> {
        self.filters.lock().unwrap().clear();
        self.prepare(core_dir)
    }

    fn install(&self, webview: &tauri::Webview, tab: u32) -> Result<(), String> {
        let (filters, images, generation) = (
            self.filters.clone(),
            self.images.clone(),
            self.generation.clone(),
        );
        webview
            .with_webview(move |platform| {
                let view = platform.inner();
                let Some(manager) = view.user_content_manager() else {
                    eprintln!("no user content manager");
                    return;
                };
                // A page needs none of Tauri's scripts: without them a site cannot see
                // __TAURI_INTERNALS__ and tell the browser is Tauri. Ours stand in until the first
                // document answers (`nav` then sets that page's own).
                nav::set_scripts(
                    &manager,
                    pagekit::static_scripts(Post::Knock),
                    pagekit::frame_scripts(&crate::site_policy::Policy::default()),
                );
                // Cookies of other sites inside a page are refused everywhere: no engine sets
                // them per site, so Site settings has no row for them on desktop (P3 Task 1).
                if let Some(cookies) = view
                    .website_data_manager()
                    .and_then(|d| webkit2gtk::WebsiteDataManagerExt::cookie_manager(&d))
                {
                    webkit2gtk::CookieManagerExt::set_accept_policy(
                        &cookies,
                        webkit2gtk::CookieAcceptPolicy::NoThirdParty,
                    );
                }
                add_filters(&manager, &filters);
                nav::attach(&view, &manager, tab, filters, images, generation);
            })
            .map_err(|e| e.to_string())
    }

    /// WebKitGTK downloads for the view; the context's download-started reaches wry's handler.
    fn download(&self, webview: &tauri::Webview, url: &str) -> Result<(), String> {
        let url = url.to_string();
        webview
            .with_webview(move |platform| {
                use webkit2gtk::WebViewExt;
                let _ = platform.inner().download_uri(&url);
            })
            .map_err(|e| e.to_string())
    }

    fn load(
        &self,
        webview: &tauri::Webview,
        url: &url::Url,
        headers: &[(&str, &str)],
    ) -> Result<(), String> {
        if headers.is_empty() {
            return webview.navigate(url.clone()).map_err(|e| e.to_string());
        }
        let url = url.to_string();
        let headers: Vec<(String, String)> = headers
            .iter()
            .map(|(name, value)| (name.to_string(), value.to_string()))
            .collect();
        webview
            .with_webview(move |platform| {
                let request = webkit2gtk::URIRequest::new(&url);
                if let Some(list) = webkit2gtk::URIRequestExt::http_headers(&request) {
                    for (name, value) in &headers {
                        list.append(name, value);
                    }
                }
                platform.inner().load_request(&request);
            })
            .map_err(|e| e.to_string())
    }

    fn load_html(
        &self,
        webview: &tauri::Webview,
        html: &str,
        base_url: &str,
    ) -> Result<(), String> {
        let (html, base) = (html.to_string(), base_url.to_string());
        // No network answer comes for this document (nav.rs sets images there): its images as the
        // page's site and the data saver say now.
        let held = !crate::site_policy::for_url(&base).images;
        let images = self.images.clone();
        webview
            .with_webview(move |platform| {
                let view = platform.inner();
                if let Some(manager) = view.user_content_manager() {
                    hold_images(&manager, &images, held);
                }
                view.load_alternate_html(&html, &base, Some(&base));
            })
            .map_err(|e| e.to_string())
    }

    /// The page's script gives the image its address again while the filter is off. WebKit asks its
    /// filters in that moment and takes these calls in order, so no other image comes with it.
    fn show_image(&self, webview: &tauri::Webview, _tab: u32, url: &str) -> Result<(), String> {
        let (js, images) = (pagekit::image_event(url), self.images.clone());
        webview
            .with_webview(move |platform| {
                let view = platform.inner();
                let Some(manager) = view.user_content_manager() else {
                    return;
                };
                let held = holds_images(&manager);
                hold_images(&manager, &images, false);
                let none = None::<&webkit2gtk::gio::Cancellable>;
                view.evaluate_javascript(&js, None, None, none, |_| {});
                hold_images(&manager, &images, held);
            })
            .map_err(|e| e.to_string())
    }

    /// WebKitGTK's MHTML of the page.
    fn save_page(&self, webview: &tauri::Webview, path: &Path, done: super::Saved) {
        let path = path.to_path_buf();
        let finish = super::once(done);
        let failed = finish.clone();
        let result = webview.with_webview(move |platform| {
            let file = webkit2gtk::gio::File::for_path(&path);
            platform.inner().save_to_file(
                &file,
                webkit2gtk::SaveMode::Mhtml,
                None::<&webkit2gtk::gio::Cancellable>,
                move |r| finish(r.map_err(|e| e.to_string())),
            );
        });
        if let Err(e) = result {
            failed(Err(e.to_string()));
        }
    }

    fn hold(&self, shot: &crate::page_shot::Shot) -> Result<(), String> {
        shot::still(&shot.webview, true);
        Ok(())
    }

    fn picture(&self, shot: &crate::page_shot::Shot) -> Result<crate::page_shot::Picture, String> {
        crate::page_shot::stitch::<shot::Bitmap>(shot)
    }

    fn let_go(&self, webview: &tauri::Webview) {
        shot::still(webview, false);
    }

    fn ready(&self) -> bool {
        self.started.load(Ordering::SeqCst)
            && self.pending.load(Ordering::SeqCst) == 0
            && !self.filters.lock().unwrap().is_empty()
    }

    fn compiled(&self) -> usize {
        self.compiled.load(Ordering::SeqCst)
    }
}
