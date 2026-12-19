import Foundation
import Network
import Security
import WebKit
import XCTest

/// A tiny HTTP/1.1 server on an OS-chosen port, for tests without internet. Records every path
/// it is asked for. One request per connection (`Connection: close`).
final class LocalServer: @unchecked Sendable {
    struct Response {
        var status = 200
        var type = "text/plain"
        var body = Data()
        var headers: [String: String] = [:]
        /// Seconds before the answer goes out: a slow page.
        var delay: Double = 0
        /// Promises this many bytes, sends `body` and leaves the rest open: a download on its way.
        var promised: Int?
        /// `Authorization` value this route wants; without it the answer is 401 (`basicAuth`).
        var authorization: String?
    }

    private let listener: NWListener
    private let queue = DispatchQueue(label: "ct.tests.server")
    private let lock = NSLock()
    private var paths: [String] = []
    private var lines: [String] = []
    private var heads: [String] = []
    private let routes: [String: Response]
    private(set) var port: UInt16 = 0

    /// Paths requested so far, in order (query strings kept).
    var requested: [String] {
        lock.lock()
        defer { lock.unlock() }
        return paths
    }

    /// Request line and headers of every request so far.
    var requestHeads: [String] {
        lock.lock()
        defer { lock.unlock() }
        return heads
    }

    /// "METHOD target" of every request so far.
    var requestLines: [String] {
        lock.lock()
        defer { lock.unlock() }
        return lines
    }

    /// `tls`: https with `Fixtures/localhost.p12`, a self-signed certificate for `localhost`,
    /// `site.test` and 127.0.0.1 (test-only, password `ct-test`), made with:
    /// `openssl req -x509 -newkey rsa:2048 -nodes -keyout k.pem -out c.pem -days 3650 -subj "/CN=localhost"
    /// -addext "subjectAltName=DNS:localhost,DNS:site.test,IP:127.0.0.1"` and
    /// `openssl pkcs12 -export -inkey k.pem -in c.pem -name localhost -passout pass:ct-test -out localhost.p12`.
    init(routes: [String: Response], tls: Bool = false) throws {
        self.routes = routes
        listener = try NWListener(using: tls ? Self.tlsParameters() : .tcp, on: .any)
        let ready = DispatchSemaphore(value: 0)
        listener.stateUpdateHandler = { state in
            if case .ready = state { ready.signal() }
            if case .failed = state { ready.signal() }
        }
        listener.newConnectionHandler = { [weak self] connection in self?.serve(connection) }
        listener.start(queue: queue)
        _ = ready.wait(timeout: .now() + 5)
        port = listener.port?.rawValue ?? 0
    }

    func stop() {
        listener.cancel()
    }

    private static func tlsParameters() throws -> NWParameters {
        let url = try XCTUnwrap(Bundle(for: LocalServer.self).url(forResource: "localhost", withExtension: "p12"))
        var items: CFArray?
        let status = SecPKCS12Import(try Data(contentsOf: url) as CFData,
                                     [kSecImportExportPassphrase as String: "ct-test"] as CFDictionary, &items)
        guard status == errSecSuccess, let first = (items as? [[String: Any]])?.first,
              let identity = first[kSecImportItemIdentity as String] else {
            throw NSError(domain: "LocalServer", code: Int(status), userInfo: [NSLocalizedDescriptionKey: "p12 import \(status)"])
        }
        let options = NWProtocolTLS.Options()
        sec_protocol_options_set_local_identity(options.securityProtocolOptions,
                                                sec_identity_create(identity as! SecIdentity)!)
        return NWParameters(tls: options, tcp: .init())
    }

    private func serve(_ connection: NWConnection) {
        connection.start(queue: queue)
        receive(connection, buffer: Data())
    }

    private func receive(_ connection: NWConnection, buffer: Data) {
        connection.receive(minimumIncompleteLength: 1, maximumLength: 65_536) { [weak self] data, _, done, error in
            guard let self else { return }
            var buffer = buffer
            if let data { buffer.append(data) }
            // Not HTTP (a TLS hello on the plain port): answer 400 and close, like real servers.
            if let first = buffer.first, !(65...90).contains(first) {
                let bad = Data("HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".utf8)
                return connection.send(content: bad, completion: .contentProcessed { _ in connection.cancel() })
            }
            guard let head = String(data: buffer, encoding: .utf8), head.contains("\r\n\r\n") else {
                if done || error != nil { connection.cancel() } else { self.receive(connection, buffer: buffer) }
                return
            }
            let target = head.split(separator: " ", maxSplits: 2).dropFirst().first.map(String.init) ?? "/"
            self.lock.lock()
            self.paths.append(target)
            self.lines.append(head.split(separator: " ", maxSplits: 2).prefix(2).joined(separator: " "))
            self.heads.append(String(head.prefix { $0 != "\u{0}" }.components(separatedBy: "\r\n\r\n")[0]))
            self.lock.unlock()
            let path = String(target.split(separator: "?", maxSplits: 1).first ?? "/")
            var r = self.routes[path] ?? Response(status: 404, body: Data("not found".utf8))
            if let wanted = r.authorization, !head.contains("\r\nAuthorization: \(wanted)\r\n") {
                r = Response(status: 401, type: "text/html", body: Data("<title>Denied</title>denied".utf8),
                             headers: ["WWW-Authenticate": "Basic realm=\"Test\""])
            }
            var out = "HTTP/1.1 \(r.status) X\r\nContent-Type: \(r.type)\r\nContent-Length: \(r.promised ?? r.body.count)\r\nConnection: close\r\n"
            for (k, v) in r.headers { out += "\(k): \(v)\r\n" }
            var bytes = Data((out + "\r\n").utf8)
            bytes.append(r.body)
            self.queue.asyncAfter(deadline: .now() + r.delay) {
                connection.send(content: bytes, completion: .contentProcessed { _ in if r.promised == nil { connection.cancel() } })
            }
        }
    }
}

extension LocalServer.Response {
    static func text(_ s: String, type: String = "text/plain") -> Self {
        Self(type: type, body: Data(s.utf8))
    }

    /// HTTP Basic: 401 with `WWW-Authenticate: Basic realm="Test"` (body "denied") until the
    /// request carries `user`:`password`.
    static func basicAuth(user: String, password: String, body: String) -> Self {
        Self(type: "text/html", body: Data(body.utf8),
             authorization: "Basic " + Data("\(user):\(password)".utf8).base64EncodedString())
    }

    /// A 1×1 transparent PNG.
    static let png = Self(type: "image/png", body: Data(base64Encoded:
        "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNkYAAAAAYAAjCB0C8AAAAASUVORK5CYII=")!)
}

/// Waits until `web` finished loading a page, or fails after `seconds`.
@MainActor
func waitLoaded(_ web: WKWebView, seconds: Double = 15) async throws {
    let deadline = Date().addingTimeInterval(seconds)
    try await Task.sleep(for: .milliseconds(100))
    while web.isLoading || web.url == nil {
        if Date() > deadline { throw CtTestError.timeout }
        try await Task.sleep(for: .milliseconds(50))
    }
    // WebKit can report the page's title a moment after `isLoading` turned false (simulator iOS
    // 27.2): wait for the document's own title, read in the app's world (pages may run no script).
    let title = try? await web.callAsyncJavaScript("return document.title", contentWorld: .defaultClient) as? String
    guard let title, !title.isEmpty else { return }
    while web.title != title, Date() < deadline {
        try await Task.sleep(for: .milliseconds(50))
    }
}

enum CtTestError: Error { case timeout }

/// Waits until `condition` holds, or fails after `seconds`.
@MainActor
func waitUntil(_ seconds: Double = 10, _ condition: () -> Bool) async throws {
    let deadline = Date().addingTimeInterval(seconds)
    while !condition() {
        if Date() > deadline { throw CtTestError.timeout }
        try await Task.sleep(for: .milliseconds(50))
    }
}
