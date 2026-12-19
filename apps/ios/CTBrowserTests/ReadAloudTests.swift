import AVFoundation
import UIKit
import XCTest
@testable import CTBrowser

/// Read aloud in the simplified view (docs/superpowers/specs/2026-12-19-five-features-design.md §1).
@MainActor
final class ReadAloudTests: XCTestCase {
    override func setUp() async throws {
        try TestCore.start()
    }

    private func reader() -> ReaderScreen {
        let para = "<p>The quiet harbour wakes before the town does. Boats knock against the pier while the first gulls circle the fish market.</p>"
        let article = Article(title: "Fixture article", byline: "", site: "Example", html: String(repeating: para, count: 5), lang: "en", rtl: false)
        let screen = ReaderScreen(article: article, url: "https://example.com/a", incognito: false) { _ in }
        screen.loadViewIfNeeded()
        return screen
    }

    func testReaderOffersReadAloud() throws {
        let screen = reader()
        try XCTSkipUnless(screen.speech.available, "no speech voice on this simulator")
        let labels = screen.navigationItem.rightBarButtonItems?.compactMap(\.accessibilityLabel) ?? []
        XCTAssertTrue(labels.contains(L("read_aloud")), "\(labels)")
        XCTAssertTrue(labels.contains(L("reading_speed")), "\(labels)")
        XCTAssertGreaterThan(screen.speech.count, 1, "the title and the paragraphs")
    }

    func testSpeedCycles() {
        let screen = reader()
        XCTAssertEqual(screen.speedItem.title, "1×")
        screen.cycleSpeed()
        XCTAssertEqual(screen.speedItem.title, "1.5×")
        screen.cycleSpeed()
        XCTAssertEqual(screen.speedItem.title, "0.75×")
        screen.cycleSpeed()
        XCTAssertEqual(screen.speedItem.title, "1×")
    }

    func testSpeechStopsWhenTheReaderCloses() throws {
        let screen = reader()
        try XCTSkipUnless(screen.speech.available, "no speech voice on this simulator")
        screen.togglePlay()
        XCTAssertTrue(screen.speech.speaking)
        XCTAssertEqual(screen.playItem.accessibilityLabel, L("pause_reading"))
        screen.viewWillDisappear(false)
        XCTAssertFalse(screen.speech.speaking)
        XCTAssertEqual(screen.playItem.accessibilityLabel, L("read_aloud"))
    }

    func testSpeechStopsWhenTheAppLeavesTheScreen() throws {
        let screen = reader()
        try XCTSkipUnless(screen.speech.available, "no speech voice on this simulator")
        screen.togglePlay()
        XCTAssertTrue(screen.speech.speaking)
        NotificationCenter.default.post(name: UIApplication.didEnterBackgroundNotification, object: nil)
        XCTAssertFalse(screen.speech.speaking)
    }

    /// Back from the Home Screen, Play goes on from the paragraph that was speaking, not the title.
    func testLeavingTheScreenKeepsThePlace() async throws {
        let screen = reader()
        try XCTSkipUnless(screen.speech.available, "no speech voice on this simulator")
        screen.togglePlay()
        try await waitUntil(30) { screen.speech.position >= 1 }
        let place = screen.speech.position
        NotificationCenter.default.post(name: UIApplication.didEnterBackgroundNotification, object: nil)
        XCTAssertFalse(screen.speech.speaking)
        XCTAssertEqual(screen.speech.position, place)
        screen.speech.stop()
    }

    /// Spoken audio only while speaking; the page's `.playback` category comes back after.
    func testTheAudioSessionReturnsAfterSpeech() throws {
        let screen = reader()
        try XCTSkipUnless(screen.speech.available, "no speech voice on this simulator")
        screen.togglePlay()
        XCTAssertEqual(AVAudioSession.sharedInstance().mode, .spokenAudio)
        screen.togglePlay()
        screen.speech.stop()
        XCTAssertEqual(AVAudioSession.sharedInstance().category, .playback)
        XCTAssertEqual(AVAudioSession.sharedInstance().mode, .default)
    }
}
