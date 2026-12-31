import Foundation
import Network
import WebKit

/// Turns Secure DNS on and off for every page and for the app's own requests (Android
/// `SecureDns`, docs/decisions/2026-12-05-minggu25-26-ios-fitur-halaman.md §3.15). WebKit reaches
/// the proxy through `WKWebsiteDataStore.proxyConfigurations`, one store for normal tabs and one
/// for incognito tabs, each with its own proxy user so the lookups land in separate caches. The
/// token lives as long as the process.
@MainActor
final class SecureDns {
    static let shared = SecureDns()

    /// The DoH client for a resolver's addresses; tests put a fixed table here.
    var makeResolver: ([URL]) -> Resolver = { DohClient(urls: $0) }
    /// True when pages are looked up through DoH now.
    private(set) var active = false
    /// False while the proxy starts; pages wait for it (`whenReady`).
    private(set) var ready = true
    private(set) var proxy: SecureDnsProxy?
    private(set) var appSession = URLSession(configuration: SecureDns.baseConfiguration())
    private let token = SecureDns.newToken()
    private var choice = "off"
    private var strict = false
    private var resolver: Resolver?
    private var port: UInt16 = 0
    private var waiting: [@MainActor () -> Void] = []
    private var stores: [WeakStore] = []
    private var generation = 0

    private init() {
        NotificationCenter.default.addObserver(forName: .ctSettingsChanged, object: nil, queue: .main) { note in
            let key = note.userInfo?["key"] as? String
            MainActor.assumeIsolated {
                guard key == "secure_dns" || key == "secure_dns_strict" else { return }
                SecureDns.shared.applySettings()
            }
        }
    }

    /// The stored choice (`secure_dns`, `secure_dns_strict`).
    func applySettings() {
        apply(choice: AppSettings.string("secure_dns"), strict: AppSettings.bool("secure_dns_strict"))
    }

    /// `choice`: off, a resolver id from `dohResolvers`, or an https:// URL.
    func apply(choice: String, strict: Bool) {
        let urls = (dohResolvers.first { $0.id == choice }?.urls ?? (choice.hasPrefix("https://") ? [choice] : []))
            .compactMap(URL.init(string:))
        let changed = choice != self.choice
        self.choice = urls.isEmpty ? "off" : choice
        self.strict = strict
        if urls.isEmpty {
            resolver = nil
            proxy?.resolver = nil
            active = false
            reconfigure()
            return
        }
        if changed || resolver == nil { resolver = makeResolver(urls) }
        if let proxy, proxy.isRunning {
            proxy.resolver = resolver
            proxy.strict = strict
            active = true
            reconfigure()
        } else {
            start()
        }
    }

    /// Runs `then` once pages use the current setting (at once when nothing is starting).
    func whenReady(_ then: @escaping @MainActor () -> Void) {
        if ready { then() } else { waiting.append(then) }
    }

    /// A store besides the default one, of a profile or of the incognito tabs: configured now and
    /// on every later change.
    func configure(_ store: WKWebsiteDataStore, incognito: Bool) {
        if store !== WKWebsiteDataStore.default(), !stores.contains(where: { $0.store === store }) {
            stores.removeAll { $0.store == nil }
            stores.append(WeakStore(store: store, incognito: incognito))
        }
        store.proxyConfigurations = active ? [configuration(user: incognito ? SecureDnsProxy.userIncognito : SecureDnsProxy.userNormal)] : []
    }

    /// Why the proxy failed the tunnel to `host`, when it found no address; once.
    func takeUnfound(_ host: String) -> SecureDnsProxy.Unfound? {
        active ? proxy?.takeUnfound(host) : nil
    }

    func clearIncognito() {
        proxy?.forgetUnfound()
        resolver?.clearIncognito()
    }

    /// iOS may close the listener's socket while the app is suspended; back in front, a new one.
    func restartIfNeeded() {
        guard choice != "off", ready, proxy?.isRunning != true else { return }
        start()
    }

    // MARK: Private

    private func start() {
        generation += 1
        let mine = generation
        ready = false
        proxy?.stop()
        let proxy = SecureDnsProxy(token: token)
        proxy.resolver = resolver
        proxy.strict = strict
        self.proxy = proxy
        Task { @MainActor in
            let port = try? await proxy.start()
            guard mine == self.generation else { return }
            if let port {
                self.port = port
                self.active = self.choice != "off"
            } else {
                NSLog("CT Secure DNS proxy did not start")
                self.active = false
            }
            self.reconfigure()
            self.ready = true
            let run = self.waiting
            self.waiting = []
            run.forEach { $0() }
        }
    }

    private func reconfigure() {
        configure(.default(), incognito: false)
        for s in stores { if let store = s.store { configure(store, incognito: s.incognito) } }
        let config = Self.baseConfiguration()
        if active { config.proxyConfigurations = [configuration(user: SecureDnsProxy.userNormal)] }
        appSession = URLSession(configuration: config)
    }

    private func configuration(user: String) -> ProxyConfiguration {
        var config = ProxyConfiguration(httpCONNECTProxy: .hostPort(host: "127.0.0.1", port: NWEndpoint.Port(rawValue: port) ?? .any))
        config.applyCredential(username: user, password: token)
        // The tests' local server, and anything else on this device, stays direct.
        config.excludedDomains = ["localhost", "127.0.0.1", "::1"]
        return config
    }

    /// Ephemeral: no cookies or cache kept for suggestions, filter lists and shared images.
    private static func baseConfiguration() -> URLSessionConfiguration {
        let config = URLSessionConfiguration.ephemeral
        config.timeoutIntervalForRequest = 30
        return config
    }

    private static func newToken() -> String {
        var bytes = [UInt8](repeating: 0, count: 18)
        _ = SecRandomCopyBytes(kSecRandomDefault, bytes.count, &bytes)
        return Data(bytes).base64EncodedString()
            .replacingOccurrences(of: "+", with: "-").replacingOccurrences(of: "/", with: "_")
    }

    private struct WeakStore {
        weak var store: WKWebsiteDataStore?
        let incognito: Bool
    }
}
