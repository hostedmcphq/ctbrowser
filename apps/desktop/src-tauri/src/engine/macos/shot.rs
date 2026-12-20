//! Full-page screenshot on macOS: WebKit's picture of what is in view, the bitmap the screenfuls go to,
//! and the still picture over the page meanwhile.
use std::cell::RefCell;
use std::path::Path;
use std::ptr::NonNull;
use std::sync::mpsc;

use block2::RcBlock;
use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::AnyObject;
use objc2::{AllocAnyThread, MainThreadMarker};
use objc2_app_kit::{
    NSAnimatablePropertyContainer, NSAnimationContext, NSBitmapImageFileType, NSBitmapImageRep,
    NSColor, NSColorSpace, NSCompositingOperation, NSDeviceRGBColorSpace, NSGraphicsContext,
    NSImage, NSImageCompressionFactor, NSImageInterpolation, NSImageScaling, NSImageView,
    NSTextField, NSWindowOrderingMode, NSWorkspace,
};
use objc2_foundation::{NSDictionary, NSError, NSNumber, NSPoint, NSRect, NSSize, ns_string};
use objc2_web_kit::WKWebView;

use crate::page_shot::{Sheet, Shot};

thread_local! {
    /// The still picture over the page. Main thread only.
    static COVER: RefCell<Option<Retained<NSImageView>>> = const { RefCell::new(None) };
}

/// What is in view. WebKit makes it on the main thread; after that it is only drawn.
pub struct View(Retained<NSImage>);
unsafe impl Send for View {}

/// Puts a picture of the page over it and takes the keys from it.
pub fn hold(shot: &Shot) -> Result<(), String> {
    let view = Bitmap::view(shot)?;
    shot.webview
        .with_webview(move |platform| {
            let view = view; // all of it: what it holds may not cross threads alone
            let page: &WKWebView = unsafe { &*platform.inner().cast() };
            let (Some(mtm), Some(parent)) = (MainThreadMarker::new(), unsafe { page.superview() })
            else {
                return;
            };
            let cover = NSImageView::imageViewWithImage(&view.0, mtm);
            cover.setImageScaling(NSImageScaling::ScaleAxesIndependently);
            cover.setFrame(page.frame());
            parent.addSubview_positioned_relativeTo(
                &cover,
                NSWindowOrderingMode::Above,
                Some(page),
            );
            flash(&cover, mtm);
            if let Some(window) = page.window()
                && window.firstResponder().is_some_and(|r| *r == ***page)
            {
                window.makeFirstResponder(None);
            }
            COVER.set(Some(cover));
        })
        .map_err(|e| e.to_string())
}

/// The white of a shutter over the still picture (DESIGN.md §6); it goes with the picture.
fn flash(cover: &NSImageView, mtm: MainThreadMarker) {
    if NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion() {
        return;
    }
    // An empty label: an NSBox loses its colour as soon as it lets something through.
    let white = NSTextField::labelWithString(ns_string!(""), mtm);
    white.setFrame(cover.bounds());
    white.setBackgroundColor(Some(&NSColor::whiteColor()));
    white.setDrawsBackground(true);
    white.setAlphaValue(0.85);
    cover.addSubview(&white);
    let fade = RcBlock::new(|context: NonNull<NSAnimationContext>| {
        unsafe { context.as_ref() }.setDuration(0.35);
        white.animator().setAlphaValue(0.0);
    });
    NSAnimationContext::runAnimationGroup_completionHandler(&fade, None);
}

/// How white the still picture is.
#[cfg(feature = "e2e")]
pub fn flashing(webview: &tauri::Webview) -> Option<f64> {
    let (tx, rx) = mpsc::channel();
    let _ = webview.with_webview(move |_| {
        let _ = tx.send(COVER.with_borrow(|cover| {
            cover
                .as_ref()?
                .subviews()
                .iter()
                .find_map(|v| v.downcast::<NSTextField>().ok())
                .map(|white| white.alphaValue())
        }));
    });
    rx.recv().ok().flatten()
}

/// The page in view again, with the keys if nothing else took them.
pub fn let_go(webview: &tauri::Webview) {
    let _ = webview.with_webview(|platform| {
        let Some(cover) = COVER.take() else { return };
        cover.removeFromSuperview();
        let page: &WKWebView = unsafe { &*platform.inner().cast() };
        if let Some(window) = page.window()
            && window.firstResponder().is_some_and(|r| *r == **window)
        {
            window.makeFirstResponder(Some(page));
        }
    });
}

/// The picture of the page: 4 bytes a pixel, rows from the top.
pub struct Bitmap(Retained<NSBitmapImageRep>);

impl Bitmap {
    /// `rows` rows of `width` pixels, of their own or (`of`) the first ones of another bitmap.
    fn with(width: isize, rows: isize, of: Option<&NSBitmapImageRep>) -> Result<Self, String> {
        let mut data = of.map_or(std::ptr::null_mut(), |b| b.bitmapData());
        let planes = match of {
            Some(_) => &raw mut data,
            None => std::ptr::null_mut(),
        };
        unsafe {
            NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
                NSBitmapImageRep::alloc(),
                planes,
                width,
                rows,
                8,
                4,
                true,
                false,
                NSDeviceRGBColorSpace,
                of.map_or(0, |b| b.bytesPerRow()),
                32,
            )
        }
        .and_then(|b| b.bitmapImageRepByRetaggingWithColorSpace(&NSColorSpace::sRGBColorSpace()))
        .map(Self)
        .ok_or_else(|| format!("no room for {width} × {rows} px"))
    }
}

impl Sheet for Bitmap {
    type View = View;

    fn new(width: u32, height: u32) -> Result<Self, String> {
        Self::with(width as isize, height as isize, None)
    }

    fn view(shot: &Shot) -> Result<View, String> {
        let (tx, rx) = mpsc::channel();
        shot.webview
            .with_webview(move |platform| unsafe {
                let page: &WKWebView = &*platform.inner().cast();
                let done = RcBlock::new(move |image: *mut NSImage, error: *mut NSError| {
                    let view = Retained::retain(image).map(View);
                    let _ = tx.send(view.ok_or_else(|| super::describe(error)));
                });
                page.takeSnapshotWithConfiguration_completionHandler(None, &done);
            })
            .map_err(|e| e.to_string())?;
        shot.wait(&rx)?
    }

    fn add(&self, view: &View, top: f64, width: f64, height: f64) -> Result<(), String> {
        autoreleasepool(|_| {
            let context = NSGraphicsContext::graphicsContextWithBitmapImageRep(&self.0)
                .ok_or("no drawing here")?;
            NSGraphicsContext::saveGraphicsState_class();
            NSGraphicsContext::setCurrentContext(Some(&context));
            context.setImageInterpolation(NSImageInterpolation::High);
            // AppKit counts from the bottom.
            let bottom = self.0.pixelsHigh() as f64 - top - height;
            view.0.drawInRect_fromRect_operation_fraction(
                NSRect::new(NSPoint::new(0.0, bottom), NSSize::new(width, height)),
                NSRect::ZERO,
                NSCompositingOperation::Copy,
                1.0,
            );
            NSGraphicsContext::restoreGraphicsState_class();
            Ok(())
        })
    }

    fn save(&self, height: u32, path: &Path) -> Result<(), String> {
        autoreleasepool(|_| {
            let part = Self::with(self.0.pixelsWide(), height as isize, Some(&self.0))?;
            let quality = NSNumber::new_f64(0.9);
            let quality: &AnyObject = &quality;
            let jpeg = unsafe {
                let how = NSDictionary::from_slices(&[NSImageCompressionFactor], &[quality]);
                part.0
                    .representationUsingType_properties(NSBitmapImageFileType::JPEG, &how)
            }
            .ok_or("no JPEG")?;
            std::fs::write(path, jpeg.to_vec()).map_err(|e| e.to_string())
        })
    }
}
