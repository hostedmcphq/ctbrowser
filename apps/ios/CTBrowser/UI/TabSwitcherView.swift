import UIKit

/// One card in the switcher: a tab on its own, or a group with its tabs (docs/09 §11.1).
enum SwitcherEntry {
    case tab(Tab)
    case group(TabGroup, [Tab])

    func contains(_ tab: Tab) -> Bool {
        switch self {
        case .tab(let t): t === tab
        case .group(_, let tabs): tabs.contains { $0 === tab }
        }
    }
}

/// The tab switcher (DESIGN.md §5, docs/09 §2.4): a two-column grid of cards, a two-option pill
/// for normal and incognito tabs, "Search your tabs", a New tab pill at the bottom. Swipe a card
/// sideways to close it; a group is one card at its first tab's place.
final class TabSwitcherView: UIView, UICollectionViewDataSource, UICollectionViewDelegate {
    var onSelect: ((Tab) -> Void)?
    var onGroup: ((TabGroup) -> Void)?
    var onNewTabGroup: (() -> Void)?
    var onClose: ((Tab) -> Void)?
    var onNewTab: ((Bool) -> Void)?
    var onCloseAll: ((Bool) -> Void)?
    var onRecentTabs: (() -> Void)?
    var onDismiss: (() -> Void)?
    /// Select mode's bar: the checked tabs, in tab order.
    var onCloseTabs: (([Tab]) -> Void)?
    var onBookmarkTabs: (([Tab]) -> Void)?

    private let store: TabStore
    private let header = UIView()
    let backButton = UIButton(type: .system)
    private let menuButton = UIButton(type: .system)
    private let pill = UIView()
    private let pillHighlight = UIView()
    private let normalButton = UIButton(type: .custom)
    private let incognitoButton = UIButton(type: .custom)
    private let normalBox = UILabel()
    private let search = UITextField()
    let newTabButton = UIButton(type: .system)
    let selectionLabel = UILabel()
    let selectionBar = UIStackView()
    let groupSelectedButton = UIButton(type: .system)
    let bookmarkSelectedButton = UIButton(type: .system)
    let closeSelectedButton = UIButton(type: .system)
    private var grid: UICollectionView!
    private var highlightLeading: NSLayoutConstraint!

    var showIncognito = false {
        didSet {
            if selecting {
                selecting = false
                selected = []
                renderSelection()
            }
            restyle()
            reload()
            refreshLock()
        }
    }

    /// Select mode (docs/09 §11.1): a tap checks a card, the bar acts on the checked tabs.
    private(set) var selecting = false
    private(set) var selected = Set<String>()

    var query = "" {
        didSet {
            if search.text != query { search.text = query }
            reload()
        }
    }

    private(set) var visibleTabs: [Tab] = []
    /// The cards: groups fold into one card, except while searching.
    private(set) var entries: [SwitcherEntry] = []

    init(store: TabStore) {
        self.store = store
        super.init(frame: .zero)
        build()
        restyle()
        reload()
        registerForTraitChanges([UITraitUserInterfaceStyle.self]) { (self: Self, _) in self.restyle() }
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) is not used") }

    /// The cards of one mode whose title or address contains the query.
    func reload() {
        let q = query.trimmingCharacters(in: .whitespaces).lowercased()
        visibleTabs = store.tabs(incognito: showIncognito).filter {
            q.isEmpty || $0.title.lowercased().contains(q) || $0.url.lowercased().contains(q)
        }
        entries = q.isEmpty && !selecting ? grouped(visibleTabs) : visibleTabs.map { .tab($0) }
        normalBox.text = "\(store.tabs(incognito: false).count)"
        grid?.reloadData()
    }

    private func grouped(_ list: [Tab]) -> [SwitcherEntry] {
        var seen = Set<String>()
        var out: [SwitcherEntry] = []
        for tab in list {
            guard let id = tab.groupId, let group = store.group(id: id) else {
                out.append(.tab(tab))
                continue
            }
            if seen.insert(id).inserted { out.append(.group(group, list.filter { $0.groupId == id })) }
        }
        return out
    }

    /// The frame of `tab`'s card in this view's space, for the zoom.
    func cardFrame(of tab: Tab) -> CGRect? {
        guard let i = entries.firstIndex(where: { $0.contains(tab) }) else { return nil }
        layoutIfNeeded()
        grid.layoutIfNeeded()
        let path = IndexPath(item: i, section: 0)
        grid.scrollToItem(at: path, at: .centeredVertically, animated: false)
        grid.layoutIfNeeded()
        guard let attributes = grid.layoutAttributesForItem(at: path) else { return nil }
        return grid.convert(attributes.frame, to: self)
    }

    private func build() {
        let layout = UICollectionViewCompositionalLayout { _, env in
            let item = NSCollectionLayoutItem(layoutSize: .init(widthDimension: .fractionalWidth(0.5), heightDimension: .fractionalHeight(1)))
            item.contentInsets = .init(top: 6, leading: 6, bottom: 6, trailing: 6)
            let width = env.container.effectiveContentSize.width / 2
            let group = NSCollectionLayoutGroup.horizontal(layoutSize: .init(widthDimension: .fractionalWidth(1), heightDimension: .absolute(width * 1.32 * 0.9)), subitems: [item])
            let section = NSCollectionLayoutSection(group: group)
            section.contentInsets = .init(top: 4, leading: 10, bottom: 96, trailing: 10)
            return section
        }
        grid = UICollectionView(frame: .zero, collectionViewLayout: layout)
        grid.backgroundColor = .clear
        grid.dataSource = self
        grid.delegate = self
        grid.keyboardDismissMode = .onDrag
        grid.register(TabCard.self, forCellWithReuseIdentifier: "card")
        grid.register(GroupCard.self, forCellWithReuseIdentifier: "group")

        backButton.setImage(UIImage(systemName: "arrow.backward"), for: .normal)
        backButton.accessibilityLabel = L("back_to_the_page")
        backButton.addAction(UIAction { [weak self] _ in
            guard let self else { return }
            if self.selecting { self.endSelecting() } else { self.onDismiss?() }
        }, for: .touchUpInside)
        menuButton.setImage(UIImage(systemName: "ellipsis"), for: .normal)
        menuButton.accessibilityLabel = L("more_options")
        menuButton.showsMenuAsPrimaryAction = true
        menuButton.menu = UIMenu(children: [UIDeferredMenuElement.uncached { [weak self] done in
            MainActor.assumeIsolated { done(self?.menuElements() ?? []) }
        }])

        pill.layer.cornerRadius = 20
        pillHighlight.layer.cornerRadius = 16
        normalBox.font = Theme.font(.label, size: 12)
        normalBox.textAlignment = .center
        normalBox.layer.borderWidth = 2
        normalBox.layer.cornerRadius = 5
        normalBox.isUserInteractionEnabled = false
        normalBox.translatesAutoresizingMaskIntoConstraints = false
        normalButton.addSubview(normalBox)
        normalButton.accessibilityLabel = L("tabs")
        incognitoButton.setImage(UIImage(systemName: "theatermasks"), for: .normal)
        incognitoButton.accessibilityLabel = L("incognito_tabs")
        normalButton.addAction(UIAction { [weak self] _ in self?.switchMode(false) }, for: .touchUpInside)
        incognitoButton.addAction(UIAction { [weak self] _ in self?.switchMode(true) }, for: .touchUpInside)

        search.placeholder = L("search_your_tabs")
        search.font = Theme.font(.body)
        search.clearButtonMode = .whileEditing
        search.returnKeyType = .search
        search.autocorrectionType = .no
        search.layer.cornerRadius = 24
        let glass = UIImageView(image: UIImage(systemName: "magnifyingglass"))
        glass.frame = CGRect(x: 16, y: 0, width: 20, height: 20)
        glass.contentMode = .scaleAspectFit
        let glassBox = UIView(frame: CGRect(x: 0, y: 0, width: 46, height: 20))
        glassBox.addSubview(glass)
        search.leftView = glassBox
        search.leftViewMode = .always
        search.addAction(UIAction { [weak self] _ in self?.query = self?.search.text ?? "" }, for: .editingChanged)

        var config = UIButton.Configuration.filled()
        config.title = L("new_tab")
        config.image = UIImage(systemName: "plus")
        config.imagePadding = 8
        config.cornerStyle = .capsule
        config.contentInsets = .init(top: 14, leading: 22, bottom: 14, trailing: 26)
        newTabButton.configuration = config
        newTabButton.addAction(UIAction { [weak self] _ in self.map { $0.onNewTab?($0.showIncognito) } }, for: .touchUpInside)

        selectionLabel.font = Theme.font(.label, size: 17)
        selectionLabel.isHidden = true
        buildSelectionBar()

        for v in [grid!, header, search, newTabButton, selectionBar] as [UIView] {
            v.translatesAutoresizingMaskIntoConstraints = false
            addSubview(v)
        }
        for v in [backButton, pill, menuButton, selectionLabel] as [UIView] {
            v.translatesAutoresizingMaskIntoConstraints = false
            header.addSubview(v)
        }
        for v in [pillHighlight, normalButton, incognitoButton] as [UIView] {
            v.translatesAutoresizingMaskIntoConstraints = false
            pill.addSubview(v)
        }
        highlightLeading = pillHighlight.leadingAnchor.constraint(equalTo: pill.leadingAnchor, constant: 4)
        NSLayoutConstraint.activate([
            header.topAnchor.constraint(equalTo: safeAreaLayoutGuide.topAnchor),
            header.leadingAnchor.constraint(equalTo: leadingAnchor),
            header.trailingAnchor.constraint(equalTo: trailingAnchor),
            header.heightAnchor.constraint(equalToConstant: 52),
            backButton.leadingAnchor.constraint(equalTo: header.leadingAnchor, constant: 4),
            backButton.centerYAnchor.constraint(equalTo: header.centerYAnchor),
            backButton.widthAnchor.constraint(equalToConstant: 48),
            backButton.heightAnchor.constraint(equalToConstant: 48),
            menuButton.trailingAnchor.constraint(equalTo: header.trailingAnchor, constant: -4),
            menuButton.centerYAnchor.constraint(equalTo: header.centerYAnchor),
            menuButton.widthAnchor.constraint(equalToConstant: 48),
            menuButton.heightAnchor.constraint(equalToConstant: 48),
            pill.centerXAnchor.constraint(equalTo: header.centerXAnchor),
            pill.centerYAnchor.constraint(equalTo: header.centerYAnchor),
            pill.widthAnchor.constraint(equalToConstant: 128),
            pill.heightAnchor.constraint(equalToConstant: 40),
            highlightLeading,
            pillHighlight.centerYAnchor.constraint(equalTo: pill.centerYAnchor),
            pillHighlight.widthAnchor.constraint(equalToConstant: 60),
            pillHighlight.heightAnchor.constraint(equalToConstant: 32),
            normalButton.leadingAnchor.constraint(equalTo: pill.leadingAnchor, constant: 4),
            normalButton.topAnchor.constraint(equalTo: pill.topAnchor),
            normalButton.bottomAnchor.constraint(equalTo: pill.bottomAnchor),
            normalButton.widthAnchor.constraint(equalToConstant: 60),
            incognitoButton.trailingAnchor.constraint(equalTo: pill.trailingAnchor, constant: -4),
            incognitoButton.topAnchor.constraint(equalTo: pill.topAnchor),
            incognitoButton.bottomAnchor.constraint(equalTo: pill.bottomAnchor),
            incognitoButton.widthAnchor.constraint(equalToConstant: 60),
            normalBox.centerXAnchor.constraint(equalTo: normalButton.centerXAnchor),
            normalBox.centerYAnchor.constraint(equalTo: normalButton.centerYAnchor),
            normalBox.widthAnchor.constraint(greaterThanOrEqualToConstant: 20),
            normalBox.heightAnchor.constraint(equalToConstant: 20),
            search.topAnchor.constraint(equalTo: header.bottomAnchor, constant: 4),
            search.leadingAnchor.constraint(equalTo: leadingAnchor, constant: 16),
            search.trailingAnchor.constraint(equalTo: trailingAnchor, constant: -16),
            search.heightAnchor.constraint(equalToConstant: 48),
            grid.topAnchor.constraint(equalTo: search.bottomAnchor, constant: 8),
            grid.leadingAnchor.constraint(equalTo: leadingAnchor),
            grid.trailingAnchor.constraint(equalTo: trailingAnchor),
            grid.bottomAnchor.constraint(equalTo: bottomAnchor),
            newTabButton.centerXAnchor.constraint(equalTo: centerXAnchor),
            newTabButton.bottomAnchor.constraint(equalTo: safeAreaLayoutGuide.bottomAnchor, constant: -16),
            selectionLabel.centerXAnchor.constraint(equalTo: header.centerXAnchor),
            selectionLabel.centerYAnchor.constraint(equalTo: header.centerYAnchor),
            selectionBar.leadingAnchor.constraint(equalTo: leadingAnchor, constant: 16),
            selectionBar.trailingAnchor.constraint(equalTo: trailingAnchor, constant: -16),
            selectionBar.bottomAnchor.constraint(equalTo: safeAreaLayoutGuide.bottomAnchor, constant: -12),
            selectionBar.heightAnchor.constraint(equalToConstant: 64),
        ])
        // Over the incognito side while it is locked (§3.9); the + stays above it.
        lockView.translatesAutoresizingMaskIntoConstraints = false
        lockView.isHidden = true
        lockView.onUnlock = { [weak self] in self?.onUnlock?() }
        insertSubview(lockView, aboveSubview: grid)
        NSLayoutConstraint.activate([
            lockView.topAnchor.constraint(equalTo: search.topAnchor),
            lockView.leadingAnchor.constraint(equalTo: leadingAnchor),
            lockView.trailingAnchor.constraint(equalTo: trailingAnchor),
            lockView.bottomAnchor.constraint(equalTo: bottomAnchor),
        ])
    }

    /// Incognito lock (§3.9): the incognito side shows the lock instead of its cards.
    let lockView = IncognitoLockView(otherTabs: false)
    var onUnlock: (() -> Void)?
    var locked = false {
        didSet { refreshLock() }
    }

    private func refreshLock() {
        let covered = locked && showIncognito
        lockView.isHidden = !covered
        grid?.accessibilityElementsHidden = covered
        search.isEnabled = !covered
        if covered { search.resignFirstResponder() }
    }

    private func buildSelectionBar() {
        selectionBar.axis = .horizontal
        selectionBar.distribution = .fillEqually
        selectionBar.layer.cornerRadius = 32
        selectionBar.isHidden = true
        let items: [(UIButton, String, String)] = [
            (groupSelectedButton, L("add_to_group"), "square.stack"),
            (bookmarkSelectedButton, L("bookmark"), "star"),
            (closeSelectedButton, L("close"), "xmark.square"),
        ]
        for (button, title, symbol) in items {
            var config = UIButton.Configuration.plain()
            config.image = UIImage(systemName: symbol)
            config.imagePlacement = .top
            config.imagePadding = 4
            config.attributedTitle = AttributedString(title, attributes: AttributeContainer([.font: Theme.font(.caption)]))
            button.configuration = config
            selectionBar.addArrangedSubview(button)
        }
        groupSelectedButton.showsMenuAsPrimaryAction = true
        groupSelectedButton.menu = UIMenu(children: [UIDeferredMenuElement.uncached { [weak self] done in
            MainActor.assumeIsolated { done(self?.groupSelectedMenu().children ?? []) }
        }])
        bookmarkSelectedButton.addAction(UIAction { [weak self] _ in
            guard let self else { return }
            let list = self.chosen.filter(Self.isPage)
            guard !list.isEmpty else { return }
            self.endSelecting()
            self.onBookmarkTabs?(list)
        }, for: .touchUpInside)
        closeSelectedButton.addAction(UIAction { [weak self] _ in
            guard let self else { return }
            let list = self.chosen
            guard !list.isEmpty else { return }
            self.endSelecting()
            self.onCloseTabs?(list)
        }, for: .touchUpInside)
    }

    // MARK: Select tabs

    func beginSelecting() {
        guard !selecting else { return }
        endEditing(true)
        selecting = true
        selected = []
        renderSelection()
        reload()
    }

    func endSelecting() {
        guard selecting else { return }
        selecting = false
        selected = []
        renderSelection()
        reload()
    }

    /// Checks `tab`, or unchecks it.
    func toggle(_ tab: Tab) {
        guard selecting else { return }
        if selected.remove(tab.id) == nil { selected.insert(tab.id) }
        renderSelection()
        grid?.reloadData()
    }

    /// The checked tabs, in tab order.
    private var chosen: [Tab] { store.tabs.filter { selected.contains($0.id) } }

    private static func isPage(_ tab: Tab) -> Bool {
        tab.url.lowercased().hasPrefix("http")
    }

    /// Add to group for the checked tabs: a new group, or one of their kind.
    func groupSelectedMenu() -> UIMenu {
        UIMenu(children: addElements(for: chosen) { [weak self] in self?.endSelecting() })
    }

    private func renderSelection() {
        let list = chosen
        pill.isHidden = selecting
        menuButton.isHidden = selecting
        selectionLabel.isHidden = !selecting
        selectionLabel.text = LP("x_selected", list.count)
        backButton.setImage(UIImage(systemName: selecting ? "xmark" : "arrow.backward"), for: .normal)
        backButton.accessibilityLabel = selecting ? L("stop_selecting") : L("back_to_the_page")
        newTabButton.isHidden = selecting
        selectionBar.isHidden = !selecting
        groupSelectedButton.isEnabled = !list.isEmpty
        bookmarkSelectedButton.isEnabled = list.contains(where: Self.isPage)
        closeSelectedButton.isEnabled = !list.isEmpty
    }

    private func switchMode(_ incognito: Bool) {
        guard incognito != showIncognito else { return }
        highlightLeading.constant = incognito ? 64 : 4
        let move = { self.pill.layoutIfNeeded() }
        if UIAccessibility.isReduceMotionEnabled || window == nil { move() } else {
            UIView.animate(withDuration: 0.18, delay: 0, options: .curveEaseOut, animations: move)
        }
        showIncognito = incognito
    }

    private func restyle() {
        let i = showIncognito
        highlightLeading?.constant = i ? 64 : 4
        backgroundColor = Theme.color(.paper, incognito: i)
        let ink = Theme.color(.ink, incognito: i)
        for b in [backButton, menuButton, incognitoButton] { b.tintColor = ink }
        pill.backgroundColor = Theme.color(.field, incognito: i)
        pillHighlight.backgroundColor = Theme.color(.paper, incognito: i)
        normalBox.textColor = ink
        normalBox.layer.borderColor = ink.resolvedColor(with: traitCollection).cgColor
        search.backgroundColor = Theme.color(.field, incognito: i)
        search.textColor = ink
        search.tintColor = Theme.color(.accent, incognito: i)
        search.leftView?.subviews.first?.tintColor = Theme.color(.inkMuted, incognito: i)
        search.attributedPlaceholder = NSAttributedString(string: L("search_your_tabs"), attributes: [
            .foregroundColor: Theme.color(.inkMuted, incognito: i), .font: Theme.font(.body),
        ])
        newTabButton.configuration?.baseBackgroundColor = Theme.color(.accent, incognito: i)
        newTabButton.configuration?.baseForegroundColor = Theme.color(.onAccent, incognito: i)
        newTabButton.configuration?.attributedTitle = AttributedString(L("new_tab"), attributes: AttributeContainer([.font: Theme.font(.label)]))
        selectionLabel.textColor = ink
        selectionBar.backgroundColor = ink
        let onInk = Theme.color(.paper, incognito: i)
        for button in [groupSelectedButton, bookmarkSelectedButton, closeSelectedButton] {
            button.configurationUpdateHandler = { b in
                b.configuration?.baseForegroundColor = onInk.withAlphaComponent(b.isEnabled ? 1 : 0.38)
            }
            button.setNeedsUpdateConfiguration()
        }
    }


    /// The switcher's ⋮ (docs/09 §11.1); the incognito side is shorter.
    func menuElements() -> [UIMenuElement] {
        let i = showIncognito
        var items: [UIMenuElement] = []
        if !i { items.append(UIAction(title: L("new_tab"), image: UIImage(systemName: "plus.square")) { [weak self] _ in self?.onNewTab?(false) }) }
        items.append(UIAction(title: L("new_incognito_tab"), image: UIImage(systemName: "theatermasks")) { [weak self] _ in self?.onNewTab?(true) })
        if !i {
            items.append(UIAction(title: L("new_tab_group"), image: UIImage(systemName: "square.stack")) { [weak self] _ in self?.onNewTabGroup?() })
        }
        items.append(UIAction(title: L("select_tabs"), image: UIImage(systemName: "checkmark.circle"),
                              attributes: store.tabs(incognito: i).isEmpty || (i && locked) ? .disabled : []) { [weak self] _ in
            self?.beginSelecting()
        })
        if !i {
            items.append(UIAction(title: L("recent_tabs"), image: UIImage(systemName: "arrow.uturn.backward.square"),
                                  attributes: store.recent.isEmpty ? .disabled : []) { [weak self] _ in self?.onRecentTabs?() })
        }
        items.append(UIAction(title: i ? L("close_all_incognito_tabs") : L("close_all_tabs"), image: UIImage(systemName: "xmark.square"),
                              attributes: store.tabs(incognito: i).isEmpty ? [.disabled, .destructive] : .destructive) { [weak self] _ in
            self?.onCloseAll?(i)
        })
        return items
    }

    /// Long press on a tab card (docs/09 §11.1): Add to group ▸ a new group or one of its kind;
    /// Remove from group when it is in one.
    func cardMenu(for tab: Tab) -> UIMenu {
        let add = addElements(for: [tab]) { [weak self] in self?.reload() }
        var children: [UIMenuElement] = [UIMenu(title: L("add_to_group"), image: UIImage(systemName: "square.stack"), children: add)]
        if tab.groupId != nil {
            children.append(UIAction(title: L("remove_from_group"), image: UIImage(systemName: "rectangle.badge.minus")) { [weak self, weak tab] _ in
                guard let self, let tab else { return }
                self.store.removeFromGroup(tab)
                self.reload()
            })
        }
        return UIMenu(children: children)
    }

    /// "Add to new group", then each group of the tabs' kind they are not all in already.
    private func addElements(for list: [Tab], then done: @escaping () -> Void) -> [UIMenuElement] {
        guard let first = list.first else { return [] }
        var out: [UIMenuElement] = [UIAction(title: L(list.count > 1 ? "add_tabs_to_new_group" : "add_to_new_group"),
                                             image: UIImage(systemName: "plus.square.on.square")) { [weak self] _ in
            guard let self else { return }
            let group = self.store.newGroup(for: first)
            self.store.add(Array(list.dropFirst()), to: group)
            done()
        }]
        for group in store.groups where !list.allSatisfy({ $0.groupId == group.id }) {
            let members = store.tabs(inGroup: group)
            guard let lead = members.first, lead.incognito == first.incognito else { continue }
            let dot = UIImage(systemName: "circle.fill")?.withTintColor(TabGroup.color(group.color, incognito: first.incognito), renderingMode: .alwaysOriginal)
            out.append(UIAction(title: L("add_to_x", groupName(group, count: members.count)), image: dot) { [weak self, weak group] _ in
                guard let self, let group else { return }
                self.store.add(list, to: group)
                done()
            })
        }
        return out
    }

    // MARK: Grid

    func collectionView(_ collectionView: UICollectionView, numberOfItemsInSection section: Int) -> Int {
        entries.count
    }

    func collectionView(_ collectionView: UICollectionView, cellForItemAt indexPath: IndexPath) -> UICollectionViewCell {
        switch entries[indexPath.item] {
        case .tab(let tab):
            let card = collectionView.dequeueReusableCell(withReuseIdentifier: "card", for: indexPath) as! TabCard
            card.show(tab, active: tab === store.active, checked: selecting ? selected.contains(tab.id) : nil)
            card.onClose = { [weak self, weak tab] in
                guard let tab else { return }
                self?.onClose?(tab)
            }
            return card
        case .group(let group, let tabs):
            let card = collectionView.dequeueReusableCell(withReuseIdentifier: "group", for: indexPath) as! GroupCard
            card.show(group, tabs: tabs, active: tabs.contains { $0 === store.active })
            return card
        }
    }

    func collectionView(_ collectionView: UICollectionView, didSelectItemAt indexPath: IndexPath) {
        Haptics.play(selecting ? .select : .tap)
        switch entries[indexPath.item] {
        case .tab(let tab): if selecting { toggle(tab) } else { onSelect?(tab) }
        case .group(let group, _): onGroup?(group)
        }
    }

    func collectionView(_ collectionView: UICollectionView, contextMenuConfigurationForItemsAt indexPaths: [IndexPath],
                        point: CGPoint) -> UIContextMenuConfiguration? {
        guard !selecting, indexPaths.count == 1, case .tab(let tab) = entries[indexPaths[0].item] else { return nil }
        return UIContextMenuConfiguration(identifier: nil, previewProvider: nil) { [weak self] _ in self?.cardMenu(for: tab) }
    }
}

/// A group's card (docs/09 §11.1): up to four of its tabs two by two, its colour dot and name.
final class GroupCard: UICollectionViewCell {
    private let card = UIView()
    private let ring = UIView()
    private let dot = UIView()
    private let title = UILabel()
    private let tiles = (0..<4).map { _ in GroupTile() }

    var name: String { title.text ?? "" }

    override init(frame: CGRect) {
        super.init(frame: frame)
        ring.layer.cornerRadius = 25
        ring.layer.borderWidth = 2
        card.layer.cornerRadius = 20
        card.clipsToBounds = true
        dot.layer.cornerRadius = 7
        title.font = Theme.font(.label)
        let top = UIStackView(arrangedSubviews: [tiles[0], tiles[1]])
        let bottom = UIStackView(arrangedSubviews: [tiles[2], tiles[3]])
        let preview = UIStackView(arrangedSubviews: [top, bottom])
        preview.axis = .vertical
        for s in [top, bottom, preview] {
            s.spacing = 4
            s.distribution = .fillEqually
        }
        for v in [ring, card] as [UIView] {
            v.translatesAutoresizingMaskIntoConstraints = false
            contentView.addSubview(v)
        }
        for v in [dot, title, preview] as [UIView] {
            v.translatesAutoresizingMaskIntoConstraints = false
            card.addSubview(v)
        }
        NSLayoutConstraint.activate([
            ring.topAnchor.constraint(equalTo: contentView.topAnchor, constant: -5),
            ring.bottomAnchor.constraint(equalTo: contentView.bottomAnchor, constant: 5),
            ring.leadingAnchor.constraint(equalTo: contentView.leadingAnchor, constant: -5),
            ring.trailingAnchor.constraint(equalTo: contentView.trailingAnchor, constant: 5),
            card.topAnchor.constraint(equalTo: contentView.topAnchor),
            card.bottomAnchor.constraint(equalTo: contentView.bottomAnchor),
            card.leadingAnchor.constraint(equalTo: contentView.leadingAnchor),
            card.trailingAnchor.constraint(equalTo: contentView.trailingAnchor),
            dot.leadingAnchor.constraint(equalTo: card.leadingAnchor, constant: 15),
            dot.centerYAnchor.constraint(equalTo: card.topAnchor, constant: 20),
            dot.widthAnchor.constraint(equalToConstant: 14),
            dot.heightAnchor.constraint(equalToConstant: 14),
            title.leadingAnchor.constraint(equalTo: dot.trailingAnchor, constant: 13),
            title.centerYAnchor.constraint(equalTo: dot.centerYAnchor),
            title.trailingAnchor.constraint(equalTo: card.trailingAnchor, constant: -12),
            preview.topAnchor.constraint(equalTo: card.topAnchor, constant: 40),
            preview.leadingAnchor.constraint(equalTo: card.leadingAnchor, constant: 4),
            preview.trailingAnchor.constraint(equalTo: card.trailingAnchor, constant: -4),
            preview.bottomAnchor.constraint(equalTo: card.bottomAnchor, constant: -4),
        ])
        isAccessibilityElement = true
        accessibilityTraits = .button
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) is not used") }

    func show(_ group: TabGroup, tabs: [Tab], active: Bool) {
        let i = tabs.first?.incognito ?? false
        card.backgroundColor = Theme.color(.field, incognito: i)
        ring.layer.borderColor = Theme.color(.accent, incognito: i).resolvedColor(with: traitCollection).cgColor
        ring.isHidden = !active
        dot.backgroundColor = TabGroup.color(group.color, incognito: i)
        title.text = groupName(group, count: tabs.count)
        title.textColor = Theme.color(.ink, incognito: i)
        for (index, tile) in tiles.enumerated() {
            tile.show(index < tabs.count ? tabs[index] : nil, incognito: i)
        }
        accessibilityLabel = L("tab_group_x", name) + (active ? L("current_tab") : "")
    }
}

/// One tab in a group card's preview: its picture, or its site initial while it has none.
final class GroupTile: UIView {
    private let picture = UIImageView()
    private let initial = UILabel()

    override init(frame: CGRect) {
        super.init(frame: frame)
        layer.cornerRadius = 12
        clipsToBounds = true
        picture.contentMode = .scaleAspectFill
        picture.clipsToBounds = true
        initial.font = Theme.font(.label, size: 15)
        initial.textColor = .white
        initial.textAlignment = .center
        initial.layer.cornerRadius = 14
        initial.clipsToBounds = true
        for v in [picture, initial] as [UIView] {
            v.translatesAutoresizingMaskIntoConstraints = false
            addSubview(v)
        }
        NSLayoutConstraint.activate([
            picture.topAnchor.constraint(equalTo: topAnchor),
            picture.bottomAnchor.constraint(equalTo: bottomAnchor),
            picture.leadingAnchor.constraint(equalTo: leadingAnchor),
            picture.trailingAnchor.constraint(equalTo: trailingAnchor),
            initial.centerXAnchor.constraint(equalTo: centerXAnchor),
            initial.centerYAnchor.constraint(equalTo: centerYAnchor),
            initial.widthAnchor.constraint(equalToConstant: 28),
            initial.heightAnchor.constraint(equalToConstant: 28),
        ])
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) is not used") }

    func show(_ tab: Tab?, incognito: Bool) {
        isHidden = false
        guard let tab else {
            backgroundColor = .clear
            picture.image = nil
            initial.isHidden = true
            return
        }
        backgroundColor = Theme.color(.paper, incognito: incognito)
        picture.image = tab.thumbnail
        let host = URL(string: tab.url)?.host()?.replacingOccurrences(of: "www.", with: "") ?? ""
        initial.isHidden = tab.thumbnail != nil
        initial.text = host.first.map { String($0).uppercased() } ?? "+"
        initial.backgroundColor = host.isEmpty ? Theme.color(.inkMuted, incognito: incognito) : SiteTint.color(for: host)
    }
}

/// One card: site initial, title, close button, thumbnail (DESIGN.md §5).
final class TabCard: UICollectionViewCell {
    var onClose: (() -> Void)?
    private let card = UIView()
    private let ring = UIView()
    private let initial = UILabel()
    private let title = UILabel()
    private let close = UIButton(type: .system)
    private let check = UIImageView()
    private let thumb = UIImageView()
    private var startX: CGFloat = 0
    /// In select mode the card checks instead of closing.
    private var selecting = false

    override init(frame: CGRect) {
        super.init(frame: frame)
        ring.layer.cornerRadius = 25
        ring.layer.borderWidth = 2
        card.layer.cornerRadius = 20
        card.clipsToBounds = true
        initial.font = Theme.font(.label, size: 12)
        initial.textColor = .white
        initial.textAlignment = .center
        initial.layer.cornerRadius = 12
        initial.clipsToBounds = true
        title.font = Theme.font(.label)
        close.setImage(UIImage(systemName: "xmark", withConfiguration: UIImage.SymbolConfiguration(pointSize: 13, weight: .semibold)), for: .normal)
        close.accessibilityLabel = L("close_tab")
        close.addAction(UIAction { [weak self] _ in self?.onClose?() }, for: .touchUpInside)
        thumb.contentMode = .scaleAspectFill
        thumb.clipsToBounds = true
        thumb.layer.cornerRadius = 14
        thumb.layer.maskedCorners = [.layerMinXMaxYCorner, .layerMaxXMaxYCorner]
        for v in [ring, card] as [UIView] {
            v.translatesAutoresizingMaskIntoConstraints = false
            contentView.addSubview(v)
        }
        check.contentMode = .center
        check.isHidden = true
        for v in [initial, title, close, check, thumb] as [UIView] {
            v.translatesAutoresizingMaskIntoConstraints = false
            card.addSubview(v)
        }
        NSLayoutConstraint.activate([
            ring.topAnchor.constraint(equalTo: contentView.topAnchor, constant: -5),
            ring.bottomAnchor.constraint(equalTo: contentView.bottomAnchor, constant: 5),
            ring.leadingAnchor.constraint(equalTo: contentView.leadingAnchor, constant: -5),
            ring.trailingAnchor.constraint(equalTo: contentView.trailingAnchor, constant: 5),
            card.topAnchor.constraint(equalTo: contentView.topAnchor),
            card.bottomAnchor.constraint(equalTo: contentView.bottomAnchor),
            card.leadingAnchor.constraint(equalTo: contentView.leadingAnchor),
            card.trailingAnchor.constraint(equalTo: contentView.trailingAnchor),
            initial.leadingAnchor.constraint(equalTo: card.leadingAnchor, constant: 10),
            initial.centerYAnchor.constraint(equalTo: card.topAnchor, constant: 20),
            initial.widthAnchor.constraint(equalToConstant: 24),
            initial.heightAnchor.constraint(equalToConstant: 24),
            title.leadingAnchor.constraint(equalTo: initial.trailingAnchor, constant: 8),
            title.centerYAnchor.constraint(equalTo: initial.centerYAnchor),
            title.trailingAnchor.constraint(equalTo: close.leadingAnchor, constant: -2),
            close.trailingAnchor.constraint(equalTo: card.trailingAnchor, constant: -2),
            close.centerYAnchor.constraint(equalTo: initial.centerYAnchor),
            close.widthAnchor.constraint(equalToConstant: 40),
            close.heightAnchor.constraint(equalToConstant: 40),
            check.centerXAnchor.constraint(equalTo: close.centerXAnchor),
            check.centerYAnchor.constraint(equalTo: close.centerYAnchor),
            thumb.topAnchor.constraint(equalTo: card.topAnchor, constant: 40),
            thumb.leadingAnchor.constraint(equalTo: card.leadingAnchor, constant: 4),
            thumb.trailingAnchor.constraint(equalTo: card.trailingAnchor, constant: -4),
            thumb.bottomAnchor.constraint(equalTo: card.bottomAnchor, constant: -4),
        ])
        contentView.clipsToBounds = false
        clipsToBounds = false
        let pan = UIPanGestureRecognizer(target: self, action: #selector(panned(_:)))
        pan.delegate = self
        contentView.addGestureRecognizer(pan)
        isAccessibilityElement = true
        accessibilityTraits = .button
        accessibilityCustomActions = [UIAccessibilityCustomAction(name: L("close_tab")) { [weak self] _ in
            self?.onClose?()
            return true
        }]
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) is not used") }

    override func prepareForReuse() {
        super.prepareForReuse()
        contentView.transform = .identity
        contentView.alpha = 1
    }

    /// `checked` is nil outside select mode.
    func show(_ tab: Tab, active: Bool, checked: Bool? = nil) {
        let i = tab.incognito
        selecting = checked != nil
        close.isHidden = selecting
        check.isHidden = !selecting
        check.image = UIImage(systemName: checked == true ? "checkmark.circle.fill" : "circle",
                              withConfiguration: UIImage.SymbolConfiguration(pointSize: 20, weight: .regular))
        check.tintColor = checked == true ? Theme.color(.accent, incognito: i) : Theme.color(.inkMuted, incognito: i)
        card.backgroundColor = Theme.color(.field, incognito: i)
        ring.layer.borderColor = Theme.color(.accent, incognito: i).resolvedColor(with: traitCollection).cgColor
        ring.isHidden = !active
        let host = URL(string: tab.url)?.host()?.replacingOccurrences(of: "www.", with: "") ?? ""
        let name = tab.isNewTabPage ? L("new_tab") : (tab.title.isEmpty ? host : tab.title)
        title.text = name
        title.textColor = Theme.color(.ink, incognito: i)
        close.tintColor = Theme.color(.inkMuted, incognito: i)
        initial.text = host.first.map { String($0).uppercased() } ?? ""
        initial.backgroundColor = host.isEmpty ? Theme.color(.inkMuted, incognito: i) : SiteTint.color(for: host)
        thumb.image = tab.thumbnail
        thumb.backgroundColor = Theme.color(.paper, incognito: i)
        accessibilityLabel = active ? name + L("current_tab") : name
        accessibilityTraits = checked == true ? [.button, .selected] : .button
        accessibilityCustomActions = selecting ? [] : [UIAccessibilityCustomAction(name: L("close_tab")) { [weak self] _ in
            self?.onClose?()
            return true
        }]
    }

    @objc private func panned(_ pan: UIPanGestureRecognizer) {
        let x = pan.translation(in: self).x
        switch pan.state {
        case .changed:
            contentView.transform = CGAffineTransform(translationX: x, y: 0)
            contentView.alpha = 1 - min(0.7, abs(x) / bounds.width)
        case .ended, .cancelled:
            let fast = abs(pan.velocity(in: self).x) > 600
            if abs(x) > bounds.width * 0.4 || (fast && abs(x) > 24) {
                Haptics.play(.threshold)
                UIView.animate(withDuration: 0.15) {
                    self.contentView.transform = CGAffineTransform(translationX: x > 0 ? self.bounds.width * 1.5 : -self.bounds.width * 1.5, y: 0)
                    self.contentView.alpha = 0
                } completion: { _ in self.onClose?() }
            } else {
                UIView.animate(withDuration: 0.15) {
                    self.contentView.transform = .identity
                    self.contentView.alpha = 1
                }
            }
        default:
            break
        }
    }
}

extension TabCard: UIGestureRecognizerDelegate {
    /// Only sideways drags close a card; vertical drags scroll the grid.
    override func gestureRecognizerShouldBegin(_ gesture: UIGestureRecognizer) -> Bool {
        guard let pan = gesture as? UIPanGestureRecognizer else { return true }
        if selecting { return false }
        let v = pan.velocity(in: self)
        return abs(v.x) > abs(v.y) * 1.5
    }
}
