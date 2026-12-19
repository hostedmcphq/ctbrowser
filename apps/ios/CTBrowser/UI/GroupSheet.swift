import UIKit

/// The six group colours in a row (Android `colorRow`): a tap picks, the chosen one carries a ring.
@MainActor
final class ColorRow: UIStackView {
    var onPick: ((Int) -> Void)?
    private(set) var chosen: Int
    private var rings: [UIView] = []
    private var buttons: [UIButton] = []
    private let incognito: Bool

    /// `solid`: the dots keep the light theme's colours in the dark too, as a profile's avatar does.
    init(chosen: Int, incognito: Bool, solid: Bool = false) {
        self.chosen = chosen
        self.incognito = incognito
        super.init(frame: .zero)
        axis = .horizontal
        spacing = 4
        for i in TabGroup.colors.indices {
            let color = TabGroup.color(i, incognito: incognito)
            let button = UIButton(type: .custom)
            button.accessibilityLabel = L(TabGroup.colorNames[i])
            button.addAction(UIAction { [weak self] _ in self?.pick(i) }, for: .touchUpInside)
            Haptics.feel(.select, [button])
            let ring = UIView()
            ring.layer.cornerRadius = 18
            ring.layer.borderWidth = 2
            let dot = UIView()
            dot.backgroundColor = color
            if solid { dot.overrideUserInterfaceStyle = .light }
            dot.layer.cornerRadius = 14
            for v in [ring, dot] {
                v.isUserInteractionEnabled = false
                v.translatesAutoresizingMaskIntoConstraints = false
                button.addSubview(v)
            }
            NSLayoutConstraint.activate([
                button.widthAnchor.constraint(equalToConstant: 48),
                button.heightAnchor.constraint(equalToConstant: 48),
                ring.centerXAnchor.constraint(equalTo: button.centerXAnchor),
                ring.centerYAnchor.constraint(equalTo: button.centerYAnchor),
                ring.widthAnchor.constraint(equalToConstant: 36),
                ring.heightAnchor.constraint(equalToConstant: 36),
                dot.centerXAnchor.constraint(equalTo: button.centerXAnchor),
                dot.centerYAnchor.constraint(equalTo: button.centerYAnchor),
                dot.widthAnchor.constraint(equalToConstant: 28),
                dot.heightAnchor.constraint(equalToConstant: 28),
            ])
            rings.append(ring)
            buttons.append(button)
            addArrangedSubview(button)
        }
        paint()
        registerForTraitChanges([UITraitUserInterfaceStyle.self]) { (self: Self, _) in self.paint() }
    }

    @available(*, unavailable)
    required init(coder: NSCoder) { fatalError("init(coder:) is not used") }

    func pick(_ index: Int) {
        chosen = index
        paint()
        onPick?(index)
    }

    private func paint() {
        for (i, ring) in rings.enumerated() {
            ring.isHidden = i != chosen
            ring.layer.borderColor = TabGroup.color(i, incognito: incognito).resolvedColor(with: traitCollection).cgColor
            buttons[i].accessibilityTraits = i == chosen ? [.button, .selected] : .button
        }
    }
}

/// The incognito kind of a group: its tabs are all one kind.
@MainActor
private func isIncognito(_ group: TabGroup, in store: TabStore) -> Bool {
    store.tabs(inGroup: group).first?.incognito ?? false
}

/// A group's sheet (docs/09 §11.1, Android `groupSheet`): its name (tap to rename), its colour,
/// its tabs, then New tab in group, Ungroup and Close group.
@MainActor
final class GroupSheet: Sheet {
    let group: TabGroup
    private weak var host: BrowserViewController?
    private let nameButton = UIButton(type: .system)
    private var colorRow: ColorRow?
    /// The member rows' labels, in order.
    private(set) var members: [String] = []

    var name: String { nameButton.configuration?.attributedTitle.map { String($0.characters) } ?? "" }

    init(host: BrowserViewController, group: TabGroup) {
        self.host = host
        self.group = group
        super.init(incognito: isIncognito(group, in: host.browser.store))
        var config = UIButton.Configuration.plain()
        config.image = UIImage(systemName: "pencil")
        config.imagePlacement = .trailing
        config.imagePadding = 10
        config.contentInsets = .init(top: 8, leading: 0, bottom: 8, trailing: 0)
        config.baseForegroundColor = color(.ink)
        config.titleLineBreakMode = .byTruncatingTail
        nameButton.configuration = config
        nameButton.contentHorizontalAlignment = .leading
        nameButton.accessibilityHint = L("name_this_group")
        nameButton.addAction(UIAction { [weak self] _ in self?.askName() }, for: .touchUpInside)
        refresh()
    }

    private var store: TabStore? { host?.browser.store }

    /// The parts again, after a change.
    private func refresh() {
        guard let store else { return }
        clear()
        let tabs = store.tabs(inGroup: group)
        nameButton.configuration?.attributedTitle = AttributedString(groupName(group, count: tabs.count), attributes: AttributeContainer([
            .font: Theme.font(.title, size: 20),
        ]))
        add(nameButton, side: 20)
        let colors = ColorRow(chosen: group.color, incognito: incognito)
        colors.onPick = { [weak self] in self?.setColor($0) }
        colorRow = colors
        add(UIStackView(arrangedSubviews: [colors, UIView()]), side: 8)
        divider()
        members = tabs.map(Self.label)
        for tab in tabs { memberRow(tab) }
        divider()
        row("plus", L("new_tab_in_group"), closes: false) { [weak self] in self?.newTabInGroup() }
        row("square.stack.3d.up.slash", L("ungroup"), closes: false) { [weak self] in self?.ungroup() }
        row("xmark", L("close_group"), closes: false) { [weak self] in self?.closeGroup() }
    }

    private static func label(_ tab: Tab) -> String {
        let domain = URL(string: tab.url)?.host()?.replacingOccurrences(of: "www.", with: "") ?? ""
        return tab.isNewTabPage ? L("new_tab") : (tab.title.isEmpty ? domain : tab.title)
    }

    // MARK: Actions

    func rename(_ title: String) {
        store?.update(group, title: title)
        refresh()
    }

    func setColor(_ index: Int) {
        store?.update(group, color: index)
        if colorRow?.chosen != index { colorRow?.pick(index) }
    }

    func newTabInGroup() {
        leave { [host, group] in host?.newTab(in: group) }
    }

    func ungroup() {
        store?.ungroup(group)
        leave {}
    }

    /// Asks first; Close group puts the tabs into Recent tabs.
    func closeGroup() {
        let count = store?.tabs(inGroup: group).count ?? 0
        confirmSheet(on: self, title: LP("close_tabs_question", count), message: nil, action: L("close_group"), symbol: "xmark",
                     incognito: incognito) { [weak self] in
            guard let self else { return }
            self.leave { [host = self.host, group = self.group] in host?.closeGroup(group) }
        }
    }

    private func askName() {
        promptSheet(on: self, title: L("name_this_group"), placeholder: L("group_name"), action: L("save"), initial: group.title,
                    incognito: incognito) { [weak self] in
            self?.rename($0)
        }
    }

    private func close(_ tab: Tab) {
        host?.closeFromSwitcher(tab)
        memberGone()
    }

    private func removeFromGroup(_ tab: Tab) {
        store?.removeFromGroup(tab)
        memberGone()
    }

    private func memberGone() {
        if store?.group(id: group.id) == nil { leave {} } else { refresh() }
    }

    private func leave(_ then: @escaping () -> Void) {
        host?.switcherView?.reload()
        close(atOnce: true, then)
    }

    private func memberRow(_ tab: Tab) {
        let label = Self.label(tab)
        let x = UIButton(type: .system)
        x.setImage(UIImage(systemName: "xmark", withConfiguration: UIImage.SymbolConfiguration(pointSize: 13, weight: .semibold)), for: .normal)
        x.tintColor = color(.inkMuted)
        x.addAction(UIAction { [weak self, weak tab] _ in if let tab { self?.close(tab) } }, for: .touchUpInside)
        NSLayoutConstraint.activate([x.widthAnchor.constraint(equalToConstant: 48), x.heightAnchor.constraint(equalToConstant: 48)])
        let icon = Sheet.siteIcon(tab.isNewTabPage ? "" : tab.url, title: label)
        let row = row(nil, label, lead: icon, end: x, oneLine: true, closes: false) { [weak self, weak tab] in
            guard let self, let tab else { return }
            self.leave { [host = self.host] in host?.openFromGroup(tab) }
        }
        row.addInteraction(UIContextMenuInteraction(delegate: self))
        row.accessibilityIdentifier = tab.id
        row.accessibilityCustomActions = [
            UIAccessibilityCustomAction(name: L("remove_from_group")) { [weak self, weak tab] _ in
                if let tab { self?.removeFromGroup(tab) }
                return true
            },
            UIAccessibilityCustomAction(name: L("close_x", label)) { [weak self, weak tab] _ in
                if let tab { self?.close(tab) }
                return true
            },
        ]
    }
}

extension GroupSheet: UIContextMenuInteractionDelegate {
    /// Long press on a member row: Remove from group (Android: a long press removes it).
    func contextMenuInteraction(_ interaction: UIContextMenuInteraction,
                                configurationForMenuAtLocation location: CGPoint) -> UIContextMenuConfiguration? {
        guard let id = interaction.view?.accessibilityIdentifier,
              let tab = store?.tabs.first(where: { $0.id == id }) else { return nil }
        return UIContextMenuConfiguration(identifier: nil, previewProvider: nil) { [weak self, weak tab] _ in
            UIMenu(children: [UIAction(title: L("remove_from_group"), image: UIImage(systemName: "rectangle.badge.minus")) { _ in
                if let tab { self?.removeFromGroup(tab) }
            }])
        }
    }
}

/// A group just made (New tab group, docs/09 §11.1): its name and colour, with the keyboard up.
/// Closed another way, the group keeps its first free colour and no name (its tab count shows).
@MainActor
final class NameGroupSheet: Sheet {
    private let group: TabGroup
    private weak var host: BrowserViewController?
    private let colorRow: ColorRow

    init(host: BrowserViewController, group: TabGroup) {
        self.host = host
        self.group = group
        let incognito = isIncognito(group, in: host.browser.store)
        colorRow = ColorRow(chosen: group.color, incognito: incognito)
        super.init(incognito: incognito)
        heading(L("name_this_group"))
        let name = field(group.title, placeholder: L("group_name")) { [weak self] in self?.save() }
        name.autocapitalizationType = .sentences
        focus = name
        add(UIStackView(arrangedSubviews: [colorRow, UIView()]), side: 8)
        actions(L("save"), closes: false) { [weak self] in self?.save() }
    }

    func pickColor(_ index: Int) {
        colorRow.pick(index)
    }

    func save() {
        host?.browser.store.update(group, title: fields.first?.text ?? "", color: colorRow.chosen)
        host?.switcherView?.reload()
        close()
    }
}
