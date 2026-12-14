//! Offline copy of a page (P2 Task 9, docs/09 §11.4): Download page saves the page as one file in
//! the Downloads folder, and Open shows that file in a tab again. Pages may load no local file
//! (`pagekit::allowed`) except the copies this run opened.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};

use url::Url;

/// The copy's extension: WebKit on macOS saves a web archive, the others MHTML.
pub const EXT: &str = if cfg!(target_os = "macos") {
    "webarchive"
} else {
    "mhtml"
};

/// The copy's type in the downloads list.
pub const MIME: &str = if cfg!(target_os = "macos") {
    "application/x-webarchive"
} else {
    "multipart/related"
};

/// The copy's file name: the page's title made safe (as Android's `clean`), at most 80 characters,
/// else the site's name, else "page"; then `ext`. `downloads::unique_path` numbers it in the folder.
pub fn file_name(title: &str, url: &str, ext: &str) -> String {
    let edge = |c: char| c == '.' || c.is_whitespace();
    let clean = |s: &str| -> String {
        let mapped: String = s
            .chars()
            .map(|c| match c {
                '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
                c if c.is_control() => '_',
                c => c,
            })
            .take(80)
            .collect();
        mapped
            .trim_start_matches(edge)
            .trim_end_matches(edge)
            .to_string()
    };
    let mut stem = clean(title);
    if stem.is_empty() {
        stem = url
            .parse::<Url>()
            .ok()
            .and_then(|u| {
                u.host_str()
                    .map(|h| h.trim_start_matches("www.").to_string())
            })
            .map(|h| clean(&h))
            .unwrap_or_default();
    }
    if stem.is_empty() {
        stem = "page".into();
    }
    crate::downloads::safe_name(&format!("{stem}.{ext}"))
}

/// The copies this run opened, by their real path.
static COPIES: LazyLock<Mutex<HashSet<PathBuf>>> = LazyLock::new(Mutex::default);

fn key(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.to_path_buf())
}

/// The copy at `path` may load in a page webview (Open on a saved page).
pub fn register(path: &Path) {
    COPIES.lock().unwrap().insert(key(path));
}

/// `url` is a copy Open showed: the one local file a page may load.
pub fn allowed(url: &Url) -> bool {
    url.scheme() == "file"
        && url
            .to_file_path()
            .is_ok_and(|p| COPIES.lock().unwrap().contains(&key(&p)))
}

/// A download that is a saved page (Download page here, or Android's `.mht`): Open shows it in a
/// tab (Android's `isOfflinePage`).
pub fn is_copy(name: &str, mime: Option<&str>) -> bool {
    let ext = Path::new(name)
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase());
    matches!(mime, Some("multipart/related" | "application/x-webarchive"))
        || matches!(ext.as_deref(), Some("webarchive" | "mhtml" | "mht"))
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use url::Url;

    use super::*;

    #[test]
    fn file_name_is_safe_and_unique() {
        let site = "https://www.example.com/a/b";
        assert_eq!(file_name("a/b: c\u{7}d", site, "mhtml"), "a_b_ c_d.mhtml");
        assert_eq!(
            file_name(" .Title. ", site, "webarchive"),
            "Title.webarchive"
        );
        let long = "é".repeat(200);
        assert_eq!(
            file_name(&long, site, "mhtml"),
            format!("{}.mhtml", "é".repeat(80))
        );
        // No title: the site's name, else "page".
        assert_eq!(file_name("  ", site, "mhtml"), "example.com.mhtml");
        assert_eq!(file_name("", "about:blank", "mhtml"), "page.mhtml");
        // A reserved device name stays saveable.
        assert_eq!(file_name("con", site, "mhtml"), "_con.mhtml");

        let dir = std::env::temp_dir().join(format!("ct-offline-name-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("Title.mhtml"), b"x").unwrap();
        let name = file_name("Title", site, "mhtml");
        assert_eq!(
            crate::downloads::unique_path(&dir, &name, |p| p.exists()),
            dir.join("Title (1).mhtml")
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn only_registered_files_are_allowed() {
        let dir = std::env::temp_dir().join(format!("ct-offline-open-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let saved = dir.join("Saved page.mhtml");
        let other = dir.join("Other.mhtml");
        std::fs::write(&saved, b"x").unwrap();
        std::fs::write(&other, b"x").unwrap();
        let url = |p: &Path| Url::from_file_path(p).unwrap();

        assert!(!allowed(&url(&saved)));
        register(&saved);
        assert!(allowed(&url(&saved)));
        assert!(!allowed(&url(&other)));
        assert!(!allowed(&"https://example.com/".parse().unwrap()));
        // Pages: the web, about:blank and the registered copies only.
        assert!(crate::pagekit::allowed(&url(&saved)));
        assert!(!crate::pagekit::allowed(&url(&other)));
        assert!(!crate::pagekit::allowed(
            &"file:///etc/hosts".parse().unwrap()
        ));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn copies_are_known_by_type_or_extension() {
        assert!(is_copy("Page.webarchive", None));
        assert!(is_copy("Page.MHTML", None));
        assert!(is_copy("Page.mht", None));
        assert!(is_copy("Page", Some("multipart/related")));
        assert!(is_copy("Page", Some("application/x-webarchive")));
        assert!(!is_copy("Page.html", Some("text/html")));
        assert!(!is_copy("photo.jpg", None));
    }
}
