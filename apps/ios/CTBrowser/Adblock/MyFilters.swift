import UIKit

/// Rules the browser writes into My filters (Android `MyFilterRules`,
/// docs/decisions/2026-12-07-setelan-via.md §5.1, §6).
enum MyFilterRules {
    /// `||host^`: requests to the host and its subdomains, and pages there.
    static func domain(_ host: String) -> String { "||\(withoutWww(host.lowercased()))^" }

    /// The exact address as a page or a frame; nil for an address a rule cannot hold.
    static func link(_ url: String) -> String? {
        guard url.hasPrefix("http://") || url.hasPrefix("https://"), !url.contains("$"), !url.contains("|") else { return nil }
        return "|\(url)|$document,subdocument"
    }

    /// `host##selector` for the page's host without `www.`; nil outside web pages.
    static func element(pageUrl: String, selector: String) -> String? {
        guard let host = host(pageUrl) else { return nil }
        let s = selector.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !s.isEmpty, !s.contains("\n") else { return nil }
        return "\(withoutWww(host))##\(s)"
    }

    /// "Block domain" is offered for another site only, never the page's own.
    static func offersDomain(pageSite: String, targetSite: String) -> Bool { !targetSite.isEmpty && targetSite != pageSite }

    /// The host of an http(s) address, lower case.
    static func host(_ url: String) -> String? {
        guard let u = URL(string: url), let scheme = u.scheme?.lowercased(), scheme == "http" || scheme == "https" else { return nil }
        return u.host()?.lowercased()
    }

    private static func withoutWww(_ host: String) -> String { host.hasPrefix("www.") ? String(host.dropFirst(4)) : host }
}

/// Adds one rule to My filters, then `changed` (new WebKit lists), then a snack whose Undo takes
/// exactly that line out again (§5.1).
@MainActor
enum MyFilters {
    static func add(_ rule: String, message: String, snack: (String, String?, (() -> Void)?) -> Void,
                    changed: @escaping () -> Void, afterUndo: (() -> Void)? = nil) {
        guard (try? CtCore.call("adblock.addMyFilter", ["rule": rule])) != nil else { return }
        changed()
        snack(message, L("undo")) {
            _ = try? CtCore.call("adblock.removeMyFilter", ["rule": rule])
            changed()
            afterUndo?()
        }
    }
}

/// Settings › Ad blocking › My filters (Android `MyFiltersScreen`): the user's own rules as text.
/// Leaving keeps what was typed.
@MainActor
final class MyFiltersScreen: ListScreen {
    static let syntax = "https://github.com/gorhill/uBlock/wiki/Static-filter-syntax"

    private weak var host: ScreenHost?
    let editor = UITextView()
    private let count = UILabel()
    private lazy var editorBox = box()
    private lazy var saveRow = row()
    private var saved: String?
    private var rules = 0
    private(set) var invalid: [(line: Int, text: String)] = []

    init(host: ScreenHost) {
        self.host = host
        super.init(title: L("my_filters"))
    }

    override func viewDidLoad() {
        let mine = (try? CtCore.call("adblock.myFilters")) as? [String: Any]
        let text = mine?["text"] as? String ?? ""
        saved = text
        editor.text = text
        rules = mine?["rules"] as? Int ?? 0
        super.viewDidLoad()
    }

    override func viewDidDisappear(_ animated: Bool) {
        super.viewDidDisappear(animated)
        if isMovingFromParent, let saved, editor.text != saved { save(quiet: true) }
    }

    override func build() {
        note(L("my_filters_note"))
        add(editorBox)
        count.text = L("rules_x", Format.digits(rules))
        add(saveRow)
        for line in invalid { note(L("line_x_not_a_rule", Format.digits(line.line), line.text)) }
        add(Tile(icon: "questionmark.circle", title: L("how_to_write_rules")) { [weak self] in
            let host = self?.host
            self?.navigationController?.popViewController(animated: true)
            host?.openInNewTab(Self.syntax, incognito: false)
        })
    }

    /// Stores the text; lines that are not rules come back by number.
    func save(quiet: Bool = false) {
        let text = editor.text ?? ""
        let result: [String: Any]
        do {
            result = try CtCore.call("adblock.setMyFilters", ["text": text]) as? [String: Any] ?? [:]
        } catch {
            showSnack(L("my_filters_too_long", Format.digits(10_000)))
            return
        }
        saved = text
        rules = result["rules"] as? Int ?? 0
        invalid = ((result["invalid"] as? [[String: Any]]) ?? []).map { ($0["line"] as? Int ?? 0, $0["text"] as? String ?? "") }
        if let host { Task { await host.adblock.myFiltersChanged() } }
        guard !quiet else { return }
        reload()
        showSnack(L("saved"))
    }

    private func box() -> UIView {
        editor.font = .monospacedSystemFont(ofSize: 14, weight: .regular)
        editor.textColor = Theme.color(.ink)
        editor.backgroundColor = Theme.color(.field)
        editor.layer.cornerRadius = 12
        editor.textContainerInset = UIEdgeInsets(top: 12, left: 8, bottom: 12, right: 8)
        editor.autocorrectionType = .no
        editor.autocapitalizationType = .none
        editor.smartQuotesType = .no
        editor.smartDashesType = .no
        editor.spellCheckingType = .no
        editor.accessibilityLabel = L("my_filters")
        editor.translatesAutoresizingMaskIntoConstraints = false
        let wrap = UIView()
        wrap.accessibilityLabel = L("my_filters")
        wrap.addSubview(editor)
        NSLayoutConstraint.activate([
            editor.leadingAnchor.constraint(equalTo: wrap.leadingAnchor, constant: 16),
            editor.trailingAnchor.constraint(equalTo: wrap.trailingAnchor, constant: -16),
            editor.topAnchor.constraint(equalTo: wrap.topAnchor),
            editor.bottomAnchor.constraint(equalTo: wrap.bottomAnchor),
            editor.heightAnchor.constraint(equalToConstant: 240),
        ])
        return wrap
    }

    private func row() -> UIView {
        count.font = Theme.font(.caption)
        count.textColor = Theme.color(.inkMuted)
        var config = UIButton.Configuration.filled()
        config.title = L("save")
        config.cornerStyle = .capsule
        config.baseBackgroundColor = Theme.color(.accent)
        config.baseForegroundColor = Theme.color(.onAccent)
        let button = UIButton(configuration: config, primaryAction: UIAction { [weak self] _ in self?.save() })
        button.setContentHuggingPriority(.required, for: .horizontal)
        let stack = UIStackView(arrangedSubviews: [count, button])
        stack.alignment = .center
        stack.isLayoutMarginsRelativeArrangement = true
        stack.directionalLayoutMargins = NSDirectionalEdgeInsets(top: 8, leading: 16, bottom: 8, trailing: 16)
        stack.accessibilityLabel = L("save")
        return stack
    }
}
