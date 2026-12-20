import UIKit
import WebKit

/// The simplified view screen (Android `ReaderScreen`): close, the site, smaller and larger text,
/// and the article in a web view that runs no script. A tapped link closes it and opens in the tab.
@MainActor
final class ReaderScreen: UIViewController, WKNavigationDelegate {
    let web: WKWebView
    /// Text size in percent, 50–300, starting at Settings › Text size.
    private(set) var zoom: Int
    private let article: Article
    private let url: String
    private let incognito: Bool
    private let open: (URL) -> Void
    private var started = false
    /// Read aloud: the play and speed items show only when the device has a voice.
    let speech = ReadAloud()
    private(set) lazy var playItem = UIBarButtonItem(image: UIImage(systemName: "speaker.wave.2"), primaryAction: UIAction { [weak self] _ in
        self?.togglePlay()
    })
    private(set) lazy var speedItem = UIBarButtonItem(title: ReadAloud.label(1), primaryAction: UIAction { [weak self] _ in
        self?.cycleSpeed()
    })

    /// `store`: the incognito tabs' store, so an incognito page's images load with it; another
    /// page's load with the open profile's. `held`: the list that holds images back, when they
    /// wait on the page itself.
    init(article: Article, url: String, incognito: Bool, store: WKWebsiteDataStore? = nil, held: WKContentRuleList? = nil,
         open: @escaping (URL) -> Void) {
        self.article = article
        self.url = url
        self.incognito = incognito
        self.open = open
        let config = WKWebViewConfiguration()
        config.defaultWebpagePreferences.allowsContentJavaScript = false
        if let held { config.userContentController.add(held) }
        if incognito {
            let own = store ?? .nonPersistent()
            if store == nil { SecureDns.shared.configure(own, incognito: true) }
            config.websiteDataStore = own
        } else {
            config.websiteDataStore = Profiles.shared.store
        }
        web = WKWebView(frame: .zero, configuration: config)
        let base = AppSettings.int("text_zoom")
        zoom = min(300, max(50, base == 0 ? 100 : base))
        super.init(nibName: nil, bundle: nil)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) is not used") }

    override func viewDidLoad() {
        super.viewDidLoad()
        let paper = Theme.color(.paper, incognito: incognito)
        view.backgroundColor = paper
        web.isOpaque = false
        web.backgroundColor = paper
        web.navigationDelegate = self
        web.pageZoom = CGFloat(zoom) / 100
        web.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(web)
        NSLayoutConstraint.activate([
            web.topAnchor.constraint(equalTo: view.safeAreaLayoutGuide.topAnchor),
            web.bottomAnchor.constraint(equalTo: view.bottomAnchor),
            web.leadingAnchor.constraint(equalTo: view.leadingAnchor),
            web.trailingAnchor.constraint(equalTo: view.trailingAnchor),
        ])
        title = article.site.trimmingCharacters(in: .whitespaces).isEmpty ? Reader.domain(url) : article.site
        // Small, as Android's reader shows the site's name; a large title cuts long publishers.
        navigationItem.largeTitleDisplayMode = .never
        navigationItem.backButtonDisplayMode = .minimal
        let close = UIBarButtonItem(image: UIImage(systemName: "xmark"), primaryAction: UIAction { [weak self] _ in self?.close() })
        close.accessibilityLabel = L("close_simplified_view")
        navigationItem.leftBarButtonItem = close
        let smaller = UIBarButtonItem(image: UIImage(systemName: "textformat.size.smaller"), primaryAction: UIAction { [weak self] _ in self?.smaller() })
        smaller.accessibilityLabel = L("smaller_text")
        let larger = UIBarButtonItem(image: UIImage(systemName: "textformat.size.larger"), primaryAction: UIAction { [weak self] _ in self?.larger() })
        larger.accessibilityLabel = L("larger_text")
        navigationItem.rightBarButtonItems = [larger, smaller]
        if speech.available {
            let chunks = (try? CtCore.call("reader.speechChunks", ["html": article.html])) as? [String] ?? []
            speech.load([article.title].filter { !$0.isEmpty } + chunks, language: article.lang)
            speech.onChange = { [weak self] in self?.showSpeech() }
            navigationItem.rightBarButtonItems = [larger, smaller, speedItem, playItem]
            showSpeech()
            NotificationCenter.default.addObserver(self, selector: #selector(leftTheScreen), name: UIApplication.didEnterBackgroundNotification, object: nil)
        }
        let dark = incognito || traitCollection.userInterfaceStyle == .dark
        web.loadHTMLString(Reader.page(article, url: url, dark: dark), baseURL: URL(string: url))
    }

    func smaller() { step(-10) }
    func larger() { step(10) }

    func togglePlay() { speech.toggle() }
    func cycleSpeed() { speech.nextSpeed() }

    override func viewWillDisappear(_ animated: Bool) {
        super.viewWillDisappear(animated)
        speech.stop()
    }

    /// Paused, so Play after the return goes on from the paragraph that was speaking.
    @objc private func leftTheScreen() { speech.pause() }

    private func showSpeech() {
        playItem.image = UIImage(systemName: speech.speaking ? "pause.fill" : "speaker.wave.2")
        playItem.accessibilityLabel = L(speech.speaking ? "pause_reading" : "read_aloud")
        speedItem.title = ReadAloud.label(speech.speed)
        speedItem.accessibilityLabel = L("reading_speed")
    }

    /// Android's steps: 10 points, 50–300.
    private func step(_ by: Int) {
        zoom = min(300, max(50, zoom + by))
        web.pageZoom = CGFloat(zoom) / 100
    }

    private func close() {
        navigationController?.popViewController(animated: view.window != nil)
    }

    /// A link tapped in the article: true when it leaves for the tab (http and https only).
    @discardableResult
    func follow(_ target: URL) -> Bool {
        guard let scheme = target.scheme?.lowercased(), scheme == "http" || scheme == "https" else { return false }
        close()
        open(target)
        return true
    }

    func webView(_ webView: WKWebView, decidePolicyFor action: WKNavigationAction,
                 decisionHandler: @escaping @MainActor @Sendable (WKNavigationActionPolicy) -> Void) {
        // The article itself loads once; after that only a tapped link leaves, for the tab.
        guard started, action.targetFrame?.isMainFrame != false else {
            started = true
            return decisionHandler(.allow)
        }
        decisionHandler(.cancel)
        if action.navigationType == .linkActivated, let target = action.request.url { follow(target) }
    }
}
