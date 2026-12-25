//! A page webview below the chrome. It starts on about:blank, gets the engine's blocking, and only
//! then navigates, so its first page never loads without the filters (docs/decisions/2026-12-08-g-desktop.md).
use tauri::webview::WebviewBuilder;
use tauri::{LogicalPosition, LogicalSize, Manager, Url, Webview, WebviewUrl, Window};

use crate::engine::Engine;
use crate::layout;

/// Creates `label` (tab `tab`) in `window` showing `url` (None: it stays blank), on the web data of
/// `profile` (an incognito tab's is its own); `customize` adds the caller's handlers.
#[allow(clippy::too_many_arguments)]
pub fn create(
    window: &Window,
    label: &str,
    tab: u32,
    url: Option<&Url>,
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
    // macOS: a profile's store opened here, so its first page already goes through Secure DNS.
    #[cfg(target_os = "macos")]
    let _store = objc2::MainThreadMarker::new()
        .filter(|_| !incognito)
        .map(|mtm| crate::profiles::page_store(profile, mtm));
    let builder = if incognito {
        // macOS: every incognito tab on one shared jar (crate::incognito).
        #[cfg(target_os = "macos")]
        match crate::incognito::configuration() {
            Some(config) => builder.with_webview_configuration(config),
            None => builder,
        }
        // Linux: on an open incognito tab's context, the same one jar.
        #[cfg(target_os = "linux")]
        match crate::incognito::related() {
            Some(view) => builder.with_related_view(view),
            None => builder,
        }
        #[cfg(not(any(target_os = "macos", target_os = "linux")))]
        builder
    } else {
        crate::profiles::on_web_data(window.app_handle(), builder, profile)?
    };
    let builder = crate::secure_dns::with_arguments(window.app_handle(), builder);
    let webview = window.add_child(builder, LogicalPosition::new(x, y), LogicalSize::new(w, h))?;
    #[cfg(target_os = "linux")]
    {
        if incognito {
            crate::incognito::opened(&webview);
        }
        crate::downloads::watch(&webview, tab);
        crate::window::edges(&webview);
    }
    #[cfg(windows)]
    crate::shortcuts::watch(&webview);
    if let Err(e) = engine.install(&webview, tab) {
        eprintln!("engine install failed for {label}: {e}");
    }
    crate::secure_dns::configure_page(&webview, incognito);
    let Some(url) = url else {
        return Ok(webview);
    };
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
