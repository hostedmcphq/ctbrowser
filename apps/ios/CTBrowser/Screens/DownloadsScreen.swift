import QuickLookThumbnailing
import UIKit

/// Downloads (Android `DownloadsScreen`, spec §3.6, docs/decisions/2026-12-06-halaman-unduhan.md):
/// the storage the files take, a tab for each kind of file there is, files under their day with
/// the newest first, finished pictures and videos as cards with their thumbnail, and a search over
/// names and sites. A tap opens a finished file in Quick Look; ⋯ shares, renames or deletes it.
@MainActor
final class DownloadsScreen: ListScreen, UISearchResultsUpdating {
    private weak var host: ScreenHost?
    private var items: [DownloadItem] = []
    private var kind: DownloadKind?
    private var query = ""
    private var thumbs: [Int64: UIImage] = [:]
    private var noThumb: Set<Int64> = []
    private var reading: Set<Int64> = []
    private let storage = UILabel()
    nonisolated(unsafe) private var observer: NSObjectProtocol?

    init(host: ScreenHost) {
        self.host = host
        super.init(title: L("downloads"))
        let search = UISearchController(searchResultsController: nil)
        search.obscuresBackgroundDuringPresentation = false
        search.searchBar.placeholder = L("search_downloads")
        search.searchResultsUpdater = self
        navigationItem.searchController = search
        navigationItem.hidesSearchBarWhenScrolling = true
        storage.font = Theme.font(.caption)
        storage.textColor = Theme.color(.inkMuted)
        storage.numberOfLines = 0
        load()
        observer = NotificationCenter.default.addObserver(forName: .ctDownloadsChanged, object: nil, queue: .main) { [weak self] _ in
            MainActor.assumeIsolated {
                guard let self else { return }
                self.items = self.manager?.all() ?? []
                if self.isViewLoaded { self.reload() }
            }
        }
    }

    deinit {
        if let observer { NotificationCenter.default.removeObserver(observer) }
    }

    private var manager: DownloadManager? { host?.browser.downloads }

    override func viewWillAppear(_ animated: Bool) {
        super.viewWillAppear(animated)
        // Back from the Files app, where a file may have gone.
        if isViewLoaded {
            load()
            reload()
        }
    }

    private func load() {
        manager?.dropMissing()
        items = manager?.all() ?? []
    }

    func updateSearchResults(for controller: UISearchController) {
        search(controller.searchBar.text ?? "")
    }

    // MARK: Building

    private func kindOf(_ d: DownloadItem) -> DownloadKind { DownloadKind.of(mime: d.mime, fileName: d.fileName) }

    private func site(_ d: DownloadItem) -> String {
        Browser.site(of: d.url.hasPrefix("blob:") ? String(d.url.dropFirst(5)) : d.url) ?? ""
    }

    private var shown: [DownloadItem] {
        let q = query.lowercased()
        return items.filter { d in
            (kind == nil || kindOf(d) == kind) && (q.isEmpty || d.fileName.lowercased().contains(q) || site(d).lowercased().contains(q))
        }
    }

    override func build() {
        guard !items.isEmpty else { return note(L("files_you_download_show_up_here")) }
        let kinds = Set(items.map(kindOf))
        if let k = kind, !kinds.contains(k) { kind = nil }
        storage.text = storageText
        storage.accessibilityLabel = storageText
        add(padded(storage, top: 0, bottom: 4))
        add(chips(kinds))
        let files = shown
        guard !files.isEmpty else { return note(L("no_downloads_match")) }
        let calendar = Calendar.current
        var day: Date?
        for d in files {
            let started = Date(timeIntervalSince1970: TimeInterval(d.createdAt) / 1000)
            let today = calendar.startOfDay(for: started)
            if today != day {
                day = today
                section(DownloadKind.dayLabel(started, locale: Locale.current))
            }
            if pictured(d) { add(card(d)) } else { add(row(d)) }
        }
    }

    /// "581 MB used of 496 GB": the finished files against the phone's storage.
    var storageText: String {
        let used = items.filter { $0.status == "Done" }.reduce(Int64(0)) { $0 + ($1.total ?? 0) }
        let total = (try? URL.documentsDirectory.resourceValues(forKeys: [.volumeTotalCapacityKey]).volumeTotalCapacity).map { Int64($0 ?? 0) } ?? 0
        return total > 0 ? L("x_used_of_x", DownloadManager.size(used), DownloadManager.size(total)) : DownloadManager.size(used)
    }

    private func padded(_ view: UIView, top: CGFloat, bottom: CGFloat) -> UIView {
        let box = UIView()
        view.translatesAutoresizingMaskIntoConstraints = false
        box.addSubview(view)
        NSLayoutConstraint.activate([
            view.topAnchor.constraint(equalTo: box.topAnchor, constant: top),
            view.bottomAnchor.constraint(equalTo: box.bottomAnchor, constant: -bottom),
            view.leadingAnchor.constraint(equalTo: box.leadingAnchor, constant: 20),
            view.trailingAnchor.constraint(equalTo: box.trailingAnchor, constant: -20),
        ])
        box.accessibilityLabel = view.accessibilityLabel
        return box
    }

    // MARK: Tabs

    /// The tabs on screen: All, then a tab for each kind of file there is.
    private(set) var chipTitles: [String] = []

    private func chips(_ kinds: Set<DownloadKind>) -> UIView {
        let tabs: [DownloadKind?] = [nil] + DownloadKind.allCases.filter { kinds.contains($0) }
        chipTitles = tabs.map { $0?.title ?? L("all") }
        let stack = UIStackView(arrangedSubviews: tabs.map(chip))
        stack.spacing = 8
        stack.alignment = .center
        let scroll = UIScrollView()
        scroll.showsHorizontalScrollIndicator = false
        stack.translatesAutoresizingMaskIntoConstraints = false
        scroll.addSubview(stack)
        NSLayoutConstraint.activate([
            stack.topAnchor.constraint(equalTo: scroll.contentLayoutGuide.topAnchor),
            stack.bottomAnchor.constraint(equalTo: scroll.contentLayoutGuide.bottomAnchor),
            stack.leadingAnchor.constraint(equalTo: scroll.contentLayoutGuide.leadingAnchor, constant: 20),
            stack.trailingAnchor.constraint(equalTo: scroll.contentLayoutGuide.trailingAnchor, constant: -20),
            stack.heightAnchor.constraint(equalTo: scroll.frameLayoutGuide.heightAnchor),
            scroll.heightAnchor.constraint(equalToConstant: 52),
        ])
        scroll.accessibilityLabel = chipTitles.joined(separator: ", ")
        return scroll
    }

    private func chip(_ k: DownloadKind?) -> UIButton {
        let on = k == kind
        var c = UIButton.Configuration.plain()
        c.title = k?.title ?? L("all")
        c.image = UIImage(systemName: on ? "checkmark" : (k?.symbol ?? "square.grid.2x2"))
        c.preferredSymbolConfigurationForImage = UIImage.SymbolConfiguration(pointSize: 13, weight: .semibold)
        c.imagePadding = 6
        c.contentInsets = NSDirectionalEdgeInsets(top: 7, leading: 12, bottom: 7, trailing: 14)
        c.baseForegroundColor = Theme.color(.ink)
        c.background.backgroundColor = on ? Theme.color(.accentPill) : .clear
        c.background.strokeColor = on ? .clear : Theme.color(.inkMuted).withAlphaComponent(0.35)
        c.background.strokeWidth = 1
        c.background.cornerRadius = 10
        c.titleTextAttributesTransformer = UIConfigurationTextAttributesTransformer {
            var a = $0
            a.font = Theme.font(on ? .label : .body).withSize(14)
            return a
        }
        let button = UIButton(configuration: c, primaryAction: UIAction { [weak self] _ in self?.select(k) })
        // 36 pt to the eye; the row around it is 52 pt, so the finger has room.
        button.heightAnchor.constraint(equalToConstant: 36).isActive = true
        button.setContentHuggingPriority(.required, for: .horizontal)
        button.isSelected = on
        Haptics.feel(.select, [button])
        button.accessibilityTraits.insert(.button)
        if on { button.accessibilityTraits.insert(.selected) }
        return button
    }

    // MARK: Rows and cards

    private func status(_ d: DownloadItem, _ running: (received: Int64, total: Int64?)?) -> String {
        switch d.status {
        case "Pending": return L("waiting_to_start")
        case "Running":
            let got = DownloadManager.size(running?.received ?? 0)
            if let total = running?.total ?? d.total, total > 0 { return L("x_of_x", got, DownloadManager.size(total)) }
            return L("downloading_x_2", got)
        case "Paused": return L("paused_waiting_for_the_network")
        case "Done":
            return [d.total.map(DownloadManager.size), site(d)].compactMap { $0 }.filter { !$0.isEmpty }.joined(separator: " • ")
        case "Cancelled": return L("cancelled")
        default: return L("failed")
        }
    }

    private func row(_ d: DownloadItem) -> Item {
        let running = manager?.progress(of: d.id)
        let fraction = running.flatMap { r in r.total.map { Double(r.received) / Double(max($0, 1)) } }
        return Item(title: d.fileName, subtitle: status(d, running), symbol: d.active ? "arrow.down.circle" : kindOf(d).symbol,
                    trailingSymbol: d.active ? "xmark" : "ellipsis",
                    trailingLabel: L(d.active ? "cancel_download_of_x" : "more_options_for_x", d.fileName),
                    trailingAction: d.active ? { [weak self] in self?.manager?.cancel(d) } : nil,
                    trailingMenu: d.active ? nil : { [weak self] in self?.menu(d) ?? UIMenu() },
                    progress: d.status == "Running" ? (fraction ?? 0) : nil,
                    dimmed: d.status == "Failed" || d.status == "Cancelled",
                    onTap: d.status == "Done" ? { [weak self] in self?.open(d) } : nil,
                    menu: d.active ? nil : { [weak self] in self?.menu(d) ?? UIMenu() })
    }

    /// A finished picture or video whose thumbnail could be read (or is still being read).
    private func pictured(_ d: DownloadItem) -> Bool {
        let k = kindOf(d)
        guard d.status == "Done", k == .image || k == .video, !noThumb.contains(d.id) else { return false }
        if thumbs[d.id] == nil { read(d) }
        return true
    }

    private func read(_ d: DownloadItem) {
        guard !reading.contains(d.id), let url = manager?.file(of: d) else {
            if manager?.file(of: d) == nil { noThumb.insert(d.id) }
            return
        }
        reading.insert(d.id)
        let width = view.bounds.width > 0 ? view.bounds.width : 390
        let request = QLThumbnailGenerator.Request(fileAt: url, size: CGSize(width: width, height: width * 9 / 16),
                                                   scale: traitCollection.displayScale, representationTypes: .thumbnail)
        let id = d.id
        QLThumbnailGenerator.shared.generateBestRepresentation(for: request) { [weak self] thumbnail, _ in
            let image = thumbnail?.uiImage
            DispatchQueue.main.async {
                MainActor.assumeIsolated {
                    guard let self else { return }
                    self.reading.remove(id)
                    if let image { self.thumbs[id] = image } else { self.noThumb.insert(id) }
                    self.reload()
                }
            }
        }
    }

    /// True when the card of `name` shows its thumbnail (tests).
    func hasThumbnail(_ name: String) -> Bool {
        items.first { $0.fileName == name }.map { thumbs[$0.id] != nil } ?? false
    }

    /// A picture or video: its thumbnail across the width, then the name and "size • site".
    private func card(_ d: DownloadItem) -> UIView {
        let box = UIView()
        let card = UIView()
        card.backgroundColor = Theme.color(.field)
        card.layer.cornerRadius = 20
        card.layer.cornerCurve = .continuous
        card.clipsToBounds = true
        let picture = UIImageView(image: thumbs[d.id])
        picture.contentMode = .scaleAspectFill
        picture.clipsToBounds = true
        picture.backgroundColor = Theme.color(.line)
        picture.isAccessibilityElement = false
        let name = UILabel()
        name.text = d.fileName
        name.font = Theme.font(.body)
        name.textColor = Theme.color(.ink)
        name.lineBreakMode = .byTruncatingMiddle
        let state = UILabel()
        state.text = status(d, nil)
        state.font = Theme.font(.caption)
        state.textColor = Theme.color(.inkMuted)
        let words = UIStackView(arrangedSubviews: [name, state])
        words.axis = .vertical
        words.spacing = 2
        words.isAccessibilityElement = true
        words.accessibilityLabel = "\(d.fileName), \(status(d, nil))"
        words.accessibilityTraits = .button
        var more = UIButton.Configuration.plain()
        more.image = UIImage(systemName: "ellipsis")
        more.baseForegroundColor = Theme.color(.inkMuted)
        let menuButton = UIButton(configuration: more)
        menuButton.menu = menu(d)
        menuButton.showsMenuAsPrimaryAction = true
        menuButton.accessibilityLabel = L("more_options_for_x", d.fileName)
        words.setContentHuggingPriority(.defaultLow, for: .horizontal)
        menuButton.setContentHuggingPriority(.required, for: .horizontal)
        let bottom = UIStackView(arrangedSubviews: [words, menuButton])
        bottom.alignment = .center
        bottom.spacing = 8
        for v in [picture, bottom, card] as [UIView] { v.translatesAutoresizingMaskIntoConstraints = false }
        card.addSubview(picture)
        card.addSubview(bottom)
        box.addSubview(card)
        var constraints = [
            card.topAnchor.constraint(equalTo: box.topAnchor, constant: 6),
            card.bottomAnchor.constraint(equalTo: box.bottomAnchor, constant: -6),
            card.leadingAnchor.constraint(equalTo: box.leadingAnchor, constant: 16),
            card.trailingAnchor.constraint(equalTo: box.trailingAnchor, constant: -16),
            picture.topAnchor.constraint(equalTo: card.topAnchor),
            picture.leadingAnchor.constraint(equalTo: card.leadingAnchor),
            picture.trailingAnchor.constraint(equalTo: card.trailingAnchor),
            picture.heightAnchor.constraint(equalTo: picture.widthAnchor, multiplier: 9.0 / 16.0),
            bottom.topAnchor.constraint(equalTo: picture.bottomAnchor, constant: 10),
            bottom.leadingAnchor.constraint(equalTo: card.leadingAnchor, constant: 16),
            bottom.trailingAnchor.constraint(equalTo: card.trailingAnchor, constant: -4),
            bottom.bottomAnchor.constraint(equalTo: card.bottomAnchor, constant: -10),
            menuButton.widthAnchor.constraint(greaterThanOrEqualToConstant: 44),
            menuButton.heightAnchor.constraint(greaterThanOrEqualToConstant: 44),
        ]
        if kindOf(d) == .video {
            let play = UIImageView(image: UIImage(systemName: "play.fill"))
            play.tintColor = Theme.rgb(0x0F1A2B)
            play.contentMode = .center
            play.backgroundColor = .white
            play.layer.cornerRadius = 28
            play.isAccessibilityElement = false
            play.translatesAutoresizingMaskIntoConstraints = false
            card.addSubview(play)
            constraints += [
                play.centerXAnchor.constraint(equalTo: picture.centerXAnchor),
                play.centerYAnchor.constraint(equalTo: picture.centerYAnchor),
                play.widthAnchor.constraint(equalToConstant: 56),
                play.heightAnchor.constraint(equalToConstant: 56),
            ]
        }
        NSLayoutConstraint.activate(constraints)
        card.addGestureRecognizer(UITapGestureRecognizer(target: self, action: #selector(cardTapped(_:))))
        card.tag = Int(truncatingIfNeeded: d.id)
        box.accessibilityLabel = d.fileName
        return box
    }

    @objc private func cardTapped(_ gesture: UITapGestureRecognizer) {
        guard let id = gesture.view?.tag, let d = items.first(where: { Int(truncatingIfNeeded: $0.id) == id }) else { return }
        open(d)
    }

    // MARK: Actions

    /// Shows only `kind`'s files; nil shows all.
    func select(_ kind: DownloadKind?) {
        self.kind = kind
        reload()
    }

    /// Filters by file name and site (the search field; tests).
    func search(_ text: String) {
        let q = text.trimmingCharacters(in: .whitespaces)
        guard q != query else { return }
        query = q
        reload()
    }

    private func menu(_ d: DownloadItem) -> UIMenu {
        var actions: [UIMenuElement] = []
        if d.status == "Done" {
            actions += [
                UIAction(title: L("open"), image: UIImage(systemName: "doc.text.magnifyingglass")) { [weak self] _ in self?.open(d) },
                UIAction(title: L("share"), image: UIImage(systemName: "square.and.arrow.up")) { [weak self] _ in
                    self?.manager?.share(d, from: nil)
                },
                UIAction(title: L("rename"), image: UIImage(systemName: "pencil")) { [weak self] _ in self?.askRename(d) },
                UIAction(title: L("delete_file"), image: UIImage(systemName: "trash"), attributes: .destructive) { [weak self] _ in
                    self?.deleteFile(d)
                },
            ]
        }
        actions.append(UIAction(title: L("remove_from_list"), image: UIImage(systemName: "xmark")) { [weak self] _ in
            self?.manager?.remove(d, withFile: false)
        })
        return UIMenu(children: actions)
    }

    private func open(_ d: DownloadItem) {
        if manager?.open(d) != true { showSnack(L("no_app_on_this_phone_can_4", d.fileName)) }
    }

    private func askRename(_ d: DownloadItem) {
        promptSheet(on: self, title: L("rename"), placeholder: L("file_name"), action: L("rename"), initial: d.fileName) { [weak self] name in
            self?.rename(d, to: name)
        }
    }

    private func rename(_ d: DownloadItem, to name: String) {
        guard manager?.rename(d, to: name) != nil else { return showSnack(L("could_not_rename_ios", d.fileName)) }
        items = manager?.all() ?? []
        reload()
    }

    private func deleteFile(_ d: DownloadItem) {
        manager?.remove(d, withFile: true)
        items = manager?.all() ?? []
        thumbs[d.id] = nil
        reload()
        showSnack(L("deleted_x_2", d.fileName))
    }

    /// The row named `title` (tests).
    func rename(title: String, to name: String) {
        if let d = items.first(where: { $0.fileName == title }) { rename(d, to: name) }
    }

    func deleteFile(title: String) {
        if let d = items.first(where: { $0.fileName == title }) { deleteFile(d) }
    }
}
