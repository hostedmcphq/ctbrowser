@testable import CTBrowser
import XCTest

/// The one bottom sheet (DESIGN.md §5): its size, its answers, and that it always answers once.
@MainActor
final class SheetTests: XCTestCase {
    private var window: UIWindow!
    private var host: UIViewController!

    override func setUp() async throws {
        let scene = try XCTUnwrap(UIApplication.shared.connectedScenes.first as? UIWindowScene)
        window = UIWindow(windowScene: scene)
        host = UIViewController()
        window.rootViewController = host
        window.makeKeyAndVisible()
    }

    override func tearDown() async throws {
        window.isHidden = true
    }

    private func shown() async throws -> Sheet {
        try await waitUntil(5) { (self.host.presentedViewController as? Sheet)?.isBeingPresented == false }
        return try XCTUnwrap(host.presentedViewController as? Sheet)
    }

    private func views<T: UIView>(_ type: T.Type, in view: UIView) -> [T] {
        view.subviews.flatMap { views(type, in: $0) } + [view as? T].compactMap { $0 }
    }

    func testButtonsStandOnEachOtherWhenALabelNeedsTheRoom() {
        XCTAssertFalse(sheetStacks([120, 156], width: 320, gap: 8))
        XCTAssertTrue(sheetStacks([120, 157], width: 320, gap: 8))
    }

    /// With a home indicator below, its room is the sheet's margin; a phone without one, or the
    /// keyboard, needs the sheet's own.
    func testRoomUnderTheLastButton() {
        XCTAssertEqual(Sheet.bottom(safe: 34), 4)
        XCTAssertEqual(Sheet.bottom(safe: 0), 16)
    }

    /// A question: its icon, title and message, the action above Cancel, and all of it in a sheet
    /// no taller than that.
    func testConfirmAsksThenActs() async throws {
        var done = 0
        confirmSheet(on: host, title: "Delete?", message: "It is gone for good.", action: "Delete it") { done += 1 }
        let sheet = try await shown()
        XCTAssertEqual(sheet.title, "Delete?")
        XCTAssertEqual(sheet.messages, ["It is gone for good."])
        XCTAssertEqual(sheet.choices, [L("cancel"), "Delete it"])
        try await waitUntil(5) { sheet.view.bounds.height < self.window.bounds.height * 0.6 }
        sheet.view.layoutIfNeeded()
        let buttons = views(UIButton.self, in: sheet.view).map { $0.convert($0.bounds, to: sheet.view) }.sorted { $0.minY < $1.minY }
        XCTAssertEqual(buttons.count, 2)
        XCTAssertLessThan(buttons[0].maxY, buttons[1].minY + 0.5, "one above the other")
        XCTAssertLessThanOrEqual(buttons[1].maxY, sheet.view.bounds.height, "Cancel is in sight")
        XCTAssertEqual(buttons[1].height, 52, accuracy: 0.5)
        XCTAssertEqual(done, 0, "nothing before the answer")

        XCTAssertTrue(sheet.press("Delete it"))
        XCTAssertTrue(sheet.press("Delete it"), "a second tap while it goes")
        try await waitUntil(5) { self.host.presentedViewController == nil }
        XCTAssertEqual(done, 1)
    }

    /// Asked from an incognito place, the question is dark like it.
    func testIncognitoQuestionsAreDark() async throws {
        confirmSheet(on: host, title: "Close?", message: nil, action: "Close", incognito: true) {}
        var sheet = try await shown()
        XCTAssertTrue(sheet.incognito)
        sheet.press(L("cancel"))
        try await waitUntil(5) { self.host.presentedViewController == nil }
        promptSheet(on: host, title: "Name", placeholder: "Name", action: "Save", incognito: true) { _ in }
        sheet = try await shown()
        XCTAssertTrue(sheet.incognito)
    }

    /// Return on a keyboard can answer while the sheet still comes in, when UIKit drops a dismissal.
    func testAnAnswerBeforeTheSheetHasLanded() async throws {
        var done = 0
        confirmSheet(on: host, title: "Delete?", message: nil, action: "Delete it") { done += 1 }
        let sheet = try XCTUnwrap(host.presentedViewController as? Sheet)
        XCTAssertTrue(sheet.isBeingPresented)
        XCTAssertTrue(sheet.press("Delete it"))
        try await waitUntil(5) { self.host.presentedViewController == nil }
        XCTAssertEqual(done, 1)
    }

    /// A button answers; swiping the sheet away, or the app closing it, answers once too.
    func testClosedWithoutAnAnswer() async throws {
        var closed = 0, cancelled = 0, acted = 0
        func ask() -> Sheet {
            let sheet = Sheet()
            sheet.heading("Sign in")
            sheet.onClose = { closed += 1 }
            sheet.actions("Go", onCancel: { cancelled += 1 }) { acted += 1 }
            return sheet
        }
        host.present(ask(), animated: false)
        _ = try await shown()
        host.dismiss(animated: false)
        try await waitUntil(5) { closed == 1 }
        XCTAssertEqual([cancelled, acted], [0, 0])

        host.present(ask(), animated: false)
        try await shown().press(L("cancel"))
        try await waitUntil(5) { cancelled == 1 }
        host.present(ask(), animated: false)
        try await shown().press("Go")
        try await waitUntil(5) { acted == 1 }
        XCTAssertEqual(closed, 1, "an answer is not a close")

        // Over another sheet that goes away with it.
        let under = Sheet()
        under.heading("Under")
        host.present(under, animated: false)
        _ = try await shown()
        let over = ask()
        under.present(over, animated: false)
        try await waitUntil(5) { under.presentedViewController === over && !over.isBeingPresented }
        host.dismiss(animated: false)
        try await waitUntil(5) { closed == 2 }
    }

    /// A short sheet floats above the home indicator, a taller one stands on it, and the room under
    /// the last part follows that. Whatever the height, the sheet settles (iOS 26 hung on it).
    func testEveryHeightSettles() async throws {
        for content in stride(from: CGFloat(32), through: 112, by: 4) {
            let sheet = Sheet()
            let part = UIView()
            part.heightAnchor.constraint(equalToConstant: content).isActive = true
            sheet.add(part)
            host.present(sheet, animated: false)
            _ = try await shown()
            try await Task.sleep(for: .milliseconds(100))
            let height = sheet.view.bounds.height
            try await Task.sleep(for: .milliseconds(100))
            XCTAssertEqual(sheet.view.bounds.height, height, "\(content) moves")
            host.dismiss(animated: false)
            try await waitUntil(5) { self.host.presentedViewController == nil }
        }
    }

    /// A sheet of the usual height comes up on the home indicator, which is room enough under it.
    func testAUsualSheetStandsOnTheHomeIndicator() async throws {
        let safe = window.safeAreaInsets.bottom
        try XCTSkipIf(safe == 0, "a phone without a home indicator")
        let sheet = Sheet()
        let part = UIView()
        part.heightAnchor.constraint(equalToConstant: 200).isActive = true
        sheet.add(part)
        host.present(sheet, animated: true)
        _ = try await shown()
        try await waitUntil(5) { sheet.view.bounds.height == 26 + 200 + 4 + safe }
    }

    func testPromptTrimsAndNeedsText() async throws {
        var said: [String] = []
        promptSheet(on: host, title: "Rename", placeholder: "File name", action: "Rename it", initial: " ") { said.append($0) }
        let sheet = try await shown()
        let field = try XCTUnwrap(sheet.fields.first)
        try await waitUntil(5) { field.isFirstResponder }
        XCTAssertEqual(field.accessibilityLabel, "File name")
        sheet.press("Rename it")
        XCTAssertFalse(sheet.isBeingDismissed, "nothing typed: the sheet stays")
        field.text = "  notes.txt "
        sheet.press("Rename it")
        try await waitUntil(5) { self.host.presentedViewController == nil }
        XCTAssertEqual(said, ["notes.txt"])
    }

    /// The current choice is marked; picking it again reports nothing, unless it asks for more.
    func testChoice() async throws {
        var picked: [String] = []
        func choose() {
            host.present(ChoiceSheet(title: "Theme", options: [("a", "Auto"), ("d", "Dark"), ("c", "Custom")], selected: "d",
                                     repick: ["c"]) { picked.append($0) }, animated: false)
        }
        choose()
        let sheet = try await shown()
        XCTAssertEqual(sheet.title, "Theme")
        XCTAssertEqual(sheet.choices, ["Auto", "Dark", "Custom"])
        let rows = views(SheetRow.self, in: sheet.view)
        XCTAssertEqual(rows.map { $0.accessibilityTraits.contains(.selected) }, [false, true, false])
        XCTAssertTrue(rows.allSatisfy { $0.bounds.height >= 56 })
        sheet.press("Dark")
        try await waitUntil(5) { self.host.presentedViewController == nil }
        XCTAssertEqual(picked, [])
        choose()
        try await shown().press("Auto")
        try await waitUntil(5) { self.host.presentedViewController == nil }
        XCTAssertEqual(picked, ["a"])
    }

    /// An option that asks for more ("Custom address") reports once the sheet is gone, so the next
    /// one can come up.
    func testRepickComesAfterTheSheet() async throws {
        var next: Bool?
        let sheet = ChoiceSheet(title: "Homepage", options: [("", "New tab"), ("c", "Custom")], selected: "c", repick: ["c"]) { [host] _ in
            next = host?.presentedViewController == nil
        }
        host.present(sheet, animated: false)
        try await shown().press("Custom")
        try await waitUntil(5) { next != nil }
        XCTAssertEqual(next, true)
    }
}
