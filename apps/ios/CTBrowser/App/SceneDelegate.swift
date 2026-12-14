import UIKit

final class SceneDelegate: UIResponder, UIWindowSceneDelegate {
    var window: UIWindow?
    private var browser: BrowserViewController?

    func scene(
        _ scene: UIScene,
        willConnectTo session: UISceneSession,
        options connectionOptions: UIScene.ConnectionOptions
    ) {
        guard let scene = scene as? UIWindowScene else { return }
        let window = HapticWindow(windowScene: scene)
        if Core.isTesting {
            // Tests open the core on their own data folder and build browsers themselves.
            window.rootViewController = UIViewController()
        } else {
            do {
                try Core.start(dataDir: Core.dataDir)
            } catch {
                NSLog("CT core failed to open: \(error)")
            }
            browser = BrowserViewController()
            window.rootViewController = AppNavigationController(rootViewController: browser!)
            AppSettings.applyTheme(to: window)
            NotificationCenter.default.addObserver(forName: .ctSettingsChanged, object: nil, queue: .main) { [weak window] note in
                let key = note.userInfo?["key"] as? String
                MainActor.assumeIsolated {
                    guard let window, key == "theme" else { return }
                    AppSettings.applyTheme(to: window)
                }
            }
        }
        window.makeKeyAndVisible()
        self.window = window
        // Opened by a link or a quick action: it runs once the browser is up.
        Self.route(connectionOptions.urlContexts.map(\.url), to: browser)
        if let item = connectionOptions.shortcutItem, let link = AppLink.from(shortcut: item) { browser?.handle(link) }
    }

    /// A quick action on the app icon while CTBrowser runs (§3.11).
    func windowScene(_ windowScene: UIWindowScene, performActionFor shortcutItem: UIApplicationShortcutItem,
                     completionHandler: @escaping (Bool) -> Void) {
        guard let link = AppLink.from(shortcut: shortcutItem), let browser else { return completionHandler(false) }
        browser.handle(link)
        completionHandler(true)
    }

    /// A link from another app while CTBrowser runs (§3.10).
    func scene(_ scene: UIScene, openURLContexts URLContexts: Set<UIOpenURLContext>) {
        Self.route(URLContexts.map(\.url), to: browser)
    }

    /// Each link the browser understands, in order; others are ignored.
    static func route(_ urls: [URL], to browser: BrowserViewController?) {
        guard let browser else { return }
        for link in urls.compactMap(AppLink.parse) { browser.handle(link) }
    }
}
