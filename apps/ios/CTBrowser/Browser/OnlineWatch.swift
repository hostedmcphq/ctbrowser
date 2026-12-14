import Foundation
import Network

/// Runs `onBack` once, on the main thread, when the network comes back after there was none: the
/// offline status page then loads the page again by itself (docs/decisions/2026-12-05-halaman-status.md
/// §2, Android `OnlineWatch`). A network that is already up when watching starts has to go away
/// and come back first; reloading at once would only show the same page.
@MainActor
final class OnlineWatch {
    private let onBack: () -> Void
    /// Nil until the first word on the network: where watching starts.
    private var armed: Bool?
    private var done = false
    private var monitor: NWPathMonitor?

    /// `satisfied`: whether there is a network now; nil leaves it to the first update.
    init(satisfied: Bool? = nil, onBack: @escaping () -> Void) {
        armed = satisfied.map { !$0 }
        self.onBack = onBack
    }

    /// Watches the phone's network (NWPathMonitor) until `stop()`.
    static func network(onBack: @escaping () -> Void) -> OnlineWatch {
        let watch = OnlineWatch(onBack: onBack)
        let monitor = NWPathMonitor()
        monitor.pathUpdateHandler = { [weak watch] path in
            let satisfied = path.status == .satisfied
            DispatchQueue.main.async { MainActor.assumeIsolated { watch?.update(satisfied: satisfied) } }
        }
        monitor.start(queue: DispatchQueue(label: "ct.online-watch"))
        watch.monitor = monitor
        return watch
    }

    func update(satisfied: Bool) {
        guard !done else { return }
        guard let armed else {
            self.armed = !satisfied
            return
        }
        if !satisfied {
            self.armed = true
        } else if armed {
            done = true
            monitor?.cancel()
            onBack()
        }
    }

    func stop() {
        done = true
        monitor?.cancel()
    }
}

/// Whether the phone has any network at all, kept up to date from app start (Android
/// `OnlineWatch.anyNetwork`). True until the first word, so nothing is called offline on a guess.
final class NetworkPath: @unchecked Sendable {
    static let shared = NetworkPath()
    private let monitor = NWPathMonitor()
    private let lock = NSLock()
    private var status: NWPath.Status?

    private init() {
        monitor.pathUpdateHandler = { [weak self] path in
            guard let self else { return }
            self.lock.lock()
            self.status = path.status
            self.lock.unlock()
        }
        monitor.start(queue: DispatchQueue(label: "ct.network-path"))
    }

    var anyNetwork: Bool {
        lock.lock()
        defer { lock.unlock() }
        return status != .unsatisfied
    }
}
