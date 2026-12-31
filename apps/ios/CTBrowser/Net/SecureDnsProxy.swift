import Foundation
import Network

/// Secure DNS (ADR-22 stage 1, docs/09 §10.4): a CONNECT proxy on 127.0.0.1 that WebKit reaches
/// through `WKWebsiteDataStore.proxyConfigurations`. Names are looked up over DNS over HTTPS, then
/// the bytes pass through untouched; TLS stays between the page and the site. Only this app knows
/// the token, so other apps cannot use the proxy. Port of Android `SecureDnsProxy`.
final class SecureDnsProxy: @unchecked Sendable {
    static let realm = "CTBrowser Secure DNS"
    static let userNormal = "tab"
    static let userIncognito = "incognito"

    /// Why a name has no address: no DNS knows it, or (strict) the resolver had no answer.
    enum Unfound { case missing, unanswered }

    private let token: String
    private let queue = DispatchQueue(label: "ct.securedns")
    private let lock = NSLock()
    private var listener: NWListener?
    private var _resolver: Resolver?
    private var _strict = false
    private var _running = false
    private var _timing: (stagger: TimeInterval, deadline: TimeInterval) = (1, 10)
    /// Names without an address, until the page that asked reads why it failed; the newest 32, in memory only.
    private var unfound: [(host: String, why: Unfound)] = []

    init(token: String) {
        self.token = token
    }

    /// The resolver in use; swapped when Settings change, without restarting the proxy.
    var resolver: Resolver? {
        get { lock.withLock { _resolver } }
        set { lock.withLock { _resolver = newValue } }
    }

    /// No answer from the resolver means no page, instead of the network's own DNS.
    var strict: Bool {
        get { lock.withLock { _strict } }
        set { lock.withLock { _strict = newValue } }
    }

    /// RFC 8305-style dialling: the next address starts `stagger` s after the one before (at once
    /// when one fails); nothing connected within `deadline` s answers 504. Tests shorten both.
    var dialTiming: (stagger: TimeInterval, deadline: TimeInterval) {
        get { lock.withLock { _timing } }
        set { lock.withLock { _timing = newValue } }
    }

    /// False once iOS closed the listener (the app was suspended) or `stop()` ran.
    var isRunning: Bool { lock.withLock { _running } }

    /// Starts listening on 127.0.0.1 at a port the system picks; returns that port.
    func start() async throws -> UInt16 {
        let params = NWParameters.tcp
        params.requiredLocalEndpoint = .hostPort(host: "127.0.0.1", port: .any)
        let listener = try NWListener(using: params)
        lock.withLock { self.listener = listener }
        listener.newConnectionHandler = { [weak self] client in self?.handle(client) }
        return try await withCheckedThrowingContinuation { (done: CheckedContinuation<UInt16, Error>) in
            let once = OnceFlag()
            listener.stateUpdateHandler = { [weak self, weak listener] state in
                switch state {
                case .ready:
                    self?.lock.withLock { self?._running = true }
                    if once.first() { done.resume(returning: listener?.port?.rawValue ?? 0) }
                case .failed(let error):
                    self?.lock.withLock { self?._running = false }
                    listener?.cancel()
                    if once.first() { done.resume(throwing: error) }
                case .cancelled:
                    self?.lock.withLock { self?._running = false }
                    if once.first() { done.resume(throwing: CancellationError()) }
                default:
                    break
                }
            }
            listener.start(queue: queue)
        }
    }

    func stop() {
        let l = lock.withLock { () -> NWListener? in
            _running = false
            return listener
        }
        l?.cancel()
    }

    // MARK: One client

    private func handle(_ client: NWConnection) {
        client.start(queue: queue)
        readHead(client, buffer: Data(), asked: 0)
    }

    /// Reads up to the blank line that ends a request head (at most 8 KB).
    private func readHead(_ client: NWConnection, buffer: Data, asked: Int) {
        client.receive(minimumIncompleteLength: 1, maximumLength: 8192) { [weak self] data, _, complete, error in
            guard let self else { return client.cancel() }
            var buffer = buffer
            if let data { buffer.append(data) }
            if let end = buffer.range(of: Data("\r\n\r\n".utf8)) {
                let head = String(decoding: buffer[..<end.lowerBound], as: UTF8.self)
                self.request(client, head: head, rest: Data(buffer[end.upperBound...]), asked: asked)
            } else if buffer.count >= 8192 || complete || error != nil {
                client.cancel()
            } else {
                self.readHead(client, buffer: buffer, asked: asked)
            }
        }
    }

    private func request(_ client: NWConnection, head: String, rest: Data, asked: Int) {
        let lines = head.components(separatedBy: "\r\n")
        let parts = lines[0].split(separator: " ")
        guard parts.count >= 3, parts[0] == "CONNECT" else { return reply(client, "405 Method Not Allowed") }
        guard let user = authUser(lines.dropFirst()) else {
            if asked + 1 > 2 { return reply(client, "407 Proxy Authentication Required", realm: true) }
            // The connection stays open: WebKit may answer the 407 on the same socket.
            let ask = "HTTP/1.1 407 Proxy Authentication Required\r\nProxy-Authenticate: Basic realm=\"\(Self.realm)\"\r\nContent-Length: 0\r\n\r\n"
            client.send(content: Data(ask.utf8), completion: .contentProcessed { [weak self] error in
                if error != nil { return client.cancel() }
                self?.readHead(client, buffer: rest, asked: asked + 1)
            })
            return
        }
        guard let (host, port) = Self.target(String(parts[1])) else { return reply(client, "400 Bad Request") }
        let incognito = user == Self.userIncognito
        Task { [weak self] in
            guard let self else { return client.cancel() }
            let addresses = await self.resolve(host, incognito: incognito)
            self.queue.async {
                if addresses.isEmpty {
                    if self.strict {
                        self.note(host, .unanswered)
                        return self.reply(client, "502 Bad Gateway")
                    }
                    // Not strict: when every resolver fails, the network's own DNS (docs/09 §10.2).
                    return self.connect([.name(host, nil)], port: port, client: client, rest: rest, failure: "502 Bad Gateway") {
                        self.note(host, .missing)
                    }
                }
                _ = self.takeUnfound(host) // it has one now: a later failure has another reason
                let hosts = addresses.sorted { ($0.contains(":") ? 1 : 0) < ($1.contains(":") ? 1 : 0) }
                    .prefix(4).map { NWEndpoint.Host($0) }
                self.connect(Array(hosts), port: port, client: client, rest: rest, failure: "504 Gateway Timeout")
            }
        }
    }

    /// Why the last tunnel to `host` failed, when that was for want of an address; once.
    func takeUnfound(_ host: String) -> Unfound? {
        let host = host.lowercased()
        return lock.withLock {
            guard let at = unfound.firstIndex(where: { $0.host == host }) else { return nil }
            return unfound.remove(at: at).why
        }
    }

    func forgetUnfound() {
        lock.withLock { unfound = [] }
    }

    private func note(_ host: String, _ why: Unfound) {
        let host = host.lowercased()
        lock.withLock {
            unfound.removeAll { $0.host == host }
            unfound.append((host, why))
            if unfound.count > 32 { unfound.removeFirst() }
        }
    }

    private func resolve(_ host: String, incognito: Bool) async -> [String] {
        if Self.isIPLiteral(host) { return [host.trimmingCharacters(in: CharacterSet(charactersIn: "[]"))] }
        return await resolver?.lookup(host, incognito: incognito) ?? []
    }

    /// The first of `hosts` to connect, IPv4 first; then the tunnel. A dead address does not hold
    /// up a live one (`dialTiming`); nothing within the deadline answers `failure`, after `lost`.
    private func connect(_ hosts: [NWEndpoint.Host], port: UInt16, client: NWConnection, rest: Data, failure: String,
                         lost: @escaping () -> Void = {}) {
        guard !hosts.isEmpty, let p = NWEndpoint.Port(rawValue: port) else { return reply(client, failure) }
        let timing = dialTiming
        Dialer(hosts, port: p, queue: queue, stagger: timing.stagger) { [weak self] winner in
            guard let winner else {
                lost()
                return self?.reply(client, failure) ?? client.cancel()
            }
            guard let self else { return winner.cancel() }
            self.tunnel(client, winner, rest: rest)
        }.start(deadline: timing.deadline)
    }

    private func tunnel(_ client: NWConnection, _ upstream: NWConnection, rest: Data) {
        let ok = Data("HTTP/1.1 200 Connection Established\r\n\r\n".utf8)
        let pipe = Tunnel(client, upstream)
        client.send(content: ok, completion: .contentProcessed { error in
            if error != nil { return pipe.close() }
            if !rest.isEmpty { upstream.send(content: rest, completion: .idempotent) }
            pipe.start()
        })
    }

    private func authUser(_ headers: ArraySlice<String>) -> String? {
        guard let line = headers.first(where: { $0.lowercased().hasPrefix("proxy-authorization:") }) else { return nil }
        let value = line.drop { $0 != ":" }.dropFirst().trimmingCharacters(in: .whitespaces)
        guard value.lowercased().hasPrefix("basic "),
              let decoded = Data(base64Encoded: String(value.dropFirst(6)).trimmingCharacters(in: .whitespaces)),
              let pair = String(data: decoded, encoding: .utf8), let colon = pair.firstIndex(of: ":") else { return nil }
        let user = String(pair[..<colon])
        let password = String(pair[pair.index(after: colon)...])
        guard password == token, user == Self.userNormal || user == Self.userIncognito else { return nil }
        return user
    }

    private func reply(_ client: NWConnection, _ status: String, realm: Bool = false) {
        let ask = realm ? "Proxy-Authenticate: Basic realm=\"\(Self.realm)\"\r\n" : ""
        let text = "HTTP/1.1 \(status)\r\n\(ask)Content-Length: 0\r\nConnection: close\r\n\r\n"
        client.send(content: Data(text.utf8), completion: .contentProcessed { _ in client.cancel() })
    }

    // MARK: Targets

    nonisolated(unsafe) private static let ipLiteral = try! Regex(#"^(\d{1,3}(\.\d{1,3}){3}|\[[0-9a-fA-F:.]+\])$"#)
    nonisolated(unsafe) private static let hostName = try! Regex(#"^[A-Za-z0-9]([A-Za-z0-9-]{0,62}\.)*[A-Za-z0-9-]{1,63}\.?$"#)

    static func isIPLiteral(_ host: String) -> Bool {
        (try? ipLiteral.wholeMatch(in: host)) != nil
    }

    /// `host:port` of a CONNECT line; nil for anything that is not a plain name or address.
    static func target(_ authority: String) -> (host: String, port: UInt16)? {
        guard let colon = authority.lastIndex(of: ":"), colon > authority.startIndex else { return nil }
        let host = String(authority[..<colon])
        guard let port = UInt16(authority[authority.index(after: colon)...]), port > 0, host.count <= 253 else { return nil }
        guard isIPLiteral(host) || (try? hostName.wholeMatch(in: host)) != nil else { return nil }
        return (host, port)
    }
}

/// One CONNECT's race over its addresses (RFC 8305 style), on the proxy's queue only: the next
/// address starts `stagger` s after the one before, or at once when one fails; the first to
/// connect wins and the others are cancelled.
private final class Dialer: @unchecked Sendable {
    private let hosts: [NWEndpoint.Host]
    private let port: NWEndpoint.Port
    private let queue: DispatchQueue
    private let stagger: TimeInterval
    private let done: (NWConnection?) -> Void
    private var attempts: [NWConnection] = []
    private var lost: Set<Int> = []
    private var finished = false

    init(_ hosts: [NWEndpoint.Host], port: NWEndpoint.Port, queue: DispatchQueue, stagger: TimeInterval,
         done: @escaping (NWConnection?) -> Void) {
        self.hosts = hosts
        self.port = port
        self.queue = queue
        self.stagger = stagger
        self.done = done
    }

    func start(deadline: TimeInterval) {
        dial(0)
        queue.asyncAfter(deadline: .now() + deadline) { [self] in finish(nil) }
    }

    private func dial(_ index: Int) {
        guard !finished, index == attempts.count, index < hosts.count else { return }
        let connection = NWConnection(host: hosts[index], port: port, using: .tcp)
        attempts.append(connection)
        connection.stateUpdateHandler = { [self] state in
            switch state {
            case .ready:
                finish(connection)
            case .failed, .waiting:
                guard !finished, lost.insert(index).inserted else { return }
                connection.cancel()
                if lost.count == hosts.count { finish(nil) } else { dial(attempts.count) }
            default:
                break
            }
        }
        connection.start(queue: queue)
        queue.asyncAfter(deadline: .now() + stagger) { [self] in dial(index + 1) }
    }

    private func finish(_ winner: NWConnection?) {
        guard !finished else { return }
        finished = true
        for attempt in attempts {
            attempt.stateUpdateHandler = nil
            if attempt !== winner { attempt.cancel() }
        }
        done(winner)
    }
}

/// Bytes both ways between the page and the site; when one side finishes, the other is told,
/// and both close once both directions are done.
private final class Tunnel: @unchecked Sendable {
    private let a: NWConnection
    private let b: NWConnection
    private let lock = NSLock()
    private var finished = 0

    init(_ a: NWConnection, _ b: NWConnection) {
        self.a = a
        self.b = b
    }

    func start() {
        copy(from: a, to: b)
        copy(from: b, to: a)
    }

    func close() {
        a.cancel()
        b.cancel()
    }

    private func copy(from: NWConnection, to: NWConnection) {
        from.receive(minimumIncompleteLength: 1, maximumLength: 64 * 1024) { [self] data, _, complete, error in
            if let data, !data.isEmpty {
                to.send(content: data, completion: .contentProcessed { [self] sent in
                    if sent != nil { return close() }
                    if complete { done(to) } else { copy(from: from, to: to) }
                })
            } else if complete || error != nil {
                if error != nil { return close() }
                done(to)
            } else {
                copy(from: from, to: to)
            }
        }
    }

    /// One direction ended: half-close towards `to`.
    private func done(_ to: NWConnection) {
        to.send(content: nil, contentContext: .finalMessage, isComplete: true, completion: .idempotent)
        let both = lock.withLock { () -> Bool in
            finished += 1
            return finished == 2
        }
        if both { close() }
    }
}

/// True the first time only, from any thread.
final class OnceFlag: @unchecked Sendable {
    private let lock = NSLock()
    private var used = false

    func first() -> Bool {
        lock.withLock {
            defer { used = true }
            return !used
        }
    }
}
