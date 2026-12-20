//! Takes the comments out of the page scripts the core carries: every frame of every page gets the
//! video script, and they are more than half of its size in the apps.

use std::path::Path;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let out = std::env::var("OUT_DIR").expect("OUT_DIR");
    for name in ["video.js", "capture.js", "capture_still.js"] {
        let source = format!("src/app/{name}");
        println!("cargo:rerun-if-changed={source}");
        let script = std::fs::read_to_string(&source).expect(name);
        // Whole lines only: what follows code on its line stays, so no text with `//` in it is cut.
        let code: String = script
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty() && !line.starts_with("//"))
            .flat_map(|line| [line, "\n"])
            .collect();
        std::fs::write(Path::new(&out).join(name), code).expect(name);
    }
}
