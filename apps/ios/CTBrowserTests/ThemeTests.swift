import UIKit
import XCTest
@testable import CTBrowser

/// DESIGN.md §3 and §4 on iOS.
@MainActor
final class ThemeTests: XCTestCase {
    private func hex(_ color: UIColor, dark: Bool) -> String {
        let c = color.resolvedColor(with: UITraitCollection(userInterfaceStyle: dark ? .dark : .light))
        var r: CGFloat = 0, g: CGFloat = 0, b: CGFloat = 0, a: CGFloat = 0
        c.getRed(&r, green: &g, blue: &b, alpha: &a)
        return String(format: "#%02X%02X%02X", Int((r * 255).rounded()), Int((g * 255).rounded()), Int((b * 255).rounded()))
    }

    func testColorsMatchDesign() {
        XCTAssertEqual(hex(Theme.color(.paper), dark: false), "#F4F5F7")
        XCTAssertEqual(hex(Theme.color(.paper), dark: true), "#0E141D")
        // A · Kunci: navy with saffron in the light theme, the pair turned around in the dark one.
        XCTAssertEqual(hex(Theme.color(.accent), dark: false), "#0F1A2B")
        XCTAssertEqual(hex(Theme.color(.onAccent), dark: false), "#F5B301")
        XCTAssertEqual(hex(Theme.color(.accent), dark: true), "#F5B301")
        XCTAssertEqual(hex(Theme.color(.onAccent), dark: true), "#0F1A2B")
        XCTAssertEqual(hex(Theme.color(.inkMuted), dark: false), "#5B6472")
        // Incognito chrome stays dark in the light theme.
        XCTAssertEqual(hex(Theme.color(.paper, incognito: true), dark: false), "#2B2D31")
        XCTAssertEqual(hex(Theme.color(.ink, incognito: true), dark: false), "#E7EAEF")
    }

    /// The snackbar is an `ink` capsule: its action takes the other theme's accent, so saffron sits on
    /// navy in the light theme and navy on the light capsule in the dark one.
    func testInverseAccentReadsOnInk() {
        XCTAssertEqual(hex(Theme.inverse(.accent), dark: false), "#F5B301")
        XCTAssertEqual(hex(Theme.inverse(.accent), dark: true), "#0F1A2B")
    }

    func testFontsLoad() {
        let regular = Theme.font(.body)
        let semibold = Theme.font(.label)
        XCTAssertTrue(regular.fontName.hasPrefix("AtkinsonHyperlegibleNext"), regular.fontName)
        XCTAssertEqual(regular.pointSize, 16)
        XCTAssertEqual(semibold.pointSize, 14)
        let text = "kompas.com"
        let wRegular = (text as NSString).size(withAttributes: [.font: Theme.font(.urlRest)]).width
        let wSemibold = (text as NSString).size(withAttributes: [.font: Theme.font(.urlDomain)]).width
        XCTAssertGreaterThan(wSemibold, wRegular, "600 must be the semibold file")
    }
}
