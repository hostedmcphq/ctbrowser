import UIKit
import WebKit

/// The site sheet (Android `showSiteSheet`, docs/decisions/2026-12-07-omnibox-satu-tombol.md), from
/// the omnibox's site button, in two levels so it opens small (owner, 7 December 2026). The summary:
/// the connection as one row, the site's ad blocking switch with this page's count, the privacy
/// report, the simplified view on article pages, then what was set for the site and its cookies and
/// data. The connection row opens its explanation and the certificate (docs/decisions/2026-12-05-minggu25-26-ios-fitur-halaman.md
/// §3.7), the blocking row the split and the ad blocking settings, both pushed in the same sheet.
@MainActor
final class PageInfoScreen: ListScreen {
    private weak var host: ScreenHost?
    private let page: Tab
    private let url: URL?
    /// The registrable domain: what the core keys site settings by and WebKit names records by.
    private let site: String
    private var cookies: Int?
    private var adsChanged = false
    /// The page has a privacy report (a web page without an error).
    private let report: Bool
    /// Opens the simplified view; nil where the page is no article.
    private let onReader: (() -> Void)?

    init(host: ScreenHost, tab: Tab, report: Bool = true, onReader: (() -> Void)? = nil) {
        self.host = host
        page = tab
        self.report = report
        self.onReader = onReader
        url = page.web?.url ?? URL(string: page.url)
        site = Browser.domain(of: url?.absoluteString ?? page.url)
        super.init(title: site)
        navigationItem.largeTitleDisplayMode = .never
    }

    override func viewDidLoad() {
        super.viewDidLoad()
        navigationItem.rightBarButtonItem = UIBarButtonItem(systemItem: .close, primaryAction: UIAction { [weak self] _ in
            self?.dismiss(animated: true)
        })
        Task { [weak self] in
            guard let self else { return }
            self.cookies = await self.cookieCount()
            self.reload()
        }
    }

    override func viewDidDisappear(_ animated: Bool) {
        super.viewDidDisappear(animated)
        // The sheet closed: a changed switch takes effect with a reload, as Android's Reload page.
        guard adsChanged, isBeingDismissed || navigationController?.isBeingDismissed == true else { return }
        adsChanged = false
        let on = (try? CtCore.call("sites.getSiteSettings", ["url_or_host": site]) as? [String: Any])?["adblock"] as? Bool ?? true
        host?.browser.setSiteEnabled(on, for: page)
    }

    /// The connection's symbol, name and what it means; `secure` draws the symbol in `accent`.
    private var connection: (icon: String, title: String, body: String, secure: Bool) {
        let https = url?.scheme?.lowercased() == "https"
        if https && !page.certificateBypassed {
            return ("lock.fill", L("connection_is_secure"), L("what_you_send_to_this_site"), true)
        }
        if page.certificateBypassed {
            return ("exclamationmark.shield", L("certificate_not_valid"), L("you_chose_to_continue_although_the"), false)
        }
        return ("exclamationmark.triangle", L("connection_is_not_secure"), L("this_site_does_not_use_encryption"), false)
    }

    override func build() {
        let c = connection
        add(Tile(icon: c.icon, title: c.title, accent: c.secure) { [weak self] in
            guard let self else { return }
            self.push(self.connectionScreen())
        })
        let values = (try? CtCore.call("sites.getSiteSettings", ["url_or_host": site]) as? [String: Any]) ?? [:]
        // Ad blocking on this page (the former shield panel): the switch, the count beside it in
        // the omnibox badge's colours; the row opens the split.
        let on = url.map { host?.browser.webViews.blockingOn(for: $0) ?? true } ?? true
        add(Tile(icon: "shield", title: L("block_ads_on_this_site"),
                 subtitle: L(on ? "ads_and_trackers_blocked_on_this" : "ad_blocking_is_off_on_this"),
                 value: on ? page.blocked.formatted() : nil, accent: true, isOn: values["adblock"] as? Bool ?? true,
                 onTap: { [weak self] in
                     guard let self else { return }
                     self.push(self.blockedScreen(on: on))
                 },
                 onSwitch: { [weak self] on in self?.setAds(on) }))
        if report {
            add(Tile(icon: "touchid", title: L("privacy_report")) { [weak self] in
                guard let self else { return }
                let host = self.host
                self.dismiss(animated: self.view.window != nil) { host?.show(.privacyReport(cookies: false)) }
            })
        }
        if let onReader {
            add(Tile(icon: "doc.plaintext", title: L("simplified_view")) { [weak self] in
                guard let self else { return }
                self.dismiss(animated: self.view.window != nil) { onReader() }
            })
        }
        // Only what was set for this site; the defaults for every site live in Settings.
        for p in sitePermissions {
            guard let state = values[p.setting] as? String, state == "Allow" || state == "Block" else { continue }
            add(Tile(icon: p.icon, title: p.title, value: L(state == "Allow" ? "allowed" : "blocked")) { [weak self] in
                self?.openSiteSettings()
            })
        }
        // The privacy report lists them one by one, each with its own delete (§5.3).
        add(Tile(icon: "tray.full", title: L("cookies_and_site_data"), value: cookies.map { LP("cookies_count", $0) }) { [weak self] in
            guard let self else { return }
            let host = self.host
            self.dismiss(animated: self.view.window != nil) { host?.show(.privacyReport(cookies: true)) }
        })
        add(Tile(icon: "slider.horizontal.3", title: L("site_settings")) { [weak self] in self?.openSiteSettings() })
    }

    private func push(_ screen: UIViewController) {
        navigationController?.pushViewController(screen, animated: view.window != nil)
    }

    /// The second level for the connection: what it means, then the certificate on https.
    func connectionScreen() -> ListScreen {
        let c = connection
        var rows: [Tile] = []
        var notes = [c.body]
        if url?.scheme?.lowercased() == "https" {
            if let trust = page.web?.serverTrust {
                let cert = Certificates.summary(trust)
                // Under the title: issuer names are long, and a row without an action draws no value.
                if !cert.issuedTo.isEmpty { rows.append(Tile(icon: "person.text.rectangle", title: L("issued_to"), subtitle: cert.issuedTo)) }
                if let by = cert.issuedBy, !by.isEmpty { rows.append(Tile(icon: "building.columns", title: L("issued_by"), subtitle: by)) }
                if let until = cert.validUntil {
                    rows.append(Tile(icon: "calendar", title: L("valid_until"), subtitle: until.formatted(date: .abbreviated, time: .omitted)))
                }
            } else {
                notes.append(L("certificate_details_are_not_available_for"))
            }
        }
        return DetailScreen(title: c.title, notes: notes, tiles: rows)
    }

    /// The second level for ad blocking: this page's count and its split, then the settings.
    private func blockedScreen(on: Bool) -> ListScreen {
        let host = host
        let settings = Tile(icon: "gearshape", title: L("ad_blocking_settings")) { [weak self] in
            guard let self else { return }
            self.dismiss(animated: self.view.window != nil) { host?.show(.adblock) }
        }
        return DetailScreen(title: L("ad_blocking"), header: blockedSummary(on: on), notes: [L("turn_off_if_the_page_looks_2")], tiles: [settings])
    }

    /// The count in `accent`, what it counts, and its split (DESIGN.md §5); the caption alone when off.
    private func blockedSummary(on: Bool) -> UIView {
        let count = UILabel()
        count.font = Theme.font(.title, size: 34)
        count.textColor = Theme.color(.accent)
        count.text = page.blocked.formatted()
        count.isHidden = !on
        count.accessibilityIdentifier = "blocked"
        let caption = UILabel()
        caption.font = Theme.font(.body)
        caption.numberOfLines = 0
        caption.textColor = Theme.color(.ink)
        caption.text = on ? L("ads_and_trackers_blocked_on_this") : L("ad_blocking_is_off_on_this")
        let split = UILabel()
        split.font = Theme.font(.caption)
        split.textColor = Theme.color(.inkMuted)
        split.text = L("ads_and_other") + "  \(max(0, page.blocked - page.trackers))     " + L("trackers") + "  \(page.trackers)"
        split.isHidden = !on
        let stack = UIStackView(arrangedSubviews: [count, caption, split])
        stack.axis = .vertical
        stack.spacing = 4
        stack.isLayoutMarginsRelativeArrangement = true
        stack.directionalLayoutMargins = NSDirectionalEdgeInsets(top: 16, leading: 16, bottom: 8, trailing: 16)
        stack.isAccessibilityElement = true
        stack.accessibilityLabel = on ? "\(L("ads_and_trackers_blocked_on_this")): \(page.blocked)" : caption.text
        return stack
    }

    private func setAds(_ on: Bool) {
        _ = try? CtCore.call("adblock.setSiteEnabled", ["url_or_host": site, "enabled": on])
        adsChanged.toggle()
    }

    private func openSiteSettings() {
        let site = site
        let host = host
        dismiss(animated: view.window != nil) { host?.show(.site(site)) }
    }

    // MARK: Cookies and site data

    private var store: WKWebsiteDataStore? { page.web?.configuration.websiteDataStore }

    /// A cookie of this page: set for its host or a parent domain.
    private func matches(_ cookie: HTTPCookie) -> Bool {
        guard let host = url?.host()?.lowercased() else { return false }
        return Browser.cookie(cookie, belongsTo: host)
    }

    func cookieCount() async -> Int {
        guard let store else { return 0 }
        return await store.httpCookieStore.allCookies().filter(matches).count
    }

    /// Storage the origin keeps in the page (localStorage, sessionStorage, IndexedDB, Cache Storage,
    /// service workers), cleared from inside the page, which shows that origin (Android `SiteData`).
    private static let clearScript = """
        try { localStorage.clear(); sessionStorage.clear() } catch (e) {}
        const waits = [];
        try { if (indexedDB.databases) waits.push(indexedDB.databases().then(d => d.forEach(x => indexedDB.deleteDatabase(x.name)))) } catch (e) {}
        try { if (window.caches) waits.push(caches.keys().then(k => Promise.all(k.map(n => caches.delete(n))))) } catch (e) {}
        try { if (navigator.serviceWorker) waits.push(navigator.serviceWorker.getRegistrations().then(r => r.forEach(x => x.unregister()))) } catch (e) {}
        await Promise.allSettled(waits);
        return waits.length;
        """

    private static func origin(_ url: URL) -> String {
        "\(url.scheme ?? "")://\(url.host() ?? "")\(url.port.map { ":\($0)" } ?? "")"
    }

    /// The page's cookies (host and parent domains) and its origin's storage, as Android; then the
    /// page loads again. WebKit's data records are per registrable domain, so removing them would
    /// also take every sibling subdomain and port (docs/09 §11.3).
    func clearSiteData() async {
        await Self.clear(page, url: url)
        cookies = 0
        reload()
        page.web?.reload()
    }

    /// What `clearSiteData` deletes, without the reload (the privacy report's Delete all site data).
    static func clear(_ tab: Tab, url: URL?) async {
        guard let store = tab.web?.configuration.websiteDataStore, let host = url?.host()?.lowercased() else { return }
        for cookie in await store.httpCookieStore.allCookies() where Browser.cookie(cookie, belongsTo: host) {
            await store.httpCookieStore.deleteCookie(cookie)
        }
        if let web = tab.web, let shown = web.url, let url, origin(shown) == origin(url) {
            _ = try? await web.callAsyncJavaScript(clearScript, contentWorld: .defaultClient)
        }
    }
}

/// A second level of the site sheet: a view on top, then notes and rows, under the sheet's own
/// navigation bar with its Back.
@MainActor
private final class DetailScreen: ListScreen {
    private let header: UIView?
    private let notes: [String]
    private let tiles: [Tile]

    init(title: String, header: UIView? = nil, notes: [String], tiles: [Tile]) {
        self.header = header
        self.notes = notes
        self.tiles = tiles
        super.init(title: title)
        navigationItem.largeTitleDisplayMode = .never
    }

    override func build() {
        if let header { add(header) }
        for text in notes { note(text) }
        for tile in tiles { add(tile) }
    }
}
