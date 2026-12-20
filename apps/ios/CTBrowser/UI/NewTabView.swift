import UIKit

/// Letter tiles: Android's eight tints and hash (`NewTabView.kt` `tintFor`).
enum SiteTint {
    static let tints: [UInt32] = [0x0A5F4F, 0x34557A, 0x6B4E71, 0x8A4F2A, 0x2E6A80, 0x7A4148, 0x4A6633, 0x545A8C]

    static func color(for domain: String) -> UIColor {
        var h: Int32 = 0
        for c in domain.unicodeScalars { h = (h &* 31 &+ Int32(truncatingIfNeeded: c.value)) & 0x7fff_ffff }
        return Theme.rgb(tints[Int(h) % tints.count])
    }
}

private final class SiteTileMenuDelegate: NSObject, UIContextMenuInteractionDelegate {
    private let menuProvider: () -> UIMenu?

    init(menuProvider: @escaping () -> UIMenu?) {
        self.menuProvider = menuProvider
    }

    func contextMenuInteraction(_ interaction: UIContextMenuInteraction,
                                configurationForMenuAtLocation location: CGPoint) -> UIContextMenuConfiguration? {
        guard let menu = menuProvider() else { return nil }
        return UIContextMenuConfiguration(identifier: nil, previewProvider: nil) { _ in menu }
    }
}

private final class SiteTileControl: UIControl {
    private var menuDelegate: SiteTileMenuDelegate?

    init(menuProvider: (() -> UIMenu?)? = nil) {
        super.init(frame: .zero)
        if let menuProvider {
            let delegate = SiteTileMenuDelegate(menuProvider: menuProvider)
            menuDelegate = delegate
            addInteraction(UIContextMenuInteraction(delegate: delegate))
        }
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) is not used") }
}
/// The CTBrowser mark drawn in code (DESIGN.md §7, Android `BrandMark`), so no image ships for it:
/// a C in the theme's `ink`, open to the right by ±34°, holding the saffron keyhole.
final class BrandMarkView: UIView {
    override init(frame: CGRect) {
        super.init(frame: frame)
        isOpaque = false
        contentMode = .redraw
        isAccessibilityElement = false // the wordmark beside it is read out
        registerForTraitChanges([UITraitUserInterfaceStyle.self]) { (view: Self, _) in view.setNeedsDisplay() }
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) is not used") }

    override func draw(_ rect: CGRect) {
        // The icon's units: a ring of radius 27 and 15, so the mark is 54 units across.
        let u = min(bounds.width, bounds.height) / 54
        let c = CGPoint(x: bounds.midX, y: bounds.midY)
        let opening = 34 * CGFloat.pi / 180
        // From the opening's lower edge round the left to its upper edge, then back inside: radial ends.
        let ring = UIBezierPath(arcCenter: c, radius: 27 * u, startAngle: opening, endAngle: 2 * .pi - opening, clockwise: true)
        ring.addArc(withCenter: c, radius: 15 * u, startAngle: 2 * .pi - opening, endAngle: opening, clockwise: false)
        ring.close()
        Theme.color(.ink).setFill()
        ring.fill()
        // The keyhole, saffron in both themes as on the app icon: a head above the centre and a stem widening downwards.
        Theme.rgb(0xF5B301).setFill()
        UIBezierPath(arcCenter: CGPoint(x: c.x, y: c.y - 4 * u), radius: 6.2 * u, startAngle: 0, endAngle: 2 * .pi, clockwise: true).fill()
        let stem = UIBezierPath()
        stem.move(to: CGPoint(x: c.x - 3.2 * u, y: c.y - 2 * u))
        stem.addLine(to: CGPoint(x: c.x + 3.2 * u, y: c.y - 2 * u))
        stem.addLine(to: CGPoint(x: c.x + 5 * u, y: c.y + 11 * u))
        stem.addLine(to: CGPoint(x: c.x - 5 * u, y: c.y + 11 * u))
        stem.close()
        stem.fill()
    }
}

/// A label on a capsule, 10 pt each side and 3 above and below (the week card's level).
private final class CapsuleLabel: UILabel {
    private let inset = UIEdgeInsets(top: 3, left: 10, bottom: 3, right: 10)

    override var intrinsicContentSize: CGSize {
        let size = super.intrinsicContentSize
        return CGSize(width: size.width + inset.left + inset.right, height: size.height + inset.top + inset.bottom)
    }

    override func drawText(in rect: CGRect) { super.drawText(in: rect.inset(by: inset)) }

    override func layoutSubviews() {
        super.layoutSubviews()
        layer.cornerRadius = bounds.height / 2
    }
}

/// The new tab page (DESIGN.md §5): the mark and the wordmark over the search box, voice in the box
/// where there is a recognizer, the sites opened most, and this week's count with the blocking
/// level from the first day (owner, 7 December 2026: "more modern, not just a button").
final class NewTabView: UIView {
    var onSearch: (() -> Void)?
    var onOpen: ((String) -> Void)?
    var onAddShortcut: (() -> Void)?
    var onShortcutMenu: ((String, String) -> UIMenu?)?
    var onSiteHistoryMenu: ((String, String) -> UIMenu?)?
    /// Voice search from the box; nil (no recognizer) hides the mic.
    var onVoice: (() -> Void)? {
        didSet { micButton.isHidden = onVoice == nil }
    }
    /// The week card opens Ad blocking.
    var onProtection: (() -> Void)?
    private(set) var tileTitles: [String] = []
    /// The open profile at the top right, as in Chrome; incognito belongs to none.
    let avatar = ProfileButton()
    private let scroll = UIScrollView()
    private let stack = UIStackView()
    private let brandRow = UIView()
    private let searchRow = UIView()
    private let searchBox = UIControl()
    private let searchLabel = UILabel()
    private let searchIcon = UIImageView(image: UIImage(systemName: "magnifyingglass"))
    let micButton = UIButton(type: .system)
    private let tiles = UIStackView()
    private let empty = UILabel()
    private let week = UIControl()
    private let weekTitle = UILabel()
    private let weekCount = UILabel()
    private let weekCaption = UILabel()
    private let levelPill = CapsuleLabel()
    private let bars = UIStackView()
    private var incognito = false

    /// The mark and the wordmark show (not incognito, not a short window).
    var showsBrand: Bool { !brandRow.isHidden }
    var weekHidden: Bool { week.isHidden }
    /// The blocking level the week card names.
    var levelText: String? { levelPill.text }
    private let incognitoTitle = UILabel()
    private let incognitoBody = UILabel()
    private var topSpace: NSLayoutConstraint!

    override init(frame: CGRect) {
        super.init(frame: frame)
        build()
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) is not used") }

    private func build() {
        scroll.alwaysBounceVertical = true
        scroll.keyboardDismissMode = .onDrag
        scroll.translatesAutoresizingMaskIntoConstraints = false
        addSubview(scroll)
        stack.axis = .vertical
        stack.alignment = .fill
        stack.spacing = 28
        stack.translatesAutoresizingMaskIntoConstraints = false
        scroll.addSubview(stack)
        avatar.translatesAutoresizingMaskIntoConstraints = false
        scroll.addSubview(avatar)

        let spacer = UIView()
        // The mark and the wordmark, centred over the box (DESIGN.md §7).
        let lockup = UIStackView(arrangedSubviews: [BrandMarkView(), Theme.wordmark()])
        lockup.axis = .horizontal
        lockup.alignment = .center
        lockup.spacing = 10
        lockup.translatesAutoresizingMaskIntoConstraints = false
        brandRow.addSubview(lockup)
        searchBox.layer.cornerRadius = 16
        searchBox.accessibilityLabel = L("search_or_type_a_web_address")
        searchBox.isAccessibilityElement = true
        searchBox.addAction(UIAction { [weak self] _ in self?.onSearch?() }, for: .touchUpInside)
        searchLabel.text = L("search_or_type_a_web_address")
        searchLabel.font = Theme.font(.body)
        searchIcon.preferredSymbolConfiguration = UIImage.SymbolConfiguration(pointSize: 18, weight: .regular)
        for v in [searchIcon, searchLabel] as [UIView] {
            v.translatesAutoresizingMaskIntoConstraints = false
            v.isUserInteractionEnabled = false
            searchBox.addSubview(v)
        }
        // Beside the box rather than in it, so VoiceOver reaches it apart from the box.
        micButton.setImage(UIImage(systemName: "mic"), for: .normal)
        micButton.accessibilityLabel = L("search_by_voice")
        micButton.isHidden = true
        micButton.addAction(UIAction { [weak self] _ in self?.onVoice?() }, for: .touchUpInside)
        for v in [searchBox, micButton] as [UIView] {
            v.translatesAutoresizingMaskIntoConstraints = false
            searchRow.addSubview(v)
        }
        tiles.axis = .vertical
        tiles.spacing = 18
        empty.text = L("sites_you_visit_often_will_show")
        empty.font = Theme.font(.body)
        empty.numberOfLines = 0
        empty.textAlignment = .center

        week.layer.cornerRadius = 22
        week.isAccessibilityElement = true
        week.accessibilityTraits = .button
        week.addAction(UIAction { [weak self] _ in self?.onProtection?() }, for: .touchUpInside)
        weekTitle.text = L("this_week")
        weekTitle.font = Theme.font(.label)
        weekCount.font = Theme.font(.count, size: 34)
        weekCaption.text = L("ads_and_trackers_blocked")
        weekCaption.font = Theme.font(.caption, size: 14)
        weekCaption.numberOfLines = 0
        // The level as a small capsule (`accentPill`, DESIGN.md §3).
        levelPill.font = Theme.font(.label, size: 12)
        levelPill.layer.masksToBounds = true
        levelPill.textAlignment = .center
        levelPill.setContentHuggingPriority(.required, for: .horizontal)
        let head = UIStackView(arrangedSubviews: [weekTitle, UIView(), levelPill])
        head.alignment = .center
        bars.axis = .horizontal
        bars.alignment = .bottom
        bars.distribution = .fillEqually
        bars.spacing = 8
        let weekStack = UIStackView(arrangedSubviews: [head, weekCount, weekCaption, bars])
        weekStack.axis = .vertical
        weekStack.spacing = 8
        weekStack.setCustomSpacing(2, after: weekCount)
        weekStack.setCustomSpacing(14, after: weekCaption)
        weekStack.isUserInteractionEnabled = false
        weekStack.translatesAutoresizingMaskIntoConstraints = false
        week.addSubview(weekStack)

        incognitoTitle.text = L("you_re_incognito")
        incognitoTitle.font = Theme.font(.title)
        incognitoBody.text = L("pages_you_view_here_won_t") + "\n\n" + L("cookies_and_site_data_are_deleted")
        incognitoBody.font = Theme.font(.body)
        incognitoBody.numberOfLines = 0

        for v in [spacer, brandRow, searchRow, incognitoTitle, incognitoBody, tiles, empty, week] as [UIView] {
            stack.addArrangedSubview(v)
        }
        stack.setCustomSpacing(12, after: incognitoTitle)
        topSpace = spacer.heightAnchor.constraint(equalToConstant: 120)
        NSLayoutConstraint.activate([
            scroll.topAnchor.constraint(equalTo: topAnchor),
            scroll.bottomAnchor.constraint(equalTo: bottomAnchor),
            scroll.leadingAnchor.constraint(equalTo: leadingAnchor),
            scroll.trailingAnchor.constraint(equalTo: trailingAnchor),
            stack.topAnchor.constraint(equalTo: scroll.contentLayoutGuide.topAnchor),
            stack.bottomAnchor.constraint(equalTo: scroll.contentLayoutGuide.bottomAnchor, constant: -32),
            stack.leadingAnchor.constraint(equalTo: scroll.frameLayoutGuide.leadingAnchor, constant: 24),
            stack.trailingAnchor.constraint(equalTo: scroll.frameLayoutGuide.trailingAnchor, constant: -24),
            topSpace,
            avatar.topAnchor.constraint(equalTo: scroll.contentLayoutGuide.topAnchor, constant: 4),
            avatar.trailingAnchor.constraint(equalTo: scroll.frameLayoutGuide.trailingAnchor, constant: -12),
            avatar.widthAnchor.constraint(equalToConstant: 48),
            avatar.heightAnchor.constraint(equalToConstant: 48),
            lockup.topAnchor.constraint(equalTo: brandRow.topAnchor),
            lockup.bottomAnchor.constraint(equalTo: brandRow.bottomAnchor),
            lockup.centerXAnchor.constraint(equalTo: brandRow.centerXAnchor),
            lockup.arrangedSubviews[0].widthAnchor.constraint(equalToConstant: 34),
            lockup.arrangedSubviews[0].heightAnchor.constraint(equalToConstant: 34),
            searchBox.topAnchor.constraint(equalTo: searchRow.topAnchor),
            searchBox.bottomAnchor.constraint(equalTo: searchRow.bottomAnchor),
            searchBox.leadingAnchor.constraint(equalTo: searchRow.leadingAnchor),
            searchBox.trailingAnchor.constraint(equalTo: searchRow.trailingAnchor),
            micButton.trailingAnchor.constraint(equalTo: searchBox.trailingAnchor, constant: -4),
            micButton.centerYAnchor.constraint(equalTo: searchBox.centerYAnchor),
            micButton.widthAnchor.constraint(equalToConstant: 48),
            micButton.heightAnchor.constraint(equalToConstant: 48),
            searchBox.heightAnchor.constraint(equalToConstant: 56),
            searchIcon.leadingAnchor.constraint(equalTo: searchBox.leadingAnchor, constant: 20),
            searchIcon.centerYAnchor.constraint(equalTo: searchBox.centerYAnchor),
            searchLabel.leadingAnchor.constraint(equalTo: searchIcon.trailingAnchor, constant: 12),
            searchLabel.trailingAnchor.constraint(lessThanOrEqualTo: searchBox.trailingAnchor, constant: -56),
            searchLabel.centerYAnchor.constraint(equalTo: searchBox.centerYAnchor),
            weekStack.topAnchor.constraint(equalTo: week.topAnchor, constant: 18),
            weekStack.bottomAnchor.constraint(equalTo: week.bottomAnchor, constant: -18),
            weekStack.leadingAnchor.constraint(equalTo: week.leadingAnchor, constant: 20),
            weekStack.trailingAnchor.constraint(equalTo: week.trailingAnchor, constant: -20),
            bars.heightAnchor.constraint(equalToConstant: 44),
        ])
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        // The search box sits at about 24% of the height (DESIGN.md §5); the mark takes its share of
        // the space above it, and a short window drops the mark.
        brandRow.isHidden = incognito || (bounds.height > 0 && bounds.height < 420)
        let brand: CGFloat = brandRow.isHidden ? 0 : 34 + stack.spacing
        topSpace.constant = max(24, bounds.height * 0.24 - 56 - brand)
    }

    /// Reads top sites and this week's count again.
    func reload(incognito: Bool) {
        let ink = Theme.color(.ink, incognito: incognito)
        let muted = Theme.color(.inkMuted, incognito: incognito)
        self.incognito = incognito
        avatar.isHidden = incognito
        avatar.show(Profiles.shared.active)
        brandRow.isHidden = incognito || (bounds.height > 0 && bounds.height < 420)
        setNeedsLayout()
        backgroundColor = Theme.color(.paper, incognito: incognito)
        searchBox.backgroundColor = Theme.color(.field, incognito: incognito)
        micButton.tintColor = muted
        searchLabel.textColor = muted
        searchIcon.tintColor = Theme.color(.accent, incognito: incognito)
        empty.textColor = muted
        incognitoTitle.textColor = ink
        incognitoBody.textColor = muted
        incognitoTitle.isHidden = !incognito
        incognitoBody.isHidden = !incognito

        let sites = incognito ? [] : ((try? CtCore.call("history.topSites", ["limit": 8]) as? [[String: Any]]) ?? [])
        let shortcuts = incognito ? [] : ((AppSettings.all["home_shortcuts"] as? [[String: Any]]) ?? []).compactMap { item -> (String, String)? in
            guard let title = item["title"] as? String, let url = item["url"] as? String,
                  !title.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty,
                  let parsed = URLComponents(string: url),
                  ["http", "https"].contains(parsed.scheme?.lowercased() ?? ""), parsed.host != nil else { return nil }
            return (title, url)
        }
        buildTiles(sites, shortcuts: shortcuts, ink: ink)
        tiles.isHidden = incognito
        empty.isHidden = incognito || !sites.isEmpty || !shortcuts.isEmpty

        let days = incognito ? [] : ((try? CtCore.call("adblock.statsSummary", ["days": 7]) as? [[String: Any]]) ?? [])
        buildWeek(days, incognito: incognito)
    }

    private func buildTiles(_ sites: [[String: Any]], shortcuts: [(String, String)], ink: UIColor) {
        tiles.arrangedSubviews.forEach { $0.removeFromSuperview() }
        tileTitles = shortcuts.map { $0.0 } + sites.map { ($0["host"] as? String ?? "").replacingOccurrences(of: "www.", with: "") } + [L("add")]
        var row: UIStackView?
        var index = 0
        func nextRow() {
            if index % 4 == 0 {
                row = UIStackView()
                row?.axis = .horizontal
                row?.distribution = .fillEqually
                row?.alignment = .top
                tiles.addArrangedSubview(row!)
            }
        }
        for (title, url) in shortcuts {
            nextRow()
            row?.addArrangedSubview(tile(name: title, url: url, ink: ink, menuProvider: { [weak self] in
                self?.onShortcutMenu?(title, url)
            }))
            index += 1
        }
        for site in sites {
            nextRow()
            let name = (site["host"] as? String ?? "").replacingOccurrences(of: "www.", with: "")
            let host = site["host"] as? String ?? name
            let url = site["url"] as? String ?? ""
            row?.addArrangedSubview(tile(name: name, url: url, ink: ink, menuProvider: { [weak self] in
                self?.onSiteHistoryMenu?(url, host)
            }))
            index += 1
        }
        nextRow()
        row?.addArrangedSubview(tile(name: L("add"), url: nil, symbol: "plus", ink: ink, action: { [weak self] in
            self?.onAddShortcut?()
        }))
        index += 1
        if let row, row.arrangedSubviews.count < 4 {
            for _ in row.arrangedSubviews.count..<4 { row.addArrangedSubview(UIView()) }
        }
    }

    private func tile(name: String, url: String?, symbol: String? = nil, ink: UIColor, menuProvider: (() -> UIMenu?)? = nil, action: (() -> Void)? = nil) -> UIView {
        let button = SiteTileControl(menuProvider: menuProvider)
        let square = UILabel()
        square.text = symbol == nil ? name.first.map { String($0).uppercased() } : nil
        square.font = Theme.font(.title)
        square.textColor = .white
        square.textAlignment = .center
        square.backgroundColor = symbol == nil ? SiteTint.color(for: name) : Theme.color(.accent)
        square.layer.cornerRadius = 18
        square.clipsToBounds = true
        if let symbol {
            let mark = UIImageView(image: UIImage(systemName: symbol))
            mark.tintColor = .white
            mark.contentMode = .scaleAspectFit
            mark.translatesAutoresizingMaskIntoConstraints = false
            mark.isUserInteractionEnabled = false
            square.addSubview(mark)
            NSLayoutConstraint.activate([
                mark.centerXAnchor.constraint(equalTo: square.centerXAnchor),
                mark.centerYAnchor.constraint(equalTo: square.centerYAnchor),
                mark.widthAnchor.constraint(equalToConstant: 28),
                mark.heightAnchor.constraint(equalToConstant: 28),
            ])
        }
        let label = UILabel()
        label.text = name
        label.font = Theme.font(.caption)
        label.textColor = ink
        label.textAlignment = .center
        label.lineBreakMode = .byTruncatingTail
        for v in [square, label] as [UIView] {
            v.translatesAutoresizingMaskIntoConstraints = false
            v.isUserInteractionEnabled = false
            button.addSubview(v)
        }
        NSLayoutConstraint.activate([
            square.topAnchor.constraint(equalTo: button.topAnchor),
            square.centerXAnchor.constraint(equalTo: button.centerXAnchor),
            square.widthAnchor.constraint(equalToConstant: 56),
            square.heightAnchor.constraint(equalToConstant: 56),
            label.topAnchor.constraint(equalTo: square.bottomAnchor, constant: 6),
            label.leadingAnchor.constraint(equalTo: button.leadingAnchor, constant: 2),
            label.trailingAnchor.constraint(equalTo: button.trailingAnchor, constant: -2),
            label.bottomAnchor.constraint(equalTo: button.bottomAnchor),
        ])
        button.isAccessibilityElement = true
        button.accessibilityLabel = name
        button.accessibilityTraits = symbol == nil ? .link : .button
        button.addAction(UIAction { [weak self] _ in
            if let action { action() } else if let url { self?.onOpen?(url) }
        }, for: .touchUpInside)
        return button
    }

    /// Seven days ending today with the blocking level, from the first day, 0 included: the level is
    /// set and blocking is on before any page (owner, 7 December 2026). Not incognito.
    private func buildWeek(_ days: [[String: Any]], incognito: Bool) {
        bars.arrangedSubviews.forEach { $0.removeFromSuperview() }
        let counts = Dictionary(days.map { ($0["day"] as? Int ?? 0, $0["requests_blocked"] as? Int ?? 0) }, uniquingKeysWith: +)
        let total = counts.values.reduce(0, +)
        week.isHidden = incognito
        guard !incognito else { return }
        let level = L(AppSettings.all["filter_preset"] as? String == "maksimal" ? "maximum" : "standard")
        week.backgroundColor = Theme.color(.field)
        weekTitle.textColor = Theme.color(.ink)
        weekCount.textColor = Theme.color(.ink)
        weekCount.text = total.formatted()
        weekCaption.textColor = Theme.color(.inkMuted)
        levelPill.text = level
        levelPill.textColor = Theme.color(.ink)
        levelPill.backgroundColor = Theme.color(.accentPill)
        week.accessibilityLabel = LP("ads_blocked_this_week", total, total.formatted()) + ". " + L("blocking_level") + ": " + level
        let calendar = Calendar.current
        let today = Date()
        let keys: [Int] = (0..<7).reversed().map { back in
            let d = calendar.date(byAdding: .day, value: -back, to: today) ?? today
            let c = calendar.dateComponents([.year, .month, .day], from: d)
            return (c.year ?? 0) * 10000 + (c.month ?? 0) * 100 + (c.day ?? 0)
        }
        let top = max(1, keys.map { counts[$0] ?? 0 }.max() ?? 1)
        for (i, key) in keys.enumerated() {
            let bar = UIView()
            bar.backgroundColor = i == keys.count - 1 ? Theme.color(.accent) : Theme.color(.line)
            bar.layer.cornerRadius = 3
            bar.heightAnchor.constraint(equalToConstant: max(4, 44 * CGFloat(counts[key] ?? 0) / CGFloat(top))).isActive = true
            bars.addArrangedSubview(bar)
        }
    }
}
