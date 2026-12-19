//! Browser windows (docs/superpowers/plans/2026-12-08-desktop-daily.md, Task 3): window `w<n>`
//! holds the chrome webview `chrome-w<n>` on top and the page webviews of its tabs below.
use ct_core::domain::model::WindowState;
use tauri::webview::WebviewBuilder;
use tauri::{AppHandle, LogicalPosition, LogicalSize, Manager, WebviewUrl, Window, WindowEvent};

use crate::layout;
use crate::tabs::Tabs;

/// The size of a window that has none saved, in logical px.
pub const DEFAULT_W: f64 = 1280.0;
pub const DEFAULT_H: f64 = 800.0;

pub fn label(n: u32) -> String {
    format!("w{n}")
}

pub fn chrome(n: u32) -> String {
    format!("chrome-w{n}")
}

/// The window number in a window label (`w3`) or a chrome label (`chrome-w3`).
pub fn number(label: &str) -> Option<u32> {
    label
        .strip_prefix("chrome-")
        .or_else(|| label.strip_prefix("overlay-"))
        .unwrap_or(label)
        .strip_prefix('w')?
        .parse()
        .ok()
}

/// e2e checks run out of sight: no window on screen, no Dock icon, no focus taken from whoever is
/// working on the Mac (owner, 8 December 2026).
pub fn checking() -> bool {
    cfg!(feature = "e2e") && std::env::var("CT_DESKTOP_CHECK").is_ok()
}

/// The primary monitor's work area in logical px: x, y, width, height.
fn work_area(app: &AppHandle) -> Option<(f64, f64, f64, f64)> {
    let m = app.primary_monitor().ok()??;
    let scale = m.scale_factor();
    let area = m.work_area();
    let at = area.position.to_logical::<f64>(scale);
    let size = area.size.to_logical::<f64>(scale);
    Some((at.x, at.y, size.width, size.height))
}

/// A first window with no saved place: 90% of the work area, centred (desktop browsers open large).
pub fn first_place((x, y, w, h): (f64, f64, f64, f64)) -> (f64, f64, f64, f64) {
    let (fw, fh) = ((w * 0.9).round(), (h * 0.9).round());
    (
        x + ((w - fw) / 2.0).round(),
        y + ((h - fh) / 2.0).round(),
        fw,
        fh,
    )
}

/// The window buttons, centred on the 36 px tab strip, 14 px from the left (what tao's
/// `traffic_light_position` does, which Tauri's plain `WindowBuilder` lacks). Public AppKit only.
#[cfg(target_os = "macos")]
fn traffic_lights(window: &Window) {
    use objc2::msg_send;
    use objc2::runtime::AnyObject;
    use objc2_foundation::{NSPoint, NSRect};
    let Ok(ns) = window.ns_window() else {
        return;
    };
    let ns = ns as *mut AnyObject;
    unsafe {
        // NSWindowCloseButton, NSWindowMiniaturizeButton, NSWindowZoomButton.
        let buttons: Vec<*mut AnyObject> = (0..3usize)
            .map(|kind| msg_send![ns, standardWindowButton: kind])
            .collect();
        if buttons.iter().any(|b| b.is_null()) {
            return;
        }
        let close: NSRect = msg_send![buttons[0], frame];
        let mini: NSRect = msg_send![buttons[1], frame];
        let space = mini.origin.x - close.origin.x;
        let superview: *mut AnyObject = msg_send![buttons[0], superview];
        let container: *mut AnyObject = msg_send![superview, superview];
        if container.is_null() {
            return;
        }
        let frame: NSRect = msg_send![ns, frame];
        let strip = layout::STRIP_H;
        let mut bar: NSRect = msg_send![container, frame];
        bar.size.height = strip;
        bar.origin.y = frame.size.height - strip;
        let _: () = msg_send![container, setFrame: bar];
        let y = ((strip - close.size.height) / 2.0).round();
        for (i, b) in buttons.iter().enumerate() {
            let origin = NSPoint::new(14.0 + i as f64 * space, y);
            let _: () = msg_send![*b, setFrameOrigin: origin];
        }
    }
}

/// Opens window `n` with its chrome, where `bounds` says (a saved session) or at the default size.
pub fn create(app: &AppHandle, n: u32, bounds: Option<&WindowState>) -> tauri::Result<Window> {
    let hidden = checking();
    let builder = tauri::window::WindowBuilder::new(app, label(n));
    // macOS (P1 Task 1, "full size like Chrome"): the content takes the whole window and the tab
    // strip sits in the title bar, the window buttons at its left (`traffic_lights`).
    #[cfg(target_os = "macos")]
    let builder = builder
        .title_bar_style(tauri::TitleBarStyle::Overlay)
        .hidden_title(true);
    let first = if hidden { None } else { work_area(app) };
    let (w, h) = match (bounds, first) {
        (Some(b), _) => (f64::from(b.width), f64::from(b.height)),
        (None, Some(area)) => {
            let (_, _, w, h) = first_place(area);
            (w, h)
        }
        (None, None) => (DEFAULT_W, DEFAULT_H),
    };
    let mut builder = builder
        .title("CTBrowser")
        .inner_size(w, h)
        .min_inner_size(640.0, 480.0)
        .visible(!hidden)
        .focused(!hidden);
    if let Some(b) = bounds {
        builder = builder
            .position(f64::from(b.x), f64::from(b.y))
            .maximized(b.maximized);
    } else if let Some(area) = first {
        let (x, y, _, _) = first_place(area);
        builder = builder.position(x, y);
    }
    let window = builder.build()?;
    #[cfg(target_os = "macos")]
    traffic_lights(&window);
    let chrome_view = WebviewBuilder::new(chrome(n), WebviewUrl::App("index.html".into()));
    // Windows: the same arguments as the pages (secure_dns/windows.rs).
    #[cfg(windows)]
    let chrome_view = match crate::core::folder(app) {
        Ok(data) => {
            chrome_view.additional_browser_args(&crate::secure_dns::windows::browser_args(&data))
        }
        Err(_) => chrome_view,
    };
    window.add_child(
        chrome_view,
        LogicalPosition::new(0.0, 0.0),
        LogicalSize::new(w, layout::top()),
    )?;
    crate::overlay::create(&window, n)?;
    let handle = app.clone();
    window.on_window_event(move |e| {
        let tabs = handle.state::<Tabs>();
        match e {
            WindowEvent::Resized(_) => {
                crate::overlay::hide(&handle, n);
                // Minimised: this window's incognito tabs lock (P4 Task 14).
                if handle
                    .get_window(&label(n))
                    .is_some_and(|w| w.is_minimized().unwrap_or(false))
                {
                    crate::incognito_lock::on_leave(
                        &handle,
                        crate::incognito_lock::Leave::Minimized,
                        Some(n),
                    );
                }
                // AppKit puts the window buttons back after a resize or full screen.
                #[cfg(target_os = "macos")]
                if let Some(w) = handle.get_window(&label(n)) {
                    traffic_lights(&w);
                }
                tabs.relayout(&handle, n);
                tabs.placed(&handle, n);
            }
            WindowEvent::Moved(_) => tabs.placed(&handle, n),
            WindowEvent::Focused(true) => tabs.set_focused(n),
            WindowEvent::CloseRequested { .. } => tabs.window_closing(&handle, n),
            WindowEvent::Destroyed => tabs.window_closed(&handle, n),
            _ => {}
        }
    });
    Ok(window)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn number_reads_window_and_chrome_labels() {
        assert_eq!(number("w3"), Some(3));
        assert_eq!(number("chrome-w3"), Some(3));
        assert_eq!(number("overlay-w3"), Some(3));
    }

    #[test]
    fn a_first_window_takes_90_percent_centred() {
        assert_eq!(
            first_place((0.0, 25.0, 1440.0, 875.0)),
            (72.0, 69.0, 1296.0, 788.0)
        );
        assert_eq!(number("tab-3"), None);
        assert_eq!(number("w"), None);
        assert_eq!(
            (label(3), chrome(3)),
            ("w3".to_string(), "chrome-w3".to_string())
        );
    }
}
