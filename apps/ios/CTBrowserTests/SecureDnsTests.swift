import Network
import WebKit
import XCTest
@testable import CTBrowser

/// Secure DNS engine: DNS messages, the DoH client and the CONNECT proxy
/// (docs/decisions/2026-12-05-minggu25-26-ios-fitur-halaman.md §3.15, Android `net/SecureDns.kt`).
@MainActor
final class SecureDnsTests: XCTestCase {
    private let token = "t0k-test"

    /// 93.184.215.14 for example.com, TTL 300, the answer name as a pointer to the question.
    private static let answer: Data = {
        var d = Data([0, 0, 0x81, 0x80, 0, 1, 0, 1, 0, 0, 0, 0])
        d.append(contentsOf: [7] + Array("example".utf8) + [3] + Array("com".utf8) + [0, 0, 1, 0, 1])
        d.append(contentsOf: [0xc0, 0x0c, 0, 1, 0, 1, 0, 0, 0x01, 0x2c, 0, 4, 93, 184, 215, 14])
        return d
    }()

    func testDnsQueryBytes() {
        var expected = Data([0, 0, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0])
        expected.append(contentsOf: [7] + Array("example".utf8) + [3] + Array("com".utf8) + [0, 0, 1, 0, 1])
        XCTAssertEqual(expected.count, 29)
        XCTAssertEqual(DnsMessage.query(host: "example.com", type: 1), expected)
    }

    func testDnsAnswerWithCompressionPointer() throws {
        let v4 = try XCTUnwrap(DnsMessage.answers(Self.answer, type: 1))
        XCTAssertEqual(v4.addresses, ["93.184.215.14"])
        XCTAssertEqual(v4.ttl, 300)
        XCTAssertEqual(DnsMessage.answers(Self.answer, type: 28)?.addresses, [])
        // A cut message is not an answer, and nothing reads past its end.
        XCTAssertNil(DnsMessage.answers(Self.answer.prefix(40), type: 1))
        var servfail = Self.answer
        servfail[3] = 0x82
        XCTAssertNil(DnsMessage.answers(servfail, type: 1))
    }

    func testDohCachesPerProfile() async throws {
        let server = try LocalServer(routes: ["/dns-query": .init(type: "application/dns-message", body: Self.answer)])
        defer { server.stop() }
        let doh = DohClient(urls: [URL(string: "http://localhost:\(server.port)/dns-query")!])
        let first = await doh.lookup("example.com", incognito: false)
        XCTAssertEqual(first, ["93.184.215.14"])
        XCTAssertEqual(server.requested.count, 2, "A, then AAAA")
        _ = await doh.lookup("example.com", incognito: false)
        XCTAssertEqual(server.requested.count, 2, "cached")
        _ = await doh.lookup("example.com", incognito: true)
        XCTAssertEqual(server.requested.count, 4, "incognito has its own cache")
        doh.clearIncognito()
        _ = await doh.lookup("example.com", incognito: true)
        XCTAssertEqual(server.requested.count, 6)
        _ = await doh.lookup("example.com", incognito: false)
        XCTAssertEqual(server.requested.count, 6, "the normal cache stays")
    }

    // MARK: Proxy

    private func proxy(_ map: [String: [String]], strict: Bool = false) async throws -> (SecureDnsProxy, UInt16, FakeResolver) {
        let fake = FakeResolver(map)
        let proxy = SecureDnsProxy(token: token)
        proxy.resolver = fake
        proxy.strict = strict
        let port = try await proxy.start()
        return (proxy, port, fake)
    }

    private func auth(_ user: String, _ password: String) -> String {
        "Proxy-Authorization: Basic \(Data("\(user):\(password)".utf8).base64EncodedString())\r\n"
    }

    func testProxyAsksThenTunnels() async throws {
        let server = try LocalServer(routes: ["/page.html": .text("page")])
        defer { server.stop() }
        let (proxy, port, fake) = try await proxy(["site.test": ["127.0.0.1"]])
        defer { proxy.stop() }
        let client = try await RawClient(port: port)
        await client.send("CONNECT site.test:\(server.port) HTTP/1.1\r\nHost: site.test:\(server.port)\r\n\r\n")
        let asked = await client.readHead()
        XCTAssertTrue(asked?.hasPrefix("HTTP/1.1 407") == true, asked ?? "closed")
        XCTAssertTrue(asked?.contains("Basic realm=\"\(SecureDnsProxy.realm)\"") == true)
        await client.send("CONNECT site.test:\(server.port) HTTP/1.1\r\n" + auth("tab", token) + "\r\n")
        let open = await client.readHead()
        XCTAssertTrue(open?.hasPrefix("HTTP/1.1 200 Connection Established") == true, open ?? "closed")
        await client.send("GET /page.html HTTP/1.1\r\nHost: site.test\r\n\r\n")
        let page = await client.readToEnd()
        XCTAssertTrue(page.hasSuffix("\r\n\r\npage"), page)
        XCTAssertEqual(fake.calls.map(\.host), ["site.test"])
        XCTAssertEqual(fake.calls.map(\.incognito), [false])
    }

    func testWrongTokenClosesAfterTwoTries() async throws {
        let (proxy, port, fake) = try await proxy(["site.test": ["127.0.0.1"]])
        defer { proxy.stop() }
        let client = try await RawClient(port: port)
        for _ in 0..<3 {
            await client.send("CONNECT site.test:80 HTTP/1.1\r\n" + auth("tab", "wrong") + "\r\n")
            let head = await client.readHead()
            XCTAssertTrue(head?.hasPrefix("HTTP/1.1 407") == true, head ?? "closed")
        }
        let after = await client.readHead()
        XCTAssertNil(after, "closed after the third 407")
        XCTAssertTrue(fake.calls.isEmpty)
    }

    func testStrictWithoutAnswerIs502() async throws {
        let server = try LocalServer(routes: [:])
        defer { server.stop() }
        let (proxy, port, _) = try await proxy([:], strict: true)
        defer { proxy.stop() }
        let client = try await RawClient(port: port)
        await client.send("CONNECT localhost:\(server.port) HTTP/1.1\r\n" + auth("incognito", token) + "\r\n")
        let head = await client.readHead()
        XCTAssertTrue(head?.hasPrefix("HTTP/1.1 502") == true, head ?? "closed")
    }

    func testNotStrictFallsBackToSystemDns() async throws {
        let server = try LocalServer(routes: [:])
        defer { server.stop() }
        let (proxy, port, fake) = try await proxy([:])
        defer { proxy.stop() }
        let client = try await RawClient(port: port)
        await client.send("CONNECT localhost:\(server.port) HTTP/1.1\r\n" + auth("incognito", token) + "\r\n")
        let head = await client.readHead()
        XCTAssertTrue(head?.hasPrefix("HTTP/1.1 200") == true, head ?? "closed")
        XCTAssertEqual(fake.calls.map(\.incognito), [true])
    }

    /// 192.0.2.x (TEST-NET-1) never answers here: a dead address must not hold up a live one.
    func testDeadAddressDoesNotHoldUpALiveOne() async throws {
        let server = try LocalServer(routes: [:])
        defer { server.stop() }
        let (proxy, port, _) = try await proxy(["site.test": ["192.0.2.1", "127.0.0.1"]])
        defer { proxy.stop() }
        proxy.dialTiming = (stagger: 0.3, deadline: 10)
        let client = try await RawClient(port: port)
        let start = Date()
        await client.send("CONNECT site.test:\(server.port) HTTP/1.1\r\n" + auth("tab", token) + "\r\n")
        let head = await client.readHead()
        XCTAssertTrue(head?.hasPrefix("HTTP/1.1 200") == true, head ?? "closed")
        XCTAssertLessThan(Date().timeIntervalSince(start), 3)
    }

    func testDeadAddressesGiveUpAtTheDeadline() async throws {
        let (proxy, port, _) = try await proxy(["site.test": ["192.0.2.1", "192.0.2.2", "192.0.2.3", "192.0.2.4"]])
        defer { proxy.stop() }
        proxy.dialTiming = (stagger: 0.3, deadline: 1.5)
        let client = try await RawClient(port: port)
        let start = Date()
        await client.send("CONNECT site.test:443 HTTP/1.1\r\n" + auth("tab", token) + "\r\n")
        let head = await client.readHead()
        XCTAssertTrue(head?.hasPrefix("HTTP/1.1 504") == true, head ?? "closed")
        XCTAssertLessThan(Date().timeIntervalSince(start), 4)
    }

    func testTargetValidation() {
        XCTAssertEqual(SecureDnsProxy.target("example.com:443")?.host, "example.com")
        XCTAssertEqual(SecureDnsProxy.target("[::1]:8080")?.port, 8080)
        XCTAssertNil(SecureDnsProxy.target("example.com"))
        XCTAssertNil(SecureDnsProxy.target("example.com:0"))
        XCTAssertNil(SecureDnsProxy.target("exa mple.com:443"))
        XCTAssertNil(SecureDnsProxy.target("a/b:443"))
    }

    /// The spike's open question: plain http:// through the proxy, then https.
    func testWebKitThroughProxy() async throws {
        let html = LocalServer.Response.text("<title>Page</title>page", type: "text/html")
        let plain = try LocalServer(routes: ["/page.html": html])
        let tls = try LocalServer(routes: ["/page.html": html], tls: true)
        defer { plain.stop(); tls.stop() }
        let (proxy, port, fake) = try await proxy(["site.test": ["127.0.0.1"]])
        defer { proxy.stop() }
        let store = WKWebsiteDataStore.nonPersistent()
        let config = ProxyConfiguration(httpCONNECTProxy: .hostPort(host: "127.0.0.1", port: NWEndpoint.Port(rawValue: port)!))
        config.applyCredential(username: SecureDnsProxy.userNormal, password: token)
        store.proxyConfigurations = [config]
        let webConfig = WKWebViewConfiguration()
        webConfig.websiteDataStore = store
        let web = WKWebView(frame: CGRect(x: 0, y: 0, width: 320, height: 480), configuration: webConfig)
        let trust = TrustEverything()
        web.navigationDelegate = trust

        web.load(URLRequest(url: URL(string: "http://site.test:\(plain.port)/page.html")!))
        try await waitUntil(20) { web.title == "Page" }
        web.load(URLRequest(url: URL(string: "https://site.test:\(tls.port)/page.html")!))
        try await waitUntil(20) { web.title == "Page" && web.url?.scheme == "https" }
        XCTAssertTrue(fake.calls.allSatisfy { $0.host == "site.test" })
        XCTAssertFalse(fake.calls.isEmpty)
    }
}

/// Accepts the test certificate.
final class TrustEverything: NSObject, WKNavigationDelegate {
    func webView(_ webView: WKWebView, didReceive challenge: URLAuthenticationChallenge,
                 completionHandler: @escaping @MainActor @Sendable (URLSession.AuthChallengeDisposition, URLCredential?) -> Void) {
        if let trust = challenge.protectionSpace.serverTrust {
            completionHandler(.useCredential, URLCredential(trust: trust))
        } else {
            completionHandler(.performDefaultHandling, nil)
        }
    }
}

/// A plain TCP client for talking to the proxy byte by byte.
final class RawClient: @unchecked Sendable {
    private let connection: NWConnection
    private let queue = DispatchQueue(label: "ct.tests.raw")
    private var buffer = Data()
    private var closed = false

    init(port: UInt16) async throws {
        connection = NWConnection(host: "127.0.0.1", port: NWEndpoint.Port(rawValue: port)!, using: .tcp)
        let c = connection
        try await withCheckedThrowingContinuation { (done: CheckedContinuation<Void, Error>) in
            let once = Once()
            c.stateUpdateHandler = { state in
                switch state {
                case .ready: once.run { done.resume() }
                case .failed(let e), .waiting(let e): once.run { done.resume(throwing: e) }
                default: break
                }
            }
            c.start(queue: queue)
        }
    }

    deinit { connection.cancel() }

    func send(_ text: String) async {
        let c = connection
        await withCheckedContinuation { (done: CheckedContinuation<Void, Never>) in
            c.send(content: Data(text.utf8), completion: .contentProcessed { _ in done.resume() })
        }
    }

    /// The next response head, or nil when the connection closed first.
    func readHead() async -> String? {
        while true {
            if let r = buffer.range(of: Data("\r\n\r\n".utf8)) {
                let head = String(decoding: buffer[..<r.lowerBound], as: UTF8.self)
                buffer = Data(buffer[r.upperBound...])
                return head
            }
            if closed { return nil }
            await receive()
        }
    }

    /// Everything until the other side closes.
    func readToEnd() async -> String {
        while !closed { await receive() }
        defer { buffer = Data() }
        return String(decoding: buffer, as: UTF8.self)
    }

    private func receive() async {
        let c = connection
        let (data, end) = await withCheckedContinuation { (done: CheckedContinuation<(Data?, Bool), Never>) in
            c.receive(minimumIncompleteLength: 1, maximumLength: 65_536) { data, _, complete, error in
                done.resume(returning: (data, complete || error != nil))
            }
        }
        if let data { buffer.append(data) }
        if end || data == nil || data?.isEmpty == true { closed = closed || end || data == nil }
    }
}

/// Runs a block once, from any thread.
final class Once: @unchecked Sendable {
    private let lock = NSLock()
    private var done = false
    func run(_ block: () -> Void) {
        let first = lock.withLock { () -> Bool in
            defer { done = true }
            return !done
        }
        if first { block() }
    }
}
