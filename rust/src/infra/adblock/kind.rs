//! Resource type guess for Android requests, which carry none (docs/09 §3.3).

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResourceKind {
    Document,
    Subdocument,
    Script,
    Stylesheet,
    Image,
    Font,
    Media,
    Xhr,
    Websocket,
    Ping,
    Other,
}

impl ResourceKind {
    /// Request type names understood by `adblock::request::Request::new`.
    pub fn as_adblock_str(self) -> &'static str {
        match self {
            ResourceKind::Document => "document",
            ResourceKind::Subdocument => "subdocument",
            ResourceKind::Script => "script",
            ResourceKind::Stylesheet => "stylesheet",
            ResourceKind::Image => "image",
            ResourceKind::Font => "font",
            ResourceKind::Media => "media",
            ResourceKind::Xhr => "xmlhttprequest",
            ResourceKind::Websocket => "websocket",
            ResourceKind::Ping => "ping",
            ResourceKind::Other => "other",
        }
    }

    /// Non-visual requests: counted as trackers in the shield (docs/04 §9).
    pub fn is_tracker_like(self) -> bool {
        matches!(
            self,
            ResourceKind::Xhr | ResourceKind::Websocket | ResourceKind::Ping | ResourceKind::Other
        )
    }

    /// Average size used for the "data saved" estimate (docs/04 §9).
    pub fn estimated_bytes(self) -> u64 {
        match self {
            ResourceKind::Script => 24 * 1024,
            ResourceKind::Image => 18 * 1024,
            _ => 4 * 1024,
        }
    }
}

pub fn guess_kind(url: &str, accept: Option<&str>, is_main_frame: bool) -> ResourceKind {
    if is_main_frame {
        return ResourceKind::Document;
    }
    let accept = accept.unwrap_or("").to_ascii_lowercase();
    if accept.starts_with("text/html") {
        return ResourceKind::Subdocument;
    }
    if accept.starts_with("text/css") {
        return ResourceKind::Stylesheet;
    }
    if accept.starts_with("image/") {
        return ResourceKind::Image;
    }
    let lower = url.to_ascii_lowercase();
    if lower.starts_with("ws://") || lower.starts_with("wss://") {
        return ResourceKind::Websocket;
    }
    let path = lower.split(['?', '#']).next().unwrap_or("");
    let file = path.rsplit('/').next().unwrap_or("");
    let ext = file.rsplit_once('.').map(|(_, e)| e).unwrap_or("");
    match ext {
        "js" | "mjs" => ResourceKind::Script,
        "css" => ResourceKind::Stylesheet,
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "ico" | "avif" => ResourceKind::Image,
        "woff" | "woff2" | "ttf" | "otf" => ResourceKind::Font,
        "mp4" | "webm" | "m3u8" | "mp3" | "ts" => ResourceKind::Media,
        _ if accept.contains("json") => ResourceKind::Xhr,
        _ => ResourceKind::Other,
    }
}

#[cfg(test)]
mod tests {
    use super::{guess_kind, ResourceKind::*};

    #[test]
    fn follows_the_order_of_docs_09_3_3() {
        assert_eq!(
            guess_kind("https://a.com/x.js", Some("text/html"), true),
            Document
        );
        assert_eq!(
            guess_kind(
                "https://a.com/frame",
                Some("text/html,application/xhtml+xml"),
                false
            ),
            Subdocument
        );
        assert_eq!(
            guess_kind("https://a.com/s", Some("text/css,*/*;q=0.1"), false),
            Stylesheet
        );
        assert_eq!(
            guess_kind("https://a.com/p", Some("image/avif,image/webp"), false),
            Image
        );
        assert_eq!(
            guess_kind("https://a.com/app.JS?v=1", Some("*/*"), false),
            Script
        );
        assert_eq!(guess_kind("https://a.com/f.woff2", None, false), Font);
        assert_eq!(guess_kind("https://a.com/v/seg.ts", None, false), Media);
        assert_eq!(guess_kind("wss://a.com/live", None, false), Websocket);
        assert_eq!(
            guess_kind("https://a.com/api", Some("application/json"), false),
            Xhr
        );
        assert_eq!(guess_kind("https://a.com/collect", None, false), Other);
    }
}
