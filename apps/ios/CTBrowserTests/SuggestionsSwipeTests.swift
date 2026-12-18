import UIKit
import XCTest
@testable import CTBrowser

/// Swipe to remove a history suggestion: the action removes the row it was shown on, even when
/// the list changed between the swipe and the tap.
@MainActor
final class SuggestionsSwipeTests: XCTestCase {
    override func setUp() async throws {
        try TestCore.start()
        for name in ["alpha", "beta", "gamma"] {
            _ = try CtCore.call("history.recordVisit", ["url": "https://ctswipe-\(name).example/", "title": "ctswipe \(name)",
                                                         "transition": "Typed", "incognito": false])
        }
        // Visits wait up to a second in the writer; a list writes them now (the omnibox does not).
        _ = try CtCore.call("history.listHistory", ["before_ms": NSNull(), "limit": 1])
    }

    override func tearDown() async throws {
        _ = try? CtCore.call("history.clearHistory", ["range": "All"])
    }

    private func localUrls(_ view: SuggestionsView) -> [String] {
        view.rows.compactMap { if case let .local(_, url, _) = $0 { url } else { nil } }
    }

    private func index(of url: String, in view: SuggestionsView) throws -> IndexPath {
        let row = try XCTUnwrap(view.rows.firstIndex { if case let .local(_, u, _) = $0 { u == url } else { false } })
        return IndexPath(row: row, section: 0)
    }

    private func removeAction(_ view: SuggestionsView, _ table: UITableView, at path: IndexPath) throws -> UIContextualAction {
        try XCTUnwrap(view.tableView(table, trailingSwipeActionsConfigurationForRowAt: path)?.actions.first)
    }

    func testRemoveTakesTheSwipedRowAfterTheListShifted() throws {
        let window = UIWindow(frame: CGRect(x: 0, y: 0, width: 390, height: 800))
        let view = SuggestionsView(frame: window.bounds)
        window.addSubview(view)
        window.isHidden = false
        var removed: [String] = []
        view.onRemoveHistory = { removed.append($0); return true }
        view.update(text: "ctswipe", page: nil, incognito: false)
        view.layoutIfNeeded()
        let table = try XCTUnwrap(view.subviews.compactMap { $0 as? UITableView }.first)
        let urls = localUrls(view)
        XCTAssertEqual(urls.count, 3, "\(view.rows)")
        guard urls.count == 3 else { return }

        // Swiped on the middle row; before the tap, the first row goes (its own swipe).
        let middle = try removeAction(view, table, at: try index(of: urls[1], in: view))
        let first = try removeAction(view, table, at: try index(of: urls[0], in: view))
        first.handler(first, UIView()) { _ in }
        middle.handler(middle, UIView()) { _ in }

        XCTAssertEqual(removed, [urls[0], urls[1]])
        XCTAssertEqual(localUrls(view), [urls[2]], "the row that was swiped goes, not the one now at its place")
        XCTAssertEqual(table.numberOfRows(inSection: 0), view.rows.count)
    }

    func testRemoveOfARowNoLongerShownChangesNothing() throws {
        let window = UIWindow(frame: CGRect(x: 0, y: 0, width: 390, height: 800))
        let view = SuggestionsView(frame: window.bounds)
        window.addSubview(view)
        window.isHidden = false
        view.onRemoveHistory = { _ in true }
        view.update(text: "ctswipe", page: nil, incognito: false)
        view.layoutIfNeeded()
        let table = try XCTUnwrap(view.subviews.compactMap { $0 as? UITableView }.first)
        let urls = localUrls(view)
        guard urls.count == 3 else { return XCTFail("\(view.rows)") }

        let last = try removeAction(view, table, at: try index(of: urls[2], in: view))
        // Typing on: the list now holds only the first entry.
        view.update(text: try XCTUnwrap(URL(string: urls[0])?.host), page: nil, incognito: false)
        let before = localUrls(view)
        XCTAssertFalse(before.contains(urls[2]), "\(before)")
        var done: Bool?
        last.handler(last, UIView()) { done = $0 }

        XCTAssertEqual(localUrls(view), before, "the typed text changed the list: nothing else goes")
        XCTAssertEqual(table.numberOfRows(inSection: 0), view.rows.count)
        XCTAssertEqual(done, true, "the entry left history; only the list no longer shows it")
    }
}
