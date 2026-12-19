import BackgroundTasks
import Foundation
import os

/// The filter lists while the app is closed (docs/superpowers/specs/2026-12-19-five-features-design.md §2):
/// a `BGAppRefreshTask` at most twice a day, when iOS picks the moment. It turns Secure DNS on as
/// stored, downloads what is due and rebuilds the engine; WebKit's rules follow at once when the
/// app is on the screen, else when it comes back (`AdblockService.returnedToForeground`) or at the
/// next start, whose `ContentRules.prepare` sees a new key and compiles again.
enum FilterRefresh {
    static let identifier = "com.ctbrowser.filters"
    /// Lists are due after a day; half that keeps them within one day of fresh.
    static let interval: TimeInterval = 12 * 3600
    private static let log = Logger(subsystem: "com.ctbrowser", category: "filters")

    static func request(now: Date = Date()) -> BGAppRefreshTaskRequest {
        let request = BGAppRefreshTaskRequest(identifier: identifier)
        request.earliestBeginDate = now.addingTimeInterval(interval)
        return request
    }

    /// In `didFinishLaunching`, before the app finishes launching (Apple's rule for the handler).
    static func register() {
        BGTaskScheduler.shared.register(forTaskWithIdentifier: identifier, using: nil) { task in
            guard let refresh = task as? BGAppRefreshTask else { return task.setTaskCompleted(success: false) }
            run(refresh)
        }
    }

    /// When the app leaves the screen; a request already waiting is replaced.
    static func schedule() {
        do {
            try BGTaskScheduler.shared.submit(request())
        } catch {
            log.notice("refresh not scheduled: \(error.localizedDescription, privacy: .public)")
        }
    }

    /// Refreshes that brought new lists; each `AdblockService` compiles once per new count, so every
    /// window gets the lists.
    @MainActor private(set) static var updates = 0

    @MainActor static func markUpdated() {
        updates += 1
        NotificationCenter.default.post(name: .ctFiltersRefreshed, object: nil)
    }

    /// Secure DNS as stored before the first download: a launch in the background shows no page,
    /// so nothing else has started the proxy, and iOS may have closed its socket meanwhile.
    @MainActor static func networkReady() async {
        let dns = SecureDns.shared
        if dns.active { dns.restartIfNeeded() } else { dns.applySettings() }
        await withCheckedContinuation { (done: CheckedContinuation<Void, Never>) in
            dns.whenReady { done.resume() }
        }
    }

    private static func run(_ task: BGAppRefreshTask) {
        schedule()
        nonisolated(unsafe) let task = task
        // Completed once: by the work, or at once when iOS says the time is up.
        let completed = OSAllocatedUnfairLock(initialState: false)
        let complete: @Sendable (Bool) -> Void = { success in
            let first = completed.withLock { done in
                defer { done = true }
                return !done
            }
            if first { task.setTaskCompleted(success: success) }
        }
        let work = Task.detached(priority: .utility) {
            do {
                try Core.start(dataDir: Core.dataDir)
            } catch {
                return complete(false)
            }
            await networkReady()
            let outcome = await FilterUpdater().run(force: false)
            if outcome.updated > 0 { await markUpdated() }
            complete(outcome.planned == 0 || outcome.failed < outcome.planned)
        }
        task.expirationHandler = {
            work.cancel()
            complete(false)
        }
    }
}
