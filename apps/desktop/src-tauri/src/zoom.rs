//! Page zoom (docs/09 §11.3, text size; docs/superpowers/plans/2026-12-09-desktop-features.md,
//! Task 4): Zoom in and Zoom out step through Android's Text size choices for one tab, Actual size
//! goes back to the default from Settings → Accessibility (`text_zoom`). Like iOS, the whole page
//! scales, not the text alone (WebKit `pageZoom`).

/// Android's Text size choices (SettingsScreen.accessibility), in percent.
pub const SIZES: [u32; 11] = [50, 75, 90, 100, 115, 130, 150, 175, 200, 250, 300];

/// The next size above (`up`) or below `current`; at either end it stays.
pub fn step(current: u32, up: bool) -> u32 {
    let next = if up {
        SIZES.iter().copied().find(|&s| s > current)
    } else {
        SIZES.iter().rev().copied().find(|&s| s < current)
    };
    next.unwrap_or(current)
        .clamp(SIZES[0], SIZES[SIZES.len() - 1])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_through_android_sizes() {
        assert_eq!(step(100, true), 115);
        assert_eq!(step(100, false), 90);
        assert_eq!(step(300, true), 300);
        assert_eq!(step(50, false), 50);
        assert_eq!(step(110, true), 115);
        assert_eq!(step(110, false), 100);
    }
}
