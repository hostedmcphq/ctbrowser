import Foundation

extension Notification.Name {
    /// The engine, an update's progress or its error changed (`AdblockService`).
    static let ctAdblockChanged = Notification.Name("ct.adblockChanged")
    /// A background refresh brought new lists (`FilterRefresh.markUpdated`).
    static let ctFiltersRefreshed = Notification.Name("ct.filtersRefreshed")
}

/// The ad blocker's life in the app (Android `AdblockStatusStore` and `FilterUpdateCoordinator`):
/// the engine from disk, its lists into WebKit, updates, and what Settings › Ad blocking shows.
@MainActor
final class AdblockService {
    private let browser: Browser
    private let rules: ContentRules
    private let updater: FilterUpdater
    private let autoUpdate: Bool
    private(set) var engine: FilterUpdater.Engine?
    private(set) var updating = false
    private(set) var lastError: String?
    /// `FilterRefresh.updates` this service's WebKit lists already hold.
    private var seenRefreshes = FilterRefresh.updates

    init(browser: Browser, rules: ContentRules, updater: FilterUpdater = FilterUpdater(), autoUpdate: Bool) {
        self.browser = browser
        self.rules = rules
        self.updater = updater
        self.autoUpdate = autoUpdate
    }

    /// Engine from disk, its lists into WebKit, then lists due for an update 2 s later.
    func start() {
        // Pages wait for the lists, which are read in well under a second when compiled before.
        // A compile after a lost store takes longer: past 3 s pages load without them.
        Task { [weak self] in
            try? await Task.sleep(for: .seconds(3))
            self?.browser.startWaitingLoads()
        }
        Task {
            engine = await updater.loadEngine()
            changed()
            if let lists = try? await rules.prepare() { browser.setRules(lists) } else { browser.startWaitingLoads() }
            guard autoUpdate else { return }
            try? await Task.sleep(for: .seconds(2))
            await update(force: false)
        }
    }

    /// "Update lists now" (`force`) and the checks after start; one at a time.
    func update(force: Bool) async {
        guard !updating else { return }
        updating = true
        lastError = nil
        changed()
        let outcome = await updater.run(force: force)
        if outcome.updated > 0 {
            if let engine = outcome.engine { self.engine = engine }
            await recompile()
        }
        if outcome.planned > 0, outcome.failed == outcome.planned {
            lastError = L("could_not_download_the_lists_check")
        }
        updating = false
        changed()
    }

    /// After the level or a list switch: rebuild from the stored lists, new WebKit lists, then
    /// fetch lists that were never downloaded.
    func listsChanged() async {
        if let status = FilterUpdater.engine(try? CtCore.call("filters.rebuildEngine")) { engine = status }
        changed()
        await recompile()
        if autoUpdate { await update(force: false) }
    }

    /// Blocking level: "standar" or "maksimal".
    func setPreset(_ id: String) async {
        do {
            _ = try CtCore.call("filters.setPreset", ["preset": id == "maksimal" ? "Maksimal" : "Standar"])
        } catch {
            return
        }
        await listsChanged()
    }

    /// My filters changed: new WebKit lists (only My filters' own list compiles again, or the
    /// lists' too after a user `@@`). Host scripts are asked for anew at every navigation.
    func myFiltersChanged() async {
        await recompile()
    }

    /// Back on the screen, or a refresh ended while on it: the engine a background refresh rebuilt
    /// (`FilterRefresh`) shows on Ad blocking and its lists reach WebKit, once per refresh.
    func returnedToForeground() async {
        guard FilterRefresh.updates != seenRefreshes else { return }
        seenRefreshes = FilterRefresh.updates
        let status = FilterUpdater.rebuildPending ? await updater.loadEngine() : FilterUpdater.engine(try? CtCore.call("adblock.engineStatus"))
        if let status { engine = status }
        changed()
        await recompile()
    }

    private func recompile() async {
        if let lists = try? await rules.prepare() { browser.setRules(lists) }
    }

    private func changed() {
        NotificationCenter.default.post(name: .ctAdblockChanged, object: nil)
    }

    // MARK: What the screen shows (Android `EngineStatus.title` and `detail`)

    var title: String {
        switch engine?.kind {
        case "Ready": L("ad_blocking_is_on")
        case "Starter": L("basic_blocking_until_the_lists_download")
        case "Loading": L("loading_ad_blocking")
        case "Failed": L("ad_blocking_could_not_start")
        default: L("ad_blocking_is_starting")
        }
    }

    var detail: String {
        if updating { return L("updating_lists") }
        if let lastError { return lastError }
        guard let engine else { return "" }
        switch engine.kind {
        case "Ready": return L("x_rules_from_x_lists_updated", Format.digits(engine.rules), "\(engine.lists)", Format.ago(engine.builtAtMs))
        case "Starter": return L("x_built_in_rules_for_the", Format.digits(engine.rules))
        case "Failed": return engine.message ?? ""
        default: return ""
        }
    }
}
