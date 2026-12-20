//! Full-page screenshot on Linux: WebKitGTK's picture of what is in view, and the bitmap the screenfuls
//! go to. A GdkPixbuf, because a cairo image ends at 32,767 px.
use std::path::Path;
use std::sync::mpsc;

use gtk::gdk_pixbuf::{Colorspace, InterpType, Pixbuf};
use gtk::prelude::WidgetExt;
use gtk::{cairo, gdk};
use webkit2gtk::{SnapshotOptions, SnapshotRegion, WebViewExt};

use crate::page_shot::{Sheet, Shot};

/// The page takes no keys, clicks or scrolls meanwhile.
pub fn still(webview: &tauri::Webview, on: bool) {
    let _ = webview.with_webview(move |platform| platform.inner().set_sensitive(!on));
}

/// What is in view. Made on the main thread; after that it is only read.
pub struct View(Pixbuf);
unsafe impl Send for View {}

pub struct Bitmap(Pixbuf);

fn pixels(surface: cairo::Surface) -> Result<View, String> {
    // In its own pixels, also where the screen is scaled.
    surface.set_device_scale(1.0, 1.0);
    let image = cairo::ImageSurface::try_from(surface).map_err(|_| "not an image")?;
    gdk::pixbuf_get_from_surface(&image, 0, 0, image.width(), image.height())
        .map(View)
        .ok_or_else(|| "no room for what is in view".into())
}

impl Sheet for Bitmap {
    type View = View;

    fn new(width: u32, height: u32) -> Result<Self, String> {
        // With alpha: one without does not take a picture that has it.
        let sheet = Pixbuf::new(Colorspace::Rgb, true, 8, width as i32, height as i32)
            .ok_or_else(|| format!("no room for {width} × {height} px"))?;
        sheet.fill(0xffff_ffff);
        Ok(Self(sheet))
    }

    fn view(shot: &Shot) -> Result<View, String> {
        let (tx, rx) = mpsc::channel();
        shot.webview
            .with_webview(move |platform| {
                platform.inner().snapshot(
                    SnapshotRegion::Visible,
                    SnapshotOptions::NONE,
                    None::<&webkit2gtk::gio::Cancellable>,
                    move |surface| {
                        let _ = tx.send(surface.map_err(|e| e.to_string()).and_then(pixels));
                    },
                );
            })
            .map_err(|e| e.to_string())?;
        shot.wait(&rx)?
    }

    fn add(&self, view: &View, top: f64, width: f64, height: f64) -> Result<(), String> {
        let (sheet, view) = (&self.0, &view.0);
        let from = top.max(0.0) as i32;
        let wide = (width.ceil() as i32).min(sheet.width());
        let tall = (height.ceil() as i32).min(sheet.height() - from);
        if wide > 0 && tall > 0 {
            view.scale(
                sheet,
                0,
                from,
                wide,
                tall,
                0.0,
                top,
                width / f64::from(view.width()),
                height / f64::from(view.height()),
                InterpType::Bilinear,
            );
        }
        Ok(())
    }

    fn save(&self, height: u32, path: &Path) -> Result<(), String> {
        self.0
            .new_subpixbuf(0, 0, self.0.width(), height as i32)
            .savev(path, "jpeg", &[("quality", "90")])
            .map_err(|e| e.to_string())
    }
}
