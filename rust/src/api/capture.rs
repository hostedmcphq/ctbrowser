//! Full-page screenshot: what every platform does alike.

pub use crate::app::capture::{Plan, Scripts};

/// The size of the picture of a page of `width` × `height` CSS pixels on a screen of `density`.
pub fn plan(width: f64, height: f64, density: f64, max_pixels: f64, max_side: f64) -> Plan {
    crate::app::capture::plan(width, height, density, max_pixels, max_side)
}

/// What runs in the page before and while its picture is taken.
pub fn scripts() -> Scripts {
    crate::app::capture::SCRIPTS
}
