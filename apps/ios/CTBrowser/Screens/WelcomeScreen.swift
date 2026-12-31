import UIKit

/// First run (docs/decisions/2026-12-05-minggu25-26-ios-tab-sistem.md §3.14, Android
/// `WelcomeScreen.kt`): the blocking level and the search engine, both with good defaults, then
/// the browser. Shown once, full screen; a tap outside does not close it. Revised 7 December 2026
/// (owner: "more modern, not just buttons"): the mark beside the wordmark, the level as two ways in
/// one capsule with what the chosen one blocks under it, the engines as tiles like the new tab
/// page's sites. The address bar's place joined them on 28 December 2026 (owner, after a review asked
/// for it at the bottom: the setting was there, under Settings › Appearance, but nobody found it).
@MainActor
final class WelcomeScreen: UIViewController {
    private(set) var preset: String
    private(set) var engine: String
    private(set) var barAtBottom: Bool
    let titleLabel = UILabel()
    /// The two ways of the level capsule: Standard, Maximum.
    var presetCards: [UIControl] { level.ways }
    /// What the chosen level blocks, under the capsule.
    let levelNote = UILabel()
    /// The two places for the address bar, Top and Bottom: each a small phone with the bar drawn
    /// where it goes, its name under it.
    private(set) var barCards: [UIControl] = []
    private var barPictures: [UIImageView] = []
    private var barRings: [UIView] = []
    private var barLabels: [UILabel] = []
    /// The phone drawn on each address bar card, in points.
    static let phoneSize = CGSize(width: 60, height: 100)
    private(set) var engineChips: [UIButton] = []
    let startButton = UIButton(type: .system)
    private lazy var level = TwoWay(
        names: Self.levels.map { L($0.1) },
        spoken: Self.levels.map { L($0.1) + ". " + L($0.2) }
    ) { [weak self] i in
        self?.preset = Self.levels[i].0
        self?.render(animated: true)
    }
    private weak var adblock: AdblockService?
    private let onDone: () -> Void

    private static let levels = [
        ("standar", "standard", "ads_trackers_cookie_notices_and_app"),
        ("maksimal", "maximum", "also_social_widgets_pop_ups_newsletter"),
    ]

    /// `adblock` switches the lists when the level changes; nil only in tests of the layout.
    init(adblock: AdblockService?, onDone: @escaping () -> Void) {
        let s = AppSettings.all
        preset = s["filter_preset"] as? String == "maksimal" ? "maksimal" : "standar"
        engine = s["search_engine"] as? String ?? "duckduckgo"
        barAtBottom = s["address_bar_bottom"] as? Bool ?? false
        self.adblock = adblock
        self.onDone = onDone
        super.init(nibName: nil, bundle: nil)
        modalPresentationStyle = .fullScreen
        isModalInPresentation = true
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) is not used") }

    override func viewDidLoad() {
        super.viewDidLoad()
        view.backgroundColor = Theme.color(.paper)
        // The mark beside the wordmark (DESIGN.md §7), in a row so the stack does not stretch it.
        let mark = BrandMarkView()
        let brand = UIStackView(arrangedSubviews: [mark, Theme.wordmark(), UIView()])
        brand.alignment = .center
        brand.spacing = 12
        titleLabel.text = L("pages_without_ads_from_the_first")
        titleLabel.font = Theme.font(.title, size: 30)
        titleLabel.textColor = Theme.color(.ink)
        titleLabel.numberOfLines = 0
        titleLabel.accessibilityTraits = .header
        let subtitle = label(L("ads_and_trackers_are_blocked_with"), Theme.font(.body), Theme.color(.inkMuted))
        let levelHeading = label(L("blocking_level"), Theme.font(.label, size: 16), Theme.color(.ink))
        levelHeading.accessibilityTraits = .header
        let barHeading = label(L("address_bar"), Theme.font(.label, size: 16), Theme.color(.ink))
        barHeading.accessibilityTraits = .header
        let engineHeading = label(L("search_engine"), Theme.font(.label, size: 16), Theme.color(.ink))
        engineHeading.accessibilityTraits = .header
        levelNote.font = Theme.font(.caption, size: 14)
        levelNote.textColor = Theme.color(.inkMuted)
        levelNote.numberOfLines = 0

        engineChips = searchEngines.map(tile)
        barCards = [barCard(bottom: false), barCard(bottom: true)]
        let bar = UIStackView(arrangedSubviews: barCards)
        bar.distribution = .fillEqually
        bar.spacing = 12
        Haptics.feel(.select, presetCards + barCards + engineChips)
        let grid = UIStackView()
        grid.axis = .vertical
        grid.spacing = 12
        for row in stride(from: 0, to: engineChips.count, by: 3) {
            let line = UIStackView(arrangedSubviews: Array(engineChips[row..<min(row + 3, engineChips.count)]))
            line.distribution = .fillEqually
            line.spacing = 8
            grid.addArrangedSubview(line)
        }

        let stack = UIStackView(arrangedSubviews: [brand, titleLabel, subtitle, levelHeading, level, levelNote, barHeading, bar, engineHeading, grid])
        stack.axis = .vertical
        stack.spacing = 12
        stack.setCustomSpacing(32, after: brand)
        stack.setCustomSpacing(36, after: subtitle)
        stack.setCustomSpacing(10, after: level)
        stack.setCustomSpacing(28, after: levelNote)
        stack.setCustomSpacing(28, after: bar)
        stack.setCustomSpacing(14, after: engineHeading)
        stack.translatesAutoresizingMaskIntoConstraints = false
        let scroll = UIScrollView()
        scroll.alwaysBounceVertical = true
        scroll.translatesAutoresizingMaskIntoConstraints = false
        scroll.addSubview(stack)

        var start = UIButton.Configuration.filled()
        start.title = L("start_browsing")
        start.cornerStyle = .capsule
        start.baseBackgroundColor = Theme.color(.accent)
        start.baseForegroundColor = Theme.color(.onAccent)
        start.contentInsets = .init(top: 15, leading: 20, bottom: 15, trailing: 20)
        start.titleTextAttributesTransformer = UIConfigurationTextAttributesTransformer {
            var a = $0
            a.font = Theme.font(.label, size: 16)
            return a
        }
        startButton.configuration = start
        startButton.addAction(UIAction { [weak self] _ in self?.start() }, for: .touchUpInside)
        startButton.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(scroll)
        view.addSubview(startButton)
        NSLayoutConstraint.activate([
            mark.widthAnchor.constraint(equalToConstant: 40),
            mark.heightAnchor.constraint(equalToConstant: 40),
            level.heightAnchor.constraint(equalToConstant: 52),
            scroll.topAnchor.constraint(equalTo: view.safeAreaLayoutGuide.topAnchor),
            scroll.leadingAnchor.constraint(equalTo: view.leadingAnchor),
            scroll.trailingAnchor.constraint(equalTo: view.trailingAnchor),
            scroll.bottomAnchor.constraint(equalTo: startButton.topAnchor, constant: -12),
            stack.topAnchor.constraint(equalTo: scroll.contentLayoutGuide.topAnchor, constant: 40),
            stack.bottomAnchor.constraint(equalTo: scroll.contentLayoutGuide.bottomAnchor, constant: -12),
            stack.leadingAnchor.constraint(equalTo: scroll.frameLayoutGuide.leadingAnchor, constant: 24),
            stack.trailingAnchor.constraint(equalTo: scroll.frameLayoutGuide.trailingAnchor, constant: -24),
            startButton.leadingAnchor.constraint(equalTo: view.safeAreaLayoutGuide.leadingAnchor, constant: 24),
            startButton.trailingAnchor.constraint(equalTo: view.safeAreaLayoutGuide.trailingAnchor, constant: -24),
            startButton.bottomAnchor.constraint(equalTo: view.safeAreaLayoutGuide.bottomAnchor, constant: -16),
        ])
        render(animated: false)
        registerForTraitChanges([UITraitUserInterfaceStyle.self]) { (self: Self, _) in self.render(animated: false) }
    }

    // MARK: Parts

    private func label(_ text: String, _ font: UIFont, _ color: UIColor) -> UILabel {
        let l = UILabel()
        l.text = text
        l.font = font
        l.textColor = color
        l.numberOfLines = 0
        return l
    }

    /// One place for the address bar: the phone in a ring that marks the chosen one, its name under it.
    private func barCard(bottom: Bool) -> UIControl {
        let card = UIControl()
        card.isAccessibilityElement = true
        card.accessibilityLabel = bottom ? L("bottom_within_thumb_reach") : L("top")
        let ring = UIView()
        ring.layer.cornerRadius = 17
        ring.layer.cornerCurve = .continuous
        let picture = UIImageView()
        let name = label(bottom ? L("bottom") : L("top"), Theme.font(.caption, size: 14), Theme.color(.inkMuted))
        name.textAlignment = .center
        for part in [ring, picture, name] as [UIView] {
            part.translatesAutoresizingMaskIntoConstraints = false
            part.isUserInteractionEnabled = false
        }
        ring.addSubview(picture)
        card.addSubview(ring)
        card.addSubview(name)
        NSLayoutConstraint.activate([
            picture.widthAnchor.constraint(equalToConstant: Self.phoneSize.width),
            picture.heightAnchor.constraint(equalToConstant: Self.phoneSize.height),
            picture.topAnchor.constraint(equalTo: ring.topAnchor, constant: 5),
            picture.bottomAnchor.constraint(equalTo: ring.bottomAnchor, constant: -5),
            picture.leadingAnchor.constraint(equalTo: ring.leadingAnchor, constant: 5),
            picture.trailingAnchor.constraint(equalTo: ring.trailingAnchor, constant: -5),
            ring.topAnchor.constraint(equalTo: card.topAnchor, constant: 4),
            ring.centerXAnchor.constraint(equalTo: card.centerXAnchor),
            name.topAnchor.constraint(equalTo: ring.bottomAnchor, constant: 6),
            name.leadingAnchor.constraint(equalTo: card.leadingAnchor),
            name.trailingAnchor.constraint(equalTo: card.trailingAnchor),
            name.bottomAnchor.constraint(equalTo: card.bottomAnchor, constant: -4),
        ])
        card.addAction(UIAction { [weak self] _ in
            self?.barAtBottom = bottom
            self?.render(animated: false)
        }, for: .touchUpInside)
        barPictures.append(picture)
        barRings.append(ring)
        barLabels.append(name)
        return card
    }

    /// A phone in outline with its address bar, in `accent`, at the top or the bottom, and lines of
    /// a page between (the same drawing as Android's `PhoneSketch`).
    private func phoneImage(bottom: Bool) -> UIImage {
        let size = Self.phoneSize
        let traits = traitCollection
        func color(_ c: Theme.Token) -> UIColor { Theme.color(c).resolvedColor(with: traits) }
        return UIGraphicsImageRenderer(size: size).image { _ in
            let stroke: CGFloat = 1.5
            let body = UIBezierPath(roundedRect: CGRect(origin: .zero, size: size).insetBy(dx: stroke / 2, dy: stroke / 2), cornerRadius: 12)
            color(.paper).setFill()
            body.fill()
            color(.inkMuted).setStroke()
            body.lineWidth = stroke
            body.stroke()
            let inset: CGFloat = 6
            let barHeight: CGFloat = 14
            let top = bottom ? size.height - inset - barHeight : inset
            color(.accent).setFill()
            UIBezierPath(roundedRect: CGRect(x: inset, y: top, width: size.width - 2 * inset, height: barHeight), cornerRadius: barHeight / 2).fill()
            color(.onAccent).setFill()
            UIBezierPath(roundedRect: CGRect(x: inset + 6, y: top + 5, width: size.width - 2 * inset - 12, height: 4), cornerRadius: 2).fill()
            color(.line).setFill()
            var y = bottom ? inset + 6 : inset + barHeight + 9
            for share: CGFloat in [1, 0.8, 1, 0.6, 0.9] {
                UIBezierPath(roundedRect: CGRect(x: inset + 3, y: y, width: (size.width - 2 * inset - 6) * share, height: 4), cornerRadius: 2).fill()
                y += 10
            }
        }.withRenderingMode(.alwaysOriginal)
    }

    /// One engine: its mark on a tile over its name.
    private func tile(_ engine: (String, String)) -> UIButton {
        var config = UIButton.Configuration.plain()
        config.title = engine.1
        config.imagePlacement = .top
        config.imagePadding = 6
        config.contentInsets = .init(top: 6, leading: 2, bottom: 6, trailing: 2)
        config.titleLineBreakMode = .byTruncatingTail
        config.background.backgroundColor = .clear  // the ring marks the chosen one, not the system's tint
        let button = UIButton(configuration: config)
        button.changesSelectionAsPrimaryAction = false
        button.accessibilityLabel = engine.1
        button.addAction(UIAction { [weak self] _ in
            self?.engine = engine.0
            self?.render(animated: false)
        }, for: .touchUpInside)
        return button
    }

    /// The engine's mark on its 48 pt tile; the chosen one inside a 2 pt `accent` ring 3 pt out.
    private func tileImage(_ engine: String, chosen: Bool) -> UIImage {
        let side: CGFloat = 58
        let image = UIGraphicsImageRenderer(size: CGSize(width: side, height: side)).image { context in
            let square = CGRect(x: 5, y: 5, width: 48, height: 48)
            EngineMark.draw(engine, tile: square, field: Theme.color(.field).resolvedColor(with: traitCollection), in: context.cgContext)
            if chosen {
                Theme.color(.accent).resolvedColor(with: traitCollection).setStroke()
                // A CGPath: UIBezierPath turns a corner of a third of the side into a circle.
                let radius: CGFloat = 48 * 0.32 + 4
                let ring = UIBezierPath(cgPath: CGPath(roundedRect: CGRect(x: 1, y: 1, width: side - 2, height: side - 2), cornerWidth: radius, cornerHeight: radius, transform: nil))
                ring.lineWidth = 2
                ring.stroke()
            }
        }
        return image.withRenderingMode(.alwaysOriginal)
    }

    private func render(animated: Bool) {
        let chosen = Self.levels.firstIndex { $0.0 == preset } ?? 0
        level.show(chosen, animated: animated)
        levelNote.text = L(Self.levels[chosen].2)
        for (i, card) in barCards.enumerated() {
            let on = (i == 1) == barAtBottom
            card.isSelected = on
            card.accessibilityTraits = on ? [.button, .selected] : .button
            barPictures[i].image = phoneImage(bottom: i == 1)
            barRings[i].layer.borderWidth = on ? 2 : 0
            barRings[i].layer.borderColor = Theme.color(.accent).resolvedColor(with: traitCollection).cgColor
            barLabels[i].textColor = Theme.color(on ? .ink : .inkMuted)
            barLabels[i].font = Theme.font(on ? .label : .caption, size: 14)
        }
        for (chip, item) in zip(engineChips, searchEngines) {
            let on = engine == item.0
            chip.isSelected = on
            chip.accessibilityTraits = on ? [.button, .selected] : .button
            chip.configuration?.image = tileImage(item.0, chosen: on)
            chip.configuration?.baseForegroundColor = Theme.color(on ? .ink : .inkMuted)
            chip.configuration?.titleTextAttributesTransformer = UIConfigurationTextAttributesTransformer {
                var a = $0
                a.font = Theme.font(on ? .label : .caption, size: 13)
                return a
            }
        }
    }

    /// Start browsing: saves the choices; the lists for a new level download as after a
    /// change in Settings.
    private func start() {
        guard startButton.isEnabled else { return }
        startButton.isEnabled = false
        startButton.configuration?.title = L("saving")
        Task { await save() }
    }

    private func save() async {
        AppSettings.set("search_engine", engine)
        AppSettings.set("address_bar_bottom", barAtBottom)
        let current = AppSettings.all["filter_preset"] as? String ?? "standar"
        if preset != current { await adblock?.setPreset(preset) }
        AppSettings.set("onboarding_done", true)
        onDone()
    }
}

/// Two ways in a `field` capsule; an `accent` thumb under the chosen one slides 180 ms
/// (DESIGN.md §5, like the switcher's normal and incognito pill). VoiceOver reads each way as a
/// button with its `spoken` text, the chosen one selected.
@MainActor
private final class TwoWay: UIView {
    let ways: [UIControl]
    private let labels: [UILabel]
    private let thumb = UIView()
    private var thumbAt: NSLayoutConstraint?

    init(names: [String], spoken: [String], onPick: @escaping (Int) -> Void) {
        labels = names.map { name in
            let text = UILabel()
            text.text = name
            text.font = Theme.font(.label, size: 15)
            text.textColor = Theme.color(.ink)
            text.numberOfLines = 0
            text.textAlignment = .center
            text.isUserInteractionEnabled = false
            text.translatesAutoresizingMaskIntoConstraints = false
            return text
        }
        ways = spoken.map { words in
            let way = UIControl()
            way.isAccessibilityElement = true
            way.accessibilityLabel = words
            return way
        }
        super.init(frame: .zero)
        layer.cornerRadius = 26
        layer.cornerCurve = .continuous
        thumb.layer.cornerRadius = 22
        thumb.layer.cornerCurve = .continuous
        thumb.isUserInteractionEnabled = false
        thumb.translatesAutoresizingMaskIntoConstraints = false
        addSubview(thumb)
        let row = UIStackView(arrangedSubviews: ways)
        row.distribution = .fillEqually
        row.translatesAutoresizingMaskIntoConstraints = false
        addSubview(row)
        for (i, way) in ways.enumerated() {
            let text = labels[i]
            way.addSubview(text)
            NSLayoutConstraint.activate([
                text.centerXAnchor.constraint(equalTo: way.centerXAnchor),
                text.centerYAnchor.constraint(equalTo: way.centerYAnchor),
                text.leadingAnchor.constraint(greaterThanOrEqualTo: way.leadingAnchor, constant: 8),
            ])
            way.addAction(UIAction { _ in onPick(i) }, for: .touchUpInside)
        }
        NSLayoutConstraint.activate([
            row.topAnchor.constraint(equalTo: topAnchor, constant: 4),
            row.bottomAnchor.constraint(equalTo: bottomAnchor, constant: -4),
            row.leadingAnchor.constraint(equalTo: leadingAnchor, constant: 4),
            row.trailingAnchor.constraint(equalTo: trailingAnchor, constant: -4),
            thumb.topAnchor.constraint(equalTo: row.topAnchor),
            thumb.bottomAnchor.constraint(equalTo: row.bottomAnchor),
            thumb.widthAnchor.constraint(equalTo: row.widthAnchor, multiplier: 1 / CGFloat(ways.count)),
        ])
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) is not used") }

    /// Puts the thumb under way `chosen`; the colours again too, for a change of theme.
    func show(_ chosen: Int, animated: Bool) {
        backgroundColor = Theme.color(.field)
        thumb.backgroundColor = Theme.color(.accent)
        for (i, way) in ways.enumerated() {
            let on = i == chosen
            way.isSelected = on
            way.accessibilityTraits = on ? [.button, .selected] : .button
            labels[i].textColor = Theme.color(on ? .onAccent : .ink)
        }
        thumbAt?.isActive = false
        thumbAt = thumb.leadingAnchor.constraint(equalTo: ways[chosen].leadingAnchor)
        thumbAt?.isActive = true
        if animated, window != nil, !UIAccessibility.isReduceMotionEnabled {
            UIView.animate(withDuration: 0.18, delay: 0, options: .curveEaseOut) { self.layoutIfNeeded() }
        }
    }
}
