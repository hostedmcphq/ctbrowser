import CoreGraphics

/// What a swipe on the address bar does (docs/09 §11.5, Android `BarSwipe`): sideways more than
/// 48 pt and twice the vertical move goes to the next or previous tab; toward the page more than
/// 48 pt opens the tab switcher.
enum BarSwipe {
    enum Action: Equatable {
        case next, previous, switcher
    }

    static let distance: CGFloat = 48

    static func decide(dx: CGFloat, dy: CGFloat, barAtBottom: Bool) -> Action? {
        if abs(dx) > distance, abs(dx) > abs(dy) * 2 { return dx < 0 ? .next : .previous }
        let towardPage = barAtBottom ? -dy : dy
        if towardPage > distance, abs(dy) > abs(dx) * 2 { return .switcher }
        return nil
    }
}
