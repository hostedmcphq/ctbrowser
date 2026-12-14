import UIKit
import WebKit

/// One tab (docs/09 §2.1). `web` is nil while the tab is frozen or not opened since startup.
@MainActor
final class Tab {
    let id: String
    /// `RequestInfo.tab_id` for the adblock counters; not stored.
    let runtimeId: Int32
    let incognito: Bool
    var desktop = false
    /// The person flipped Desktop site on this tab: it wins over the site's user agent.
    var desktopChosen = false
    /// "" shows the new tab page.
    var url: String
    var title: String
    /// The tab that opened this one (`window.open`, a link with target): closing returns there.
    var parentId: String?
    /// Its tab group (docs/09 §11.1); nil outside any group.
    var groupId: String?
    /// Grows with every activation; orders tabs by last use (Date can tie within a microsecond).
    var lastActiveAt: UInt64 = 0
    var web: WKWebView?
    /// `WKWebView.interactionState` of a frozen tab: its back and forward list comes back with it.
    var interactionState: Any?
    var thumbnail: UIImage?
    /// A page the filters block, shown as the blocked page (docs/09 §3.4).
    var blockedPage: String?
    /// A page that did not load, whose certificate failed or that came back empty with an error
    /// status, shown as the status page (§3.1 of docs/decisions/2026-12-05-minggu25-26-ios-fitur-halaman.md,
    /// docs/decisions/2026-12-05-halaman-status.md).
    var error: PageError?
    /// The page did not load because the phone had no network when it failed (`PageProblem.offline`).
    var errorOffline = false
    /// The page's certificate failed and the person went on anyway: the bar says not secure.
    var certificateBypassed = false
    /// HTTPS-first: the http:// address whose https:// form is loading now (§3.10).
    var httpsTry: String?
    /// A saved page from Downloads, shown without its scripts (§3.6).
    var offlineCopy = false
    /// Readability thinks the page is an article (the simplified view button, §3.5).
    var readerable = false
    /// The new tab page is shown over a page that is still in `web` (Back from the first page).
    var showsNewTabPage = false
    var blocked = 0
    var trackers = 0
    /// Counts main-frame navigations: a shield batch of an older page is dropped.
    var generation = 0
    var progress = 1.0
    /// `history.recordVisit` transition of the page being loaded.
    var transition = "Link"

    private static var nextRuntimeId: Int32 = 1
    private static var clock: UInt64 = 0

    /// The next activation stamp.
    static func tick() -> UInt64 {
        clock += 1
        return clock
    }

    init(id: String = UUID().uuidString.lowercased(), url: String, title: String = "", incognito: Bool) {
        self.id = id
        self.url = url
        self.title = title
        self.incognito = incognito
        runtimeId = Self.nextRuntimeId
        Self.nextRuntimeId &+= 1
    }

    var isLive: Bool { web != nil }

    /// The new tab page, rather than a web page, is what the tab shows.
    var isNewTabPage: Bool { url.isEmpty || showsNewTabPage }
}
