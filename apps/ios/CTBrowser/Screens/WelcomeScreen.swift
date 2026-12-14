import UIKit

/// First run (docs/decisions/2026-12-05-minggu25-26-ios-tab-sistem.md §3.14, Android
/// `WelcomeScreen.kt`): the blocking level and the search engine, both with good defaults, then
/// the browser. Shown once, full screen; a tap outside does not close it. Revised 7 December 2026
/// (owner: "more modern, not just buttons"): the mark beside the wordmark, the level as two ways in
/// one capsule with what the chosen one blocks under it, the engines as tiles like the new tab
/// page's sites.
@MainActor
final class WelcomeScreen: UIViewController {
    private(set) var preset: String
    private(set) var engine: String
    let titleLabel = UILabel()
    /// The two ways of the level capsule: Standard, Maximum.
    private(set) var presetCards: [UIControl] = []
    /// What the chosen level blocks, under the capsule.
    let levelNote = UILabel()
    private(set) var engineChips: [UIButton] = []
    let startButton = UIButton(type: .system)
    private let capsule = UIView()
    private let thumb = UIView()
    private var thumbAt: NSLayoutConstraint?
    private var wayLabels: [UILabel] = []
    private weak var adblock: AdblockService?
    private let onDone: () -> Void

    private static let levels = [
        ("standar", "standard", "ads_trackers_cookie_notices_and_app"),
        ("maksimal", "maximum", "also_social_widgets_pop_ups_newsletter"),
    ]
    /// The site each engine's tile draws its letter and tint from (Android `ENGINE_SITES`).
    private static let sites = [
        "duckduckgo": "duckduckgo.com", "google": "google.com", "bing": "bing.com",
        "startpage": "startpage.com", "ecosia": "ecosia.org", "brave": "brave.com",
    ]

    /// `adblock` switches the lists when the level changes; nil only in tests of the layout.
    init(adblock: AdblockService?, onDone: @escaping () -> Void) {
        let s = AppSettings.all
        preset = s["filter_preset"] as? String == "maksimal" ? "maksimal" : "standar"
        engine = s["search_engine"] as? String ?? "duckduckgo"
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
        let engineHeading = label(L("search_engine"), Theme.font(.label, size: 16), Theme.color(.ink))
        engineHeading.accessibilityTraits = .header
        levelNote.font = Theme.font(.caption, size: 14)
        levelNote.textColor = Theme.color(.inkMuted)
        levelNote.numberOfLines = 0

        buildCapsule()
        engineChips = searchEngines.map(tile)
        Haptics.feel(.select, presetCards + engineChips)
        let grid = UIStackView()
        grid.axis = .vertical
        grid.spacing = 12
        for row in stride(from: 0, to: engineChips.count, by: 3) {
            let line = UIStackView(arrangedSubviews: Array(engineChips[row..<min(row + 3, engineChips.count)]))
            line.distribution = .fillEqually
            line.spacing = 8
            grid.addArrangedSubview(line)
        }

        let stack = UIStackView(arrangedSubviews: [brand, titleLabel, subtitle, levelHeading, capsule, levelNote, engineHeading, grid])
        stack.axis = .vertical
        stack.spacing = 12
        stack.setCustomSpacing(32, after: brand)
        stack.setCustomSpacing(36, after: subtitle)
        stack.setCustomSpacing(10, after: capsule)
        stack.setCustomSpacing(28, after: levelNote)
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
            capsule.heightAnchor.constraint(equalToConstant: 52),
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

    /// Two ways in a `field` capsule; an `accent` thumb under the chosen one slides 180 ms
    /// (DESIGN.md §5, like the switcher's normal and incognito pill).
    private func buildCapsule() {
        capsule.layer.cornerRadius = 26
        capsule.layer.cornerCurve = .continuous
        thumb.layer.cornerRadius = 22
        thumb.layer.cornerCurve = .continuous
        thumb.isUserInteractionEnabled = false
        thumb.translatesAutoresizingMaskIntoConstraints = false
        capsule.addSubview(thumb)
        let row = UIStackView()
        row.distribution = .fillEqually
        row.translatesAutoresizingMaskIntoConstraints = false
        capsule.addSubview(row)
        for (id, name, body) in Self.levels {
            let way = UIControl()
            way.isAccessibilityElement = true
            way.accessibilityLabel = L(name) + ". " + L(body)
            let text = label(L(name), Theme.font(.label, size: 15), Theme.color(.ink))
            text.textAlignment = .center
            text.isUserInteractionEnabled = false
            text.translatesAutoresizingMaskIntoConstraints = false
            way.addSubview(text)
            NSLayoutConstraint.activate([
                text.centerXAnchor.constraint(equalTo: way.centerXAnchor),
                text.centerYAnchor.constraint(equalTo: way.centerYAnchor),
                text.leadingAnchor.constraint(greaterThanOrEqualTo: way.leadingAnchor, constant: 8),
            ])
            way.addAction(UIAction { [weak self] _ in
                self?.preset = id
                self?.render(animated: true)
            }, for: .touchUpInside)
            wayLabels.append(text)
            presetCards.append(way)
            row.addArrangedSubview(way)
        }
        NSLayoutConstraint.activate([
            row.topAnchor.constraint(equalTo: capsule.topAnchor, constant: 4),
            row.bottomAnchor.constraint(equalTo: capsule.bottomAnchor, constant: -4),
            row.leadingAnchor.constraint(equalTo: capsule.leadingAnchor, constant: 4),
            row.trailingAnchor.constraint(equalTo: capsule.trailingAnchor, constant: -4),
            thumb.topAnchor.constraint(equalTo: row.topAnchor),
            thumb.bottomAnchor.constraint(equalTo: row.bottomAnchor),
            thumb.widthAnchor.constraint(equalTo: row.widthAnchor, multiplier: 1 / CGFloat(Self.levels.count)),
        ])
    }

    /// One engine: its letter tile (drawn as the new tab page's) over its name.
    private func tile(_ engine: (String, String)) -> UIButton {
        var config = UIButton.Configuration.plain()
        config.title = engine.1
        config.imagePlacement = .top
        config.imagePadding = 6
        config.contentInsets = .init(top: 6, leading: 2, bottom: 6, trailing: 2)
        config.titleLineBreakMode = .byTruncatingTail
        let button = UIButton(configuration: config)
        button.changesSelectionAsPrimaryAction = false
        button.accessibilityLabel = engine.1
        button.addAction(UIAction { [weak self] _ in
            self?.engine = engine.0
            self?.render(animated: false)
        }, for: .touchUpInside)
        return button
    }

    /// The letter on the site's tint, 48 pt; the chosen one inside a 2 pt `accent` ring 3 pt out.
    private func tileImage(site: String, chosen: Bool) -> UIImage {
        let side: CGFloat = 58
        let image = UIGraphicsImageRenderer(size: CGSize(width: side, height: side)).image { _ in
            let square = CGRect(x: 5, y: 5, width: 48, height: 48)
            SiteTint.color(for: site).setFill()
            UIBezierPath(roundedRect: square, cornerRadius: 48 * 0.32).fill()
            let letter = (site.first.map { String($0).uppercased() } ?? "") as NSString
            let attributes: [NSAttributedString.Key: Any] = [.font: Theme.font(.title, size: 20), .foregroundColor: UIColor.white]
            let size = letter.size(withAttributes: attributes)
            letter.draw(at: CGPoint(x: square.midX - size.width / 2, y: square.midY - size.height / 2), withAttributes: attributes)
            if chosen {
                Theme.color(.accent).resolvedColor(with: traitCollection).setStroke()
                let ring = UIBezierPath(roundedRect: CGRect(x: 1, y: 1, width: side - 2, height: side - 2), cornerRadius: 48 * 0.32 + 4)
                ring.lineWidth = 2
                ring.stroke()
            }
        }
        return image.withRenderingMode(.alwaysOriginal)
    }

    private func render(animated: Bool) {
        capsule.backgroundColor = Theme.color(.field)
        thumb.backgroundColor = Theme.color(.accent)
        let chosen = Self.levels.firstIndex { $0.0 == preset } ?? 0
        for (i, way) in presetCards.enumerated() {
            let on = i == chosen
            way.isSelected = on
            way.accessibilityTraits = on ? [.button, .selected] : .button
            wayLabels[i].textColor = Theme.color(on ? .onAccent : .ink)
        }
        levelNote.text = L(Self.levels[chosen].2)
        thumbAt?.isActive = false
        thumbAt = thumb.leadingAnchor.constraint(equalTo: presetCards[chosen].leadingAnchor)
        thumbAt?.isActive = true
        if animated, view.window != nil, !UIAccessibility.isReduceMotionEnabled {
            UIView.animate(withDuration: 0.18, delay: 0, options: .curveEaseOut) { self.capsule.layoutIfNeeded() }
        }
        for (chip, item) in zip(engineChips, searchEngines) {
            let on = engine == item.0
            chip.isSelected = on
            chip.accessibilityTraits = on ? [.button, .selected] : .button
            chip.configuration?.image = tileImage(site: Self.sites[item.0] ?? item.0, chosen: on)
            chip.configuration?.baseForegroundColor = Theme.color(on ? .ink : .inkMuted)
            chip.configuration?.titleTextAttributesTransformer = UIConfigurationTextAttributesTransformer {
                var a = $0
                a.font = Theme.font(on ? .label : .caption, size: 13)
                return a
            }
        }
    }

    /// Start browsing: saves both choices; the lists for a new level download as after a
    /// change in Settings.
    private func start() {
        guard startButton.isEnabled else { return }
        startButton.isEnabled = false
        startButton.configuration?.title = L("saving")
        Task { await save() }
    }

    private func save() async {
        AppSettings.set("search_engine", engine)
        let current = AppSettings.all["filter_preset"] as? String ?? "standar"
        if preset != current { await adblock?.setPreset(preset) }
        AppSettings.set("onboarding_done", true)
        onDone()
    }
}
