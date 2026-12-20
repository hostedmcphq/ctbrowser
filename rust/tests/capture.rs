//! Full-page screenshot (docs/superpowers/specs/2026-12-20-full-page-screenshot-design.md): the script
//! that readies a page, and how large its picture gets.

use ct_core::api::capture::{plan, scripts};

const PHONE: f64 = 40e6;
const JPEG: f64 = 65_000.0;

#[test]
fn a_page_that_fits_keeps_the_screens_own_sharpness() {
    let p = plan(393.0, 8_000.0, 3.0, PHONE, JPEG);
    assert_eq!((p.width, p.height), (1179, 24_000));
    assert_eq!(p.scale, 3.0);
    assert!(!p.cut);
}

/// Longer ones get smaller first, down to half, so that the whole page is in the picture.
#[test]
fn a_long_page_gets_smaller_before_anything_is_left_out() {
    let p = plan(393.0, 15_000.0, 3.0, PHONE, JPEG);
    assert!(p.scale < 3.0 && p.scale > 1.5, "{}", p.scale);
    assert!(!p.cut);
    assert!(f64::from(p.width) * f64::from(p.height) <= PHONE);
    assert_eq!(p.height, (15_000.0 * p.scale) as u32);
}

/// At half it stays readable; what does not fit then is left out, and the app says so.
#[test]
fn a_page_without_an_end_is_cut_at_half_the_sharpness() {
    let p = plan(393.0, 500_000.0, 3.0, PHONE, JPEG);
    assert_eq!(p.scale, 1.5);
    assert!(p.cut);
    assert!(p.height <= 65_000 && p.height > 64_000);
    assert!(f64::from(p.width) * f64::from(p.height) <= PHONE);
    // A wide one reaches the pixels first.
    let p = plan(1_280.0, 500_000.0, 2.0, 80e6, JPEG);
    assert_eq!(p.scale, 1.0);
    assert!(p.cut);
    assert_eq!(p.height, 62_500);
}

/// WebView2 and cairo draw no picture taller than theirs.
#[test]
fn the_longest_side_counts_too() {
    let p = plan(800.0, 12_000.0, 2.0, 80e6, 16_000.0);
    assert!(p.height <= 16_000 && !p.cut);
    assert!((p.scale - 16_000.0 / 12_000.0).abs() < 1e-3);
}

#[test]
fn nothing_to_draw_is_never_a_division_by_zero() {
    for (w, h, d) in [
        (0.0, 100.0, 2.0),
        (100.0, 0.0, 2.0),
        (100.0, 100.0, 0.0),
        (f64::NAN, 1.0, 1.0),
    ] {
        let p = plan(w, h, d, PHONE, JPEG);
        assert_eq!((p.width, p.height, p.cut), (0, 0, false), "{w} {h} {d}");
    }
}

/// Expressions the app puts its arguments after: `(…)(5000, false)`.
#[test]
fn each_script_is_one_expression() {
    let scripts = scripts();
    for (js, takes) in [
        (scripts.ready, "((ms, back) => {"),
        (scripts.still, "((first, last, back) => {"),
    ] {
        assert!(js.starts_with(takes));
        assert!(js.trim_end().ends_with("})"));
        assert!(js.is_ascii());
        assert!(!js.lines().any(|line| line.starts_with("//")));
    }
}
