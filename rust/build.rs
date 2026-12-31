//! Takes the comments out of the page scripts the core carries: every frame of every page gets the
//! video script, and they are more than half of its size in the apps.

use std::path::Path;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let out = std::env::var("OUT_DIR").expect("OUT_DIR");
    for name in ["video.js", "capture.js", "capture_still.js"] {
        let mut script = source(name);
        // The data saver's script is one program in two files.
        if name == "video.js" {
            assert!(
                script.contains(IMAGES),
                "video.js names the place of images.js"
            );
            script = script.replace(IMAGES, &source("images.js"));
        }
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

/// Where `images.js` goes in `video.js`.
const IMAGES: &str = "  // images.js: the boxes for held images. build.rs puts it here.\n";

fn source(name: &str) -> String {
    let path = format!("src/app/{name}");
    println!("cargo:rerun-if-changed={path}");
    // git on Windows writes CRLF, and IMAGES has to be found there too.
    std::fs::read_to_string(&path)
        .expect(name)
        .replace("\r\n", "\n")
}
