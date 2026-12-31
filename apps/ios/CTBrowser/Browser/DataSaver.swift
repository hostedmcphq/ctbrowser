import Foundation

/// The data saver (docs/superpowers/specs/2026-12-19-data-saver-design.md): images and videos wait,
/// filter lists stay as they are. When it holds, and what, is the core's rule.
@MainActor
enum DataSaver {
    /// It holds things back now, on the page at `url` when given: a site can be let through (menu ›
    /// Show everything on this site). Off asks nothing of the core.
    static func holds(metered: Bool, on url: URL? = nil) -> Bool {
        AppSettings.string("data_saver") != "off"
            && (try? CtCore.call("settings.savesData", ["metered": metered, "url": url?.absoluteString as Any? ?? NSNull()])) as? Bool == true
    }

    /// For every frame: a video waits for a tap, which WebKit alone asks only of those with sound.
    /// It names the sites let through, so it is asked for at each navigation.
    static var videoScript: String { (try? CtCore.call("settings.videoScript")) as? String ?? "" }
}
