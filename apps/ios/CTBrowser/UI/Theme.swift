import CoreText
import UIKit

/// DESIGN.md §3 (colors) and §4 (type), the same values as Android's `ui/Theme.kt`.
enum Theme {
    enum Token: CaseIterable {
        case paper, ink, inkMuted, line, field, accent, accentPill, alert, disabled, editField, onAccent
    }

    enum Style {
        case title, body, urlDomain, urlRest, label, caption, count
    }

    private static func light(_ token: Token) -> UInt32 {
        switch token {
        case .paper: 0xF4F5F7
        case .ink: 0x0F1A2B
        case .inkMuted: 0x5B6472
        case .line: 0xDADDE3
        case .field: 0xE6E9EE
        case .accent: 0x0F1A2B
        case .accentPill: 0xD0D4DB
        case .alert: 0xB3261E
        case .disabled: 0xAEB4BC
        case .editField: 0xFFFFFF
        case .onAccent: 0xF5B301
        }
    }

    private static func dark(_ token: Token) -> UInt32 {
        switch token {
        case .paper: 0x0E141D
        case .ink: 0xE7EAEF
        case .inkMuted: 0x9AA3B0
        case .line: 0x252D38
        case .field: 0x1A212C
        case .accent: 0xF5B301
        case .accentPill: 0x303028
        case .alert: 0xF2B8B5
        case .disabled: 0x5A6370
        case .editField: 0x1A212C
        case .onAccent: 0x0F1A2B
        }
    }

    /// Incognito chrome: the dark palette with its own bar and field, in both themes.
    private static func incognito(_ token: Token) -> UInt32 {
        switch token {
        case .paper: 0x2B2D31
        case .field, .editField: 0x3A3D42
        default: dark(token)
        }
    }

    static func rgb(_ value: UInt32) -> UIColor {
        UIColor(red: CGFloat((value >> 16) & 0xFF) / 255, green: CGFloat((value >> 8) & 0xFF) / 255,
                blue: CGFloat(value & 0xFF) / 255, alpha: 1)
    }

    /// `#RRGGBB` for pages the app writes itself (the simplified view).
    static func hex(_ token: Token, dark: Bool) -> String {
        String(format: "#%06X", dark ? Self.dark(token) : light(token))
    }

    static func color(_ token: Token, incognito: Bool = false) -> UIColor {
        if incognito { return rgb(Self.incognito(token)) }
        let l = rgb(light(token)), d = rgb(dark(token))
        return UIColor { $0.userInterfaceStyle == .dark ? d : l }
    }

    /// The other theme's value, for what sits on an `ink` surface (the snackbar's action).
    static func inverse(_ token: Token) -> UIColor {
        let l = rgb(light(token)), d = rgb(dark(token))
        return UIColor { $0.userInterfaceStyle == .dark ? l : d }
    }

    /// The CTBrowser wordmark (docs/decisions/2026-12-07-rebrand-ctbrowser.md §4.2): the template
    /// vector from tool/make_wordmark.py in `ink`, 22 pt tall, read out as the name.
    @MainActor
    static func wordmark() -> UIImageView {
        let image = UIImageView(image: UIImage(named: "Wordmark"))
        image.tintColor = color(.ink)
        image.contentMode = .scaleAspectFit
        image.isAccessibilityElement = true
        image.accessibilityLabel = "CTBrowser"
        image.accessibilityTraits = .header
        image.translatesAutoresizingMaskIntoConstraints = false
        image.setContentHuggingPriority(.required, for: .horizontal)
        let size = image.image?.size ?? CGSize(width: 154, height: 22)
        NSLayoutConstraint.activate([
            image.heightAnchor.constraint(equalToConstant: 22),
            image.widthAnchor.constraint(equalTo: image.heightAnchor, multiplier: size.width / max(size.height, 1)),
        ])
        return image
    }

    // MARK: Type

    /// Both Atkinson files carry the PostScript name `AtkinsonHyperlegibleNext-Regular`, so they
    /// cannot both be registered by name; fonts are made from the files directly.
    nonisolated(unsafe) private static let faces: (regular: CGFont?, semibold: CGFont?) = (
        load("atkinson_regular"), load("atkinson_semibold")
    )

    private static func load(_ name: String) -> CGFont? {
        guard let url = Bundle.main.url(forResource: name, withExtension: "ttf"),
              let provider = CGDataProvider(url: url as CFURL) else { return nil }
        return CGFont(provider)
    }

    static func size(_ style: Style) -> CGFloat {
        switch style {
        case .title: 22
        case .body, .urlDomain, .urlRest: 16
        case .label: 14
        case .caption, .count: 13
        }
    }

    static func font(_ style: Style, size: CGFloat? = nil) -> UIFont {
        let semibold: Bool
        switch style {
        case .title, .urlDomain, .label, .count: semibold = true
        case .body, .urlRest, .caption: semibold = false
        }
        let points = size ?? Self.size(style)
        guard let face = semibold ? faces.semibold : faces.regular else {
            return .systemFont(ofSize: points, weight: semibold ? .semibold : .regular)
        }
        var attributes: [CFString: Any] = [:]
        if style == .count {
            // Tabular figures, so the rolling counter does not change width (DESIGN.md §4).
            attributes[kCTFontFeatureSettingsAttribute] = [[
                kCTFontFeatureTypeIdentifierKey: kNumberSpacingType,
                kCTFontFeatureSelectorIdentifierKey: kMonospacedNumbersSelector,
            ]]
        }
        let descriptor = CTFontDescriptorCreateWithAttributes(attributes as CFDictionary)
        return CTFontCreateWithGraphicsFont(face, points, nil, descriptor) as UIFont
    }
}
