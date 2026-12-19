import UIKit

/// A data screen in the Settings style (DESIGN.md §5): large title, full-width rows without cards,
/// section titles 13/600 `accent`, icons `inkMuted` (the main row `accent`), the chosen value before
/// the chevron, separators indented 56 pt. Subclasses add rows in `build()`.
@MainActor
class ListScreen: UIViewController, UICollectionViewDelegate {
    struct Tile {
        var icon: String
        var title: String
        var subtitle: String?
        var value: String?
        var accent = false
        var isOn: Bool?
        var enabled = true
        /// A group that folds open (Filter lists): chevron down or up instead of the link arrow.
        var expanded: Bool?
        /// Before `onSwitch`, so a trailing closure is the tap.
        var onTap: (() -> Void)?
        var onSwitch: ((Bool) -> Void)?
    }

    /// A page, folder or file: Bookmarks, History, Downloads.
    struct Item {
        var title: String
        var subtitle: String?
        /// Address for the letter-on-tint icon (the new tab page's tiles); nil with `symbol`.
        var site: String?
        var symbol: String?
        /// A picture of its own (a profile's avatar), 40 pt.
        var image: UIImage?
        var trailingText: String?
        var trailingSymbol: String?
        var trailingLabel: String?
        var trailingAction: (() -> Void)?
        var trailingMenu: (() -> UIMenu)?
        var progress: Double?
        var dimmed = false
        /// Unread (Reading list): a `accent` dot on the icon's corner.
        var dot = false
        var onTap: (() -> Void)?
        var menu: (() -> UIMenu)?
    }

    enum Row {
        case section(String)
        case note(String)
        case tile(Tile)
        case item(Item)
        /// A view of the screen's own (a header, a level picker); its accessibility label is its title.
        case view(UIView)
    }

    private(set) var rows: [Row] = []
    private(set) var list: UICollectionView!
    /// A view above the list (search field), set before `viewDidLoad`.
    var topAccessory: UIView?

    init(title: String) {
        super.init(nibName: nil, bundle: nil)
        self.title = title
        navigationItem.largeTitleDisplayMode = .always
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) is not used") }

    /// Every row's visible text, for tests and accessibility checks.
    var titles: [String] {
        rows.map {
            switch $0 {
            case .section(let t), .note(let t): t
            case .tile(let t): t.title
            case .item(let i): i.title
            case .view(let v): v.accessibilityLabel ?? ""
            }
        }
    }

    /// The switch or link row titled `title`.
    func tile(_ title: String) -> Tile? {
        for row in rows { if case .tile(let t) = row, t.title == title { return t } }
        return nil
    }

    /// The page, folder or file row titled `title`.
    func item(_ title: String) -> Item? {
        for row in rows { if case .item(let i) = row, i.title == title { return i } }
        return nil
    }

    // MARK: Building

    /// Adds the rows; called by `reload()`.
    func build() {}

    func reload() {
        rows.removeAll()
        build()
        list?.reloadData()
    }

    func section(_ title: String) { rows.append(.section(title)) }
    func note(_ text: String) { rows.append(.note(text)) }
    func add(_ tile: Tile) { rows.append(.tile(tile)) }
    func add(_ item: Item) { rows.append(.item(item)) }
    func add(_ view: UIView) { rows.append(.view(view)) }

    // MARK: View

    override func viewDidLoad() {
        super.viewDidLoad()
        view.backgroundColor = Theme.color(.paper)
        var config = UICollectionLayoutListConfiguration(appearance: .plain)
        config.backgroundColor = Theme.color(.paper)
        config.separatorConfiguration.color = Theme.color(.line)
        config.itemSeparatorHandler = { [weak self] path, separator in
            var s = separator
            s.topSeparatorVisibility = .hidden
            s.bottomSeparatorVisibility = self?.separated(path.item) == true ? .visible : .hidden
            s.bottomSeparatorInsets = NSDirectionalEdgeInsets(top: 0, leading: 56, bottom: 0, trailing: 0)
            return s
        }
        list = UICollectionView(frame: .zero, collectionViewLayout: UICollectionViewCompositionalLayout.list(using: config))
        list.backgroundColor = Theme.color(.paper)
        list.delegate = self
        list.dataSource = dataSource
        list.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(list)
        var top = view.safeAreaLayoutGuide.topAnchor
        if let accessory = topAccessory {
            accessory.translatesAutoresizingMaskIntoConstraints = false
            view.addSubview(accessory)
            NSLayoutConstraint.activate([
                accessory.topAnchor.constraint(equalTo: view.safeAreaLayoutGuide.topAnchor, constant: 4),
                accessory.leadingAnchor.constraint(equalTo: view.leadingAnchor, constant: 16),
                accessory.trailingAnchor.constraint(equalTo: view.trailingAnchor, constant: -16),
            ])
            top = accessory.bottomAnchor
        }
        NSLayoutConstraint.activate([
            list.topAnchor.constraint(equalTo: top, constant: topAccessory == nil ? 0 : 8),
            list.leadingAnchor.constraint(equalTo: view.leadingAnchor),
            list.trailingAnchor.constraint(equalTo: view.trailingAnchor),
            list.bottomAnchor.constraint(equalTo: view.bottomAnchor),
        ])
        reload()
    }

    /// A line under row `i`: between two rows of the same kind.
    private func separated(_ i: Int) -> Bool {
        guard i + 1 < rows.count else { return false }
        switch (rows[i], rows[i + 1]) {
        case (.tile, .tile), (.item, .item): return true
        default: return false
        }
    }

    private lazy var dataSource = ListDataSource(owner: self)

    final class ListDataSource: NSObject, UICollectionViewDataSource {
        weak var owner: ListScreen?
        private let registration: UICollectionView.CellRegistration<UICollectionViewListCell, Int>

        init(owner: ListScreen) {
            self.owner = owner
            registration = UICollectionView.CellRegistration { [weak owner] cell, _, index in
                MainActor.assumeIsolated { owner?.configure(cell, index) }
            }
        }

        func collectionView(_ cv: UICollectionView, numberOfItemsInSection section: Int) -> Int {
            MainActor.assumeIsolated { owner?.rows.count ?? 0 }
        }

        func collectionView(_ cv: UICollectionView, cellForItemAt path: IndexPath) -> UICollectionViewCell {
            cv.dequeueConfiguredReusableCell(using: registration, for: path, item: path.item)
        }
    }

    // MARK: Cells

    private func configure(_ cell: UICollectionViewListCell, _ index: Int) {
        guard index < rows.count else { return }
        var background: UIBackgroundConfiguration
        if #available(iOS 18.0, *) { background = .listCell() } else { background = .listPlainCell() }
        background.backgroundColor = Theme.color(.paper)
        cell.backgroundConfiguration = background
        cell.accessories = []
        switch rows[index] {
        case .section(let title):
            var c = UIListContentConfiguration.cell()
            c.text = title
            c.textProperties.font = Theme.font(.label, size: 13)
            c.textProperties.color = Theme.color(.accent)
            c.directionalLayoutMargins = NSDirectionalEdgeInsets(top: 20, leading: 16, bottom: 4, trailing: 16)
            cell.contentConfiguration = c
            cell.accessibilityTraits = .header
        case .note(let text):
            var c = UIListContentConfiguration.cell()
            c.text = text
            c.textProperties.font = Theme.font(.caption)
            c.textProperties.color = Theme.color(.inkMuted)
            c.directionalLayoutMargins = NSDirectionalEdgeInsets(top: 8, leading: 16, bottom: 12, trailing: 16)
            cell.contentConfiguration = c
            cell.accessibilityTraits = .staticText
        case .tile(let t):
            configureTile(cell, t)
        case .item(let item):
            configureItem(cell, item)
        case .view(let v):
            cell.contentConfiguration = ViewContent(view: v)
            cell.accessibilityTraits = []
        }
    }

    private func configureTile(_ cell: UICollectionViewListCell, _ t: Tile) {
        var c = UIListContentConfiguration.subtitleCell()
        // An empty icon keeps the indent: the row lines up under a group's title.
        c.image = t.icon.isEmpty ? Self.blank : UIImage(systemName: t.icon)
        c.imageProperties.tintColor = Theme.color(t.accent ? .accent : .inkMuted)
        c.imageProperties.reservedLayoutSize = CGSize(width: 24, height: 24)
        c.imageToTextPadding = 16
        c.text = t.title
        c.textProperties.font = Theme.font(t.accent ? .label : .body, size: 16)
        c.textProperties.color = Theme.color(t.enabled ? .ink : .disabled)
        c.secondaryText = t.subtitle
        c.secondaryTextProperties.font = Theme.font(.caption)
        c.secondaryTextProperties.color = Theme.color(.inkMuted)
        c.textToSecondaryTextVerticalPadding = 2
        c.directionalLayoutMargins = NSDirectionalEdgeInsets(top: 14, leading: 16, bottom: 14, trailing: 16)
        cell.contentConfiguration = c
        cell.accessibilityTraits = .button
        if let on = t.isOn {
            let toggle = UISwitch()
            toggle.isOn = on
            toggle.isEnabled = t.enabled
            toggle.onTintColor = Theme.color(.accent)
            toggle.accessibilityLabel = t.title
            let change = t.onSwitch
            toggle.addAction(UIAction { action in change?((action.sender as? UISwitch)?.isOn ?? false) }, for: .valueChanged)
            var accessories: [UICellAccessory] = []
            // A count beside a switch (the site sheet's blocked count), in the omnibox badge's colours.
            if let value = t.value {
                accessories.append(.customView(configuration: .init(customView: Self.countPill(value), placement: .trailing())))
                cell.accessibilityValue = value
            }
            accessories.append(.customView(configuration: .init(customView: toggle, placement: .trailing())))
            cell.accessories = accessories
        } else if t.onTap != nil {
            var accessories: [UICellAccessory] = []
            if let value = t.value {
                accessories.append(.label(text: value, options: .init(font: Theme.font(.body, size: 15))))
            }
            if let open = t.expanded {
                let chevron = UIImageView(image: UIImage(systemName: open ? "chevron.up" : "chevron.down"))
                chevron.tintColor = Theme.color(.inkMuted)
                accessories.append(.customView(configuration: .init(customView: chevron, placement: .trailing())))
                cell.accessibilityValue = [t.value, L(open ? "expanded" : "collapsed")].compactMap { $0 }.joined(separator: ", ")
            } else {
                accessories.append(.disclosureIndicator(options: .init(tintColor: Theme.color(.inkMuted))))
                cell.accessibilityValue = t.value
            }
            cell.accessories = accessories
        }
    }

    private static let blank = UIGraphicsImageRenderer(size: CGSize(width: 24, height: 24)).image { _ in }

    /// `accent` capsule with the number in `onAccent` (DESIGN.md §1, the omnibox badge).
    private static func countPill(_ text: String) -> UIView {
        let label = UILabel()
        label.text = text
        label.font = Theme.font(.count, size: 14)
        label.textColor = Theme.color(.onAccent)
        label.textAlignment = .center
        label.translatesAutoresizingMaskIntoConstraints = false
        let pill = UIView()
        pill.backgroundColor = Theme.color(.accent)
        pill.layer.cornerRadius = 12
        pill.layer.cornerCurve = .continuous
        pill.isUserInteractionEnabled = false
        pill.addSubview(label)
        NSLayoutConstraint.activate([
            label.topAnchor.constraint(equalTo: pill.topAnchor, constant: 3),
            label.bottomAnchor.constraint(equalTo: pill.bottomAnchor, constant: -3),
            label.leadingAnchor.constraint(equalTo: pill.leadingAnchor, constant: 8),
            label.trailingAnchor.constraint(equalTo: pill.trailingAnchor, constant: -8),
            pill.widthAnchor.constraint(greaterThanOrEqualToConstant: 28),
        ])
        return pill
    }

    private func configureItem(_ cell: UICollectionViewListCell, _ item: Item) {
        var c = UIListContentConfiguration.subtitleCell()
        if let image = item.image {
            c.image = image
        } else if let site = item.site {
            c.image = Self.letter(for: site, title: item.title, dot: item.dot)
        } else if let symbol = item.symbol {
            c.image = Self.symbolTile(symbol)
        }
        c.imageProperties.reservedLayoutSize = CGSize(width: 40, height: 40)
        c.imageProperties.maximumSize = CGSize(width: 40, height: 40)
        c.imageToTextPadding = 16
        c.text = item.title
        c.textProperties.font = Theme.font(.body)
        c.textProperties.color = Theme.color(item.dimmed ? .inkMuted : .ink)
        c.textProperties.numberOfLines = 1
        c.secondaryText = item.subtitle
        c.secondaryTextProperties.font = Theme.font(.caption)
        c.secondaryTextProperties.color = Theme.color(.inkMuted)
        c.secondaryTextProperties.numberOfLines = 1
        c.directionalLayoutMargins = NSDirectionalEdgeInsets(top: 12, leading: 16, bottom: 12, trailing: 16)
        cell.contentConfiguration = c
        // One stack, so the order holds: progress, then text, then the button at the edge.
        // (Separate accessories let UIKit put a custom view before a label.)
        var pieces: [UIView] = []
        if let progress = item.progress {
            let bar = UIProgressView(progressViewStyle: .default)
            bar.progress = Float(progress)
            bar.progressTintColor = Theme.color(.accent)
            bar.widthAnchor.constraint(equalToConstant: 64).isActive = true
            pieces.append(bar)
        }
        if let text = item.trailingText {
            let label = UILabel()
            label.text = text
            label.font = Theme.font(.count)
            label.textColor = Theme.color(.inkMuted)
            label.setContentCompressionResistancePriority(.required, for: .horizontal)
            pieces.append(label)
        }
        if let symbol = item.trailingSymbol {
            let button = UIButton(type: .system)
            button.setImage(UIImage(systemName: symbol), for: .normal)
            button.tintColor = Theme.color(.inkMuted)
            button.accessibilityLabel = item.trailingLabel
            NSLayoutConstraint.activate([
                button.widthAnchor.constraint(equalToConstant: 44), button.heightAnchor.constraint(equalToConstant: 44),
            ])
            if let action = item.trailingAction {
                button.addAction(UIAction { _ in action() }, for: .touchUpInside)
            }
            if let menu = item.trailingMenu {
                button.menu = menu()
                button.showsMenuAsPrimaryAction = true
            }
            pieces.append(button)
        }
        var accessories: [UICellAccessory] = []
        if !pieces.isEmpty {
            let stack = UIStackView(arrangedSubviews: pieces)
            stack.axis = .horizontal
            stack.alignment = .center
            stack.spacing = 8
            stack.frame.size = stack.systemLayoutSizeFitting(UIView.layoutFittingCompressedSize)
            accessories.append(.customView(configuration: .init(customView: stack, placement: .trailing(),
                                                                reservedLayoutWidth: .actual)))
        }
        cell.accessories = accessories
        cell.accessibilityTraits = .button
    }

    /// The new tab page's tile: the site's letter in white on its tint, 40 pt.
    static func letter(for site: String, title: String, dot: Bool = false) -> UIImage {
        let host = URL(string: site)?.host() ?? site
        let domain = host.hasPrefix("www.") ? String(host.dropFirst(4)) : host
        let initial = (domain.first ?? title.first).map { String($0).uppercased() } ?? "?"
        return UIGraphicsImageRenderer(size: CGSize(width: 40, height: 40)).image { _ in
            let rect = CGRect(x: 0, y: 0, width: 40, height: 40)
            SiteTint.color(for: domain).setFill()
            UIBezierPath(roundedRect: rect, cornerRadius: 12).fill()
            let text = NSAttributedString(string: initial, attributes: [
                .font: Theme.font(.label, size: 18), .foregroundColor: UIColor.white,
            ])
            let size = text.size()
            text.draw(at: CGPoint(x: (40 - size.width) / 2, y: (40 - size.height) / 2))
            if dot {
                // Ringed in paper so it reads on any tint.
                let ring = UIBezierPath(ovalIn: CGRect(x: 26, y: 0, width: 14, height: 14))
                Theme.color(.paper).setFill()
                ring.fill()
                Theme.color(.accent).setFill()
                UIBezierPath(ovalIn: CGRect(x: 28, y: 2, width: 10, height: 10)).fill()
            }
        }
    }

    /// A folder or file icon in `accent` on `field`, 40 pt.
    static func symbolTile(_ symbol: String) -> UIImage {
        let field = Theme.color(.field), accent = Theme.color(.accent)
        return UIGraphicsImageRenderer(size: CGSize(width: 40, height: 40)).image { context in
            let rect = CGRect(x: 0, y: 0, width: 40, height: 40)
            field.setFill()
            UIBezierPath(roundedRect: rect, cornerRadius: 12).fill()
            let config = UIImage.SymbolConfiguration(pointSize: 18, weight: .regular)
            if let image = UIImage(systemName: symbol, withConfiguration: config)?.withTintColor(accent, renderingMode: .alwaysOriginal) {
                image.draw(at: CGPoint(x: (40 - image.size.width) / 2, y: (40 - image.size.height) / 2))
            }
            _ = context
        }
    }

    // MARK: Snack bar

    private var snackView: UIView?
    private var snackToken = 0
    private var snackUndo: (() -> Void)?
    /// The message on screen, for tests; nil when none.
    private(set) var snackText: String?

    /// A short message at the bottom for 4 s, with Undo when `undo` is given (docs/09 §2.4).
    func showSnack(_ text: String, undo: (() -> Void)? = nil) {
        snackView?.removeFromSuperview()
        snackText = text
        snackUndo = undo
        let bar = UIView()
        bar.backgroundColor = Theme.color(.ink)
        bar.layer.cornerRadius = 12
        let label = UILabel()
        label.text = text
        label.font = Theme.font(.body)
        label.textColor = Theme.color(.paper)
        label.numberOfLines = 2
        let stack = UIStackView(arrangedSubviews: [label])
        stack.spacing = 12
        stack.alignment = .center
        if undo != nil {
            let button = UIButton(type: .system)
            button.setTitle(L("undo"), for: .normal)
            button.titleLabel?.font = Theme.font(.label)
            button.tintColor = Theme.inverse(.accent)
            button.setContentHuggingPriority(.required, for: .horizontal)
            button.addAction(UIAction { [weak self] _ in self?.undoSnack() }, for: .touchUpInside)
            stack.addArrangedSubview(button)
        }
        for v in [bar, stack] { v.translatesAutoresizingMaskIntoConstraints = false }
        bar.addSubview(stack)
        view.addSubview(bar)
        NSLayoutConstraint.activate([
            bar.leadingAnchor.constraint(equalTo: view.leadingAnchor, constant: 12),
            bar.trailingAnchor.constraint(equalTo: view.trailingAnchor, constant: -12),
            bar.bottomAnchor.constraint(equalTo: view.safeAreaLayoutGuide.bottomAnchor, constant: -12),
            bar.heightAnchor.constraint(greaterThanOrEqualToConstant: 48),
            stack.leadingAnchor.constraint(equalTo: bar.leadingAnchor, constant: 16),
            stack.trailingAnchor.constraint(equalTo: bar.trailingAnchor, constant: -12),
            stack.topAnchor.constraint(equalTo: bar.topAnchor, constant: 8),
            stack.bottomAnchor.constraint(equalTo: bar.bottomAnchor, constant: -8),
        ])
        snackView = bar
        UIAccessibility.post(notification: .announcement, argument: text)
        snackToken += 1
        let token = snackToken
        DispatchQueue.main.asyncAfter(deadline: .now() + 4) { [weak self] in
            guard let self, self.snackToken == token else { return }
            self.hideSnack()
        }
    }

    /// Runs the snack bar's Undo.
    func undoSnack() {
        let undo = snackUndo
        hideSnack()
        undo?()
    }

    private func hideSnack() {
        snackView?.removeFromSuperview()
        snackView = nil
        snackText = nil
        snackUndo = nil
    }

    // MARK: UICollectionViewDelegate

    func collectionView(_ cv: UICollectionView, shouldHighlightItemAt path: IndexPath) -> Bool {
        switch rows[path.item] {
        case .tile(let t): t.onTap != nil && t.enabled
        case .item(let i): i.onTap != nil
        default: false
        }
    }

    func collectionView(_ cv: UICollectionView, willDisplay cell: UICollectionViewCell, forItemAt path: IndexPath) {
        willShowRow(path.item)
    }

    /// Row `index` is about to show: History loads older visits near the end.
    func willShowRow(_ index: Int) {}

    func collectionView(_ cv: UICollectionView, didSelectItemAt path: IndexPath) {
        cv.deselectItem(at: path, animated: true)
        tap(path.item)
    }

    /// Runs row `index`'s action, as a tap does.
    func tap(_ index: Int) {
        let action: (() -> Void)?
        switch rows[index] {
        case .tile(let t) where t.enabled: action = t.onTap
        case .item(let i): action = i.onTap
        default: action = nil
        }
        guard let action else { return }
        Haptics.play(.tap)
        action()
    }

    func collectionView(_ cv: UICollectionView, contextMenuConfigurationForItemsAt paths: [IndexPath],
                        point: CGPoint) -> UIContextMenuConfiguration? {
        guard let path = paths.first, case .item(let item) = rows[path.item], let menu = item.menu else { return nil }
        return UIContextMenuConfiguration(actionProvider: { _ in menu() })
    }
}

/// A list cell's content that is one ready-made view, edge to edge.
private struct ViewContent: UIContentConfiguration {
    let view: UIView

    func makeContentView() -> UIView & UIContentView { ViewContentView(self) }
    func updated(for state: UIConfigurationState) -> ViewContent { self }
}

private final class ViewContentView: UIView, UIContentView {
    var configuration: UIContentConfiguration {
        didSet { install() }
    }

    init(_ content: ViewContent) {
        configuration = content
        super.init(frame: .zero)
        // A cell left without its view (it moved to a newer cell) still has a size.
        let empty = heightAnchor.constraint(equalToConstant: 0)
        empty.priority = .defaultLow
        empty.isActive = true
        install()
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) is not used") }

    private func install() {
        guard let view = (configuration as? ViewContent)?.view, view.superview !== self else { return }
        subviews.forEach { $0.removeFromSuperview() }
        view.removeFromSuperview()
        view.translatesAutoresizingMaskIntoConstraints = false
        addSubview(view)
        NSLayoutConstraint.activate([
            view.topAnchor.constraint(equalTo: topAnchor),
            view.bottomAnchor.constraint(equalTo: bottomAnchor),
            view.leadingAnchor.constraint(equalTo: leadingAnchor),
            view.trailingAnchor.constraint(equalTo: trailingAnchor),
        ])
    }
}
