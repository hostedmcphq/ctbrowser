//! Full-page screenshot (docs/superpowers/specs/2026-12-20-full-page-screenshot-design.md). The engines
//! draw the page; here is how it is readied and how large the picture gets.

use serde::Serialize;

/// Scrolls the page through once, so that what loads on scrolling is there. From `capture.js` next to
/// this file, without its comments (`build.rs`).
pub const SCRIPT: &str = include_str!(concat!(env!("OUT_DIR"), "/capture.js"));

/// The picture in pixels, and the pixels of one CSS pixel in it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
pub struct Plan {
    pub scale: f64,
    pub width: u32,
    pub height: u32,
    /// The end of the page is not in it.
    pub cut: bool,
}

/// As sharp as the screen when that fits into `max_pixels` and `max_side`; a longer page gets smaller,
/// to half at most, where its text is still readable, and is cut only then.
pub fn plan(width: f64, height: f64, density: f64, max_pixels: f64, max_side: f64) -> Plan {
    if !(width >= 1.0 && height >= 1.0 && density > 0.0) {
        return Plan::default();
    }
    let fits = (max_pixels / (width * height))
        .sqrt()
        .min(max_side / height);
    let scale = fits.clamp(density / 2.0, density);
    let wide = (width * scale).floor().max(1.0);
    let tall = (height * scale).floor();
    let most = max_side.min(max_pixels / wide).floor();
    Plan {
        scale,
        width: wide as u32,
        height: tall.min(most) as u32,
        cut: tall > most,
    }
}
