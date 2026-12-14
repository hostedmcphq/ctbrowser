import Network
import WebKit

/// Images (docs/decisions/2026-12-07-setelan-via.md §5.5): one WebKit list that blocks every
/// image from the network, on in the tabs whose site has no images now. `data:` images stay.
@MainActor
enum ImageRules {
    /// Not "ct-": ContentRules removes its old "ct-" lists from the same store.
    static let id = "images-v1"
    static let source = #"[{"trigger":{"url-filter":"^https?://","resource-type":["image"]},"action":{"type":"block"}}]"#

    /// The site's state from the core (`sites.sitePermission`, "Images"): Allow or Block decide;
    /// Default means "Only on Wi-Fi", which blocks on an `expensive` network.
    static func blocks(_ state: String?, expensive: Bool) -> Bool {
        state == "Block" || (state == "Default" && expensive)
    }

    private static var compiled: Task<WKContentRuleList?, Never>?

    /// The list, compiled once per app run (WebKit keeps it on disk between runs).
    static func list() async -> WKContentRuleList? {
        if let compiled { return await compiled.value }
        let task = Task<WKContentRuleList?, Never> {
            guard let store = WKContentRuleListStore.default() else { return nil }
            if let list = try? await store.contentRuleList(forIdentifier: id) { return list }
            return try? await store.compileContentRuleList(forIdentifier: id, encodedContentRuleList: source)
        }
        compiled = task
        return await task.value
    }
}

/// Whether the network costs money (§5.5 "Only on Wi-Fi"): metered or Low Data Mode. A phone's
/// hotspot counts as metered, as iOS marks it.
@MainActor
final class NetworkCost {
    static let shared = NetworkCost()
    private(set) var expensive = false
    private var observers: [() -> Void] = []
    private let monitor = NWPathMonitor()

    private init() {
        monitor.pathUpdateHandler = { path in
            let expensive = path.isExpensive || path.isConstrained
            MainActor.assumeIsolated { NetworkCost.shared.update(expensive) }
        }
        monitor.start(queue: .main)
        expensive = monitor.currentPath.isExpensive || monitor.currentPath.isConstrained
    }

    /// `run` after every change, on the main thread.
    func observe(_ run: @escaping () -> Void) { observers.append(run) }

    private func update(_ value: Bool) {
        guard value != expensive else { return }
        expensive = value
        observers.forEach { $0() }
    }
}
