import UIKit
import WebKit

/// The browser screen (DESIGN.md §5, docs/decisions/2026-12-04-minggu23-24-ios-browser.md §3):
/// one top bar like Android, the active tab's page, the new tab page, the blocked page, omnibox
/// suggestions and the shield panel. Back is the left edge swipe; Forward the right edge swipe
/// and the menu.
@MainActor
final class BrowserViewController: UIViewController, ScreenHost {
    let browser: Browser
    let topBar = TopBar()
    let newTabView = NewTabView()
    /// When the app last came to the front: the rating dialog never asks at launch (ReviewPrompt).
    private var foregroundSince = Date()
    let blockedView = BlockedPageView()
    let errorView = PageErrorView()
    private let barBackground = UIView()
    let content = UIView()
    /// The active tab's group, by the bar (docs/09 §11.1).
    let groupStrip = GroupStrip()
    private var stripHeight: NSLayoutConstraint!
    let suggestions = SuggestionsView()
    /// Settings › Address bar (§3.5): one set is active.
    private var barTop: [NSLayoutConstraint] = []
    private var barBottom: [NSLayoutConstraint] = []
    /// `topBar.top` to the safe area and `topBar.bottom` to the keyboard: where a hidden bar's room goes.
    private var barTopEdge: NSLayoutConstraint!
    private var barBottomEdge: NSLayoutConstraint!
    /// Hides the toolbar while the page scrolls (docs/decisions/2026-12-07-setelan-via.md §5.6).
    private(set) var barHider: BarHider!
    private var scrollWatch: NSKeyValueObservation?
    /// The tab and load the bar was last shown for: a new one shows it again.
    private weak var barTab: Tab?
    private var barLoading = false
    /// VoiceOver keeps the bar on screen; tests set it.
    var voiceOverRunning: () -> Bool = { UIAccessibility.isVoiceOverRunning }
    private(set) var barAtBottom = false
    /// A speech recognizer is there; without one Voice as the toolbar button falls back to New tab.
    var voiceAvailable = false {
        didSet {
            topBar.voiceAvailable = voiceAvailable
            newTabView.onVoice = voiceAvailable ? { [weak self] in Task { await self?.voiceSearch() } } : nil
            refreshShortcut()
            QuickActions.install(voice: voiceAvailable)
        }
    }
    /// The recognizer behind Search by voice (§3.7); tests put a fake here.
    var voiceSource: SpeechSource = SystemSpeech() {
        didSet { voiceAvailable = voiceSource.isAvailable }
    }
    private let edgePan = UIScreenEdgePanGestureRecognizer()
    let adblock: AdblockService
    private let autoUpdate: Bool
    private let restoreSession: Bool
    /// Clear data on exit at this start (§5.3): site data and cache; pages wait for it.
    private(set) var clearedAtStart: Task<Void, Never>?
    let showsWelcome: Bool
    /// The first-run screen is due: shown when the browser appears; links wait for it.
    private var welcomeDue = false
    private weak var shownWeb: WKWebView?
    private weak var shownTab: Tab?
    private var switchHost: (host: String, on: Bool)?
    /// The offline page on screen and the watch that loads it again (`watchNetwork`).
    private var watched: (tab: ObjectIdentifier, error: PageError, watch: OnlineWatch)?
    private var privacyCover: UIView?
    private(set) var switcherView: TabSwitcherView?
    let snack = UIView()
    private let snackLabel = UILabel()
    let snackButton = UIButton(type: .system)
    /// Keeps the snack above a bottom address bar; off while the switcher covers the bar.
    private var snackAboveBar: NSLayoutConstraint?
    private var undoStack: [TabStore.ClosedTab] = []
    private var snackToken = 0
    private var snackAction: (() -> Void)?
    private var sessionTask: Task<Void, Never>?
    private var savedSession = ""
    private var loginAnswer: CheckedContinuation<URLCredential?, Never>?
    private var permissionAnswer: CheckedContinuation<Bool?, Never>?
    private let permissions = PermissionBroker()
    /// "Block element" (docs/decisions/2026-12-07-setelan-via.md §5.1).
    private(set) lazy var picker = ElementPicker(host: self)
    /// Menu › Full-page screenshot.
    private(set) lazy var pageShot = PageShot(browser: browser)
    private(set) lazy var pageActions: PageActions = {
        let actions = PageActions(browser: browser, snack: { [weak self] text, action, run in
            self?.showSnack(text, action: action, run: run)
        }, present: { [weak self] sheet in
            guard let self else { return }
            sheet.popoverPresentationController?.sourceView = self.view
            self.present(sheet, animated: true)
        })
        actions.showReadingList = { [weak self] in self?.show(.readingList) }
        actions.myFiltersChanged = { [weak self] in
            guard let self else { return }
            Task { await self.adblock.myFiltersChanged() }
        }
        return actions
    }()

    /// Off under XCTest, and with the launch argument `-skipWelcome YES` (UI tests and simulator
    /// screenshots, whose app process is not the test's).
    static var welcomeByDefault: Bool {
        !Core.isTesting && !UserDefaults.standard.bool(forKey: "skipWelcome")
    }

    /// `welcome`: the first-run screen until `onboarding_done` (never in tests unless asked).
    init(autoUpdate: Bool = !Core.isTesting, restoreSession: Bool = !Core.isTesting, welcome: Bool = BrowserViewController.welcomeByDefault) {
        self.autoUpdate = autoUpdate
        self.restoreSession = restoreSession
        showsWelcome = welcome
        let ram = Int(ProcessInfo.processInfo.physicalMemory / 1_048_576)
        let setting = ((try? CtCore.call("settings.getSettings") as? [String: Any])?["max_live_tabs"] as? Int) ?? 0
        browser = Browser(liveLimit: TabStore.liveLimit(ramMb: ram, setting: setting), waitForRules: true)
        adblock = AdblockService(browser: browser, rules: ContentRules.forApp(), autoUpdate: autoUpdate)
        super.init(nibName: nil, bundle: nil)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) is not used") }

    /// The active tab's web view (made if the tab has none yet).
    var webView: WKWebView {
        let tab = browser.active ?? browser.newTab(incognito: false)
        return tab.web ?? browser.webViews.make(for: tab)
    }

    override var preferredStatusBarStyle: UIStatusBarStyle {
        browser.active?.incognito == true ? .lightContent : .default
    }

    // MARK: Setup

    override func viewDidLoad() {
        super.viewDidLoad()
        _ = NetworkPath.shared  // its first word comes before the first page fails
        view.backgroundColor = Theme.color(.paper)
        browser.webViews.presenter = self
        browser.webViews.pageActions = pageActions
        browser.webViews.permissions = permissions
        browser.webViews.onSearchSelection = { [weak self] in Task { await self?.searchSelection() } }
        for v in [content, newTabView, blockedView, errorView, barBackground, groupStrip, topBar, suggestions, lockView] as [UIView] {
            v.translatesAutoresizingMaskIntoConstraints = false
            view.addSubview(v)
        }
        stripHeight = groupStrip.heightAnchor.constraint(equalToConstant: 0)
        groupStrip.clipsToBounds = true
        groupStrip.isHidden = true
        groupStrip.onSelect = { [weak self] tab in self?.browser.activate(tab) }
        topBar.onSwipe = { [weak self] action in self?.barSwiped(action) }
        topBar.onQr = { [weak self] in self?.scanQr() }
        topBar.onVoice = { [weak self] in Task { await self?.voiceSearch() } }
        voiceAvailable = voiceSource.isAvailable
        groupStrip.onNewTab = { [weak self] in
            guard let self, let group = self.browser.store.group(id: self.browser.active?.groupId) else { return }
            self.newTab(in: group)
        }
        groupStrip.onOpenGroup = { [weak self] in
            guard let self, let group = self.browser.store.group(id: self.browser.active?.groupId) else { return }
            self.present(GroupSheet(host: self, group: group), animated: true)
        }
        lockView.isHidden = true
        lockView.onUnlock = { [weak self] in Task { await self?.unlockIncognito() } }
        lockView.onOtherTabs = { [weak self] in self?.showOtherTabs() }
        wireLock()
        NSLayoutConstraint.activate([
            lockView.topAnchor.constraint(equalTo: view.topAnchor),
            lockView.bottomAnchor.constraint(equalTo: view.bottomAnchor),
            lockView.leadingAnchor.constraint(equalTo: view.leadingAnchor),
            lockView.trailingAnchor.constraint(equalTo: view.trailingAnchor),
            barBackground.leadingAnchor.constraint(equalTo: view.leadingAnchor),
            barBackground.trailingAnchor.constraint(equalTo: view.trailingAnchor),
            topBar.leadingAnchor.constraint(equalTo: view.safeAreaLayoutGuide.leadingAnchor),
            topBar.trailingAnchor.constraint(equalTo: view.safeAreaLayoutGuide.trailingAnchor),
            groupStrip.leadingAnchor.constraint(equalTo: view.leadingAnchor),
            groupStrip.trailingAnchor.constraint(equalTo: view.trailingAnchor),
            stripHeight,
            content.leadingAnchor.constraint(equalTo: view.leadingAnchor),
            content.trailingAnchor.constraint(equalTo: view.trailingAnchor),
            suggestions.leadingAnchor.constraint(equalTo: view.leadingAnchor),
            suggestions.trailingAnchor.constraint(equalTo: view.trailingAnchor),
        ])
        barTopEdge = topBar.topAnchor.constraint(equalTo: view.safeAreaLayoutGuide.topAnchor)
        barBottomEdge = topBar.bottomAnchor.constraint(equalTo: view.keyboardLayoutGuide.topAnchor)
        barTop = [
            barBackground.topAnchor.constraint(equalTo: view.topAnchor),
            barBackground.bottomAnchor.constraint(equalTo: topBar.bottomAnchor),
            barTopEdge,
            groupStrip.topAnchor.constraint(equalTo: topBar.bottomAnchor),
            content.topAnchor.constraint(equalTo: groupStrip.bottomAnchor),
            content.bottomAnchor.constraint(equalTo: view.bottomAnchor),
            suggestions.topAnchor.constraint(equalTo: topBar.bottomAnchor),
            suggestions.bottomAnchor.constraint(equalTo: view.keyboardLayoutGuide.topAnchor),
        ]
        // At the bottom the bar rides on the keyboard; the strip, panel and suggestions sit on it.
        barBottom = [
            barBackground.topAnchor.constraint(equalTo: topBar.topAnchor),
            barBackground.bottomAnchor.constraint(equalTo: view.bottomAnchor),
            barBottomEdge,
            groupStrip.bottomAnchor.constraint(equalTo: topBar.topAnchor),
            content.topAnchor.constraint(equalTo: view.safeAreaLayoutGuide.topAnchor),
            content.bottomAnchor.constraint(equalTo: groupStrip.topAnchor),
            suggestions.topAnchor.constraint(equalTo: view.safeAreaLayoutGuide.topAnchor),
            suggestions.bottomAnchor.constraint(equalTo: topBar.topAnchor),
        ]
        for v in [newTabView, blockedView, errorView] {
            NSLayoutConstraint.activate([
                v.topAnchor.constraint(equalTo: content.topAnchor),
                v.bottomAnchor.constraint(equalTo: content.bottomAnchor),
                v.leadingAnchor.constraint(equalTo: content.leadingAnchor),
                v.trailingAnchor.constraint(equalTo: content.trailingAnchor),
            ])
        }
        suggestions.isHidden = true
        blockedView.isHidden = true
        errorView.isHidden = true
        barHider = BarHider(views: .init(bar: topBar, strip: groupStrip, background: barBackground, content: content,
                                         topEdge: barTopEdge, bottomEdge: barBottomEdge),
                            atBottom: { [weak self] in self?.barAtBottom ?? false },
                            height: { [weak self] in (self?.topBar.bounds.height ?? 52) + (self?.stripHeight.constant ?? 0) },
                            state: { [weak self] in self?.barState() })
        wire()
        buildSnack()
        applyBarPosition(force: true)
        edgePan.edges = .left
        edgePan.addTarget(self, action: #selector(edgePanned(_:)))
        content.addGestureRecognizer(edgePan)

        SecureDns.shared.applySettings()
        Haptics.enabled = AppSettings.all["haptics"] as? Bool ?? true
        // Clear data on exit: at a cold start, before tabs come back and before any page loads.
        if restoreSession, AppSettings.bool("clear_on_exit") {
            let types = ClearOnExit.types(AppSettings.string("clear_on_exit_types"))
            ClearOnExit.clearStored(types)
            clearedAtStart = Task { await ClearOnExit.clearSiteData(types) }
        }
        if restoreSession {
            // Settings › Reopen tabs on start; the session is still saved for when it is turned back on.
            if AppSettings.bool("restore_tabs") { browser.restoreSession() }
            Task { await Profiles.shared.sweep() }
            // A task, not a Timer: it ends with this screen.
            sessionTask = Task { [weak self] in
                while !Task.isCancelled {
                    try? await Task.sleep(for: .seconds(10))
                    guard let self else { return }
                    self.saveSession(onlyIfChanged: true)
                }
            }
        }
        if browser.store.tabs.isEmpty { browser.newTab(incognito: false) }
        if showsWelcome, !AppSettings.bool("onboarding_done") {
            welcomeDue = true
            holdsLinks = true
        }
        // Held pages load once the filter lists are in, and after the data of the last run is gone.
        if let clearing = clearedAtStart {
            Task { [weak self] in
                await clearing.value
                self?.adblock.start()
            }
        } else {
            adblock.start()
        }
        let downloads = browser.downloads
        downloads.presenter = { [weak self] in
            guard let self, self.navigationController?.view.window ?? self.view.window != nil else { return nil }
            return DownloadManager.top(of: self.navigationController ?? self)
        }
        downloads.onSnack = { [weak self] text, action, run in self?.showSnack(text, action: action, run: run) }
        downloads.onShowList = { [weak self] in self?.show(.downloads) }
        downloads.onOpenOffline = { [weak self] item in
            guard let self, let file = self.browser.downloads.file(of: item) else { return }
            self.navigationController?.popToRootViewController(animated: self.view.window != nil)
            if self.browser.openOffline(file: file, original: item.url) == nil {
                self.showSnack(L("no_app_on_this_phone_can_4", item.fileName))
            }
        }
        render()
        // Dev hook for the simulator: `simctl launch … -open <address>` (launch arguments).
        if let address = UserDefaults.standard.string(forKey: "open") { browser.open(address) }
        #if DEBUG
        // Screens for simulator screenshots: `-screen switcher|shield|settings|adblock|filters|history|clear|bookmarks|downloads|about|licences|diagnostics|reader|pageinfo`,
        // 12 s after launch (reader and pageinfo for the page from `-open`).
        if let screen = UserDefaults.standard.string(forKey: "screen") {
            DispatchQueue.main.asyncAfter(deadline: .now() + 12) { [weak self] in
                switch screen {
                case "switcher": self?.showSwitcher()
                case "shield": self?.showPageInfo()
                case "settings": self?.show(.settings)
                case "adblock": self?.show(.adblock)
                case "filters": self?.show(.filterLists)
                case "history": self?.show(.history)
                case "clear": self?.show(.clearData)
                case "bookmarks": self?.show(.bookmarks(folder: nil))
                case "downloads": self?.show(.downloads)
                case "about": self?.show(.about)
                case "licences": self?.show(.licences)
                case "diagnostics": self?.show(.diagnostics)
                case "reader": self?.showReader()
                case "pageinfo": self?.showPageInfo()
                default: break
                }
            }
        }
        #endif
        NotificationCenter.default.addObserver(forName: UIScene.willDeactivateNotification, object: nil, queue: .main) { [weak self] _ in
            MainActor.assumeIsolated { self?.coverIncognito(true) }
        }
        NotificationCenter.default.addObserver(forName: UIScene.didActivateNotification, object: nil, queue: .main) { [weak self] _ in
            MainActor.assumeIsolated { self?.coverIncognito(false) }
        }
        NotificationCenter.default.addObserver(forName: UIScene.didEnterBackgroundNotification, object: nil, queue: .main) { [weak self] _ in
            MainActor.assumeIsolated {
                guard let self else { return }
                self.pageShot.interrupt()
                self.saveSession()
                self.incognitoLock.appDidEnterBackground(hasIncognito: !self.browser.store.tabs(incognito: true).isEmpty)
                WebCache.trimIfNeeded()
            }
        }
        // iOS may have closed the Secure DNS listener while the app was suspended, and a background
        // refresh may have brought lists WebKit has not compiled.
        NotificationCenter.default.addObserver(forName: UIScene.willEnterForegroundNotification, object: nil, queue: .main) { [weak self] _ in
            MainActor.assumeIsolated {
                SecureDns.shared.restartIfNeeded()
                self?.foregroundSince = Date()
                if let adblock = self?.adblock { Task { await adblock.returnedToForeground() } }
            }
        }
        // A background refresh that ends while the app is on the screen: its lists compile now.
        NotificationCenter.default.addObserver(forName: .ctFiltersRefreshed, object: nil, queue: .main) { [weak self] _ in
            MainActor.assumeIsolated {
                guard UIApplication.shared.applicationState == .active, let adblock = self?.adblock else { return }
                Task { await adblock.returnedToForeground() }
            }
        }
        // Ad blocking on or off for the whole app: the counter reads the switch again.
        NotificationCenter.default.addObserver(forName: .ctSettingsChanged, object: nil, queue: .main) { [weak self] note in
            let key = note.userInfo?["key"] as? String
            MainActor.assumeIsolated {
                guard let self else { return }
                if key == "address_bar_bottom" { return self.applyBarPosition() }
                if key == "toolbar_shortcut" { return self.refreshShortcut() }
                if key == "home_shortcuts" {
                    self.newTabView.reload(incognito: self.browser.active?.incognito == true)
                    return
                }
                guard key == "adblock" else { return }
                self.switchHost = nil
                self.render()
            }
        }
    }

    private func wire() {
        browser.willFreeze = { Thumbnails.capture($0) }
        browser.onLogin = { [weak self] _, host, _, insecure in
            await self?.askLogin(host: host, insecure: insecure)
        }
        permissions.ask = { [weak self] site, permissions, incognito in
            await self?.askPermission(site: site, permissions: permissions, incognito: incognito)
        }
        browser.onTabsChange = { [weak self] in
            self?.render()
            self?.switcherView?.reload()
        }
        browser.onTabChange = { [weak self] tab in
            guard let self else { return }
            self.closeStaleReport(for: tab)
            guard tab === self.browser.active else { return }
            self.render()
        }
        browser.onExternal = { [weak self] tab, url, tapped in
            self?.openExternal(url, from: tab, tapped: tapped)
        }
        topBar.homeButton.addAction(UIAction { [weak self] _ in self?.goHome() }, for: .touchUpInside)
        topBar.shortcutButton.addAction(UIAction { [weak self] _ in self?.shortcutTapped() }, for: .touchUpInside)
        topBar.tabsButton.addAction(UIAction { [weak self] _ in self?.showSwitcher() }, for: .touchUpInside)
        topBar.tabsButton.menu = UIMenu(children: [UIDeferredMenuElement.uncached { [weak self] done in
            MainActor.assumeIsolated { done(self?.tabsMenu() ?? []) }
        }])
        topBar.menuButton.menu = UIMenu(children: [UIDeferredMenuElement.uncached { [weak self] done in
            MainActor.assumeIsolated { done(self?.menuElements() ?? []) }
        }])
        topBar.connectionButton.addAction(UIAction { [weak self] _ in self?.showPageInfo() }, for: .touchUpInside)
        topBar.onSubmit = { [weak self] text in self?.submit(text) }
        topBar.onEditing = { [weak self] editing in self?.editing(editing) }
        topBar.onText = { [weak self] text in
            guard let self, let tab = self.browser.active else { return }
            self.suggestions.update(text: text, page: tab.isNewTabPage ? nil : (tab.title, tab.url), incognito: tab.incognito)
        }
        suggestions.onOpen = { [weak self] text in self?.submit(text) }
        suggestions.onDismiss = { [weak self] in self?.topBar.endEditing() }
        suggestions.onCopy = { [weak self] url in
            UIPasteboard.general.url = URL(string: CtCore.cleanLink(url))
            self?.topBar.endEditing()
        }
        suggestions.onShare = { [weak self] url in
            self?.topBar.endEditing()
            self?.share(url)
        }
        suggestions.onRemoveHistory = { [weak self] url in
            guard let self else { return false }
            do {
                _ = try CtCore.call("history.deleteHistoryForUrl", ["url": url])
                return true
            } catch {
                self.showSnack(L("could_not_remove_history_x", error.localizedDescription))
                return false
            }
        }
        newTabView.onSearch = { [weak self] in self?.topBar.beginEditing(text: "") }
        newTabView.onProtection = { [weak self] in self?.show(.adblock) }
        newTabView.avatar.addAction(UIAction { [weak self] _ in self?.showProfiles() }, for: .touchUpInside)
        newTabView.onOpen = { [weak self] url in
            guard let self, let tab = self.browser.active, let target = URL(string: url) else { return }
            self.browser.load(target, in: tab)
        }
        newTabView.onAddShortcut = { [weak self] in self?.addHomeShortcut() }
        newTabView.onShortcutMenu = { [weak self] title, url in self?.homeShortcutMenu(title: title, url: url) }
        newTabView.onSiteHistoryMenu = { [weak self] url, host in self?.homeSiteHistoryMenu(url: url, host: host) }
        blockedView.onBack = { [weak self] in
            guard let self, let tab = self.browser.active else { return }
            self.browser.back(tab)
        }
        blockedView.onOpen = { [weak self] in
            guard let self, let tab = self.browser.active else { return }
            self.browser.openAnyway(tab)
        }
        errorView.onAction = { [weak self] action in
            guard let self, let tab = self.browser.active else { return }
            switch action {
            case .retry: self.browser.retry(tab)
            case .back: self.browser.back(tab)
            case .open(let url): if let target = URL(string: url) { self.browser.load(target, in: tab) }
            case .clearCookiesAndRetry: self.browser.clearCookiesAndRetry(tab)
            case .secureDns: self.turnOnSecureDns(for: tab)
            case .continueAnyway:
                if case .certificate = tab.error { self.browser.continueDespiteCertificate(tab) } else { self.browser.continueToHttp(tab) }
            }
        }
    }

    // MARK: Drawing

    private func addHomeShortcut() {
        let sheet = Sheet()
        sheet.heading(L("add"))
        let name = sheet.field("", placeholder: L("name"))
        name.autocapitalizationType = .words
        let address = sheet.field("https://", placeholder: L("address"), url: true)
        sheet.focus = name
        sheet.actions(L("add")) { [weak self] in
            guard let self else { return }
            let title = name.text?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
            guard !title.isEmpty, title.count <= 64 else { return self.showSnack(L("invalid_shortcut_name")) }
            guard let url = Self.normalizedHomeShortcutURL(address.text ?? "") else { return self.showSnack(L("invalid_website_address")) }
            var shortcuts = AppSettings.all["home_shortcuts"] as? [[String: Any]] ?? []
            guard shortcuts.count < 32 else { return self.showSnack(L("too_many_shortcuts")) }
            guard !shortcuts.contains(where: { $0["url"] as? String == url }) else { return self.showSnack(L("shortcut_already_added")) }
            shortcuts.append(["title": title, "url": url])
            if !AppSettings.set("home_shortcuts", shortcuts) { self.showSnack(L("could_not_save_settings")) }
        }
        present(sheet, animated: true)
    }

    private func confirmRemoveHomeShortcut(title: String, url: String) {
        confirmSheet(on: self, title: L("delete"), message: L("remove_shortcut_question", title), action: L("delete")) {
            var shortcuts = AppSettings.all["home_shortcuts"] as? [[String: Any]] ?? []
            shortcuts.removeAll { $0["url"] as? String == url }
            if !AppSettings.set("home_shortcuts", shortcuts) { self.showSnack(L("could_not_save_settings")) }
        }
    }

    private func confirmRemoveSiteHistory(host: String) {
        confirmSheet(on: self, title: L("remove_from_history"), message: L("delete_site_history_question", host), action: L("delete")) { [weak self] in
            guard let self else { return }
            do {
                _ = try CtCore.call("history.deleteHistoryForHost", ["host": host])
                self.newTabView.reload(incognito: self.browser.active?.incognito ?? false)
            } catch {
                self.showSnack(L("could_not_remove_history_x", error.localizedDescription))
            }
        }
    }

    private func homeShortcutMenu(title: String, url: String) -> UIMenu {
        UIMenu(children: [
            UIAction(title: L("open_in_new_tab"), image: UIImage(systemName: "plus.square")) { [weak self] _ in
                self?.openInNewTab(url, incognito: false)
            },
            UIAction(title: L("open_in_incognito_tab"), image: UIImage(systemName: "theatermasks")) { [weak self] _ in
                self?.openInNewTab(url, incognito: true)
            },
            UIAction(title: L("remove_from_list"), image: UIImage(systemName: "trash"), attributes: .destructive) { [weak self] _ in
                self?.confirmRemoveHomeShortcut(title: title, url: url)
            },
        ])
    }

    private func homeSiteHistoryMenu(url: String, host: String) -> UIMenu {
        UIMenu(children: [
            UIAction(title: L("open_in_new_tab"), image: UIImage(systemName: "plus.square")) { [weak self] _ in
                self?.openInNewTab(url, incognito: false)
            },
            UIAction(title: L("open_in_incognito_tab"), image: UIImage(systemName: "theatermasks")) { [weak self] _ in
                self?.openInNewTab(url, incognito: true)
            },
            UIAction(title: L("remove_from_history"), image: UIImage(systemName: "trash"), attributes: .destructive) { [weak self] _ in
                self?.confirmRemoveSiteHistory(host: host)
            },
        ])
    }

    private static func normalizedHomeShortcutURL(_ raw: String) -> String? {
        let value = raw.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !value.isEmpty else { return nil }
        let candidate = value.contains("://") ? value : "https://\(value)"
        guard let components = URLComponents(string: candidate),
              ["http", "https"].contains(components.scheme?.lowercased() ?? ""),
              let host = components.host, !host.isEmpty else { return nil }
        return components.url?.absoluteString
    }

    private func render() {
        guard let tab = browser.active else { return }
        let incognito = tab.incognito
        if topBar.isIncognito != incognito || shownTab == nil {
            topBar.apply(incognito: incognito)
            barBackground.backgroundColor = Theme.color(.paper, incognito: incognito)
            view.backgroundColor = Theme.color(.paper, incognito: incognito)
            setNeedsStatusBarAppearanceUpdate()
        }
        topBar.setTabCount(browser.store.tabs(incognito: incognito).count)
        refreshShortcut()
        let group = browser.store.group(id: tab.groupId)
        groupStrip.show(group: group, tabs: group.map { browser.store.tabs(inGroup: $0) } ?? [], active: tab)
        stripHeight.constant = group == nil ? 0 : 44
        applyLock()
        let tabChanged = shownTab !== tab
        shownTab = tab
        pageShot.pageChanged()

        if tab.web !== shownWeb {
            shownWeb?.removeFromSuperview()
            if let web = tab.web {
                web.translatesAutoresizingMaskIntoConstraints = false
                content.insertSubview(web, at: 0)
                NSLayoutConstraint.activate([
                    web.topAnchor.constraint(equalTo: content.topAnchor),
                    web.bottomAnchor.constraint(equalTo: content.bottomAnchor),
                    web.leadingAnchor.constraint(equalTo: content.leadingAnchor),
                    web.trailingAnchor.constraint(equalTo: content.trailingAnchor),
                ])
                if web.scrollView.refreshControl == nil {
                    let refresh = UIRefreshControl()
                    refresh.addAction(UIAction { [weak web] _ in web?.reload() }, for: .valueChanged)
                    web.scrollView.refreshControl = refresh
                }
            }
            shownWeb = tab.web
            scrollWatch = tab.web.map { web in
                web.scrollView.observe(\.contentOffset, options: [.old, .new]) { [weak self] scroll, change in
                    MainActor.assumeIsolated {
                        // The finger and its fling move the bar; a script or a restored position does not.
                        guard let old = change.oldValue, let new = change.newValue, scroll.isDragging || scroll.isDecelerating
                        else { return }
                        self?.pageScrolled(by: new.y - old.y)
                    }
                }
            }
        }
        if let web = tab.web, !web.isLoading, web.scrollView.refreshControl?.isRefreshing == true {
            web.scrollView.refreshControl?.endRefreshing()
        }

        let ntp = tab.isNewTabPage && tab.blockedPage == nil
        if ntp, newTabView.isHidden || tabChanged {
            newTabView.reload(incognito: incognito)
            if !incognito { ReviewPrompt.askIfDue(in: view.window?.windowScene, foreground: Date().timeIntervalSince(foregroundSince)) }
        }
        newTabView.isHidden = !ntp
        blockedView.isHidden = tab.blockedPage == nil
        if let page = tab.blockedPage {
            blockedView.show(host: URL(string: page)?.host() ?? page, incognito: incognito)
        }
        let error = tab.blockedPage == nil ? tab.error : nil
        errorView.isHidden = error == nil
        if let error {
            errorView.show(error, offerSecureDns: offersSecureDns(error), offline: tab.errorOffline, incognito: incognito)
        }
        watchNetwork(tab, offline: error.map { _ in tab.errorOffline } ?? false)
        topBar.setCapsuleVisible(!ntp)
        if !topBar.isEditing {
            topBar.showAddress(tab.blockedPage ?? (ntp ? "" : tab.url), incognito: incognito,
                               certificateBypassed: tab.certificateBypassed, offline: tab.offlineCopy && !ntp)
        }
        topBar.setBlocked(tab.blocked, on: blockingOn(tab))
        topBar.setProgress(ntp ? 1 : tab.progress)
        edgePan.isEnabled = !(tab.web?.canGoBack ?? false) || ntp || tab.blockedPage != nil
        // The bar shows for another tab, a page that starts, and whatever pins it (§5.6).
        let loading = tab.web?.isLoading ?? false
        if tabChanged || barTab !== tab || (loading && !barLoading) || barState().map(BarVisibility.pinned) == true {
            barHider?.show()
        }
        barTab = tab
        barLoading = loading
    }

    // MARK: Toolbar while scrolling (docs/decisions/2026-12-07-setelan-via.md §5.6)

    /// The page in view scrolled by `dy` points, down positive.
    func pageScrolled(by dy: CGFloat) {
        barHider?.scrolled(dy)
    }

    /// What keeps the toolbar on screen now; nil without a page.
    func barState() -> BarVisibility.State? {
        guard let tab = browser.active, let web = tab.web else { return nil }
        let scroll = web.scrollView
        return BarVisibility.State(
            atTop: scroll.contentOffset.y + scroll.adjustedContentInset.top <= 0,
            error: tab.error != nil || tab.blockedPage != nil,
            editing: topBar.isEditing || web.findInteraction?.isFindNavigatorVisible == true,
            keyboard: view.keyboardLayoutGuide.layoutFrame.height > view.safeAreaInsets.bottom + 1,
            shortPage: scroll.contentSize.height <= scroll.bounds.height + topBar.bounds.height,
            voiceOver: voiceOverRunning(),
            enabled: AppSettings.bool("hide_toolbar_on_scroll"),
            newTab: tab.isNewTabPage
        )
    }

    /// A secure page that failed the way a DNS block fails, while Secure DNS is off (ADR-20, ADR-22).
    private func offersSecureDns(_ error: PageError) -> Bool {
        guard case .network(let url, let code, _, let domain) = error, url.hasPrefix("https://"),
              AppSettings.string("secure_dns") == "off" else { return false }
        return TabWebViews.dnsBlockLike(NSError(domain: domain, code: code))
    }

    /// The offline page loads again by itself once the network is back
    /// (docs/decisions/2026-12-05-halaman-status.md §2); one watch, for the page on screen.
    private func watchNetwork(_ tab: Tab, offline: Bool) {
        let error = offline ? tab.error : nil
        if let error, let watched, watched.tab == ObjectIdentifier(tab), watched.error == error { return }
        watched?.watch.stop()
        watched = nil
        guard let error else { return }
        let watch = OnlineWatch.network { [weak self, weak tab] in
            guard let self, let tab, self.browser.active === tab, tab.error == error else { return }
            self.browser.retry(tab)
        }
        watched = (ObjectIdentifier(tab), error, watch)
    }

    /// "Turn on Secure DNS" on the error page: Cloudflare, then the page again once WebKit uses it.
    private func turnOnSecureDns(for tab: Tab) {
        AppSettings.set("secure_dns", "cloudflare")
        SecureDns.shared.whenReady { [weak self] in self?.browser.retry(tab) }
    }

    /// The site switch of the tab's page, read once per host.
    private func blockingOn(_ tab: Tab) -> Bool {
        guard let url = URL(string: tab.url), let host = url.host() else { return true }
        if let known = switchHost, known.host == host { return known.on }
        let on = browser.webViews.blockingOn(for: url)
        switchHost = (host, on)
        return on
    }

    // MARK: Actions

    /// Text from the omnibox or a suggestion: an address or a search in the active tab.
    /// The QR scanner (§3.8), where the device has one.
    func scanQr() {
        guard QrScanner.isAvailable else { return }
        topBar.endEditing()
        present(QrScanner.make { [weak self] text in self?.handleScan(text) }, animated: true)
    }

    /// A QR code's text (§3.8): an address opens, other text is searched. Script and local
    /// schemes are searched as words, never run.
    func handleScan(_ text: String) {
        let t = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !t.isEmpty else { return }
        let scheme = URL(string: t)?.scheme?.lowercased()
        if let scheme, ExternalApps.scanSchemes.contains(scheme), let url = URL(string: t) {
            topBar.endEditing()
            return openExternal(url, from: nil, tapped: true)
        }
        guard let scheme, ["javascript", "data", "file", "vbscript", "blob"].contains(scheme) else { return submit(t) }
        topBar.endEditing()
        guard let tab = browser.active ?? browser.store.active,
              let address = try? CtCore.call("omnibox.searchUrl", ["text": t]) as? String, let url = URL(string: address) else { return }
        browser.load(url, in: tab)
    }

    // MARK: Incognito lock (§3.9)

    /// Locks incognito tabs after the app was away; tests put a fake screen lock behind it.
    var incognitoLock = IncognitoLock(authenticator: SystemAuthenticator()) {
        didSet { wireLock() }
    }

    /// Over the whole screen while the tab in view is incognito and locked.
    let lockView = IncognitoLockView(otherTabs: true)

    var canLockIncognito: Bool { incognitoLock.authenticator.canAuthenticate }

    private func wireLock() {
        incognitoLock.onChange = { [weak self] in self?.applyLock() }
        if isViewLoaded { applyLock() }
    }

    private func applyLock() {
        let covered = incognitoLock.locked && browser.active?.incognito == true
        switcherView?.locked = incognitoLock.locked
        guard lockView.isHidden == covered else { return }
        lockView.isHidden = !covered
        for v in [content, newTabView, blockedView, errorView, topBar, groupStrip] as [UIView] {
            v.accessibilityElementsHidden = covered
        }
        guard covered else { return }
        topBar.endEditing()
        browser.active?.web?.findInteraction?.dismissFindNavigator()
        view.bringSubviewToFront(lockView)
        if switcherView?.isHidden == false, let switcher = switcherView { view.bringSubviewToFront(switcher) }
        view.bringSubviewToFront(snack)
    }

    /// The system's prompt; once open, links that waited for it run.
    func unlockIncognito() async {
        guard await incognitoLock.unlock() else { return }
        render()
        runHeldLinks()
    }

    /// See other tabs on the lock: the newest normal tab, or a new one.
    private func showOtherTabs() {
        if let normal = browser.store.tabs(incognito: false).last { browser.activate(normal) } else { browser.newTab(incognito: false) }
        render()
    }

    // MARK: Hardware keyboard (§3.12)

    /// The browser takes keys while no field or page has them.
    override var canBecomeFirstResponder: Bool { true }

    override func viewDidDisappear(_ animated: Bool) {
        super.viewDidDisappear(animated)
        pageShot.interrupt()
    }

    override func viewDidAppear(_ animated: Bool) {
        super.viewDidAppear(animated)
        if !topBar.isEditing { becomeFirstResponder() }
        showWelcomeIfDue()
    }

    /// First run (§3.14): over the browser, without animation, so the app opens on it.
    private func showWelcomeIfDue() {
        guard welcomeDue, presentedViewController == nil else { return }
        welcomeDue = false
        let welcome = WelcomeScreen(adblock: adblock) { [weak self] in
            guard let self else { return }
            self.holdsLinks = false
            self.dismiss(animated: true) { [weak self] in self?.offerDefaultBrowser() }
        }
        present(welcome, animated: false)
    }

    /// After the first run: iOS has no dialog for the default browser, so this one opens
    /// CTBrowser's page in Settings, where Default Browser App is chosen (owner, 19 December
    /// 2026). Not when CTBrowser already is the default.
    private func offerDefaultBrowser() {
        guard !DefaultBrowser.isDefault, presentedViewController == nil else { return }
        let sheet = Sheet()
        sheet.ask("globe", L("make_ctbrowser_your_default"), L("links_from_other_apps_open_here"))
        sheet.actions(L("open_settings"), cancel: L("not_now"), stacked: true) { [weak self] in self?.openDefaultBrowserSettings() }
        present(sheet, animated: true)
    }

    /// CTBrowser's page in iOS Settings (§3.10).
    func openDefaultBrowserSettings() {
        guard let url = URL(string: UIApplication.openSettingsURLString) else { return }
        Task { _ = await ExternalApps.open(url) }
    }

    override var keyCommands: [UIKeyCommand]? { keys }

    /// ⌘ held lists each action once: ⌘⇧] and ⌘⇧[ work but stay off the list, next to ⌃Tab.
    private lazy var keys: [UIKeyCommand] = [
        key("t", .command, "new_tab", #selector(keyNewTab)),
        key("n", [.command, .shift], "new_incognito_tab", #selector(keyNewIncognitoTab)),
        key("w", .command, "close_tab", #selector(keyCloseTab)),
        key("t", [.command, .shift], "reopen_closed_tab", #selector(keyReopenTab)),
        key("l", .command, "open_location", #selector(keyOpenLocation)),
        key("\t", .control, "next_tab", #selector(keyNextTab)),
        key("\t", [.control, .shift], "previous_tab", #selector(keyPreviousTab)),
        key("]", [.command, .shift], "next_tab", #selector(keyNextTab), hidden: true),
        key("[", [.command, .shift], "previous_tab", #selector(keyPreviousTab), hidden: true),
        key("f", .command, "find_in_page", #selector(keyFind)),
        key("r", .command, "reload", #selector(keyReload)),
        key("[", .command, "back", #selector(keyBack)),
        key("]", .command, "forward", #selector(keyForward)),
        key(UIKeyCommand.inputEscape, [], nil, #selector(keyEscape)),
    ]

    private func key(_ input: String, _ flags: UIKeyModifierFlags, _ title: String?, _ action: Selector,
                     hidden: Bool = false) -> UIKeyCommand {
        let text = title.map { L($0) }
        let command = UIKeyCommand(title: text ?? "", image: nil, action: action, input: input, modifierFlags: flags,
                                   propertyList: nil, alternates: [], discoverabilityTitle: text,
                                   attributes: hidden || text == nil ? .hidden : [], state: .off)
        command.wantsPriorityOverSystemBehavior = true
        return command
    }

    /// The page and its bar come forward before a key acts.
    private func keyReady() {
        if switcherView?.isHidden == false { hideSwitcher() }
    }

    @objc private func keyNewTab() {
        keyReady()
        newTab(incognito: browser.active?.incognito ?? false)
    }

    @objc private func keyNewIncognitoTab() {
        keyReady()
        newTab(incognito: true)
    }

    @objc private func keyCloseTab() {
        guard let tab = browser.active else { return }
        keyReady()
        topBar.endEditing()
        closeFromSwitcher(tab)
    }

    @objc private func keyReopenTab() {
        keyReady()
        reopenClosedTab()
    }

    @objc private func keyOpenLocation() {
        keyReady()
        topBar.beginEditing()
    }

    @objc private func keyNextTab() { cycleTab(1) }

    @objc private func keyPreviousTab() { cycleTab(-1) }

    /// The next or previous tab of the kind in view, round the end like ⌃Tab elsewhere.
    private func cycleTab(_ step: Int) {
        guard let tab = browser.active else { return }
        keyReady()
        let list = browser.store.tabs(incognito: tab.incognito)
        guard list.count > 1, let at = list.firstIndex(where: { $0 === tab }) else { return }
        topBar.endEditing()
        Thumbnails.capture(tab)
        browser.activate(list[(at + step + list.count) % list.count])
        render()
    }

    @objc private func keyFind() {
        keyReady()
        topBar.endEditing()
        findInPage()
    }

    @objc private func keyReload() {
        guard let tab = browser.active else { return }
        keyReady()
        browser.reload(tab)
    }

    @objc private func keyBack() {
        guard let tab = browser.active else { return }
        keyReady()
        browser.back(tab)
    }

    @objc private func keyForward() {
        guard let tab = browser.active else { return }
        keyReady()
        browser.forward(tab)
    }

    /// Esc: stop typing, else close the switcher, else close find in page.
    @objc private func keyEscape() {
        if topBar.isEditing {
            topBar.endEditing()
        } else if switcherView?.isHidden == false {
            hideSwitcher()
        } else if let find = browser.active?.web?.findInteraction, find.isFindNavigatorVisible {
            find.dismissFindNavigator()
        }
        becomeFirstResponder()
    }

    // MARK: Links in and out (§3.10)

    /// While true (welcome screen, incognito lock) incoming links wait in `heldLinks`; they run in
    /// order once it turns false.
    var holdsLinks = false {
        didSet {
            guard !holdsLinks, oldValue else { return }
            runHeldLinks()
        }
    }

    private func runHeldLinks() {
        let links = heldLinks
        heldLinks = []
        links.forEach(handle)
    }

    private(set) var heldLinks: [AppLink] = []

    /// A link from another app, a quick action or the widget: the browser comes to the front
    /// (screens, the switcher and sheets close) and does what the link asks. A question waiting
    /// for an answer (sign in, permission, download) stays; the link runs under it.
    func handle(_ link: AppLink) {
        guard !holdsLinks else { return heldLinks.append(link) }
        loadViewIfNeeded()
        // A new incognito tab waits for Unlock; the lock comes forward over an incognito tab.
        if link == .incognito, incognitoLock.locked {
            heldLinks.append(link)
            if browser.active?.incognito != true, let secret = browser.store.tabs(incognito: true).last {
                if switcherView?.isHidden == false { hideSwitcher() }
                browser.activate(secret)
            }
            return
        }
        navigationController?.popToViewController(self, animated: false)
        if switcherView?.isHidden == false { hideSwitcher() }
        let root = navigationController ?? self
        var sheets: [UIViewController] = []
        var next = root.presentedViewController
        while let sheet = next {
            sheets.append(sheet)
            next = sheet.presentedViewController
        }
        guard !sheets.isEmpty else { return run(link) }
        guard !sheets.contains(where: \.isQuestion) else {
            return run(link == .voice || link == .qr ? .search : link)
        }
        root.dismiss(animated: false) { [weak self] in self?.run(link) }
    }

    private func run(_ link: AppLink) {
        switch link {
        case .open(let url):
            topBar.endEditing()
            browser.newTab(url: url.absoluteString, incognito: false)
        case .newTab:
            newTab(incognito: false)
        case .incognito:
            newTab(incognito: true)
        case .search:
            if let tab = browser.active, !tab.incognito, tab.isNewTabPage {
                topBar.beginEditing(text: "")
            } else {
                newTab(incognito: false)
            }
        case .voice:
            // The widget always shows the mic; without one the keyboard stands in (§3.11).
            if voiceAvailable { Task { await voiceSearch() } } else { run(.search) }
        case .qr:
            if QrScanner.isAvailable { scanQr() } else { run(.search) }
        }
    }

    /// A link for another app (09 §11.5): a tap opens it; a page's own jump asks first, and only
    /// in the tab in view. When no app takes it, a snack says so.
    func openExternal(_ url: URL, from tab: Tab?, tapped: Bool) {
        guard tapped else {
            guard tab == nil || tab === browser.active else { return }
            return showSnack(L("this_page_wants_to_open_an_app"), action: L("open")) { [weak self] in
                self?.openExternal(url, from: nil, tapped: true)
            }
        }
        Task { [weak self] in
            if !(await ExternalApps.open(url)) { self?.showSnack(L("no_app_can_open_this_link")) }
        }
    }

    /// Search by voice (§3.7): permission first, then the listening sheet; the words go where
    /// typed words go. Refused permission hides the mic and says where to allow it.
    func voiceSearch() async {
        guard voiceAvailable else { return showSnack(L("voice_search_is_not_available")) }
        topBar.endEditing()
        let source = voiceSource
        let allowed = await source.authorize()
        voiceAvailable = source.isAvailable
        guard allowed else { return showSnack(L("allow_voice_search_ios")) }
        let sheet = VoiceSheet(voice: VoiceSearch(source: source), incognito: browser.active?.incognito ?? false)
        sheet.onText = { [weak self] in self?.submit($0) }
        sheet.onFail = { [weak self] in self?.showSnack(L("voice_search_is_not_available")) }
        present(sheet, animated: true)
    }

    func submit(_ text: String) {
        topBar.endEditing()
        if viewSource(text) { return }
        guard let tab = browser.active else { return browser.open(text) }
        browser.open(text, in: tab)
    }

    func open(_ text: String) {
        if viewSource(text) { return }
        browser.open(text)
    }

    /// `view-source:` before an address opens the viewer for it; the tab stays on its page (§5.4).
    private func viewSource(_ text: String) -> Bool {
        let typed = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard typed.lowercased().hasPrefix("view-source:") else { return false }
        let rest = String(typed.dropFirst("view-source:".count)).trimmingCharacters(in: .whitespaces)
        if let url = Browser.classify(rest), url.scheme == "http" || url.scheme == "https" { openViewSource(url.absoluteString) }
        return true
    }

    /// The source of `url` as the site sends it, fetched with the active tab's cookies (§5.4).
    func openViewSource(_ url: String) {
        guard let target = URL(string: url), let nav = navigationController else { return }
        topBar.endEditing()
        nav.pushViewController(ViewSourceScreen(url: target, tab: browser.active), animated: view.window != nil)
    }

    /// ⌂: the homepage from Settings, or the new tab page.
    func goHome() {
        guard let tab = browser.active else { return }
        let home = AppSettings.string("homepage")
        if !home.isEmpty, let url = URL(string: home) {
            browser.load(url, in: tab)
        } else if !tab.url.isEmpty {
            tab.showsNewTabPage = true
            render()
        }
    }

    // MARK: Screens

    /// Pushes a data screen over the browser (docs/decisions/2026-12-05-minggu25-26-ios-layar-data.md §2).
    func show(_ screen: Screen) {
        topBar.endEditing()
        picker.stop()
        guard let nav = navigationController, let next = makeScreen(screen) else { return }
        nav.pushViewController(next, animated: view.window != nil)
    }

    private func makeScreen(_ screen: Screen) -> UIViewController? {
        switch screen {
        case .settings: SettingsScreen(host: self)
        case .settingsGroup(let group): SettingsScreen(host: self, group: group)
        case .profiles: ProfilesScreen(host: self)
        case .adblock: AdblockScreen(host: self)
        case .filterLists: FilterListsScreen(host: self)
        case .myFilters: MyFiltersScreen(host: self)
        case .myScripts: MyScriptsScreen(host: self)
        case .siteSettings: SiteSettingsScreen(host: self)
        case .site(let site): SiteDetailScreen(host: self, site: site)
        case .bookmarks(let folder): BookmarksScreen(host: self, folder: folder)
        case .readingList: ReadingListScreen(host: self)
        case .history: HistoryScreen(host: self)
        case .recentTabs: RecentTabsScreen(host: self)
        case .clearData: ClearDataScreen(host: self)
        case .downloads: DownloadsScreen(host: self)
        case .about: AboutScreen(host: self)
        case .licences: LicencesScreen(host: self)
        case .licence(let group, let index): LicenceScreen(host: self, group: group, index: index)
        case .listAuthors: ListCreditsScreen(host: self)
        case .diagnostics: DiagnosticsScreen(host: self)
        case .siteReport: DiagnosticsScreen(host: self, page: browser.active.flatMap(reportedPage))
        case .reader(let article, let url, let incognito):
            ReaderScreen(article: article, url: url, incognito: incognito,
                         store: incognito ? browser.webViews.incognitoStore : nil,
                         held: URL(string: url).flatMap(browser.webViews.heldImages)) { [weak self] target in
                guard let self, let tab = self.browser.active else { return }
                self.browser.load(target, in: tab)
            }
        case .privacyReport(let cookies):
            browser.active.flatMap { tab in
                Self.hasReport(tab) ? PrivacyReportScreen(host: self, tab: tab, cookies: cookies) : nil
            }
        }
    }

    /// A web page: the report has nothing to say about the new tab page or an error page.
    private static func hasReport(_ tab: Tab) -> Bool {
        !tab.isNewTabPage && tab.error == nil && (tab.web?.url?.scheme ?? URL(string: tab.url)?.scheme).map { $0 == "http" || $0 == "https" } == true
    }

    /// The report describes the page it opened on: once the tab is on another page it closes,
    /// with whatever was pushed over it (Android `PrivacyReportScreen`).
    private func closeStaleReport(for tab: Tab) {
        guard let nav = navigationController,
              let at = nav.viewControllers.firstIndex(where: { ($0 as? PrivacyReportScreen)?.isStale(for: tab) == true }),
              at > 0 else { return }
        nav.setViewControllers(Array(nav.viewControllers[..<at]), animated: view.window != nil)
    }

    /// A page from a data screen: back to the browser, in the active tab.
    func openPage(_ url: String) {
        navigationController?.popToRootViewController(animated: view.window != nil)
        guard let target = URL(string: url) else { return }
        let tab = browser.active.flatMap { $0.incognito ? nil : $0 } ?? browser.newTab(incognito: false)
        browser.load(target, in: tab)
    }

    /// Long press or "Open in new tab" on a data screen: the tab opens behind, the screen stays.
    func openInNewTab(_ url: String, incognito: Bool) {
        browser.newTab(url: url, incognito: incognito, activate: false)
    }

    /// The left edge swipe where WebKit has no page to go back to.
    func edgeSwipeBack() {
        guard let tab = browser.active else { return }
        browser.back(tab)
    }

    @objc private func edgePanned(_ pan: UIScreenEdgePanGestureRecognizer) {
        if pan.state == .ended, pan.translation(in: view).x > 60 {
            Haptics.play(.threshold)
            edgeSwipeBack()
        }
    }

    private func editing(_ on: Bool) {
        if on { barHider?.show() }
        suggestions.isHidden = !on
        if !on { render() }
    }

    private func share(_ url: String, from source: UIView? = nil) {
        guard let target = URL(string: CtCore.cleanLink(url)) else { return }
        let sheet = UIActivityViewController(activityItems: [target], applicationActivities: nil)
        sheet.popoverPresentationController?.sourceView = source ?? topBar.menuButton
        present(sheet, animated: true)
    }

    // MARK: Toolbar button (§3.5)

    /// Settings › Toolbar button, with Voice falling back to New tab without a recognizer.
    private var shortcutKind: String {
        let kind = AppSettings.string("toolbar_shortcut")
        return kind.isEmpty || (kind == "voice" && !voiceAvailable) ? "new_tab" : kind
    }

    /// A web page in the active tab: something to share or bookmark.
    private var activePage: Tab? {
        guard let tab = browser.active, !tab.isNewTabPage, tab.blockedPage == nil, tab.url.lowercased().hasPrefix("http") else { return nil }
        return tab
    }

    private func refreshShortcut() {
        let kind = shortcutKind
        let page = activePage
        let saved = kind == "bookmark" && page.map { (try? CtCore.call("bookmarks.isBookmarked", ["url": $0.url]) as? Bool) == true } == true
        topBar.setShortcut(kind, bookmarked: saved, enabled: kind == "new_tab" || kind == "voice" || page != nil)
    }

    private func shortcutTapped() {
        guard let tab = browser.active else { return }
        switch shortcutKind {
        case "share": if let page = activePage { share(page.url, from: topBar.shortcutButton) }
        case "bookmark": if activePage != nil { bookmarkStar() }
        case "voice": Task { await voiceSearch() }
        default: newTab(incognito: tab.incognito)
        }
    }

    // MARK: Menus

    /// The ⋯ menu (DESIGN.md §5): an icon row ending in Settings, then tab actions, then the page's own switch.
    func menuElements() -> [UIMenuElement] {
        guard let tab = browser.active else { return [] }
        let web = tab.web
        let page = !tab.isNewTabPage && tab.blockedPage == nil && web?.url != nil
        let back = UIAction(title: L("back"), image: UIImage(systemName: "arrow.backward"),
                            attributes: tab.isNewTabPage && tab.parentId == nil && !(web?.canGoBack ?? false) ? .disabled : []) { [weak self] _ in
            self?.browser.back(tab)
        }
        let canForward = (web?.canGoForward ?? false) || (tab.showsNewTabPage && web?.url != nil)
        let forward = UIAction(title: L("forward"), image: UIImage(systemName: "arrow.forward"),
                               attributes: canForward ? [] : .disabled) { [weak self] _ in self?.browser.forward(tab) }
        let loading = web?.isLoading ?? false
        let reload = UIAction(title: loading ? L("stop_loading") : L("reload"),
                              image: UIImage(systemName: loading ? "xmark" : "arrow.clockwise"),
                              attributes: page || loading ? [] : .disabled) { [weak self] _ in
            if loading { web?.stopLoading() } else { self?.browser.reload(tab) }
        }
        let share = UIAction(title: L("share"), image: UIImage(systemName: "square.and.arrow.up"),
                             attributes: page ? [] : .disabled) { [weak self] _ in self?.share(tab.url) }
        let saved = page && (try? CtCore.call("bookmarks.isBookmarked", ["url": tab.url]) as? Bool) == true
        let star = UIAction(title: L(saved ? "edit_bookmark" : "bookmark_this_page"), image: UIImage(systemName: saved ? "star.fill" : "star"),
                            attributes: page ? [] : .disabled) { [weak self] _ in self?.bookmarkStar() }
        // Settings beside Share, in reach without scrolling (owner, 28 December 2026, after a review).
        let settings = UIAction(title: L("settings"), image: UIImage(systemName: "gearshape")) { [weak self] _ in self?.show(.settings) }
        let row = UIMenu(title: "", options: [.displayInline, .displayAsPalette], children: [back, forward, reload, star, share, settings])
        let tabs = UIMenu(title: "", options: .displayInline, children: [
            UIAction(title: L("new_tab"), image: UIImage(systemName: "plus.square")) { [weak self] _ in self?.newTab(incognito: false) },
            UIAction(title: L("new_incognito_tab"), image: UIImage(systemName: "theatermasks")) { [weak self] _ in self?.newTab(incognito: true) },
            UIAction(title: L("bookmarks"), image: UIImage(systemName: "book")) { [weak self] _ in self?.show(.bookmarks(folder: nil)) },
            UIAction(title: L("history"), image: UIImage(systemName: "clock.arrow.circlepath")) { [weak self] _ in self?.show(.history) },
            UIAction(title: L("recent_tabs"), image: UIImage(systemName: "arrow.uturn.backward.square"),
                     attributes: browser.store.recent.isEmpty ? .disabled : []) { [weak self] _ in self?.show(.recentTabs) },
            UIAction(title: L("downloads"), image: UIImage(systemName: "arrow.down.circle")) { [weak self] _ in self?.show(.downloads) },
        ])
        let desktop = UIAction(title: L("desktop_site"), image: UIImage(systemName: "desktopcomputer"),
                               state: tab.desktop ? .on : .off) { [weak self] _ in
            self?.browser.setDesktop(!tab.desktop, for: tab)
        }
        var pageItems: [UIMenuElement] = []
        // Only while the data saver holds this page back (docs/superpowers/specs/2026-12-31-show-everything-design.md).
        if page, tab.url.hasPrefix("http"), browser.webViews.savesData(on: URL(string: tab.url)) {
            pageItems.append(UIAction(title: L("show_everything_on_this_site"), image: UIImage(systemName: "photo")) { [weak self] _ in
                self?.showEverything(tab.url)
            })
        }
        pageItems += [
            UIAction(title: L("find_in_page"), image: UIImage(systemName: "doc.text.magnifyingglass"),
                     attributes: page ? [] : .disabled) { [weak self] _ in self?.findInPage() },
            UIAction(title: L("view_page_source"), image: UIImage(systemName: "chevron.left.forwardslash.chevron.right"),
                     attributes: page && tab.url.hasPrefix("http") ? [] : .disabled) { [weak self] _ in
                self?.openViewSource(web?.url?.absoluteString ?? tab.url)
            },
        ]
        // Incognito pages stay out of saved lists (docs/07 §3).
        if !tab.incognito {
            pageItems.append(UIAction(title: L("add_to_reading_list"), image: UIImage(systemName: "eyeglasses"),
                                      attributes: page && tab.url.hasPrefix("http") ? [] : .disabled) { [weak self] _ in
                self?.addToReadingList()
            })
        }
        pageItems.append(UIAction(title: L("simplified_view"), image: UIImage(systemName: "doc.plaintext"),
                                  attributes: page ? [] : .disabled) { [weak self] _ in self?.showReader() })
        pageItems.append(UIAction(title: L("download_page"), image: UIImage(systemName: "arrow.down.doc"),
                                  attributes: page && tab.url.hasPrefix("http") && !tab.offlineCopy ? [] : .disabled) { [weak self] _ in
            guard let self else { return }
            Task { await self.browser.downloads.savePage(tab) }
        })
        // A picture of an incognito page would stay on the phone after its tabs are gone.
        pageItems.append(UIAction(title: L("full_page_screenshot"), image: UIImage(systemName: "camera.viewfinder"),
                                  attributes: page && !loading && tab.error == nil && !tab.incognito ? [] : .disabled) { [weak self] _ in
            self?.saveShot(tab)
        })
        pageItems.append(UIAction(title: L("print"), image: UIImage(systemName: "printer"),
                                  attributes: page ? [] : .disabled) { [weak self] _ in self?.printPage() })
        pageItems.append(desktop)
        let screens = UIMenu(title: "", options: .displayInline, children: [
            UIAction(title: L("block_element"), image: UIImage(systemName: "xmark.shield"),
                     attributes: page && tab.url.hasPrefix("http") ? [] : .disabled) { [weak self] _ in self?.picker.start(tab) },
            UIAction(title: L("ad_blocking"), image: UIImage(systemName: "shield")) { [weak self] _ in self?.show(.adblock) },
            // Also for a page that does not load (docs/superpowers/specs/2026-12-31-site-report-and-week-design.md).
            UIAction(title: L("report_a_broken_site"), image: UIImage(systemName: "ladybug"),
                     attributes: reportedPage(tab) != nil ? [] : .disabled) { [weak self] _ in self?.show(.siteReport) },
        ])
        return [row, tabs, UIMenu(title: "", options: .displayInline, children: pageItems), screens]
    }

    /// What Report a broken site says about the page of `tab`; nil on the new tab page.
    private func reportedPage(_ tab: Tab) -> Diagnostics.Page? {
        guard !tab.isNewTabPage, tab.url.hasPrefix("http"), let url = URL(string: tab.url) else { return nil }
        return Diagnostics.Page(url: tab.url, blocked: tab.blocked, adblock: browser.webViews.blockingOn(for: url),
                                dataSaver: browser.webViews.savesData(on: url))
    }

    /// Lets the site of `url` through the data saver for good, its images and videos; its pages load again.
    private func showEverything(_ url: String) {
        guard let site = try? CtCore.call("sites.getSiteSettings", ["url_or_host": url]) as? [String: Any],
              let host = site["host"] as? String else { return }
        let choose = { [weak self] (state: String) in
            // The core answers with nothing, which `try?` cannot tell from a failure.
            do {
                _ = try CtCore.call("sites.setSitePermission", ["url_or_host": url, "permission": "Images", "state": state])
            } catch { return false }
            self?.browser.siteSettingsChanged(host)
            return true
        }
        guard choose("Allow") else { return }
        showSnack(L("x_shows_everything_now", host), action: L("undo")) {
            _ = choose(site["images"] as? String ?? "Default")
        }
    }

    /// Menu › Full-page screenshot: the whole page as one picture in Downloads, named as the page is now.
    func saveShot(_ tab: Tab) {
        guard !pageShot.running, let web = tab.web, let url = web.url else { return }
        let downloads = browser.downloads
        let name = downloads.pageName(web, url, "jpg")
        showSnack(L("taking_full_page_screenshot"), action: L("cancel"), for: PageShot.longest) { [weak self] in self?.pageShot.cancel() }
        pageShot.start(tab, done: { picture in
            Task { await downloads.saveShot(picture, of: url, as: name) }
        }, failed: { [weak self] in
            self?.showSnack(L("x_could_not_be_saved", name))
        })
    }

    /// The menu star (docs/09 §2.5): saves the page at once with Edit, or edits the saved bookmark.
    func bookmarkStar() {
        guard let tab = browser.active, !tab.isNewTabPage, !tab.url.isEmpty else { return }
        if let saved = BookmarkNode(try? CtCore.call("bookmarks.findBookmark", ["url": tab.url])) {
            return editBookmark(saved)
        }
        guard let node = BookmarkNode(try? CtCore.call("bookmarks.addBookmark", [
            "parent_id": NSNull(), "url": tab.url, "title": tab.title.isEmpty ? tab.url : tab.title,
        ])) else { return showSnack(L("could_not_save_the_bookmark")) }
        refreshShortcut()
        showSnack(L("bookmarked"), action: L("edit")) { [weak self] in self?.editBookmark(node) }
    }

    private func editBookmark(_ node: BookmarkNode) {
        Bookmarks.edit(node, from: self, onDelete: { [weak self] in
            if Bookmarks.delete(node) { self?.showSnack(L("bookmark_removed")) }
            self?.refreshShortcut()
        }, onSave: { [weak self] in self?.refreshShortcut() })
    }

    /// "Add to reading list" (docs/09 §11.4). A page already bookmarked stays where it is.
    func addToReadingList() {
        guard let tab = browser.active, !tab.incognito, tab.url.hasPrefix("http") else { return }
        if (try? CtCore.call("bookmarks.isBookmarked", ["url": tab.url]) as? Bool) == true {
            return showSnack(L("already_bookmarked"))
        }
        guard BookmarkNode(try? CtCore.call("bookmarks.addToReadingList", ["url": tab.url, "title": tab.title.isEmpty ? tab.url : tab.title])) != nil
        else { return showSnack(L("could_not_add_to_reading_list")) }
        showSnack(L("added_to_reading_list"), action: L("view")) { [weak self] in self?.show(.readingList) }
    }

    /// The screen a page's question goes over, once a sheet on its way out is gone; nil when
    /// another one stays.
    private func freeFront() async -> UIViewController? {
        for _ in 0..<20 {
            let top = front
            if DownloadManager.isFree(top) { return top }
            guard top.isBeingDismissed || top.presentedViewController?.isBeingDismissed == true else { return nil }
            try? await Task.sleep(for: .milliseconds(100))
        }
        return nil
    }

    // MARK: HTTP login (§3.8)

    /// "Sign in": user name and password, for this session only.
    private func askLogin(host: String, insecure: Bool) async -> URLCredential? {
        guard let top = await freeFront(), loginAnswer == nil else { return nil }
        let sheet = Sheet(incognito: browser.active?.incognito ?? false)
        sheet.heading(L("sign_in"))
        sheet.message(L("x_asks_you_to_sign_in", host))
        if insecure { sheet.message(L("sign_in_not_private"), .alert) }
        let user = sheet.field("", placeholder: L("user_name")) { [weak sheet] in sheet?.fields.last?.becomeFirstResponder() }
        user.textContentType = .username
        user.autocapitalizationType = .none
        user.autocorrectionType = .no
        user.returnKeyType = .next
        let sign = { [weak sheet, weak self] in
            guard let sheet else { return }
            let credential = URLCredential(user: sheet.fields.first?.text ?? "", password: sheet.fields.last?.text ?? "", persistence: .forSession)
            sheet.close { self?.resolveLogin(credential) }
        }
        let password = sheet.field("", placeholder: L("password"), onReturn: sign)
        password.textContentType = .password
        password.isSecureTextEntry = true
        sheet.focus = user
        sheet.onClose = { [weak self] in self?.resolveLogin(nil) }
        sheet.actions(L("sign_in"), closes: false, onCancel: { [weak self] in self?.resolveLogin(nil) }, onAction: sign)
        top.present(sheet, animated: view.window != nil)
        return await withCheckedContinuation { loginAnswer = $0 }
    }

    private func resolveLogin(_ credential: URLCredential?) {
        let waiting = loginAnswer
        loginAnswer = nil
        waiting?.resume(returning: credential)
    }

    // MARK: Search for selected text (§3.14)

    /// Android `SELECTION_JS`: what the page has selected, also inside a text field.
    private static let selectionScript = """
        (function(){var e=document.activeElement;
        if(e&&(e.tagName==='TEXTAREA'||e.tagName==='INPUT')){try{var a=e.selectionStart,b=e.selectionEnd;if(typeof a==='number'&&b>a)return e.value.substring(a,b);}catch(x){}}
        return String(window.getSelection()||'');})()
        """

    /// The text menu's Search: the selection, searched with the engine from Settings, in a new
    /// tab beside this one (Android `searchSelection`). Nothing selected: nothing happens.
    func searchSelection() async {
        guard let tab = browser.active, let web = tab.web,
              let text = (try? await web.evaluateJavaScript(Self.selectionScript, in: nil, contentWorld: .defaultClient)) as? String
        else { return }
        let words = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !words.isEmpty, let url = try? CtCore.call("omnibox.searchUrl", ["text": words]) as? String,
              browser.store.tabs.contains(where: { $0 === tab }) else { return }
        topBar.endEditing()
        web.findInteraction?.dismissFindNavigator()
        browser.newTab(url: url, incognito: tab.incognito, parent: tab)
    }

    // MARK: Camera and microphone (§3.9)

    /// "cam.test wants to use your camera": Block or Allow; nil when another sheet is up.
    func askPermission(site: String, permissions: [String], incognito: Bool) async -> Bool? {
        guard let top = await freeFront(), permissionAnswer == nil else { return nil }
        let sheet = Sheet(incognito: incognito)
        sheet.ask(permissions.contains("Camera") ? "video.fill" : "mic.fill", L("x_wants_to_use_y", site, PermissionBroker.label(permissions)),
                  L(incognito ? "incognito_answer_not_saved" : "you_can_change_this_in_site_settings"))
        sheet.onClose = { [weak self] in self?.resolvePermission(nil) }
        sheet.actions(L("allow"), cancel: L("block"), onCancel: { [weak self] in self?.resolvePermission(false) }) { [weak self] in
            self?.resolvePermission(true)
        }
        top.present(sheet, animated: view.window != nil)
        return await withCheckedContinuation { permissionAnswer = $0 }
    }

    private func resolvePermission(_ allow: Bool?) {
        let waiting = permissionAnswer
        permissionAnswer = nil
        waiting?.resume(returning: allow)
    }

    /// The site sheet for `tab`: the privacy report on web pages, the simplified view on articles.
    func pageInfoScreen(for tab: Tab) -> PageInfoScreen {
        PageInfoScreen(host: self, tab: tab, report: Self.hasReport(tab),
                       onReader: tab.readerable && tab.error == nil && tab.blockedPage == nil ? { [weak self] in self?.showReader() } : nil)
    }

    /// Page info (§3.7): a sheet from the omnibox's site button, half height first.
    func showPageInfo() {
        guard let tab = browser.active, !tab.isNewTabPage, tab.url.hasPrefix("http"), !tab.offlineCopy else { return }
        topBar.endEditing()
        let sheet = UINavigationController(rootViewController: pageInfoScreen(for: tab))
        sheet.sheetPresentationController?.detents = [.medium(), .large()]
        sheet.sheetPresentationController?.prefersGrabberVisible = true
        sheet.sheetPresentationController?.preferredCornerRadius = 30
        (navigationController ?? self).present(sheet, animated: view.window != nil)
    }

    /// Simplified view (§3.5): Readability's article on a screen of its own, or a snack.
    func showReader() {
        guard let tab = browser.active, let web = tab.web, web.url != nil, !tab.isNewTabPage, tab.error == nil else {
            return showSnack(L("this_page_can_t_be_simplified"))
        }
        let url = tab.url
        Task { [weak self] in
            let article = await Reader.parse(web)
            guard let self else { return }
            guard let article else { return self.showSnack(L("this_page_can_t_be_simplified")) }
            self.show(.reader(article, url: url, incognito: tab.incognito))
        }
    }

    /// Menu › Find in page: the system's find bar, with its count, previous, next and Done (§3.3).
    func findInPage() {
        barHider?.show()
        browser.active?.web?.findInteraction?.presentFindNavigator(showingReplace: false)
    }

    /// The print sheet for `tab`'s page (§3.4); it also saves a PDF (Share › Save to Files).
    func printController(for tab: Tab) -> UIPrintInteractionController? {
        guard let web = tab.web, let url = web.url else { return nil }
        let info = UIPrintInfo(dictionary: nil)
        info.outputType = .general
        let name = tab.title.isEmpty ? (url.host() ?? "CTBrowser") : tab.title
        info.jobName = String(name.prefix(80))
        let controller = UIPrintInteractionController.shared
        controller.printInfo = info
        controller.printFormatter = web.viewPrintFormatter()
        return controller
    }

    func printPage() {
        guard let tab = browser.active, let controller = printController(for: tab) else {
            return showSnack(L("this_page_could_not_be_printed"))
        }
        controller.present(animated: true) { [weak self] _, _, error in
            guard error != nil else { return }
            MainActor.assumeIsolated { self?.showSnack(L("this_page_could_not_be_printed")) }
        }
    }

    /// Long press on the tab button.
    /// Long press on the tab button (docs/09 §11.1).
    func tabsMenu() -> [UIMenuElement] {
        var items: [UIMenuElement] = [
            UIAction(title: L("new_tab"), image: UIImage(systemName: "plus.square")) { [weak self] _ in self?.newTab(incognito: false) },
            UIAction(title: L("new_incognito_tab"), image: UIImage(systemName: "theatermasks")) { [weak self] _ in self?.newTab(incognito: true) },
            UIAction(title: L("reopen_closed_tab"), image: UIImage(systemName: "arrow.uturn.backward"),
                     attributes: browser.store.recent.isEmpty ? .disabled : []) { [weak self] _ in self?.reopenClosedTab() },
        ]
        if let tab = browser.active {
            items.append(UIAction(title: L("close_tab"), image: UIImage(systemName: "xmark"), attributes: .destructive) { [weak self] _ in
                self?.browser.close(tab)
            })
        }
        return items
    }

    /// The tab closed last, with its back list (Reopen closed tab, ⌘⇧T).
    func reopenClosedTab() {
        guard let closed = browser.store.recent.first else { return }
        topBar.endEditing()
        browser.reopen(closed)
    }

    /// A new tab page with the field ready to type (DESIGN.md §5).
    func newTab(incognito: Bool) {
        browser.newTab(incognito: incognito)
        topBar.beginEditing(text: "")
    }

    // MARK: Shield panel

    // MARK: Tab switcher

    /// A swipe on the bar (§3.4): the next or previous tab of the same kind, in list order, or
    /// the switcher. The page slides in from the side it came from (200 ms); past the first or
    /// last tab only the bar gives a small bounce.
    func barSwiped(_ action: BarSwipe.Action) {
        guard let tab = browser.active else { return }
        if action == .switcher { return showSwitcher() }
        let list = browser.store.tabs(incognito: tab.incognito)
        guard let at = list.firstIndex(where: { $0 === tab }) else { return }
        let to = at + (action == .next ? 1 : -1)
        guard list.indices.contains(to) else { return bounceBar(action) }
        Thumbnails.capture(tab)
        browser.activate(list[to])
        render()
        guard animates else { return }
        let pages: [UIView] = [content, newTabView, blockedView, errorView]
        let shift = content.bounds.width * (action == .next ? 0.3 : -0.3)
        for page in pages {
            page.transform = CGAffineTransform(translationX: shift, y: 0)
            page.alpha = 0.6
        }
        UIView.animate(withDuration: 0.2, delay: 0, options: .curveEaseOut) {
            for page in pages {
                page.transform = .identity
                page.alpha = 1
            }
        }
    }

    /// No tab that way: the bar nudges toward the swipe and settles back (250 ms).
    private func bounceBar(_ action: BarSwipe.Action) {
        guard animates else { return }
        topBar.transform = CGAffineTransform(translationX: action == .next ? -16 : 16, y: 0)
        UIView.animate(withDuration: 0.25, delay: 0, options: .curveEaseOut) {
            self.topBar.transform = .identity
        }
    }

    /// The page shrinks into its card (240 ms, DESIGN.md §6).
    func showSwitcher() {
        topBar.endEditing()
        guard let tab = browser.active else { return }
        Thumbnails.capture(tab)
        let switcher = switcherView ?? makeSwitcher()
        for t in browser.store.tabs { Thumbnails.load(t) }
        switcher.showIncognito = tab.incognito
        switcher.query = ""
        switcher.isHidden = false
        view.bringSubviewToFront(switcher)
        view.bringSubviewToFront(snack)
        guard animates, let card = switcher.cardFrame(of: tab) else { return }
        zoom(image: tab.thumbnail, from: content.frame, to: card, over: switcher, appearing: true) {}
    }

    private var animates: Bool {
        view.window != nil && !UIAccessibility.isReduceMotionEnabled
    }

    private func makeSwitcher() -> TabSwitcherView {
        let switcher = TabSwitcherView(store: browser.store)
        switcher.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(switcher)
        NSLayoutConstraint.activate([
            switcher.topAnchor.constraint(equalTo: view.topAnchor),
            switcher.bottomAnchor.constraint(equalTo: view.bottomAnchor),
            switcher.leadingAnchor.constraint(equalTo: view.leadingAnchor),
            switcher.trailingAnchor.constraint(equalTo: view.trailingAnchor),
        ])
        switcher.onSelect = { [weak self] tab in self?.leaveSwitcher(to: tab) }
        switcher.onClose = { [weak self] tab in self?.closeFromSwitcher(tab) }
        switcher.onDismiss = { [weak self] in
            guard let self, let tab = self.browser.active else { return }
            self.leaveSwitcher(to: tab)
        }
        switcher.onNewTab = { [weak self] incognito in
            self?.hideSwitcher()
            self?.newTab(incognito: incognito)
        }
        switcher.onCloseAll = { [weak self] incognito in self?.confirmCloseAll(incognito: incognito) }
        switcher.onRecentTabs = { [weak self] in
            self?.hideSwitcher()
            self?.show(.recentTabs)
        }
        switcher.onGroup = { [weak self] group in
            guard let self else { return }
            self.present(GroupSheet(host: self, group: group), animated: true)
        }
        switcher.onNewTabGroup = { [weak self] in self?.newTabGroup() }
        switcher.onCloseTabs = { [weak self] tabs in self?.closeTabs(tabs) }
        switcher.onBookmarkTabs = { [weak self] tabs in self?.bookmarkTabs(tabs) }
        switcher.locked = incognitoLock.locked
        switcher.onUnlock = { [weak self] in
            Task {
                await self?.unlockIncognito()
                self?.switcherView?.reload()
            }
        }
        switcherView = switcher
        return switcher
    }

    /// The card grows into the page.
    private func leaveSwitcher(to tab: Tab) {
        let card = switcherView?.cardFrame(of: tab)
        browser.activate(tab)
        render()
        guard animates, let switcher = switcherView, let card else { return hideSwitcher() }
        zoom(image: tab.thumbnail, from: card, to: content.frame, over: switcher, appearing: false) { [weak self] in
            self?.hideSwitcher()
        }
    }

    private func hideSwitcher() {
        // The switcher's Undo goes with it: over the page it would cover the bar.
        if switcherView?.isHidden == false, !snack.isHidden {
            hideSnack()
            undoStack = []
        }
        switcherView?.isHidden = true
        switcherView?.alpha = 1
        switcherView?.endEditing(true)
    }

    private func zoom(image: UIImage?, from: CGRect, to: CGRect, over switcher: UIView, appearing: Bool, done: @escaping () -> Void) {
        let picture = UIImageView(image: image)
        picture.backgroundColor = Theme.color(.paper, incognito: browser.active?.incognito ?? false)
        picture.contentMode = .scaleAspectFill
        picture.clipsToBounds = true
        picture.layer.cornerRadius = appearing ? 0 : 20
        picture.frame = from
        view.addSubview(picture)
        switcher.alpha = appearing ? 0 : 1
        UIView.animate(withDuration: 0.24, delay: 0, options: .curveEaseOut) {
            picture.frame = to
            picture.layer.cornerRadius = appearing ? 20 : 0
            switcher.alpha = appearing ? 1 : 0
        } completion: { _ in
            picture.removeFromSuperview()
            done()
        }
    }

    // MARK: Tab groups

    /// New tab group (docs/09 §11.1): a new tab in a group of its own, then its name and colour.
    func newTabGroup() {
        hideSwitcher()
        let tab = browser.newTab(incognito: false)
        let group = browser.store.newGroup(for: tab)
        render()
        present(NameGroupSheet(host: self, group: group), animated: true)
    }

    /// New tab in group: the new tab page in `group`, address bar ready.
    func newTab(in group: TabGroup) {
        hideSwitcher()
        let incognito = browser.store.tabs(inGroup: group).first?.incognito ?? false
        browser.newTab(incognito: incognito, group: group)
        render()
        topBar.beginEditing(text: "")
    }

    /// A tab picked in a group's sheet.
    func openFromGroup(_ tab: Tab) {
        if switcherView?.isHidden == false { return leaveSwitcher(to: tab) }
        browser.activate(tab)
        render()
    }

    /// Close group: its tabs go to Recent tabs, with one Undo.
    func closeGroup(_ group: TabGroup) {
        closeTabs(browser.store.tabs(inGroup: group))
    }

    /// Select tabs › Close: one Undo for all of them.
    func closeTabs(_ tabs: [Tab]) {
        guard !tabs.isEmpty else { return }
        undoStack = browser.closeTabs(tabs)
        switcherView?.reload()
        render()
        showSnack(LP("tabs_closed", tabs.count), action: L("undo")) { [weak self] in self?.undoClose() }
    }

    /// Select tabs › Bookmark: into the top folder; pages already saved are skipped.
    func bookmarkTabs(_ tabs: [Tab]) {
        var added = 0, failed = false
        var seen = Set<String>()
        for tab in tabs where tab.url.lowercased().hasPrefix("http") && seen.insert(tab.url).inserted {
            if (try? CtCore.call("bookmarks.isBookmarked", ["url": tab.url]) as? Bool) == true { continue }
            if BookmarkNode(try? CtCore.call("bookmarks.addBookmark", [
                "parent_id": NSNull(), "url": tab.url, "title": tab.title.isEmpty ? tab.url : tab.title,
            ])) != nil { added += 1 } else { failed = true }
        }
        showSnack(added > 0 ? LP("tabs_bookmarked", added) : failed ? L("could_not_save_the_bookmark") : L("already_bookmarked"))
    }

    /// Close with Undo (snack bar, docs/09 §2.4).
    func closeFromSwitcher(_ tab: Tab) {
        undoStack = [browser.close(tab)]
        switcherView?.reload()
        showSnack(L("tab_closed"), action: L("undo")) { [weak self] in self?.undoClose() }
    }

    private func confirmCloseAll(incognito: Bool) {
        let count = browser.store.tabs(incognito: incognito).count
        confirmSheet(on: self, title: LP(incognito ? "close_incognito_tabs_question" : "close_tabs_question", count), message: nil,
                     action: L("close_all"), symbol: "xmark", incognito: incognito) { [weak self] in
            guard let self else { return }
            self.undoStack = self.browser.closeAll(incognito: incognito)
            self.switcherView?.reload()
            if !incognito { self.hideSwitcher() } else {
                self.showSnack(L("tab_closed"), action: L("undo")) { [weak self] in self?.undoClose() }
            }
        }
    }

    var undoVisible: Bool { !snack.isHidden }

    func undoClose() {
        for closed in undoStack.reversed() { browser.undo(closed) }
        undoStack = []
        hideSnack()
        switcherView?.reload()
        render()
    }

    /// A capsule as wide as its words, centred above the keyboard, the bottom bar, or the
    /// switcher's New tab button, whose place it takes (Android `Snack`, docs/10 §4).
    private func buildSnack() {
        snack.backgroundColor = Theme.color(.ink)
        snack.layer.cornerRadius = 24
        snack.layer.cornerCurve = .continuous
        snack.layer.shadowColor = UIColor.black.cgColor
        snack.layer.shadowOpacity = 0.16
        snack.layer.shadowRadius = 8
        snack.layer.shadowOffset = CGSize(width: 0, height: 2)
        snack.isHidden = true
        snackLabel.font = Theme.font(.body)
        snackLabel.textColor = Theme.color(.paper)
        snackLabel.numberOfLines = 2
        snackLabel.lineBreakMode = .byTruncatingTail
        // Its words' width, up to the capsule's limit; past it the message wraps.
        snackLabel.setContentCompressionResistancePriority(.defaultHigh, for: .horizontal)
        var config = UIButton.Configuration.plain()
        config.contentInsets = NSDirectionalEdgeInsets(top: 0, leading: 12, bottom: 0, trailing: 12)
        config.baseForegroundColor = Theme.inverse(.accent)
        config.titleTextAttributesTransformer = UIConfigurationTextAttributesTransformer { a in
            var a = a
            a.font = Theme.font(.label)
            return a
        }
        config.title = L("undo")
        snackButton.configuration = config
        snackButton.setContentHuggingPriority(.required, for: .horizontal)
        snackButton.setContentCompressionResistancePriority(.required, for: .horizontal)
        snackButton.addAction(UIAction { [weak self] _ in
            let action = self?.snackAction
            self?.hideSnack()
            action?()
        }, for: .touchUpInside)
        let row = UIStackView(arrangedSubviews: [snackLabel, snackButton])
        row.axis = .horizontal
        row.alignment = .center
        row.spacing = 8
        row.isLayoutMarginsRelativeArrangement = true
        row.translatesAutoresizingMaskIntoConstraints = false
        snack.addSubview(row)
        snack.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(snack)
        NSLayoutConstraint.activate([
            row.leadingAnchor.constraint(equalTo: snack.leadingAnchor),
            row.trailingAnchor.constraint(equalTo: snack.trailingAnchor),
            row.topAnchor.constraint(equalTo: snack.topAnchor),
            row.bottomAnchor.constraint(equalTo: snack.bottomAnchor),
            snackLabel.topAnchor.constraint(greaterThanOrEqualTo: snack.topAnchor, constant: 12),
            snackLabel.bottomAnchor.constraint(lessThanOrEqualTo: snack.bottomAnchor, constant: -12),
            snackButton.heightAnchor.constraint(equalToConstant: 48),
            snack.heightAnchor.constraint(greaterThanOrEqualToConstant: 48),
            snack.centerXAnchor.constraint(equalTo: view.centerXAnchor),
            snack.leadingAnchor.constraint(greaterThanOrEqualTo: view.safeAreaLayoutGuide.leadingAnchor, constant: 16),
            snack.widthAnchor.constraint(lessThanOrEqualToConstant: 480),
            snack.bottomAnchor.constraint(lessThanOrEqualTo: view.keyboardLayoutGuide.topAnchor, constant: -16),
        ])
        // As low as the switcher's New tab button (16 above the safe area) when nothing is in the way.
        let resting = snack.bottomAnchor.constraint(equalTo: view.keyboardLayoutGuide.topAnchor, constant: -16)
        resting.priority = .defaultHigh
        resting.isActive = true
        snackAboveBar = snack.bottomAnchor.constraint(lessThanOrEqualTo: topBar.topAnchor, constant: -12)
    }

    /// Settings › Address bar (§3.5): top, or bottom within thumb reach; no restart.
    private func applyBarPosition(force: Bool = false) {
        let bottom = AppSettings.bool("address_bar_bottom")
        guard force || bottom != barAtBottom else { return }
        barAtBottom = bottom
        NSLayoutConstraint.deactivate(bottom ? barTop : barBottom)
        NSLayoutConstraint.activate(bottom ? barBottom : barTop)
        topBar.setAtBottom(bottom)
        barHider?.reset()
        view.setNeedsLayout()
    }

    /// The snack's text while it shows.
    var snackText: String? { snack.isHidden ? nil : snackLabel.text }

    /// A message over the page, with a button when `action` is given (Undo, Edit, View).
    func showSnack(_ text: String, action: String? = nil, run: (() -> Void)? = nil) {
        showSnack(text, action: action, for: 4, run: run)
    }

    private func showSnack(_ text: String, action: String?, for seconds: TimeInterval, run: (() -> Void)?) {
        let switcher = switcherView.flatMap { $0.isHidden ? nil : $0 }
        snackLabel.text = text
        snackButton.configuration?.title = action
        snackButton.isHidden = action == nil
        (snack.subviews.first as? UIStackView)?.directionalLayoutMargins =
            NSDirectionalEdgeInsets(top: 0, leading: 20, bottom: 0, trailing: action == nil ? 20 : 4)
        snackAction = run
        fitSnackLabel()
        snackAboveBar?.isActive = barAtBottom && switcher == nil
        let appearing = snack.isHidden
        snack.isHidden = false
        view.bringSubviewToFront(snack)
        if let button = switcher?.newTabButton {
            button.isEnabled = false
            UIView.animate(withDuration: animates ? 0.15 : 0) { button.alpha = 0 }
        }
        if appearing, animates {
            snack.alpha = 0
            snack.transform = CGAffineTransform(translationX: 0, y: 8)
            UIView.animate(withDuration: 0.15, delay: 0, options: .curveEaseOut) {
                self.snack.alpha = 1
                self.snack.transform = .identity
            }
        } else {
            snack.alpha = 1
            snack.transform = .identity
        }
        snackToken += 1
        let token = snackToken
        DispatchQueue.main.asyncAfter(deadline: .now() + seconds) { [weak self] in
            guard let self, self.snackToken == token else { return }
            self.hideSnack()
            self.undoStack = []
        }
    }

    /// A label of two lines wraps at the width it is given, not at a width of its own guess: the
    /// capsule's limit less its margins and button.
    private func fitSnackLabel() {
        let capsule = min(480, view.bounds.width - view.safeAreaInsets.left - view.safeAreaInsets.right - 32)
        let button = snackButton.isHidden ? 0 : snackButton.intrinsicContentSize.width + 8
        let width = max(0, capsule - 20 - (snackButton.isHidden ? 20 : 4) - button)
        guard snackLabel.preferredMaxLayoutWidth != width else { return }
        snackLabel.preferredMaxLayoutWidth = width
    }

    override func viewDidLayoutSubviews() {
        super.viewDidLayoutSubviews()
        if !snack.isHidden { fitSnackLabel() }
    }

    /// The snack goes; a New tab button it covered comes back.
    private func hideSnack() {
        snackToken += 1
        snack.isHidden = true
        if let button = switcherView?.newTabButton, !button.isEnabled {
            button.isEnabled = true
            UIView.animate(withDuration: animates ? 0.15 : 0) { button.alpha = 1 }
        }
    }

    // MARK: Profiles (docs/superpowers/specs/2026-12-19-profiles-design.md)

    /// The screen a sheet goes over: this one, or what is pushed or shown on top of it.
    var front: UIViewController { DownloadManager.top(of: navigationController ?? self) ?? self }

    /// The avatar's sheet.
    func showProfiles() {
        topBar.endEditing()
        front.present(ProfileSheet(host: self), animated: true)
    }

    /// Name and colour of `profile`, or of a new one (nil).
    func edit(_ profile: Profile?, onChanged: @escaping () -> Void = {}) {
        front.present(ProfileEditor(host: self, profile: profile, onChanged: onChanged), animated: true)
    }

    /// A message where the person is: on the data screen on top, else over the page.
    func say(_ text: String) {
        if let list = navigationController?.topViewController as? ListScreen { list.showSnack(text) } else { showSnack(text) }
    }

    /// Tabs with a page of the open profile; another's count is in its row.
    var pageCount: Int { browser.store.tabs(incognito: false).filter { !$0.url.isEmpty }.count }

    var hasIncognitoTabs: Bool { !browser.store.tabs(incognito: true).isEmpty }

    /// The whole browser in profile `id`, its tabs as they were left; `then` runs there. Incognito
    /// tabs belong to no profile and close, so with one open the person is asked first.
    func switchProfile(_ id: String, then: @escaping () -> Void = {}) {
        if id == Profiles.shared.active.id { return then() }
        guard hasIncognitoTabs else { return enterProfile(id, then) }
        confirmSheet(on: front, title: L("switch_profile"), message: L("switching_closes_incognito"), action: L("switch_profile"),
                     symbol: "eye.slash", danger: false) { [weak self] in self?.enterProfile(id, then) }
    }

    private func enterProfile(_ id: String, _ then: () -> Void) {
        topBar.endEditing()
        picker.stop()
        browser.active?.web?.findInteraction?.dismissFindNavigator()
        hideSwitcher()
        hideSnack()
        undoStack = []
        navigationController?.popToRootViewController(animated: false)
        if let tab = browser.active, !tab.incognito { Thumbnails.capture(tab) }
        let session = browser.leaveProfile()
        incognitoLock.clear()
        heldLinks.removeAll { $0 == .incognito }
        do {
            try Profiles.shared.activate(id, saving: session)
        } catch {
            browser.stayInProfile()
            render()
            return showSnack(L("could_not_change_profile"))
        }
        switchHost = nil
        savedSession = ""
        browser.enterProfile(reopen: !Profiles.shared.firstOpen(id) || AppSettings.bool("restore_tabs"))
        render()
        newTabView.reload(incognito: false)
        then()
    }

    // MARK: Session (docs/09 §2.6)

    /// Stores the normal tabs when the app goes to the background, and every 10 s if they changed.
    func saveSession(onlyIfChanged: Bool = false) {
        let snapshot = browser.store.snapshot()
        let text = (try? JSONSerialization.data(withJSONObject: snapshot, options: .sortedKeys)).map { String(decoding: $0, as: UTF8.self) } ?? ""
        if onlyIfChanged, text == savedSession { return }
        if let tab = browser.active, !tab.incognito { Thumbnails.capture(tab) }
        if browser.saveSession() { savedSession = text }
        Thumbnails.prune(keeping: Set(browser.store.tabs.map(\.id)))
    }

    // MARK: Incognito in the app switcher

    private func coverIncognito(_ on: Bool) {
        if on, browser.active?.incognito == true, privacyCover == nil, let window = view.window {
            let cover = UIView(frame: window.bounds)
            cover.backgroundColor = Theme.color(.paper, incognito: true)
            let mask = UIImageView(image: UIImage(systemName: "theatermasks", withConfiguration: UIImage.SymbolConfiguration(pointSize: 44)))
            mask.tintColor = Theme.color(.inkMuted, incognito: true)
            mask.center = CGPoint(x: cover.bounds.midX, y: cover.bounds.midY)
            cover.addSubview(mask)
            window.addSubview(cover)
            privacyCover = cover
        } else if !on {
            privacyCover?.removeFromSuperview()
            privacyCover = nil
        }
    }
}
