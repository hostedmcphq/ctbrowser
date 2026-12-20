//! Full-page screenshot: what every platform does alike.

pub use crate::app::capture::Plan;

/// The size of the picture of a page of `width` × `height` CSS pixels on a screen of `density`.
pub fn plan(width: f64, height: f64, density: f64, max_pixels: f64, max_side: f64) -> Plan {
    crate::app::capture::plan(width, height, density, max_pixels, max_side)
}

/// The script that readies the page: an expression that takes `(ms, back)`.
pub fn script() -> &'static str {
    crate::app::capture::SCRIPT
}
