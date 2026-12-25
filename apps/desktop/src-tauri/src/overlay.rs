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

/// What a window's overlay shows: the kind, what it draws, and where it was asked to be.
struct Open {
    kind: String,
    data: serde_json::Value,
    rect: Rect,
}

/// What each window's overlay shows, while it shows something. The overlay page asks for it when
/// it starts, so an opening sent before it listened is not lost.
static SHOWN: Mutex<Option<HashMap<u32, Open>>> = Mutex::new(None);

/// The corners of kind `kind`, in px: a sheet's are rounder than a panel's (styles/sheet.css).
fn radius(kind: &str) -> f64 {
    match kind {
        "bookmark" | "group" | "profiles" => 20.0,
        _ if crate::prompts::is_sheet(kind) => 20.0,
        _ => 12.0,
    }
}

/// Whether kind `kind` takes the keyboard when it shows over `was`. Suggestions and hover cards
/// never do; a panel shown again over itself has it already, and WebView2 would take it away and
/// back, and that blur closes the panel (overlay.ts).
fn takes_focus(kind: &str, was: Option<&str>) -> bool {
    kind != "suggest" && kind != "hover" && was != Some(kind)
}

/// Window `n`'s overlay, hidden until something opens.
pub fn create(window: &Window, n: u32) -> tauri::Result<()> {
    let view = WebviewBuilder::new(label(n), WebviewUrl::App("overlay.html".into()));
    let view = window.add_child(
        crate::secure_dns::with_arguments(window.app_handle(), view),
        LogicalPosition::new(0.0, 0.0),
        LogicalSize::new(1.0, 1.0),
    )?;
    view.hide()?;
    #[cfg(windows)]
    crate::shortcuts::watch(&view);
    #[cfg(target_os = "linux")]
    crate::window::edges(&view);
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

/// The overlay's view above every page of its window (pages made later would cover it), its
/// corners rounded by `corner` px.
fn raise(window: &Window, view: &tauri::Webview, corner: f64) {
    #[cfg(target_os = "macos")]
    {
        let _ = window;
        let _ = view.with_webview(move |p| unsafe {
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
                let _: () = msg_send![layer, setCornerRadius: corner];
                let _: () = msg_send![layer, setMasksToBounds: true];
            }
        });
    }
    #[cfg(target_os = "linux")]
    {
        let _ = corner;
        // GTK puts a re-added child on top.
        let _ = view.reparent(window);
    }
    // WebView2 would too, but SetParent hides and shows the view on the way: a panel already open
    // loses the keyboard, and its blur closes it (overlay.ts). Its host goes to the top in place.
    #[cfg(windows)]
    {
        let _ = (window, corner);
        let _ = view.with_webview(|p| unsafe {
            use windows::Win32::Foundation::HWND;
            use windows::Win32::UI::WindowsAndMessaging::{
                HWND_TOP, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowPos,
            };
            let mut host = HWND::default();
            if p.controller().ParentWindow(&mut host).is_ok() {
                let flags = SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE;
                let _ = SetWindowPos(host, Some(HWND_TOP), 0, 0, 0, 0, flags);
            }
        });
    }
}

/// Puts `view` at `rect`, moved and cut to fit its window.
fn place(window: &Window, view: &tauri::Webview, rect: Rect) -> Result<(), String> {
    let scale = window.scale_factor().unwrap_or(1.0);
    let size = window
        .inner_size()
        .map_err(|e| e.to_string())?
        .to_logical::<f64>(scale);
    let r = clamp_rect(rect, size.width, size.height);
    view.set_position(LogicalPosition::new(r.x, r.y))
        .map_err(|e| e.to_string())?;
    view.set_size(LogicalSize::new(r.w, r.h))
        .map_err(|e| e.to_string())
}

/// The sheet of kind `kind` in window `n` is drawn and is `height` px tall: its webview follows
/// (a long name or another language takes more lines). Another kind opened since: nothing.
pub fn fit(app: &AppHandle, n: u32, kind: &str, height: f64) -> Result<(), String> {
    let rect = {
        let mut shown = SHOWN.lock().unwrap();
        let Some(open) = shown
            .as_mut()
            .and_then(|s| s.get_mut(&n))
            .filter(|o| o.kind == kind)
        else {
            return Ok(());
        };
        open.rect.h = height;
        open.rect
    };
    let window = app
        .get_window(&crate::window::label(n))
        .ok_or("no such window")?;
    let view = app.get_webview(&label(n)).ok_or("no overlay")?;
    place(&window, &view, rect)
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
    let was = shown(n);
    // A panel shown again over itself is on top already: GTK's way up takes the view out and back,
    // and the blur on the way closes the panel (overlay.ts).
    if was.as_deref() != Some(kind) {
        raise(&window, &view, radius(kind));
    }
    place(&window, &view, rect)?;
    view.show().map_err(|e| e.to_string())?;
    if takes_focus(kind, was.as_deref()) {
        let _ = view.set_focus();
    }
    SHOWN
        .lock()
        .unwrap()
        .get_or_insert_with(HashMap::new)
        .insert(
            n,
            Open {
                kind: kind.to_string(),
                data: data.clone(),
                rect,
            },
        );
    let _ = app.emit_to(
        EventTarget::webview(label(n)),
        "overlay-open",
        serde_json::json!({ "kind": kind, "data": data }),
    );
    Ok(())
}

/// Closes window `n`'s overlay; its chrome hears `overlay-closed`.
pub fn hide(app: &AppHandle, n: u32) {
    close(app, n, false);
}

/// `hide`; with `back` the chrome takes the keyboard again.
pub fn close(app: &AppHandle, n: u32, back: bool) {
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
    if was.as_ref().is_some_and(|o| o.kind == "picker") {
        crate::picker::panel_closed(app);
    }
    if let Some(Open { kind, .. }) = was {
        let _ = app.emit_to(EventTarget::webview(label(n)), "overlay-close", ());
        let chrome = crate::window::chrome(n);
        if back && let Some(view) = app.get_webview(&chrome) {
            let _ = view.set_focus();
        }
        let _ = app.emit_to(
            EventTarget::webview(chrome),
            "overlay-closed",
            serde_json::json!({ "kind": kind, "back": back }),
        );
    }
}

/// What window `n`'s overlay shows now.
pub fn shown(n: u32) -> Option<String> {
    Some(SHOWN.lock().unwrap().as_ref()?.get(&n)?.kind.clone())
}

/// What window `n`'s overlay should draw now: kind and data, or None.
pub fn current(n: u32) -> Option<serde_json::Value> {
    let shown = SHOWN.lock().unwrap();
    let open = shown.as_ref()?.get(&n)?;
    Some(serde_json::json!({ "kind": open.kind, "data": open.data }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_panel_shown_again_keeps_the_keyboard_it_has() {
        assert!(takes_focus("group", None));
        assert!(takes_focus("group", Some("hover")));
        assert!(takes_focus("tabsearch", Some("group")));
        assert!(!takes_focus("group", Some("group")), "already has it");
        assert!(!takes_focus("suggest", None));
        assert!(!takes_focus("hover", None));
    }

    #[test]
    fn sheets_are_rounder_than_panels() {
        for kind in [
            "bookmark",
            "group",
            "profiles",
            "signin",
            "permission",
            "app",
        ] {
            assert_eq!(radius(kind), 20.0, "{kind}");
        }
        for kind in [
            "site",
            "downloads",
            "suggest",
            "picker",
            "tabsearch",
            "hover",
        ] {
            assert_eq!(radius(kind), 12.0, "{kind}");
        }
    }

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
