import UIKit

/// The one top row of DESIGN.md §5: home, the omnibox capsule (site button, host),
/// the tab count and the menu. Editing turns the capsule into a text field; the other buttons fade.
final class TopBar: UIView, UITextFieldDelegate {
    let homeButton = UIButton(type: .system)
    let tabsButton = UIButton(type: .custom)
    let menuButton = UIButton(type: .system)
    /// Settings › Toolbar button (§3.5), between the capsule and the tab button.
    let shortcutButton = UIButton(type: .system)
    private(set) var shortcutKind = "new_tab"
    private(set) var shortcutSymbol: String?
    private var shortcutWidth: NSLayoutConstraint!
    let capsule = UIControl()
    /// The site button over the connection icon (docs/decisions/2026-12-07-omnibox-satu-tombol.md):
    /// the tune icon on a secure page, the warning icon on any other, and the blocked count as a
    /// accent badge in its corner. Opens page info.
    let connectionButton = UIButton(type: .custom)
    let field = UITextField()
    /// In the capsule while typing into an empty field: scan a QR code (§3.8).
    let qrButton = UIButton(type: .system)
    var onQr: (() -> Void)?
    /// Search by voice, beside the QR button (§3.7); shown while `voiceAvailable`.
    let micButton = UIButton(type: .system)
    var onVoice: (() -> Void)?
    var voiceAvailable = false {
        didSet { refreshAccessories() }
    }
    private let accessories = UIStackView()
    private let connection = UIImageView()
    /// This page's blocked count, the one bold element of DESIGN.md.
    private let badge = UILabel()
    private let hostLabel = UILabel()
    private let tabsBox = UILabel()
    private let progress = UIView()
    private let line = UIView()
    private var progressWidth: NSLayoutConstraint!
    /// The hairline and the progress line sit on the edge toward the page.
    private var lineAtBottom: [NSLayoutConstraint] = []
    private var lineAtTop: [NSLayoutConstraint] = []
    private(set) var hairlineOnTop = false
    private var capsuleLeading: NSLayoutConstraint!
    private var capsuleTrailing: NSLayoutConstraint!
    private var editLeading: NSLayoutConstraint!
    private var editTrailing: NSLayoutConstraint!
    private(set) var isIncognito = false
    private(set) var tabCount = 0
    private(set) var isEditing = false
    /// The full address, put in the field when editing starts.
    private var address = ""

    /// Return pressed in the field.
    var onSubmit: ((String) -> Void)?
    /// Editing started or ended.
    var onEditing: ((Bool) -> Void)?
    /// The text in the field changed.
    var onText: ((String) -> Void)?
    /// A swipe on the bar (§3.4): next or previous tab, or the switcher.
    var onSwipe: ((BarSwipe.Action) -> Void)?
    /// The page is above the bar, so a swipe up opens the switcher.
    var barAtBottom = false
    /// A tap does not move, so the buttons still take taps; an action needs 48 pt.
    private(set) lazy var swipe = UIPanGestureRecognizer(target: self, action: #selector(swiped(_:)))

    var hostText: NSAttributedString? { hostLabel.attributedText }
    private(set) var blockedCount = 0
    private var blockingOn = true
    /// The badge's text, or nil while it is hidden.
    var badgeText: String? { badge.isHidden ? nil : badge.text }
    /// The SF Symbol on the site button.
    private(set) var connectionSymbol: String?

    override init(frame: CGRect) {
        super.init(frame: frame)
        build()
        setAtBottom(false)
        swipe.delegate = self
        addGestureRecognizer(swipe)
        apply(incognito: false)
        registerForTraitChanges([UITraitUserInterfaceStyle.self]) { (self: Self, _) in self.apply(incognito: self.isIncognito) }
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) is not used") }

    private func build() {
        let symbol = UIImage.SymbolConfiguration(pointSize: 18, weight: .regular)
        homeButton.setImage(UIImage(systemName: "house", withConfiguration: symbol), for: .normal)
        homeButton.accessibilityLabel = L("new_tab_page")
        menuButton.setImage(UIImage(systemName: "ellipsis", withConfiguration: symbol), for: .normal)
        menuButton.accessibilityLabel = L("more_options")
        menuButton.showsMenuAsPrimaryAction = true

        tabsBox.font = Theme.font(.label, size: 12)
        tabsBox.textAlignment = .center
        tabsBox.layer.borderWidth = 2
        tabsBox.layer.cornerRadius = 5
        tabsBox.isUserInteractionEnabled = false
        tabsBox.translatesAutoresizingMaskIntoConstraints = false
        tabsButton.addSubview(tabsBox)

        capsule.layer.cornerRadius = 20
        connection.contentMode = .scaleAspectFit
        connection.preferredSymbolConfiguration = UIImage.SymbolConfiguration(pointSize: 14, weight: .regular)
        hostLabel.lineBreakMode = .byTruncatingHead
        hostLabel.isUserInteractionEnabled = false
        connection.isUserInteractionEnabled = false
        badge.font = Theme.font(.label, size: 9)
        badge.textAlignment = .center
        badge.layer.cornerRadius = 7
        badge.layer.masksToBounds = true
        badge.isUserInteractionEnabled = false
        badge.isAccessibilityElement = false
        badge.isHidden = true
        field.font = Theme.font(.body)
        field.keyboardType = .webSearch
        field.returnKeyType = .go
        field.autocapitalizationType = .none
        field.autocorrectionType = .no
        field.spellCheckingType = .no
        field.clearButtonMode = .whileEditing
        field.delegate = self
        field.isHidden = true
        field.addAction(UIAction { [weak self] _ in
            self?.refreshAccessories()
            self?.onText?(self?.field.text ?? "")
        }, for: .editingChanged)
        qrButton.setImage(UIImage(systemName: "qrcode.viewfinder", withConfiguration: UIImage.SymbolConfiguration(pointSize: 17)), for: .normal)
        qrButton.accessibilityLabel = L("scan_qr_code")
        qrButton.isHidden = true
        qrButton.addAction(UIAction { [weak self] _ in self?.onQr?() }, for: .touchUpInside)
        micButton.setImage(UIImage(systemName: "mic", withConfiguration: UIImage.SymbolConfiguration(pointSize: 17)), for: .normal)
        micButton.accessibilityLabel = L("search_by_voice")
        micButton.isHidden = true
        micButton.addAction(UIAction { [weak self] _ in self?.onVoice?() }, for: .touchUpInside)
        accessories.axis = .horizontal
        for b in [micButton, qrButton] {
            accessories.addArrangedSubview(b)
            b.widthAnchor.constraint(equalToConstant: 40).isActive = true
        }
        capsule.addAction(UIAction { [weak self] _ in self?.beginEditing() }, for: .touchUpInside)

        for v in [homeButton, tabsButton, menuButton, shortcutButton, capsule, progress, line] as [UIView] {
            v.translatesAutoresizingMaskIntoConstraints = false
            addSubview(v)
        }
        for v in [connection, badge, connectionButton, hostLabel, field, accessories] as [UIView] {
            v.translatesAutoresizingMaskIntoConstraints = false
            capsule.addSubview(v)
        }
        progressWidth = progress.widthAnchor.constraint(equalToConstant: 0)
        capsuleLeading = capsule.leadingAnchor.constraint(equalTo: homeButton.trailingAnchor)
        capsuleTrailing = capsule.trailingAnchor.constraint(equalTo: shortcutButton.leadingAnchor)
        shortcutWidth = shortcutButton.widthAnchor.constraint(equalToConstant: 44)
        editLeading = capsule.leadingAnchor.constraint(equalTo: leadingAnchor, constant: 12)
        editTrailing = capsule.trailingAnchor.constraint(equalTo: trailingAnchor, constant: -12)
        NSLayoutConstraint.activate([
            heightAnchor.constraint(equalToConstant: 52),
            homeButton.leadingAnchor.constraint(equalTo: leadingAnchor, constant: 2),
            homeButton.centerYAnchor.constraint(equalTo: centerYAnchor),
            homeButton.widthAnchor.constraint(equalToConstant: 48),
            homeButton.heightAnchor.constraint(equalToConstant: 48),
            menuButton.trailingAnchor.constraint(equalTo: trailingAnchor, constant: -2),
            menuButton.centerYAnchor.constraint(equalTo: centerYAnchor),
            menuButton.widthAnchor.constraint(equalToConstant: 44),
            menuButton.heightAnchor.constraint(equalToConstant: 48),
            tabsButton.trailingAnchor.constraint(equalTo: menuButton.leadingAnchor),
            shortcutButton.trailingAnchor.constraint(equalTo: tabsButton.leadingAnchor),
            shortcutButton.centerYAnchor.constraint(equalTo: centerYAnchor),
            shortcutButton.heightAnchor.constraint(equalToConstant: 48),
            shortcutWidth,
            tabsButton.centerYAnchor.constraint(equalTo: centerYAnchor),
            tabsButton.widthAnchor.constraint(equalToConstant: 44),
            tabsButton.heightAnchor.constraint(equalToConstant: 48),
            tabsBox.centerXAnchor.constraint(equalTo: tabsButton.centerXAnchor),
            tabsBox.centerYAnchor.constraint(equalTo: tabsButton.centerYAnchor),
            tabsBox.widthAnchor.constraint(greaterThanOrEqualToConstant: 22),
            tabsBox.heightAnchor.constraint(equalToConstant: 22),
            capsuleLeading, capsuleTrailing,
            capsule.centerYAnchor.constraint(equalTo: centerYAnchor),
            capsule.heightAnchor.constraint(equalToConstant: 40),
            connection.leadingAnchor.constraint(equalTo: capsule.leadingAnchor, constant: 14),
            connection.centerYAnchor.constraint(equalTo: capsule.centerYAnchor),
            connection.widthAnchor.constraint(equalToConstant: 18),
            badge.centerXAnchor.constraint(equalTo: connection.trailingAnchor, constant: 2),
            badge.topAnchor.constraint(equalTo: capsule.topAnchor, constant: 3),
            badge.heightAnchor.constraint(equalToConstant: 14),
            badge.widthAnchor.constraint(greaterThanOrEqualToConstant: 14),
            connectionButton.leadingAnchor.constraint(equalTo: capsule.leadingAnchor),
            connectionButton.topAnchor.constraint(equalTo: capsule.topAnchor),
            connectionButton.bottomAnchor.constraint(equalTo: capsule.bottomAnchor),
            connectionButton.trailingAnchor.constraint(equalTo: connection.trailingAnchor, constant: 10),
            hostLabel.leadingAnchor.constraint(equalTo: connection.trailingAnchor, constant: 12),
            hostLabel.centerYAnchor.constraint(equalTo: capsule.centerYAnchor),
            hostLabel.trailingAnchor.constraint(lessThanOrEqualTo: capsule.trailingAnchor, constant: -14),
            field.leadingAnchor.constraint(equalTo: capsule.leadingAnchor, constant: 16),
            field.trailingAnchor.constraint(equalTo: accessories.leadingAnchor, constant: -4),
            accessories.trailingAnchor.constraint(equalTo: capsule.trailingAnchor, constant: -4),
            accessories.topAnchor.constraint(equalTo: capsule.topAnchor),
            accessories.bottomAnchor.constraint(equalTo: capsule.bottomAnchor),
            field.topAnchor.constraint(equalTo: capsule.topAnchor),
            field.bottomAnchor.constraint(equalTo: capsule.bottomAnchor),
            line.leadingAnchor.constraint(equalTo: leadingAnchor),
            line.trailingAnchor.constraint(equalTo: trailingAnchor),
            line.heightAnchor.constraint(equalToConstant: 1),
            progress.leadingAnchor.constraint(equalTo: leadingAnchor),
            progress.heightAnchor.constraint(equalToConstant: 2),
            progressWidth,
        ])
        hostLabel.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
    }

    func apply(incognito: Bool) {
        isIncognito = incognito
        backgroundColor = Theme.color(.paper, incognito: incognito)
        capsule.backgroundColor = isEditing ? Theme.color(.editField, incognito: incognito) : Theme.color(.field, incognito: incognito)
        let ink = Theme.color(.ink, incognito: incognito)
        for b in [homeButton, menuButton, shortcutButton] { b.tintColor = ink }
        qrButton.tintColor = ink
        micButton.tintColor = ink
        tabsBox.textColor = ink
        tabsBox.layer.borderColor = ink.resolvedColor(with: traitCollection).cgColor
        line.backgroundColor = Theme.color(.line, incognito: incognito)
        progress.backgroundColor = Theme.color(.accent, incognito: incognito)
        field.textColor = ink
        field.tintColor = Theme.color(.accent, incognito: incognito)
        field.attributedPlaceholder = NSAttributedString(string: L("search_or_type_a_web_address"), attributes: [
            .foregroundColor: Theme.color(.inkMuted, incognito: incognito), .font: Theme.font(.body),
        ])
        capsule.layer.borderColor = Theme.color(.accent, incognito: incognito).resolvedColor(with: traitCollection).cgColor
        badge.backgroundColor = Theme.color(.accent, incognito: incognito)
        badge.textColor = Theme.color(.onAccent, incognito: incognito)
        showAddress(address, incognito: incognito)
    }


    /// The toolbar button for `kind` (new_tab, share, bookmark, voice); "none" takes it away.
    /// `bookmarked` fills the star; `enabled` is off where the action has no page.
    func setShortcut(_ kind: String, bookmarked: Bool, enabled: Bool = true) {
        shortcutKind = kind
        let (symbol, label): (String?, String) = switch kind {
        case "new_tab": ("plus.square", L("new_tab"))
        case "share": ("square.and.arrow.up", L("share"))
        case "bookmark": (bookmarked ? "star.fill" : "star", L(bookmarked ? "edit_bookmark" : "bookmark_this_page"))
        case "voice": ("mic", L("search_by_voice"))
        default: (nil, "")
        }
        shortcutSymbol = symbol
        shortcutButton.isHidden = symbol == nil
        shortcutWidth.constant = symbol == nil ? 0 : 44
        shortcutButton.setImage(symbol.map { UIImage(systemName: $0, withConfiguration: UIImage.SymbolConfiguration(pointSize: 18, weight: .regular)) } ?? nil,
                                for: .normal)
        shortcutButton.accessibilityLabel = label
        shortcutButton.isEnabled = enabled
    }

    /// Domain first (DESIGN.md §2): the registrable domain in ink 600, the rest of the host muted.
    var connectionLabel: String? { connection.accessibilityLabel }

    /// `certificateBypassed`: the person went on past a certificate warning, so not secure.
    /// `offline`: a saved page, whose address means less than what it is (Android `Chrome.kt`).
    func showAddress(_ url: String, incognito: Bool, certificateBypassed: Bool = false, offline: Bool = false) {
        address = url
        let ink = Theme.color(.ink, incognito: incognito)
        let muted = Theme.color(.inkMuted, incognito: incognito)
        connectionButton.isHidden = true
        connectionSymbol = nil
        badge.isHidden = true
        if offline {
            hostLabel.attributedText = NSAttributedString(string: L("offline_copy"), attributes: [
                .foregroundColor: ink, .font: Theme.font(.urlDomain),
            ])
            connection.image = UIImage(systemName: "arrow.down.circle")
            connection.tintColor = muted
            connection.accessibilityLabel = L("offline_copy")
            return
        }
        guard !url.isEmpty, let parts = try? CtCore.call("omnibox.displayUrl", ["url": url]) as? [String: Any] else {
            hostLabel.attributedText = NSAttributedString(string: L("search_or_type_a_web_address"), attributes: [
                .foregroundColor: muted, .font: Theme.font(.urlRest),
            ])
            connection.image = incognito ? UIImage(systemName: "theatermasks") : UIImage(systemName: "magnifyingglass")
            connection.tintColor = muted
            return
        }
        let text = NSMutableAttributedString()
        let sub = parts["sub"] as? String ?? "", domain = parts["domain"] as? String ?? url
        text.append(NSAttributedString(string: sub, attributes: [.foregroundColor: muted, .font: Theme.font(.urlRest)]))
        text.append(NSAttributedString(string: domain, attributes: [.foregroundColor: ink, .font: Theme.font(.urlDomain)]))
        hostLabel.attributedText = text
        let secure = (parts["secure"] as? Bool ?? false) && !certificateBypassed
        let symbol = secure ? "slider.horizontal.3" : "exclamationmark.triangle.fill"
        connectionSymbol = symbol
        connection.image = UIImage(systemName: symbol)
        connection.tintColor = secure ? muted : Theme.color(.alert)
        connection.accessibilityLabel = secure ? L("connection_is_secure") : L("connection_is_not_secure")
        connectionButton.isHidden = isEditing
        renderBlocked()
    }

    /// This page's blocked count on the site button; no badge while blocking is off for the site.
    func setBlocked(_ count: Int, on: Bool) {
        blockedCount = count
        blockingOn = on
        renderBlocked()
    }

    private func renderBlocked() {
        badge.text = count(blockedCount)
        badge.isHidden = connectionSymbol == nil || isEditing || blockedCount == 0 || !blockingOn
        let site = L(connectionSymbol == "slider.horizontal.3" ? "connection_is_secure_site_information" : "not_secure_site_information")
        connectionButton.accessibilityLabel = !blockingOn ? "\(site). \(L("ad_blocking_is_off_for_this"))"
            : blockedCount == 0 ? site
            : "\(site). \(LP("ads_blocked_on_page", blockedCount, "\(blockedCount)"))"
    }

    /// The badge's number: at most "99+", so it never widens the button.
    private func count(_ n: Int) -> String {
        n > 99 ? "99+" : n.formatted()
    }

    func setTabCount(_ count: Int) {
        tabCount = count
        tabsBox.text = count > 99 ? ":D" : "\(count)"
        tabsButton.accessibilityLabel = count == 1 ? "1 tab" : "\(count) tabs"
    }

    /// 0…1; hidden at 1 (DESIGN.md §6).
    func setProgress(_ value: Double) {
        let done = value >= 1
        progressWidth.constant = done ? bounds.width : bounds.width * max(0.05, value)
        UIView.animate(withDuration: done ? 0.12 : 0.1) {
            self.progress.alpha = done ? 0 : 1
            self.layoutIfNeeded()
        } completion: { _ in
            if done, self.progress.alpha == 0 { self.progressWidth.constant = 0 }
        }
    }

    /// New tab page: the capsule leaves the bar while the page's own search box is the omnibox.
    func setCapsuleVisible(_ visible: Bool) {
        capsule.alpha = visible || isEditing ? 1 : 0
        capsule.isUserInteractionEnabled = visible || isEditing
    }

    // MARK: Editing

    /// Settings › Address bar (§3.5): at the bottom the hairline and progress move to the top edge,
    /// and a swipe up opens the switcher.
    func setAtBottom(_ bottom: Bool) {
        if lineAtBottom.isEmpty {
            lineAtBottom = [line.bottomAnchor.constraint(equalTo: bottomAnchor), progress.bottomAnchor.constraint(equalTo: bottomAnchor)]
            lineAtTop = [line.topAnchor.constraint(equalTo: topAnchor), progress.topAnchor.constraint(equalTo: topAnchor)]
        }
        NSLayoutConstraint.deactivate(bottom ? lineAtBottom : lineAtTop)
        NSLayoutConstraint.activate(bottom ? lineAtTop : lineAtBottom)
        hairlineOnTop = bottom
        barAtBottom = bottom
    }

    func beginEditing(text: String? = nil) {
        guard !isEditing else { return }
        isEditing = true
        field.text = text ?? address
        field.isHidden = false
        hostLabel.isHidden = true
        connection.isHidden = true
        connectionButton.isHidden = true
        badge.isHidden = true
        capsule.layer.borderWidth = 2
        capsule.backgroundColor = Theme.color(.editField, incognito: isIncognito)
        setCapsuleVisible(true)
        capsuleLeading.isActive = false
        capsuleTrailing.isActive = false
        editLeading.isActive = true
        editTrailing.isActive = true
        animate {
            for b in [self.homeButton, self.tabsButton, self.menuButton, self.shortcutButton] { b.alpha = 0 }
            self.layoutIfNeeded()
        }
        field.becomeFirstResponder()
        if text == nil { field.selectAll(nil) }
        refreshAccessories()
        onEditing?(true)
        onText?(field.text ?? "")
    }

    func endEditing() {
        guard isEditing else { return }
        isEditing = false
        field.resignFirstResponder()
        field.isHidden = true
        refreshAccessories()
        hostLabel.isHidden = false
        connection.isHidden = false
        connectionButton.isHidden = connectionSymbol == nil || address.isEmpty
        renderBlocked()
        capsule.layer.borderWidth = 0
        capsule.backgroundColor = Theme.color(.field, incognito: isIncognito)
        editLeading.isActive = false
        editTrailing.isActive = false
        capsuleLeading.isActive = true
        capsuleTrailing.isActive = true
        animate {
            for b in [self.homeButton, self.tabsButton, self.menuButton, self.shortcutButton] { b.alpha = 1 }
            self.layoutIfNeeded()
        }
        onEditing?(false)
    }

    private func animate(_ changes: @escaping () -> Void) {
        if UIAccessibility.isReduceMotionEnabled || window == nil {
            changes()
        } else {
            UIView.animate(withDuration: 0.2, delay: 0, options: .curveEaseOut, animations: changes)
        }
    }

    /// The capsule's buttons show only while typing into an empty field.
    private func refreshAccessories() {
        let empty = isEditing && (field.text ?? "").isEmpty
        qrButton.isHidden = !(empty && QrScanner.isAvailable)
        micButton.isHidden = !(empty && voiceAvailable)
    }

    /// "Paste and go" in the field's edit menu: the system paste, then Go.
    func textField(_ textField: UITextField, editMenuForCharactersIn range: NSRange, suggestedActions: [UIMenuElement]) -> UIMenu? {
        guard UIPasteboard.general.hasStrings || UIPasteboard.general.hasURLs else { return nil }
        let go = UIAction(title: L("paste_and_go"), image: UIImage(systemName: "arrow.forward.circle")) { [weak self] _ in
            guard let self else { return }
            self.field.text = ""
            self.field.paste(nil)
            let text = self.field.text ?? ""
            if !text.isEmpty { self.onSubmit?(text) }
        }
        return UIMenu(children: suggestedActions + [go])
    }

    func textFieldShouldReturn(_ textField: UITextField) -> Bool {
        let text = textField.text ?? ""
        endEditing()
        onSubmit?(text)
        return true
    }
}

extension TopBar: UIGestureRecognizerDelegate {
    /// Not while typing: the field takes the drag.
    override func gestureRecognizerShouldBegin(_ gesture: UIGestureRecognizer) -> Bool {
        guard gesture === swipe else { return super.gestureRecognizerShouldBegin(gesture) }
        return !isEditing
    }

    @objc private func swiped(_ pan: UIPanGestureRecognizer) {
        guard pan.state == .ended else { return }
        let move = pan.translation(in: self)
        if let action = BarSwipe.decide(dx: move.x, dy: move.y, barAtBottom: barAtBottom) {
            Haptics.play(.threshold)
            onSwipe?(action)
        }
    }
}
