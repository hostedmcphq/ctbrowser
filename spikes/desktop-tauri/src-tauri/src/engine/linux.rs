//! Linux: the core's WebKit content blocker JSON (the same as iOS and macOS) saved into a
//! WebKitUserContentFilterStore once, then added to each tab's WebKitUserContentManager before it
//! navigates. webkit2gtk 3.1.0 leaves these functions out of its safe API, so they are called
//! through webkit2gtk-sys (WebKitGTK 2.24+ C API).
use std::ffi::CString;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use glib::translate::ToGlibPtr;
use webkit2gtk::WebViewExt;
use webkit2gtk_sys as wk;

use super::Engine;

/// Saved filters as raw `WebKitUserContentFilter*` (one reference each, never released while the
/// app runs). Only touched on the GTK main thread: in the save callback and in `with_webview`.
#[derive(Default)]
pub struct LinuxEngine {
    filters: Arc<Mutex<Vec<usize>>>,
    pending: Arc<AtomicUsize>,
    started: AtomicBool,
}

struct Save {
    filters: Arc<Mutex<Vec<usize>>>,
    pending: Arc<AtomicUsize>,
    id: String,
}

unsafe extern "C" fn saved(source: *mut gobject_sys::GObject, result: *mut gio_sys::GAsyncResult, data: glib_sys::gpointer) {
    let save = unsafe { Box::from_raw(data as *mut Save) };
    let mut error: *mut glib_sys::GError = std::ptr::null_mut();
    let filter = unsafe {
        wk::webkit_user_content_filter_store_save_finish(source as *mut wk::WebKitUserContentFilterStore, result, &mut error)
    };
    if filter.is_null() {
        let message = if error.is_null() { "unknown".into() } else { unsafe { std::ffi::CStr::from_ptr((*error).message) }.to_string_lossy().into_owned() };
        eprintln!("save {} failed: {message}", save.id);
    } else {
        save.filters.lock().unwrap().push(filter as usize);
    }
    save.pending.fetch_sub(1, Ordering::SeqCst);
}

impl Engine for LinuxEngine {
    fn prepare(&self, core_dir: &Path) -> Result<(), String> {
        let dir = core_dir.join("content_rules");
        let answer = ct_core::platform::dispatch::call(
            "adblock.contentRules",
            &serde_json::json!({"dir": dir.to_string_lossy(), "force": true}).to_string(),
        );
        let v: serde_json::Value = serde_json::from_str(&answer).map_err(|e| e.to_string())?;
        let info = v.get("ok").ok_or_else(|| format!("contentRules: {answer}"))?;
        let mut files: Vec<String> = info["files"].as_array().into_iter().flatten().filter_map(|f| f.as_str().map(String::from)).collect();
        files.extend(info["user_file"].as_str().map(String::from));
        let store_dir = core_dir.join("wk_filters");
        std::fs::create_dir_all(&store_dir).map_err(|e| e.to_string())?;
        let path = CString::new(store_dir.to_string_lossy().into_owned()).map_err(|e| e.to_string())?;
        let store = unsafe { wk::webkit_user_content_filter_store_new(path.as_ptr()) };
        if store.is_null() {
            return Err("no WebKitUserContentFilterStore".into());
        }
        for (n, name) in files.iter().enumerate() {
            let file = if Path::new(name).is_absolute() { name.into() } else { dir.join(name) };
            let json = std::fs::read(&file).map_err(|e| format!("{}: {e}", file.display()))?;
            let id = format!("ct-{n}");
            let cid = CString::new(id.clone()).unwrap();
            let save = Box::new(Save { filters: self.filters.clone(), pending: self.pending.clone(), id });
            self.pending.fetch_add(1, Ordering::SeqCst);
            unsafe {
                let bytes = glib_sys::g_bytes_new(json.as_ptr() as glib_sys::gconstpointer, json.len());
                wk::webkit_user_content_filter_store_save(
                    store,
                    cid.as_ptr(),
                    bytes,
                    std::ptr::null_mut(),
                    Some(saved),
                    Box::into_raw(save) as glib_sys::gpointer,
                );
                glib_sys::g_bytes_unref(bytes);
            }
        }
        self.started.store(true, Ordering::SeqCst);
        Ok(())
    }

    fn install(&self, webview: &tauri::Webview) -> Result<(), String> {
        let filters = self.filters.clone();
        webview
            .with_webview(move |platform| {
                let Some(manager) = platform.inner().user_content_manager() else {
                    eprintln!("no user content manager");
                    return;
                };
                let raw: *mut wk::WebKitUserContentManager = manager.to_glib_none().0;
                for f in filters.lock().unwrap().iter() {
                    unsafe { wk::webkit_user_content_manager_add_filter(raw, *f as *mut wk::WebKitUserContentFilter) };
                }
            })
            .map_err(|e| e.to_string())
    }

    fn ready(&self) -> bool {
        self.started.load(Ordering::SeqCst) && self.pending.load(Ordering::SeqCst) == 0 && !self.filters.lock().unwrap().is_empty()
    }
}
