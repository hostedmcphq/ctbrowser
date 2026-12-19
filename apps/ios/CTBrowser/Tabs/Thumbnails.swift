import UIKit

/// Card pictures for the tab switcher (DESIGN.md §5): kept on disk as JPEG for normal tabs,
/// in memory only for incognito tabs.
@MainActor
enum Thumbnails {
    /// In the open profile's folder: they go with it.
    static var dir: URL {
        Profiles.shared.dir(Profiles.shared.active.id).appendingPathComponent("thumbs", isDirectory: true)
    }

    private static func file(_ id: String) -> URL {
        dir.appendingPathComponent("\(id).jpg")
    }

    /// Draws the tab's page at card size.
    static func capture(_ tab: Tab) {
        guard let web = tab.web, web.window != nil, web.bounds.width > 0, !tab.isNewTabPage else { return }
        let scale = min(1, 420 / web.bounds.width)
        let size = CGSize(width: (web.bounds.width * scale).rounded(), height: (web.bounds.height * scale).rounded())
        let format = UIGraphicsImageRendererFormat()
        format.scale = 2
        let image = UIGraphicsImageRenderer(size: size, format: format).image { _ in
            web.drawHierarchy(in: CGRect(origin: .zero, size: size), afterScreenUpdates: false)
        }
        tab.thumbnail = image
        guard !tab.incognito, let data = image.jpegData(compressionQuality: 0.7) else { return }
        let target = file(tab.id)
        Task.detached(priority: .utility) {
            try? FileManager.default.createDirectory(at: target.deletingLastPathComponent(), withIntermediateDirectories: true)
            try? data.write(to: target, options: .atomic)
        }
    }

    /// The stored picture of a restored tab.
    static func load(_ tab: Tab) {
        guard tab.thumbnail == nil, !tab.incognito else { return }
        tab.thumbnail = UIImage(contentsOfFile: file(tab.id).path(percentEncoded: false))
    }

    /// Deletes pictures of tabs that are gone.
    static func prune(keeping ids: Set<String>) {
        let dir = self.dir
        Task.detached(priority: .utility) {
            for name in (try? FileManager.default.contentsOfDirectory(atPath: dir.path(percentEncoded: false))) ?? []
            where name.hasSuffix(".jpg") && !ids.contains(String(name.dropLast(4))) {
                try? FileManager.default.removeItem(at: dir.appendingPathComponent(name))
            }
        }
    }
}
