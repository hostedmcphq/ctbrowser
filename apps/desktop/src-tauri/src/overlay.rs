//! The overlay (docs/superpowers/plans/2026-12-09-desktop-p1-ui.md, Task 1): one webview per window
//! above the page webviews for what opens over a page — suggestions, the site and downloads panels,
//! the hover card. The chrome (88 px) cannot draw over the page; this webview, sized to the panel,
//! can. It carries the chrome's bundle and capability, and rests hidden at 1×1.
use std::collections::HashMap;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tauri::webview::WebviewBuilder;
use tauri::{
    AppHandle, Emitter, EventTarget, LogicalPosition, LogicalSize, Manager, WebviewUrl, Window,
};

/// A rectangle in a window, in logical px.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

pub fn label(n: u32) -> String {
    format!("overlay-w{n}")
}

/// What each window's overlay shows (kind and data), while it shows something. The overlay page
/// asks for it when it starts, so an opening sent before it listened is not lost.
type Shown = HashMap<u32, (String, serde_json::Value)>;
static SHOWN: Mutex<Option<Shown>> = Mutex::new(None);

/// Window `n`'s overlay, hidden until something opens.
pub fn create(window: &Window, n: u32) -> tauri::Result<()> {
    let view = window.add_child(
        WebviewBuilder::new(label(n), WebviewUrl::App("overlay.html".into())),
        LogicalPosition::new(0.0, 0.0),
        LogicalSize::new(1.0, 1.0),
    )?;
    view.hide()?;
    Ok(())
}

/// `r` inside a window `w`×`h`: cut to the window, then moved left and up until it fits.
pub fn clamp_rect(r: Rect, w: f64, h: f64) -> Rect {
    let (rw, rh) = (r.w.clamp(1.0, w.max(1.0)), r.h.clamp(1.0, h.max(1.0)));
    Rect {
        x: r.x.min(w - rw).max(0.0),
        y: r.y.min(h - rh).max(0.0),
        w: rw,
        h: rh,
    }
}

/// The overlay's view above every page of its window (pages made later would cover it).
fn raise(window: &Window, view: &tauri::Webview) {
    #[cfg(target_os = "macos")]
    {
        let _ = window;
        let _ = view.with_webview(|p| unsafe {
            use objc2::msg_send;
            use objc2::runtime::AnyObject;
            let web = p.inner() as *mut AnyObject;
            let parent: *mut AnyObject = msg_send![web, superview];
            if !parent.is_null() {
                // NSWindowAbove, relative to nothing: the top of its siblings.
                let _: () = msg_send![parent, addSubview: web, positioned: 1isize, relativeTo: std::ptr::null_mut::<AnyObject>()];
            }
            // Rounded corners from the view's own layer (public CALayer API).
            let _: () = msg_send![web, setWantsLayer: true];
            let layer: *mut AnyObject = msg_send![web, layer];
            if !layer.is_null() {
                let _: () = msg_send![layer, setCornerRadius: 12.0f64];
                let _: () = msg_send![layer, setMasksToBounds: true];
            }
        });
    }
    #[cfg(not(target_os = "macos"))]
    {
        // GTK and WebView2 put a re-added child on top.
        let _ = view.reparent(window);
    }
}

/// Opens kind `kind` in window `n`'s overlay at `rect` with `data` for the page to draw.
pub fn show(
    app: &AppHandle,
    n: u32,
    kind: &str,
    rect: Rect,
    data: serde_json::Value,
) -> Result<(), String> {
    // A sheet a page waits on stays under a tab's hover card; anything else replaces it, and the
    // page's request is dismissed.
    if kind == "hover" && shown(n).is_some_and(|k| crate::prompts::is_sheet(&k) || k == "picker") {
        return Ok(());
    }
    // Block element's panel gives way to any other: its picker leaves the page.
    if kind != "picker" && shown(n).as_deref() == Some("picker") {
        crate::picker::panel_closed(app);
    }
    if !crate::prompts::is_sheet(kind) {
        crate::prompts::dismiss_window(n);
    }
    let window = app
        .get_window(&crate::window::label(n))
        .ok_or("no such window")?;
    let view = app.get_webview(&label(n)).ok_or("no overlay")?;
    let scale = window.scale_factor().unwrap_or(1.0);
    let size = window
        .inner_size()
        .map_err(|e| e.to_string())?
        .to_logical::<f64>(scale);
    let r = clamp_rect(rect, size.width, size.height);
    raise(&window, &view);
    view.set_position(LogicalPosition::new(r.x, r.y))
        .map_err(|e| e.to_string())?;
    view.set_size(LogicalSize::new(r.w, r.h))
        .map_err(|e| e.to_string())?;
    view.show().map_err(|e| e.to_string())?;
    if kind != "suggest" && kind != "hover" {
        let _ = view.set_focus();
    }
    SHOWN
        .lock()
        .unwrap()
        .get_or_insert_with(HashMap::new)
        .insert(n, (kind.to_string(), data.clone()));
    let _ = app.emit_to(
        EventTarget::webview(label(n)),
        "overlay-open",
        serde_json::json!({ "kind": kind, "data": data }),
    );
    Ok(())
}

/// Closes window `n`'s overlay; its chrome hears `overlay-closed`.
pub fn hide(app: &AppHandle, n: u32) {
    let was = SHOWN
        .lock()
        .unwrap()
        .get_or_insert_with(HashMap::new)
        .remove(&n);
    if let Some(view) = app.get_webview(&label(n)) {
        let _ = view.hide();
        let _ = view.set_size(LogicalSize::new(1.0, 1.0));
    }
    crate::prompts::dismiss_window(n);
    if was.as_ref().is_some_and(|(kind, _)| kind == "picker") {
        crate::picker::panel_closed(app);
    }
    if let Some((kind, _)) = was {
        let _ = app.emit_to(EventTarget::webview(label(n)), "overlay-close", ());
        let _ = app.emit_to(
            EventTarget::webview(crate::window::chrome(n)),
            "overlay-closed",
            serde_json::json!({ "kind": kind }),
        );
    }
}

/// What window `n`'s overlay shows now.
pub fn shown(n: u32) -> Option<String> {
    Some(SHOWN.lock().unwrap().as_ref()?.get(&n)?.0.clone())
}

/// What window `n`'s overlay should draw now: kind and data, or None.
pub fn current(n: u32) -> Option<serde_json::Value> {
    let shown = SHOWN.lock().unwrap();
    let (kind, data) = shown.as_ref()?.get(&n)?;
    Some(serde_json::json!({ "kind": kind, "data": data }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamp_rect_keeps_panels_inside_the_window() {
        let r = |x, y, w, h| Rect { x, y, w, h };
        assert_eq!(
            clamp_rect(r(900.0, 50.0, 300.0, 200.0), 1000.0, 800.0),
            r(700.0, 50.0, 300.0, 200.0)
        );
        assert_eq!(
            clamp_rect(r(10.0, 100.0, 300.0, 2000.0), 1000.0, 800.0),
            r(10.0, 0.0, 300.0, 800.0)
        );
        assert_eq!(
            clamp_rect(r(-5.0, -5.0, 0.0, 0.0), 1000.0, 800.0),
            r(0.0, 0.0, 1.0, 1.0)
        );
    }
}
