//! Mac App Store and Microsoft Store screenshots (docs/marketing/store-shots.md, Mac and
//! Windows): `CT_DESKTOP_CHECK=shots` with `CT_DESKTOP_SHOTS=<dir>` and `CT_DESKTOP_LOCALE=<tag>`.
//! The real filter lists and the demo news site, in a 1440 × 900 window (hidden on the Mac).
//! Each scene's folder holds one PNG per webview (`chrome`, `page`, `overlay`), taken at 2× by
//! the engine itself (WebKit's snapshot, WebView2's DevTools protocol) and never from the screen,
//! and `frames.json` with where each sits in the window, bottom first; tool/make_store_shots.py
//! --mac or --windows lays them out again.
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{Value, json};
use tauri::{AppHandle, LogicalSize, Manager};

use super::{chrome_eval_in, first, on_main, open, overlay_eval, poll_for, report, reset};
use crate::tabs::Tabs;
use crate::{Shell, window};

const DEMO: &str = "https://riverside-daily.pages.dev/";
const ARTICLES: [&str; 3] = ["bakeries.html", "football.html", "weather.html"];
pub const SIZE: (f64, f64) = (1440.0, 900.0);
const SCALE: f64 = 2.0;

/// One webview's picture: its PNG and whether every pixel had the same colour.
struct Picture {
    png: Vec<u8>,
    blank: bool,
}

pub fn run(app: &AppHandle) -> bool {
    let Some(dir) = std::env::var_os("CT_DESKTOP_SHOTS").map(PathBuf::from) else {
        report(json!({"check": "shots", "pass": false, "error": "CT_DESKTOP_SHOTS is not set"}));
        return false;
    };
    let w = first(app);
    let light = set_light(app);
    let sized = resize(app, w);
    let lists = filters(app);
    let mut scenes = Vec::new();

    // 1: the site panel over the demo page, with the page's blocked count.
    let a = reset(app);
    let page = navigate(app, a, DEMO);
    std::thread::sleep(Duration::from_secs(3));
    let blocked = tab(app, a).map_or(0, |t| t.blocked);
    chrome_eval_in(
        app,
        w,
        "document.querySelector('ct-toolbar .shield-button').click(); 1",
    );
    let panel = poll_for(Duration::from_secs(10), || {
        crate::overlay::shown(w).as_deref() == Some("site")
    });
    std::thread::sleep(Duration::from_millis(800));
    scenes.push(scene(app, w, a, &dir, "1_shield"));

    // 2a and 2b: the same page with blocking off for the site, then on again.
    let switch = |app: &AppHandle| {
        overlay_eval(app, w, "document.querySelector('.site-switch').click(); 1");
    };
    switch(app);
    let off = poll_for(Duration::from_secs(10), || {
        tab(app, a).is_some_and(|t| !t.site_enabled)
    });
    close_overlay(app, w);
    let reloaded_off = reload(app, a);
    scenes.push(scene(app, w, a, &dir, "2a_off"));
    chrome_eval_in(
        app,
        w,
        "document.querySelector('ct-toolbar .shield-button').click(); 1",
    );
    poll_for(Duration::from_secs(10), || {
        crate::overlay::shown(w).is_some()
    });
    switch(app);
    let on = poll_for(Duration::from_secs(10), || {
        tab(app, a).is_some_and(|t| t.site_enabled)
    });
    close_overlay(app, w);
    let reloaded_on = reload(app, a);
    scenes.push(scene(app, w, a, &dir, "2b_on"));

    // 3: four article tabs and the tab search panel.
    let mut tabs = vec![a];
    for article in ARTICLES {
        let id = open(app, format!("{DEMO}{article}"));
        settled(app, id);
        tabs.push(id);
    }
    on_main(app, move |x| x.state::<Tabs>().activate(x, a));
    std::thread::sleep(Duration::from_millis(800));
    chrome_eval_in(
        app,
        w,
        "(() => { const b = document.querySelector('ct-tabstrip .tab-search'); if (b) b.click(); return !!b })()",
    );
    let search = poll_for(Duration::from_secs(10), || {
        crate::overlay::shown(w).is_some()
    });
    std::thread::sleep(Duration::from_millis(800));
    scenes.push(scene(app, w, a, &dir, "3_tabs"));
    close_overlay(app, w);

    // 4: a new incognito tab (its blank page explains what incognito keeps).
    on_main(app, |x| crate::menu::run(x, "new-incognito-tab"));
    std::thread::sleep(Duration::from_millis(1500));
    let incognito = on_main(app, move |x| {
        let s = x.state::<Tabs>().snapshot(w);
        s.active
            .filter(|id| s.tabs.iter().any(|t| t.id == *id && t.incognito))
    });
    // The new tab focuses the omnibox: the shot shows the page, not a caret.
    chrome_eval_in(app, w, "document.activeElement?.blur(); 1");
    std::thread::sleep(Duration::from_millis(500));
    scenes.push(scene(app, w, incognito.unwrap_or(a), &dir, "4_incognito"));
    if let Some(id) = incognito {
        let _ = on_main(app, move |x| x.state::<Tabs>().close(x, id));
    }

    // 5: Settings › Ad blocking.
    on_main(app, move |x| x.state::<Tabs>().activate(x, a));
    let screen = open(app, String::new());
    let shown = on_main(app, move |x| {
        x.state::<Tabs>()
            .show_screen(x, screen, "ctbrowser://adblock")
            .is_ok()
    });
    std::thread::sleep(Duration::from_secs(2));
    scenes.push(scene(app, w, screen, &dir, "5_adblock"));

    let taken = scenes.iter().all(|s| s["ok"] == true);
    let pass = light
        && sized
        && lists
        && page
        && blocked > 0
        && panel
        && off
        && reloaded_off
        && on
        && reloaded_on
        && tabs.len() == 4
        && search
        && incognito.is_some()
        && shown
        && taken;
    report(
        json!({"check": "shots", "pass": pass, "light": light, "sized": sized,
        "lists": lists, "page": page, "blocked": blocked, "panel": panel, "off": off,
        "on": on, "search": search, "incognito": incognito.is_some(), "scenes": scenes}),
    );
    pass
}

fn tab(app: &AppHandle, id: u32) -> Option<crate::tablist::TabInfo> {
    on_main(app, move |x| x.state::<Tabs>().tab(id))
}

/// Light appearance, as the iPhone and Android shots.
fn set_light(app: &AppHandle) -> bool {
    let saved = ct_core::api::settings::get_settings().and_then(|mut s| {
        s.theme = "light".into();
        ct_core::api::settings::save_settings(s)
    });
    on_main(app, crate::settings_applied);
    saved.is_ok()
}

/// The window at SIZE, and really so: Windows stops a window at the screen's edge, and the shots
/// are laid out from SIZE. There it also goes to the top left, so none of it is off the screen.
fn resize(app: &AppHandle, w: u32) -> bool {
    let set = on_main(app, move |x| {
        x.get_window(&window::label(w)).is_some_and(|win| {
            #[cfg(windows)]
            let _ = win.set_position(tauri::LogicalPosition::new(0.0, 0.0));
            win.set_size(LogicalSize::new(SIZE.0, SIZE.1)).is_ok()
        })
    });
    set && poll_for(Duration::from_secs(5), || {
        on_main(app, move |x| {
            let win = x.get_window(&window::label(w))?;
            let scale = win.scale_factor().ok()?;
            Some(win.inner_size().ok()?.to_logical::<f64>(scale))
        })
        .is_some_and(|s| (s.width - SIZE.0).abs() < 1.0 && (s.height - SIZE.1).abs() < 1.0)
    })
}

/// The real lists (EasyList, EasyPrivacy, the locale's list), downloaded and compiled.
fn filters(app: &AppHandle) -> bool {
    let updated = crate::updater::run(app, true).is_ok_and(|r| r.updated > 0);
    std::thread::sleep(Duration::from_secs(1));
    let ready = poll_for(Duration::from_secs(120), || {
        on_main(app, |x| x.state::<Shell>().engine.ready())
    });
    std::thread::sleep(Duration::from_secs(2));
    updated && ready
}

fn navigate(app: &AppHandle, id: u32, url: &str) -> bool {
    let url = url.to_string();
    on_main(app, move |x| x.state::<Tabs>().navigate(x, id, &url)).is_ok() && settled(app, id)
}

/// The tab has finished loading a web page (30 s at most).
fn settled(app: &AppHandle, id: u32) -> bool {
    std::thread::sleep(Duration::from_millis(300));
    poll_for(Duration::from_secs(30), || {
        tab(app, id).is_some_and(|t| !t.loading && t.url.starts_with("https://"))
    })
}

fn reload(app: &AppHandle, id: u32) -> bool {
    let reloaded = on_main(app, move |x| {
        x.get_webview(&format!("tab-{id}"))
            .is_some_and(|v| v.eval("location.reload()").is_ok())
    });
    let done = reloaded && settled(app, id);
    std::thread::sleep(Duration::from_secs(3));
    done
}

fn close_overlay(app: &AppHandle, w: u32) {
    on_main(app, move |x| crate::overlay::hide(x, w));
    std::thread::sleep(Duration::from_millis(500));
}

/// Window `w`'s webviews now: the page of tab `id` (when the chrome does not cover it), the
/// chrome, and the overlay while it shows. Writes `<dir>/<name>/` and says what it took.
fn scene(app: &AppHandle, w: u32, id: u32, dir: &Path, name: &str) -> Value {
    let out = dir.join(name);
    let _ = std::fs::create_dir_all(&out);
    let covers = tab(app, id).is_none_or(|t| crate::layout::chrome_fills(&t));
    let mut labels = Vec::new();
    if !covers {
        labels.push(("page", format!("tab-{id}")));
    }
    labels.push(("chrome", window::chrome(w)));
    if crate::overlay::shown(w).is_some() {
        labels.push(("overlay", crate::overlay::label(w)));
    }
    let mut views = Vec::new();
    let mut ok = true;
    for (view, label) in labels {
        let frame = frame(app, w, &label);
        let picture = snapshot(app, &label);
        match (frame, picture) {
            (Some([x, y, fw, fh]), Some(p)) => {
                ok &= !p.blank && std::fs::write(out.join(format!("{view}.png")), &p.png).is_ok();
                views.push(
                    json!({"name": view, "x": x, "y": y, "w": fw, "h": fh, "blank": p.blank}),
                );
            }
            _ => {
                ok = false;
                views.push(json!({"name": view, "missing": true}));
            }
        }
    }
    let frames = json!({"window": [SIZE.0, SIZE.1], "scale": SCALE, "views": views});
    ok &= std::fs::write(out.join("frames.json"), frames.to_string()).is_ok();
    json!({"scene": name, "ok": ok, "views": views})
}

/// Where webview `label` sits in window `w`, in logical px: x, y, width, height.
fn frame(app: &AppHandle, w: u32, label: &str) -> Option<[f64; 4]> {
    let label = label.to_string();
    on_main(app, move |x| {
        let scale = x.get_window(&window::label(w))?.scale_factor().ok()?;
        let view = x.get_webview(&label)?;
        let at = view.position().ok()?.to_logical::<f64>(scale);
        let size = view.size().ok()?.to_logical::<f64>(scale);
        Some([at.x, at.y, size.width, size.height])
    })
}

/// WebKit's snapshot of webview `label`, drawn at 2× into a PNG.
#[cfg(target_os = "macos")]
fn snapshot(app: &AppHandle, label: &str) -> Option<Picture> {
    use objc2::msg_send;
    use objc2::runtime::AnyObject;
    let (tx, rx) = std::sync::mpsc::channel::<Option<Picture>>();
    let view = on_main(app, {
        let label = label.to_string();
        move |x| x.get_webview(&label)
    })?;
    view.with_webview(move |platform| unsafe {
        let web_view = platform.inner() as *mut AnyObject;
        let done = block2::RcBlock::new(move |image: *mut AnyObject, _error: *mut AnyObject| {
            let _ = tx.send(png(image));
        });
        let _: () = msg_send![web_view, takeSnapshotWithConfiguration: std::ptr::null_mut::<AnyObject>(), completionHandler: &*done];
    })
    .ok()?;
    rx.recv_timeout(Duration::from_secs(10)).ok().flatten()
}

/// WebView2's own picture of webview `label` (the DevTools protocol), drawn at 2× into a PNG.
/// The clip counts from the top of the document: every scene shows its pages unscrolled.
#[cfg(windows)]
fn snapshot(app: &AppHandle, label: &str) -> Option<Picture> {
    use webview2_com::CallDevToolsProtocolMethodCompletedHandler;
    use windows_core::HSTRING;
    let view = on_main(app, {
        let label = label.to_string();
        move |x| x.get_webview(&label)
    })?;
    let screen = view.window().scale_factor().ok()?;
    let size = view.size().ok()?.to_logical::<f64>(screen);
    // The protocol counts in pixels of a screen without scaling, as engine/windows.rs `picture`.
    let asked = json!({
        "format": "png",
        "clip": {"x": 0, "y": 0, "width": size.width, "height": size.height, "scale": SCALE / screen},
    })
    .to_string();
    let (tx, rx) = std::sync::mpsc::channel::<Option<Vec<u8>>>();
    view.with_webview(move |platform| unsafe {
        let answer = tx.clone();
        let started = (|| -> windows_core::Result<()> {
            let core = platform.controller().CoreWebView2()?;
            let handler =
                CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |hr, json| {
                    let png = hr.ok().and_then(|_| {
                        use base64::Engine as _;
                        let v: Value = serde_json::from_str(&json).ok()?;
                        base64::engine::general_purpose::STANDARD
                            .decode(v["data"].as_str()?)
                            .ok()
                    });
                    let _ = answer.send(png);
                    Ok(())
                }));
            core.CallDevToolsProtocolMethod(
                &HSTRING::from("Page.captureScreenshot"),
                &HSTRING::from(asked.as_str()),
                &handler,
            )
        })();
        if started.is_err() {
            let _ = tx.send(None);
        }
    })
    .ok()?;
    let png = rx.recv_timeout(Duration::from_secs(10)).ok().flatten()?;
    let blank = looks_blank(&png);
    Some(Picture { png, blank })
}

/// The protocol hands over a PNG, not pixels: one of a single colour packs to about a thousandth
/// of its raw size, a real view (text, icons, pictures) to far less than a hundredth. The width
/// and height come from the IHDR chunk, right after the signature.
#[cfg(any(windows, test))]
fn looks_blank(png: &[u8]) -> bool {
    let (Some(w), Some(h)) = (png.get(16..20), png.get(20..24)) else {
        return true;
    };
    let side = |b: &[u8]| u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as usize;
    let raw = side(w) * side(h) * 4;
    png.get(12..16) != Some(b"IHDR") || png.len() * 400 < raw || raw == 0
}

#[cfg(not(any(target_os = "macos", windows)))]
fn snapshot(_app: &AppHandle, _label: &str) -> Option<Picture> {
    None
}

/// `image` (an NSImage) drawn into a 2× RGBA bitmap, as PNG; public AppKit only.
#[cfg(target_os = "macos")]
unsafe fn png(image: *mut objc2::runtime::AnyObject) -> Option<Picture> {
    use std::ffi::c_char;

    use objc2::msg_send;
    use objc2::rc::Retained;
    use objc2::runtime::{AnyClass, AnyObject};
    use objc2_foundation::{NSDictionary, NSPoint, NSRect, NSSize, NSString};
    if image.is_null() {
        return None;
    }
    unsafe {
        let size: NSSize = msg_send![image, size];
        let (pw, ph) = (
            (size.width * SCALE).round() as isize,
            (size.height * SCALE).round() as isize,
        );
        if pw <= 0 || ph <= 0 {
            return None;
        }
        let class = AnyClass::get(c"NSBitmapImageRep")?;
        let space = NSString::from_str("NSDeviceRGBColorSpace");
        let rep: *mut AnyObject = msg_send![class, alloc];
        let rep: *mut AnyObject = msg_send![rep,
            initWithBitmapDataPlanes: std::ptr::null_mut::<*mut c_char>(),
            pixelsWide: pw,
            pixelsHigh: ph,
            bitsPerSample: 8isize,
            samplesPerPixel: 4isize,
            hasAlpha: true,
            isPlanar: false,
            colorSpaceName: &*space,
            bytesPerRow: 0isize,
            bitsPerPixel: 0isize];
        let rep: Retained<AnyObject> = Retained::from_raw(rep)?;
        let _: () = msg_send![&*rep, setSize: size];
        let context = AnyClass::get(c"NSGraphicsContext")?;
        let ctx: *mut AnyObject = msg_send![context, graphicsContextWithBitmapImageRep: &*rep];
        let _: () = msg_send![context, saveGraphicsState];
        let _: () = msg_send![context, setCurrentContext: ctx];
        let rect = NSRect::new(NSPoint::new(0.0, 0.0), size);
        let _: () = msg_send![image, drawInRect: rect];
        let _: () = msg_send![context, restoreGraphicsState];
        let data: *mut c_char = msg_send![&*rep, bitmapData];
        let row: isize = msg_send![&*rep, bytesPerRow];
        if data.is_null() {
            return None;
        }
        let bytes = std::slice::from_raw_parts(data as *const u8, (row * ph) as usize);
        let first = &bytes[..4];
        let blank = bytes
            .chunks(row as usize)
            .all(|line| line[..(pw as usize) * 4].chunks(4).all(|p| p == first));
        let props = NSDictionary::<NSString, AnyObject>::new();
        // NSBitmapImageFileTypePNG.
        let png: *mut AnyObject =
            msg_send![&*rep, representationUsingType: 4usize, properties: &*props];
        if png.is_null() {
            return None;
        }
        let len: usize = msg_send![png, length];
        let ptr: *const std::ffi::c_void = msg_send![png, bytes];
        Some(Picture {
            png: std::slice::from_raw_parts(ptr as *const u8, len).to_vec(),
            blank,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::looks_blank;

    /// A PNG's first 24 bytes (signature, IHDR length and name, width, height), then `len` in all.
    fn png(w: u32, h: u32, len: usize) -> Vec<u8> {
        let mut b = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
        b.extend(w.to_be_bytes());
        b.extend(h.to_be_bytes());
        b.resize(len, 0);
        b
    }

    #[test]
    fn a_one_colour_window_packs_too_small_to_be_a_view() {
        // 2880 × 1800 of one colour: about 20 KB, as zlib packs it at best.
        assert!(looks_blank(&png(2880, 1800, 20_000)));
    }

    #[test]
    fn a_window_with_text_and_pictures_is_not_blank() {
        assert!(!looks_blank(&png(2880, 1800, 900_000)));
        // The toolbar alone: a strip with a few tabs and icons.
        assert!(!looks_blank(&png(2880, 170, 45_000)));
    }

    #[test]
    fn something_that_is_not_a_png_counts_as_blank() {
        assert!(looks_blank(b"not a png"));
        assert!(looks_blank(&png(0, 0, 100)));
    }
}
