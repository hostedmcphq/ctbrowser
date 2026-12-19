import XCTest
@testable import CTBrowser

/// The App Store rating dialog's rule, the same as Android's `ReviewPrompt` (docs/06 §18).
final class ReviewPromptTests: XCTestCase {
    private let day: TimeInterval = 86_400
    private let installed = Date(timeIntervalSince1970: 1_000_000_000)
    private var now: Date { installed.addingTimeInterval(10 * day) }

    private func due(installedAt: Date? = nil, at: Date? = nil, askedAt: Date? = nil,
                     foreground: TimeInterval = 300, blocked: Int = 500, noInstall: Bool = false) -> Bool {
        ReviewPrompt.due(installedAt: noInstall ? nil : (installedAt ?? installed), now: at ?? now,
                         askedAt: askedAt, foreground: foreground, blocked: blocked)
    }

    func testDueAfterThreeDaysAHundredBlockedAndTwoMinutesOfUse() {
        XCTAssertTrue(due(at: installed.addingTimeInterval(3 * day), foreground: 120, blocked: 100))
    }

    func testNotInTheFirstThreeDays() {
        XCTAssertFalse(due(at: installed.addingTimeInterval(3 * day - 1)))
    }

    func testNotBeforeAHundredBlocked() {
        XCTAssertFalse(due(blocked: 99))
    }

    func testNotInTheFirstTwoMinutesOfASession() {
        XCTAssertFalse(due(foreground: 119.9))
    }

    func testOnceInThirtyDays() {
        XCTAssertFalse(due(askedAt: now.addingTimeInterval(-30 * day + 1)))
        XCTAssertTrue(due(askedAt: now.addingTimeInterval(-30 * day)))
    }

    func testAnUnknownInstallDateIsNeverDue() {
        XCTAssertFalse(due(noInstall: true))
    }
}
