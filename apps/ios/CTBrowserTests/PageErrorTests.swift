import WebKit
import XCTest
@testable import CTBrowser

/// Pages that do not load and certificates that do not check out
/// (docs/decisions/2026-12-05-minggu25-26-ios-fitur-halaman.md §3.1), on the status page of
/// docs/decisions/2026-12-05-halaman-status.md: each failure in its own words, the code under them.
@MainActor
final class PageErrorTests: XCTestCase {
    private var plain: LocalServer!
    private var tls: LocalServer!
    private let dns = SecureDns.shared

    override func setUp() async throws {
        try TestCore.start()
        try Harness.useList("! nothing\n")
        let page = LocalServer.Response.text("<title>Page</title>page", type: "text/html")
        var own404 = LocalServer.Response.text("<title>Lost</title>The site's own page", type: "text/html")
        own404.status = 404
        plain = try LocalServer(routes: [
            "/page.html": page,
            "/": .text("<title>Home</title>home", type: "text/html"),
            "/empty": LocalServer.Response(status: 404, type: "text/html"),
            "/own-404": own404,
        ])
        tls = try LocalServer(routes: ["/page.html": page], tls: true)
    }

    override func tearDown() async throws {
        plain.stop()
        tls.stop()
        AppSettings.set("secure_dns_strict", false)
        AppSettings.set("secure_dns", "off")
        dns.apply(choice: "off", strict: false)
        dns.makeResolver = { DohClient(urls: $0) }
    }

    private func screen() -> BrowserViewController {
        let vc = BrowserViewController(autoUpdate: false, restoreSession: false)
        vc.loadViewIfNeeded()
        return vc
    }

    private func failed(_ vc: BrowserViewController, _ url: String) async throws -> Tab {
        vc.browser.open(url)
        let tab = try XCTUnwrap(vc.browser.active)
        try await waitUntil(20) { tab.error != nil }
        return tab
    }

    /// Secure DNS is on by default, but nobody looks up "localhost" or an address.
    func testClosedPortIsNotALookupFailure() async throws {
        dns.makeResolver = { _ in FakeResolver([:]) }
        dns.apply(choice: "cloudflare", strict: false)
        try await waitUntil(10) { dns.ready && dns.active }
        let gone = try LocalServer(routes: [:])
        gone.stop()
        for host in ["localhost", "127.0.0.1"] {
            let vc = screen()
            let tab = try await failed(vc, "http://\(host):\(gone.port)/")
            guard case .network(_, _, let lookup, _) = tab.error else { return XCTFail("\(String(describing: tab.error))") }
            XCTAssertFalse(lookup, host)
        }
    }

    func testClosedPortOffersTryAgain() async throws {
        AppSettings.set("secure_dns", "off")
        dns.apply(choice: "off", strict: false)
        // A port nothing listens on any more (port 1 is one WebKit refuses to use: "did not load").
        let gone = try LocalServer(routes: [:])
        let address = "http://localhost:\(gone.port)/"
        gone.stop()
        let vc = screen()
        let tab = try await failed(vc, address)
        guard case .network(let url, _, let lookup, _) = tab.error else { return XCTFail("\(String(describing: tab.error))") }
        XCTAssertEqual(url, address)
        XCTAssertFalse(lookup)
        XCTAssertFalse(vc.errorView.isHidden)
        XCTAssertEqual(vc.errorView.titleText, L("x_refused_to_connect", "localhost"))
        XCTAssertEqual(vc.errorView.codeText, "NSURLErrorDomain -1004")
        XCTAssertEqual(vc.errorView.buttonTitles, [L("try_again")])
        XCTAssertEqual(tab.url, address, "the address bar keeps the page that failed")
    }

    func testSelfSignedCertificateWarnsThenContinues() async throws {
        let vc = screen()
        let address = "https://localhost:\(tls.port)/page.html"
        let tab = try await failed(vc, address)
        XCTAssertEqual(tab.error, .certificate(url: address, host: "localhost", reason: L("is_not_from_a_trusted_authority")))
        XCTAssertEqual(vc.errorView.titleText, L("your_connection_is_not_private"))
        XCTAssertEqual(vc.errorView.buttonTitles, [L("go_back"), L("continue_to_x_anyway", "localhost")])
        vc.errorView.tapSecondary()
        try await waitUntil(20) { tab.web?.title == "Page" }
        XCTAssertNil(tab.error)
        XCTAssertTrue(vc.errorView.isHidden)
        XCTAssertTrue(tab.certificateBypassed)
        XCTAssertEqual(vc.topBar.connectionLabel, L("connection_is_not_secure"))
    }

    func testGoBackFromCertificateWarning() async throws {
        let vc = screen()
        let first = "http://localhost:\(plain.port)/page.html"
        vc.browser.open(first)
        let tab = try XCTUnwrap(vc.browser.active)
        try await waitUntil(20) { tab.web?.title == "Page" }
        _ = try await failed(vc, "https://localhost:\(tls.port)/page.html")
        vc.errorView.tapPrimary()
        XCTAssertNil(tab.error)
        XCTAssertTrue(vc.errorView.isHidden)
        XCTAssertEqual(tab.url, first)
    }

    func testDnsFailureOffersSecureDns() async throws {
        let vc = screen()
        let tab = try await failed(vc, "https://ct-missing.invalid/")
        XCTAssertEqual(vc.errorView.titleText, L("can_t_find_x", "ct-missing.invalid"))
        XCTAssertEqual(vc.errorView.buttonTitles, [L("try_again"), L("turn_on_secure_dns")])
        dns.makeResolver = { _ in FakeResolver([:]) }
        vc.errorView.tapSecondary()
        XCTAssertEqual(AppSettings.string("secure_dns"), "cloudflare")
        XCTAssertTrue(dns.active || !dns.ready)
        _ = tab
    }

    /// Secure DNS is on by default: a name no DNS knows is a missing site, not a failure of Secure DNS.
    func testMissingSiteWithSecureDnsIsNotFound() async throws {
        try await secureDns([:])
        let vc = screen()
        let tab = try await failed(vc, "https://ct-missing.invalid/")
        XCTAssertEqual(vc.errorView.titleText, L("can_t_find_x", "ct-missing.invalid"))
        XCTAssertNotEqual(vc.errorView.bodyText, L("secure_dns_couldn_t_look_up_this_site"))
        XCTAssertEqual(vc.errorView.codeText, "NSURLErrorDomain \(NSURLErrorCannotFindHost)")
        XCTAssertEqual(vc.errorView.buttonTitles, [L("try_again")], "Secure DNS is already on")
        XCTAssertEqual(tab.url, "https://ct-missing.invalid/")
    }

    /// The name has an address and nobody answers there: the lookup worked.
    func testDeadSiteWithSecureDnsIsNotALookupFailure() async throws {
        let gone = try LocalServer(routes: [:])
        gone.stop()
        try await secureDns(["dead.example": ["127.0.0.1"]])
        let vc = screen()
        let tab = try await failed(vc, "https://dead.example:\(gone.port)/")
        guard case .network(_, _, let lookup, _) = tab.error else { return XCTFail("\(String(describing: tab.error))") }
        XCTAssertFalse(lookup)
        XCTAssertEqual(vc.errorView.titleText, L("x_refused_to_connect", "dead.example"))
    }

    /// A missing name says nothing about https (Android and desktop do the same).
    func testMissingSiteIsNotASiteWithoutHttps() async throws {
        for on in [false, true] {
            if on { try await secureDns([:]) }
            let vc = screen()
            let tab = try XCTUnwrap(vc.browser.active)
            let original = URL(string: "http://ct-missing.invalid/")!
            vc.browser.loadTryingHttps(original: original, https: URL(string: "https://ct-missing.invalid/")!, in: tab)
            try await waitUntil(20) { tab.error != nil }
            XCTAssertEqual(vc.errorView.titleText, L("can_t_find_x", "ct-missing.invalid"), "Secure DNS \(on)")
        }
    }

    /// The warning is for the page itself: a picture or a frame with a wrong certificate only fails.
    func testCertificateOfSomethingInThePageLeavesThePage() async throws {
        let bad = "https://127.0.0.1:\(tls.port)/page.html"
        let html = LocalServer.Response.text("""
            <title>Wait</title><iframe src="\(bad)"></iframe>
            <script>fetch('\(bad)', { mode: 'no-cors' }).then(() => document.title = 'answered', () => document.title = 'failed')</script>
            """, type: "text/html")
        let server = try LocalServer(routes: ["/": html])
        defer { server.stop() }
        let vc = screen()
        vc.browser.open("http://127.0.0.1:\(server.port)/")
        let tab = try XCTUnwrap(vc.browser.active)
        try await waitUntil(20) { tab.web?.title == "failed" }
        try await Task.sleep(for: .milliseconds(500))
        XCTAssertNil(tab.error)
        XCTAssertTrue(vc.errorView.isHidden)
    }

    private func secureDns(_ names: [String: [String]]) async throws {
        dns.makeResolver = { _ in FakeResolver(names) }
        AppSettings.set("secure_dns", "off")
        AppSettings.set("secure_dns", "cloudflare")
        try await waitUntil(10) { self.dns.ready && self.dns.active }
    }

    func testStrictLookupFailure() async throws {
        dns.makeResolver = { _ in FakeResolver([:]) }
        AppSettings.set("secure_dns_strict", true)
        AppSettings.set("secure_dns", "cloudflare")
        try await waitUntil(10) { self.dns.ready && self.dns.active }
        let vc = screen()
        let tab = try await failed(vc, "https://bi-dns.example/")
        guard case .network(_, _, let lookup, _) = tab.error else { return XCTFail("\(String(describing: tab.error))") }
        XCTAssertTrue(lookup)
        XCTAssertEqual(vc.errorView.bodyText, L("secure_dns_couldn_t_look_up_this_site"))
        XCTAssertEqual(vc.errorView.buttonTitles, [L("try_again")])
    }

    /// An empty 404 gets the status page and the way to the site's home.
    func testEmptyNotFoundOffersTheSitesHome() async throws {
        let vc = screen()
        let tab = try await failed(vc, "http://localhost:\(plain.port)/empty")
        XCTAssertEqual(tab.error, .http(url: "http://localhost:\(plain.port)/empty", status: 404))
        XCTAssertEqual(vc.errorView.titleText, L("page_not_found"))
        XCTAssertEqual(vc.errorView.codeText, "HTTP 404")
        XCTAssertEqual(vc.errorView.buttonTitles, [L("go_to_x", "localhost"), L("go_back")])
        vc.errorView.tapPrimary()
        try await waitUntil(20) { tab.web?.title == "Home" }
        XCTAssertNil(tab.error)
        XCTAssertTrue(vc.errorView.isHidden)
    }

    /// A 404 with a page of its own shows that page.
    func testSitesOwnNotFoundPageShows() async throws {
        let vc = screen()
        vc.browser.open("http://localhost:\(plain.port)/own-404")
        let tab = try XCTUnwrap(vc.browser.active)
        try await waitUntil(20) { tab.web?.title == "Lost" && tab.web?.isLoading == false }
        try await Task.sleep(for: .milliseconds(500))  // the empty-page check runs after the load
        XCTAssertNil(tab.error)
        XCTAssertTrue(vc.errorView.isHidden)
    }

    /// The offline page loads again once, when a working network comes back after there was none.
    func testOnlineWatchFiresOnceWhenTheNetworkComesBack() {
        var runs = 0
        let offline = OnlineWatch(satisfied: false) { runs += 1 }
        offline.update(satisfied: false)
        XCTAssertEqual(runs, 0)
        offline.update(satisfied: true)
        offline.update(satisfied: false)
        offline.update(satisfied: true)
        XCTAssertEqual(runs, 1, "once")

        runs = 0
        let up = OnlineWatch(satisfied: true) { runs += 1 }
        up.update(satisfied: true)
        XCTAssertEqual(runs, 0, "a network that was already there reloads nothing")
        up.update(satisfied: false)
        up.update(satisfied: true)
        XCTAssertEqual(runs, 1)

        runs = 0
        let stopped = OnlineWatch(satisfied: false) { runs += 1 }
        stopped.stop()
        stopped.update(satisfied: true)
        XCTAssertEqual(runs, 0)
    }

    /// "Go to <host>" leads to the site's home: same scheme, host and port; none when already there.
    func testHomeOfAnAddress() {
        XCTAssertEqual(PageErrorView.home("https://www.example.com/a/b?c=1"), "https://www.example.com/")
        XCTAssertEqual(PageErrorView.home("http://localhost:8080/missing"), "http://localhost:8080/")
        XCTAssertEqual(PageErrorView.home("http://[::1]:8080/missing"), "http://[::1]:8080/")
        XCTAssertEqual(PageErrorView.home("https://example.com/?q=1"), "https://example.com/")
        XCTAssertNil(PageErrorView.home("https://example.com/"))
        XCTAssertNil(PageErrorView.home("https://example.com"))
        XCTAssertNil(PageErrorView.home("file:///tmp/a.html"))
        XCTAssertEqual(PageErrorView.host("https://www.example.com/a"), "example.com")
    }

    func testProblemKinds() {
        func kind(_ code: Int, lookup: Bool = false) -> PageProblem { PageProblem.of(.network(url: "https://a.example/", code: code, lookup: lookup)) }
        XCTAssertEqual(kind(NSURLErrorNotConnectedToInternet), .offline)
        XCTAssertEqual(kind(NSURLErrorDataNotAllowed), .offline)
        XCTAssertEqual(kind(NSURLErrorCannotFindHost), .notFound)
        XCTAssertEqual(kind(NSURLErrorTimedOut), .timedOut)
        XCTAssertEqual(kind(NSURLErrorCannotConnectToHost), .refused)
        XCTAssertEqual(kind(NSURLErrorHTTPTooManyRedirects), .redirects)
        XCTAssertEqual(kind(NSURLErrorCannotFindHost, lookup: true), .secureDns)
        XCTAssertEqual(kind(NSURLErrorBadURL), .other)
        XCTAssertEqual(PageProblem.of(.http(url: "https://a.example/x", status: 410)), .httpNotFound)
        XCTAssertEqual(PageProblem.of(.http(url: "https://a.example/x", status: 503)), .httpServer)
        XCTAssertEqual(PageProblem.of(.http(url: "https://a.example/x", status: 403)), .httpOther)
        XCTAssertTrue(PageProblem.offline(.network(url: "https://a.example/", code: NSURLErrorCannotFindHost, lookup: false), anyNetwork: false))
        XCTAssertFalse(PageProblem.offline(.network(url: "https://a.example/", code: NSURLErrorCannotFindHost, lookup: false), anyNetwork: true))
        XCTAssertFalse(PageProblem.offline(.http(url: "https://a.example/x", status: 404), anyNetwork: false))
    }
}
