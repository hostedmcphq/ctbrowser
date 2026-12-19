//! A page webview below the chrome. It starts on about:blank, gets the engine's blocking, and only
//! then navigates, so its first page never loads without the filters (docs/decisions/2026-12-08-g-desktop.md).
use tauri::webview::WebviewBuilder;
use tauri::{LogicalPosition, LogicalSize, Url, Webview, WebviewUrl, Window};

#[cfg(windows)]
use tauri::Manager;

use crate::engine::Engine;
use crate::layout;

/// Creates `label` (tab `tab`) in `window` showing `url`, on the web data of `profile` (an incognito
/// tab's is its own); `customize` adds the caller's handlers.
#[allow(clippy::too_many_arguments)]
pub fn create(
    window: &Window,
    label: &str,
    tab: u32,
    url: &Url,
    profile: &str,
    incognito: bool,
    engine: &dyn Engine,
    customize: impl FnOnce(WebviewBuilder<tauri::Wry>) -> WebviewBuilder<tauri::Wry>,
) -> tauri::Result<Webview> {
    let scale = window.scale_factor().unwrap_or(1.0);
    let size = window.inner_size()?.to_logical::<f64>(scale);
    let (x, y, w, h) = layout::page_bounds(size.width, size.height);
    let builder = customize(
        WebviewBuilder::new(
            label,
            WebviewUrl::External("about:blank".parse().expect("about:blank")),
        )
        .incognito(incognito),
    );
    // macOS: every incognito tab on one shared jar (crate::incognito).
    #[cfg(target_os = "macos")]
    let _store = objc2::MainThreadMarker::new()
        .filter(|_| !incognito)
        .map(|mtm| crate::profiles::page_store(profile, mtm));
    #[cfg(target_os = "macos")]
    let builder = match crate::incognito::configuration().filter(|_| incognito) {
        Some(config) => builder.with_webview_configuration(config),
        // A profile's tabs on its own store, opened above so its first page already goes through
        // Secure DNS. Main has no identifier: the default store.
        None => match crate::profiles::uuid_bytes(profile) {
            Some(id) if !incognito => builder.profile_identifier(id),
            _ => builder,
        },
    };
    // Windows: every webview of the run starts with the same arguments (secure_dns/windows.rs).
    #[cfg(windows)]
    let builder = match crate::core::folder(window.app_handle()) {
        Ok(data) => {
            builder.additional_browser_args(&crate::secure_dns::windows::browser_args(&data))
        }
        Err(_) => builder,
    };
    let webview = window.add_child(builder, LogicalPosition::new(x, y), LogicalSize::new(w, h))?;
    if let Err(e) = engine.install(&webview, tab) {
        eprintln!("engine install failed for {label}: {e}");
    }
    crate::secure_dns::configure_page(&webview, incognito);
    // An offline copy (offline.rs): each engine has its own way to a local file.
    match url.to_file_path() {
        Ok(path) if url.scheme() == "file" => {
            if let Err(e) = engine.open_file(&webview, &path) {
                eprintln!("offline copy {label}: {e}");
            }
        }
        // The first page is a load the app starts: with the privacy headers.
        _ => engine
            .load(&webview, url, &crate::privacy::load_headers(url))
            .map_err(|e| tauri::Error::Io(std::io::Error::other(e)))?,
    }
    Ok(webview)
}
