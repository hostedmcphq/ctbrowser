import UIKit
import UniformTypeIdentifiers

/// Omnibox suggestions under the field (DESIGN.md §5): the first row says what Enter does, then
/// history and bookmarks (`omnibox.localSuggestions`), then the search engine's suggestions
/// (not in incognito). Without text: the current page with Copy link and Share.
final class SuggestionsView: UIView, UITableViewDataSource, UITableViewDelegate {
    enum Row {
        case enter(title: String, open: String, search: Bool)
        case local(title: String, url: String, bookmark: Bool)
        case remote(String)
        case page(title: String, url: String)
        /// Paste and go (§3.6): the clipboard holds an address.
        case paste
        /// "Trending in <country>" over the trending searches (docs/decisions/2026-12-07-trending.md).
        case trendingHeader(String)
        case trending(String)
    }

    var onOpen: ((String) -> Void)?
    var onCopy: ((String) -> Void)?
    var onShare: ((String) -> Void)?
    var onDismiss: (() -> Void)?
    var onRemoveHistory: ((String) -> Bool)?
    private(set) var rows: [Row] = []
    private let table = UITableView(frame: .zero, style: .plain)
    private var remoteTask: Task<Void, Never>?
    private var incognito = false
    /// The system paste button: it reads the clipboard without the "Allow Paste" question.
    private(set) var pasteControl: UIPasteControl?

    override init(frame: CGRect) {
        super.init(frame: frame)
        table.dataSource = self
        table.delegate = self
        table.separatorStyle = .none
        table.keyboardDismissMode = .onDrag
        table.rowHeight = 56
        table.backgroundColor = .clear
        table.translatesAutoresizingMaskIntoConstraints = false
        addSubview(table)
        pasteConfiguration = UIPasteConfiguration(acceptableTypeIdentifiers: [UTType.url.identifier, UTType.plainText.identifier])
        NSLayoutConstraint.activate([
            table.topAnchor.constraint(equalTo: topAnchor, constant: 4),
            table.bottomAnchor.constraint(equalTo: bottomAnchor),
            table.leadingAnchor.constraint(equalTo: leadingAnchor),
            table.trailingAnchor.constraint(equalTo: trailingAnchor),
        ])
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) is not used") }

    func update(text: String, page: (title: String, url: String)?, incognito: Bool) {
        self.incognito = incognito
        backgroundColor = Theme.color(.paper, incognito: incognito)
        remoteTask?.cancel()
        let t = text.trimmingCharacters(in: .whitespacesAndNewlines)
        var next: [Row] = []
        if t.isEmpty || (page.map { $0.url == text } ?? false) {
            if t.isEmpty, UIPasteboard.general.hasURLs {
                next.append(.paste)
                pasteControl = makePasteControl()
            }
            if let page, !page.url.isEmpty { next.append(.page(title: page.title, url: page.url)) }
            if t.isEmpty { next += trendingRows(Trending.cached(geo: Trending.currentCountry)) }
            rows = next
            table.reloadData()
            if !t.isEmpty { complete(t) } else { refreshTrending() }
            return
        }
        complete(t)
    }

    /// The empty field: never in incognito or with Settings › Search › Trending searches off.
    private var trendingOn: Bool { !incognito && (AppSettings.all["trending"] as? Bool ?? true) }

    private func trendingRows(_ terms: [String]) -> [Row] {
        guard trendingOn, !terms.isEmpty else { return [] }
        let geo = Trending.currentCountry
        let place = geo.isEmpty ? nil : Locale.current.localizedString(forRegionCode: geo)
        return [.trendingHeader(place.map { L("trending_in_x", $0) } ?? L("trending_searches"))] + terms.map(Row.trending)
    }

    /// A fresh list when the kept one is older than three hours; shown if the field is still empty.
    private func refreshTrending() {
        let geo = Trending.currentCountry
        guard trendingOn, Trending.needsFetch(geo: geo) else { return }
        remoteTask = Task { [weak self] in
            let terms = await Trending.fetch(geo: geo)
            guard !Task.isCancelled, let self, !terms.isEmpty else { return }
            let kept = self.rows.filter { if case .trending = $0 { false } else if case .trendingHeader = $0 { false } else { true } }
            self.rows = kept + self.trendingRows(terms)
            self.table.reloadData()
        }
    }

    private func complete(_ t: String) {
        var next: [Row] = []
        if let url = Browser.classify(t) {
            let kind = (try? CtCore.call("omnibox.classifyInput", ["text": t]) as? [String: Any])?.keys.first
            next.append(.enter(title: kind == "Search" ? t : url.absoluteString, open: t, search: kind == "Search"))
        }
        let local = (try? CtCore.call("omnibox.localSuggestions", ["text": t, "limit": incognito ? 4 : 6]) as? [[String: Any]]) ?? []
        for s in local {
            guard let url = s["url"] as? String else { continue }
            next.append(.local(title: s["title"] as? String ?? url, url: url, bookmark: (s["source"] as? String) == "Bookmark"))
        }
        rows = next
        table.reloadData()
        guard !incognito,
              let address = (try? CtCore.call("omnibox.suggestRequestUrl", ["text": t])) as? String,
              let url = URL(string: address) else { return }
        remoteTask = Task { [weak self] in
            try? await Task.sleep(for: .milliseconds(150))
            guard !Task.isCancelled, let (data, _) = try? await SecureDns.shared.appSession.data(from: url), !Task.isCancelled,
                  let body = String(data: data, encoding: .utf8),
                  let words = try? CtCore.call("omnibox.parseRemoteSuggestions", ["body": body]) as? [String],
                  let self else { return }
            let shown = Set(self.rows.compactMap { if case .enter(_, let open, _) = $0 { open.lowercased() } else { nil } })
            self.rows += words.filter { !shown.contains($0.lowercased()) }.prefix(5).map(Row.remote)
            self.table.reloadData()
        }
    }

    // MARK: Table

    func tableView(_ tableView: UITableView, numberOfRowsInSection section: Int) -> Int { rows.count }

    func tableView(_ tableView: UITableView, cellForRowAt indexPath: IndexPath) -> UITableViewCell {
        let cell = UITableViewCell(style: .subtitle, reuseIdentifier: nil)
        cell.backgroundColor = .clear
        var content = cell.defaultContentConfiguration()
        content.textProperties.font = Theme.font(.body)
        content.textProperties.color = Theme.color(.ink, incognito: incognito)
        content.textProperties.numberOfLines = 1
        content.secondaryTextProperties.font = Theme.font(.caption)
        content.secondaryTextProperties.color = Theme.color(.inkMuted, incognito: incognito)
        content.secondaryTextProperties.numberOfLines = 1
        content.imageProperties.tintColor = Theme.color(.inkMuted, incognito: incognito)
        content.imageProperties.maximumSize = CGSize(width: 20, height: 20)
        content.imageToTextPadding = 16
        switch rows[indexPath.row] {
        case let .enter(title, _, search):
            content.text = title
            content.image = UIImage(systemName: search ? "magnifyingglass" : "globe")
        case let .local(title, url, bookmark):
            content.text = title
            content.secondaryText = url
            content.image = UIImage(systemName: bookmark ? "star" : "clock")
        case let .remote(text):
            content.text = text
            content.image = UIImage(systemName: "magnifyingglass")
        case let .trendingHeader(title):
            content.text = title
            content.textProperties.font = Theme.font(.caption)
            content.textProperties.color = Theme.color(.inkMuted, incognito: incognito)
            cell.accessibilityTraits = .header
            cell.selectionStyle = .none
        case let .trending(text):
            content.text = text
            content.image = UIImage(systemName: "chart.line.uptrend.xyaxis")
        case .paste:
            content.text = L("paste_and_go")
            content.image = UIImage(systemName: "doc.on.clipboard")
            cell.accessoryView = pasteControl
        case let .page(title, url):
            content.text = title.isEmpty ? url : title
            content.secondaryText = url
            content.image = UIImage(systemName: "doc.text")
            let copy = UIButton(type: .system)
            copy.setImage(UIImage(systemName: "doc.on.doc"), for: .normal)
            copy.accessibilityLabel = L("copy_link")
            copy.addAction(UIAction { [weak self] _ in self?.onCopy?(url) }, for: .touchUpInside)
            let share = UIButton(type: .system)
            share.setImage(UIImage(systemName: "square.and.arrow.up"), for: .normal)
            share.accessibilityLabel = L("share")
            share.addAction(UIAction { [weak self] _ in self?.onShare?(url) }, for: .touchUpInside)
            let buttons = UIStackView(arrangedSubviews: [copy, share])
            buttons.spacing = 8
            buttons.frame = CGRect(x: 0, y: 0, width: 88, height: 44)
            for b in [copy, share] { b.tintColor = Theme.color(.ink, incognito: incognito) }
            cell.accessoryView = buttons
        }
        cell.contentConfiguration = content
        return cell
    }

    func tableView(_ tableView: UITableView, shouldHighlightRowAt indexPath: IndexPath) -> Bool {
        if case .trendingHeader = rows[indexPath.row] { return false }
        return true
    }

    func tableView(_ tableView: UITableView, trailingSwipeActionsConfigurationForRowAt indexPath: IndexPath) -> UISwipeActionsConfiguration? {
        guard rows.indices.contains(indexPath.row),
              case let .local(_, url, bookmark) = rows[indexPath.row],
              !bookmark else { return nil }
        let remove = UIContextualAction(style: .destructive, title: L("remove_from_history")) { [weak self] _, _, complete in
            guard let self, self.onRemoveHistory?(url) == true else {
                complete(false)
                return
            }
            // The list may have changed since the swipe: find the row again by its address.
            if let row = self.rows.firstIndex(where: { if case let .local(_, u, false) = $0 { u == url } else { false } }) {
                self.rows.remove(at: row)
                tableView.deleteRows(at: [IndexPath(row: row, section: 0)], with: .automatic)
            }
            complete(true)
        }
        remove.image = UIImage(systemName: "trash")
        return UISwipeActionsConfiguration(actions: [remove])
    }

    func tableView(_ tableView: UITableView, didSelectRowAt indexPath: IndexPath) {
        tableView.deselectRow(at: indexPath, animated: false)
        Haptics.play(.tap)
        switch rows[indexPath.row] {
        case let .enter(_, open, _): onOpen?(open)
        case let .local(_, url, _): onOpen?(url)
        case let .remote(text), let .trending(text): onOpen?(text)
        case .trendingHeader: return
        case .page: onDismiss?()
        case .paste:
            // Outside the paste button iOS asks first.
            if let url = UIPasteboard.general.url { onOpen?(url.absoluteString) }
        }
    }

    private func makePasteControl() -> UIPasteControl {
        let config = UIPasteControl.Configuration()
        config.displayMode = .iconAndLabel
        config.cornerStyle = .capsule
        config.baseBackgroundColor = Theme.color(.accent, incognito: incognito)
        config.baseForegroundColor = Theme.color(.onAccent, incognito: incognito)
        let control = UIPasteControl(configuration: config)
        control.target = self
        control.frame = CGRect(origin: .zero, size: control.sizeThatFits(CGSize(width: 140, height: 40)))
        return control
    }

    /// The paste button's result goes where a typed address goes.
    override func paste(itemProviders: [NSItemProvider]) {
        guard let item = itemProviders.first else { return }
        if item.canLoadObject(ofClass: URL.self) {
            _ = item.loadObject(ofClass: URL.self) { [weak self] url, _ in
                guard let text = url?.absoluteString else { return }
                Task { @MainActor in self?.onOpen?(text) }
            }
        } else if item.canLoadObject(ofClass: String.self) {
            _ = item.loadObject(ofClass: String.self) { [weak self] text, _ in
                guard let text, !text.isEmpty else { return }
                Task { @MainActor in self?.onOpen?(text) }
            }
        }
    }
}
