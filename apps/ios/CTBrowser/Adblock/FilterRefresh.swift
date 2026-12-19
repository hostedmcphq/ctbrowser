import BackgroundTasks
import Foundation
import os

/// The filter lists while the app is closed (docs/superpowers/specs/2026-12-19-five-features-design.md §2):
/// a `BGAppRefreshTask` at most twice a day, when iOS picks the moment. It turns Secure DNS on as
/// stored, downloads what is due and rebuilds the engine; WebKit's rules follow when the app comes
/// back to the screen (`AdblockService.returnedToForeground`) or at the next start, whose
/// `ContentRules.prepare` sees a new key and compiles again.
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

    /// New lists since WebKit's rules were last compiled; read once by `takeUpdated`.
    @MainActor private static var updatedInBackground = false

    @MainActor static func markUpdated() {
        updatedInBackground = true
    }

    @MainActor static func takeUpdated() -> Bool {
        defer { updatedInBackground = false }
        return updatedInBackground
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
        let work = Task.detached(priority: .utility) {
            do {
                try Core.start(dataDir: Core.dataDir)
            } catch {
                return task.setTaskCompleted(success: false)
            }
            await networkReady()
            let outcome = await FilterUpdater().run(force: false)
            if outcome.updated > 0 { await markUpdated() }
            task.setTaskCompleted(success: outcome.planned == 0 || outcome.failed < outcome.planned)
        }
        task.expirationHandler = { work.cancel() }
    }
}
