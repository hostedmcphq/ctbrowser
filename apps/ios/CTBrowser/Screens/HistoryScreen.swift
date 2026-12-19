import UIKit
import WebKit

/// One visit (`HistoryEntry`, docs/03 §6.4): `id` is the page, shared by its visits.
struct Visit {
    let id: Int64
    let url: String
    let title: String
    let visitedAt: Int64

    static func list(_ value: Any?) -> [Visit] {
        (value as? [[String: Any]] ?? []).compactMap { o in
            guard let id = (o["id"] as? NSNumber)?.int64Value, let url = o["url"] as? String,
                  let at = (o["visited_at"] as? NSNumber)?.int64Value else { return nil }
            return Visit(id: id, url: url, title: o["title"] as? String ?? "", visitedAt: at)
        }
    }
}

/// History (Android `HistoryScreen`, DESIGN.md §5): visits newest first under day headings, a
/// search field, × removes a page with all its visits, older visits load near the end.
@MainActor
final class HistoryScreen: ListScreen, UISearchResultsUpdating {
    private weak var host: ScreenHost?
    private var visits: [Visit] = []
    private var query = ""
    private var hasMore = false
    private var searchTask: Task<Void, Never>?
    private let pageSize = 100
    private static let time: DateFormatter = {
        let f = DateFormatter()
        f.dateStyle = .none
        f.timeStyle = .short
        return f
    }()
    private static let day: DateFormatter = {
        let f = DateFormatter()
        f.setLocalizedDateFormatFromTemplate("EEEEMMMMdyyyy")
        return f
    }()

    init(host: ScreenHost) {
        self.host = host
        super.init(title: L("history"))
        let search = UISearchController(searchResultsController: nil)
        search.obscuresBackgroundDuringPresentation = false
        search.searchBar.placeholder = L("search_history")
        search.searchResultsUpdater = self
        navigationItem.searchController = search
        navigationItem.hidesSearchBarWhenScrolling = false
        let clear = UIBarButtonItem(image: UIImage(systemName: "trash"), primaryAction: UIAction { [weak self] _ in
            self?.host?.show(.clearData)
        })
        clear.accessibilityLabel = L("clear_browsing_data")
        navigationItem.rightBarButtonItem = clear
        load()
    }

    override func viewWillAppear(_ animated: Bool) {
        super.viewWillAppear(animated)
        // Back from Clear browsing data.
        if isViewLoaded { query.isEmpty ? load() : search(query) }
    }

    private func load() {
        visits = Visit.list(try? CtCore.call("history.listHistory", ["before_ms": NSNull(), "limit": pageSize]))
        hasMore = visits.count == pageSize
    }

    func updateSearchResults(for controller: UISearchController) {
        let text = controller.searchBar.text ?? ""
        guard text.trimmingCharacters(in: .whitespaces) != query else { return }
        searchTask?.cancel()
        searchTask = Task { [weak self] in
            try? await Task.sleep(for: .milliseconds(120))
            guard !Task.isCancelled else { return }
            self?.search(text)
        }
    }

    /// FTS over titles and addresses; empty text shows everything again.
    func search(_ text: String) {
        query = text.trimmingCharacters(in: .whitespaces)
        if query.isEmpty {
            load()
        } else {
            visits = Visit.list(try? CtCore.call("history.searchHistory", ["query": query, "limit": 200]))
            hasMore = false
        }
        reload()
    }

    override func willShowRow(_ index: Int) {
        guard hasMore, query.isEmpty, index >= rows.count - 20, let last = visits.last else { return }
        let older = Visit.list(try? CtCore.call("history.listHistory", ["before_ms": last.visitedAt, "limit": pageSize]))
        hasMore = older.count == pageSize
        visits += older
        // After this pass of the layout: the list cannot change while it draws.
        DispatchQueue.main.async { [weak self] in self?.reload() }
    }

    override func build() {
        guard !visits.isEmpty else { return note(query.isEmpty ? L("pages_you_visit_show_up_here") : L("no_pages_match")) }
        let calendar = Calendar.current
        var lastDay: Date?
        for v in visits {
            let date = Date(timeIntervalSince1970: TimeInterval(v.visitedAt) / 1000)
            let day = calendar.startOfDay(for: date)
            if day != lastDay {
                lastDay = day
                section(calendar.isDateInToday(day) ? L("today") : calendar.isDateInYesterday(day) ? L("yesterday") : Self.day.string(from: day))
            }
            add(row(v, time: Self.time.string(from: date)))
        }
    }

    private func row(_ v: Visit, time: String) -> Item {
        let domain = Browser.site(of: v.url) ?? v.url
        let title = v.title.isEmpty ? domain : v.title
        return Item(title: title, subtitle: domain, site: v.url, trailingText: time, trailingSymbol: "xmark",
                    trailingLabel: L("remove_from_history"), trailingAction: { [weak self] in self?.remove(v) },
                    onTap: { [weak self] in self?.host?.openPage(v.url) },
                    menu: { [weak self] in
                        UIMenu(children: [
                            UIAction(title: L("open_in_new_tab"), image: UIImage(systemName: "plus.square")) { _ in
                                self?.openInNewTab(v, incognito: false)
                            },
                            UIAction(title: L("open_in_incognito_tab"), image: UIImage(systemName: "theatermasks")) { _ in
                                self?.openInNewTab(v, incognito: true)
                            },
                            UIAction(title: L("remove_from_history"), image: UIImage(systemName: "xmark"), attributes: .destructive) { _ in
                                self?.remove(v)
                            },
                        ])
                    })
    }

    /// The row titled `title` (tests).
    func remove(title: String) {
        if let v = visits.first(where: { $0.title == title }) { remove(v) }
    }

    func openInNewTab(title: String) {
        if let v = visits.first(where: { $0.title == title }) { openInNewTab(v, incognito: false) }
    }

    private func openInNewTab(_ v: Visit, incognito: Bool) {
        host?.openInNewTab(v.url, incognito: incognito)
        showSnack(L(incognito ? "opened_in_new_incognito_tab" : "opened_in_new_tab"))
    }

    /// The page with every visit to it; its other rows leave the list too.
    private func remove(_ v: Visit) {
        do {
            _ = try CtCore.call("history.deleteHistory", ["ids": [v.id]])
        } catch {
            return
        }
        visits.removeAll { $0.id == v.id }
        reload()
    }
}

/// What Clear browsing data removes. Unlike Android's WebView, WebKit keeps dates for cookies,
/// site data and cache, so the time range applies to them too.
@MainActor
enum ClearData {
    static let ranges: [(String, String)] = [
        ("LastHour", L("last_hour")), ("LastDay", L("last_24_hours")), ("LastWeek", L("last_7_days")), ("All", L("all_time")),
    ]

    /// The start of a range (`ClearRange` of the core).
    static func since(_ range: String, now: Date = Date()) -> Date {
        switch range {
        case "LastHour": now.addingTimeInterval(-3600)
        case "LastDay": now.addingTimeInterval(-86400)
        case "LastWeek": now.addingTimeInterval(-7 * 86400)
        default: .distantPast
        }
    }

    private static let cacheTypes: Set<String> = [
        WKWebsiteDataTypeDiskCache, WKWebsiteDataTypeMemoryCache, WKWebsiteDataTypeFetchCache,
    ]

    /// Cookies and site data, and the cache, changed since `since`.
    static func clearSiteData(since: Date, cookies: Bool, cache: Bool, store: WKWebsiteDataStore) async {
        var types: Set<String> = []
        if cookies { types.formUnion(WKWebsiteDataStore.allWebsiteDataTypes().subtracting(cacheTypes)) }
        if cache { types.formUnion(cacheTypes) }
        // WebKit ignores the date for cookies (iOS 27 simulator): it removes none unless the date
        // is distantPast. Cookies go one by one, by the date they were set.
        if since != .distantPast, types.remove(WKWebsiteDataTypeCookies) != nil {
            await deleteCookies(since: since, store: store)
        }
        guard !types.isEmpty else { return }
        await store.removeData(ofTypes: types, modifiedSince: since)
    }

    /// Cookies set at or after `since`. Their date is in whole seconds, so the start rounds down.
    /// One without a date is older than any range: it stays.
    private static func deleteCookies(since: Date, store: WKWebsiteDataStore) async {
        let jar = store.httpCookieStore
        let start = since.timeIntervalSinceReferenceDate.rounded(.down)
        for cookie in await jar.allCookies() {
            guard let created = (cookie.properties?[HTTPCookiePropertyKey("Created")] as? NSNumber)?.doubleValue,
                  created >= start else { continue }
            await jar.deleteCookie(cookie)
        }
    }
}

/// Clear browsing data (Android `ClearDataScreen`, docs/07 §3): a time range, then what to clear.
@MainActor
final class ClearDataScreen: ListScreen {
    private weak var host: ScreenHost?
    private var range = "LastHour"
    private var history = true
    private var cookies = true
    private var cache = true
    private let button = UIButton(type: .system)
    private let buttonBox = UIView()

    init(host: ScreenHost) {
        self.host = host
        super.init(title: L("clear_browsing_data"))
        var config = UIButton.Configuration.filled()
        config.title = L("clear_data")
        config.baseBackgroundColor = Theme.color(.accent)
        config.baseForegroundColor = Theme.color(.onAccent)
        config.cornerStyle = .capsule
        config.contentInsets = NSDirectionalEdgeInsets(top: 14, leading: 24, bottom: 14, trailing: 24)
        button.configuration = config
        button.addAction(UIAction { [weak self] _ in
            guard let self else { return }
            Task { _ = await self.clear() }
        }, for: .touchUpInside)
        button.translatesAutoresizingMaskIntoConstraints = false
        buttonBox.addSubview(button)
        NSLayoutConstraint.activate([
            button.topAnchor.constraint(equalTo: buttonBox.topAnchor, constant: 24),
            button.bottomAnchor.constraint(equalTo: buttonBox.bottomAnchor, constant: -8),
            button.leadingAnchor.constraint(equalTo: buttonBox.leadingAnchor, constant: 16),
            button.trailingAnchor.constraint(equalTo: buttonBox.trailingAnchor, constant: -16),
        ])
    }

    override func build() {
        add(Tile(icon: "clock", title: L("time_range"), value: ClearData.ranges.first { $0.0 == range }?.1) { [weak self] in
            guard let self else { return }
            let sheet = ChoiceSheet(title: L("time_range"), options: ClearData.ranges, selected: self.range) { [weak self] id in
                self?.range = id
                self?.reload()
            }
            self.present(sheet, animated: true)
        })
        add(Tile(icon: "clock.arrow.circlepath", title: L("history"), subtitle: L("clear_history_explained"), isOn: history,
                 onSwitch: { [weak self] on in self?.history = on; self?.enable() }))
        add(Tile(icon: "person.crop.circle.badge.xmark", title: L("cookies_and_site_data"), subtitle: L("cookies_and_site_data_explained"),
                 isOn: cookies, onSwitch: { [weak self] on in self?.cookies = on; self?.enable() }))
        add(Tile(icon: "photo.on.rectangle", title: L("cached_images_and_files"), subtitle: L("cached_images_and_files_explained"),
                 isOn: cache, onSwitch: { [weak self] on in self?.cache = on; self?.enable() }))
        enable()
        add(buttonBox)
        note(L("bookmarks_open_tabs_and_settings_stay"))
    }

    private func enable() {
        button.isEnabled = history || cookies || cache
    }

    /// Cookies and cache on or off together (tests keep the app's WebKit data).
    func setSiteData(_ on: Bool) {
        cookies = on
        cache = on
        reload()
    }

    /// Clears what is chosen, then back to the browser with a message. False when the core refused.
    func clear() async -> Bool {
        button.isEnabled = false
        button.configuration?.title = L("clearing")
        var failure: String?
        if history {
            do {
                _ = try CtCore.call("history.clearHistory", ["range": range])
            } catch {
                failure = (error as? CtError)?.message ?? error.localizedDescription
            }
        }
        await ClearData.clearSiteData(since: ClearData.since(range), cookies: cookies, cache: cache, store: Profiles.shared.store)
        button.configuration?.title = L("clear_data")
        enable()
        if let failure {
            showSnack(L("could_not_clear_x", failure))
            return false
        }
        navigationController?.popToRootViewController(animated: view.window != nil)
        host?.showSnack(L("browsing_data_cleared"), action: nil, run: nil)
        return true
    }
}
