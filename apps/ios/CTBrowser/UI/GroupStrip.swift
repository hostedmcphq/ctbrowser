import UIKit

/// The strip by the bar while the tab in view is in a group (docs/09 §11.1, Android `GroupStrip`):
/// the group's dot and name (tap: the group sheet), one icon per tab with the one in view marked,
/// and "+" for a new tab in the group.
@MainActor
final class GroupStrip: UIView {
    var onSelect: ((Tab) -> Void)?
    var onNewTab: (() -> Void)?
    var onOpenGroup: (() -> Void)?

    let nameButton = UIButton(type: .system)
    let addButton = UIButton(type: .system)
    private(set) var chips: [UIButton] = []
    private let scroll = UIScrollView()
    private let row = UIStackView()
    private var key = ""

    var name: String { nameButton.configuration?.attributedTitle.map { String($0.characters) } ?? "" }

    override init(frame: CGRect) {
        super.init(frame: frame)
        var config = UIButton.Configuration.plain()
        config.imagePadding = 8
        config.contentInsets = .init(top: 8, leading: 12, bottom: 8, trailing: 12)
        config.titleLineBreakMode = .byTruncatingTail
        config.background.cornerRadius = 20
        nameButton.configuration = config
        nameButton.addAction(UIAction { [weak self] _ in self?.onOpenGroup?() }, for: .touchUpInside)
        addButton.setImage(UIImage(systemName: "plus"), for: .normal)
        addButton.accessibilityLabel = L("new_tab_in_group")
        addButton.addAction(UIAction { [weak self] _ in self?.onNewTab?() }, for: .touchUpInside)
        row.axis = .horizontal
        row.spacing = 4
        row.alignment = .center
        scroll.showsHorizontalScrollIndicator = false
        for v in [nameButton, scroll, addButton, row] as [UIView] { v.translatesAutoresizingMaskIntoConstraints = false }
        scroll.addSubview(row)
        for v in [nameButton, scroll, addButton] as [UIView] { addSubview(v) }
        NSLayoutConstraint.activate([
            nameButton.leadingAnchor.constraint(equalTo: safeAreaLayoutGuide.leadingAnchor, constant: 8),
            nameButton.centerYAnchor.constraint(equalTo: centerYAnchor),
            nameButton.widthAnchor.constraint(lessThanOrEqualToConstant: 160),
            nameButton.heightAnchor.constraint(equalToConstant: 40),
            scroll.leadingAnchor.constraint(equalTo: nameButton.trailingAnchor, constant: 4),
            scroll.topAnchor.constraint(equalTo: topAnchor),
            scroll.bottomAnchor.constraint(equalTo: bottomAnchor),
            scroll.trailingAnchor.constraint(equalTo: addButton.leadingAnchor),
            addButton.trailingAnchor.constraint(equalTo: safeAreaLayoutGuide.trailingAnchor, constant: -4),
            addButton.centerYAnchor.constraint(equalTo: centerYAnchor),
            addButton.widthAnchor.constraint(equalToConstant: 44),
            addButton.heightAnchor.constraint(equalToConstant: 44),
            row.leadingAnchor.constraint(equalTo: scroll.contentLayoutGuide.leadingAnchor),
            row.trailingAnchor.constraint(equalTo: scroll.contentLayoutGuide.trailingAnchor),
            row.topAnchor.constraint(equalTo: scroll.contentLayoutGuide.topAnchor),
            row.bottomAnchor.constraint(equalTo: scroll.contentLayoutGuide.bottomAnchor),
            row.heightAnchor.constraint(equalTo: scroll.frameLayoutGuide.heightAnchor),
        ])
        nameButton.setContentCompressionResistancePriority(.defaultHigh, for: .horizontal)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) is not used") }

    /// Shows `group` with `tabs`; nil hides the strip.
    func show(group: TabGroup?, tabs: [Tab], active: Tab?) {
        guard let group else {
            isHidden = true
            key = ""
            return
        }
        isHidden = false
        let incognito = tabs.first?.incognito ?? false
        let k = ([group.id, group.title, "\(group.color)", "\(incognito)", active?.id ?? ""] + tabs.map { "\($0.id)\($0.url)\($0.title)" })
            .joined(separator: "|")
        guard k != key else { return }
        key = k
        let ink = Theme.color(.ink, incognito: incognito)
        let color = TabGroup.color(group.color, incognito: incognito)
        backgroundColor = Theme.color(.paper, incognito: incognito)
        let title = groupName(group, count: tabs.count)
        nameButton.configuration?.attributedTitle = AttributedString(title, attributes: AttributeContainer([.font: Theme.font(.label, size: 14)]))
        nameButton.configuration?.image = UIImage(systemName: "circle.fill", withConfiguration: UIImage.SymbolConfiguration(pointSize: 10))?
            .withTintColor(color, renderingMode: .alwaysOriginal)
        nameButton.configuration?.baseForegroundColor = ink
        nameButton.accessibilityLabel = L("tab_group_x", title)
        addButton.tintColor = ink
        for chip in chips { chip.removeFromSuperview() }
        chips = tabs.map { chip(for: $0, on: $0 === active, color: color, incognito: incognito) }
        for chip in chips { row.addArrangedSubview(chip) }
        if let on = tabs.firstIndex(where: { $0 === active }) {
            layoutIfNeeded()
            scroll.scrollRectToVisible(chips[on].frame.insetBy(dx: -48, dy: 0), animated: false)
        }
    }

    private func chip(for tab: Tab, on: Bool, color: UIColor, incognito: Bool) -> UIButton {
        let host = URL(string: tab.url)?.host()?.replacingOccurrences(of: "www.", with: "") ?? ""
        let button = UIButton(type: .custom)
        button.layer.cornerRadius = 12
        button.backgroundColor = on ? Theme.color(.field, incognito: incognito) : .clear
        button.layer.borderWidth = on ? 2 : 0
        button.layer.borderColor = color.resolvedColor(with: traitCollection).cgColor
        let initial = UILabel()
        initial.text = host.first.map { String($0).uppercased() } ?? ""
        initial.font = Theme.font(.label, size: 11)
        initial.textColor = .white
        initial.textAlignment = .center
        initial.backgroundColor = host.isEmpty ? Theme.color(.inkMuted, incognito: incognito) : SiteTint.color(for: host)
        initial.layer.cornerRadius = 11
        initial.clipsToBounds = true
        initial.isUserInteractionEnabled = false
        initial.translatesAutoresizingMaskIntoConstraints = false
        button.addSubview(initial)
        NSLayoutConstraint.activate([
            button.widthAnchor.constraint(equalToConstant: 40),
            button.heightAnchor.constraint(equalToConstant: 36),
            initial.centerXAnchor.constraint(equalTo: button.centerXAnchor),
            initial.centerYAnchor.constraint(equalTo: button.centerYAnchor),
            initial.widthAnchor.constraint(equalToConstant: 22),
            initial.heightAnchor.constraint(equalToConstant: 22),
        ])
        let label = tab.isNewTabPage ? L("new_tab") : (tab.title.isEmpty ? host : tab.title)
        button.accessibilityLabel = label + (on ? L("current_tab") : "")
        button.addAction(UIAction { [weak self, weak tab] _ in
            if let tab { self?.onSelect?(tab) }
        }, for: .touchUpInside)
        return button
    }
}
