import UIKit

/// The six group colours in a row (Android `colorRow`): a tap picks, the chosen one carries a ring.
@MainActor
final class ColorRow: UIStackView {
    var onPick: ((Int) -> Void)?
    private(set) var chosen: Int
    private var rings: [UIView] = []
    private var buttons: [UIButton] = []
    private let incognito: Bool

    init(chosen: Int, incognito: Bool) {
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
final class GroupSheet: UIViewController {
    let group: TabGroup
    private weak var host: BrowserViewController?
    private let incognito: Bool
    private let nameButton = UIButton(type: .system)
    private let list = UIStackView()
    private var colorRow: ColorRow!
    /// The member rows' labels, in order.
    private(set) var members: [String] = []

    var name: String { nameButton.configuration?.attributedTitle.map { String($0.characters) } ?? "" }

    init(host: BrowserViewController, group: TabGroup) {
        self.host = host
        self.group = group
        incognito = isIncognito(group, in: host.browser.store)
        super.init(nibName: nil, bundle: nil)
        modalPresentationStyle = .pageSheet
        if let sheet = sheetPresentationController {
            sheet.detents = [.medium(), .large()]
            sheet.prefersGrabberVisible = true
            sheet.preferredCornerRadius = 20
        }
        overrideUserInterfaceStyle = incognito ? .dark : .unspecified
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) is not used") }

    private var store: TabStore? { host?.browser.store }

    override func viewDidLoad() {
        super.viewDidLoad()
        let i = incognito
        view.backgroundColor = Theme.color(.paper, incognito: i)
        var config = UIButton.Configuration.plain()
        config.image = UIImage(systemName: "pencil")
        config.imagePlacement = .trailing
        config.imagePadding = 10
        config.contentInsets = .init(top: 8, leading: 0, bottom: 8, trailing: 0)
        config.baseForegroundColor = Theme.color(.ink, incognito: i)
        config.titleLineBreakMode = .byTruncatingTail
        nameButton.configuration = config
        nameButton.contentHorizontalAlignment = .leading
        nameButton.accessibilityHint = L("name_this_group")
        nameButton.addAction(UIAction { [weak self] _ in self?.askName() }, for: .touchUpInside)

        colorRow = ColorRow(chosen: group.color, incognito: i)
        colorRow.onPick = { [weak self] in self?.setColor($0) }
        let colors = UIStackView(arrangedSubviews: [colorRow, UIView()])
        colors.layoutMargins = .init(top: 0, left: 8, bottom: 0, right: 8)
        colors.isLayoutMarginsRelativeArrangement = true

        list.axis = .vertical
        let stack = UIStackView(arrangedSubviews: [
            padded(nameButton), colors, divider(), list, divider(),
            actionRow(L("new_tab_in_group"), "plus") { [weak self] in self?.newTabInGroup() },
            actionRow(L("ungroup"), "square.stack.3d.up.slash") { [weak self] in self?.ungroup() },
            actionRow(L("close_group"), "xmark") { [weak self] in self?.closeGroup() },
        ])
        stack.axis = .vertical
        stack.spacing = 4
        let scroll = UIScrollView()
        for v in [scroll, stack] as [UIView] { v.translatesAutoresizingMaskIntoConstraints = false }
        scroll.addSubview(stack)
        view.addSubview(scroll)
        NSLayoutConstraint.activate([
            scroll.topAnchor.constraint(equalTo: view.topAnchor, constant: 20),
            scroll.leadingAnchor.constraint(equalTo: view.leadingAnchor),
            scroll.trailingAnchor.constraint(equalTo: view.trailingAnchor),
            scroll.bottomAnchor.constraint(equalTo: view.bottomAnchor),
            stack.topAnchor.constraint(equalTo: scroll.contentLayoutGuide.topAnchor),
            stack.bottomAnchor.constraint(equalTo: scroll.contentLayoutGuide.bottomAnchor, constant: -16),
            stack.leadingAnchor.constraint(equalTo: scroll.frameLayoutGuide.leadingAnchor),
            stack.trailingAnchor.constraint(equalTo: scroll.frameLayoutGuide.trailingAnchor),
        ])
        refresh()
    }

    /// The name and the member rows again, after a change.
    private func refresh() {
        guard let store else { return }
        let tabs = store.tabs(inGroup: group)
        nameButton.configuration?.attributedTitle = AttributedString(groupName(group, count: tabs.count), attributes: AttributeContainer([
            .font: Theme.font(.title, size: 22),
        ]))
        for row in list.arrangedSubviews { row.removeFromSuperview() }
        members = tabs.map(Self.label)
        for tab in tabs { list.addArrangedSubview(memberRow(tab)) }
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
        let host = host, group = group
        leave { host?.newTab(in: group) }
    }

    func ungroup() {
        store?.ungroup(group)
        leave {}
    }

    /// Asks first; Close group puts the tabs into Recent tabs.
    func closeGroup() {
        let count = store?.tabs(inGroup: group).count ?? 0
        confirmSheet(on: self, title: LP("close_tabs_question", count), message: nil, action: L("close_group")) { [weak self] in
            self?.confirmCloseGroup()
        }
    }

    func confirmCloseGroup() {
        let host = host, group = group
        leave {}
        host?.closeGroup(group)
    }

    private func askName() {
        promptSheet(on: self, title: L("name_this_group"), placeholder: L("group_name"), action: L("save"), initial: group.title) { [weak self] in
            self?.rename($0)
        }
    }

    private func open(_ tab: Tab) {
        let host = host
        leave { host?.openFromGroup(tab) }
    }

    private func close(_ tab: Tab) {
        host?.closeFromSwitcher(tab)
        if store?.group(id: group.id) == nil { leave {} } else { refresh() }
    }

    private func removeFromGroup(_ tab: Tab) {
        store?.removeFromGroup(tab)
        if store?.group(id: group.id) == nil { leave {} } else { refresh() }
    }

    /// Closes the sheet (and anything over it), then runs `then`.
    private func leave(_ then: @escaping () -> Void) {
        host?.switcherView?.reload()
        guard let presenter = presentingViewController else { return then() }
        presenter.dismiss(animated: true)
        then()
    }

    // MARK: Rows

    private func padded(_ v: UIView) -> UIView {
        let box = UIStackView(arrangedSubviews: [v])
        box.layoutMargins = .init(top: 0, left: 20, bottom: 0, right: 20)
        box.isLayoutMarginsRelativeArrangement = true
        return box
    }

    private func divider() -> UIView {
        let line = UIView()
        line.backgroundColor = Theme.color(.line, incognito: incognito)
        line.heightAnchor.constraint(equalToConstant: 1).isActive = true
        return line
    }

    private func memberRow(_ tab: Tab) -> UIView {
        let i = incognito
        let label = Self.label(tab)
        let domain = URL(string: tab.url)?.host()?.replacingOccurrences(of: "www.", with: "") ?? ""
        let initial = UILabel()
        initial.text = domain.first.map { String($0).uppercased() } ?? ""
        initial.font = Theme.font(.label, size: 12)
        initial.textColor = .white
        initial.textAlignment = .center
        initial.backgroundColor = domain.isEmpty ? Theme.color(.inkMuted, incognito: i) : SiteTint.color(for: domain)
        initial.layer.cornerRadius = 12
        initial.clipsToBounds = true
        let title = UILabel()
        title.text = label
        title.font = Theme.font(.body)
        title.textColor = Theme.color(.ink, incognito: i)
        let close = UIButton(type: .system)
        close.setImage(UIImage(systemName: "xmark", withConfiguration: UIImage.SymbolConfiguration(pointSize: 13, weight: .semibold)), for: .normal)
        close.tintColor = Theme.color(.inkMuted, incognito: i)
        close.accessibilityLabel = L("close_x", label)
        close.addAction(UIAction { [weak self, weak tab] _ in if let tab { self?.close(tab) } }, for: .touchUpInside)
        let row = UIControl()
        for v in [initial, title, close] as [UIView] {
            v.translatesAutoresizingMaskIntoConstraints = false
            row.addSubview(v)
        }
        initial.isUserInteractionEnabled = false
        title.isUserInteractionEnabled = false
        NSLayoutConstraint.activate([
            row.heightAnchor.constraint(greaterThanOrEqualToConstant: 52),
            initial.leadingAnchor.constraint(equalTo: row.leadingAnchor, constant: 20),
            initial.centerYAnchor.constraint(equalTo: row.centerYAnchor),
            initial.widthAnchor.constraint(equalToConstant: 24),
            initial.heightAnchor.constraint(equalToConstant: 24),
            title.leadingAnchor.constraint(equalTo: initial.trailingAnchor, constant: 20),
            title.centerYAnchor.constraint(equalTo: row.centerYAnchor),
            title.trailingAnchor.constraint(equalTo: close.leadingAnchor, constant: -4),
            close.trailingAnchor.constraint(equalTo: row.trailingAnchor, constant: -4),
            close.centerYAnchor.constraint(equalTo: row.centerYAnchor),
            close.widthAnchor.constraint(equalToConstant: 48),
            close.heightAnchor.constraint(equalToConstant: 48),
        ])
        row.addAction(UIAction { [weak self, weak tab] _ in if let tab { self?.open(tab) } }, for: .touchUpInside)
        row.addInteraction(UIContextMenuInteraction(delegate: self))
        row.accessibilityIdentifier = tab.id
        row.isAccessibilityElement = true
        row.accessibilityLabel = label
        row.accessibilityTraits = .button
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
        return row
    }

    private func actionRow(_ title: String, _ symbol: String, run: @escaping () -> Void) -> UIView {
        var config = UIButton.Configuration.plain()
        config.attributedTitle = AttributedString(title, attributes: AttributeContainer([.font: Theme.font(.body)]))
        config.image = UIImage(systemName: symbol)
        config.imagePadding = 20
        config.contentInsets = .init(top: 14, leading: 20, bottom: 14, trailing: 20)
        config.baseForegroundColor = Theme.color(.ink, incognito: incognito)
        let button = UIButton(configuration: config)
        button.contentHorizontalAlignment = .leading
        button.addAction(UIAction { _ in run() }, for: .touchUpInside)
        return button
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
final class NameGroupSheet: UIViewController, UITextFieldDelegate {
    let field = UITextField()
    let group: TabGroup
    private weak var host: BrowserViewController?
    private let incognito: Bool
    private var color: Int
    private var colorRow: ColorRow!

    init(host: BrowserViewController, group: TabGroup) {
        self.host = host
        self.group = group
        color = group.color
        incognito = isIncognito(group, in: host.browser.store)
        super.init(nibName: nil, bundle: nil)
        modalPresentationStyle = .pageSheet
        if let sheet = sheetPresentationController {
            sheet.detents = [.custom { context in min(250, context.maximumDetentValue) }]
            sheet.prefersGrabberVisible = true
            sheet.preferredCornerRadius = 20
        }
        overrideUserInterfaceStyle = incognito ? .dark : .unspecified
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) is not used") }

    override func viewDidLoad() {
        super.viewDidLoad()
        let i = incognito
        view.backgroundColor = Theme.color(.paper, incognito: i)
        let title = UILabel()
        title.text = L("name_this_group")
        title.font = Theme.font(.title, size: 20)
        title.textColor = Theme.color(.ink, incognito: i)
        title.accessibilityTraits = .header
        field.text = group.title
        field.font = Theme.font(.body)
        field.textColor = Theme.color(.ink, incognito: i)
        field.tintColor = Theme.color(.accent, incognito: i)
        field.backgroundColor = Theme.color(.field, incognito: i)
        field.attributedPlaceholder = NSAttributedString(string: L("group_name"), attributes: [
            .foregroundColor: Theme.color(.inkMuted, incognito: i), .font: Theme.font(.body),
        ])
        field.layer.cornerRadius = 12
        field.leftView = UIView(frame: CGRect(x: 0, y: 0, width: 14, height: 1))
        field.leftViewMode = .always
        field.clearButtonMode = .whileEditing
        field.returnKeyType = .done
        field.autocapitalizationType = .sentences
        field.delegate = self
        field.heightAnchor.constraint(equalToConstant: 48).isActive = true
        colorRow = ColorRow(chosen: color, incognito: i)
        colorRow.onPick = { [weak self] in self?.color = $0 }
        var config = UIButton.Configuration.filled()
        config.cornerStyle = .capsule
        config.baseBackgroundColor = Theme.color(.accent, incognito: i)
        config.baseForegroundColor = Theme.color(.onAccent, incognito: i)
        config.attributedTitle = AttributedString(L("save"), attributes: AttributeContainer([.font: Theme.font(.label)]))
        config.contentInsets = .init(top: 12, leading: 24, bottom: 12, trailing: 24)
        let save = UIButton(configuration: config)
        save.addAction(UIAction { [weak self] _ in self?.save() }, for: .touchUpInside)
        let row = UIStackView(arrangedSubviews: [colorRow, UIView(), save])
        row.alignment = .center
        let stack = UIStackView(arrangedSubviews: [title, field, row])
        stack.axis = .vertical
        stack.spacing = 12
        stack.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(stack)
        NSLayoutConstraint.activate([
            stack.topAnchor.constraint(equalTo: view.topAnchor, constant: 28),
            stack.leadingAnchor.constraint(equalTo: view.leadingAnchor, constant: 20),
            stack.trailingAnchor.constraint(equalTo: view.trailingAnchor, constant: -20),
        ])
    }

    override func viewWillAppear(_ animated: Bool) {
        super.viewWillAppear(animated)
        field.becomeFirstResponder()
    }

    override func viewDidAppear(_ animated: Bool) {
        super.viewDidAppear(animated)
        if !field.isFirstResponder { field.becomeFirstResponder() }
    }

    func pickColor(_ index: Int) {
        colorRow.pick(index)
    }

    func save() {
        host?.browser.store.update(group, title: field.text ?? "", color: color)
        host?.switcherView?.reload()
        presentingViewController?.dismiss(animated: true)
    }

    func textFieldShouldReturn(_ textField: UITextField) -> Bool {
        save()
        return false
    }
}
