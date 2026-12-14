import UIKit

/// The status page in place of a page (docs/decisions/2026-12-05-halaman-status.md §1), like
/// Android's `StatusPage`: a 64 pt tile with the symbol, the title, one paragraph, the technical
/// code in small type, and at the bottom a full-width main button with maybe a text button under
/// it. The words sit about 40% down; the column is at most 520 pt wide and scrolls when the text
/// is large.
class StatusPageView: UIView {
    var onPrimary: (() -> Void)?
    var onSecondary: (() -> Void)?
    private let scroll = UIScrollView()
    private let tile = UIView()
    private let icon = UIImageView()
    private let title = UILabel()
    private let body = UILabel()
    private let code = UILabel()
    private let primary = UIButton(type: .system)
    private let secondary = UIButton(type: .system)

    var titleText: String { title.text ?? "" }
    var bodyText: String { body.text ?? "" }
    var codeText: String? { code.isHidden ? nil : code.text }
    var buttonTitles: [String] {
        [primary, secondary].filter { !$0.isHidden }.compactMap { $0.configuration?.title }
    }

    override init(frame: CGRect) {
        super.init(frame: frame)
        icon.contentMode = .scaleAspectFit
        icon.preferredSymbolConfiguration = UIImage.SymbolConfiguration(pointSize: 32, weight: .regular)
        icon.translatesAutoresizingMaskIntoConstraints = false
        tile.layer.cornerRadius = 20
        tile.layer.cornerCurve = .continuous
        tile.addSubview(icon)
        title.font = Theme.font(.title)
        title.numberOfLines = 0
        title.accessibilityTraits = .header
        body.font = Theme.font(.body)
        body.numberOfLines = 0
        code.font = Theme.font(.caption)
        code.numberOfLines = 0
        var main = UIButton.Configuration.filled()
        main.cornerStyle = .capsule
        main.contentInsets = NSDirectionalEdgeInsets(top: 14, leading: 20, bottom: 14, trailing: 20)
        primary.configuration = main
        var plain = UIButton.Configuration.plain()
        plain.contentInsets = NSDirectionalEdgeInsets(top: 14, leading: 20, bottom: 14, trailing: 20)
        secondary.configuration = plain
        for b in [primary, secondary] {
            b.configuration?.titleTextAttributesTransformer = UIConfigurationTextAttributesTransformer {
                var a = $0
                a.font = Theme.font(.label)
                return a
            }
            b.titleLabel?.numberOfLines = 0
        }
        primary.addAction(UIAction { [weak self] _ in self?.onPrimary?() }, for: .touchUpInside)
        secondary.addAction(UIAction { [weak self] _ in self?.onSecondary?() }, for: .touchUpInside)

        let words = UIStackView(arrangedSubviews: [tile, title, body, code])
        words.axis = .vertical
        words.alignment = .leading
        words.spacing = 12
        words.setCustomSpacing(24, after: tile)
        let buttons = UIStackView(arrangedSubviews: [primary, secondary])
        buttons.axis = .vertical
        buttons.spacing = 4
        let column = UIView()
        let above = UILayoutGuide(), between = UILayoutGuide()
        column.addLayoutGuide(above)
        column.addLayoutGuide(between)
        for v in [scroll, column, words, buttons] { v.translatesAutoresizingMaskIntoConstraints = false }
        column.addSubview(words)
        column.addSubview(buttons)
        scroll.addSubview(column)
        scroll.alwaysBounceVertical = false
        addSubview(scroll)

        let frame = scroll.frameLayoutGuide, content = scroll.contentLayoutGuide
        let fill = column.heightAnchor.constraint(greaterThanOrEqualTo: frame.heightAnchor)
        let wide = column.widthAnchor.constraint(equalTo: frame.widthAnchor, constant: -48)
        wide.priority = .defaultHigh
        NSLayoutConstraint.activate([
            scroll.topAnchor.constraint(equalTo: safeAreaLayoutGuide.topAnchor),
            scroll.bottomAnchor.constraint(equalTo: safeAreaLayoutGuide.bottomAnchor),
            scroll.leadingAnchor.constraint(equalTo: leadingAnchor),
            scroll.trailingAnchor.constraint(equalTo: trailingAnchor),
            column.topAnchor.constraint(equalTo: content.topAnchor),
            column.bottomAnchor.constraint(equalTo: content.bottomAnchor),
            column.centerXAnchor.constraint(equalTo: frame.centerXAnchor),
            column.widthAnchor.constraint(lessThanOrEqualToConstant: 520),
            column.widthAnchor.constraint(lessThanOrEqualTo: frame.widthAnchor, constant: -48),
            wide, fill,
            content.widthAnchor.constraint(equalTo: frame.widthAnchor),
            tile.widthAnchor.constraint(equalToConstant: 64),
            tile.heightAnchor.constraint(equalToConstant: 64),
            icon.centerXAnchor.constraint(equalTo: tile.centerXAnchor),
            icon.centerYAnchor.constraint(equalTo: tile.centerYAnchor),
            // Space above the words and between them and the buttons, 2 to 3: the words sit
            // about 40% down, the buttons at the bottom where the thumb is.
            above.topAnchor.constraint(equalTo: column.topAnchor, constant: 24),
            above.heightAnchor.constraint(greaterThanOrEqualToConstant: 0),
            words.topAnchor.constraint(equalTo: above.bottomAnchor),
            words.leadingAnchor.constraint(equalTo: column.leadingAnchor),
            words.trailingAnchor.constraint(equalTo: column.trailingAnchor),
            between.topAnchor.constraint(equalTo: words.bottomAnchor),
            between.heightAnchor.constraint(equalTo: above.heightAnchor, multiplier: 1.5, constant: 24),
            buttons.topAnchor.constraint(equalTo: between.bottomAnchor),
            buttons.leadingAnchor.constraint(equalTo: column.leadingAnchor),
            buttons.trailingAnchor.constraint(equalTo: column.trailingAnchor),
            buttons.bottomAnchor.constraint(equalTo: column.bottomAnchor, constant: -16),
            primary.heightAnchor.constraint(greaterThanOrEqualToConstant: 48),
            secondary.heightAnchor.constraint(greaterThanOrEqualToConstant: 48),
        ])
        // Without room to spare the spaces shrink to their least and the page scrolls.
        let squeeze = above.heightAnchor.constraint(equalToConstant: 0)
        squeeze.priority = .fittingSizeLevel
        squeeze.isActive = true
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) is not used") }

    /// What the page says and offers. `secondaryTint`: `.alert` when the second button takes a risk.
    func show(symbol: String, tint: Theme.Token, title: String, body: String, code: String?,
              primary: String, secondary: String?, secondaryTint: Theme.Token = .ink, incognito: Bool) {
        icon.image = UIImage(systemName: symbol)
        icon.tintColor = Theme.color(tint, incognito: incognito)
        tile.backgroundColor = Theme.color(.field, incognito: incognito)
        self.title.text = title
        self.body.text = body
        self.code.text = code
        self.code.isHidden = code == nil
        self.primary.configuration?.title = primary
        self.secondary.configuration?.title = secondary
        self.secondary.isHidden = secondary == nil
        backgroundColor = Theme.color(.paper, incognito: incognito)
        self.title.textColor = Theme.color(.ink, incognito: incognito)
        self.body.textColor = Theme.color(.inkMuted, incognito: incognito)
        self.code.textColor = Theme.color(.inkMuted, incognito: incognito)
        self.primary.configuration?.baseBackgroundColor = Theme.color(.accent, incognito: incognito)
        self.primary.configuration?.baseForegroundColor = Theme.color(.onAccent, incognito: incognito)
        self.secondary.configuration?.baseForegroundColor = Theme.color(secondaryTint, incognito: incognito)
    }

    /// A short fade when the page comes in, none with Reduce Motion.
    override var isHidden: Bool {
        didSet {
            guard oldValue, !isHidden, window != nil, !UIAccessibility.isReduceMotionEnabled else { return }
            alpha = 0
            UIView.animate(withDuration: 0.15) { self.alpha = 1 }
        }
    }

    func tapPrimary() { onPrimary?() }
    func tapSecondary() { onSecondary?() }
}
