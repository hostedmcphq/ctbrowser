import UIKit
import WebKit

/// One row of `profiles.list` (docs/03 §6.12); `tabs` is the count of its last saved session.
struct Profile: Equatable {
    let id: String
    let name: String
    /// An index into `TabGroup.colors`.
    let color: Int
    let tabs: Int

    var isMain: Bool { id == Profiles.main }
    /// The name; Main carries its translated one until the person names it.
    var label: String { name.isEmpty ? L("profile_main") : name }
    var letter: String { label.prefix(1).uppercased() }

    /// The letter on the profile's colour, a circle of `size` points. Part of a drawing, not of
    /// the text: it keeps its size next to a larger font setting.
    @MainActor
    func avatar(_ size: CGFloat) -> UIImage {
        UIGraphicsImageRenderer(size: CGSize(width: size, height: size)).image { _ in
            TabGroup.color(color, dark: false).setFill()
            UIBezierPath(ovalIn: CGRect(x: 0, y: 0, width: size, height: size)).fill()
            let text = NSAttributedString(string: letter, attributes: [
                .font: Theme.font(.label, size: (size * 0.42).rounded()), .foregroundColor: UIColor.white,
            ])
            let box = text.size()
            text.draw(at: CGPoint(x: (size - box.width) / 2, y: (size - box.height) / 2))
        }.withRenderingMode(.alwaysOriginal)
    }
}

/// Profiles as in Chrome (docs/superpowers/specs/2026-12-19-profiles-design.md): the core keeps
/// history, bookmarks, tabs, downloads and site settings per profile, and a WebKit data store
/// keeps logins, site storage and cache per profile. Main is WebKit's default store and today's
/// folder, so it needs no move.
@MainActor
final class Profiles {
    static let shared = Profiles()
    nonisolated static let main = "main"
    static let maxName = 30

    private(set) var all = [Profile(id: main, name: "", color: 0, tabs: 0)]
    private(set) var active = Profile(id: main, name: "", color: 0, tabs: 0)
    private(set) var max = 5
    /// The core's list was read: without it nothing may count as left over (`sweep`).
    private var loaded = false
    private var opened: Set<String> = []
    private var stores: [String: WKWebsiteDataStore] = [:]

    private init() {
        refresh()
        opened = [active.id]
    }

    /// No more profiles can be added.
    var full: Bool { all.count >= max }

    /// The first colour no profile has.
    func freeColor() -> Int {
        TabGroup.colors.indices.first { c in !all.contains { $0.color == c } } ?? 0
    }

    /// True the first time `id` opens in this run: its tabs then follow "Reopen tabs on start".
    /// Later its tabs always come back as they were left.
    func firstOpen(_ id: String) -> Bool { opened.insert(id).inserted }

    /// Thumbnails of `id`; Main keeps today's place, and the core deletes the others' folder.
    func dir(_ id: String) -> URL {
        let root = Core.current ?? Core.dataDir
        return id == Self.main ? root : root.appending(path: "profiles/\(id)", directoryHint: .isDirectory)
    }

    // MARK: Changes

    /// The list again, for the tab counts.
    func refresh() {
        guard let list = try? CtCore.call("profiles.list") as? [String: Any], let rows = list["profiles"] as? [[String: Any]] else { return }
        let read = rows.compactMap { row -> Profile? in
            guard let id = row["id"] as? String else { return nil }
            return Profile(id: id, name: row["name"] as? String ?? "", color: row["color"] as? Int ?? 0, tabs: row["tabs"] as? Int ?? 0)
        }
        guard let now = read.first(where: { $0.id == list["active"] as? String }) else { return }
        (all, active, loaded) = (read, now, true)
        max = list["max"] as? Int ?? max
    }

    func create(_ name: String, color: Int) throws -> Profile {
        let id = UUID().uuidString.lowercased()
        _ = try CtCore.call("profiles.create", ["id": id, "name": name, "color": color])
        refresh()
        return all.first { $0.id == id } ?? Profile(id: id, name: name, color: color, tabs: 0)
    }

    func update(_ id: String, name: String, color: Int) throws {
        _ = try CtCore.call("profiles.update", ["id": id, "name": name, "color": color])
        refresh()
    }

    /// Saves `session` of the active profile, then makes `id` the active one. The caller has
    /// taken the old profile's web views down.
    func activate(_ id: String, saving session: [String: Any]) throws {
        _ = try CtCore.call("settings.saveSession", ["session": session, "profile": active.id])
        _ = try CtCore.call("profiles.switch", ["id": id])
        refresh()
    }

    /// Deletes `id`, not Main and not the active one, with all its data. The task ends when its
    /// web data is gone too.
    @discardableResult
    func delete(_ id: String) throws -> Task<Void, Never> {
        _ = try CtCore.call("profiles.delete", ["id": id])
        refresh()
        stores[id] = nil
        return Task { if let uuid = UUID(uuidString: id) { await Self.remove(uuid) } }
    }

    // MARK: WebKit data

    /// Where the pages of the active profile keep their logins.
    var store: WKWebsiteDataStore { store(active.id) }

    func store(_ id: String) -> WKWebsiteDataStore {
        if id == Self.main { return .default() }
        if let known = stores[id] { return known }
        // The app makes the ids, all of them UUIDs. Never the default store: that is Main's logins.
        let store = UUID(uuidString: id).map { WKWebsiteDataStore(forIdentifier: $0) } ?? .nonPersistent()
        stores[id] = store
        SecureDns.shared.configure(store, incognito: false)
        return store
    }

    /// WebKit answers the two calls below on its own run loop, which its first object sets up.
    /// Before that, as at a start on a new tab page, the answer crashes the app.
    private static func startWebKit() { _ = WKWebsiteDataStore.default() }

    /// WebKit lets a store go a moment after its last web view, and its network process can write
    /// files of its own (tracking statistics) once more after that: a store is gone when it stays
    /// away. One that stays in use is emptied now, and `sweep` removes it at the next start.
    private static func remove(_ id: UUID) async {
        startWebKit()
        for _ in 0..<6 {
            let removed = (try? await WKWebsiteDataStore.remove(forIdentifier: id)) != nil
            try? await Task.sleep(for: .milliseconds(500))
            if removed, await !WKWebsiteDataStore.allDataStoreIdentifiers.contains(id) { return }
        }
        await WKWebsiteDataStore(forIdentifier: id).removeData(ofTypes: WKWebsiteDataStore.allWebsiteDataTypes(), modifiedSince: .distantPast)
    }

    /// At start: web data that outlived its row goes.
    func sweep() async {
        guard loaded else { return }
        Self.startWebKit()
        for id in await WKWebsiteDataStore.allDataStoreIdentifiers where !all.contains(where: { $0.id == id.uuidString.lowercased() }) {
            await Self.remove(id)
        }
    }
}
