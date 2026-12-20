import Foundation

/// The data saver (docs/superpowers/specs/2026-12-19-data-saver-design.md): images and videos wait,
/// filter lists stay as they are. When it holds, and what, is the core's rule.
@MainActor
enum DataSaver {
    /// It holds things back now. Off asks nothing of the core.
    static func holds(metered: Bool) -> Bool {
        AppSettings.string("data_saver") != "off"
            && (try? CtCore.call("settings.savesData", ["metered": metered])) as? Bool == true
    }

    /// For every frame: a video waits for a tap, which WebKit alone asks only of those with sound.
    static let videoScript = (try? CtCore.call("settings.videoScript")) as? String ?? ""
}
