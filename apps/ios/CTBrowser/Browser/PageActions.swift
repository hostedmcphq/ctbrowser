import ImageIO
import UIKit
import UniformTypeIdentifiers
import WebKit

/// What was under the finger when a touch began: the nearest link (its address and text) and
/// the image. `WKContextMenuElementInfo` gives only the link's address.
struct TouchedElement: Equatable {
    var href: String?
    var text: String?
    var src: String?
    /// The image has not loaded: the data saver may hold it.
    var waits = false
}

/// The long-press menu for links and images (Android `PageActions.kt`,
/// docs/decisions/2026-12-05-minggu25-26-ios-fitur-halaman.md §3.2).
@MainActor
final class PageActions {
    struct Item {
        let title: String
        let icon: String
        let run: () -> Void
    }

    /// `ElementAtTouch`: runs in `.defaultClient`, so the page can neither see nor change it.
    static let touchScript = """
        (() => {
          let last = null;
          addEventListener('touchstart', (e) => {
            let t = e.target;
            if (t && t.nodeType !== 1) t = t.parentElement;
            if (!t || !t.closest) { last = null; return; }
            const a = t.closest('a[href]');
            const img = t.closest('img');
            const href = a && typeof a.href === 'string' ? a.href : null;
            last = {
              href,
              text: href ? (a.innerText || a.textContent || '').replace(/\\s+/g, ' ').trim().slice(0, 200) : null,
              src: img ? (img.currentSrc || img.src || null) : null,
              waits: !!img && !img.naturalWidth,
              at: Date.now(),
            };
          }, {capture: true, passive: true});
          window.__ctTouched = () => last;
        })();
        """

    /// The record, while it is young enough to belong to this long press.
    private static let readScript = """
        const r = typeof __ctTouched === 'function' ? __ctTouched() : null;
        if (!r || Date.now() - r.at > 3000) return null;
        return {href: r.href || '', text: r.text || '', src: r.src || '', waits: r.waits};
        """

    private static let maxImageBytes: Int64 = 10 << 20

    private let browser: Browser
    private let snack: (String, String?, (() -> Void)?) -> Void
    private let present: (UIViewController) -> Void
    /// The reading list screen (the snack's View button).
    var showReadingList: (() -> Void)?
    /// My filters got a rule: WebKit needs its lists again.
    var myFiltersChanged: (() -> Void)?
    private var fetches: [ImageFetch] = []

    init(browser: Browser, snack: @escaping (String, String?, (() -> Void)?) -> Void,
         present: @escaping (UIViewController) -> Void) {
        self.browser = browser
        self.snack = snack
        self.present = present
    }

    // MARK: The menu

    /// The touch record of the main frame, or nil when there is none or it is old.
    func touched(in web: WKWebView) async -> TouchedElement? {
        guard let value = try? await web.callAsyncJavaScript(Self.readScript, contentWorld: .defaultClient),
              let o = value as? [String: Any] else { return nil }
        func field(_ key: String) -> String? { (o[key] as? String).flatMap { $0.isEmpty ? nil : $0 } }
        return TouchedElement(href: field("href"), text: field("text"), src: field("src"), waits: o["waits"] as? Bool == true)
    }

    func menu(for tab: Tab, link: URL?, touched: TouchedElement?) -> UIMenu {
        let groups = groups(for: tab, link: link, touched: touched).map { items in
            UIMenu(title: "", options: .displayInline, children: items.map { item in
                UIAction(title: item.title, image: UIImage(systemName: item.icon)) { _ in item.run() }
            })
        }
        let shown = link?.absoluteString ?? touched?.src ?? ""
        return UIMenu(title: String(shown.prefix(120)), children: groups)
    }

    /// The menu's rows in Android's order: the link's, then the image's. The touch record counts
    /// only when it names the same link, or no link for an image without one.
    func groups(for tab: Tab, link: URL?, touched: TouchedElement?) -> [[Item]] {
        let record: TouchedElement? = touched.flatMap { t in
            if let link { return t.href == link.absoluteString ? t : nil }
            return t.href == nil ? t : nil
        }
        // Script links do nothing outside their page.
        let href = link?.absoluteString.lowercased().hasPrefix("javascript:") == false ? link : nil
        let image = record?.src
        var groups: [[Item]] = []
        if let href { groups.append(linkItems(tab, href, text: record?.text, image: image != nil)) }
        if let image, let items = imageItems(tab, image, waits: record?.waits == true), !items.isEmpty { groups.append(items) }
        let block = blockItems(tab, link: href, image: image)
        if !block.isEmpty { groups.append(block) }
        return groups
    }

    /// "Block domain" for a link or image of another site, "Block link" for a link
    /// (docs/decisions/2026-12-07-setelan-via.md §5.1). The page's own site is never offered.
    private func blockItems(_ tab: Tab, link: URL?, image: String?) -> [Item] {
        guard tab.url.hasPrefix("http"), let pageSite = Browser.site(of: tab.url)?.lowercased() else { return [] }
        let targets = [link?.absoluteString, image?.hasPrefix("http") == true ? image : nil].compactMap { $0 }
        var hosts: [String] = []
        for target in targets {
            guard let host = MyFilterRules.host(target), !hosts.contains(host),
                  MyFilterRules.offersDomain(pageSite: pageSite, targetSite: Browser.site(of: "https://\(host)/")?.lowercased() ?? "")
            else { continue }
            hosts.append(host)
        }
        var items = hosts.map { host in
            Item(title: L("block_domain_x", host.hasPrefix("www.") ? String(host.dropFirst(4)) : host), icon: "xmark.shield") { [weak self] in
                self?.addMyFilter(MyFilterRules.domain(host))
            }
        }
        if let rule = link.flatMap({ MyFilterRules.link($0.absoluteString) }) {
            items.append(Item(title: L("block_link"), icon: "xmark.shield") { [weak self] in self?.addMyFilter(rule) })
        }
        return items
    }

    private func addMyFilter(_ rule: String) {
        MyFilters.add(rule, message: L("added_to_my_filters"), snack: snack) { [weak self] in self?.myFiltersChanged?() }
    }

    private func linkItems(_ tab: Tab, _ href: URL, text: String?, image: Bool) -> [Item] {
        let web = Self.isWeb(href) ? href : nil
        var items: [Item] = []
        if let web {
            items.append(Item(title: L(tab.incognito ? "open_in_new_incognito_tab" : "open_in_new_tab"),
                              icon: "plus.square.on.square") { [weak self] in self?.openBehind(tab, web) })
            items.append(Item(title: L("open_in_new_tab_in_group"), icon: "square.stack") { [weak self] in self?.openInGroup(tab, web) })
            if !tab.incognito {
                items.append(Item(title: L("read_later"), icon: "eyeglasses") { [weak self] in self?.readLater(web, title: text) })
                items.append(Item(title: L("open_in_incognito_tab"), icon: "theatermasks") { [weak self] in
                    self?.browser.newTab(url: web.absoluteString, incognito: true)
                })
            }
        }
        let address = href.absoluteString
        let copied = address.hasPrefix("mailto:") ? String(address.dropFirst(7))
            : address.hasPrefix("tel:") ? String(address.dropFirst(4)) : address
        items.append(Item(title: L("copy_link_address"), icon: "link") { [weak self] in self?.copy(CtCore.cleanLink(copied), done: "link_copied") })
        if let text, !image {
            items.append(Item(title: L("copy_link_text"), icon: "doc.on.doc") { [weak self] in self?.copy(text, done: "text_copied") })
        }
        if let web {
            items.append(Item(title: L("download_link"), icon: "arrow.down.circle") { [weak self] in self?.download(tab, web) })
            items.append(Item(title: L("share_link"), icon: "square.and.arrow.up") { [weak self] in self?.share([URL(string: CtCore.cleanLink(web.absoluteString)) ?? web]) })
        }
        return items
    }

    private func imageItems(_ tab: Tab, _ src: String, waits: Bool) -> [Item]? {
        guard let url = URL(string: src) else { return nil }
        let fetchable = Self.isWeb(url)
        var items: [Item] = []
        if fetchable, waits, browser.webViews.savesData(on: URL(string: tab.url)) {
            items.append(Item(title: L("load_image"), icon: "photo.badge.arrow.down") { [weak self] in self?.browser.webViews.showImage(src, on: tab) })
        }
        if fetchable {
            items.append(Item(title: L("open_image_in_new_tab"), icon: "photo") { [weak self] in self?.openBehind(tab, url) })
        }
        if fetchable || url.scheme?.lowercased() == "data" {
            items.append(Item(title: L("download_image"), icon: "arrow.down.circle") { [weak self] in self?.download(tab, url) })
        }
        if fetchable {
            items.append(Item(title: L("copy_image"), icon: "doc.on.doc") { [weak self] in self?.copyImage(tab, url) })
            items.append(Item(title: L("share_image"), icon: "square.and.arrow.up") { [weak self] in self?.shareImage(tab, url) })
            if let search = Self.imageSearch(src, engine: AppSettings.string("search_engine")) {
                items.append(Item(title: L("search_image_with_x", search.label), icon: "photo.badge.magnifyingglass") { [weak self] in
                    if let target = URL(string: search.url) { self?.openBehind(tab, target) }
                })
            }
        }
        return items
    }

    /// Reverse image search for the engines that take an image address (Android `imageSearch`).
    static func imageSearch(_ src: String, engine: String) -> (label: String, url: String)? {
        var allowed = CharacterSet.alphanumerics
        allowed.insert(charactersIn: "-._~")
        guard let q = src.addingPercentEncoding(withAllowedCharacters: allowed) else { return nil }
        return switch engine {
        case "google": ("Google", "https://lens.google.com/uploadbyurl?url=\(q)")
        case "bing": ("Bing", "https://www.bing.com/images/search?view=detailv2&iss=sbi&q=imgurl:\(q)")
        default: nil
        }
    }

    private static func isWeb(_ url: URL) -> Bool {
        let scheme = url.scheme?.lowercased()
        return scheme == "http" || scheme == "https"
    }

    // MARK: Actions

    /// A new tab behind this one, as Chrome does; the snack switches to it.
    private func openBehind(_ tab: Tab, _ url: URL) {
        let opened = browser.newTab(url: url.absoluteString, incognito: tab.incognito, parent: tab, activate: false)
        snack(L(tab.incognito ? "opened_in_new_incognito_tab" : "opened_in_new_tab"), L("switch_to_tab")) { [weak self] in
            self?.browser.activate(opened)
        }
    }

    /// A new tab behind this one in this tab's group; the group is made when there is none.
    private func openInGroup(_ tab: Tab, _ url: URL) {
        let group = browser.store.group(id: tab.groupId) ?? browser.store.newGroup(for: tab)
        let opened = browser.newTab(url: url.absoluteString, incognito: tab.incognito, parent: tab, activate: false, group: group)
        snack(L("opened_in_group"), L("switch_to_tab")) { [weak self] in
            self?.browser.activate(opened)
        }
    }

    /// Android `addToReadingList`: a page already bookmarked stays where it is.
    private func readLater(_ url: URL, title: String?) {
        let address = url.absoluteString
        if (try? CtCore.call("bookmarks.isBookmarked", ["url": address]) as? Bool) == true {
            return snack(L("already_bookmarked"), nil, nil)
        }
        let name = String((title ?? "").trimmingCharacters(in: .whitespacesAndNewlines).prefix(300))
        guard BookmarkNode(try? CtCore.call("bookmarks.addToReadingList", ["url": address, "title": name.isEmpty ? address : name])) != nil
        else { return snack(L("could_not_add_to_reading_list"), nil, nil) }
        snack(L("added_to_reading_list"), showReadingList == nil ? nil : L("view"), showReadingList)
    }

    private func copy(_ text: String, done: String) {
        UIPasteboard.general.string = text
        snack(L(done), nil, nil)
    }

    /// Through WebKit, with the tab's cookies, into the Downloads flow (`DownloadManager.take`).
    private func download(_ tab: Tab, _ url: URL) {
        guard let web = tab.web else { return }
        web.startDownload(using: URLRequest(url: url)) { [weak self] download in
            self?.browser.tab(tab, didStart: download)
        }
    }

    private func share(_ items: [Any]) {
        present(UIActivityViewController(activityItems: items, applicationActivities: nil))
    }

    private func copyImage(_ tab: Tab, _ url: URL) {
        fetchImage(tab, url) { [weak self] data, type in
            UIPasteboard.general.setData(data, forPasteboardType: type.identifier)
            self?.snack(L("image_copied"), nil, nil)
        }
    }

    private func shareImage(_ tab: Tab, _ url: URL) {
        fetchImage(tab, url) { [weak self] data, type in
            guard let file = Self.shareFile(data, type: type) else {
                self?.snack(L("the_image_could_not_be_loaded"), nil, nil)
                return
            }
            self?.share([file])
        }
    }

    /// The image again, at most 10 MB, with the page as referrer. A `WKDownload` of the tab's web
    /// view: the tab's cookies (incognito ones in incognito), the Secure DNS proxy when on, and
    /// WebKit's rules for http. Only images: the type comes from the bytes.
    private func fetchImage(_ tab: Tab, _ url: URL, then: @escaping (Data, UTType) -> Void) {
        guard let web = tab.web else { return snack(L("the_image_could_not_be_loaded"), nil, nil) }
        var request = URLRequest(url: url)
        if tab.url.hasPrefix("http") { request.setValue(tab.url, forHTTPHeaderField: "Referer") }
        let fetch = ImageFetch(limit: Self.maxImageBytes)
        fetches.append(fetch)
        fetch.done = { [weak self, weak fetch] data in
            guard let self else { return }
            self.fetches.removeAll { $0 === fetch }
            guard let data, let type = Self.imageType(data) else { return self.snack(L("the_image_could_not_be_loaded"), nil, nil) }
            then(data, type)
        }
        web.startDownload(using: request) { download in fetch.start(download) }
    }

    /// The image's type from its bytes; nil for anything that is not an image.
    static func imageType(_ data: Data) -> UTType? {
        guard let source = CGImageSourceCreateWithData(data as CFData, nil), CGImageSourceGetCount(source) > 0,
              let id = CGImageSourceGetType(source) as String? else { return nil }
        return UTType(id)
    }

    /// A file other apps may read, in tmp/share; files there older than a day go first.
    private static func shareFile(_ data: Data, type: UTType) -> URL? {
        let dir = FileManager.default.temporaryDirectory.appending(path: "share", directoryHint: .isDirectory)
        let fm = FileManager.default
        try? fm.createDirectory(at: dir, withIntermediateDirectories: true)
        let dayAgo = Date().addingTimeInterval(-86_400)
        for old in (try? fm.contentsOfDirectory(at: dir, includingPropertiesForKeys: [.contentModificationDateKey])) ?? []
        where ((try? old.resourceValues(forKeys: [.contentModificationDateKey]))?.contentModificationDate ?? .distantPast) < dayAgo {
            try? fm.removeItem(at: old)
        }
        let file = dir.appending(path: "image-\(Int(Date().timeIntervalSince1970 * 1000)).\(type.preferredFilenameExtension ?? "img")")
        return (try? data.write(to: file)) == nil ? nil : file
    }
}

/// One image fetch through a `WKDownload` into a temporary file, read back and deleted.
@MainActor
private final class ImageFetch: NSObject, WKDownloadDelegate {
    var done: ((Data?) -> Void)?
    private let limit: Int64
    private var file: URL?
    private var progress: NSKeyValueObservation?
    private var finished = false

    init(limit: Int64) {
        self.limit = limit
    }

    func start(_ download: WKDownload) {
        download.delegate = self
        let limit = limit
        progress = download.progress.observe(\.completedUnitCount) { [weak self, weak download] p, _ in
            guard p.completedUnitCount > limit else { return }
            Task { @MainActor in
                download?.cancel { _ in }
                self?.finish(nil)
            }
        }
    }

    func download(_ download: WKDownload, decideDestinationUsing response: URLResponse,
                  suggestedFilename: String) async -> URL? {
        if let http = response as? HTTPURLResponse, http.statusCode != 200 { finish(nil); return nil }
        if response.expectedContentLength > limit { finish(nil); return nil }
        let url = FileManager.default.temporaryDirectory.appending(path: "ct-image-\(UUID().uuidString)")
        file = url
        return url
    }

    func downloadDidFinish(_ download: WKDownload) {
        let data = file.flatMap { try? Data(contentsOf: $0) }
        finish(data.flatMap { Int64($0.count) <= limit && !$0.isEmpty ? $0 : nil })
    }

    func download(_ download: WKDownload, didFailWithError error: Error, resumeData: Data?) {
        finish(nil)
    }

    private func finish(_ data: Data?) {
        guard !finished else { return }
        finished = true
        progress = nil
        if let file { try? FileManager.default.removeItem(at: file) }
        done?(data)
    }
}
