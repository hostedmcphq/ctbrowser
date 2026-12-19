import UIKit

/// The open profile's avatar, 32 pt in a 48 pt target.
@MainActor
final class ProfileButton: UIButton {
    private(set) var shown: Profile?

    func show(_ profile: Profile) {
        guard profile != shown else { return }
        shown = profile
        setImage(profile.avatar(32), for: .normal)
        accessibilityLabel = L("profile_x", profile.label)
    }
}

/// One avatar of the sheet's line, its name under it; the open one wears the accent ring.
@MainActor
private final class AvatarCell: UIControl {
    private let ring = UIView()
    private let active: Bool

    /// `size`: the ring's; the picture stands 6 pt inside it.
    init(_ picture: UIView, size: CGFloat, name: String, count: String?, active: Bool, sheet: Sheet) {
        self.active = active
        super.init(frame: .zero)
        layer.cornerRadius = 18
        layer.cornerCurve = .continuous
        ring.layer.borderWidth = active ? 3 : 0
        ring.layer.cornerRadius = size / 2
        picture.translatesAutoresizingMaskIntoConstraints = false
        ring.addSubview(picture)
        NSLayoutConstraint.activate([
            ring.widthAnchor.constraint(equalToConstant: size), ring.heightAnchor.constraint(equalToConstant: size),
            picture.centerXAnchor.constraint(equalTo: ring.centerXAnchor), picture.centerYAnchor.constraint(equalTo: ring.centerYAnchor),
            picture.widthAnchor.constraint(equalToConstant: size - 12), picture.heightAnchor.constraint(equalToConstant: size - 12),
        ])
        func line(_ text: String, _ font: UIFont, _ token: Theme.Token) -> UILabel {
            let l = UILabel()
            (l.text, l.font, l.textColor, l.textAlignment) = (text, font, sheet.color(token), .center)
            return l
        }
        let title = line(name, Theme.font(.label, size: 14), .ink)
        let box = UIStackView(arrangedSubviews: [ring, title] + (count.map { [line($0, Theme.font(.caption, size: 13), .inkMuted)] } ?? []))
        box.axis = .vertical
        box.alignment = .center
        box.setCustomSpacing(6, after: ring)
        box.isUserInteractionEnabled = false
        box.translatesAutoresizingMaskIntoConstraints = false
        addSubview(box)
        NSLayoutConstraint.activate([
            box.topAnchor.constraint(equalTo: topAnchor, constant: 8), box.bottomAnchor.constraint(equalTo: bottomAnchor, constant: -8),
            box.leadingAnchor.constraint(equalTo: leadingAnchor), box.trailingAnchor.constraint(equalTo: trailingAnchor),
        ])
        for l in box.arrangedSubviews.dropFirst() { l.widthAnchor.constraint(lessThanOrEqualTo: box.widthAnchor, constant: -4).isActive = true }
        isAccessibilityElement = true
        accessibilityLabel = name
        accessibilityValue = count
        accessibilityTraits = active ? [.button, .selected] : .button
        paint()
        registerForTraitChanges([UITraitUserInterfaceStyle.self]) { (self: Self, _) in self.paint() }
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) is not used") }

    override var isHighlighted: Bool {
        didSet { backgroundColor = isHighlighted ? Theme.color(.field) : .clear }
    }

    private func paint() {
        ring.layer.borderColor = Theme.color(.accent).resolvedColor(with: traitCollection).cgColor
    }
}

/// The avatar's sheet: every profile on one line, which five always fit, then Add while there is
/// room; a tap switches.
@MainActor
final class ProfileSheet: Sheet {
    private(set) var cells: [UIControl] = []

    init(host: BrowserViewController) {
        super.init(incognito: false)
        let profiles = Profiles.shared
        heading(L("profiles"))
        // Few profiles stand together at the start; a full line shares the width, its rings a little
        // smaller on a narrow screen.
        let count = CGFloat(profiles.all.count + (profiles.full ? 0 : 1)), room = host.view.bounds.width - 24
        let fits = count * 80 <= room
        let size = min(64, floor(room / count) - 4)
        for profile in profiles.all {
            let active = profile.id == profiles.active.id
            let tabs = LP("tabs_count", active ? host.pageCount : profile.tabs)
            let cell = AvatarCell(UIImageView(image: profile.avatar(size - 12)), size: size, name: profile.label, count: tabs, active: active, sheet: self)
            wire(cell, profile.label) { [weak self, weak host] in
                // With incognito tabs open the next sheet asks, once this one is gone.
                self?.close(atOnce: host?.hasIncognitoTabs == false) { host?.switchProfile(profile.id) }
            }
            cells.append(cell)
        }
        if !profiles.full {
            let plus = disc("plus", size: size - 12, point: 20, ink: .ink, fill: color(.field))
            let cell = AvatarCell(plus, size: size, name: L("add"), count: nil, active: false, sheet: self)
            cell.accessibilityLabel = L("add_profile")
            wire(cell, L("add_profile")) { [weak self, weak host] in
                self?.close { if let host { host.edit(nil) } }
            }
            cells.append(cell)
        }
        let line = UIStackView(arrangedSubviews: cells + (fits ? [UIView()] : []))
        line.alignment = .top
        line.distribution = fits ? .fill : .fillEqually
        if fits { for c in cells { c.widthAnchor.constraint(equalToConstant: 80).isActive = true } }
        add(line, side: 12, bottom: 4)
        button(L("manage_profiles")) { [weak host] in host?.show(.profiles) }
    }
}

/// Name and colour of a profile, or of a new one (nil), which opens when it is made.
@MainActor
final class ProfileEditor: Sheet {
    private weak var host: BrowserViewController?
    private let profile: Profile?
    private let colors: ColorRow
    private let onChanged: () -> Void

    init(host: BrowserViewController, profile: Profile?, onChanged: @escaping () -> Void = {}) {
        self.host = host
        self.profile = profile
        self.onChanged = onChanged
        colors = ColorRow(chosen: profile?.color ?? Profiles.shared.freeColor(), incognito: false, solid: true)
        super.init(incognito: false)
        heading(L(profile == nil ? "add_profile" : "profile_name"))
        let name = field(profile?.name ?? "", placeholder: L(profile?.isMain == true ? "profile_main" : "profile_name")) { [weak self] in self?.save() }
        name.autocapitalizationType = .words
        name.addAction(UIAction { [weak name] _ in if let name { Self.limit(name) } }, for: .editingChanged)
        if profile == nil { focus = name }
        add(UIStackView(arrangedSubviews: [colors, UIView()]), side: 8, top: 4)
        if let profile, !profile.isMain {
            row("trash", L("delete_profile"), closes: false) { [weak self] in self?.askDelete(profile) }
        }
        actions(L(profile == nil ? "add" : "save"), closes: false) { [weak self] in self?.save() }
    }

    /// The core's limit counts code points; a letter being composed is left alone.
    private static func limit(_ field: UITextField) {
        guard field.markedTextRange == nil, var text = field.text, text.unicodeScalars.count > Profiles.maxName else { return }
        while text.unicodeScalars.count > Profiles.maxName { text.removeLast() }
        field.text = text
    }

    func pickColor(_ index: Int) { colors.pick(index) }

    /// False while the name is missing: Main goes back to its translated one, another needs one.
    @discardableResult
    func save() -> Bool {
        guard !answered else { return true }  // Return twice, or a tap while the sheet goes
        let name = (fields.first?.text ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
        if name.isEmpty, profile?.isMain != true {
            fields.first?.becomeFirstResponder()
            return false
        }
        let host = host, onChanged = onChanged
        do {
            if let profile {
                try Profiles.shared.update(profile.id, name: name, color: colors.chosen)
                host?.newTabView.avatar.show(Profiles.shared.active)
                close(atOnce: true, onChanged)
            } else {
                let new = try Profiles.shared.create(name, color: colors.chosen)
                close(atOnce: host?.hasIncognitoTabs == false) {
                    onChanged()
                    host?.switchProfile(new.id)
                }
            }
        } catch {
            close { host?.say(L("could_not_change_profile")) }
        }
        return true
    }

    private func askDelete(_ profile: Profile) {
        let host = host, onChanged = onChanged
        close {
            guard let host else { return }
            confirmSheet(on: host.front, title: L("delete_x", profile.name), message: L("delete_profile_explained"), action: L("delete")) {
                Self.delete(profile, on: host, onChanged: onChanged)
            }
        }
    }

    /// The open profile cannot go while its pages are: Main opens first.
    static func delete(_ profile: Profile, on host: BrowserViewController, onChanged: @escaping () -> Void = {}) {
        let go = { [weak host] in
            host?.browser.downloads.profileGoes(profile.id)
            let done = (try? Profiles.shared.delete(profile.id)) != nil
            host?.say(done ? L("deleted_x", profile.name) : L("could_not_change_profile"))
            onChanged()
        }
        if profile.id == Profiles.shared.active.id { host.switchProfile(Profiles.main, then: go) } else { go() }
    }
}
