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

/// e2e windows stay hidden on the Mac only: GTK and WebView2 neither lay out nor paint a window
/// that was never shown (0 px, no frames), so Linux and Windows show theirs, under Xvfb or on a
/// test machine nobody works on.
pub fn hide_windows() -> bool {
    checking() && cfg!(target_os = "macos")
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
    let hidden = hide_windows();
    let builder = tauri::window::WindowBuilder::new(app, label(n));
    // macOS (P1 Task 1, "full size like Chrome"): the content takes the whole window and the tab
    // strip sits in the title bar, the window buttons at its left (`traffic_lights`).
    #[cfg(target_os = "macos")]
    let builder = builder
        .title_bar_style(tauri::TitleBarStyle::Overlay)
        .hidden_title(true);
    // Windows and Linux, as Chrome there: no title bar of the OS and no menu bar. The tab strip is
    // the title bar, its window buttons at its end (tabstrip.ts); the keys are shortcuts.rs's.
    #[cfg(not(target_os = "macos"))]
    let builder = builder.decorations(false);
    // e2e windows keep the default size wherever they run.
    let first = if checking() { None } else { work_area(app) };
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
    let _chrome_view = window.add_child(
        crate::secure_dns::with_arguments(app, chrome_view),
        LogicalPosition::new(0.0, 0.0),
        LogicalSize::new(w, layout::top()),
    )?;
    #[cfg(windows)]
    crate::shortcuts::watch(&_chrome_view);
    #[cfg(target_os = "linux")]
    edges(&_chrome_view);
    crate::overlay::create(&window, n)?;
    // Windows: Tauri resizes a window without a frame from its edges once it is made resizable.
    #[cfg(windows)]
    let _ = window.set_resizable(true);
    #[cfg(target_os = "linux")]
    crate::shortcuts::watch_window(&window);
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

/// Linux: a window without a frame resizes from 5 px at its edges, over whichever webview is there
/// (Tauri does this for a window's own webview only, and these are its children).
#[cfg(target_os = "linux")]
pub fn edges(webview: &tauri::Webview) {
    use gtk::gdk::{CursorType, EventMask, WindowEdge};
    use gtk::glib::Propagation;
    use gtk::prelude::*;

    /// The edge of `view`'s window at (x, y) on the screen, while the window can resize.
    fn edge(view: &webkit2gtk::WebView, x: f64, y: f64) -> Option<(gtk::gdk::Window, WindowEdge)> {
        let top = view.toplevel()?.downcast::<gtk::Window>().ok()?;
        if top.is_decorated() || !top.is_resizable() || top.is_maximized() {
            return None;
        }
        let gdk = top.window()?;
        // Full screen (a video, F11): the page reaches the screen's edges, which resize nothing.
        if gdk.state().contains(gtk::gdk::WindowState::FULLSCREEN) {
            return None;
        }
        let (left, top_y) = gdk.position();
        let border = f64::from(gdk.scale_factor() * 5);
        let (x, y) = (x - f64::from(left), y - f64::from(top_y));
        let (w, h) = (f64::from(gdk.width()), f64::from(gdk.height()));
        let (l, r, t, b) = (x < border, x >= w - border, y < border, y >= h - border);
        let at = match (l, r, t, b) {
            (true, _, true, _) => WindowEdge::NorthWest,
            (_, true, true, _) => WindowEdge::NorthEast,
            (true, _, _, true) => WindowEdge::SouthWest,
            (_, true, _, true) => WindowEdge::SouthEast,
            (true, ..) => WindowEdge::West,
            (_, true, ..) => WindowEdge::East,
            (_, _, true, _) => WindowEdge::North,
            (_, _, _, true) => WindowEdge::South,
            _ => return None,
        };
        Some((gdk, at))
    }

    fn cursor(at: WindowEdge) -> CursorType {
        match at {
            WindowEdge::NorthWest => CursorType::TopLeftCorner,
            WindowEdge::NorthEast => CursorType::TopRightCorner,
            WindowEdge::SouthWest => CursorType::BottomLeftCorner,
            WindowEdge::SouthEast => CursorType::BottomRightCorner,
            WindowEdge::West => CursorType::LeftSide,
            WindowEdge::East => CursorType::RightSide,
            WindowEdge::North => CursorType::TopSide,
            _ => CursorType::BottomSide,
        }
    }

    let _ = webview.with_webview(|p| {
        let view = p.inner();
        view.add_events(EventMask::POINTER_MOTION_MASK | EventMask::BUTTON_PRESS_MASK);
        view.connect_motion_notify_event(|view, event| {
            let (x, y) = event.root();
            match (edge(view, x, y), view.window()) {
                (Some((_, at)), Some(own)) => {
                    let shape = gtk::gdk::Cursor::for_display(&own.display(), cursor(at));
                    own.set_cursor(shape.as_ref());
                    Propagation::Stop
                }
                _ => Propagation::Proceed,
            }
        });
        view.connect_button_press_event(|view, event| {
            if event.button() != 1 {
                return Propagation::Proceed;
            }
            let (x, y) = event.root();
            match edge(view, x, y) {
                Some((gdk, at)) => {
                    gdk.begin_resize_drag(at, 1, x as i32, y as i32, event.time());
                    Propagation::Stop
                }
                None => Propagation::Proceed,
            }
        });
    });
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
