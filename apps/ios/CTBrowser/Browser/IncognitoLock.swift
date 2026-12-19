import LocalAuthentication
import UIKit

/// Proves the owner is there: Face ID, Touch ID or the passcode.
@MainActor
protocol Authenticator: AnyObject {
    /// The phone has a screen lock to check against.
    var canAuthenticate: Bool { get }
    func authenticate(reason: String) async -> Bool
}

/// `LAContext` with `.deviceOwnerAuthentication`: biometrics, then the passcode.
@MainActor
final class SystemAuthenticator: Authenticator {
    var canAuthenticate: Bool {
        LAContext().canEvaluatePolicy(.deviceOwnerAuthentication, error: nil)
    }

    func authenticate(reason: String) async -> Bool {
        (try? await LAContext().evaluatePolicy(.deviceOwnerAuthentication, localizedReason: reason)) ?? false
    }
}

/// Incognito lock (docs/decisions/2026-12-05-minggu25-26-ios-tab-sistem.md §3.9, Android
/// `IncognitoLock`): after the app was in the background with incognito tabs, they stay covered
/// until the owner unlocks; then they stay open until the app leaves again.
@MainActor
final class IncognitoLock {
    let authenticator: Authenticator
    private(set) var locked = false
    /// Locked or unlocked: the screen draws again.
    var onChange: (() -> Void)?

    init(authenticator: Authenticator) {
        self.authenticator = authenticator
    }

    /// Settings › Lock incognito tabs is on, incognito tabs are open, and there is a screen lock.
    func appDidEnterBackground(hasIncognito: Bool) {
        guard hasIncognito, AppSettings.bool("incognito_lock"), authenticator.canAuthenticate, !locked else { return }
        locked = true
        onChange?()
    }

    /// The incognito tabs are gone, so there is nothing left to cover.
    func clear() {
        guard locked else { return }
        locked = false
        onChange?()
    }

    /// The system's prompt; true once open.
    func unlock() async -> Bool {
        guard locked else { return true }
        guard await authenticator.authenticate(reason: L("unlock_incognito_tabs")), locked else { return !locked }
        locked = false
        onChange?()
        return true
    }
}

/// What covers incognito tabs while they are locked: the mask, "Incognito tabs are locked",
/// Unlock and, over a page, See other tabs.
@MainActor
final class IncognitoLockView: UIView {
    let titleLabel = UILabel()
    let unlockButton = UIButton(type: .system)
    let otherTabsButton = UIButton(type: .system)
    var onUnlock: (() -> Void)?
    var onOtherTabs: (() -> Void)?

    init(otherTabs: Bool) {
        super.init(frame: .zero)
        backgroundColor = Theme.color(.paper, incognito: true)
        let icon = UIImageView(image: UIImage(systemName: "lock.fill", withConfiguration: UIImage.SymbolConfiguration(pointSize: 34)))
        icon.tintColor = Theme.color(.inkMuted, incognito: true)
        icon.contentMode = .scaleAspectFit
        icon.isAccessibilityElement = false
        titleLabel.text = L("incognito_tabs_are_locked")
        titleLabel.font = Theme.font(.title)
        titleLabel.textColor = Theme.color(.ink, incognito: true)
        titleLabel.textAlignment = .center
        titleLabel.numberOfLines = 0
        titleLabel.accessibilityTraits = .header
        var primary = UIButton.Configuration.filled()
        primary.title = L("unlock")
        primary.cornerStyle = .capsule
        primary.contentInsets = .init(top: 12, leading: 28, bottom: 12, trailing: 28)
        primary.baseBackgroundColor = Theme.color(.accent, incognito: true)
        primary.baseForegroundColor = Theme.color(.onAccent, incognito: true)
        unlockButton.configuration = primary
        unlockButton.addAction(UIAction { [weak self] _ in self?.onUnlock?() }, for: .touchUpInside)
        var plain = UIButton.Configuration.plain()
        plain.title = L("see_other_tabs")
        plain.baseForegroundColor = Theme.color(.ink, incognito: true)
        otherTabsButton.configuration = plain
        otherTabsButton.isHidden = !otherTabs
        otherTabsButton.addAction(UIAction { [weak self] _ in self?.onOtherTabs?() }, for: .touchUpInside)
        let stack = UIStackView(arrangedSubviews: [icon, titleLabel, unlockButton, otherTabsButton])
        stack.axis = .vertical
        stack.alignment = .center
        stack.spacing = 12
        stack.setCustomSpacing(16, after: icon)
        stack.setCustomSpacing(24, after: titleLabel)
        stack.translatesAutoresizingMaskIntoConstraints = false
        addSubview(stack)
        NSLayoutConstraint.activate([
            stack.centerYAnchor.constraint(equalTo: safeAreaLayoutGuide.centerYAnchor),
            stack.leadingAnchor.constraint(equalTo: leadingAnchor, constant: 28),
            stack.trailingAnchor.constraint(equalTo: trailingAnchor, constant: -28),
        ])
        accessibilityViewIsModal = otherTabs
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) is not used") }
}
