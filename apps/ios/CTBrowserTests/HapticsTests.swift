import UIKit
import XCTest
@testable import CTBrowser

/// Haptics on every tap (owner, 7 December 2026: "di semua ada haptic kalo bisa").
@MainActor
final class HapticsTests: XCTestCase {
    /// Settings › Accessibility › Haptic feedback off: no touch plays one
    /// (docs/decisions/2026-12-07-settings-kategori.md).
    func testSwitchedOffNothingPlays() throws {
        let before = Haptics.enabled
        defer { Haptics.enabled = before }
        Haptics.enabled = false
        XCTAssertFalse(Haptics.play(.tap))
        Haptics.enabled = true
        Thread.sleep(forTimeInterval: 0.08)
        XCTAssertTrue(Haptics.play(.tap))
    }

    func testTheSettingsSwitchTurnsThemOff() throws {
        try TestCore.start()
        let saved = AppSettings.all["haptics"]
        defer {
            if let saved { AppSettings.set("haptics", saved) }
            Haptics.enabled = true
        }
        let vc = BrowserViewController(autoUpdate: false, restoreSession: false, welcome: false)
        vc.loadViewIfNeeded()
        let screen = SettingsScreen(host: vc, group: "accessibility")
        screen.loadViewIfNeeded()
        let row = try XCTUnwrap(screen.tile(L("haptic_feedback")))
        XCTAssertEqual(row.isOn, true, "on by default")
        row.onSwitch?(false)
        XCTAssertFalse(AppSettings.bool("haptics"))
        XCTAssertFalse(Haptics.enabled)
    }

    func testEachControlHasItsFeel() {
        XCTAssertEqual(Haptics.kind(for: UIButton()), .tap)
        XCTAssertNil(Haptics.kind(for: UISwitch()), "UIKit plays the switch's own")
        XCTAssertNil(Haptics.kind(for: UISlider()), "and the slider's")
        XCTAssertNil(Haptics.kind(for: UITextField()), "typing is the keyboard's")
        XCTAssertEqual(Haptics.kind(for: UISegmentedControl(items: ["a", "b"])), .select)
        var filled = UIButton.Configuration.filled()
        filled.baseBackgroundColor = Theme.color(.accent)
        XCTAssertEqual(Haptics.kind(for: UIButton(configuration: filled)), .confirm, "the screen's main action")
        let chip = UIButton()
        Haptics.feel(.select, [chip])
        XCTAssertEqual(Haptics.kind(for: chip), .select)
    }

    func testATouchCountsOnlyWhenTheControlActs() {
        let button = UIButton()
        XCTAssertTrue(Haptics.fires(button) { button.sendActions(for: .touchUpInside) })
        XCTAssertFalse(Haptics.fires(button) {}, "a scroll that ended over the button")
        XCTAssertTrue(button.allTargets.isEmpty, "nothing stays attached")
    }

    func testTheControlIsFoundFromWhatIsInsideIt() {
        let button = UIButton()
        let label = UILabel()
        button.addSubview(label)
        XCTAssertIdentical(Haptics.control(at: label), button)
        XCTAssertNil(Haptics.control(at: UIView()))
    }

    func testTheAppWindowPlaysThem() throws {
        let scene = try XCTUnwrap(UIApplication.shared.connectedScenes.first as? UIWindowScene)
        XCTAssertTrue(scene.windows.contains { $0 is HapticWindow })
    }
}
