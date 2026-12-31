import UIKit
import WebKit

@MainActor
protocol TabWebViewsDelegate: AnyObject {
    /// Title, address, progress, blocked page or counters of `tab` changed.
    func tabDidChange(_ tab: Tab)
    /// A page opened a window that is not a pop-up ad: a child tab made with `configuration`.
    func tab(_ opener: Tab, wantsChildWith configuration: WKWebViewConfiguration, for action: WKNavigationAction) -> WKWebView?
    /// The page called `window.close()`.
    func tabWantsClose(_ tab: Tab)
    /// A file instead of a page: a type WebKit cannot show, an attachment, a `download` link.
    func tab(_ tab: Tab, didStart download: WKDownload)
    /// The tab on screen: only it may ask the person to sign in.
    var active: Tab? { get }
    /// HTTP login (§3.8): a credential for `host`, or nil for Cancel.
    func tab(_ tab: Tab, wantsLoginFor host: String, realm: String, insecure: Bool) async -> URLCredential?
    /// A link for another app (09 §11.5): `tapped` when the person tapped it, otherwise a redirect
    /// or a script of the page in a main frame.
    func tab(_ tab: Tab, wantsExternal url: URL, tapped: Bool)
}

/// One `WKWebView` per live tab (docs/decisions/2026-12-04-minggu23-24-ios-browser.md §3.2). Each
/// tab has its own `WKUserContentController`, so the filter lists can be lifted for one site in one
/// tab, and the shield count belongs to one tab. Incognito tabs share one non-persistent store.
@MainActor
final class TabWebViews: NSObject, WKNavigationDelegate, WKUIDelegate {
    weak var delegate: TabWebViewsDelegate?
    /// Shows JavaScript dialogs; nil answers them as cancelled.
    weak var presenter: UIViewController?
    /// The long-press menu for links and images; nil leaves no menu.
    weak var pageActions: PageActions?
    /// Camera and microphone; nil denies every request.
    weak var permissions: PermissionBroker?
    /// The text menu's Search (§3.14); nil leaves the system's menu as it is.
    var onSearchSelection: (() -> Void)?
    private let cosmetics: Cosmetics
    private(set) var incognitoStore: WKWebsiteDataStore?
    private var ruleLists: [WKContentRuleList] = []
    /// Grows with every new set of lists and every global switch change.
    private(set) var rulesVersion = 0
    private var applied: [ObjectIdentifier: (version: Int, on: Bool, images: Bool)] = [:]
    /// Blocks network images (`ImageRules`); nil until compiled.
    private var imageList: WKContentRuleList?
    /// Done once the image list is in (tests wait for it).
    private(set) var imageListReady: Task<Void, Never>?
    /// The network costs money (metered or Low Data Mode): "Only on Wi-Fi" and the data saver hold
    /// things back on it.
    var expensive: () -> Bool = { NetworkCost.shared.expensive }
    /// The data saver holds images and videos back now, on the page at `url` when given.
    func savesData(on url: URL? = nil) -> Bool { DataSaver.holds(metered: expensive(), on: url) }
    private var tabs: [ObjectIdentifier: Tab] = [:]
    private var observers: [ObjectIdentifier: [NSKeyValueObservation]] = [:]
    /// Hosts opened through "Open anyway" while the app runs.
    private var allowedHosts: Set<String> = []
    /// Hosts whose certificate error the person accepted, while the app runs, in every tab.
    private var certBypass: Set<String> = []
    /// Registrable domains whose http the person allowed after an https try failed, while the app runs.
    private(set) var httpAllowed: Set<String> = []
    /// Web views whose next main-frame load is a saved page, and those committing one.
    private var offlineLoads: Set<ObjectIdentifier> = []
    private var offlineCommits: Set<ObjectIdentifier> = []
    /// The main-frame address each web view is loading, until it commits or fails.
    private var provisional: [ObjectIdentifier: URL] = [:]
    /// The main frame's answer of 400 or more, until its page finishes (an empty one gets the status page).
    private var httpErrors: [ObjectIdentifier: (url: URL, status: Int)] = [:]

    init(cosmetics: Cosmetics) {
        self.cosmetics = cosmetics
        super.init()
        imageListReady = Task { [weak self] in
            let list = await ImageRules.list()
            guard let self else { return }
            self.imageList = list
            self.refreshRules()
        }
        // Lists go on and off as the network changes; open pages do not load again (§5.5).
        NetworkCost.shared.observe { [weak self] in self?.refreshRules() }
    }

    func tab(for web: WKWebView) -> Tab? {
        tabs[ObjectIdentifier(web)]
    }

    /// Settings › Text size as a `pageZoom` factor; 0 (unset) is 100%.
    static var textZoom: CGFloat {
        let percent = AppSettings.all["text_zoom"] as? Int ?? 100
        return CGFloat(percent == 0 ? 100 : min(max(percent, 50), 300)) / 100
    }

    /// Text size changed: every live web view takes it without a reload.
    func applyTextZoom() {
        let zoom = Self.textZoom
        for tab in tabs.values { tab.web?.pageZoom = zoom }
    }

    /// A web view for `tab`, from WebKit's `configuration` for a child window. A frozen tab gets
    /// its back and forward list back.
    @discardableResult
    func make(for tab: Tab, configuration: WKWebViewConfiguration? = nil) -> WKWebView {
        let config = configuration ?? WKWebViewConfiguration()
        if configuration == nil {
            config.websiteDataStore = tab.incognito ? incognitoDataStore() : Profiles.shared.store
            config.allowsInlineMediaPlayback = true
            // Picture-in-picture (§3.14; WebKit offers it only with the audio background mode, which
            // App Review refused) and Force enable zoom (§3.13). A child window gets its
            // opener's configuration from WebKit, these included.
            config.allowsPictureInPictureMediaPlayback = true
            config.ignoresViewportScaleLimits = AppSettings.bool("force_zoom")
        }
        // Safe Browsing (§3.12): WebKit's own warning page, set on every web view.
        config.preferences.isFraudulentWebsiteWarningEnabled = true
        let controller = WKUserContentController()
        config.userContentController = controller
        cosmetics.attach(controller, metered: expensive())
        controller.add(ShieldHandler(tab: tab) { [weak self] in self?.delegate?.tabDidChange($0) },
                       contentWorld: .page, name: "ctRes")
        controller.add(ImageTaps { [weak self, weak tab] src in tab.map { self?.showImage(src, on: $0) } },
                       contentWorld: .page, name: "ctImage")
        let web = PageWebView(frame: .zero, configuration: config)
        web.onSearch = { [weak self] in self?.onSearchSelection?() }
        web.allowsBackForwardNavigationGestures = true
        // Find in page: the system's find bar (§3.3).
        web.isFindInteractionEnabled = true
        // Settings › Text size (§3.13): the whole page scales, like Safari's aA.
        web.pageZoom = Self.textZoom
        web.navigationDelegate = self
        web.uiDelegate = self
        #if DEBUG
        web.isInspectable = true
        #endif
        tabs[ObjectIdentifier(web)] = tab
        tab.web = web
        applyRules(web, url: nil)
        observe(web, tab)
        if let state = tab.interactionState {
            web.interactionState = state
            tab.interactionState = nil
        }
        return web
    }

    /// Drops the web view of `tab`; `keepState` keeps its back and forward list for later.
    func release(_ tab: Tab, keepState: Bool) {
        guard let web = tab.web else { return }
        if keepState { tab.interactionState = web.interactionState }
        let id = ObjectIdentifier(web)
        observers[id] = nil
        tabs[id] = nil
        applied[ObjectIdentifier(web.configuration.userContentController)] = nil
        web.stopLoading()
        web.navigationDelegate = nil
        web.uiDelegate = nil
        web.configuration.userContentController.removeAllScriptMessageHandlers()
        web.removeFromSuperview()
        tab.web = nil
        // Its page is gone: so is the request log the privacy report reads.
        CtCore.resetTab(tab.runtimeId)
    }

    private func incognitoDataStore() -> WKWebsiteDataStore {
        if let incognitoStore { return incognitoStore }
        let store = WKWebsiteDataStore.nonPersistent()
        incognitoStore = store
        SecureDns.shared.configure(store, incognito: true)
        return store
    }

    /// The last incognito tab closed: its cookies and storage go with the store (ADR-23).
    func endIncognito() {
        incognitoStore = nil
        SecureDns.shared.clearIncognito()
    }

    /// What this run learned about sites (blocked pages opened anyway, http pages and certificates
    /// accepted) belongs to the profile that closes.
    func forgetSites() {
        allowedHosts = []
        httpAllowed = []
        certBypass = []
    }

    // MARK: Filter lists

    /// New compiled lists for every tab, except where the site is switched off.
    func setRules(_ lists: [WKContentRuleList]) {
        ruleLists = lists
        rulesVersion += 1
        for web in tabs.values.compactMap(\.web) {
            applyRules(web, url: web.url)
        }
    }

    /// Ad blocking was switched on or off for the whole app, the network changed or the images
    /// setting: lists on or off in every open tab.
    func refreshRules() {
        rulesVersion += 1
        for web in tabs.values.compactMap(\.web) {
            applyRules(web, url: web.url)
        }
    }

    /// A saved page (`.webarchive`) under its original address (§3.6).
    func loadOffline(_ data: Data, original: URL, in tab: Tab) {
        let web = tab.web ?? make(for: tab)
        offlineLoads.insert(ObjectIdentifier(web))
        web.load(data, mimeType: DownloadManager.webArchiveType, characterEncodingName: "utf-8", baseURL: original)
    }

    // MARK: HTTPS-first (§3.10, Android `upgrade`)

    private static let localSuffixes = [".local", ".localhost", ".internal", ".lan", ".home.arpa", ".test"]

    /// The https:// form of an http:// address on the default port, else `url` itself. Local
    /// names, IP addresses and sites the person let through stay on http.
    func upgrade(_ url: URL) -> URL {
        guard url.scheme?.lowercased() == "http", url.port == nil, let host = url.host()?.lowercased(),
              Self.publicHost(host), AppSettings.bool("https_first") else { return url }
        if httpAllowed.contains(Browser.site(of: url.absoluteString) ?? host) { return url }
        var parts = URLComponents(url: url, resolvingAgainstBaseURL: false)
        parts?.scheme = "https"
        return parts?.url ?? url
    }

    static func publicHost(_ host: String) -> Bool {
        host.contains(".") && !host.allSatisfy { $0.isNumber || $0 == "." } && !host.contains(":")
            && !localSuffixes.contains { host.hasSuffix($0) }
    }

    /// "Continue to site": http for this site while the app runs.
    func allowHttp(for url: URL) {
        if let site = Browser.site(of: url.absoluteString) ?? url.host()?.lowercased() { httpAllowed.insert(site) }
    }

    /// The https try of `tab` failed: the page waits behind the "not secure" warning.
    private func httpsFailed(_ tab: Tab, _ webView: WKWebView) {
        guard let original = tab.httpsTry else { return }
        tab.httpsTry = nil
        tab.error = .noHttps(url: original)
        tab.url = original
        tab.progress = 1
        provisional[ObjectIdentifier(webView)] = nil
        webView.stopLoading()
        delegate?.tabDidChange(tab)
    }

    private static func sameHost(_ a: String?, _ b: URL?) -> Bool {
        guard let a = a.flatMap(URL.init(string:))?.host()?.lowercased(), let b = b?.host()?.lowercased() else { return false }
        return a == b
    }

    func allowCertificate(host: String) {
        certBypass.insert(host.lowercased())
    }

    func allowHost(of url: URL) {
        if let host = url.host() { allowedHosts.insert(host) }
    }

    func blockingOn(for url: URL) -> Bool {
        if let host = url.host(), allowedHosts.contains(host) { return false }
        return (try? CtCore.call("adblock.isSiteEnabled", ["url_or_host": url.absoluteString]) as? Bool) ?? true
    }

    /// The user agent of `tab` for the site of `url` (§5.2); call before loading `url`.
    func prepareUserAgent(_ tab: Tab, for url: URL) {
        if let web = tab.web, Self.isWeb(url) { applyUserAgent(web, SiteUserAgent.choice(for: tab, url: url)) }
    }

    /// True when `customUserAgent` changed: a load already asked for keeps the old string.
    @discardableResult
    private func applyUserAgent(_ web: WKWebView, _ choice: SiteUserAgent.Choice) -> Bool {
        guard (web.customUserAgent ?? "") != (choice.custom ?? "") else { return false }
        web.customUserAgent = choice.custom
        return true
    }

    /// Lists on or off in `tab` for the site of `url`; call before loading `url`.
    func prepareRules(_ tab: Tab, for url: URL) {
        if let web = tab.web { applyRules(web, url: url) }
    }

    /// Lists on or off for the site of `url`; true when that changed something.
    @discardableResult
    private func applyRules(_ web: WKWebView, url: URL?) -> Bool {
        let controller = web.configuration.userContentController
        let on = url.map(blockingOn(for:)) ?? true
        let images = url.map(imagesBlocked(for:)) ?? false
        let key = ObjectIdentifier(controller)
        if let done = applied[key], done.version == rulesVersion, done.on == on, done.images == images { return false }
        controller.removeAllContentRuleLists()
        if on { ruleLists.forEach(controller.add) }
        if images, let imageList { controller.add(imageList) }
        applied[key] = (rulesVersion, on, images)
        return true
    }

    /// The image at `src`, which the data saver holds on the page of `tab`, loads now: a tap on its
    /// box, or Load image. WebKit asks its lists in the moment the page's script gives the image its
    /// address again and takes these calls in order, so no other image comes with it
    /// (docs/superpowers/specs/2026-12-31-image-boxes-design.md).
    func showImage(_ src: String, on tab: Tab) {
        guard let web = tab.web, let url = try? JSONEncoder().encode(src) else { return }
        let controller = web.configuration.userContentController
        let list = applied[ObjectIdentifier(controller)]?.images == true ? imageList : nil
        if let list { controller.remove(list) }
        web.evaluateJavaScript("dispatchEvent(new CustomEvent('ct-image',{detail:\(String(decoding: url, as: UTF8.self))}));1")
        if let list { controller.add(list) }
    }

    /// The list that holds images back, where the site of `url` shows none now (the simplified view).
    func heldImages(for url: URL) -> WKContentRuleList? {
        imagesBlocked(for: url) ? imageList : nil
    }

    /// No network images for the site of `url` now (docs/decisions/2026-12-07-setelan-via.md §5.5).
    private func imagesBlocked(for url: URL) -> Bool {
        guard Self.isWeb(url) else { return false }
        let state = try? CtCore.call("sites.sitePermission", ["url": url.absoluteString, "permission": "Images"]) as? String
        return ImageRules.blocks(state, expensive: expensive())
    }

    // MARK: State

    private func observe(_ web: WKWebView, _ tab: Tab) {
        let changed: (WKWebView) -> Void = { [weak self, weak tab] web in
            MainActor.assumeIsolated {
                guard let self, let tab else { return }
                self.sync(tab, web)
            }
        }
        observers[ObjectIdentifier(web)] = [
            web.observe(\.url) { w, _ in changed(w) },
            web.observe(\.title) { w, _ in changed(w) },
            web.observe(\.estimatedProgress) { w, _ in changed(w) },
            web.observe(\.isLoading) { w, _ in changed(w) },
            web.observe(\.canGoBack) { w, _ in changed(w) },
            web.observe(\.canGoForward) { w, _ in changed(w) },
        ]
    }

    private func sync(_ tab: Tab, _ web: WKWebView) {
        if let url = web.url, tab.blockedPage == nil, tab.error == nil, !url.absoluteString.isEmpty {
            tab.url = url.absoluteString
        }
        let title = web.title ?? ""
        // A reopened or restored tab keeps its stored title until the page has one or is done.
        if title != tab.title, !title.isEmpty || !web.isLoading {
            tab.title = title
            if !tab.incognito, !title.isEmpty, let url = web.url, Self.isWeb(url) {
                _ = try? CtCore.call("history.updateTitle", ["url": url.absoluteString, "title": title])
            }
        }
        tab.progress = web.isLoading ? web.estimatedProgress : 1
        delegate?.tabDidChange(tab)
    }

    private static func isWeb(_ url: URL) -> Bool {
        let scheme = url.scheme?.lowercased()
        return scheme == "http" || scheme == "https"
    }

    /// Schemes WebKit shows itself; every other scheme belongs to another app (§3.10).
    private static let ownSchemes: Set<String> = ["http", "https", "about", "data", "blob", "file", "javascript"]

    static func isExternal(_ url: URL) -> Bool {
        guard let scheme = url.scheme?.lowercased() else { return false }
        return !ownSchemes.contains(scheme)
    }

    // MARK: WKNavigationDelegate

    func webView(
        _ webView: WKWebView,
        decidePolicyFor action: WKNavigationAction,
        preferences: WKWebpagePreferences,
        decisionHandler: @escaping @MainActor @Sendable (WKNavigationActionPolicy, WKWebpagePreferences) -> Void
    ) {
        guard let tab = tab(for: webView) else { return decisionHandler(.allow, preferences) }
        preferences.preferredContentMode = tab.desktop ? .desktop : .mobile
        if action.shouldPerformDownload { return decisionHandler(.download, preferences) }
        // Another app's link never loads here: a tap opens it, a page's own jump asks first,
        // and a frame's jump is dropped.
        if let url = action.request.url, Self.isExternal(url) {
            decisionHandler(.cancel, preferences)
            let tapped = action.navigationType == .linkActivated
            if tapped || action.targetFrame?.isMainFrame != false {
                delegate?.tab(tab, wantsExternal: url, tapped: tapped)
            }
            return
        }
        // A saved page, or a reload of one: no page script, nothing to check or upgrade.
        let id = ObjectIdentifier(webView)
        if action.targetFrame?.isMainFrame == true,
           offlineLoads.remove(id) != nil || (tab.offlineCopy && action.navigationType == .reload) {
            preferences.allowsContentJavaScript = false
            offlineCommits.insert(id)
            tab.error = nil
            tab.blockedPage = nil
            return decisionHandler(.allow, preferences)
        }
        guard action.targetFrame?.isMainFrame ?? false, let url = action.request.url, Self.isWeb(url)
        else { return decisionHandler(.allow, preferences) }
        applySite(webView, preferences, url)
        let agent = SiteUserAgent.choice(for: tab, url: url)
        preferences.preferredContentMode = agent.desktop ? .desktop : .mobile
        let agentChanged = applyUserAgent(webView, agent)
        // Typed or opened addresses, links and GET redirects; not back/forward, reload or a
        // form POST, whose body a rewritten GET would lose (docs/09 §3.7).
        if action.navigationType != .backForward, action.navigationType != .reload,
           (action.request.httpMethod ?? "GET").uppercased() == "GET",
           !(url.host().map(allowedHosts.contains) ?? false),
           let verdict = CtCore.checkNavigation(url.absoluteString) {
            decisionHandler(.cancel, preferences)
            if verdict.isEmpty {
                tab.blockedPage = url.absoluteString
                tab.progress = 1
                delegate?.tabDidChange(tab)
            } else if let clean = URL(string: verdict) {
                webView.load(URLRequest(url: clean))
            }
            return
        }
        // A redirect from the https try back to http on the same host: the site has no https.
        if tab.httpsTry != nil, url.scheme == "http", Self.sameHost(tab.httpsTry, url) {
            decisionHandler(.cancel, preferences)
            return httpsFailed(tab, webView)
        }
        // A link to an http:// page: its https:// form first.
        if action.navigationType != .backForward, action.navigationType != .reload,
           (action.request.httpMethod ?? "GET").uppercased() == "GET" {
            let target = upgrade(url)
            if target != url {
                decisionHandler(.cancel, preferences)
                tab.httpsTry = url.absoluteString
                webView.load(URLRequest(url: target))
                return
            }
        }
        // A link to a site whose switch or user agent differs: the change reaches WebKit before
        // the page only when the load starts after it, so the navigation starts again, once.
        if applyRules(webView, url: url) || agentChanged, action.navigationType != .backForward,
           (action.request.httpMethod ?? "GET").uppercased() == "GET" {
            decisionHandler(.cancel, preferences)
            var request = action.request
            request.setValue(nil, forHTTPHeaderField: "User-Agent")
            webView.load(request)
            return
        }
        cosmetics.prepare(webView.configuration.userContentController, for: url, incognito: tab.incognito, metered: expensive())
        tab.blockedPage = nil
        tab.error = nil
        provisional[ObjectIdentifier(webView)] = url
        tab.showsNewTabPage = false
        delegate?.tabDidChange(tab)
        decisionHandler(.allow, preferences)
    }

    /// A file the page cannot show, or one the server sends as an attachment, downloads.
    func webView(
        _ webView: WKWebView,
        decidePolicyFor response: WKNavigationResponse,
        decisionHandler: @escaping @MainActor @Sendable (WKNavigationResponsePolicy) -> Void
    ) {
        let http = response.response as? HTTPURLResponse
        let disposition = http?.value(forHTTPHeaderField: "Content-Disposition") ?? ""
        let attachment = disposition.trimmingCharacters(in: .whitespaces).lowercased().hasPrefix("attachment")
        if response.isForMainFrame {
            let id = ObjectIdentifier(webView)
            if let http, let url = http.url, http.statusCode >= 400 { httpErrors[id] = (url, http.statusCode) } else { httpErrors[id] = nil }
        }
        decisionHandler(response.isForMainFrame && (!response.canShowMIMEType || attachment) ? .download : .allow)
    }

    func webView(_ webView: WKWebView, navigationAction: WKNavigationAction, didBecome download: WKDownload) {
        if let tab = tab(for: webView) { delegate?.tab(tab, didStart: download) }
    }

    func webView(_ webView: WKWebView, navigationResponse: WKNavigationResponse, didBecome download: WKDownload) {
        if let tab = tab(for: webView) { delegate?.tab(tab, didStart: download) }
    }

    /// Site settings for the page about to load (docs/03 §6.9, Android `applySite`): JavaScript
    /// and pop-ups, decided before the main frame commits so they hold from its first script.
    private func applySite(_ webView: WKWebView, _ preferences: WKWebpagePreferences, _ url: URL) {
        func state(_ permission: String) -> String? {
            try? CtCore.call("sites.sitePermission", ["url": url.absoluteString, "permission": permission]) as? String
        }
        preferences.allowsContentJavaScript = state("Javascript") != "Block"
        // Without it WebKit opens windows only on a tap, the default for every site.
        webView.configuration.preferences.javaScriptCanOpenWindowsAutomatically = state("Popups") == "Allow"
    }

    /// A new document: the shield counts from 0. Not at the decision, because the old page keeps
    /// loading until the new one arrives, and a link within the page commits nothing.
    func webView(_ webView: WKWebView, didCommit navigation: WKNavigation!) {
        guard let tab = tab(for: webView) else { return }
        provisional[ObjectIdentifier(webView)] = nil
        tab.httpsTry = nil
        tab.readerable = false
        tab.offlineCopy = offlineCommits.remove(ObjectIdentifier(webView)) != nil
        let host = webView.url?.host()?.lowercased() ?? ""
        tab.certificateBypassed = webView.url?.scheme == "https" && certBypass.contains(host)
        tab.generation += 1
        tab.blocked = 0
        tab.trackers = 0
        CtCore.resetTab(tab.runtimeId)
        delegate?.tabDidChange(tab)
    }

    func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) {
        guard let tab = tab(for: webView), let url = webView.url, Self.isWeb(url) else { return }
        if !tab.incognito, !tab.offlineCopy {
            _ = try? CtCore.call("history.recordVisit", [
                "url": url.absoluteString, "title": webView.title ?? "", "transition": tab.transition, "incognito": false,
            ])
        }
        tab.transition = "Link"
        sync(tab, webView)
        let generation = tab.generation
        if let failed = httpErrors.removeValue(forKey: ObjectIdentifier(webView)), failed.url == url {
            statusPageIfEmpty(tab, webView, url: url, status: failed.status)
        }
        Task { @MainActor [weak self] in
            let readerable = await Reader.check(webView)
            guard tab.generation == generation, tab.readerable != readerable else { return }
            tab.readerable = readerable
            self?.delegate?.tabDidChange(tab)
        }
    }

    // MARK: Errors and certificates (§3.1)

    /// A page of 400 or more with nothing to show gets the status page instead of a blank one; a
    /// site's own error page shows as it is (docs/decisions/2026-12-05-halaman-status.md §2).
    private func statusPageIfEmpty(_ tab: Tab, _ webView: WKWebView, url: URL, status: Int) {
        let generation = tab.generation
        Task { @MainActor [weak self] in
            let empty = (try? await webView.callAsyncJavaScript(Self.emptyPageJs, contentWorld: .defaultClient)) as? Bool ?? false
            guard empty, tab.generation == generation, tab.error == nil, webView.url == url else { return }
            tab.error = .http(url: url.absoluteString, status: status)
            self?.delegate?.tabDidChange(tab)
        }
    }

    /// True when the page shows nothing: no text, no picture, no field (Android `EMPTY_PAGE_JS`).
    static let emptyPageJs = """
        const b = document.body;
        if (!b) return true;
        if ((b.innerText || '').trim()) return false;
        return !document.querySelector('img,video,audio,iframe,frame,canvas,svg,object,embed,picture,input,textarea,select,button');
        """

    func webView(_ webView: WKWebView, didFailProvisionalNavigation navigation: WKNavigation!, withError error: Error) {
        guard let tab = tab(for: webView) else { return }
        let failing = provisional.removeValue(forKey: ObjectIdentifier(webView))
        let e = error as NSError
        // Stopped, replaced by another load, or turned into a download.
        if e.domain == NSURLErrorDomain, e.code == NSURLErrorCancelled { return }
        if e.domain == "WebKitErrorDomain", e.code == 102 || e.code == 204 { return }
        guard tab.error == nil else { return }
        let url = (e.userInfo[NSURLErrorFailingURLStringErrorKey] as? String) ?? failing?.absoluteString ?? tab.url
        let host = URL(string: url)?.host() ?? ""
        // Through Secure DNS WebKit says "connection lost" for every failed tunnel; the proxy knows why.
        let unfound = SecureDns.shared.takeUnfound(host)
        let failure = unfound == .missing ? PageError.network(url: url, code: NSURLErrorCannotFindHost, lookup: false)
            : PageError.network(url: url, code: e.code, lookup: unfound == .unanswered, domain: e.domain)
        // A name that was not found, or no network, says nothing about the site's https (Android, desktop).
        if tab.httpsTry != nil, Self.sameHost(tab.httpsTry, URL(string: url)),
           ![.offline, .notFound, .secureDns].contains(PageProblem.of(failure)) { return httpsFailed(tab, webView) }
        tab.error = failure
        tab.errorOffline = PageProblem.offline(failure, anyNetwork: NetworkPath.shared.anyNetwork)
        tab.url = url
        tab.progress = 1
        delegate?.tabDidChange(tab)
    }

    /// Server trust: a failed check on the page's own host shows the warning, unless the person
    /// already went on for that host; other challenges keep WebKit's handling.
    func webView(_ webView: WKWebView, didReceive challenge: URLAuthenticationChallenge,
                 completionHandler: @escaping @MainActor @Sendable (URLSession.AuthChallengeDisposition, URLCredential?) -> Void) {
        let space = challenge.protectionSpace
        let method = space.authenticationMethod
        if !space.isProxy(), method == NSURLAuthenticationMethodHTTPBasic || method == NSURLAuthenticationMethodHTTPDigest {
            return login(webView, challenge, completionHandler)
        }
        guard method == NSURLAuthenticationMethodServerTrust, let trust = space.serverTrust else {
            return completionHandler(.performDefaultHandling, nil)
        }
        let host = space.host.lowercased()
        if certBypass.contains(host) { return completionHandler(.useCredential, URLCredential(trust: trust)) }
        var failure: CFError?
        if SecTrustEvaluateWithError(trust, &failure) { return completionHandler(.performDefaultHandling, nil) }
        completionHandler(.cancelAuthenticationChallenge, nil)
        guard let tab = tab(for: webView), let page = provisional[ObjectIdentifier(webView)],
              page.host()?.lowercased() == host else { return }
        // A certificate that does not fit on an https try: the site does not really do https.
        if tab.httpsTry != nil, Self.sameHost(tab.httpsTry, page) { return httpsFailed(tab, webView) }
        tab.error = .certificate(url: page.absoluteString, host: host, reason: Self.reason(trust, failure))
        tab.url = page.absoluteString
        tab.progress = 1
        delegate?.tabDidChange(tab)
    }

    /// HTTP login (§3.8): the sheet for the tab on screen, at most 3 tries. Without an answer the
    /// server's own 401 page shows, as on Android. The credential lasts for this session only.
    private func login(_ webView: WKWebView, _ challenge: URLAuthenticationChallenge,
                       _ completionHandler: @escaping @MainActor @Sendable (URLSession.AuthChallengeDisposition, URLCredential?) -> Void) {
        let space = challenge.protectionSpace
        guard let tab = tab(for: webView), let delegate, delegate.active === tab, challenge.previousFailureCount < 3 else {
            return completionHandler(.performDefaultHandling, nil)
        }
        Task { @MainActor in
            let credential = await delegate.tab(tab, wantsLoginFor: space.host, realm: space.realm ?? "",
                                                insecure: !space.receivesCredentialSecurely)
            completionHandler(credential == nil ? .performDefaultHandling : .useCredential, credential)
        }
    }

    /// The end of "The certificate of <host> …" for a failed trust check, the most severe first
    /// as Android's `SslError.primaryError`: untrusted, another site's, then dates.
    static func reason(_ trust: SecTrust, _ error: CFError?) -> String {
        let details = (SecTrustCopyResult(trust) as? [String: Any])?["TrustResultDetails"] as? [[String: Any]] ?? []
        func failed(_ key: String) -> Bool { details.contains { $0[key] as? Bool == false } }
        if failed("AnchorTrusted") { return L("is_not_from_a_trusted_authority") }
        if failed("SSLHostname") { return L("belongs_to_a_different_site") }
        if failed("TemporalValidity") {
            let leaf = (SecTrustCopyCertificateChain(trust) as? [SecCertificate])?.first
            if #available(iOS 18.0, *), let leaf, let start = SecCertificateCopyNotValidBeforeDate(leaf) as Date?, start > Date() {
                return L("is_not_valid_yet")
            }
            return L("has_expired")
        }
        return switch error.map({ OSStatus(CFErrorGetCode($0)) }) {
        case errSecCertificateExpired: L("has_expired")
        case errSecCertificateNotValidYet: L("is_not_valid_yet")
        case errSecHostNameMismatch: L("belongs_to_a_different_site")
        case errSecNotTrusted, errSecCreateChainFailed: L("is_not_from_a_trusted_authority")
        default: L("could_not_be_verified")
        }
    }

    /// Errors a network gives when it blocks a site through DNS (Android `DNS_BLOCK_ERRORS`).
    static func dnsBlockLike(_ e: NSError) -> Bool {
        e.domain == NSURLErrorDomain && [NSURLErrorCannotFindHost, NSURLErrorDNSLookupFailed, NSURLErrorCannotConnectToHost,
                                         NSURLErrorNetworkConnectionLost, NSURLErrorTimedOut].contains(e.code)
    }

    func webViewWebContentProcessDidTerminate(_ webView: WKWebView) {
        webView.reload()
    }

    // MARK: WKUIDelegate

    func webView(
        _ webView: WKWebView,
        createWebViewWith configuration: WKWebViewConfiguration,
        for action: WKNavigationAction,
        windowFeatures: WKWindowFeatures
    ) -> WKWebView? {
        guard let opener = tab(for: webView) else { return nil }
        if let url = action.request.url?.absoluteString, !url.isEmpty,
           CtCore.checkPopup(url, opener: webView.url?.absoluteString ?? "", tab: opener.runtimeId) {
            return nil
        }
        return delegate?.tab(opener, wantsChildWith: configuration, for: action)
    }

    /// Long press on a link or an image: our menu (§3.2). WebKit gives only the link's address; the
    /// touch record adds its text and the image.
    func webView(_ webView: WKWebView, contextMenuConfigurationForElement elementInfo: WKContextMenuElementInfo,
                 completionHandler: @escaping @MainActor @Sendable (UIContextMenuConfiguration?) -> Void) {
        guard let tab = tab(for: webView), let actions = pageActions else { return completionHandler(nil) }
        let link = elementInfo.linkURL
        Task { @MainActor in
            let touched = await actions.touched(in: webView)
            guard !actions.groups(for: tab, link: link, touched: touched).isEmpty else { return completionHandler(nil) }
            let menu = actions.menu(for: tab, link: link, touched: touched)
            completionHandler(UIContextMenuConfiguration(identifier: nil, previewProvider: nil) { _ in menu })
        }
    }

    /// Camera and microphone (§3.9): the site's stored answer, or the sheet for the tab on screen.
    func webView(_ webView: WKWebView, requestMediaCapturePermissionFor origin: WKSecurityOrigin,
                 initiatedByFrame frame: WKFrameInfo, type: WKMediaCaptureType,
                 decisionHandler: @escaping @MainActor @Sendable (WKPermissionDecision) -> Void) {
        guard let tab = tab(for: webView), let broker = permissions else { return decisionHandler(.deny) }
        var url = "\(origin.protocol)://\(origin.host)"
        if origin.port != 0 { url += ":\(origin.port)" }
        let canAsk = delegate?.active === tab
        Task { @MainActor in
            decisionHandler(await broker.decide(url: url, permissions: PermissionBroker.permissions(for: type),
                                                incognito: tab.incognito, canAsk: canAsk))
        }
    }

    func webViewDidClose(_ webView: WKWebView) {
        if let tab = tab(for: webView) { delegate?.tabWantsClose(tab) }
    }

    func webView(_ webView: WKWebView, runJavaScriptAlertPanelWithMessage message: String,
                 initiatedByFrame frame: WKFrameInfo, completionHandler: @escaping @MainActor @Sendable () -> Void) {
        present(message, frame: frame, cancel: nil, ok: L("ok")) { _ in completionHandler() }
    }

    func webView(_ webView: WKWebView, runJavaScriptConfirmPanelWithMessage message: String,
                 initiatedByFrame frame: WKFrameInfo, completionHandler: @escaping @MainActor @Sendable (Bool) -> Void) {
        present(message, frame: frame, cancel: L("cancel"), ok: L("ok")) { completionHandler($0 != nil) }
    }

    func webView(_ webView: WKWebView, runJavaScriptTextInputPanelWithPrompt prompt: String, defaultText: String?,
                 initiatedByFrame frame: WKFrameInfo, completionHandler: @escaping @MainActor @Sendable (String?) -> Void) {
        present(prompt, frame: frame, cancel: L("cancel"), ok: L("ok"), text: defaultText ?? "") { completionHandler($0) }
    }

    /// A JavaScript dialog titled with the page's host; `done` gets nil for Cancel.
    private func present(_ message: String, frame: WKFrameInfo, cancel: String?, ok: String, text: String? = nil,
                         done: @escaping @MainActor (String?) -> Void) {
        guard let presenter, presenter.presentedViewController == nil else { return done(nil) }
        let alert = UIAlertController(title: frame.securityOrigin.host, message: message, preferredStyle: .alert)
        if let text { alert.addTextField { $0.text = text } }
        if let cancel { alert.addAction(UIAlertAction(title: cancel, style: .cancel) { _ in done(nil) }) }
        alert.addAction(UIAlertAction(title: ok, style: .default) { [weak alert] _ in
            done(alert?.textFields?.first?.text ?? "")
        })
        presenter.present(alert, animated: true)
    }
}

/// A tab's web view. WebKit builds the page's text menu on the web view itself rather than along
/// the responder chain, so Search for selected text is added here (§3.14, same string as
/// Android's text selection menu).
final class PageWebView: WKWebView {
    var onSearch: (() -> Void)?

    override func buildMenu(with builder: UIMenuBuilder) {
        super.buildMenu(with: builder)
        guard builder.system == .context, let onSearch else { return }
        let search = UIAction(title: L("search"), image: UIImage(systemName: "magnifyingglass")) { _ in onSearch() }
        let menu = UIMenu(identifier: UIMenu.Identifier("com.ctbrowser.search"), options: .displayInline,
                          children: [search])
        if builder.menu(for: .lookup) != nil {
            builder.insertSibling(menu, afterMenu: .lookup)
        } else {
            builder.insertChild(menu, atEndOfMenu: .root)
        }
    }
}
