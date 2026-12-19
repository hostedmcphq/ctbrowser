import UIKit
import WebKit

/// Tabs and their web views together, without any screen (docs/decisions/2026-12-04-minggu23-24-ios-browser.md §3.2).
/// `BrowserViewController` draws it; tests drive it directly.
@MainActor
final class Browser: TabWebViewsDelegate {
    let store: TabStore
    let webViews: TabWebViews
    /// Files from pages, into Documents/Downloads.
    let downloads = DownloadManager()
    /// Tabs opened, closed or switched.
    var onTabsChange: (() -> Void)?
    /// The page of a tab changed (address, title, progress, counters, blocked page).
    var onTabChange: ((Tab) -> Void)?
    /// A tab's web view is about to go (frozen): last chance for its thumbnail.
    var willFreeze: ((Tab) -> Void)?
    /// Tabs whose page waits for the first filter lists (cold start); nil once they are in WebKit.
    private var waiting: [Tab]?

    /// `waitForRules`: no page loads before the first `setRules` or `startWaitingLoads`, so the
    /// tab restored at startup does not show ads while the lists are read.
    init(liveLimit: Int, cosmetics: Cosmetics = .bundled(extra: [Shield.script]), waitForRules: Bool = false) {
        store = TabStore(liveLimit: liveLimit)
        webViews = TabWebViews(cosmetics: cosmetics)
        waiting = waitForRules ? [] : nil
        webViews.delegate = self
        store.onChange = { [weak self] in self?.onTabsChange?() }
        // Settings › Ad blocking off for the whole app also releases the lists of open tabs;
        // Text size applies to open tabs at once.
        settingsObserver = NotificationCenter.default.addObserver(forName: .ctSettingsChanged, object: nil, queue: .main) { [weak self] note in
            let key = note.userInfo?["key"] as? String
            MainActor.assumeIsolated {
                if key == "text_zoom" { self?.webViews.applyTextZoom() }
                guard key == "adblock", let self else { return }
                self.webViews.refreshRules()
                for tab in self.store.tabs { self.onTabChange?(tab) }
            }
        }
    }

    nonisolated(unsafe) private var settingsObserver: NSObjectProtocol?

    deinit {
        if let settingsObserver { NotificationCenter.default.removeObserver(settingsObserver) }
    }

    var active: Tab? { store.active }

    // MARK: Tabs

    /// A tab showing `url`, or the new tab page for "".
    @discardableResult
    func newTab(url: String = "", incognito: Bool, parent: Tab? = nil, activate: Bool = true, group: TabGroup? = nil) -> Tab {
        let tab = store.open(url: "", incognito: incognito, parent: parent, activate: false, group: group)
        // Settings › Desktop site by default (docs/09 §11.5).
        tab.desktop = AppSettings.bool("desktop_mode_default")
        if activate { self.activate(tab) }
        if let target = URL(string: url), !url.isEmpty { load(target, in: tab) }
        return tab
    }

    /// Makes `tab` active; a frozen tab comes back, and tabs over the live limit freeze.
    func activate(_ tab: Tab) {
        store.activate(tab)
        if tab.web == nil, !tab.url.isEmpty, tab.blockedPage == nil { thaw(tab) }
        for victim in store.freezeVictims() { freeze(victim) }
    }

    func freeze(_ tab: Tab) {
        willFreeze?(tab)
        webViews.release(tab, keepState: true)
    }

    private func thaw(_ tab: Tab) {
        let restores = tab.interactionState != nil
        if !restores, hold(tab) { return }
        let web = webViews.make(for: tab)
        if !restores, let url = URL(string: tab.url) {
            let request = request(for: url)
            SecureDns.shared.whenReady { web.load(request) }
        }
    }

    /// True when `tab` must wait for the filter lists; it loads in `startWaitingLoads`.
    private func hold(_ tab: Tab) -> Bool {
        guard var list = waiting else { return false }
        if !list.contains(where: { $0 === tab }) { list.append(tab) }
        waiting = list
        return true
    }

    /// The pages held for the filter lists load now (also when the lists could not be made).
    func startWaitingLoads() {
        guard let tabs = waiting else { return }
        waiting = nil
        for tab in tabs where store.tabs.contains(where: { $0 === tab }) {
            guard !tab.url.isEmpty, let url = URL(string: tab.url) else { continue }
            start(url, in: tab, httpsTry: tab.httpsTry)
        }
        for victim in store.freezeVictims() { freeze(victim) }
    }

    /// Closes `tab`; with no tab left a new tab page opens.
    @discardableResult
    func close(_ tab: Tab) -> TabStore.ClosedTab {
        webViews.release(tab, keepState: true)
        let closed = store.close(tab)
        if store.tabs(incognito: true).isEmpty { webViews.endIncognito() }
        if let next = store.active {
            activate(next)
        } else {
            newTab(incognito: false)
        }
        return closed
    }

    func undo(_ closed: TabStore.ClosedTab) {
        store.undo(closed)
        if let active = store.active { activate(active) }
    }

    /// Undo of several closes: the tabs come back in their places.
    func undo(_ closed: [TabStore.ClosedTab]) {
        store.undo(closed)
        if let active = store.active { activate(active) }
    }

    /// Closes several tabs (Select tabs, Close group); with no tab left a new tab page opens.
    @discardableResult
    func closeTabs(_ list: [Tab]) -> [TabStore.ClosedTab] {
        for tab in list { webViews.release(tab, keepState: true) }
        let closed = store.closeTabs(list)
        if store.tabs(incognito: true).isEmpty { webViews.endIncognito() }
        if let next = store.active { activate(next) } else { newTab(incognito: false) }
        return closed
    }

    /// A recently closed tab again, with its back list when it closed in this run.
    @discardableResult
    func reopen(_ closed: RecentTab) -> Tab {
        _ = store.takeRecent(id: closed.id)
        let tab = store.open(url: closed.url, incognito: false, activate: false)
        tab.title = closed.title
        tab.interactionState = closed.state
        activate(tab)
        return tab
    }

    @discardableResult
    func closeAll(incognito: Bool) -> [TabStore.ClosedTab] {
        let closed = store.tabs(incognito: incognito).reversed().map { tab -> TabStore.ClosedTab in
            webViews.release(tab, keepState: false)
            return store.close(tab)
        }
        if incognito { webViews.endIncognito() }
        if let next = store.active { activate(next) } else { newTab(incognito: false) }
        return closed
    }

    // MARK: Session (docs/09 §2.6)

    /// Stores the normal tabs; false when the core refused.
    @discardableResult
    func saveSession() -> Bool {
        do {
            _ = try CtCore.call("settings.saveSession", ["session": store.snapshot()])
            return true
        } catch {
            return false
        }
    }

    /// The stored tabs come back frozen; only the active one gets a web view.
    func restoreSession() {
        guard let session = try? CtCore.call("settings.loadSession") as? [String: Any] else { return }
        store.restore(session)
        if let active = store.active { activate(active) }
    }

    // MARK: Profiles

    /// The open profile's pages go, and its incognito tabs with them; the result is its session.
    /// Its normal tabs stay in the store, frozen, in case the change of profile fails.
    func leaveProfile() -> [String: Any] {
        let session = store.snapshot()
        for tab in store.tabs { webViews.release(tab, keepState: !tab.incognito) }
        store.closeAll(incognito: true)
        webViews.endIncognito()
        return session
    }

    /// The profile the core has just opened: the tabs it was left with, or a new tab page.
    func enterProfile(reopen: Bool) {
        store.reset()
        webViews.forgetSites()
        downloads.profileOpened()
        if reopen { restoreSession() }
        if store.tabs.isEmpty { newTab(incognito: false) }
    }

    /// The change of profile failed: the tabs go on where they were.
    func stayInProfile() {
        if let active = store.active { activate(active) } else { newTab(incognito: false) }
    }

    // MARK: Pages

    /// Typed text: an address or a search with the chosen engine (`omnibox.classifyInput`).
    func open(_ text: String, in tab: Tab? = nil) {
        let t = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !t.isEmpty, let url = Self.classify(t) else { return }
        let target = tab ?? active ?? newTab(incognito: false)
        target.transition = "Typed"
        load(url, in: target)
    }

    static func classify(_ text: String) -> URL? {
        guard let kind = try? CtCore.call("omnibox.classifyInput", ["text": text]) as? [String: Any] else { return nil }
        let value = (kind["Url"] ?? kind["Search"]) as? [String: Any]
        return (value?["url"] as? String).flatMap(URL.init(string:))
    }

    /// A saved page from Downloads in a new tab, with its original address and no page script
    /// (§3.6). Nil when the file cannot be read.
    @discardableResult
    func openOffline(file: URL, original: String) -> Tab? {
        guard let data = try? Data(contentsOf: file), let address = URL(string: original) else { return nil }
        let tab = newTab(incognito: false)
        tab.url = original
        tab.showsNewTabPage = false
        webViews.loadOffline(data, original: address, in: tab)
        onTabChange?(tab)
        return tab
    }

    /// The registrable domain as the address bar shows it ("" when there is none).
    static func domain(of url: String) -> String {
        site(of: url) ?? URL(string: url)?.host() ?? ""
    }

    /// Loads `url` in `tab`; an http:// address tries its https:// form first (HTTPS-first).
    func load(_ url: URL, in tab: Tab) {
        let target = webViews.upgrade(url)
        if target != url { return loadTryingHttps(original: url, https: target, in: tab) }
        start(url, in: tab, httpsTry: nil)
    }

    /// The https:// form of `original`; when it fails, the "doesn't use https" warning.
    func loadTryingHttps(original: URL, https: URL, in tab: Tab) {
        start(https, in: tab, httpsTry: original.absoluteString)
    }

    /// "Continue to site" on the HTTPS-first warning: http for this site while the app runs.
    func continueToHttp(_ tab: Tab) {
        guard case .noHttps(let original) = tab.error, let url = URL(string: original) else { return }
        webViews.allowHttp(for: url)
        load(url, in: tab)
    }

    /// A load the app starts: with `DNT: 1` when Settings › Send "Do Not Track" is on (§3.11), and
    /// `Sec-GPC: 1` with Global Privacy Control (docs/decisions/2026-12-07-setelan-via.md §5.4).
    func request(for url: URL) -> URLRequest {
        var request = URLRequest(url: url)
        if AppSettings.bool("do_not_track") { request.setValue("1", forHTTPHeaderField: "DNT") }
        if AppSettings.bool("gpc") { request.setValue("1", forHTTPHeaderField: "Sec-GPC") }
        return request
    }

    private func start(_ url: URL, in tab: Tab, httpsTry: String?) {
        tab.url = url.absoluteString
        tab.showsNewTabPage = false
        tab.blockedPage = nil
        tab.error = nil
        tab.httpsTry = httpsTry
        if hold(tab) {
            onTabChange?(tab)
            return
        }
        let web = tab.web ?? webViews.make(for: tab)
        webViews.prepareRules(tab, for: url)
        webViews.prepareUserAgent(tab, for: url)
        let request = request(for: url)
        // At start, pages wait until WebKit uses the Secure DNS proxy (docs/09 §10.4).
        SecureDns.shared.whenReady { web.load(request) }
        onTabChange?(tab)
    }

    /// Back in the tab's history; from the first page to the new tab page, and from a child
    /// tab without history back to its parent (docs/09 §2.5). False when there is nowhere to go.
    @discardableResult
    func back(_ tab: Tab) -> Bool {
        if tab.blockedPage != nil {
            leaveBlockedPage(tab)
            return true
        }
        if let error = tab.error {
            // An empty error page is in the history: back goes past it. Other errors never loaded.
            guard case .http = error else {
                leaveErrorPage(tab)
                return true
            }
            tab.error = nil
        }
        if tab.showsNewTabPage { return false }
        if let web = tab.web, web.canGoBack {
            web.goBack()
            return true
        }
        if let parent = tab.parentId.flatMap(store.tab(id:)) {
            close(tab)
            activate(parent)
            return true
        }
        if !tab.url.isEmpty {
            tab.showsNewTabPage = true
            onTabChange?(tab)
            return true
        }
        return false
    }

    func forward(_ tab: Tab) {
        if tab.showsNewTabPage, tab.web?.url != nil {
            tab.showsNewTabPage = false
            onTabChange?(tab)
        } else {
            tab.web?.goForward()
        }
    }

    func reload(_ tab: Tab) {
        if let web = tab.web, web.url != nil { web.reload() } else if let url = URL(string: tab.url), !tab.url.isEmpty { load(url, in: tab) }
    }

    func setDesktop(_ on: Bool, for tab: Tab) {
        tab.desktop = on
        tab.desktopChosen = true
        if let web = tab.web, let url = web.url { webViews.prepareUserAgent(tab, for: url) }
        tab.web?.reload()
    }

    // MARK: Ad blocking

    func setRules(_ lists: [WKContentRuleList]) {
        webViews.setRules(lists)
        startWaitingLoads()
    }

    /// Site settings changed for `host` (nil: every site): the lists follow and its pages reload.
    func siteSettingsChanged(_ host: String?) {
        webViews.refreshRules()
        for tab in store.tabs {
            guard let url = tab.web?.url else { continue }
            if host == nil || Self.site(of: url.absoluteString) == host { tab.web?.reload() }
            onTabChange?(tab)
        }
    }

    /// The registrable domain the core keys site settings by ("news.kompas.com" → "kompas.com").
    static func site(of url: String) -> String? {
        (try? CtCore.call("omnibox.displayUrl", ["url": url]) as? [String: Any])?["domain"] as? String
    }

    /// Blocking on or off for the tab's site (all tabs, stored by Rust), then the page reloads.
    func setSiteEnabled(_ enabled: Bool, for tab: Tab) {
        guard let url = tab.web?.url else { return }
        _ = try? CtCore.call("adblock.setSiteEnabled", ["url_or_host": url.absoluteString, "enabled": enabled])
        webViews.prepareRules(tab, for: url)
        tab.web?.reload()
    }

    func openAnyway(_ tab: Tab) {
        guard let page = tab.blockedPage, let url = URL(string: page) else { return }
        webViews.allowHost(of: url)
        load(url, in: tab)
    }

    // MARK: Error pages (§3.1)

    /// Try again: the address that failed, loaded again.
    func retry(_ tab: Tab) {
        guard let url = URL(string: tab.error?.url ?? tab.url), !url.absoluteString.isEmpty else { return }
        load(url, in: tab)
    }

    /// "Clear cookies and try again" after too many redirects: the cookies of the address's host
    /// and its parent domains, then the page again (Android `SiteData.delete`).
    func clearCookiesAndRetry(_ tab: Tab) {
        guard let url = URL(string: tab.error?.url ?? tab.url), let host = url.host()?.lowercased(),
              let store = tab.web?.configuration.websiteDataStore.httpCookieStore else { return retry(tab) }
        Task { @MainActor [weak self] in
            for cookie in await store.allCookies() where Self.cookie(cookie, belongsTo: host) {
                await store.deleteCookie(cookie)
            }
            self?.load(url, in: tab)
        }
    }

    /// A cookie `host` sends: set for the host itself or one of its parent domains.
    static func cookie(_ cookie: HTTPCookie, belongsTo host: String) -> Bool {
        let domain = cookie.domain.lowercased().trimmingCharacters(in: CharacterSet(charactersIn: "."))
        return host == domain || host.hasSuffix("." + domain)
    }

    /// "Continue to <host> anyway": the host's certificate is accepted while the app runs.
    func continueDespiteCertificate(_ tab: Tab) {
        guard case .certificate(let url, let host, _) = tab.error, let target = URL(string: url) else { return }
        webViews.allowCertificate(host: host)
        load(target, in: tab)
    }

    /// Back from the error page to what the tab showed before, or the new tab page.
    func leaveErrorPage(_ tab: Tab) {
        tab.error = nil
        // The page shown before: WebKit's `url` may still be the one that failed.
        tab.url = tab.web?.backForwardList.currentItem?.url.absoluteString ?? ""
        onTabChange?(tab)
    }

    /// Back from the blocked page to what the tab showed before.
    func leaveBlockedPage(_ tab: Tab) {
        tab.blockedPage = nil
        tab.url = tab.web?.url?.absoluteString ?? ""
        onTabChange?(tab)
    }

    /// Asks the person to sign in (the screen's sheet); nil answers Cancel.
    var onLogin: ((Tab, String, String, Bool) async -> URLCredential?)?

    // MARK: TabWebViewsDelegate

    func tab(_ tab: Tab, wantsLoginFor host: String, realm: String, insecure: Bool) async -> URLCredential? {
        guard let onLogin else { return nil }
        return await onLogin(tab, host, realm, insecure)
    }

    func tabDidChange(_ tab: Tab) {
        onTabChange?(tab)
    }

    /// A link for another app; the screen decides (§3.10).
    var onExternal: ((Tab, URL, Bool) -> Void)?

    func tab(_ tab: Tab, wantsExternal url: URL, tapped: Bool) {
        onExternal?(tab, url, tapped)
    }

    func tab(_ opener: Tab, wantsChildWith configuration: WKWebViewConfiguration, for action: WKNavigationAction) -> WKWebView? {
        let child = store.open(url: "", incognito: opener.incognito, parent: opener, activate: false)
        let web = webViews.make(for: child, configuration: configuration)
        activate(child)
        return web
    }

    func tabWantsClose(_ tab: Tab) {
        close(tab)
    }

    func tab(_ tab: Tab, didStart download: WKDownload) {
        downloads.take(download, incognito: tab.incognito)
    }
}
