import UIKit
import WebKit

/// "Block element" (docs/decisions/2026-12-07-setelan-via.md §5.1), Android `ElementPicker`:
/// `picker.js` (one source with Android) and a panel at the bottom with the selector, its matches,
/// Smaller, Larger, Cancel and Block. The picker runs in a script world of its own, so the page can
/// neither call it nor post to its channel; messages also carry this session's token.
@MainActor
final class ElementPicker: NSObject, WKScriptMessageHandler {
    static let world = WKContentWorld.world(name: "ctPicker")
    private static let channel = "ctPicker"

    private struct Session {
        let tab: Tab
        let web: WKWebView
        let page: String
        let token: String
        var selector: String?
        var count = 0
    }

    private weak var host: BrowserViewController?
    private var session: Session?
    private lazy var source: String = Bundle.main.url(forResource: "picker", withExtension: "js")
        .flatMap { try? String(contentsOf: $0, encoding: .utf8) } ?? ""

    let panel = UIView()
    private let selectorLabel = UILabel()
    private let countLabel = UILabel()
    private var picked: [UIButton] = []

    var active: Bool { session != nil }
    /// The selector of the chosen element, nil before a tap.
    var selector: String? { session?.selector }
    /// How many elements the selector matches on the page.
    var count: Int { session?.count ?? 0 }

    init(host: BrowserViewController) {
        self.host = host
        super.init()
        build()
    }

    func start(_ tab: Tab) {
        guard let host, let web = tab.web, tab.url.hasPrefix("http"), !source.isEmpty else { return }
        stop()
        let token = UUID().uuidString
        let controller = web.configuration.userContentController
        controller.removeScriptMessageHandler(forName: Self.channel, contentWorld: Self.world)
        controller.add(self, contentWorld: Self.world, name: Self.channel)
        session = Session(tab: tab, web: web, page: tab.url, token: token)
        let post = "function(m){webkit.messageHandlers.\(Self.channel).postMessage(JSON.stringify(m))}"
        web.evaluateJavaScript("(\(source))(\(post),\(Self.jsString(token)));", in: nil, in: Self.world, completionHandler: nil)
        panel.translatesAutoresizingMaskIntoConstraints = false
        host.view.addSubview(panel)
        NSLayoutConstraint.activate([
            panel.leadingAnchor.constraint(equalTo: host.view.safeAreaLayoutGuide.leadingAnchor, constant: 8),
            panel.trailingAnchor.constraint(equalTo: host.view.safeAreaLayoutGuide.trailingAnchor, constant: -8),
            panel.bottomAnchor.constraint(equalTo: host.view.safeAreaLayoutGuide.bottomAnchor, constant: -8),
        ])
        host.view.bringSubviewToFront(panel)
        render()
        UIAccessibility.post(notification: .screenChanged, argument: selectorLabel)
    }

    /// Closes the panel without saving.
    func stop() {
        guard let s = session else { return }
        session = nil
        js("stop", in: s.web)
        end(s)
    }

    /// Stores `host##selector` for the page's site and hides the matches at once; Undo shows them
    /// again and takes the line out.
    func block() {
        guard let s = session else { return }
        guard let selector = s.selector, let rule = MyFilterRules.element(pageUrl: s.page, selector: selector),
              s.tab.url == s.page, s.tab.web === s.web else { return stop() }
        session = nil
        js("hide", in: s.web)
        end(s)
        let web = s.web
        MyFilters.add(rule, message: L("element_blocked"), snack: { [weak host] text, action, run in
            host?.showSnack(text, action: action, run: run)
        }, changed: { [weak host] in
            guard let host else { return }
            Task { await host.adblock.myFiltersChanged() }
        }, afterUndo: { [weak self, weak web] in
            guard let web else { return }
            self?.js("undo", in: web)
        })
    }

    func userContentController(_ userContentController: WKUserContentController, didReceive message: WKScriptMessage) {
        guard var s = session, message.webView === s.web, message.frameInfo.isMainFrame,
              let body = message.body as? String, let data = body.data(using: .utf8),
              let m = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
              m["token"] as? String == s.token else { return }
        let selector = (m["selector"] as? String)?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
        s.selector = selector.isEmpty ? nil : selector
        s.count = m["count"] as? Int ?? 0
        session = s
        render()
        UIAccessibility.post(notification: .layoutChanged, argument: selectorLabel)
    }

    private func end(_ s: Session) {
        s.web.configuration.userContentController.removeScriptMessageHandler(forName: Self.channel, contentWorld: Self.world)
        panel.removeFromSuperview()
    }

    private func js(_ call: String, in web: WKWebView) {
        web.evaluateJavaScript("window.__ctPicker&&window.__ctPicker.\(call)()", in: nil, in: Self.world, completionHandler: nil)
    }

    // MARK: Panel

    private func build() {
        panel.backgroundColor = Theme.color(.paper)
        panel.layer.cornerRadius = 20
        panel.layer.shadowColor = UIColor.black.cgColor
        panel.layer.shadowOpacity = 0.18
        panel.layer.shadowRadius = 12
        panel.layer.shadowOffset = CGSize(width: 0, height: 4)
        selectorLabel.numberOfLines = 2
        selectorLabel.lineBreakMode = .byTruncatingTail
        selectorLabel.textColor = Theme.color(.ink)
        selectorLabel.accessibilityIdentifier = "picker_selector"
        countLabel.font = Theme.font(.caption)
        countLabel.textColor = Theme.color(.inkMuted)
        let smaller = plain(L("smaller")) { [weak self] in self?.session.map { self?.js("smaller", in: $0.web) } }
        let larger = plain(L("larger")) { [weak self] in self?.session.map { self?.js("larger", in: $0.web) } }
        let cancel = plain(L("cancel")) { [weak self] in self?.stop() }
        var config = UIButton.Configuration.filled()
        config.title = L("block")
        config.cornerStyle = .capsule
        config.baseBackgroundColor = Theme.color(.accent)
        config.baseForegroundColor = Theme.color(.onAccent)
        let block = UIButton(configuration: config, primaryAction: UIAction { [weak self] _ in self?.block() })
        block.accessibilityIdentifier = "picker_block"
        picked = [smaller, larger, block]
        let spacer = UIView()
        spacer.setContentHuggingPriority(.defaultLow, for: .horizontal)
        let buttons = UIStackView(arrangedSubviews: [smaller, larger, spacer, cancel, block])
        buttons.alignment = .center
        buttons.spacing = 4
        let stack = UIStackView(arrangedSubviews: [selectorLabel, countLabel, buttons])
        stack.axis = .vertical
        stack.spacing = 4
        stack.setCustomSpacing(8, after: countLabel)
        stack.translatesAutoresizingMaskIntoConstraints = false
        panel.addSubview(stack)
        NSLayoutConstraint.activate([
            stack.leadingAnchor.constraint(equalTo: panel.leadingAnchor, constant: 20),
            stack.trailingAnchor.constraint(equalTo: panel.trailingAnchor, constant: -12),
            stack.topAnchor.constraint(equalTo: panel.topAnchor, constant: 16),
            stack.bottomAnchor.constraint(equalTo: panel.bottomAnchor, constant: -12),
        ])
    }

    private func plain(_ title: String, run: @escaping () -> Void) -> UIButton {
        var config = UIButton.Configuration.plain()
        config.title = title
        config.baseForegroundColor = Theme.color(.ink)
        let button = UIButton(configuration: config, primaryAction: UIAction { _ in run() })
        button.setContentHuggingPriority(.required, for: .horizontal)
        return button
    }

    private func render() {
        let sel = session?.selector
        selectorLabel.font = sel == nil ? Theme.font(.body) : .monospacedSystemFont(ofSize: 14, weight: .regular)
        selectorLabel.text = sel ?? L("tap_the_part_to_block")
        countLabel.text = sel == nil ? nil : L("matches_x", Format.digits(session?.count ?? 0))
        countLabel.isHidden = sel == nil
        for button in picked {
            button.isEnabled = sel != nil
            button.alpha = sel != nil ? 1 : 0.38
        }
    }

    private static func jsString(_ s: String) -> String {
        let data = (try? JSONSerialization.data(withJSONObject: s, options: .fragmentsAllowed)) ?? Data("\"\"".utf8)
        return String(decoding: data, as: UTF8.self)
    }
}
