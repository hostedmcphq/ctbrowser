import Network
import QuickLook
import UIKit
import WebKit

extension Notification.Name {
    /// A download started, moved on, finished, or left the list.
    static let ctDownloadsChanged = Notification.Name("ct.downloadsChanged")
}

/// One row of the core's downloads table (`DownloadRecord`, docs/03).
struct DownloadItem {
    let id: Int64
    let url: String
    var fileName: String
    let mime: String?
    let total: Int64?
    let status: String
    /// The file's name in `DownloadManager.directory`: the container's path changes on updates.
    let localName: String?
    let incognito: Bool
    /// When the download started, in ms since 1970 (the core's `created_at`).
    var createdAt: Int64 = 0

    var active: Bool { status == "Pending" || status == "Running" || status == "Paused" }

    static func list(_ value: Any?) -> [DownloadItem] {
        (value as? [[String: Any]] ?? []).compactMap { o in
            guard let id = (o["id"] as? NSNumber)?.int64Value, let url = o["url"] as? String,
                  let name = o["file_name"] as? String else { return nil }
            return DownloadItem(id: id, url: url, fileName: name, mime: o["mime_type"] as? String,
                                total: (o["total_bytes"] as? NSNumber)?.int64Value, status: o["status"] as? String ?? "Failed",
                                localName: o["local_uri"] as? String, incognito: o["incognito"] as? Bool ?? false,
                                createdAt: (o["created_at"] as? NSNumber)?.int64Value ?? 0)
        }
    }
}

/// Files from pages (Android `DownloadFlow` and `DownloadGateway`, spec §3.6): WebKit's
/// `WKDownload` writes them to Documents/Downloads, which the Files app shows under
/// On My iPhone › CTBrowser. The core keeps the list. A download stops when the app stays in the
/// background longer than iOS allows (about 30 s).
@MainActor
final class DownloadManager: NSObject, WKDownloadDelegate {
    static var directory: URL { URL.documentsDirectory.appending(path: "Downloads", directoryHint: .isDirectory) }

    /// Asks with an alert; nil when nothing can show one (the suggested name is used).
    var presenter: (() -> UIViewController?)?
    /// A message over the page, with a button when `action` is given.
    var onSnack: ((_ text: String, _ action: String?, _ run: (() -> Void)?) -> Void)?
    /// Opens the Downloads screen (the snack's Show button).
    var onShowList: (() -> Void)?
    /// A saved page (`.webarchive`): opens in a new tab instead of Quick Look (§3.6).
    var onOpenOffline: ((DownloadItem) -> Void)?
    /// Android `MAX_PAGE_FILE`: a saved page over 50 MB is not kept.
    static let maxPageFile = 50 * 1_048_576
    static let webArchiveType = "application/x-webarchive"
    /// The suggested name while "Download file?" is up.
    private(set) var asking: String?

    /// `profile`: where the row is. Each profile counts its own ids, and a download goes on when
    /// the person opens another profile.
    private struct Running {
        let id: Int64
        let profile: String
        let name: String
        let download: WKDownload
    }

    private struct Waiting {
        let id: Int64
        let profile: String
        let request: URLRequest
        let store: WKWebsiteDataStore
        let incognito: Bool
    }

    private var running: [ObjectIdentifier: Running] = [:]
    private var sourceOf: [ObjectIdentifier: (profile: String, incognito: Bool)] = [:]
    /// A download that waited for Wi-Fi keeps its row when it starts again.
    private var resumed: [ObjectIdentifier: Int64] = [:]
    private var waiting: [Waiting] = []
    /// Hidden web views that start waiting downloads, with the cookies of their store.
    private var starters: [WKWebView] = []
    private var pendingAnswer: CheckedContinuation<String?, Never>?
    private var ticker: Timer?
    private var background: UIBackgroundTaskIdentifier = .invalid
    private let monitor = NWPathMonitor()
    private var expensive = false
    private var preview: PreviewSource?

    override init() {
        super.init()
        monitor.pathUpdateHandler = { [weak self] path in
            let costly = path.isExpensive
            Task { @MainActor in self?.networkChanged(expensive: costly) }
        }
        monitor.start(queue: .main)
        profileOpened()
    }

    deinit {
        monitor.cancel()
    }

    private static var staleForgotten: Set<String> = []
    private var profile: String { Profiles.shared.active.id }

    /// Downloads that were running or waiting for Wi-Fi when the app last ended cannot go on:
    /// once per profile and run, when it first opens.
    func profileOpened() {
        guard Self.staleForgotten.insert(profile).inserted else { return }
        for item in all() where item.active {
            update(item.id, of: profile, "Failed")
        }
    }

    /// `profile` is about to be deleted: what it still downloads stops.
    func profileGoes(_ profile: String) {
        waiting.removeAll { $0.profile == profile }
        for r in running.values where r.profile == profile { cancel(r) }
    }

    // MARK: List

    func all() -> [DownloadItem] { all(of: profile) }

    func all(of profile: String) -> [DownloadItem] {
        DownloadItem.list(try? CtCore.call("downloads.listDownloads", ["profile": profile]))
    }

    /// Bytes so far and the size, for a running download.
    func progress(of id: Int64) -> (received: Int64, total: Int64?)? {
        guard let r = running.values.first(where: { $0.id == id && $0.profile == profile }) else { return nil }
        let p = r.download.progress
        return (max(p.completedUnitCount, 0), p.totalUnitCount > 0 ? p.totalUnitCount : nil)
    }

    func file(of item: DownloadItem) -> URL? {
        item.localName.map { Self.directory.appending(path: $0) }
    }

    // MARK: Start

    /// A page's file: WebKit hands it over after `.download`.
    func take(_ download: WKDownload, incognito: Bool) {
        take(download, of: profile, incognito: incognito)
    }

    private func take(_ download: WKDownload, of profile: String, incognito: Bool) {
        download.delegate = self
        sourceOf[ObjectIdentifier(download)] = (profile, incognito)
    }

    func download(_ download: WKDownload, decideDestinationUsing response: URLResponse,
                  suggestedFilename: String) async -> URL? {
        let key = ObjectIdentifier(download)
        let (profile, incognito) = sourceOf[key] ?? (self.profile, false)
        let url = download.originalRequest?.url?.absoluteString ?? response.url?.absoluteString ?? ""
        let length = response.expectedContentLength
        let id: Int64
        let name: String
        if let again = resumed.removeValue(forKey: key), let item = all(of: profile).first(where: { $0.id == again }) {
            id = again
            name = Self.unique(item.fileName, taken: reserved)
            if name != item.fileName { _ = try? CtCore.call("downloads.renameDownload", ["id": id, "file_name": name, "profile": profile]) }
        } else {
            let suggested = Self.suggestName(url: url, suggested: suggestedFilename, response: response)
            let mustAsk = AppSettings.bool("download_ask") || incognito
            guard let typed = mustAsk ? await ask(suggested, url: url, length: length, incognito: incognito) : suggested
            else { return nil }
            name = Self.unique(Self.clean(typed, fallback: suggested), taken: reserved)
            guard let record = try? CtCore.call("downloads.createDownload", [
                "url": url, "file_name": name, "mime": response.mimeType.map { $0 as Any } ?? NSNull(),
                "system_id": NSNull(), "incognito": incognito, "profile": profile,
            ]) as? [String: Any], let made = (record["id"] as? NSNumber)?.int64Value else {
                onSnack?(L("the_download_could_not_start"), nil, nil)
                return nil
            }
            id = made
        }
        if waitsForWifi(length) {
            // Started again by `networkChanged` once the network is not metered.
            if let request = download.originalRequest, let store = download.webView?.configuration.websiteDataStore {
                waiting.append(Waiting(id: id, profile: profile, request: request, store: store, incognito: incognito))
            }
            update(id, of: profile, "Paused", total: length > 0 ? length : nil)
            onSnack?(L("x_downloads_on_wi_fi", name), L("show"), { [weak self] in self?.onShowList?() })
            changed()
            return nil
        }
        try? FileManager.default.createDirectory(at: Self.directory, withIntermediateDirectories: true)
        running[key] = Running(id: id, profile: profile, name: name, download: download)
        update(id, of: profile, "Running", total: length > 0 ? length : nil, localName: name)
        onSnack?(L("downloading_x", name), L("show"), { [weak self] in self?.onShowList?() })
        keepGoing()
        changed()
        return Self.directory.appending(path: name)
    }

    /// Settings › Downloads › Large files wait for Wi-Fi: a known size over the limit, on a
    /// metered network (cellular, a phone's hotspot).
    private func waitsForWifi(_ length: Int64) -> Bool {
        let mb = AppSettings.int("download_wifi_only_mb")
        return mb > 0 && length >= Int64(mb) * 1_000_000 && expensive
    }

    private func networkChanged(expensive: Bool) {
        self.expensive = expensive
        guard !expensive, !waiting.isEmpty else { return }
        let ready = waiting
        waiting = []
        for w in ready {
            let config = WKWebViewConfiguration()
            config.websiteDataStore = w.store
            let web = WKWebView(frame: .zero, configuration: config)
            starters.append(web)
            web.startDownload(using: w.request) { [weak self] download in
                guard let self else { return }
                self.resumed[ObjectIdentifier(download)] = w.id
                self.take(download, of: w.profile, incognito: w.incognito)
            }
        }
    }

    // MARK: Asking

    /// One question at a time: another download, a page or the app may be asking already.
    private func ask(_ suggested: String, url: String, length: Int64, incognito: Bool) async -> String? {
        while asking != nil || presenter?().map(Self.isFree) == false { try? await Task.sleep(for: .milliseconds(100)) }
        guard let presenter = presenter?() else { return suggested }
        let host = Browser.site(of: url) ?? ""
        let detail = [length > 0 ? Self.size(length) : nil, host.isEmpty ? nil : host].compactMap { $0 }.joined(separator: ", ")
        let sheet = Sheet(incognito: incognito)
        sheet.heading(L("download_file"))
        sheet.message(detail.isEmpty ? L("size_unknown") : detail)
        if incognito { sheet.message(L("files_downloaded_in_incognito_are_saved")) }
        let name = sheet.field(suggested, placeholder: L("file_name"))
        name.autocorrectionType = .no
        sheet.onClose = { [weak self] in self?.resolve(nil) }
        sheet.actions(L("download"), onCancel: { [weak self] in self?.resolve(nil) }) { [weak self] in self?.resolve(name.text ?? suggested) }
        asking = suggested
        presenter.present(sheet, animated: true)
        return await withCheckedContinuation { pendingAnswer = $0 }
    }

    private func resolve(_ name: String?) {
        asking = nil
        let waiting = pendingAnswer
        pendingAnswer = nil
        waiting?.resume(returning: name)
    }

    /// The top screen that can show a sheet or a preview.
    static func top(of root: UIViewController?) -> UIViewController? {
        var top = root
        while let next = top?.presentedViewController, !next.isQuestion { top = next }
        return top
    }

    /// Nothing is over `top`, and it is not on its way out: a sheet can come up over it.
    static func isFree(_ top: UIViewController) -> Bool { top.presentedViewController == nil && !top.isBeingDismissed }

    // MARK: Progress

    func downloadDidFinish(_ download: WKDownload) {
        let key = ObjectIdentifier(download)
        guard let r = running.removeValue(forKey: key) else { return }
        sourceOf[key] = nil
        let total = download.progress.completedUnitCount
        update(r.id, of: r.profile, "Done", total: total > 0 ? total : nil, localName: r.name)
        onSnack?(L("downloaded_x", r.name), L("open"), { [weak self] in
            guard let self, let item = self.all(of: r.profile).first(where: { $0.id == r.id }) else { return }
            self.open(item)
        })
        finished()
    }

    func download(_ download: WKDownload, didFailWithError error: Error, resumeData: Data?) {
        let cancelled = (error as NSError).code == NSURLErrorCancelled
        guard let r = stopped(download, cancelled ? "Cancelled" : "Failed"), !cancelled else { return }
        // The list shows the open profile's downloads only.
        let here = r.profile == profile
        onSnack?(L("x_could_not_be_downloaded", r.name), here ? L("show") : nil, here ? { [weak self] in self?.onShowList?() } : nil)
    }

    /// A running download that will not finish: its row says so and the part of its file goes.
    @discardableResult
    private func stopped(_ download: WKDownload, _ status: String) -> Running? {
        let key = ObjectIdentifier(download)
        guard let r = running.removeValue(forKey: key) else { return nil }
        sourceOf[key] = nil
        update(r.id, of: r.profile, status)
        try? FileManager.default.removeItem(at: Self.directory.appending(path: r.name))
        finished()
        return r
    }

    /// WebKit tells the delegate nothing about a cancel of our own.
    private func cancel(_ r: Running) {
        r.download.cancel { [weak self] _ in self?.stopped(r.download, "Cancelled") }
    }

    func cancel(_ item: DownloadItem) {
        if let r = running.values.first(where: { $0.id == item.id && $0.profile == profile }) {
            cancel(r)
        } else {
            waiting.removeAll { $0.id == item.id && $0.profile == profile }
            update(item.id, of: profile, "Cancelled")
            changed()
        }
    }

    /// Names already given to running downloads: their files may not exist yet.
    private var reserved: Set<String> { Set(running.values.map(\.name)) }

    /// While files arrive: the list moves on, and the app asks iOS for time in the background.
    private func keepGoing() {
        if ticker == nil {
            ticker = Timer.scheduledTimer(withTimeInterval: 0.5, repeats: true) { _ in
                MainActor.assumeIsolated { NotificationCenter.default.post(name: .ctDownloadsChanged, object: nil) }
            }
        }
        if background == .invalid {
            background = UIApplication.shared.beginBackgroundTask(withName: "downloads") { [weak self] in
                MainActor.assumeIsolated { self?.endBackground() }
            }
        }
    }

    private func finished() {
        if running.isEmpty {
            ticker?.invalidate()
            ticker = nil
            endBackground()
            starters.removeAll()
        }
        changed()
    }

    private func endBackground() {
        guard background != .invalid else { return }
        UIApplication.shared.endBackgroundTask(background)
        background = .invalid
    }

    private func changed() {
        NotificationCenter.default.post(name: .ctDownloadsChanged, object: nil)
    }

    private func update(_ id: Int64, of profile: String, _ status: String, total: Int64? = nil, localName: String? = nil) {
        _ = try? CtCore.call("downloads.updateDownloadStatus", [
            "id": id, "profile": profile, "status": status, "total": total.map { $0 as Any } ?? NSNull(),
            "local_uri": localName.map { $0 as Any } ?? NSNull(),
        ])
    }

    // MARK: Saved pages (§3.6, Android `DownloadFlow.savePage`)

    /// Menu › Download page: the page as a Web Archive in Downloads, named after its title (or
    /// its domain). Nil, with a snack, when it could not be saved.
    @discardableResult
    func savePage(_ tab: Tab) async -> DownloadItem? {
        guard let web = tab.web, let url = web.url, ["http", "https"].contains(url.scheme?.lowercased() ?? "") else { return nil }
        let profile = profile // another one may open while WebKit writes the page
        let name = pageName(web, url, "webarchive")
        let data: Data? = await withCheckedContinuation { done in
            web.createWebArchiveData { result in done.resume(returning: try? result.get()) }
        }
        return keep(data, as: name, type: Self.webArchiveType, of: url, incognito: tab.incognito, in: profile)
    }

    /// Menu › Full-page screenshot: the picture as a JPEG in Downloads.
    @discardableResult
    func saveShot(_ picture: PageShot.Picture, of url: URL, as name: String) async -> DownloadItem? {
        let profile = profile
        let image = picture.image
        let data = await Task.detached(priority: .userInitiated) { UIImage(cgImage: image).jpegData(compressionQuality: 0.9) }.value
        // The name was free when the picture was begun.
        return keep(data, as: Self.unique(name, taken: reserved), type: "image/jpeg", of: url, incognito: false, in: profile,
                    notice: picture.cut ? "downloaded_x_without_its_end" : "downloaded_x")
    }

    /// A page's file is named after its title, else its site.
    func pageName(_ web: WKWebView, _ url: URL, _ type: String) -> String {
        let domain = Browser.domain(of: url.absoluteString)
        let title = String((web.title ?? "").prefix(100))
        return Self.unique(Self.clean(title, fallback: domain.isEmpty ? "page" : domain) + "." + type, taken: reserved)
    }

    /// What was made of a page, into Downloads, with a snack either way.
    private func keep(_ data: Data?, as name: String, type: String, of url: URL, incognito: Bool, in profile: String,
                      notice: String = "downloaded_x") -> DownloadItem? {
        guard let data, !data.isEmpty, data.count <= Self.maxPageFile,
              let record = try? CtCore.call("downloads.createDownload", [
                  "url": url.absoluteString, "file_name": name, "mime": type,
                  "system_id": NSNull(), "incognito": incognito, "profile": profile,
              ]) as? [String: Any], let id = (record["id"] as? NSNumber)?.int64Value
        else {
            onSnack?(L("x_could_not_be_saved", name), nil, nil)
            return nil
        }
        do {
            try FileManager.default.createDirectory(at: Self.directory, withIntermediateDirectories: true)
            try data.write(to: Self.directory.appending(path: name), options: .withoutOverwriting)
        } catch {
            update(id, of: profile, "Failed")
            changed()
            onSnack?(L("x_could_not_be_saved", name), nil, nil)
            return nil
        }
        update(id, of: profile, "Done", total: Int64(data.count), localName: name)
        changed()
        let item = all(of: profile).first { $0.id == id }
        onSnack?(L(notice, name), L("open"), { [weak self] in
            if let item { self?.open(item) }
        })
        return item
    }

    // MARK: Files

    /// Quick Look, or Share for a type it cannot show. False when the file is gone.
    @discardableResult
    func open(_ item: DownloadItem) -> Bool {
        guard let file = file(of: item), FileManager.default.fileExists(atPath: file.path) else { return false }
        if file.pathExtension.lowercased() == "webarchive", let onOpenOffline {
            onOpenOffline(item)
            return true
        }
        guard let host = presenter?() else { return false }
        if QLPreviewController.canPreview(file as NSURL) {
            let source = PreviewSource(file)
            preview = source
            let ql = QLPreviewController()
            ql.dataSource = source
            host.present(ql, animated: true)
        } else {
            share(item, from: nil)
        }
        return true
    }

    func share(_ item: DownloadItem, from view: UIView?) {
        guard let file = file(of: item), let host = presenter?() else { return }
        let sheet = UIActivityViewController(activityItems: [file], applicationActivities: nil)
        sheet.popoverPresentationController?.sourceView = view ?? host.view
        host.present(sheet, animated: true)
    }

    /// The file and its row under `name` (made unique in the folder); nil when it did not move.
    @discardableResult
    func rename(_ item: DownloadItem, to typed: String) -> String? {
        guard let from = file(of: item) else { return nil }
        let wanted = Self.clean(typed, fallback: item.fileName)
        guard wanted != item.fileName else { return wanted }
        let name = Self.unique(wanted, taken: reserved)
        do {
            try FileManager.default.moveItem(at: from, to: Self.directory.appending(path: name))
            _ = try CtCore.call("downloads.renameDownload", ["id": item.id, "file_name": name])
        } catch {
            return nil
        }
        update(item.id, of: profile, item.status, localName: name)
        changed()
        return name
    }

    /// The row, and with `withFile` the file too.
    func remove(_ item: DownloadItem, withFile: Bool) {
        if withFile, let file = file(of: item) { try? FileManager.default.removeItem(at: file) }
        _ = try? CtCore.call("downloads.deleteDownload", ["id": item.id])
        changed()
    }

    /// Rows of finished files that were deleted or moved in the Files app.
    func dropMissing() {
        for item in all() where item.status == "Done" {
            guard let file = file(of: item), !FileManager.default.fileExists(atPath: file.path) else { continue }
            _ = try? CtCore.call("downloads.deleteDownload", ["id": item.id])
        }
    }

    // MARK: Names

    /// The core's name (docs/04 §8) from WebKit's: it already read Content-Disposition and the
    /// link's `download` attribute.
    static func suggestName(url: String, suggested: String, response: URLResponse) -> String {
        var allowed = CharacterSet.alphanumerics
        allowed.insert(charactersIn: "-._~")
        let header = (response as? HTTPURLResponse)?.value(forHTTPHeaderField: "Content-Disposition")
        let disposition = suggested.isEmpty ? header
            : "attachment; filename*=UTF-8''" + (suggested.addingPercentEncoding(withAllowedCharacters: allowed) ?? suggested)
        let name = try? CtCore.call("downloads.suggestFileName", [
            "url": url, "content_disposition": disposition.map { $0 as Any } ?? NSNull(),
            "mime": response.mimeType.map { $0 as Any } ?? NSNull(),
        ]) as? String
        return name ?? (suggested.isEmpty ? "download" : suggested)
    }

    /// The same rules as the core: no path or reserved characters, at most 120 characters.
    static func clean(_ typed: String, fallback: String) -> String {
        let bad = CharacterSet(charactersIn: "/\\:*?\"<>|").union(.controlCharacters)
        let replaced = String(typed.trimmingCharacters(in: .whitespacesAndNewlines).unicodeScalars.map {
            bad.contains($0) ? "_" : Character($0)
        })
        let name = String(replaced.prefix(120)).trimmingCharacters(in: CharacterSet(charactersIn: ". "))
        return name.isEmpty ? fallback : name
    }

    /// `name`, or "name (1).ext", "name (2).ext"… when the folder has it already.
    static func unique(_ name: String, taken: Set<String> = []) -> String {
        let base = (name as NSString).deletingPathExtension
        let ext = (name as NSString).pathExtension
        var candidate = name
        var n = 1
        while taken.contains(candidate) || FileManager.default.fileExists(atPath: directory.appending(path: candidate).path) {
            candidate = ext.isEmpty ? "\(base) (\(n))" : "\(base) (\(n)).\(ext)"
            n += 1
        }
        return candidate
    }

    static func size(_ bytes: Int64) -> String {
        ByteCountFormatter.string(fromByteCount: bytes, countStyle: .file)
    }
}

/// One file for Quick Look.
@MainActor
private final class PreviewSource: NSObject, QLPreviewControllerDataSource {
    let url: URL

    init(_ url: URL) {
        self.url = url
    }

    func numberOfPreviewItems(in controller: QLPreviewController) -> Int { 1 }

    func previewController(_ controller: QLPreviewController, previewItemAt index: Int) -> QLPreviewItem {
        url as NSURL
    }
}
