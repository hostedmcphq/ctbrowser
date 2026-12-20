//! Takes the comments out of the page script the core carries (`app::settings::VIDEO_SCRIPT`): every
//! frame of every page gets it, and they are more than half of its size in the apps.

use std::path::Path;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src/app/video.js");
    let script = std::fs::read_to_string("src/app/video.js").expect("src/app/video.js");
    // Whole lines only: what follows code on its line stays, so no text with `//` in it is cut.
    let code: String = script
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with("//"))
        .flat_map(|line| [line, "\n"])
        .collect();
    let out = std::env::var("OUT_DIR").expect("OUT_DIR");
    std::fs::write(Path::new(&out).join("video.js"), code).expect("video.js");
}
