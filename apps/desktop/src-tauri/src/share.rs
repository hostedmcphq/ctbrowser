//! Share (P2 Task 1): the OS share picker on macOS and Windows. Linux has none, so the link or
//! text is copied, as the design says. In the e2e build the picker never shows: what it would get is
//! recorded instead.
use std::path::PathBuf;

use tauri::AppHandle;

#[cfg(windows)]
#[path = "share/windows.rs"]
#[cfg_attr(feature = "e2e", allow(dead_code))] // The e2e build records instead of showing.
mod windows;

/// What goes to the share picker.
pub enum ShareItem {
    Url(String),
    /// A file of the app's own (the page menu's Share image). Linux copies links only and
    /// Windows shares the image's address, so neither reads it outside the e2e build.
    #[cfg_attr(any(windows, target_os = "linux"), allow(dead_code))]
    File(PathBuf),
    /// Plain text (Share diagnostics, P4 Task 15). `subject` is the title Windows shows; macOS's
    /// picker takes the text alone.
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    Text {
        text: String,
        /// Read by the Windows picker only.
        #[cfg_attr(not(all(windows, not(feature = "e2e"))), allow(dead_code))]
        subject: String,
    },
}

/// Only web pages are shared: screens, blank tabs and local files have nothing to send.
pub fn sharable(url: &str) -> bool {
    url.starts_with("https://") || url.starts_with("http://")
}

/// Linux copies the link instead of sharing: a file cannot go anywhere there.
pub fn linux_copies() -> bool {
    cfg!(target_os = "linux")
}

/// Shares `items` from window `n`, the picker next to `at` (window coordinates) or the ⋮ button.
/// Main thread. An address goes without its tracking parameters.
pub fn share(app: &AppHandle, n: u32, items: Vec<ShareItem>, at: Option<(f64, f64)>) {
    let items: Vec<ShareItem> = items
        .into_iter()
        .map(|item| match item {
            ShareItem::Url(url) => ShareItem::Url(ct_core::api::omnibox::clean_link(url)),
            other => other,
        })
        .collect();
    #[cfg(target_os = "linux")]
    {
        let _ = at;
        for item in items {
            match item {
                ShareItem::Url(url) => {
                    crate::clipboard::set_text(&url);
                    crate::menu::note(app, n, crate::i18n::tr("link_copied"));
                    return;
                }
                ShareItem::Text { text, .. } => {
                    crate::clipboard::set_text(&text);
                    crate::menu::note(app, n, crate::i18n::tr("copied"));
                    return;
                }
                ShareItem::File(_) => {}
            }
        }
    }
    #[cfg(all(not(target_os = "linux"), feature = "e2e"))]
    {
        let _ = (app, n, at);
        let shown: Vec<String> = items
            .iter()
            .map(|i| match i {
                ShareItem::Url(u) => u.clone(),
                ShareItem::File(p) => p.to_string_lossy().into_owned(),
                ShareItem::Text { text, .. } => text.clone(),
            })
            .collect();
        crate::e2e::record("share", &shown.join(" "));
    }
    #[cfg(all(target_os = "macos", not(feature = "e2e")))]
    mac::show(app, n, items, at);
    #[cfg(all(windows, not(feature = "e2e")))]
    {
        let _ = at;
        let hwnd = tauri::Manager::get_window(app, &crate::window::label(n))
            .and_then(|w| w.hwnd().ok())
            .map(|h| h.0 as isize);
        let content = items.into_iter().find_map(|i| match i {
            ShareItem::Url(u) => Some(windows::Content::Link(u)),
            ShareItem::Text { text, subject } => Some(windows::Content::Text { text, subject }),
            ShareItem::File(_) => None,
        });
        if let (Some(hwnd), Some(content)) = (hwnd, content)
            && let Err(e) = windows::show(hwnd, content)
        {
            eprintln!("share: {e}");
        }
    }
}

#[cfg(all(target_os = "macos", not(feature = "e2e")))]
mod mac {
    use std::cell::RefCell;

    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2::{AnyThread, MainThreadMarker};
    use objc2_app_kit::{NSSharingServicePicker, NSView};
    use objc2_foundation::{NSArray, NSPoint, NSRect, NSRectEdge, NSSize, NSString, NSURL};
    use tauri::{AppHandle, Manager};

    use super::ShareItem;

    thread_local! {
        /// The picker on screen: AppKit does not keep it alive by itself.
        static PICKER: RefCell<Option<Retained<NSSharingServicePicker>>> = const { RefCell::new(None) };
    }

    pub fn show(app: &AppHandle, n: u32, items: Vec<ShareItem>, at: Option<(f64, f64)>) {
        let Some(webview) = app.get_webview(&crate::window::chrome(n)) else {
            return;
        };
        let _ = webview.with_webview(move |w| {
            if MainThreadMarker::new().is_none() {
                return;
            }
            let urls: Vec<Retained<AnyObject>> = items
                .iter()
                .filter_map(|i| match i {
                    ShareItem::Url(u) => NSURL::URLWithString(&NSString::from_str(u))
                        .map(|u| Retained::into_super(Retained::into_super(u))),
                    ShareItem::File(p) => Some(Retained::into_super(Retained::into_super(
                        NSURL::fileURLWithPath(&NSString::from_str(&p.to_string_lossy())),
                    ))),
                    ShareItem::Text { text, .. } => Some(Retained::into_super(
                        Retained::into_super(NSString::from_str(text)),
                    )),
                })
                .collect();
            if urls.is_empty() {
                return;
            }
            // The chrome webview is the window's top NSView where the toolbar is.
            let view: &NSView = unsafe { &*(w.inner() as *const NSView) };
            let bounds = view.bounds();
            let (x, y) = at.unwrap_or((bounds.size.width - 48.0, 44.0));
            let y = if view.isFlipped() {
                y
            } else {
                bounds.size.height - y
            };
            let rect = NSRect::new(NSPoint::new(x, y), NSSize::new(1.0, 1.0));
            let array = NSArray::from_retained_slice(&urls);
            let picker = unsafe {
                NSSharingServicePicker::initWithItems(NSSharingServicePicker::alloc(), &array)
            };
            picker.showRelativeToRect_ofView_preferredEdge(rect, view, NSRectEdge::MinY);
            PICKER.with(|p| *p.borrow_mut() = Some(picker));
        });
    }
}

#[cfg(test)]
mod tests {
    use super::sharable;

    #[test]
    fn only_web_addresses_are_shared() {
        assert!(sharable("https://a.example/x"));
        assert!(sharable("http://a.example/"));
        assert!(!sharable("ctbrowser://settings"));
        assert!(!sharable("about:blank"));
        assert!(!sharable("file:///x"));
        assert!(!sharable(""));
    }
}
