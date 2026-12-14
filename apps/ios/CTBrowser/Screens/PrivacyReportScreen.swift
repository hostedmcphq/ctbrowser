import UIKit
import WebKit

/// The privacy report of the page in a tab (docs/decisions/2026-12-05-laporan-privasi.md §5.3,
/// Android `PrivacyReportScreen`): what it blocked, which other sites it contacted, its cookies one
/// by one and its storage item by item. The requests are an estimate on iOS (`Shield`). A snapshot
/// of when it opened; the browser closes it when the tab moves to another page.
@MainActor
final class PrivacyReportScreen: ListScreen {
    enum StorageKind: String, CaseIterable {
        case local, session, databases = "idb", caches, workers = "sw"

        var title: String {
            switch self {
            case .local: L("local_storage")
            case .session: L("session_storage")
            case .databases: L("databases")
            case .caches: L("cache_storage")
            case .workers: L("service_workers")
            }
        }

        var icon: String {
            switch self {
            case .local: "folder"
            case .session: "clock"
            case .databases: "cylinder.split.1x2"
            case .caches: "memorychip"
            case .workers: "gearshape.2"
            }
        }
    }

    struct StorageItem {
        let key: String
        let size: Int?
        let value: String?
    }

    private struct SiteRow {
        let site: String
        let count: Int
        let trackers: Int
    }

    private weak var host: ScreenHost?
    let pageTab: Tab
    private let url: URL?
    private let page: String
    private let toCookies: Bool
    private var blocked: [SiteRow] = []
    private var others: [SiteRow] = []
    private var overflow = 0
    private var own: [HTTPCookie] = []
    private var theirs: [(site: String, cookies: [HTTPCookie])] = []
    private var thirdPartyAllowed = false
    private var storage: [StorageKind: [StorageItem]] = [:]
    /// The first read finished (tests).
    private(set) var loaded = false

    var blockedSites: [String] { blocked.map(\.site) }
    var otherSites: [String] { others.map(\.site) }
    var cookieNames: [String] { own.map(\.name) }
    func cookieValue(_ name: String) -> String? { own.first { $0.name == name }?.value }

    init(host: ScreenHost, tab: Tab, cookies: Bool) {
        self.host = host
        self.pageTab = tab
        page = tab.web?.url?.absoluteString ?? tab.url
        url = URL(string: page)
        toCookies = cookies
        super.init(title: L("privacy_report"))
    }

    /// The tab moved to another page: this report no longer describes it.
    func isStale(for changed: Tab) -> Bool {
        changed === pageTab && Self.withoutFragment(pageTab.web?.url?.absoluteString ?? pageTab.url) != Self.withoutFragment(page)
    }

    private static func withoutFragment(_ s: String) -> String { s.components(separatedBy: "#")[0] }

    override func viewDidLoad() {
        super.viewDidLoad()
        Task { [weak self] in await self?.refresh(first: true) }
    }

    override func viewWillAppear(_ animated: Bool) {
        super.viewWillAppear(animated)
        // Back from a storage list or Site settings: both may have changed what is shown.
        if loaded { Task { [weak self] in await self?.refresh(first: false) } }
    }

    private func refresh(first: Bool) async {
        readRequests()
        await readCookies()
        storage = await readStorage()
        loaded = true
        reload()
        if first, toCookies, let at = rows.firstIndex(where: { if case .section(let t) = $0 { t == L("cookies") } else { false } }) {
            list?.layoutIfNeeded()
            list?.scrollToItem(at: IndexPath(item: at, section: 0), at: .top, animated: false)
        }
    }

    // MARK: Reading

    private func readRequests() {
        let answer = (try? CtCore.call("adblock.tabRequests", ["tab_id": Int(pageTab.runtimeId), "page_url": page]) as? [String: Any]) ?? [:]
        let sites = answer["sites"] as? [[String: Any]] ?? []
        blocked = sites.compactMap { s in
            guard let site = s["site"] as? String, let n = s["blocked"] as? Int, n > 0 else { return nil }
            return SiteRow(site: site, count: n, trackers: s["tracker_like"] as? Int ?? 0)
        }
        others = sites.compactMap { s in
            guard let site = s["site"] as? String, s["third_party"] as? Bool == true, let n = s["allowed"] as? Int, n > 0 else { return nil }
            return SiteRow(site: site, count: n, trackers: 0)
        }.sorted { $0.count != $1.count ? $0.count > $1.count : $0.site < $1.site }
        overflow = answer["overflow"] as? Int ?? 0
    }

    private var store: WKWebsiteDataStore? { pageTab.web?.configuration.websiteDataStore }

    private func readCookies() async {
        guard let store, let host = url?.host()?.lowercased() else { return }
        let all = await store.httpCookieStore.allCookies()
        own = all.filter { Browser.cookie($0, belongsTo: host) }.sorted { $0.name < $1.name }
        let settings = (try? CtCore.call("sites.getSiteSettings", ["url_or_host": page]) as? [String: Any]) ?? [:]
        thirdPartyAllowed = settings["third_party_cookies"] as? String == "Allow"
        theirs = thirdPartyAllowed ? others.compactMap { row in
            let list = all.filter { c in
                let d = c.domain.lowercased().trimmingCharacters(in: CharacterSet(charactersIn: "."))
                return d == row.site || d.hasSuffix("." + row.site)
            }.sorted { $0.name < $1.name }
            return list.isEmpty ? nil : (row.site, list)
        } : []
    }

    /// The page's storage, read in the app's own script world (as page info), so the page cannot
    /// see or change the script.
    private static let readScript = """
        const o = {local: [], session: [], idb: [], caches: [], sw: []};
        const st = (s, out) => { for (let i = 0; i < s.length; i++) { const k = s.key(i), v = s.getItem(k) || '';
          out.push({k, n: new Blob([k, v]).size, v: v.slice(0, 200)}) } };
        try { st(localStorage, o.local) } catch (e) {}
        try { st(sessionStorage, o.session) } catch (e) {}
        try { if (indexedDB.databases) o.idb = (await indexedDB.databases()).map(x => x.name) } catch (e) {}
        try { if (window.caches) o.caches = await caches.keys() } catch (e) {}
        try { if (navigator.serviceWorker) o.sw = (await navigator.serviceWorker.getRegistrations()).map(x => x.scope) } catch (e) {}
        return JSON.stringify(o);
        """

    private func readStorage() async -> [StorageKind: [StorageItem]] {
        guard let web = pageTab.web, let shown = web.url, Self.withoutFragment(shown.absoluteString) == Self.withoutFragment(page),
              let json = try? await web.callAsyncJavaScript(Self.readScript, contentWorld: .defaultClient) as? String,
              let o = try? JSONSerialization.jsonObject(with: Data(json.utf8)) as? [String: Any] else { return [:] }
        var out: [StorageKind: [StorageItem]] = [:]
        for kind in StorageKind.allCases {
            let list = o[kind.rawValue] as? [Any] ?? []
            out[kind] = list.compactMap { x in
                if let d = x as? [String: Any], let k = d["k"] as? String { return StorageItem(key: k, size: d["n"] as? Int, value: d["v"] as? String) }
                return (x as? String).map { StorageItem(key: $0, size: nil, value: nil) }
            }
        }
        return out
    }

    // MARK: Changing (also the tests' way in)

    func deleteCookie(_ name: String) async {
        guard let store else { return }
        for cookie in own where cookie.name == name { await store.httpCookieStore.deleteCookie(cookie) }
        await readCookies()
        reload()
    }

    private func delete(_ cookie: HTTPCookie) async {
        await store?.httpCookieStore.deleteCookie(cookie)
        await readCookies()
        reload()
    }

    func storageKeys(_ kind: StorageKind) async -> [String] {
        storage = await readStorage()
        return storage[kind, default: []].map(\.key)
    }

    private static let deleteScripts: [StorageKind: String] = [
        .local: "localStorage.removeItem(k)",
        .session: "sessionStorage.removeItem(k)",
        .databases: "await new Promise(r => { const q = indexedDB.deleteDatabase(k); q.onsuccess = q.onerror = q.onblocked = () => r() })",
        .caches: "await caches.delete(k)",
        .workers: "for (const x of await navigator.serviceWorker.getRegistrations()) if (x.scope === k) await x.unregister()",
    ]

    func deleteStorage(_ kind: StorageKind, _ key: String) async {
        guard let web = pageTab.web, let script = Self.deleteScripts[kind] else { return }
        _ = try? await web.callAsyncJavaScript("try { \(script) } catch (e) {}", arguments: ["k": key], contentWorld: .defaultClient)
        storage = await readStorage()
        reload()
    }

    // MARK: Rows

    override func build() {
        add(header())
        // iOS sees only what the page's scripts and elements request (`Shield`), so: an estimate.
        note(L("estimate_some_requests_aren_t_visible"))
        section(L("blocked_section"))
        if blocked.isEmpty { note(L("nothing_was_blocked_on_this_page")) }
        for s in blocked {
            let n = LP("requests_count", s.count)
            add(Tile(icon: "globe", title: s.site, subtitle: s.trackers > 0 ? L("x_requests_x_tracking", n, "\(s.trackers)") : n))
        }
        section(L("other_sites_contacted"))
        if others.isEmpty { note(L("this_page_didn_t_contact_other_sites")) }
        for s in others { add(Tile(icon: "globe", title: s.site, subtitle: LP("requests_count", s.count))) }
        if overflow > 0 { note(L("requests_not_listed_x", "\(overflow)")) }

        section(L("cookies"))
        note(L("deleting_a_cookie_can_sign_you_out"))
        note(L("this_site"))
        if own.isEmpty { note(L("no_cookies")) }
        for c in own { add(cookieItem(c)) }
        if thirdPartyAllowed {
            for group in theirs {
                note(group.site)
                for c in group.cookies { add(cookieItem(c)) }
            }
        } else {
            note(L("third_party_cookies_are_blocked_here"))
            add(Tile(icon: "slider.horizontal.3", title: L("site_settings")) { [weak self] in
                guard let self else { return }
                self.host?.show(.site(Browser.domain(of: self.page)))
            })
        }
        if !own.isEmpty {
            add(Tile(icon: "trash", title: L("delete_all_cookies")) { [weak self] in
                guard let self else { return }
                confirmSheet(on: self, title: L("delete_all_cookies"), message: L("deleting_a_cookie_can_sign_you_out"),
                             action: L("delete")) { [weak self] in
                    guard let self else { return }
                    Task { for c in self.own { await self.store?.httpCookieStore.deleteCookie(c) }; await self.readCookies(); self.reload() }
                }
            })
        }

        section(L("site_storage"))
        let kinds = StorageKind.allCases.filter { !(storage[$0] ?? []).isEmpty }
        if kinds.isEmpty { note(L("nothing_stored")) }
        for kind in kinds {
            let items = storage[kind] ?? []
            let value = kind == .local || kind == .session ? LP("items_count", items.count) : "\(items.count)"
            add(Tile(icon: kind.icon, title: kind.title, value: value) { [weak self] in self?.openStorage(kind) })
        }
        add(Tile(icon: "trash", title: L("delete_all_site_data")) { [weak self] in
            guard let self else { return }
            confirmSheet(on: self, title: L("delete_data_for_x", Browser.domain(of: self.page)), message: L("delete_site_data_explained"),
                         action: L("delete")) { [weak self] in
                guard let self else { return }
                Task {
                    await PageInfoScreen.clear(self.pageTab, url: self.url)
                    self.navigationController?.popViewController(animated: self.view.window != nil)
                    self.pageTab.web?.reload()
                }
            }
        })
    }

    private func header() -> UIView {
        let domain = UILabel()
        domain.text = Browser.domain(of: page)
        domain.font = Theme.font(.title, size: 20)
        domain.textColor = Theme.color(.ink)
        let summary = UILabel()
        summary.text = L("blocked_x_other_sites_x", "\(pageTab.blocked)", "\(others.count)")
        summary.font = Theme.font(.caption)
        summary.textColor = Theme.color(.inkMuted)
        let stack = UIStackView(arrangedSubviews: [domain, summary])
        stack.axis = .vertical
        stack.spacing = 4
        stack.isLayoutMarginsRelativeArrangement = true
        stack.directionalLayoutMargins = NSDirectionalEdgeInsets(top: 0, leading: 16, bottom: 0, trailing: 16)
        stack.isAccessibilityElement = true
        stack.accessibilityLabel = [domain.text, summary.text].compactMap { $0 }.joined(separator: ". ")
        return stack
    }

    /// Name, the value on one line with expiry and flags, and a delete that acts at once (§5.3).
    private func cookieItem(_ c: HTTPCookie) -> Item {
        var details = [c.value]
        if let until = c.expiresDate { details.append(L("valid_until") + " " + until.formatted(date: .abbreviated, time: .omitted)) }
        if c.isSecure { details.append("Secure") }
        if c.isHTTPOnly { details.append("HttpOnly") }
        return Item(title: c.name, subtitle: details.joined(separator: " · "), trailingSymbol: "trash",
                    trailingLabel: L("delete_item_x", c.name),
                    trailingAction: { [weak self] in Task { await self?.delete(c) } },
                    onTap: { [weak self] in
                        guard let self else { return }
                        let alert = UIAlertController(title: c.name, message: c.value, preferredStyle: .alert)
                        alert.addAction(UIAlertAction(title: L("close"), style: .cancel))
                        self.present(alert, animated: true)
                    })
    }

    private func openStorage(_ kind: StorageKind) {
        let screen = StorageItemsScreen(kind: kind, items: storage[kind] ?? []) { [weak self] key in
            await self?.deleteStorage(kind, key)
            return self?.storage[kind] ?? []
        }
        navigationController?.pushViewController(screen, animated: view.window != nil)
    }
}

/// One kind of the page's storage, item by item, each with its own delete (§5.3).
@MainActor
final class StorageItemsScreen: ListScreen {
    private var items: [PrivacyReportScreen.StorageItem]
    private let delete: (String) async -> [PrivacyReportScreen.StorageItem]

    init(kind: PrivacyReportScreen.StorageKind, items: [PrivacyReportScreen.StorageItem],
         delete: @escaping (String) async -> [PrivacyReportScreen.StorageItem]) {
        self.items = items
        self.delete = delete
        super.init(title: kind.title)
        navigationItem.largeTitleDisplayMode = .never
    }

    override func build() {
        if items.isEmpty { note(L("nothing_stored")) }
        for item in items {
            let size = item.size.map { ByteCountFormatter.string(fromByteCount: Int64($0), countStyle: .file) }
            let detail = [size, item.value?.isEmpty == false ? item.value : nil].compactMap { $0 }.joined(separator: "  ")
            add(Item(title: item.key, subtitle: detail.isEmpty ? nil : detail, trailingSymbol: "trash",
                     trailingLabel: L("delete_item_x", item.key),
                     trailingAction: { [weak self] in
                         guard let self else { return }
                         Task {
                             self.items = await self.delete(item.key)
                             self.reload()
                         }
                     }))
        }
    }
}
